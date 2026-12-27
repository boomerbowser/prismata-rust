//! Windows' clipboard, for words.

use prismata_text::typing::Clipboard;
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::core::Result;

/// `CF_UNICODETEXT`.
const WORDS: u32 = 13;

/// The clipboard of Windows, for one window.
#[derive(Debug, Clone, Copy)]
pub struct WindowsClipboard(HWND);

impl WindowsClipboard {
    /// The clipboard, asked for by `window`, an `HWND` of this thread.
    #[must_use]
    pub fn new(window: isize) -> Self {
        Self(HWND(window as *mut core::ffi::c_void))
    }

    /// Has it open for a moment. Another application may have it, and lets go
    /// soon.
    #[allow(unsafe_code, reason = "the clipboard's own calls")]
    fn open<T>(self, use_it: impl FnOnce() -> Result<T>) -> Option<T> {
        const TRIES: u32 = 5;
        // SAFETY: a window of this thread. It is closed again below, and only
        // where it opened.
        let opened = (0..TRIES).any(|at| {
            std::thread::sleep(std::time::Duration::from_millis(u64::from(at)));
            unsafe { OpenClipboard(Some(self.0)) }.is_ok()
        });
        if !opened {
            return None;
        }
        let did = use_it();
        // SAFETY: as above.
        let _ = unsafe { CloseClipboard() };
        did.ok()
    }
}

#[allow(unsafe_code, reason = "the clipboard's own memory")]
impl Clipboard for WindowsClipboard {
    fn words(&self) -> Option<String> {
        self.open(|| {
            // SAFETY: the clipboard is open, and what it gives is its own until it
            // closes. It is read no further than it is long, and only up to its end.
            unsafe {
                let held = HGLOBAL(GetClipboardData(WORDS)?.0);
                let from: *const u16 = GlobalLock(held).cast_const().cast();
                if from.is_null() {
                    return Err(windows::core::Error::from_thread());
                }
                // Two bytes to a letter.
                let most = GlobalSize(held) >> 1;
                let units = std::slice::from_raw_parts(from, most);
                let end = units.iter().position(|unit| *unit == 0).unwrap_or(most);
                let words = String::from_utf16_lossy(units.get(..end).unwrap_or_default());
                let _ = GlobalUnlock(held);
                // Windows ends a line with two letters, and the library with one.
                Ok(words.replace("\r\n", "\n"))
            }
        })
    }

    fn put(&self, words: &str) {
        let lines = words.replace("\r\n", "\n").replace('\n', "\r\n");
        let units: Vec<u16> = lines.encode_utf16().chain([0]).collect();
        self.open(|| {
            // SAFETY: memory of the clipboard's kind, as long as what is copied
            // into it. It is the clipboard's once that has taken it, and freed here
            // where it has not.
            unsafe {
                let room = GlobalAlloc(GMEM_MOVEABLE, size_of_val(&*units))?;
                let to: *mut u16 = GlobalLock(room).cast();
                if to.is_null() {
                    let _ = GlobalFree(Some(room));
                    return Err(windows::core::Error::from_thread());
                }
                std::ptr::copy_nonoverlapping(units.as_ptr(), to, units.len());
                let _ = GlobalUnlock(room);
                EmptyClipboard()?;
                SetClipboardData(WORDS, Some(HANDLE(room.0))).inspect_err(|_| {
                    let _ = GlobalFree(Some(room));
                })?;
            }
            Ok(())
        });
    }
}
