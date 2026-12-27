//! Linux (design 04 §4), through the desktop's portals, which answer an
//! application in a sandbox and one outside it alike.
//!
//! Portals answer on D-Bus in their own time, and Linux has no main thread
//! that every toolkit shares. So this works on threads of its own, calls the
//! application's `wake` when something is ready, and hands it over in
//! [`LinuxPlatform::deliver`].

mod bus;
mod panels;
mod reader;
mod settings;

pub use reader::LinuxReader;

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use prismata_core::haptics::Cue;

use crate::capabilities::{Capabilities, System};
use crate::menus::{Chosen, Menu, SystemMenus};
use crate::service::{Answer, Haptics, Outcome, Panel, Platform, Refusal};
use crate::settings::{Notices, Settings, SystemSettings};

/// What a thread of this library brings to the application's.
enum Brought {
    /// A setting may have changed.
    Notice,
    /// A panel closed.
    Reply(u64, Result<Outcome, Refusal>),
}

/// The way from this library's threads to the application's.
struct Home {
    brought: Mutex<Vec<Brought>>,
    wake: Box<dyn Fn() + Send + Sync>,
}

impl Home {
    fn bring(&self, what: Brought) {
        self.brought
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(what);
        (self.wake)();
    }
}

type Listeners = Rc<RefCell<HashMap<u64, Rc<dyn Fn()>>>>;

/// A Linux desktop's services, for one window.
pub struct LinuxPlatform {
    home: Arc<Home>,
    window: String,
    desktop: settings::Desktop,
    listeners: Listeners,
    waiting: RefCell<HashMap<u64, Answer>>,
    next: RefCell<u64>,
}

impl core::fmt::Debug for LinuxPlatform {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("LinuxPlatform")
            .field("window", &self.window)
            .finish_non_exhaustive()
    }
}

impl LinuxPlatform {
    /// The services for a window, named as the portals name one: `x11:` and
    /// its number in hexadecimal, `wayland:` and its exported handle, or
    /// nothing, and then a panel stands on its own.
    ///
    /// `wake` is called on another thread whenever something is ready. It asks
    /// the application's own loop to call [`deliver`](Self::deliver).
    #[must_use]
    pub fn new(window: &str, wake: impl Fn() + Send + Sync + 'static) -> Self {
        let home = Arc::new(Home {
            brought: Mutex::default(),
            wake: Box::new(wake),
        });
        Self {
            desktop: settings::Desktop::watch(&home),
            home,
            window: window.to_owned(),
            listeners: Rc::default(),
            waiting: RefCell::default(),
            next: RefCell::default(),
        }
    }

    /// Hands over what is ready: notices, and the answers of panels that have
    /// closed. For the application's own thread, whenever `wake` was called.
    pub fn deliver(&self) {
        let brought = std::mem::take(
            &mut *self
                .home
                .brought
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        for what in brought {
            match what {
                Brought::Notice => {
                    // A listener may stop itself while it is told.
                    let all: Vec<_> = self.listeners.borrow().values().cloned().collect();
                    for one in all {
                        one();
                    }
                }
                Brought::Reply(ticket, reply) => {
                    let answer = self.waiting.borrow_mut().remove(&ticket);
                    if let Some(answer) = answer {
                        answer(reply);
                    }
                }
            }
        }
    }

    fn ticket(&self) -> u64 {
        let mut next = self.next.borrow_mut();
        *next = next.wrapping_add(1);
        *next
    }
}

impl Platform for LinuxPlatform {
    fn capabilities(&self) -> Capabilities {
        let has = self.desktop.offers();
        Capabilities {
            system: System::Linux,
            // Every distribution counts in its own way.
            major: None,
            // A touchpad's are not passed through to an application yet, and
            // a controller's come with controllers (F-11).
            haptics: false,
            open_file: has.files,
            save_file: has.files,
            choose_folder: has.files,
            choose_photos: has.files,
            share: has.open,
            print: has.print,
            notify: has.notify,
            confirm_person: false,
            menu_bar: false,
        }
    }

    fn settings(&self) -> &dyn Settings {
        self
    }

    fn haptics(&self) -> &dyn Haptics {
        self
    }

    fn menus(&self) -> &dyn SystemMenus {
        self
    }

    fn open(&self, panel: Panel, answer: Answer) {
        if !self.capabilities().has(&panel) {
            return answer(Err(Refusal::Unsupported));
        }
        if matches!(panel, Panel::LeaveToNotify) {
            // The portal asks nobody: a person turns an application's notices
            // off, and it is not told.
            return answer(Ok(Outcome::Done));
        }
        let ticket = self.ticket();
        self.waiting.borrow_mut().insert(ticket, answer);
        let (home, window) = (Arc::clone(&self.home), self.window.clone());
        let started = std::thread::Builder::new()
            .name("prismata-panel".into())
            .spawn(move || {
                let reply = panels::ask(&panel, &window);
                home.bring(Brought::Reply(ticket, reply));
            });
        if started.is_err() {
            self.home
                .bring(Brought::Reply(ticket, Err(Refusal::Failed)));
        }
    }
}

/// The language of a locale's name, as `ja_JP.UTF-8`. `C` is no language.
fn named(locale: &str) -> Option<String> {
    let (name, script) = locale.split_once('@').unwrap_or((locale, ""));
    let name = name.split('.').next().unwrap_or(name);
    if matches!(name, "" | "C" | "POSIX") {
        return None;
    }
    let (language, place) = name.split_once('_').unwrap_or((name, ""));
    let script = match script {
        "latin" => "Latn",
        "cyrillic" => "Cyrl",
        _ => "",
    };
    let parts = [language, script, place];
    let parts: Vec<_> = parts.into_iter().filter(|p| !p.is_empty()).collect();
    Some(parts.join("-"))
}

impl Settings for LinuxPlatform {
    fn read(&self) -> SystemSettings {
        self.desktop.settings()
    }

    fn language(&self) -> Option<String> {
        // The first that is set is the one, as every program there has it.
        let set = ["LC_ALL", "LC_MESSAGES", "LANG"].map(|name| std::env::var(name).ok());
        let set = set.into_iter().flatten().find(|value| !value.is_empty())?;
        // This one is a list, and counts where there is any language at all.
        let list = std::env::var("LANGUAGE").ok();
        let first = list.as_deref().and_then(|all| all.split(':').next());
        let first = first.filter(|first| !first.is_empty());
        named(&set).and_then(|language| first.and_then(named).or(Some(language)))
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        let id = self.ticket();
        self.listeners.borrow_mut().insert(id, notice.into());
        let listeners = Rc::clone(&self.listeners);
        Notices::new(move || {
            listeners.borrow_mut().remove(&id);
        })
    }
}

impl Haptics for LinuxPlatform {
    fn play(&self, _: Cue) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}

/// The menu bar is drawn in the window, where the component draws it.
impl SystemMenus for LinuxPlatform {
    fn set(&self, _: &[Menu], _: Chosen) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}

#[cfg(test)]
mod tests {
    use super::named;

    #[test]
    fn a_locale_names_its_language() {
        let is = |locale: &str| named(locale);
        assert_eq!(is("ja_JP.UTF-8").as_deref(), Some("ja-JP"));
        assert_eq!(is("de").as_deref(), Some("de"));
        assert_eq!(is("sr_RS.UTF-8@latin").as_deref(), Some("sr-Latn-RS"));
        assert_eq!(is("ca_ES@valencia").as_deref(), Some("ca-ES"));
        for none in ["C", "C.UTF-8", "POSIX", ""] {
            assert_eq!(is(none), None);
        }
    }
}
