//! An iPhone's and an iPad's keyboard, clipboard and `VoiceOver`.

use std::rc::{Rc, Weak};

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_ui_kit::UIPress;
use prismata_platform::apple::touch_keyboard::TouchKeys;
use prismata_platform::apple::{AppleClipboard, TouchKeyboard, TouchReader};
use prismata_ui::{EventOutcome, InputEvent};

use super::super::Open;
use super::{HostView, hands};
use crate::app::Common;

struct Keys(Weak<Open>, MainThreadMarker);

impl TouchKeys for Keys {
    fn press(&self, press: &UIPress, down: bool) -> bool {
        let Some(open) = self.0.upgrade() else {
            return false;
        };
        let Some(event) = hands::press(press, down, self.1) else {
            return false;
        };
        open.input(&InputEvent::Key(event)) == EventOutcome::Handled
    }

    fn changed(&self) {
        if let Some(open) = self.0.upgrade() {
            open.poke();
        }
    }
}

pub(super) struct Bridge {
    keyboard: TouchKeyboard,
    reader: Rc<TouchReader>,
}

impl Bridge {
    pub(super) fn new(
        open: &Rc<Open>,
        view: &Retained<HostView>,
        _: &Common,
        main: MainThreadMarker,
    ) -> Self {
        let pane = open.pane.borrow();
        pane.set_clipboard(Rc::new(AppleClipboard::new()));
        let whose = Rc::downgrade(open);
        let changed: Rc<dyn Fn()> = Rc::new(move || {
            if let Some(open) = whose.upgrade() {
                open.poke();
            }
        });
        let reader = Rc::new(TouchReader::new(view, pane.source(), &changed, main));
        let keys = Rc::new(Keys(Rc::downgrade(open), view.mtm()));
        let keyboard = TouchKeyboard::new(view, pane.typing(), keys, Rc::clone(&reader), main);
        Self { keyboard, reader }
    }

    pub(super) fn frame(&self) {
        self.keyboard.frame();
        self.reader.frame();
    }
}
