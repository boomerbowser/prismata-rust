//! Android's settings and touch (design 04 §4.1, 07 §3).
//!
//! Android tells some things only to an object of a Java class, so half of
//! this is `android/java/prismata/platform/Services.java`. That half asks and
//! passes on; everything that is decided is decided here.

mod panels;
mod reader;
mod view;
mod words;

pub use view::{AndroidClipboard, AndroidKeys, AndroidPress, AndroidView};

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fs::File;
use std::io;
use std::rc::Rc;
use std::time::Instant;

use jni::objects::{JClass, JDoubleArray, JIntArray, JLongArray, JObject, JString};
use jni::sys::jlong;
use jni::{Env, EnvUnowned, JavaVM, jni_sig, jni_str};
use prismata_core::haptics::{Cue, Plays};

use crate::capabilities::{Capabilities, System};
use crate::document::{Access, Document};
use crate::menus::{Chosen, Menu, SystemMenus};
use crate::service::{Answer, Haptics, Panel, Platform, Refusal, Spacing};
use crate::settings::{Accent, Heat, Notices, Scheme, Settings, SystemSettings};

type Object = jni::refs::Global<JObject<'static>>;
type Asked<T> = jni::errors::Result<T>;

/// What the device said it is, asked once.
#[derive(Debug, Clone, Copy, Default)]
struct Device {
    version: i32,
    television: bool,
    vibrates: bool,
    /// The motor takes a strength.
    strengths: bool,
}

/// An Android device's services, for one activity. Made and asked on the main
/// thread only.
pub struct AndroidPlatform {
    java: Rc<Java>,
    device: Device,
    settings: AndroidSettings,
    haptics: AndroidHaptics,
}

impl core::fmt::Debug for AndroidPlatform {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AndroidPlatform")
            .field("device", &self.device)
            .finish_non_exhaustive()
    }
}

/// The Java half, and the way to it.
struct Java {
    vm: JavaVM,
    services: Object,
}

impl Java {
    /// Asks, and gives nothing where Java threw: a maker's Android may lack
    /// what every Android should have, and a setting that cannot be read is a
    /// setting it does not have.
    fn ask<T>(&self, ask: impl FnOnce(&mut Env<'_>, &JObject<'_>) -> Asked<T>) -> Option<T> {
        self.vm
            .attach_current_thread(|env| {
                let asked = ask(env, &self.services);
                if asked.is_err() {
                    env.exception_clear();
                }
                asked
            })
            .ok()
    }
}

impl AndroidPlatform {
    /// The services of `services`, a `prismata.platform.Services` made for the
    /// activity that shows Prismata.
    ///
    /// # Errors
    ///
    /// Java's own, where the object is not one.
    pub fn new(env: &mut Env<'_>, services: &JObject<'_>) -> Asked<Self> {
        let java = Rc::new(Java {
            vm: env.get_java_vm()?,
            services: env.new_global_ref(services)?,
        });
        let asked = env
            .call_method(services, jni_str!("device"), jni_sig!("()[I"), &[])?
            .l()?;
        let asked = env.cast_local::<JIntArray<'_>>(asked)?;
        let mut said = [0; 4];
        asked.get_region(env, 0, &mut said)?;
        let [version, television, vibrates, strengths] = said;
        let device = Device {
            version,
            television: television != 0,
            vibrates: vibrates != 0,
            strengths: strengths != 0,
        };
        Ok(Self {
            settings: AndroidSettings {
                java: Rc::clone(&java),
            },
            haptics: AndroidHaptics {
                java: Rc::clone(&java),
                device,
                spacing: Spacing::default(),
            },
            java,
            device,
        })
    }
}

impl Platform for AndroidPlatform {
    fn capabilities(&self) -> Capabilities {
        // A television has none of the panels: it has no files or photos of
        // the person's to show, and no one to share with.
        let phone = !self.device.television;
        Capabilities {
            system: if phone {
                System::Android
            } else {
                System::AndroidTv
            },
            major: u32::try_from(self.device.version).ok(),
            haptics: self.device.vibrates,
            open_file: phone,
            save_file: phone,
            choose_folder: phone,
            choose_photos: phone,
            share: phone,
            print: phone,
            notify: phone,
            confirm_person: phone,
            menu_bar: false,
        }
    }

    fn settings(&self) -> &dyn Settings {
        &self.settings
    }

    fn haptics(&self) -> &dyn Haptics {
        &self.haptics
    }

    fn menus(&self) -> &dyn SystemMenus {
        self
    }

    fn open(&self, panel: Panel, answer: Answer) {
        if self.capabilities().has(&panel) {
            panels::open(&self.java, &panel, answer);
        } else {
            answer(Err(Refusal::Unsupported));
        }
    }

    fn open_file(&self, file: &Document, access: Access) -> io::Result<File> {
        panels::open_file(&self.java, file, access)
    }

    fn list(&self, folder: &Document) -> io::Result<Vec<Document>> {
        panels::list(&self.java, folder)
    }
}

/// Android has no menu bar outside an application's windows.
impl SystemMenus for AndroidPlatform {
    fn set(&self, _: &[Menu], _: Chosen) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}

// ---------------------------------------------------------------- settings

/// Android's settings.
struct AndroidSettings {
    java: Rc<Java>,
}

impl Settings for AndroidSettings {
    fn read(&self) -> SystemSettings {
        let said = self.java.ask(|env, services| {
            let list = env
                .call_method(services, jni_str!("settings"), jni_sig!("()[D"), &[])?
                .l()?;
            let list = env.cast_local::<JDoubleArray<'_>>(list)?;
            let mut said = [f64::NAN; 8];
            list.get_region(env, 0, &mut said)?;
            Ok(said)
        });
        said.as_ref().map_or_else(SystemSettings::default, read)
    }

    fn language(&self) -> Option<String> {
        self.java.ask(|env, services| {
            let said = env
                .call_method(
                    services,
                    jni_str!("language"),
                    jni_sig!("()Ljava/lang/String;"),
                    &[],
                )?
                .l()?;
            env.cast_local::<JString<'_>>(said)?.try_to_string(env)
        })
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        LISTENERS.with_borrow_mut(|l| l.insert(id, notice.into()));
        let stop = self.java.ask(|env, services| {
            let stop = env
                .call_method(
                    services,
                    jni_str!("listen"),
                    jni_sig!("(J)Ljava/lang/Runnable;"),
                    &[id.into()],
                )?
                .l()?;
            env.new_global_ref(stop)
        });
        let java = Rc::clone(&self.java);
        Notices::new(move || {
            LISTENERS.with_borrow_mut(|l| l.remove(&id));
            if let Some(stop) = stop {
                java.ask(|env, _| {
                    env.call_method(&stop, jni_str!("run"), jni_sig!("()V"), &[])?;
                    Ok(())
                });
            }
        })
    }
}

/// `Services.settings()`, in its order. Not a number means not there.
fn read(said: &[f64; 8]) -> SystemSettings {
    let [night, still, contrast, text, reader, saving, heat, accent] =
        said.map(|v| (!v.is_nan()).then_some(v));
    let yes = |v: Option<f64>| v.map(|v| v > 0.0);
    SystemSettings {
        scheme: yes(night).map(|dark| if dark { Scheme::Dark } else { Scheme::Light }),
        reduced_motion: yes(still),
        // Android has none, up to version 17 at least (S-09).
        reduced_transparency: None,
        // From 0 to 1, and below 0 for less than usual.
        more_contrast: yes(contrast),
        forced_colours: None,
        contrast: None,
        text_scale: text,
        screen_reader: yes(reader),
        power_saving: yes(saving),
        heat: heat.map(warmth),
        accent: accent.map(colour),
    }
}

/// `PowerManager`'s thermal status: none, light, moderate, severe, critical,
/// and two past that.
fn warmth(status: f64) -> Heat {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a small whole number that Java wrote as one"
    )]
    match status as i64 {
        i64::MIN..=0 => Heat::Normal,
        1..=2 => Heat::Warm,
        3 => Heat::Hot,
        _ => Heat::Critical,
    }
}

/// A colour as Android packs it, `0xRRGGBB`.
fn colour(packed: f64) -> Accent {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "Java wrote a whole number of 24 bits"
    )]
    let [_, red, green, blue] = (packed as u32).to_be_bytes();
    let part = |v: u8| f64::from(v) / f64::from(u8::MAX);
    Accent {
        red: part(red),
        green: part(green),
        blue: part(blue),
    }
}

thread_local! {
    static LISTENERS: RefCell<HashMap<jlong, Rc<dyn Fn()>>> = RefCell::default();
    static NEXT: Cell<jlong> = const { Cell::new(0) };
}

/// `Services.notice(long)`. Java finds it by this name.
#[allow(unsafe_code, reason = "a name that Java looks up")]
#[unsafe(no_mangle)]
extern "system" fn Java_prismata_platform_Services_notice(
    _: EnvUnowned<'_>,
    _: JClass<'_>,
    listener: jlong,
) {
    // A listener may stop itself while it is told, so nothing is borrowed.
    let told = LISTENERS.with_borrow(|l| l.get(&listener).cloned());
    if let Some(told) = told {
        // A panic must not cross into Java.
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| told()));
    }
}

// ------------------------------------------------------------------- touch

/// Android's motor.
struct AndroidHaptics {
    java: Rc<Java>,
    device: Device,
    spacing: Spacing,
}

/// How a cue plays on this device.
#[derive(Debug, Clone, PartialEq)]
enum Way {
    /// Core's own pattern: milliseconds, and strengths from 0 to 255.
    Wave(Vec<jlong>, Vec<i32>),
    /// One tick, at a strength from 0 to 1. The pattern plays where the motor
    /// has no tick.
    Tick(f32, Vec<jlong>, Vec<i32>),
    /// The view's constant.
    Constant(&'static str),
}

/// Core's own pattern wherever strength can be set, and the system's constant
/// where it cannot (U8-12).
fn way(cue: Cue, strengths: bool) -> Option<Way> {
    if strengths {
        let (times, amounts): (Vec<_>, Vec<_>) = cue
            .waveform()
            .into_iter()
            .map(|(ms, strength)| {
                #[allow(
                    clippy::cast_possible_truncation,
                    reason = "core writes whole milliseconds, and strengths up to 255"
                )]
                (ms as jlong, strength as i32)
            })
            .unzip();
        return match cue.tick() {
            _ if times.is_empty() => None,
            #[allow(
                clippy::cast_possible_truncation,
                reason = "Android takes a strength in single precision"
            )]
            Some(strength) => Some(Way::Tick(strength as f32, times, amounts)),
            None => Some(Way::Wave(times, amounts)),
        };
    }
    match cue.android_constant() {
        Plays::System(name) => Some(Way::Constant(name)),
        // Core has nothing for this one without strengths.
        Plays::Own | Plays::Nothing => None,
    }
}

impl AndroidHaptics {
    fn wave(&self, times: &[jlong], strengths: &[i32]) -> Option<bool> {
        self.java.ask(|env, services| {
            let long = JLongArray::new(env, times.len())?;
            long.set_region(env, 0, times)?;
            let strong = JIntArray::new(env, strengths.len())?;
            strong.set_region(env, 0, strengths)?;
            env.call_method(
                services,
                jni_str!("wave"),
                jni_sig!("([J[I)Z"),
                &[(&long).into(), (&strong).into()],
            )?
            .z()
        })
    }

    fn constant(&self, name: &str) -> Option<bool> {
        self.java.ask(|env, services| {
            let name = env.new_string(name)?;
            env.call_method(
                services,
                jni_str!("constant"),
                jni_sig!("(Ljava/lang/String;)Z"),
                &[(&name).into()],
            )?
            .z()
        })
    }
}

impl Haptics for AndroidHaptics {
    fn play(&self, cue: Cue) -> Result<(), Refusal> {
        if !self.device.vibrates {
            return Err(Refusal::Unsupported);
        }
        let way = way(cue, self.device.strengths).ok_or(Refusal::Unsupported)?;
        if !self.spacing.allows(cue, Instant::now()) {
            return Ok(());
        }
        let played = match way {
            Way::Constant(name) => {
                // False is also Android's word for "the person turned touch
                // feedback off", which is no failure.
                return self.constant(name).map(|_| ()).ok_or(Refusal::Failed);
            }
            Way::Wave(times, strengths) => self.wave(&times, &strengths),
            Way::Tick(strength, times, strengths) => {
                let ticked = self.java.ask(|env, services| {
                    env.call_method(
                        services,
                        jni_str!("tick"),
                        jni_sig!("(F)Z"),
                        &[strength.into()],
                    )?
                    .z()
                });
                if ticked == Some(true) {
                    ticked
                } else {
                    self.wave(&times, &strengths)
                }
            }
        };
        match played {
            Some(true) => Ok(()),
            // Without the permission, the view's constant still plays.
            Some(false) => match cue.android_constant() {
                Plays::System(name) => self.constant(name).map(|_| ()).ok_or(Refusal::Failed),
                _ => Err(Refusal::Undeclared),
            },
            None => Err(Refusal::Failed),
        }
    }
}
