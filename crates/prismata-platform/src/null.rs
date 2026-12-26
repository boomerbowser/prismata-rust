//! A platform whose answers a test writes (design 04 §5).

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use prismata_core::haptics::Cue;

use crate::capabilities::{Capabilities, System};
use crate::menus::{Chosen, Menu, SystemMenus};
use crate::service::{Answer, Haptics, Outcome, Panel, Platform, Refusal};
use crate::settings::{Notices, Settings, SystemSettings};

type Listeners = Rc<RefCell<Vec<(u64, Rc<dyn Fn()>)>>>;

/// Answers as it is told and remembers what it was asked. With nothing
/// written, it has no services at all, and every component must still work.
pub struct NullPlatform {
    capabilities: Cell<Capabilities>,
    settings: NullSettings,
    haptics: NullHaptics,
    answers: RefCell<VecDeque<Result<Outcome, Refusal>>>,
    opened: RefCell<Vec<Panel>>,
    waiting: RefCell<VecDeque<Answer>>,
    slow: Cell<bool>,
    menus: NullMenus,
}

#[derive(Default)]
struct NullSettings {
    now: Cell<SystemSettings>,
    listeners: Listeners,
    next: Cell<u64>,
}

#[derive(Default)]
struct NullHaptics {
    on: Cell<bool>,
    played: RefCell<Vec<Cue>>,
}

#[derive(Default)]
struct NullMenus {
    on: bool,
    bar: RefCell<Vec<Menu>>,
    chosen: RefCell<Option<Chosen>>,
}

impl Default for NullPlatform {
    fn default() -> Self {
        Self::new(Capabilities::none(System::Unknown))
    }
}

impl NullPlatform {
    /// A platform that says it has `capabilities`.
    #[must_use]
    pub fn new(capabilities: Capabilities) -> Self {
        let haptics = NullHaptics::default();
        haptics.on.set(capabilities.haptics);
        Self {
            capabilities: Cell::new(capabilities),
            settings: NullSettings::default(),
            haptics,
            answers: RefCell::default(),
            opened: RefCell::default(),
            waiting: RefCell::default(),
            slow: Cell::new(false),
            menus: NullMenus {
                on: capabilities.menu_bar,
                ..NullMenus::default()
            },
        }
    }

    /// Changes what the person set, and sends the notice.
    pub fn set(&self, settings: SystemSettings) {
        self.settings.now.set(settings);
        self.notice();
    }

    /// Sends a notice with nothing changed, as real systems do.
    pub fn notice(&self) {
        // A listener may stop itself, or start another, while it is told.
        let all: Vec<_> = self
            .settings
            .listeners
            .borrow()
            .iter()
            .map(|(_, f)| Rc::clone(f))
            .collect();
        for listener in all {
            listener();
        }
    }

    /// Changes the settings without the notice yet, or ever: a system that
    /// does not say.
    pub fn set_quietly(&self, settings: SystemSettings) {
        self.settings.now.set(settings);
    }

    /// The next panel comes back with `answer`. With none written, a panel the
    /// system has is cancelled.
    pub fn will_answer(&self, answer: Result<Outcome, Refusal>) {
        self.answers.borrow_mut().push_back(answer);
    }

    /// Panels wait for [`close`](Self::close) before they answer.
    pub fn slow_panels(&self) {
        self.slow.set(true);
    }

    /// Closes the panel that has been open longest. False if none is open.
    pub fn close(&self) -> bool {
        let Some(answer) = self.waiting.borrow_mut().pop_front() else {
            return false;
        };
        answer(self.next_answer());
        true
    }

    /// The panels asked for, in order.
    #[must_use]
    pub fn opened(&self) -> Vec<Panel> {
        self.opened.borrow().clone()
    }

    /// The cues that played, in order.
    #[must_use]
    pub fn played(&self) -> Vec<Cue> {
        self.haptics.played.borrow().clone()
    }

    /// The menus in the menu bar.
    #[must_use]
    pub fn menu_bar(&self) -> Vec<Menu> {
        self.menus.bar.borrow().clone()
    }

    /// Chooses the action `id` in the menu bar. False if nothing is there to
    /// hear it.
    pub fn choose(&self, id: u64) -> bool {
        let chosen = self.menus.chosen.borrow().clone();
        chosen.inspect(|told| told(id)).is_some()
    }

    fn next_answer(&self) -> Result<Outcome, Refusal> {
        self.answers
            .borrow_mut()
            .pop_front()
            .unwrap_or(Err(Refusal::Cancelled))
    }
}

impl Settings for NullSettings {
    fn read(&self) -> SystemSettings {
        self.now.get()
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        let id = self.next.get();
        self.next.set(id.wrapping_add(1));
        self.listeners.borrow_mut().push((id, notice.into()));
        let listeners = Rc::clone(&self.listeners);
        Notices::new(move || listeners.borrow_mut().retain(|(other, _)| *other != id))
    }
}

impl Haptics for NullHaptics {
    fn play(&self, cue: Cue) -> Result<(), Refusal> {
        if !self.on.get() {
            return Err(Refusal::Unsupported);
        }
        self.played.borrow_mut().push(cue);
        Ok(())
    }
}

impl SystemMenus for NullMenus {
    fn set(&self, menus: &[Menu], chosen: Chosen) -> Result<(), Refusal> {
        if !self.on {
            return Err(Refusal::Unsupported);
        }
        self.bar.replace(menus.to_vec());
        self.chosen.replace(Some(chosen));
        Ok(())
    }
}

impl Platform for NullPlatform {
    fn capabilities(&self) -> Capabilities {
        self.capabilities.get()
    }

    fn settings(&self) -> &dyn Settings {
        &self.settings
    }

    fn haptics(&self) -> &dyn Haptics {
        &self.haptics
    }

    fn menus(&self) -> &dyn SystemMenus {
        &self.menus
    }

    fn open(&self, panel: Panel, answer: Answer) {
        let has = self.capabilities.get().has(&panel);
        self.opened.borrow_mut().push(panel);
        if !has {
            answer(Err(Refusal::Unsupported));
        } else if self.slow.get() {
            self.waiting.borrow_mut().push_back(answer);
        } else {
            answer(self.next_answer());
        }
    }
}
