//! What Narrator, NVDA and the rest read on Windows, through UI Automation
//! (design 08 §3).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use accesskit_windows::SubclassingAdapter;
use prismata_a11y::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use prismata_a11y::{Announcement, Occasion, Plain, Source};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Accessibility::{
    NotificationKind_Other, NotificationProcessing_All, NotificationProcessing_ImportantAll,
    UiaHostProviderFromHwnd, UiaRaiseNotificationEvent,
};
use windows::core::BSTR;

use super::hidden::Home;
use super::store::scale;
use crate::service::Refusal;

struct Reading {
    source: Plain,
    window: HWND,
    active: Cell<bool>,
    changed: Rc<dyn Fn()>,
}

thread_local! {
    static READERS: RefCell<HashMap<u64, Rc<Reading>>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

fn reading(id: u64) -> Option<Rc<Reading>> {
    READERS.with_borrow(|all| all.get(&id).cloned())
}

struct Asks(u64);

impl ActivationHandler for Asks {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        let reading = reading(self.0)?;
        reading.active.set(true);
        // The adapter counts in the window's own pixels.
        reading.source.set_scale(scale(reading.window));
        reading.source.whole()
    }
}

/// UI Automation may ask on any thread, and the library is on the window's.
struct Does(Home, u64);

impl ActionHandler for Does {
    fn do_action(&mut self, request: ActionRequest) {
        let id = self.1;
        self.0.bring(move || {
            if let Some(reading) = reading(id) {
                reading.source.act(&request);
                (reading.changed)();
            }
        });
    }
}

/// Lets assistive technology read and work a window.
///
/// Nothing is told until something asks.
pub struct WindowsReader {
    id: u64,
    reading: Rc<Reading>,
    adapter: RefCell<SubclassingAdapter>,
}

impl core::fmt::Debug for WindowsReader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WindowsReader")
            .field("active", &self.reading.active.get())
            .finish_non_exhaustive()
    }
}

impl WindowsReader {
    /// Reads `source` as what `window` shows, an `HWND` of this thread that was
    /// not shown yet. `changed` is called when something was done through it, for
    /// a frame to be drawn.
    ///
    /// # Errors
    ///
    /// [`Refusal::Failed`] where the window was shown already: Windows may have
    /// asked it, and it would not be asked again.
    pub fn new(
        window: isize,
        source: Rc<dyn Source>,
        changed: &Rc<dyn Fn()>,
    ) -> Result<Self, Refusal> {
        let window = HWND(window as *mut core::ffi::c_void);
        #[allow(unsafe_code, reason = "asking of a window")]
        // SAFETY: a question about a window, which may be none.
        let shown = unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(window) };
        if shown.as_bool() {
            return Err(Refusal::Failed);
        }
        let home = Home::here().map_err(|_| Refusal::Failed)?;
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        let reading = Rc::new(Reading {
            source: Plain::new(source),
            window,
            active: Cell::new(false),
            changed: Rc::clone(changed),
        });
        READERS.with_borrow_mut(|all| all.insert(id, Rc::clone(&reading)));
        // The adapter is built on an earlier version of the same bindings.
        let window = accesskit_windows::HWND(window.0);
        Ok(Self {
            id,
            reading,
            adapter: RefCell::new(SubclassingAdapter::new(window, Asks(id), Does(home, id))),
        })
    }

    /// Tells what the last frame changed. A host calls this after each.
    pub fn frame(&self) {
        let reading = &self.reading;
        if !reading.active.get() {
            return;
        }
        reading.source.set_scale(scale(reading.window));
        let told = reading.source.changes();
        if let Some(update) = told.update {
            let events = self.adapter.borrow_mut().update_if_active(|| update);
            // It may ask again at once, and so nothing of this is held.
            if let Some(events) = events {
                events.raise();
            }
        }
        for announcement in told.say {
            say(reading.window, &announcement);
        }
    }
}

impl Drop for WindowsReader {
    fn drop(&mut self) {
        READERS.with_borrow_mut(|all| all.remove(&self.id));
    }
}

#[allow(unsafe_code, reason = "UI Automation's own calls")]
fn say(window: HWND, announcement: &Announcement) {
    let how = match announcement.occasion {
        Occasion::Urgent => NotificationProcessing_ImportantAll,
        Occasion::Opened | Occasion::Asked => NotificationProcessing_All,
    };
    // SAFETY: the window's own provider, and two strings of this function's.
    let _ = unsafe {
        UiaHostProviderFromHwnd(window).and_then(|of| {
            UiaRaiseNotificationEvent(
                &of,
                NotificationKind_Other,
                how,
                &BSTR::from(announcement.words.as_str()),
                &BSTR::from("prismata"),
            )
        })
    };
}
