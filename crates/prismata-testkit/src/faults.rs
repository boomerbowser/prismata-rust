//! Faults a test puts in the way (design 09 §3, §5).
//!
//! A [`FaultPlatform`] answers as [`NullPlatform`](prismata_platform::NullPlatform)
//! does, and its services may be told to refuse: a haptic that fails, a menu bar
//! that will not take the menus, a panel the person refuses. A [`PanicLog`] holds
//! a [`Guard`] that contains a callback's panic instead of letting it through, and
//! keeps what it reported.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use prismata_core::haptics::Cue;
use prismata_platform::capabilities::Capabilities;
use prismata_platform::menus::{Chosen, Menu, SystemMenus};
use prismata_platform::service::{Answer, Haptics, Outcome, Panel, Platform, Refusal};
use prismata_platform::settings::{Settings, SystemSettings};
use prismata_platform::{NullPlatform, System};
use prismata_ui::{Guard, OnPanic};

/// A platform whose services may be told to refuse, on top of everything
/// [`NullPlatform`] does.
///
/// With no fault written, it behaves exactly as [`NullPlatform`] does. A refusal
/// waits for the next call of its service; a service the capabilities say is
/// absent still answers [`Refusal::Unsupported`] first, and keeps the refusal
/// for when the service is there.
pub struct FaultPlatform {
    inner: NullPlatform,
    haptics: FaultHaptics,
    menus: FaultMenus,
}

impl Default for FaultPlatform {
    fn default() -> Self {
        Self::new(Capabilities::none(System::Unknown))
    }
}

impl FaultPlatform {
    /// A platform that says it has `capabilities`, and refuses nothing yet.
    #[must_use]
    pub fn new(capabilities: Capabilities) -> Self {
        let haptics = FaultHaptics {
            on: capabilities.haptics,
            ..FaultHaptics::default()
        };
        let menus = FaultMenus {
            on: capabilities.menu_bar,
            ..FaultMenus::default()
        };
        Self {
            inner: NullPlatform::new(capabilities),
            haptics,
            menus,
        }
    }

    /// Changes what the person set, and sends the notice.
    pub fn set(&self, settings: SystemSettings) {
        self.inner.set(settings);
    }

    /// Sends a notice with nothing changed, as real systems do.
    pub fn notice(&self) {
        self.inner.notice();
    }

    /// Changes the settings without the notice yet, or ever.
    pub fn set_quietly(&self, settings: SystemSettings) {
        self.inner.set_quietly(settings);
    }

    /// The next panel comes back with `answer`.
    pub fn will_answer(&self, answer: Result<Outcome, Refusal>) {
        self.inner.will_answer(answer);
    }

    /// The next panel the system has is refused with `why`.
    pub fn refuse_panel(&self, why: Refusal) {
        self.inner.will_answer(Err(why));
    }

    /// The next haptic is refused with `why`. Where the system has no haptics,
    /// it still answers [`Refusal::Unsupported`].
    pub fn refuse_haptic(&self, why: Refusal) {
        self.haptics.refusals.borrow_mut().push_back(why);
    }

    /// The next menu bar update is refused with `why`. Where the system has no
    /// menu bar, it still answers [`Refusal::Unsupported`].
    pub fn refuse_menu(&self, why: Refusal) {
        self.menus.refusals.borrow_mut().push_back(why);
    }

    /// Panels wait for [`close`](Self::close) before they answer.
    pub fn slow_panels(&self) {
        self.inner.slow_panels();
    }

    /// Closes the panel that has been open longest. False if none is open.
    pub fn close(&self) -> bool {
        self.inner.close()
    }

    /// The panels asked for, in order.
    #[must_use]
    pub fn opened(&self) -> Vec<Panel> {
        self.inner.opened()
    }

    /// The cues that played, in order: those that were not refused.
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
        match chosen {
            Some(told) => {
                told(id);
                true
            }
            None => false,
        }
    }
}

impl Platform for FaultPlatform {
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }

    fn settings(&self) -> &dyn Settings {
        self.inner.settings()
    }

    fn haptics(&self) -> &dyn Haptics {
        &self.haptics
    }

    fn menus(&self) -> &dyn SystemMenus {
        &self.menus
    }

    fn open(&self, panel: Panel, answer: Answer) {
        self.inner.open(panel, answer);
    }
}

#[derive(Default)]
struct FaultHaptics {
    on: bool,
    refusals: RefCell<VecDeque<Refusal>>,
    played: RefCell<Vec<Cue>>,
}

impl Haptics for FaultHaptics {
    fn play(&self, cue: Cue) -> Result<(), Refusal> {
        if !self.on {
            return Err(Refusal::Unsupported);
        }
        if let Some(why) = self.refusals.borrow_mut().pop_front() {
            return Err(why);
        }
        self.played.borrow_mut().push(cue);
        Ok(())
    }
}

#[derive(Default)]
struct FaultMenus {
    on: bool,
    refusals: RefCell<VecDeque<Refusal>>,
    bar: RefCell<Vec<Menu>>,
    chosen: RefCell<Option<Chosen>>,
}

impl SystemMenus for FaultMenus {
    fn set(&self, menus: &[Menu], chosen: Chosen) -> Result<(), Refusal> {
        if !self.on {
            return Err(Refusal::Unsupported);
        }
        if let Some(why) = self.refusals.borrow_mut().pop_front() {
            return Err(why);
        }
        self.bar.replace(menus.to_vec());
        self.chosen.replace(Some(chosen));
        Ok(())
    }
}

/// A guard that contains the application's panics, and what it reported.
///
/// [`guard`](Self::guard) is a [`Guard`] with [`OnPanic::Contain`] that pushes
/// each panic's words here. The screen keeps its last good tree; the test reads
/// [`reports`](Self::reports) to see that the panic happened and what it said.
#[derive(Debug, Clone, Default)]
pub struct PanicLog {
    reports: Rc<RefCell<Vec<String>>>,
}

impl PanicLog {
    /// An empty log.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A guard that contains a panic and reports it to this log.
    #[must_use]
    pub fn guard(&self) -> Guard {
        let log = Rc::clone(&self.reports);
        Guard::new(OnPanic::Contain).reporting(move |words| {
            log.borrow_mut().push(words.to_owned());
        })
    }

    /// What was reported, in order, since the log was made or last cleared.
    #[must_use]
    pub fn reports(&self) -> Vec<String> {
        self.reports.borrow().clone()
    }

    /// Empties the log, and is what was in it.
    #[must_use]
    pub fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.reports.borrow_mut())
    }

    /// How many panics were reported.
    #[must_use]
    pub fn len(&self) -> usize {
        self.reports.borrow().len()
    }

    /// Whether nothing was reported.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.reports.borrow().is_empty()
    }
}
