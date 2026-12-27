//! What `VoiceOver` and the Mac's other assistive technology read (design 08 §3).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use accesskit_macos::SubclassingAdapter;
use objc2::MainThreadMarker;
use objc2::rc::Weak;
use objc2::runtime::AnyObject;
use objc2_app_kit::{
    NSAccessibilityAnnouncementKey, NSAccessibilityAnnouncementRequestedNotification,
    NSAccessibilityPriorityKey, NSAccessibilityPriorityLevel, NSView,
};
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use prismata_a11y::accesskit::{ActionHandler, ActionRequest, ActivationHandler, TreeUpdate};
use prismata_a11y::{Announcement, Occasion, Source};

#[allow(
    unsafe_code,
    reason = "a function of AppKit's that the bindings leave out"
)]
unsafe extern "C-unwind" {
    fn NSAccessibilityPostNotificationWithUserInfo(
        element: &AnyObject,
        notification: &NSString,
        info: Option<&NSDictionary>,
    );
}

/// The adapter counts in pixels, and divides by the window's own number of them.
fn tell_scale(source: &dyn Source, view: &Weak<NSView>) {
    let window = view.load().and_then(|view| view.window());
    if let Some(window) = window {
        source.set_scale(window.backingScaleFactor());
    }
}

struct Handler {
    source: Rc<dyn Source>,
    view: Weak<NSView>,
    active: Rc<Cell<bool>>,
    fresh: Rc<Cell<bool>>,
    changed: Rc<dyn Fn()>,
}

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.active.set(true);
        self.fresh.set(true);
        tell_scale(&*self.source, &self.view);
        let whole = self.source.whole();
        (self.changed)();
        whole
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        self.source.act(&request);
        (self.changed)();
    }
}

/// Lets assistive technology read and work a view.
///
/// Nothing is made until something asks, and a Mac on which nothing reads the
/// screen does no work for it.
pub struct MacReader {
    adapter: RefCell<SubclassingAdapter>,
    source: Rc<dyn Source>,
    active: Rc<Cell<bool>>,
    view: Weak<NSView>,
    changed: Rc<dyn Fn()>,
    /// All of it was told, and what is done by name not yet.
    fresh: Rc<Cell<bool>>,
}

impl core::fmt::Debug for MacReader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MacReader")
            .field("active", &self.active.get())
            .finish_non_exhaustive()
    }
}

impl MacReader {
    /// Reads `source` as what `view` shows. `changed` is called when something was
    /// done through it, for a frame to be drawn.
    #[must_use]
    pub fn new(
        view: &NSView,
        source: Rc<dyn Source>,
        changed: &Rc<dyn Fn()>,
        _: MainThreadMarker,
    ) -> Self {
        let active = Rc::new(Cell::new(false));
        let fresh = Rc::new(Cell::new(false));
        let handler = || Handler {
            fresh: Rc::clone(&fresh),
            source: Rc::clone(&source),
            view: Weak::new(view),
            active: Rc::clone(&active),
            changed: Rc::clone(changed),
        };
        let pointer = std::ptr::from_ref(view).cast_mut().cast();
        #[allow(unsafe_code, reason = "the adapter takes the view by its pointer")]
        // SAFETY: the pointer is a live `NSView`, which the adapter retains, and
        // the marker is the proof of the main thread.
        let adapter = unsafe { SubclassingAdapter::new(pointer, handler(), handler()) };
        Self {
            adapter: RefCell::new(adapter),
            source,
            active,
            view: Weak::new(view),
            changed: Rc::clone(changed),
            fresh,
        }
    }

    /// Tells what the last frame changed. A host calls this after each.
    pub fn frame(&self) {
        if !self.active.get() {
            return;
        }
        tell_scale(&*self.source, &self.view);
        let told = self.source.changes();
        let gives = self.fresh.take() || told.update.is_some();
        if let Some(update) = told.update {
            let events = self.adapter.borrow_mut().update_if_active(|| update);
            // It may ask again at once, and so nothing of this is held.
            if let Some(events) = events {
                events.raise();
            }
        }
        if gives
            && let Some(view) = self.view.load()
            && let Some(main) = MainThreadMarker::new()
        {
            super::named::give(&view, &self.source, &self.changed, main);
        }
        for announcement in told.say {
            self.say(&announcement);
        }
    }

    /// The window has the keyboard, or no longer.
    pub fn focused(&self, focused: bool) {
        let events = self.adapter.borrow_mut().update_view_focus_state(focused);
        if let Some(events) = events {
            events.raise();
        }
    }

    fn say(&self, announcement: &Announcement) {
        let Some(window) = self.view.load().and_then(|view| view.window()) else {
            return;
        };
        let level = match announcement.occasion {
            // What has the focus is read as a dialog opens, and this first.
            Occasion::Opened | Occasion::Urgent => NSAccessibilityPriorityLevel::High,
            Occasion::Asked => NSAccessibilityPriorityLevel::Medium,
        };
        let words = NSString::from_str(&announcement.words);
        let level = NSNumber::new_isize(level.0);
        #[allow(unsafe_code, reason = "AppKit's own names, and its call")]
        // SAFETY: the keys are AppKit's constants; the announcement is a string
        // and the priority a number, as each key asks; the window is alive.
        unsafe {
            let keys = [NSAccessibilityAnnouncementKey, NSAccessibilityPriorityKey];
            let values: [&AnyObject; 2] = [&words, &level];
            let info = NSDictionary::from_slices(&keys, &values);
            let info: &NSDictionary = (*info).cast_unchecked();
            NSAccessibilityPostNotificationWithUserInfo(
                window.as_ref(),
                NSAccessibilityAnnouncementRequestedNotification,
                Some(info),
            );
        }
    }
}
