//! A Mac's.
//!
//! While a field has the focus the keyboard's own view has the keys, and winit
//! hears nothing of them. So they are put in the library's words here, too.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView};
use prismata_platform::Platform;
use prismata_platform::apple::keyboard::MacKeys;
use prismata_platform::apple::{AppleClipboard, MacKeyboard, MacPlatform, MacReader};
use prismata_text::Change;
use prismata_ui::InputEvent;
use prismata_ui::field::Clipboard;
use prismata_ui::input::{Key, KeyEvent, Modifiers, PointerEvent};
use raw_window_handle::RawWindowHandle;

use super::super::Common;
use crate::pane::Pane;
use crate::task::Waken;

struct Keys {
    pane: Rc<RefCell<Pane>>,
    waken: Waken,
    start: Instant,
}

impl MacKeys for Keys {
    fn key(&self, event: &NSEvent, means: Option<Change>) {
        if let Ok(pane) = self.pane.try_borrow() {
            let event = said(event);
            let at = self.start.elapsed();
            let _ = match means {
                Some(means) => pane.input_meaning(event, means, at),
                None => pane.input(&InputEvent::Key(event), at),
            };
        }
        (self.waken)();
    }

    fn changed(&self) {
        (self.waken)();
    }
}

/// Where `AppKit` puts the keys that write nothing, among the letters.
const KEYS: std::ops::RangeInclusive<char> = '\u{f700}'..='\u{f8ff}';

/// A key of `AppKit`'s. Its numbers are those of the keys' places, which every
/// Mac's keyboard shares.
fn said(event: &NSEvent) -> KeyEvent {
    let code = event.keyCode();
    let flags = event.modifierFlags();
    let has = |flag| flags.contains(flag);
    let key = match code {
        36 | 76 => Key::Enter,
        48 => Key::Tab,
        51 => Key::Backspace,
        53 => Key::Escape,
        115 => Key::Home,
        116 => Key::PageUp,
        117 => Key::Delete,
        119 => Key::End,
        121 => Key::PageDown,
        123 => Key::Left,
        124 => Key::Right,
        125 => Key::Down,
        126 => Key::Up,
        122 => Key::Function(1),
        120 => Key::Function(2),
        99 => Key::Function(3),
        118 => Key::Function(4),
        96 => Key::Function(5),
        97 => Key::Function(6),
        98 => Key::Function(7),
        100 => Key::Function(8),
        101 => Key::Function(9),
        109 => Key::Function(10),
        103 => Key::Function(11),
        111 => Key::Function(12),
        _ => {
            let letters = event.charactersIgnoringModifiers();
            let letters = letters.map_or_default(|l| l.to_string());
            let mut letters = letters.chars();
            match (letters.next(), letters.next()) {
                (Some(letter), None) if !letter.is_control() && !KEYS.contains(&letter) => {
                    Key::Char(letter)
                }
                _ => Key::Other,
            }
        }
    };
    let down = event.r#type() == NSEventType::KeyDown;
    KeyEvent {
        key,
        code: Some(code),
        down,
        repeat: down && event.isARepeat(),
        with: Modifiers {
            shift: has(NSEventModifierFlags::Shift),
            control: has(NSEventModifierFlags::Control),
            alt: has(NSEventModifierFlags::Option),
            meta: has(NSEventModifierFlags::Command),
        },
        remote: false,
    }
}

pub(in super::super) struct Bridge {
    platform: MacPlatform,
    keyboard: MacKeyboard,
    reader: MacReader,
}

impl Bridge {
    pub(in super::super) fn new(
        window: &Arc<dyn winit::window::Window>,
        pane: &Rc<RefCell<Pane>>,
        common: &Common,
    ) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let handle = window.rwh_06_window_handle().window_handle().ok()?;
        let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
            return None;
        };
        let view: NonNull<NSView> = handle.ns_view.cast();
        #[allow(unsafe_code, reason = "winit gives its view by its pointer")]
        // SAFETY: winit's own live view, on the main thread, for as long as the
        // window, which is there throughout this function. The bridges below hold
        // it by themselves.
        let view = unsafe { view.as_ref() };
        let (typing, source) = {
            let pane = pane.borrow();
            (pane.typing(), pane.source())
        };
        let keys = Rc::new(Keys {
            pane: Rc::clone(pane),
            waken: Arc::clone(&common.waken),
            start: common.start,
        });
        let waken = Arc::clone(&common.waken);
        let changed: Rc<dyn Fn()> = Rc::new(move || waken());
        Some(Self {
            platform: MacPlatform::new()?,
            keyboard: MacKeyboard::new(view, typing, keys, main),
            reader: MacReader::new(view, source, &changed, main),
        })
    }

    pub(in super::super) fn platform(&self) -> &dyn Platform {
        &self.platform
    }

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn clipboard(&self) -> Rc<dyn Clipboard> {
        Rc::new(AppleClipboard::new())
    }

    pub(in super::super) fn frame(&self, _: f64) {
        self.keyboard.frame();
        self.reader.frame();
    }

    pub(in super::super) fn focused(&self, focused: bool) {
        self.reader.focused(focused);
    }

    /// The keyboard's own view writes, whenever there is a field to write in.
    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn letters(&self, _: &str, _: &Rc<RefCell<Pane>>) {}

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn touched(&self, _: &PointerEvent, _: bool) {}

    #[allow(clippy::unused_self, reason = "the other systems' need it")]
    pub(in super::super) fn deliver(&self) {}
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test: it may panic")]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::Duration;

    use objc2::rc::Retained;
    use objc2_foundation::{NSPoint, NSString};
    use prismata_core::preferences::Preferences;
    use prismata_ui::basic::column;
    use prismata_ui::field::field;
    use prismata_ui::{AnyView, Fonts, Guard, OnPanic, View};

    use super::*;
    use crate::pane::Extent;
    use crate::task::Proxy;

    fn event(code: u16, letters: &str, flags: NSEventModifierFlags) -> Retained<NSEvent> {
        let letters = NSString::from_str(letters);
        NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            NSEventType::KeyDown, NSPoint::new(0.0, 0.0), flags, 0.0, 0, None, &letters, &letters, false, code,
        )
        .unwrap()
    }

    #[test]
    fn a_key_of_the_macs_is_the_librarys() {
        let plain = NSEventModifierFlags::empty();
        let of = |code, letters, flags| said(&event(code, letters, flags));
        assert_eq!(of(48, "\t", plain).key, Key::Tab);
        assert_eq!(of(53, "\u{1b}", plain).key, Key::Escape);
        assert_eq!(of(0, "a", plain).key, Key::Char('a'));
        // A key of the keypad that writes nothing the library knows.
        assert_eq!(of(71, "\u{f739}", plain).key, Key::Other);
        let command = of(
            8,
            "c",
            NSEventModifierFlags::Command | NSEventModifierFlags::Shift,
        );
        assert_eq!(command.key, Key::Char('c'));
        assert!(command.with.meta && command.with.shift && !command.with.control);
        assert!(command.down && !command.repeat);
    }

    /// While a field has the focus winit hears no key, and Tab still leaves it.
    #[test]
    fn tab_leaves_a_field_and_a_meaning_is_the_fields() {
        let waken: Waken = {
            let count = AtomicU32::new(0);
            Arc::new(move || {
                count.fetch_add(1, Ordering::SeqCst);
            })
        };
        let describe = |s: &mut (String, String)| -> AnyView<(String, String)> {
            let one = field(&s.0, |s: &mut (String, String), w| w.clone_into(&mut s.0));
            let two = field(&s.1, |s: &mut (String, String), w| w.clone_into(&mut s.1));
            column((one, two)).any()
        };
        let mut pane = Pane::new(
            Default::default(),
            describe,
            Preferences::defaults(),
            super::super::super::KIND,
            Rc::new(Fonts::bundled()),
            Proxy::new(Arc::clone(&waken)),
            Guard::new(OnPanic::Propagate),
        );
        pane.resize(Extent {
            width: 300.0,  // lint-tokens: allow(a test's own number)
            height: 200.0, // lint-tokens: allow(a test's own number)
            scale: 1.0,
        });
        pane.frame(Duration::ZERO, &mut |_: &crate::Picture<'_>| {});
        let typing = pane.typing();
        let keys = Keys {
            pane: Rc::new(RefCell::new(pane)),
            waken,
            start: Instant::now(),
        };
        let plain = NSEventModifierFlags::empty();
        keys.key(&event(48, "\t", plain), None);
        let first = typing.standing().unwrap().field;
        typing.change(Change::Insert {
            words: "Tea".into(),
            over: None,
        });
        // The Mac says what the key means, and the field does that.
        let back = Change::Erase(prismata_text::Erase::Back);
        keys.key(&event(51, "\u{7f}", plain), Some(back));
        assert_eq!(typing.words(0..9), "Te");
        // One that only the Mac has a meaning for.
        let control = NSEventModifierFlags::Control;
        let back = Change::Erase(prismata_text::Erase::Back);
        keys.key(&event(4, "h", control), Some(back));
        assert_eq!(typing.words(0..9), "T");
        keys.key(&event(48, "\t", plain), None);
        assert_ne!(typing.standing().unwrap().field, first);
        // One that comes while the window is at work does no harm.
        let busy = keys.pane.borrow_mut();
        keys.key(&event(48, "\t", plain), None);
        drop(busy);
    }
}
