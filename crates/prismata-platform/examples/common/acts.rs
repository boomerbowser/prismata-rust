//! Chooses what can be done with something by its name, as `VoiceOver` does.
#![allow(unsafe_code, reason = "UIKit's own calls")]

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_foundation::{NSArray, NSString};

type Handler = block2::DynBlock<dyn Fn(*mut AnyObject) -> Bool>;

pub(crate) fn act(element: &AnyObject, name: &str) {
    // SAFETY: a property that every accessibility element of UIKit has, and the
    // two of each action in it.
    unsafe {
        let acts: Option<Retained<NSArray<AnyObject>>> =
            msg_send![element, accessibilityCustomActions];
        for act in acts.expect("something to be done by name").to_vec() {
            let called: Retained<NSString> = msg_send![&*act, name];
            if called.to_string() == name {
                let block: *mut Handler = msg_send![&*act, actionHandler];
                assert!(
                    (*block)
                        .call((Retained::as_ptr(&act).cast_mut(),))
                        .as_bool()
                );
                return;
            }
        }
    }
    panic!("{name} cannot be done");
}
