//! What `VoiceOver` says aloud without being asked, on an iPhone, an iPad and an
//! Apple TV.

use objc2_foundation::NSString;
use objc2_ui_kit::{
    UIAccessibilityAnnouncementNotification, UIAccessibilityPostNotification,
    UIAccessibilityScreenChangedNotification,
};
use prismata_a11y::{Announcement, Occasion};

#[allow(unsafe_code, reason = "UIKit's own names, and its call")]
pub(super) fn say(announcement: &Announcement) {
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
