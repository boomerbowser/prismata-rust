//! An Apple TV's remote, keyboard and `VoiceOver`.

use std::rc::{Rc, Weak};

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_ui_kit::UIPressType;
use prismata_platform::apple::TvBridge;
use prismata_platform::apple::tv::TvKeys;
use prismata_ui::{EventOutcome, InputEvent, Key, KeyEvent};

use super::super::Open;
use super::HostView;
use crate::app::Common;

struct Keys(Weak<Open>);

impl TvKeys for Keys {
    fn press(&self, button: UIPressType, down: bool) -> bool {
        let Some(open) = self.0.upgrade() else {
            return false;
        };
        let key = match button {
            UIPressType::Select => Key::Select,
            UIPressType::Menu => Key::Back,
            UIPressType::PlayPause => Key::PlayPause,
            UIPressType::UpArrow => Key::Up,
            UIPressType::DownArrow => Key::Down,
            UIPressType::LeftArrow => Key::Left,
            UIPressType::RightArrow => Key::Right,
            _ => return false,
        };
        // The system moves the focus by the arrows, but for what is held.
        let arrow = matches!(key, Key::Up | Key::Down | Key::Left | Key::Right);
        if arrow && !self.holds() {
            return false;
        }
        let event = KeyEvent::down(key).on_remote();
        let event = if down { event } else { event.up() };
        open.input(&InputEvent::Key(event)) == EventOutcome::Handled
    }

    fn holds(&self) -> bool {
        self.0
            .upgrade()
            .is_some_and(|open| open.pane.borrow().holds())
    }

    fn changed(&self) {
        if let Some(open) = self.0.upgrade() {
            open.poke();
        }
    }
}

pub(super) struct Bridge(TvBridge);

impl Bridge {
    pub(super) fn new(
        open: &Rc<Open>,
        view: &Retained<HostView>,
        _: &Common,
        main: MainThreadMarker,
    ) -> Self {
        let pane = open.pane.borrow();
        let keys = Rc::new(Keys(Rc::downgrade(open)));
        Self(TvBridge::new(
            view,
            pane.source(),
            pane.typing(),
            keys,
            main,
        ))
    }

    pub(super) fn frame(&self) {
        self.0.frame();
    }
}
