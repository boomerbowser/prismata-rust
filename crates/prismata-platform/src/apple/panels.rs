//! The panels a Mac draws itself (design 04 §4.5). Each opens on the
//! application's front window as a sheet, or on its own where there is none.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send,
    sel,
};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSApplication, NSImage,
    NSImageView, NSModalResponse, NSModalResponseCancel, NSModalResponseOK, NSOpenPanel,
    NSPrintInfo, NSPrintOperation, NSPrintingPaginationMode, NSSavePanel, NSSharingService,
    NSSharingServiceDelegate, NSSharingServicePicker, NSSharingServicePickerDelegate, NSTextView,
    NSWindow,
};
use objc2_foundation::{
    NSArray, NSBundle, NSError, NSOperationQueue, NSPoint, NSRect, NSRectEdge, NSSize, NSString,
    NSURL, NSUserCancelledError,
};
use objc2_local_authentication::{LAContext, LAError, LAPolicy};
use objc2_pdf_kit::{PDFDocument, PDFPrintScalingMode};
use objc2_uniform_type_identifiers::{UTType, UTTypeAudio, UTTypeImage, UTTypeMovie, UTTypeText};
use objc2_user_notifications::{UNAuthorizationOptions, UNErrorCode, UNUserNotificationCenter};

use crate::service::{Answer, Item, Outcome, Panel, Place, Refusal};

type Reply = Result<Outcome, Refusal>;

struct Waiting {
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
pub(super) struct Ticket(u64);

impl Ticket {
    pub(super) fn new(answer: Answer) -> Self {
        let id = NEXT.get();
        NEXT.set(id.wrapping_add(1));
        let kept = Vec::new();
        WAITING.with_borrow_mut(|w| w.insert(id, Waiting { answer, kept }));
        Self(id)
    }

    fn keep<T: objc2::Message>(self, object: Retained<T>) {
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
    fn answer(self, reply: Reply) {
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
    pub(super) fn answer_on_main(self, reply: Reply) {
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
pub(super) fn bundled() -> bool {
    NSBundle::mainBundle().bundleIdentifier().is_some()
}

/// Opens `panel`; `answer` is called once.
pub(super) fn open(panel: Panel, answer: Answer, main: MainThreadMarker) {
    let app = NSApplication::sharedApplication(main);
    let window = app.keyWindow().or_else(|| app.mainWindow());
    let window = window.as_deref();
    let ticket = Ticket::new(answer);
    match panel {
        Panel::OpenFile { kinds, many } => {
            choose(open_panel(Some(&kinds), many, main), ticket, window);
        }
        Panel::ChooseFolder => choose(open_panel(None, false, main), ticket, window),
        Panel::SaveFile { name } => save(save_panel(&name, main), ticket, window),
        Panel::Share { items, from } => match window {
            Some(window) => share(&items, from, ticket, window, main),
            None => ticket.answer(Err(Refusal::Failed)),
        },
        Panel::Print { item } => match printing(&item, &NSPrintInfo::new(), main) {
            Some(operation) => print(&operation, ticket, window, main),
            None => ticket.answer(Err(Refusal::NothingSetUp)),
        },
        Panel::LeaveToNotify => leave_to_notify(ticket),
        Panel::ConfirmPerson { reason } => confirm_person(&reason, ticket),
        // The photo picker is still to come (F-07).
        Panel::ChoosePhotos { .. } => ticket.answer(Err(Refusal::Unsupported)),
    }
}

/// `image/png`, or `image/*` for every image. What the system does not know
/// is left out.
pub(super) fn types(kinds: &[String]) -> Vec<Retained<UTType>> {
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

/// For files of `kinds`, or for a folder.
///
/// `AppKit` makes the panel in a process of its own and holds the main thread
/// until that answers, which a busy Mac can make seconds of. No call avoids it.
/// Where it never answers there is no panel, though the bindings promise one,
/// so both kinds are asked for by name.
fn open_panel(
    kinds: Option<&[String]>,
    many: bool,
    main: MainThreadMarker,
) -> Option<Retained<NSOpenPanel>> {
    let panel = new_open_panel(main)?;
    set_up(&panel, kinds, many);
    Some(panel)
}

#[allow(unsafe_code, reason = "the bindings leave out that there may be none")]
pub(super) fn new_open_panel(_: MainThreadMarker) -> Option<Retained<NSOpenPanel>> {
    // SAFETY: `+openPanel` takes nothing and gives a panel or nil; the marker
    // is the proof of the main thread.
    unsafe { msg_send![NSOpenPanel::class(), openPanel] }
}

pub(super) fn set_up(panel: &NSOpenPanel, kinds: Option<&[String]>, many: bool) {
    panel.setCanChooseFiles(kinds.is_some());
    panel.setCanChooseDirectories(kinds.is_none());
    panel.setAllowsMultipleSelection(many);
    panel.setCanCreateDirectories(kinds.is_none());
    let types = types(kinds.unwrap_or_default());
    panel.setAllowedContentTypes(&NSArray::from_retained_slice(&types));
}

pub(super) fn save_panel(name: &str, _: MainThreadMarker) -> Option<Retained<NSSavePanel>> {
    // SAFETY: as `new_open_panel`.
    #[allow(unsafe_code, reason = "the bindings leave out that there may be none")]
    let panel: Option<Retained<NSSavePanel>> =
        unsafe { msg_send![NSSavePanel::class(), savePanel] };
    let panel = panel?;
    panel.setNameFieldStringValue(&NSString::from_str(name));
    panel.setCanCreateDirectories(true);
    Some(panel)
}

fn paths(urls: impl IntoIterator<Item = Retained<NSURL>>) -> Vec<PathBuf> {
    urls.into_iter()
        .filter_map(|url| Some(PathBuf::from(url.path()?.to_string())))
        .collect()
}

/// What a file panel came back with.
pub(super) fn chosen(response: NSModalResponse, files: Vec<PathBuf>) -> Reply {
    if response == NSModalResponseOK && !files.is_empty() {
        Ok(Outcome::Files(files))
    } else if response == NSModalResponseCancel {
        Err(Refusal::Cancelled)
    } else {
        Err(Refusal::Failed)
    }
}

fn choose(panel: Option<Retained<NSOpenPanel>>, ticket: Ticket, window: Option<&NSWindow>) {
    let Some(panel) = panel else {
        return ticket.answer(Err(Refusal::Failed));
    };
    let own = panel.clone();
    begin(&panel, window, move |response| {
        ticket.answer(chosen(response, paths(own.URLs().to_vec())));
    });
}

fn save(panel: Option<Retained<NSSavePanel>>, ticket: Ticket, window: Option<&NSWindow>) {
    let Some(panel) = panel else {
        return ticket.answer(Err(Refusal::Failed));
    };
    let own = panel.clone();
    begin(&panel, window, move |response| {
        ticket.answer(chosen(response, paths(own.URL())));
    });
}

fn begin(panel: &NSSavePanel, window: Option<&NSWindow>, done: impl Fn(NSModalResponse) + 'static) {
    let block = RcBlock::new(done);
    match window {
        Some(window) => panel.beginSheetModalForWindow_completionHandler(window, &block),
        None => panel.beginWithCompletionHandler(&block),
    }
}

// ----------------------------------------------------------------- sharing

define_class!(
    // SAFETY: `NSObject` asks nothing of a subclass, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ticket]
    pub(super) struct Sharing;

    unsafe impl NSObjectProtocol for Sharing {}

    unsafe impl NSSharingServicePickerDelegate for Sharing {
        #[unsafe(method(sharingServicePicker:didChooseSharingService:))]
        fn chose(&self, _picker: &NSSharingServicePicker, service: Option<&NSSharingService>) {
            match service {
                Some(service) => service.setDelegate(Some(ProtocolObject::from_ref(self))),
                None => self.ivars().answer(Err(Refusal::Cancelled)),
            }
        }
    }

    unsafe impl NSSharingServiceDelegate for Sharing {
        #[unsafe(method(sharingService:didShareItems:))]
        fn shared(&self, _service: &NSSharingService, _items: &NSArray) {
            self.ivars().answer(Ok(Outcome::Done));
        }

        #[unsafe(method(sharingService:didFailToShareItems:error:))]
        fn failed(&self, _service: &NSSharingService, _items: &NSArray, error: &NSError) {
            self.ivars()
                .answer(Err(if error.code() == NSUserCancelledError {
                    Refusal::Cancelled
                } else {
                    Refusal::Failed
                }));
        }
    }
);

impl Sharing {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    pub(super) fn new(ticket: Ticket, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(ticket);
        // SAFETY: `NSObject`'s own initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

fn file_url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

fn share_items(items: &[Item]) -> Vec<Retained<AnyObject>> {
    items
        .iter()
        .map(|item| match item {
            Item::Text(text) => NSString::from_str(text).into(),
            // An address the system cannot read is still words.
            Item::Link(link) => match NSURL::URLWithString(&NSString::from_str(link)) {
                Some(url) => url.into(),
                None => NSString::from_str(link).into(),
            },
            Item::File(path) => file_url(path).into(),
        })
        .collect()
}

/// `place`, counted from the top left, in a view that may count from the
/// bottom. With no place, the middle.
pub(super) fn place_in(bounds: NSRect, flipped: bool, place: Option<Place>) -> NSRect {
    let Some(p) = place else {
        const HALF: f64 = 0.5;
        return NSRect::new(
            NSPoint::new(
                bounds.origin.x + bounds.size.width * HALF,
                bounds.origin.y + bounds.size.height * HALF,
            ),
            NSSize::new(1.0, 1.0),
        );
    };
    let y = if flipped {
        p.y
    } else {
        bounds.size.height - p.y - p.height
    };
    NSRect::new(
        NSPoint::new(bounds.origin.x + p.x, bounds.origin.y + y),
        NSSize::new(p.width, p.height),
    )
}

fn share(
    items: &[Item],
    from: Option<Place>,
    ticket: Ticket,
    window: &NSWindow,
    main: MainThreadMarker,
) {
    let Some(view) = window.contentView() else {
        return ticket.answer(Err(Refusal::Failed));
    };
    // SAFETY: strings and URLs, which both write themselves to a pasteboard as
    // the picker asks.
    #[allow(unsafe_code, reason = "a list whose contents AppKit names")]
    let picker = unsafe {
        NSSharingServicePicker::initWithItems(
            NSSharingServicePicker::alloc(),
            &NSArray::from_retained_slice(&share_items(items)),
        )
    };
    let delegate = Sharing::new(ticket, main);
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    ticket.keep(delegate);
    ticket.keep(picker.clone());
    let place = place_in(view.bounds(), view.isFlipped(), from);
    // Under what it came from: the lower edge is the higher one in a view
    // that counts from the top.
    let edge = if view.isFlipped() {
        NSRectEdge::MaxY
    } else {
        NSRectEdge::MinY
    };
    picker.showRelativeToRect_ofView_preferredEdge(place, &view, edge);
}

// ---------------------------------------------------------------- printing

define_class!(
    // SAFETY: `NSObject` asks nothing of a subclass, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ticket]
    struct Printing;

    impl Printing {
        // The shape `runOperationModalForWindow:…` asks of its selector.
        #[unsafe(method(printOperationDidRun:success:contextInfo:))]
        fn ran(&self, _operation: &NSPrintOperation, success: Bool, _context: *mut core::ffi::c_void) {
            self.ivars().answer(printed(success.as_bool()));
        }
    }
);

impl Printing {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(ticket: Ticket, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(ticket);
        // SAFETY: `NSObject`'s own initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

/// The Mac says only that it did not print. The person closing the panel is
/// by far the likeliest reason, and a printer that fails tells them itself.
fn printed(success: bool) -> Reply {
    if success {
        Ok(Outcome::Done)
    } else {
        Err(Refusal::Cancelled)
    }
}

/// The job for `item`, or nothing where a Mac has no way to draw it.
pub(super) fn printing(
    item: &Item,
    info: &NSPrintInfo,
    main: MainThreadMarker,
) -> Option<Retained<NSPrintOperation>> {
    let path = match item {
        Item::Text(text) | Item::Link(text) => return Some(printing_text(text, info, main)),
        Item::File(path) => path,
    };
    let url = file_url(path);
    // SAFETY: a file's address; PDFKit gives nothing for what is not a PDF.
    #[allow(unsafe_code, reason = "opening a PDF")]
    let pdf = unsafe { PDFDocument::initWithURL(PDFDocument::alloc(), &url) };
    if let Some(pdf) = pdf {
        // SAFETY: the document was read, and the operation keeps it.
        #[allow(unsafe_code, reason = "asking a PDF to print")]
        return unsafe {
            pdf.printOperationForPrintInfo_scalingMode_autoRotate(
                Some(info),
                PDFPrintScalingMode::PageScaleDownToFit,
                true,
                main,
            )
        };
    }
    if let Some(image) = NSImage::initWithContentsOfURL(NSImage::alloc(), &url) {
        let view = NSImageView::imageViewWithImage(&image, main);
        view.setFrame(NSRect::new(
            NSPoint::new(0.0, 0.0),
            info.imageablePageBounds().size,
        ));
        info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
        info.setVerticalPagination(NSPrintingPaginationMode::Fit);
        return Some(NSPrintOperation::printOperationWithView_printInfo(
            &view, info,
        ));
    }
    let text = std::fs::read_to_string(path).ok()?;
    Some(printing_text(&text, info, main))
}

fn printing_text(
    text: &str,
    info: &NSPrintInfo,
    main: MainThreadMarker,
) -> Retained<NSPrintOperation> {
    let page = info.imageablePageBounds().size;
    let view = NSTextView::initWithFrame(
        NSTextView::alloc(main),
        NSRect::new(NSPoint::new(0.0, 0.0), page),
    );
    view.setString(&NSString::from_str(text));
    // Paper is light, whatever the Mac is set to.
    // SAFETY: a constant string that AppKit exports for the life of the process.
    #[allow(unsafe_code, reason = "reading AppKit's constant")]
    let light = unsafe { NSAppearanceNameAqua };
    view.setAppearance(NSAppearance::appearanceNamed(light).as_deref());
    // As tall as the words need, broken into pages by the system.
    view.sizeToFit();
    info.setHorizontalPagination(NSPrintingPaginationMode::Fit);
    NSPrintOperation::printOperationWithView_printInfo(&view, info)
}

fn print(
    operation: &NSPrintOperation,
    ticket: Ticket,
    window: Option<&NSWindow>,
    main: MainThreadMarker,
) {
    let Some(window) = window else {
        return ticket.answer(printed(operation.runOperation()));
    };
    let delegate = Printing::new(ticket, main);
    ticket.keep(delegate.clone());
    // SAFETY: the delegate answers the selector in the shape asked for, and
    // is kept until it has; no context is passed.
    #[allow(unsafe_code, reason = "naming the method that hears the end")]
    unsafe {
        operation.runOperationModalForWindow_delegate_didRunSelector_contextInfo(
            window,
            Some(&delegate),
            Some(sel!(printOperationDidRun:success:contextInfo:)),
            core::ptr::null_mut(),
        );
    }
}

// ------------------------------------------------- notifying and confirming

fn leave_to_notify(ticket: Ticket) {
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

fn confirm_person(reason: &str, ticket: Ticket) {
    // SAFETY: a plain initialiser.
    #[allow(unsafe_code, reason = "making the context")]
    let context = unsafe { LAContext::new() };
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

pub(super) fn unconfirmed(code: LAError) -> Refusal {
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
