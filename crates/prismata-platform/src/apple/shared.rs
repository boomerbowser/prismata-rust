//! What every one of Apple's systems does alike.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::Message;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2_foundation::{
    NSNotification, NSNotificationCenter, NSNotificationName, NSOperationQueue,
    NSProcessInfoThermalState,
};

use crate::settings::{Heat, Notices};

pub(super) fn heat(state: NSProcessInfoThermalState) -> Option<Heat> {
    match state {
        NSProcessInfoThermalState::Nominal => Some(Heat::Normal),
        NSProcessInfoThermalState::Fair => Some(Heat::Warm),
        NSProcessInfoThermalState::Serious => Some(Heat::Hot),
        NSProcessInfoThermalState::Critical => Some(Heat::Critical),
        _ => None,
    }
}

/// Watches each name in its centre, until the notices are dropped. Asked on
/// the main thread, and `notice` is called there.
pub(super) fn watch_all(
    watched: &[(&NSNotificationCenter, &NSNotificationName)],
    notice: impl Fn() + 'static,
) -> Notices {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| notice());
    let watched: Vec<_> = watched
        .iter()
        .map(|(centre, name)| watch(centre, name, &block))
        .collect();
    Notices::new(move || {
        for (centre, token) in watched {
            // SAFETY: the token is what this centre gave when it began to
            // watch, and is used once.
            #[allow(unsafe_code, reason = "giving back the centre's own token")]
            unsafe {
                centre.removeObserver((*token).as_ref());
            };
        }
    })
}

type Token = Retained<ProtocolObject<dyn NSObjectProtocol>>;

fn watch(
    centre: &NSNotificationCenter,
    name: &NSNotificationName,
    block: &RcBlock<dyn Fn(NonNull<NSNotification>)>,
) -> (Retained<NSNotificationCenter>, Token) {
    // SAFETY: the block is called on the main queue, the thread it was made on
    // (every backend exists only there), so it need not be `Send`. The centre
    // copies it and lets it go with the token.
    #[allow(unsafe_code, reason = "a block that runs on the thread it was made on")]
    let token = unsafe {
        centre.addObserverForName_object_queue_usingBlock(
            Some(name),
            None,
            Some(&NSOperationQueue::mainQueue()),
            block,
        )
    };
    (centre.retain(), token)
}

/// The first of the languages that the person put in order.
pub(super) fn language() -> Option<String> {
    let all = objc2_foundation::NSLocale::preferredLanguages();
    all.firstObject().map(|first| first.to_string())
}
