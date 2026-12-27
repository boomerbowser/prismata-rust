//! Linux'. Its input methods and its clipboard are winit's, and come next.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use prismata_platform::Platform;
use prismata_platform::linux::{LinuxPlatform, LinuxReader};
use prismata_text::Change;
use prismata_ui::field::{Clipboard, OwnClipboard};
use prismata_ui::input::PointerEvent;

use super::super::Common;
use crate::pane::Pane;

pub(in super::super) struct Bridge {
    platform: LinuxPlatform,
    reader: LinuxReader,
}

impl Bridge {
    #[allow(clippy::unnecessary_wraps, reason = "the other systems' may have none")]
    pub(in super::super) fn new(
        _: &Arc<dyn winit::window::Window>,
        pane: &Rc<RefCell<Pane>>,
        common: &Common,
    ) -> Option<Self> {
        let wake = || {
            let waken = Arc::clone(&common.waken);
            move || waken()
        };
        Some(Self {
            platform: LinuxPlatform::new("", wake()),
            reader: LinuxReader::new(pane.borrow().source(), wake()),
        })
    }

    pub(in super::super) fn platform(&self) -> &dyn Platform {
        &self.platform
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn clipboard(&self) -> Rc<dyn Clipboard> {
        Rc::new(OwnClipboard::default())
    }

    pub(in super::super) fn frame(&self, scale: f64) {
        self.reader.frame(scale);
    }

    pub(in super::super) fn focused(&self, focused: bool) {
        self.reader.focused(focused);
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn letters(&self, words: &str, pane: &Rc<RefCell<Pane>>) {
        let typing = pane.borrow().typing();
        typing.change(Change::Insert {
            words: words.to_owned(),
            over: None,
        });
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn touched(&self, _: &PointerEvent, _: bool) {}

    pub(in super::super) fn deliver(&self) {
        self.reader.deliver();
        self.platform.deliver();
    }
}
