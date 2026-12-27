//! Linux', on Wayland and on X11. Its input methods and its clipboard are winit's.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use prismata_platform::Platform;
use prismata_platform::linux::{LinuxPlatform, LinuxReader};
use prismata_text::{Change, Typing};
use prismata_ui::field::Clipboard;
use prismata_ui::input::PointerEvent;
use raw_window_handle::RawWindowHandle;
use winit::data_transfer::{DataTransferSendBuilder, TypeHint, TypedData};
use winit::event::Ime;
use winit::event_loop::ActiveEventLoop;

use super::super::Common;
use super::super::typist::Typist;
use crate::pane::Pane;

/// The desktop's clipboard. It answers in its own time, and a field wants an
/// answer at once: so a field is told that there is nothing, and the words are
/// typed into it as they come.
#[derive(Debug, Default)]
struct Board {
    /// What was copied, and is not offered yet.
    copied: RefCell<Option<String>>,
    /// The desktop did not take what was copied, and so it stays here. winit's
    /// beta has no clipboard on Wayland for a seat without a mouse.
    kept: RefCell<Option<String>>,
    wanted: Cell<bool>,
}

impl Clipboard for Board {
    fn words(&self) -> Option<String> {
        self.wanted.set(true);
        None
    }

    fn put(&self, words: &str) {
        *self.copied.borrow_mut() = Some(words.to_owned());
    }
}

pub(in super::super) struct Bridge {
    window: Arc<dyn winit::window::Window>,
    platform: LinuxPlatform,
    reader: LinuxReader,
    typing: Rc<dyn Typing>,
    typist: RefCell<Typist>,
    board: Rc<Board>,
    /// The field that something is to be pasted into.
    pastes: Cell<Option<u64>>,
}

impl Bridge {
    pub(in super::super) fn new(
        window: &Arc<dyn winit::window::Window>,
        pane: &Rc<RefCell<Pane>>,
        common: &Common,
    ) -> Option<Self> {
        let wake = || {
            let waken = Arc::clone(&common.waken);
            move || waken()
        };
        // The portals name a window so. A Wayland window has a name only once it
        // was exported, and a panel stands by itself without.
        let handle = window.rwh_06_window_handle().window_handle().ok()?;
        let name = match handle.as_raw() {
            RawWindowHandle::Xlib(x) => format!("x11:{:x}", x.window),
            RawWindowHandle::Xcb(x) => format!("x11:{:x}", x.window),
            _ => String::new(),
        };
        let pane = pane.borrow();
        Some(Self {
            window: Arc::clone(window),
            platform: LinuxPlatform::new(&name, wake()),
            reader: LinuxReader::new(pane.source(), wake()),
            typing: pane.typing(),
            typist: RefCell::default(),
            board: Rc::default(),
            pastes: Cell::new(None),
        })
    }

    pub(in super::super) fn platform(&self) -> &dyn Platform {
        &self.platform
    }

    pub(in super::super) fn clipboard(&self) -> Rc<dyn Clipboard> {
        Rc::clone(&self.board) as _
    }

    pub(in super::super) fn frame(&self, scale: f64) {
        for request in self.typist.borrow_mut().frame(&*self.typing) {
            // Where there is no input method, the keys still write.
            let _ = self.window.request_ime_update(request);
        }
        self.reader.frame(scale);
    }

    pub(in super::super) fn focused(&self, focused: bool) {
        self.reader.focused(focused);
    }

    pub(in super::super) fn letters(&self, words: &str, _: &Rc<RefCell<Pane>>) {
        self.typing.change(Change::Insert {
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

    /// What an input method does.
    pub(in super::super) fn hears(&self, event: &Ime) {
        Typist::hears(event, &*self.typing);
    }

    /// Offers what was copied, and asks for what is to be pasted. Only the event
    /// loop can do either.
    pub(in super::super) fn exchange(&self, events: &dyn ActiveEventLoop) {
        if let Some(words) = self.board.copied.take() {
            let offer = DataTransferSendBuilder::new(words.clone())
                .with_type(TypeHint::Plaintext, |words: &String, _| Some(words.clone()));
            let taken = events.set_clipboard(Box::new(offer)).is_ok();
            *self.board.kept.borrow_mut() = (!taken).then_some(words);
        }
        if self.board.wanted.take() {
            let asked = events.clipboard().ok().flatten();
            let asked = asked.map(|id| events.fetch_data_transfer(id, &TypeHint::Plaintext));
            if matches!(asked, Some(Ok(_))) {
                self.pastes.set(self.typing.standing().map(|s| s.field));
            } else if let Some(words) = self.board.kept.borrow().clone() {
                // Only where the desktop has nothing: what another program copied
                // since is the newer.
                self.typing.change(Change::Insert { words, over: None });
            }
        }
    }

    /// What was asked for has come.
    pub(in super::super) fn received(&self, value: &dyn TypedData) {
        // The person may have gone on to another field meanwhile.
        let into = self.pastes.take();
        let still = self.typing.standing().map(|s| s.field);
        if into.is_some()
            && into == still
            && let Ok(words) = value.try_as_string()
        {
            self.typing.change(Change::Insert { words, over: None });
        }
    }
}
