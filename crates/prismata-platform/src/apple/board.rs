//! The clipboard that every application on an Apple device shares.

use objc2::rc::Retained;
#[cfg(target_os = "macos")]
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;
#[cfg(target_os = "ios")]
use objc2_ui_kit::UIPasteboard;
use prismata_text::typing::Clipboard;

#[cfg(target_os = "macos")]
type Board = NSPasteboard;
#[cfg(target_os = "ios")]
type Board = UIPasteboard;

/// The system's clipboard, for the words of a field.
///
/// An iPhone asks the person before an application reads what another one
/// copied, unless they chose Paste from the system's own menu.
#[derive(Debug)]
pub struct AppleClipboard(Retained<Board>);

impl AppleClipboard {
    /// The one that every application shares.
    #[must_use]
    pub fn new() -> Self {
        Self(Board::generalPasteboard())
    }

    /// Another one, as for something that is only passed on within an
    /// application.
    #[must_use]
    pub fn on(board: Retained<Board>) -> Self {
        Self(board)
    }
}

impl Default for AppleClipboard {
    fn default() -> Self {
        Self::new()
    }
}

impl Clipboard for AppleClipboard {
    #[cfg(target_os = "macos")]
    #[allow(unsafe_code, reason = "the name of a kind of thing on it")]
    fn words(&self) -> Option<String> {
        // SAFETY: a constant of every macOS.
        let words = self.0.stringForType(unsafe { NSPasteboardTypeString });
        words.map(|w| w.to_string())
    }

    #[cfg(target_os = "ios")]
    #[allow(unsafe_code, reason = "a call that the bindings do not vouch for")]
    fn words(&self) -> Option<String> {
        // SAFETY: it gives a string or nil, and may ask the person first.
        unsafe { self.0.string() }.map(|w| w.to_string())
    }

    #[cfg(target_os = "macos")]
    #[allow(unsafe_code, reason = "the name of a kind of thing on it")]
    fn put(&self, words: &str) {
        self.0.clearContents();
        // SAFETY: a constant of every macOS.
        let kind = unsafe { NSPasteboardTypeString };
        self.0.setString_forType(&NSString::from_str(words), kind);
    }

    #[cfg(target_os = "ios")]
    #[allow(unsafe_code, reason = "a call that the bindings do not vouch for")]
    fn put(&self, words: &str) {
        // SAFETY: it takes a string, and copies it.
        unsafe { self.0.setString(Some(&NSString::from_str(words))) };
    }
}
