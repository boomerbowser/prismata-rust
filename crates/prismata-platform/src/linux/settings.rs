//! A desktop's settings and what it offers, kept up to date by one thread.

use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use zbus::{Connection, OwnedVariant, Result, Variant};

use super::bus::{self, DESKTOP, PORTAL};
use super::{Brought, Home};
use crate::settings::{Accent, Scheme, SystemSettings};

const SETTINGS: &str = "org.freedesktop.portal.Settings";
const POWER: &str = "org.freedesktop.portal.PowerProfileMonitor";
const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const CHANGED: &str = "PropertiesChanged";
/// Assistive technology's own bus, which says whether a screen reader runs.
const ACCESS: (&str, &str, &str) = ("org.a11y.Bus", "/org/a11y/bus", "org.a11y.Status");

/// The portals this desktop has.
#[derive(Debug, Clone, Copy, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one independent portal"
)]
pub(super) struct Offers {
    pub(super) files: bool,
    pub(super) open: bool,
    pub(super) print: bool,
    pub(super) notify: bool,
}

#[derive(Debug, Default)]
struct Known {
    settings: SystemSettings,
    offers: Offers,
    /// The desktop has been asked once, or cannot be.
    asked: bool,
}

type Shared = Arc<(Mutex<Known>, Condvar)>;

/// What the desktop last said.
#[derive(Debug)]
pub(super) struct Desktop(Shared);

impl Desktop {
    /// Asks the desktop, and keeps listening until `home` is gone.
    pub(super) fn watch(home: &Arc<Home>) -> Self {
        // Long enough for a desktop that is running, and too short to be
        // felt where there is none. What comes later comes as a notice.
        const FIRST: Duration = Duration::from_millis(500);
        let shared = Shared::default();
        let (to, home) = (Arc::clone(&shared), Arc::downgrade(home));
        let started = std::thread::Builder::new()
            .name("prismata-settings".into())
            .spawn(move || {
                let _ = zbus::block_on(listen(&to, &|| match home.upgrade() {
                    Some(home) => {
                        home.bring(Brought::Notice);
                        true
                    }
                    None => false,
                }));
                tell(&to, |_| {});
            });
        if started.is_ok() {
            let (known, said) = &*shared;
            let known = known.lock().unwrap_or_else(PoisonError::into_inner);
            drop(said.wait_timeout_while(known, FIRST, |k| !k.asked));
        }
        Self(shared)
    }

    pub(super) fn settings(&self) -> SystemSettings {
        self.known().settings
    }

    pub(super) fn offers(&self) -> Offers {
        self.known().offers
    }

    fn known(&self) -> std::sync::MutexGuard<'_, Known> {
        self.0.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn tell(to: &Shared, change: impl FnOnce(&mut Known)) {
    let mut known = to.0.lock().unwrap_or_else(PoisonError::into_inner);
    change(&mut known);
    known.asked = true;
    to.1.notify_all();
}

/// Reads everything, then again at every signal. `notice` says whether anyone
/// is still there.
async fn listen(to: &Shared, notice: &dyn Fn() -> bool) -> Result<()> {
    let bus = bus::session().await?;
    // Listening begins before the first reading, so that no change falls
    // between them.
    let mut streams = Vec::new();
    for (path, interface, member) in [
        (DESKTOP, SETTINGS, "SettingChanged"),
        (DESKTOP, PROPERTIES, CHANGED),
        (ACCESS.1, PROPERTIES, CHANGED),
        // KDE's portal has the length of its animations and does not say when
        // it changes. KDE itself does.
        ("/kdeglobals", "org.kde.kconfig.notify", "ConfigChanged"),
    ] {
        streams.push(bus::signals(&bus, path, interface, member).await?);
    }
    let offers = offers(&bus).await;
    let settings = read(&bus).await;
    tell(to, |known| {
        known.settings = settings;
        known.offers = offers;
    });
    // The application may have read before this was ready, so it is told.
    if !notice() {
        return Ok(());
    }
    while bus::next(&mut streams).await.is_some() {
        let settings = read(&bus).await;
        tell(to, |known| known.settings = settings);
        if !notice() {
            break;
        }
    }
    Ok(())
}

async fn offers(bus: &Connection) -> Offers {
    let has = async |name: &str| {
        let interface = format!("org.freedesktop.portal.{name}");
        bus::property(bus, PORTAL, DESKTOP, &interface, "version")
            .await
            .is_some()
    };
    Offers {
        files: has("FileChooser").await,
        open: has("OpenURI").await,
        print: has("Print").await,
        notify: has("Notification").await,
    }
}

/// One setting of the portal, where it has it.
async fn setting(bus: &Connection, space: &str, key: &str) -> Option<OwnedVariant> {
    let which = (space, key);
    let asked = |method: &'static str| {
        bus.call_method(Some(PORTAL), DESKTOP, Some(SETTINGS), method, &which)
    };
    let reply = match asked("ReadOne").await {
        Ok(reply) => reply,
        // Before its second version the portal had `Read`, whose answer is a
        // variant in a variant.
        Err(_) => asked("Read").await.ok()?,
    };
    reply.body().deserialize().ok()
}

/// A number, however it is written: KDE keeps some of its own as text.
fn number(value: &Variant<'_>) -> Option<f64> {
    match value {
        Variant::U32(n) => Some(f64::from(*n)),
        Variant::I32(n) => Some(f64::from(*n)),
        Variant::F64(n) => Some(*n),
        Variant::Bool(on) => Some(f64::from(u8::from(*on))),
        Variant::Str(text) => text.as_str().trim().parse().ok(),
        Variant::Variant(inside) => number(inside),
        _ => None,
    }
}

fn colour(value: &Variant<'_>) -> Option<Accent> {
    if let Variant::Variant(inside) = value {
        return colour(inside);
    }
    let (red, green, blue) = <(f64, f64, f64)>::try_from(value.clone()).ok()?;
    // Out of range is the portal's word for "none chosen".
    [red, green, blue]
        .iter()
        .all(|part| (0.0..=1.0).contains(part))
        .then_some(Accent { red, green, blue })
}

async fn read(bus: &Connection) -> SystemSettings {
    const LOOK: &str = "org.freedesktop.appearance";
    const GNOME: &str = "org.gnome.desktop.interface";
    let ask = async |space, key| number(&*setting(bus, space, key).await?);
    let on = |v: Option<f64>| v.map(|v| v > 0.0);
    let off = |v: Option<f64>| v.map(|v| v <= 0.0);
    // Neither desktop's portal had the first when it was asked (S-09), so each
    // one's own setting is read through the portal too.
    let still = match ask(LOOK, "reduced-motion").await {
        Some(still) => on(Some(still)),
        None => match off(ask(GNOME, "enable-animations").await) {
            Some(still) => Some(still),
            None => off(ask("org.kde.kdeglobals.KDE", "AnimationDurationFactor").await),
        },
    };
    let scheme = ask(LOOK, "color-scheme").await;
    let accent = setting(bus, LOOK, "accent-color").await;
    let saving = bus::property(bus, PORTAL, DESKTOP, POWER, "power-saver-enabled").await;
    let (name, path, interface) = ACCESS;
    let reader = bus::property(bus, name, path, interface, "ScreenReaderEnabled").await;
    SystemSettings {
        // 1 is dark, 2 is light, and 0 is no wish, which both desktops show
        // as light.
        scheme: scheme.map(|s| {
            if (s - 1.0).abs() < f64::EPSILON {
                Scheme::Dark
            } else {
                Scheme::Light
            }
        }),
        reduced_motion: still,
        // No desktop says it to an application.
        reduced_transparency: None,
        more_contrast: on(ask(LOOK, "contrast").await),
        forced_colours: None,
        contrast: None,
        text_scale: ask(GNOME, "text-scaling-factor").await,
        screen_reader: on(reader.and_then(|v| number(&v))),
        power_saving: on(saving.and_then(|v| number(&v))),
        heat: None,
        accent: accent.and_then(|v| colour(&v)),
    }
}
