//! What `VoiceOver`, Switch Control and Voice Control read on an iPhone and an
//! iPad (design 08 §3).

use std::cell::Cell;
use std::ptr::from_ref;
use std::rc::Rc;

use accesskit_ios::SubclassingAdapter;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_ui_kit::{
    UIAccessibilityAnnouncementNotification, UIAccessibilityPostNotification,
    UIAccessibilityScreenChangedNotification, UITextInputTokenizer, UIView,
};
use prismata_a11y::accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, DeactivationHandler, NodeId, TreeId,
    TreeUpdate,
};
use prismata_a11y::{Announcement, Occasion, Source};

#[derive(Clone)]
struct Handler {
    source: Rc<dyn Source>,
    active: Rc<Cell<bool>>,
    changed: Rc<dyn Fn()>,
}

impl ActivationHandler for Handler {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.active.set(true);
        // This adapter counts in points, as UIKit does.
        self.source.set_scale(1.0);
        self.source.whole()
    }
}

impl DeactivationHandler for Handler {
    fn deactivate_accessibility(&mut self) {
        self.active.set(false);
    }
}

impl ActionHandler for Handler {
    fn do_action(&mut self, request: ActionRequest) {
        self.source.act(&request);
        (self.changed)();
    }
}

/// Lets assistive technology read and work a view.
pub struct TouchReader {
    adapter: SubclassingAdapter,
    source: Rc<dyn Source>,
    active: Rc<Cell<bool>>,
}

impl core::fmt::Debug for TouchReader {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("TouchReader")
            .field("active", &self.active.get())
            .finish_non_exhaustive()
    }
}

impl TouchReader {
    /// Reads `source` as what `view` shows. `changed` is called when something was
    /// done through it, for a frame to be drawn. The tree is in points here, and
    /// not in pixels: the system scales it.
    #[must_use]
    pub fn new(
        view: &UIView,
        source: Rc<dyn Source>,
        changed: &Rc<dyn Fn()>,
        _: MainThreadMarker,
    ) -> Self {
        let active = Rc::new(Cell::new(false));
        let handler = Handler {
            source: Rc::clone(&source),
            active: Rc::clone(&active),
            changed: Rc::clone(changed),
        };
        let pointer = from_ref(view).cast_mut().cast();
        #[allow(unsafe_code, reason = "the adapter takes the view by its pointer")]
        // SAFETY: the pointer is a live `UIView`, which the adapter retains, and
        // the marker is the proof of the main thread.
        let adapter =
            unsafe { SubclassingAdapter::new(pointer, handler.clone(), handler.clone(), handler) };
        Self {
            adapter,
            source,
            active,
        }
    }

    /// Tells what the last frame changed. A host calls this after each.
    pub fn frame(&self) {
        if !self.active.get() {
            return;
        }
        let told = self.source.changes();
        if let Some(update) = told.update {
            let events = self.adapter.update_if_active(|| update);
            if let Some(events) = events {
                events.raise();
            }
        }
        for announcement in told.say {
            say(&announcement);
        }
    }

    /// A view types into a field, which is named as in the tree. What is read of
    /// the field comes from that view until it no longer does.
    #[allow(unsafe_code, reason = "the adapter takes the view by its pointer")]
    pub(super) fn types_into(&self, view: &UIView, field: Option<u64>) {
        match field {
            // SAFETY: a live view that conforms to `UITextInput`, with the
            // adapter's own positions and ranges.
            Some(field) => unsafe {
                let view = from_ref(view).cast_mut().cast();
                self.adapter
                    .set_text_input_view(view, NodeId(field), TreeId::ROOT);
            },
            None => self.adapter.clear_text_input_view(),
        }
    }

    /// `VoiceOver` came to that view, and is to read the field.
    pub(super) fn redirect(&self) {
        if let Some(events) = self.adapter.redirect_accessibility_focus() {
            events.raise();
        }
    }

    /// What finds the words and lines of that view's text.
    #[allow(unsafe_code, reason = "the adapter takes the view by its pointer")]
    pub(super) fn tokenizer(
        &self,
        view: &UIView,
    ) -> Retained<ProtocolObject<dyn UITextInputTokenizer>> {
        let view = from_ref(view).cast_mut().cast();
        // SAFETY: a live view that conforms to `UITextInput`.
        super::old::tokenizer(unsafe { self.adapter.text_tokenizer(view) })
    }
}

#[allow(unsafe_code, reason = "UIKit's own names, and its call")]
fn say(announcement: &Announcement) {
    let words = NSString::from_str(&announcement.words);
    // SAFETY: constants of every iOS, on the main thread, where the adapter is.
    unsafe {
        let notice = match announcement.occasion {
            // It says that what is on the screen is another thing now, and reads
            // the words first.
            Occasion::Opened => UIAccessibilityScreenChangedNotification,
            Occasion::Asked | Occasion::Urgent => UIAccessibilityAnnouncementNotification,
        };
        UIAccessibilityPostNotification(notice, Some(words.as_ref()));
    }
}
