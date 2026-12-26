//! What the Mac, the iPhone and the iPad ask in the same way: the queue of
//! answers, leave to notify, and confirming the person.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2_foundation::{NSBundle, NSError, NSOperationQueue, NSString, NSURL};
use objc2_local_authentication::{LAContext, LAError, LAPolicy};
use objc2_uniform_type_identifiers::{UTType, UTTypeAudio, UTTypeImage, UTTypeMovie, UTTypeText};
use objc2_user_notifications::{UNAuthorizationOptions, UNErrorCode, UNUserNotificationCenter};

use crate::document::Document;
use crate::service::{Answer, Item, Outcome, Refusal};

pub(crate) type Reply = Result<Outcome, Refusal>;

pub(crate) struct Waiting {
    answer: Answer,
    /// What the panel needs and does not keep: its delegate, the picker.
    kept: Vec<Retained<AnyObject>>,
}

thread_local! {
    static WAITING: RefCell<HashMap<u64, Waiting>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// An open panel's place in the queue of answers.
///
/// Some panels answer on a thread of the system's own, where an [`Answer`]
/// may not go. The number can go there and come back.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ticket(u64);

impl Ticket {
    pub(crate) fn new(answer: Answer) -> Self {
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        let kept = Vec::new();
        WAITING.with_borrow_mut(|w| w.insert(id, Waiting { answer, kept }));
        Self(id)
    }

    pub(crate) fn keep<T: objc2::Message>(self, object: Retained<T>) {
        // SAFETY: every Objective-C object is an `AnyObject`; it is only kept.
        #[allow(unsafe_code, reason = "keeping an object without its class")]
        let object = unsafe { Retained::cast_unchecked::<AnyObject>(object) };
        WAITING.with_borrow_mut(|w| {
            if let Some(waiting) = w.get_mut(&self.0) {
                waiting.kept.push(object);
            }
        });
    }

    /// Answers, on the main thread. A second answer is not heard.
    pub(crate) fn answer(self, reply: Reply) {
        let Some(waiting) = WAITING.with_borrow_mut(|w| w.remove(&self.0)) else {
            return;
        };
        (waiting.answer)(reply);
        for object in waiting.kept {
            // This may be running inside the delegate's own method, so it goes
            // when the event is over and not before.
            let _ = Retained::autorelease_ptr(object);
        }
    }

    /// Answers from a thread of the system's own.
    pub(crate) fn answer_on_main(self, reply: Reply) {
        let block = RcBlock::new(move || self.answer(reply.clone()));
        // SAFETY: the block holds a number and an answer, which are both
        // `Send`, and is called on the main thread.
        #[allow(unsafe_code, reason = "a block whose contents are Send")]
        unsafe {
            NSOperationQueue::mainQueue().addOperationWithBlock(&block);
        }
    }
}

/// Whether the application is in a bundle, which the system asks of anyone who
/// wants to notify: outside one, asking for the centre stops the process.
pub(crate) fn bundled() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}

/// `image/png`, or `image/*` for every image. What the system does not know
/// is left out.
pub(crate) fn types(kinds: &[String]) -> Vec<Retained<UTType>> {
    kinds
        .iter()
        .filter_map(|kind| {
            let Some(family) = kind.strip_suffix("/*") else {
                return UTType::typeWithMIMEType(&NSString::from_str(kind));
            };
            // SAFETY: constant objects the framework exports for the life of
            // the process.
            #[allow(unsafe_code, reason = "reading the framework's constants")]
            let whole = unsafe {
                match family {
                    "image" => UTTypeImage,
                    "video" => UTTypeMovie,
                    "audio" => UTTypeAudio,
                    "text" => UTTypeText,
                    _ => return None,
                }
            };
            Some(objc2::Message::retain(whole))
        })
        .collect()
}

pub(crate) fn paths(urls: impl IntoIterator<Item = Retained<NSURL>>) -> Vec<Document> {
    urls.into_iter()
        .filter_map(|url| Some(PathBuf::from(url.path()?.to_string()).into()))
        .collect()
}

/// Every document has a path on Apple's systems. One from elsewhere is
/// nowhere here, and what is asked of it fails as for a file that is gone.
pub(crate) fn path_of(file: &Document) -> &Path {
    file.path().unwrap_or(Path::new("/nowhere"))
}

pub(crate) fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

pub(crate) fn share_items(items: &[Item]) -> Vec<Retained<AnyObject>> {
    items
        .iter()
        .map(|item| match item {
            Item::Text(text) => NSString::from_str(text).into(),
            // An address the system cannot read is still words.
            Item::Link(link) => match NSURL::URLWithString(&NSString::from_str(link)) {
                Some(url) => url.into(),
                None => NSString::from_str(link).into(),
            },
            Item::File(file) => file_url(path_of(file)).into(),
        })
        .collect()
}

pub(crate) fn leave_to_notify(ticket: Ticket) {
    if !bundled() {
        return ticket.answer(Err(Refusal::Undeclared));
    }
    let block = RcBlock::new(move |granted: Bool, error: *mut NSError| {
        // SAFETY: null, or an error that lives for the length of this call.
        #[allow(unsafe_code, reason = "reading the error the system passes")]
        let code = unsafe { error.as_ref() }.map(|e| UNErrorCode(e.code()));
        ticket.answer_on_main(match (granted.as_bool(), code) {
            (true, _) => Ok(Outcome::Done),
            // A Mac that was told no before says so as an error.
            (false, None | Some(UNErrorCode::NotificationsNotAllowed)) => Err(Refusal::Denied),
            (false, Some(_)) => Err(Refusal::Failed),
        });
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert
                | UNAuthorizationOptions::Sound
                | UNAuthorizationOptions::Badge,
            &block,
        );
}

pub(crate) fn confirm_person(reason: &str, ticket: Ticket) {
    // SAFETY: a plain initialiser.
    #[allow(unsafe_code, reason = "making the context")]
    let context = unsafe { LAContext::new() };
    if !may_ask(&context) {
        return ticket.answer(Err(Refusal::Undeclared));
    }
    ticket.keep(context.clone());
    let block = RcBlock::new(move |confirmed: Bool, error: *mut NSError| {
        // SAFETY: null, or an error that lives for the length of this call.
        #[allow(unsafe_code, reason = "reading the error the system passes")]
        let code = unsafe { error.as_ref() }.map(|e| LAError(e.code()));
        ticket.answer_on_main(match (confirmed.as_bool(), code) {
            (true, _) => Ok(Outcome::Done),
            (false, code) => Err(code.map_or(Refusal::Failed, unconfirmed)),
        });
    });
    // The Mac's password serves where there is no Touch ID.
    // SAFETY: the reply holds a number, which may go to any thread.
    #[allow(unsafe_code, reason = "asking the system to confirm")]
    unsafe {
        context.evaluatePolicy_localizedReason_reply(
            LAPolicy::DeviceOwnerAuthentication,
            &NSString::from_str(reason),
            &block,
        );
    }
}

pub(crate) fn unconfirmed(code: LAError) -> Refusal {
    match code {
        LAError::UserCancel
        | LAError::UserFallback
        | LAError::SystemCancel
        | LAError::AppCancel => Refusal::Cancelled,
        LAError::AuthenticationFailed | LAError::BiometryLockout => Refusal::Denied,
        LAError::PasscodeNotSet
        | LAError::BiometryNotAvailable
        | LAError::BiometryNotEnrolled
        | LAError::BiometryNotPaired
        | LAError::BiometryDisconnected => Refusal::NothingSetUp,
        _ => Refusal::Failed,
    }
}

/// Whether the application says why it looks at a face. The system stops one
/// that does not.
#[cfg(target_os = "ios")]
fn may_ask(context: &LAContext) -> bool {
    use objc2_local_authentication::LABiometryType;
    // SAFETY: two questions; the kind of sensor is known once the first is
    // asked, whatever its answer.
    #[allow(unsafe_code, reason = "asking about the device")]
    let kind = unsafe {
        let _ = context.canEvaluatePolicy_error(LAPolicy::DeviceOwnerAuthenticationWithBiometrics);
        context.biometryType()
    };
    let key = NSString::from_str("NSFaceIDUsageDescription");
    kind != LABiometryType::FaceID
        || NSBundle::mainBundle()
            .objectForInfoDictionaryKey(&key)
            .is_some()
}

#[cfg(target_os = "macos")]
fn may_ask(_: &LAContext) -> bool {
    true
}
