//! Windows'.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use prismata_platform::Platform;
use prismata_platform::windows::{
    WindowsClipboard, WindowsKeyboard, WindowsPlatform, WindowsReader,
};
use prismata_ui::field::Clipboard;
use prismata_ui::input::{PointerEvent, PointerKind};
use raw_window_handle::RawWindowHandle;

use super::super::Common;
use crate::pane::Pane;

pub(in super::super) struct Bridge {
    window: isize,
    platform: WindowsPlatform,
    keyboard: WindowsKeyboard,
    reader: WindowsReader,
}

impl Bridge {
    pub(in super::super) fn new(
        window: &Arc<dyn winit::window::Window>,
        pane: &Rc<RefCell<Pane>>,
        common: &Common,
    ) -> Option<Self> {
        let handle = window.rwh_06_window_handle().window_handle().ok()?;
        let RawWindowHandle::Win32(handle) = handle.as_raw() else {
            return None;
        };
        let window = handle.hwnd.get();
        let (typing, source) = {
            let pane = pane.borrow();
            (pane.typing(), pane.source())
        };
        let waken = Arc::clone(&common.waken);
        let changed: Rc<dyn Fn()> = Rc::new(move || waken());
        Some(Self {
            window,
            platform: WindowsPlatform::new(window).ok()?,
            keyboard: WindowsKeyboard::new(window, typing, Rc::clone(&changed)).ok()?,
            reader: WindowsReader::new(window, source, &changed).ok()?,
        })
    }

    pub(in super::super) fn platform(&self) -> &dyn Platform {
        &self.platform
    }

    pub(in super::super) fn clipboard(&self) -> Rc<dyn Clipboard> {
        Rc::new(WindowsClipboard::new(self.window))
    }

    pub(in super::super) fn frame(&self, _: f64) {
        self.keyboard.frame();
        self.reader.frame();
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn focused(&self, _: bool) {}

    /// What a key writes, where no keyboard of Text Services had it.
    pub(in super::super) fn letters(&self, words: &str, _: &Rc<RefCell<Pane>>) {
        for unit in words.encode_utf16() {
            self.keyboard.letter(unit);
        }
    }

    /// A finger or a pen in a field brings the keyboard on the screen.
    pub(in super::super) fn touched(&self, event: &PointerEvent, up: bool) {
        if up && event.kind != PointerKind::Mouse {
            self.keyboard.touched();
        }
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn deliver(&self) {}
}
