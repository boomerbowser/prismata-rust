//! The panels an iPhone and an iPad draw themselves (design 04 §4.5), shown
//! over the view Prismata draws in.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    AnyThread, DefinedClass, MainThreadMarker, MainThreadOnly, define_class, extern_class, msg_send,
};
use objc2_foundation::{NSArray, NSError, NSInteger, NSPoint, NSRect, NSSize, NSString, NSURL};
use objc2_photos_ui::{PHPickerConfiguration, PHPickerFilter, PHPickerResult};
use objc2_ui_kit::{
    UIActivityType, UIActivityViewController, UIAdaptivePresentationControllerDelegate,
    UIDocumentPickerDelegate, UIDocumentPickerViewController, UIPresentationController,
    UIPrintInteractionController, UISimpleTextPrintFormatter, UIView, UIViewController,
};
use objc2_uniform_type_identifiers::{UTType, UTTypeFolder, UTTypeImage, UTTypeItem, UTTypeMovie};

use super::asking::{
    Reply, Ticket, confirm_person, file_url, leave_to_notify, path_of, paths, share_items, types,
};
use crate::document::Document;
use crate::service::{Answer, Item, Outcome, Panel, Place, Refusal};

/// Whether this device can print.
pub(super) fn prints(main: MainThreadMarker) -> bool {
    UIPrintInteractionController::isPrintingAvailable(main)
}

/// Opens `panel`; `answer` is called once.
pub(super) fn open(panel: Panel, answer: Answer, view: &UIView) {
    let main = view.mtm();
    let ticket = Ticket::new(answer);
    match panel {
        Panel::OpenFile { kinds, many } => {
            let types = types(&kinds);
            // SAFETY: a constant object the framework exports for the life of
            // the process.
            #[allow(unsafe_code, reason = "reading the framework's constant")]
            let any = unsafe { UTTypeItem };
            let types = if types.is_empty() {
                NSArray::from_slice(&[any])
            } else {
                NSArray::from_retained_slice(&types)
            };
            let picker = documents(&types, true, main);
            picker.setAllowsMultipleSelection(many);
            pick(&picker, ticket, view);
        }
        Panel::ChooseFolder => {
            // SAFETY: as above.
            #[allow(unsafe_code, reason = "reading the framework's constant")]
            let folder = unsafe { UTTypeFolder };
            pick(
                &documents(&NSArray::from_slice(&[folder]), false, main),
                ticket,
                view,
            );
        }
        Panel::SaveFile { name } => save(&name, ticket, view),
        Panel::ChoosePhotos { most } => photos(most, ticket, view),
        Panel::Share { items, from } => share(&items, from, ticket, view),
        Panel::Print { item } => print(&item, ticket, view),
        Panel::LeaveToNotify => leave_to_notify(ticket),
        Panel::ConfirmPerson { reason } => confirm_person(&reason, ticket),
    }
}

/// Shows `sheet` over whatever is on top of the view already.
fn present(sheet: &UIViewController, ticket: Ticket, view: &UIView) {
    let mut top = view.window().and_then(|w| w.rootViewController());
    while let Some(above) = top.as_ref().and_then(|t| t.presentedViewController()) {
        top = Some(above);
    }
    match top {
        Some(top) => top.presentViewController_animated_completion(sheet, true, None),
        None => ticket.answer(Err(Refusal::Failed)),
    }
}

/// Where a popover points on an iPad: what was pressed, or the middle.
fn source(from: Option<Place>, view: &UIView) -> NSRect {
    if let Some(p) = from {
        return NSRect::new(NSPoint::new(p.x, p.y), NSSize::new(p.width, p.height));
    }
    let b = view.bounds();
    NSRect::new(
        NSPoint::new(
            b.origin.x + b.size.width / 2.0,
            b.origin.y + b.size.height / 2.0,
        ),
        NSSize::new(1.0, 1.0),
    )
}

// ------------------------------------------------------- files and photos

extern_class!(
    /// `PHPickerViewController`, whose Mac form alone is in the bindings.
    // SAFETY: on iOS its superclass is `UIViewController`.
    #[unsafe(super(UIViewController))]
    #[thread_kind = MainThreadOnly]
    #[name = "PHPickerViewController"]
    struct PhotoPicker;
);

define_class!(
    // SAFETY: `NSObject` asks nothing of a subclass, and this has no `Drop`.
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ticket]
    struct Picking;

    unsafe impl NSObjectProtocol for Picking {}

    unsafe impl UIDocumentPickerDelegate for Picking {
        #[unsafe(method(documentPicker:didPickDocumentsAtURLs:))]
        fn picked(&self, _: &UIDocumentPickerViewController, urls: &NSArray<NSURL>) {
            let urls = urls.to_vec();
            for url in &urls {
                // A folder, or a file saved elsewhere, is outside the
                // application, and may be reached only while this is on. A path
                // cannot say when it is done with, so it stays on until the
                // application ends. For a copy it does nothing.
                // SAFETY: a URL the picker just gave.
                #[allow(unsafe_code, reason = "reaching what the person chose")]
                let _ = unsafe { url.startAccessingSecurityScopedResource() };
            }
            self.ivars().answer(files(paths(urls)));
        }

        #[unsafe(method(documentPickerWasCancelled:))]
        fn cancelled(&self, _: &UIDocumentPickerViewController) {
            self.ivars().answer(Err(Refusal::Cancelled));
        }
    }

    // `PHPickerViewControllerDelegate`'s one method.
    impl Picking {
        #[unsafe(method(picker:didFinishPicking:))]
        fn finished(&self, picker: &PhotoPicker, results: &NSArray<PHPickerResult>) {
            picker.dismissViewControllerAnimated_completion(true, None);
            load(&results.to_vec(), *self.ivars());
        }
    }

    unsafe impl UIAdaptivePresentationControllerDelegate for Picking {
        // Pulled down with a finger: not every panel calls that a cancel.
        #[unsafe(method(presentationControllerDidDismiss:))]
        fn dismissed(&self, _: &UIPresentationController) {
            self.ivars().answer(Err(Refusal::Cancelled));
        }
    }
);

impl Picking {
    #[allow(unsafe_code, reason = "making an Objective-C object")]
    fn new(ticket: Ticket, main: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(ticket);
        // SAFETY: `NSObject`'s own initialiser.
        unsafe { msg_send![super(this), init] }
    }
}

fn files(files: Vec<Document>) -> Reply {
    if files.is_empty() {
        Err(Refusal::Failed)
    } else {
        Ok(Outcome::Files(files))
    }
}

fn documents(
    types: &NSArray<UTType>,
    copy: bool,
    main: MainThreadMarker,
) -> Retained<UIDocumentPickerViewController> {
    UIDocumentPickerViewController::initForOpeningContentTypes_asCopy(
        UIDocumentPickerViewController::alloc(main),
        types,
        copy,
    )
}

fn pick(picker: &UIDocumentPickerViewController, ticket: Ticket, view: &UIView) {
    let delegate = Picking::new(ticket, view.mtm());
    picker.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    ticket.keep(delegate);
    present(picker, ticket, view);
}

/// A folder of this run's own, for what is handed over as a file.
fn own_folder() -> std::io::Result<PathBuf> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let folder = std::env::temp_dir().join(format!(
        "prismata-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&folder)?;
    Ok(folder)
}

/// iOS moves a file that is there already, and does not name a place for one
/// that is to come. So an empty one is made and moved, and the application
/// writes to where it went.
fn save(name: &str, ticket: Ticket, view: &UIView) {
    // A name, and never a path out of the folder.
    let Some(name) = Path::new(name).file_name() else {
        return ticket.answer(Err(Refusal::Failed));
    };
    let made = own_folder().and_then(|folder| {
        let file = folder.join(name);
        std::fs::File::create(&file).map(|_| file)
    });
    let Ok(file) = made else {
        return ticket.answer(Err(Refusal::Failed));
    };
    let main = view.mtm();
    let picker = UIDocumentPickerViewController::initForExportingURLs_asCopy(
        UIDocumentPickerViewController::alloc(main),
        &NSArray::from_retained_slice(&[file_url(&file)]),
        false,
    );
    pick(&picker, ticket, view);
}

fn photos(most: Option<u32>, ticket: Ticket, view: &UIView) {
    let main = view.mtm();
    // SAFETY: plain initialisers and setters; 0 is the system's word for no
    // limit.
    #[allow(unsafe_code, reason = "setting up the photo picker")]
    let picker = unsafe {
        let set_up = PHPickerConfiguration::new();
        set_up.setSelectionLimit(most.map_or(0, |n| NSInteger::try_from(n).unwrap_or(0)));
        set_up.setFilter(Some(&PHPickerFilter::anyFilterMatchingSubfilters(
            &NSArray::from_retained_slice(&[
                PHPickerFilter::imagesFilter(),
                PHPickerFilter::videosFilter(),
            ]),
        )));
        let picker: Retained<PhotoPicker> =
            msg_send![PhotoPicker::alloc(main), initWithConfiguration: &*set_up];
        picker
    };
    let delegate = Picking::new(ticket, main);
    // SAFETY: the delegate is kept until it has answered.
    #[allow(unsafe_code, reason = "naming the picker's delegate")]
    unsafe {
        let () = msg_send![&*picker, setDelegate: &*delegate];
    }
    if let Some(presentation) = picker.presentationController() {
        // SAFETY: the delegate is kept until it has answered.
        #[allow(unsafe_code, reason = "naming the panel's delegate")]
        unsafe {
            presentation.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        }
    }
    ticket.keep(delegate);
    present(&picker, ticket, view);
}

/// The photos chosen, as files, in the order they were chosen.
struct Loading {
    files: Vec<Option<PathBuf>>,
    left: usize,
}

/// Has the system write each photo out, and answers when the last is here.
/// One may be coming from the person's cloud and take a while.
fn load(results: &[Retained<PHPickerResult>], ticket: Ticket) {
    if results.is_empty() {
        return ticket.answer(Err(Refusal::Cancelled));
    }
    let Ok(folder) = own_folder() else {
        return ticket.answer(Err(Refusal::Failed));
    };
    let loading = Arc::new(Mutex::new(Loading {
        files: vec![None; results.len()],
        left: results.len(),
    }));
    for (i, result) in results.iter().enumerate() {
        let (folder, loading) = (folder.clone(), Arc::clone(&loading));
        let done = RcBlock::new(move |url: *mut NSURL, _: *mut NSError| {
            // The file is the system's, and goes when this returns.
            // SAFETY: null, or a URL that lives for the length of this call.
            #[allow(unsafe_code, reason = "reading the URL the system passes")]
            let from = unsafe { url.as_ref() }.and_then(NSURL::path);
            let copy = from.and_then(|from| {
                let from = PathBuf::from(from.to_string());
                // Two photos may have one name.
                let to = folder.join(i.to_string());
                std::fs::create_dir_all(&to).ok()?;
                let to = to.join(from.file_name()?);
                std::fs::copy(&from, &to).ok().map(|_| to)
            });
            let mut now = loading.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(place) = now.files.get_mut(i) {
                *place = copy;
            }
            now.left = now.left.saturating_sub(1);
            if now.left == 0 {
                ticket.answer_on_main(files(
                    now.files.drain(..).flatten().map(Document::from).collect(),
                ));
            }
        });
        // SAFETY: the block holds paths, a lock and a number, which may go to
        // any thread. The kinds are constants of the framework.
        #[allow(unsafe_code, reason = "asking for the photo as a file")]
        unsafe {
            let provider = result.itemProvider();
            let movie = UTTypeMovie.identifier();
            let kind = if provider.hasItemConformingToTypeIdentifier(&movie) {
                movie
            } else {
                UTTypeImage.identifier()
            };
            let _ =
                provider.loadFileRepresentationForTypeIdentifier_completionHandler(&kind, &done);
        }
    }
}

// --------------------------------------------------- sharing and printing

fn finished(completed: bool, error: *mut NSError) -> Reply {
    if completed {
        Ok(Outcome::Done)
    } else if error.is_null() {
        Err(Refusal::Cancelled)
    } else {
        Err(Refusal::Failed)
    }
}

fn share(items: &[Item], from: Option<Place>, ticket: Ticket, view: &UIView) {
    let main = view.mtm();
    let done = RcBlock::new(
        move |_: *mut UIActivityType, completed: Bool, _: *mut NSArray, error: *mut NSError| {
            ticket.answer(finished(completed.as_bool(), error));
        },
    );
    // SAFETY: strings and URLs, which the panel takes, and a block of the
    // shape it names, called on the main thread.
    #[allow(unsafe_code, reason = "a list whose contents UIKit names")]
    let sheet = unsafe {
        let sheet = UIActivityViewController::initWithActivityItems_applicationActivities(
            UIActivityViewController::alloc(main),
            &NSArray::from_retained_slice(&share_items(items)),
            None,
        );
        sheet.setCompletionWithItemsHandler(RcBlock::as_ptr(&done));
        sheet
    };
    // An iPad shows it as a popover, and stops an application that does not
    // say where.
    if let Some(popover) = sheet.popoverPresentationController() {
        popover.setSourceView(Some(view));
        popover.setSourceRect(source(from, view));
    }
    present(&sheet, ticket, view);
}

fn print(item: &Item, ticket: Ticket, view: &UIView) {
    let main = view.mtm();
    let controller = UIPrintInteractionController::sharedPrintController(main);
    // One controller serves every print, so what the last one left is cleared.
    // SAFETY: none, a URL the system said it can print, or a formatter.
    #[allow(unsafe_code, reason = "naming what to print")]
    unsafe {
        controller.setPrintFormatter(None);
        controller.setPrintingItem(None);
        let words = match item {
            Item::Text(text) | Item::Link(text) => Some(text.clone()),
            Item::File(file) => {
                let path = path_of(file);
                let url = file_url(path);
                if UIPrintInteractionController::canPrintURL(&url, main) {
                    controller.setPrintingItem(Some(&url));
                    None
                } else {
                    let Ok(text) = std::fs::read_to_string(path) else {
                        return ticket.answer(Err(Refusal::NothingSetUp));
                    };
                    Some(text)
                }
            }
        };
        if let Some(words) = words {
            controller.setPrintFormatter(Some(&UISimpleTextPrintFormatter::initWithText(
                UISimpleTextPrintFormatter::alloc(),
                &NSString::from_str(&words),
            )));
        }
    }
    let done = RcBlock::new(
        move |_: std::ptr::NonNull<UIPrintInteractionController>,
              completed: Bool,
              error: *mut NSError| {
            ticket.answer(finished(completed.as_bool(), error));
        },
    );
    // SAFETY: a block of the shape it names, called on the main thread.
    #[allow(unsafe_code, reason = "opening the print panel")]
    let shown = unsafe {
        controller.presentFromRect_inView_animated_completionHandler(
            source(None, view),
            view,
            true,
            RcBlock::as_ptr(&done),
        )
    };
    if !shown {
        ticket.answer(Err(Refusal::Failed));
    }
}
