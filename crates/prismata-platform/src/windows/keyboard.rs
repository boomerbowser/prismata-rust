//! What a person types on Windows: the keyboards of every language, the emoji
//! panel, handwriting and voice typing, through Text Services (design 08 §4).

#![allow(clippy::wildcard_imports, reason = "Text Services' own names")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use prismata_text::typing::{Capitals, Content, Keys, Notice, Watch};
use prismata_text::{Change, Entry, Typing};
use windows::UI::ViewManagement::InputPane;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::System::WinRT::{
    IInputPaneInterop, RO_INIT_SINGLETHREADED, RoGetActivationFactory, RoInitialize,
};
use windows::Win32::UI::TextServices::*;
use windows::core::{HSTRING, Result, h};

use super::store::{Door, Store, close};
use crate::service::Refusal;

/// What Text Services has of one field.
struct Document {
    manager: ITfDocumentMgr,
    store: Rc<Store>,
}

/// Windows' keyboards, for one window.
pub struct WindowsKeyboard {
    window: HWND,
    typing: Rc<dyn Typing>,
    changed: Rc<dyn Fn()>,
    services: ITfThreadMgr,
    client: u32,
    watch: RefCell<Watch>,
    document: RefCell<Option<Document>>,
    /// How long the words were when Text Services last knew them.
    length: Cell<usize>,
    /// The first half of a letter that comes in two.
    half: Cell<Option<u16>>,
}

impl core::fmt::Debug for WindowsKeyboard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WindowsKeyboard")
            .field("window", &self.window)
            .finish_non_exhaustive()
    }
}

/// What a field is for, in Windows' words.
fn scope(entry: Entry) -> InputScope {
    match (entry.keys, entry.content) {
        (Keys::Digits, _) if entry.secret => IS_NUMERIC_PASSWORD,
        _ if entry.secret => IS_PASSWORD,
        (_, Some(content)) => match content {
            Content::Name => IS_PERSONALNAME_FULLNAME,
            Content::GivenName => IS_PERSONALNAME_GIVENNAME,
            Content::FamilyName => IS_PERSONALNAME_SURNAME,
            Content::Email => IS_EMAIL_SMTPEMAILADDRESS,
            Content::Phone => IS_TELEPHONE_FULLTELEPHONENUMBER,
            Content::Street => IS_ADDRESS_STREET,
            Content::City => IS_ADDRESS_CITY,
            Content::Region => IS_ADDRESS_STATEORPROVINCE,
            Content::PostalCode => IS_ADDRESS_POSTALCODE,
            Content::Country => IS_ADDRESS_COUNTRYNAME,
            Content::Username => IS_LOGINNAME,
            Content::OneTimeCode => IS_NUMERIC_PIN,
            Content::Password | Content::NewPassword => IS_PASSWORD,
            _ => IS_DEFAULT,
        },
        (Keys::Number, _) => IS_NUMBER,
        (Keys::Digits, _) => IS_DIGITS,
        (Keys::Email, _) => IS_EMAIL_SMTPEMAILADDRESS,
        (Keys::Phone, _) => IS_TELEPHONE_FULLTELEPHONENUMBER,
        (Keys::Address, _) => IS_URL,
        (Keys::Search, _) => IS_SEARCH,
        // Nothing of it is kept or learnt from, as of a code.
        _ if !entry.corrects && entry.capitals == Capitals::None => IS_PRIVATE,
        _ => IS_DEFAULT,
    }
}

impl WindowsKeyboard {
    /// Lets Windows' keyboards type into what `typing` has. `window` is an `HWND`
    /// of this thread, and `changed` asks for a frame.
    ///
    /// # Errors
    ///
    /// [`Refusal::Failed`] where Windows has no Text Services to give, as a
    /// server without a desktop.
    pub fn new(
        window: isize,
        typing: Rc<dyn Typing>,
        changed: Rc<dyn Fn()>,
    ) -> core::result::Result<Self, Refusal> {
        let window = HWND(window as *mut core::ffi::c_void);
        #[allow(unsafe_code, reason = "starting Text Services")]
        // SAFETY: the kind of thread that a window needs, and Text Services' own
        // object for it. An application that asked already keeps what it asked for.
        let (services, client) = unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            let services: ITfThreadMgr =
                CoCreateInstance(&CLSID_TF_ThreadMgr, None, CLSCTX_INPROC_SERVER)
                    .map_err(|_| Refusal::Failed)?;
            let client = services.Activate().map_err(|_| Refusal::Failed)?;
            (services, client)
        };
        Ok(Self {
            window,
            typing,
            changed,
            services,
            client,
            watch: RefCell::new(Watch::new()),
            document: RefCell::default(),
            length: Cell::new(0),
            half: Cell::new(None),
        })
    }

    /// Tells Windows what the last frame changed. A host calls this after each.
    pub fn frame(&self) {
        let store = self.document.borrow().as_ref().map(|d| d.store.clone());
        if let Some(store) = &store
            && store.wrote.take()
        {
            // Text Services knows of its own changes, unless fewer came of them.
            if store.fewer.take() {
                store.others(self.length.get());
            }
            self.watch.borrow_mut().knows(&*self.typing);
        }
        let notices = self.watch.borrow_mut().look(&*self.typing);
        for notice in notices {
            match (notice, &store) {
                (Notice::Began(entry), _) => {
                    let _ = self.begin(entry);
                }
                (Notice::Ended, _) => self.end(),
                (Notice::Words(_), Some(store)) => store.others(self.length.get()),
                (Notice::Selected(_), Some(store)) => store.selected(),
                (Notice::Moved(_), Some(store)) => store.moved(),
                _ => {}
            }
        }
        self.length
            .set(self.typing.standing().map_or(0, |s| s.length));
    }

    /// A letter of `WM_CHAR`: what a key is, where no keyboard of Text Services
    /// had it. Returns whether it was typed.
    pub fn letter(&self, unit: u16) -> bool {
        let units: Vec<u16> = self.half.take().into_iter().chain([unit]).collect();
        if (0xD800..0xDC00).contains(&unit) {
            self.half.set(Some(unit));
            return true;
        }
        let words = String::from_utf16_lossy(&units);
        // What these keys do was told as they went down.
        if words.chars().any(char::is_control) {
            return false;
        }
        let did = self.typing.change(Change::Insert { words, over: None });
        if did {
            let store = self.document.borrow().as_ref().map(|d| d.store.clone());
            if let Some(store) = store {
                store.others(self.length.get());
            }
            self.length
                .set(self.typing.standing().map_or(0, |s| s.length));
            self.watch.borrow_mut().knows(&*self.typing);
            (self.changed)();
        }
        did
    }

    /// A finger or a pen touched the field: the keyboard on the screen comes, on
    /// a computer that has no other.
    pub fn touched(&self) {
        let shown = || -> Result<bool> {
            let class: &HSTRING = h!("Windows.UI.ViewManagement.InputPane");
            #[allow(unsafe_code, reason = "Windows' own way from a window to its pane")]
            // SAFETY: a class of Windows' own, and a live window.
            let pane: InputPane = unsafe {
                let of: IInputPaneInterop = RoGetActivationFactory(class)?;
                of.GetForWindow(self.window)?
            };
            pane.TryShow()
        };
        if self.typing.entry().is_some_and(|e| !e.read_only) {
            let _ = shown();
        }
    }

    #[allow(unsafe_code, reason = "Text Services' own calls")]
    fn begin(&self, entry: Entry) -> Result<()> {
        self.half.set(None);
        let Some(now) = self.typing.standing().filter(|_| !entry.read_only) else {
            self.end();
            return Ok(());
        };
        let store = Rc::new(Store::new(
            Rc::clone(&self.typing),
            self.window,
            now.field,
            scope(entry),
            Rc::clone(&self.changed),
        ));
        // SAFETY: objects of Text Services' own and this field's store, on the
        // thread of the window.
        let manager = unsafe {
            let manager = self.services.CreateDocumentMgr()?;
            let (mut context, mut cookie) = (None, 0);
            let owner = Door::open(&store);
            manager.CreateContext(self.client, 0, &owner, &raw mut context, &raw mut cookie)?;
            let context = context.ok_or(windows::Win32::Foundation::E_FAIL)?;
            if entry.secret {
                // No keyboard that composes, and none that learns.
                let of: ITfCompartmentMgr = windows::core::Interface::cast(&context)?;
                let off = of.GetCompartment(&GUID_COMPARTMENT_KEYBOARD_DISABLED)?;
                off.SetValue(self.client, &VARIANT::from(1))?;
            }
            manager.Push(&context)?;
            manager
        };
        let before = self.document.replace(Some(Document {
            manager: manager.clone(),
            store,
        }));
        // SAFETY: a live window, and a document that this keeps.
        unsafe {
            let _ = self.services.AssociateFocus(self.window, &manager);
            self.services.SetFocus(&manager)?;
        }
        done_with(before);
        Ok(())
    }

    #[allow(unsafe_code, reason = "Text Services' own call")]
    fn end(&self) {
        self.half.set(None);
        let before = self.document.take();
        // SAFETY: a live window, and none for it.
        let _ = unsafe { self.services.AssociateFocus(self.window, None) };
        done_with(before);
    }
}

#[allow(unsafe_code, reason = "Text Services' own call")]
fn done_with(document: Option<Document>) {
    /// Everything that is on it.
    const ALL: u32 = 1;
    if let Some(document) = document {
        close(&document.store);
        // SAFETY: a document that this made, and nobody has any more.
        let _ = unsafe { document.manager.Pop(ALL) };
    }
}

impl Drop for WindowsKeyboard {
    #[allow(unsafe_code, reason = "Text Services' own call")]
    fn drop(&mut self) {
        self.end();
        // SAFETY: once for the once that it was activated.
        let _ = unsafe { self.services.Deactivate() };
    }
}
