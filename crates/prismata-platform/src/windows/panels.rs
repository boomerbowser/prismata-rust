//! The panels Windows draws (design 04 §4.5).

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use windows::ApplicationModel::DataTransfer::{
    DataPackage, DataRequestedEventArgs, DataTransferManager,
};
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Security::Credentials::UI::{UserConsentVerificationResult, UserConsentVerifier};
use windows::Storage::{IStorageItem, StorageFile};
use windows::UI::Notifications::{NotificationSetting, ToastNotificationManager};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CLASSES_ROOT, KEY_READ, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::Win32::System::WinRT::IUserConsentVerifierInterop;
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_ALLOWMULTISELECT, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, FileSaveDialog,
    IDataTransferManagerInterop, IFileDialog, IFileOpenDialog, IFileSaveDialog, IShellItem,
    SIGDN_FILESYSPATH,
};
use windows::core::{
    Error, HSTRING, IInspectable, Interface, PCWSTR, PWSTR, Ref, Result, factory, w,
};
use windows_collections::IIterable;
use windows_future::{AsyncOperationCompletedHandler, IAsyncOperation};

use super::hidden::{self, Home};
use super::printing;
use crate::document::Document;
use crate::service::{Answer, Item, Outcome, Panel, Refusal};

type Reply = core::result::Result<Outcome, Refusal>;

/// An answer that several may give, and the first does.
#[derive(Clone)]
struct Once(Rc<RefCell<Option<Answer>>>);

impl Once {
    fn new(answer: Answer) -> Self {
        Self(Rc::new(RefCell::new(Some(answer))))
    }

    fn answer(&self, reply: Reply) {
        let answer = self.0.borrow_mut().take();
        if let Some(answer) = answer {
            answer(reply);
        }
    }
}

/// Windows' own reason, as a kind.
fn refusal(why: &Error) -> Refusal {
    if why.code() == ERROR_CANCELLED.to_hresult() {
        Refusal::Cancelled
    } else {
        Refusal::Failed
    }
}

/// Opens `panel`; `answer` is called once.
pub(super) fn open(panel: Panel, answer: Answer, owner: HWND) {
    let once = Once::new(answer);
    let told = once.clone();
    // A file panel runs the thread's messages until it closes. It starts from
    // the message queue, so that whoever asked is done with its own work.
    let asked = hidden::later(move || match panel {
        Panel::OpenFile { kinds, many } => {
            told.answer(choose(open_panel(Some(&kinds), many), owner));
        }
        Panel::ChoosePhotos { most } => {
            let kinds = ["image/*".to_owned(), "video/*".to_owned()];
            let reply = choose(open_panel(Some(&kinds), most != Some(1)), owner);
            told.answer(at_most(reply, most));
        }
        Panel::ChooseFolder => told.answer(choose(open_panel(None, false), owner)),
        Panel::SaveFile { name } => told.answer(save(save_panel(&name), owner)),
        Panel::Share { items, .. } => {
            if let Err(why) = share(&items, &told, owner) {
                told.answer(Err(refusal(&why)));
            }
        }
        Panel::LeaveToNotify => told.answer(leave_to_notify()),
        Panel::ConfirmPerson { reason } => {
            if let Err(why) = confirm_person(&reason, &told, owner) {
                told.answer(Err(refusal(&why)));
            }
        }
        Panel::Print { item } => told.answer(printing::print(&item, owner)),
    });
    if asked.is_err() {
        once.answer(Err(Refusal::Failed));
    }
}

/// The dialog has no limit of its own.
fn at_most(reply: Reply, most: Option<u32>) -> Reply {
    reply.map(|outcome| match (outcome, most) {
        (Outcome::Files(mut files), Some(most)) => {
            files.truncate(usize::try_from(most).unwrap_or(usize::MAX));
            Outcome::Files(files)
        }
        (outcome, _) => outcome,
    })
}

// ------------------------------------------------------------------- files

const KINDS: PCWSTR = w!("MIME\\Database\\Content Type");

/// The endings Windows has for a media type, as `*.png;*.jpg`. `image/*` is
/// every one it knows. Empty where it knows none.
fn endings(kind: &str) -> String {
    let mut found = Vec::new();
    if let Some(family) = kind.strip_suffix('*') {
        for name in every_kind() {
            if name.to_ascii_lowercase().starts_with(family) {
                found.extend(ending(&name));
            }
        }
    } else {
        found.extend(ending(kind));
    }
    found.sort();
    found.dedup();
    found
        .iter()
        .map(|e| format!("*{e}"))
        .collect::<Vec<_>>()
        .join(";")
}

/// `.png` for `image/png`.
fn ending(kind: &str) -> Option<String> {
    let key = HSTRING::from(format!("MIME\\Database\\Content Type\\{kind}"));
    let mut text = [0u16; 64];
    let mut bytes = u32::try_from(size_of_val(&text)).ok()?;
    // SAFETY: a buffer of 64 characters, and its size in bytes.
    #[allow(unsafe_code, reason = "reading the registry")]
    let read = unsafe {
        RegGetValueW(
            HKEY_CLASSES_ROOT,
            &key,
            w!("Extension"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut bytes),
        )
    };
    let text = text.split(|c| *c == 0).next().unwrap_or_default();
    (read.is_ok() && !text.is_empty()).then(|| String::from_utf16_lossy(text))
}

/// Every media type Windows knows.
fn every_kind() -> Vec<String> {
    let mut all = Vec::new();
    let mut key = HKEY::default();
    // SAFETY: a key opened, read and closed here. Each name is written into a
    // buffer whose length is passed, and comes back with its own length.
    #[allow(unsafe_code, reason = "reading the registry")]
    unsafe {
        if RegOpenKeyExW(HKEY_CLASSES_ROOT, KINDS, None, KEY_READ, &raw mut key).is_err() {
            return all;
        }
        for i in 0.. {
            let mut name = [0u16; 256];
            let mut long = u32::try_from(name.len()).unwrap_or(0);
            let read = RegEnumKeyExW(
                key,
                i,
                Some(PWSTR(name.as_mut_ptr())),
                &raw mut long,
                None,
                None,
                None,
                None,
            );
            if read.is_err() {
                break;
            }
            let long = usize::try_from(long).unwrap_or(0);
            all.push(String::from_utf16_lossy(
                name.get(..long).unwrap_or_default(),
            ));
        }
        let _ = RegCloseKey(key);
    }
    all
}

/// For files of `kinds`, or for a folder.
pub(super) fn open_panel(kinds: Option<&[String]>, many: bool) -> Result<IFileOpenDialog> {
    // SAFETY: Windows' own dialog, set up before it is shown. It copies the
    // filter, whose text outlives the call.
    #[allow(unsafe_code, reason = "setting up a dialog")]
    unsafe {
        let panel: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?;
        let mut how = panel.GetOptions()? | FOS_FORCEFILESYSTEM;
        if many {
            how |= FOS_ALLOWMULTISELECT;
        }
        if kinds.is_none() {
            how |= FOS_PICKFOLDERS;
        }
        panel.SetOptions(how)?;
        let endings = kinds
            .unwrap_or_default()
            .iter()
            .map(|k| endings(k))
            .filter(|e| !e.is_empty())
            .collect::<Vec<_>>()
            .join(";");
        if !endings.is_empty() {
            let endings = HSTRING::from(endings);
            // The endings are their own name: a word would need the
            // application's language.
            panel.SetFileTypes(&[COMDLG_FILTERSPEC {
                pszName: PCWSTR(endings.as_ptr()),
                pszSpec: PCWSTR(endings.as_ptr()),
            }])?;
        }
        Ok(panel)
    }
}

pub(super) fn save_panel(name: &str) -> Result<IFileSaveDialog> {
    // SAFETY: Windows' own dialog, set up before it is shown.
    #[allow(unsafe_code, reason = "setting up a dialog")]
    unsafe {
        let panel: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_ALL)?;
        panel.SetOptions(panel.GetOptions()? | FOS_FORCEFILESYSTEM)?;
        panel.SetFileName(&HSTRING::from(name))?;
        Ok(panel)
    }
}

fn document(item: &IShellItem) -> Result<Document> {
    // SAFETY: Windows gives a text that is ours to free, and it is read first.
    #[allow(unsafe_code, reason = "reading a path")]
    unsafe {
        let text = item.GetDisplayName(SIGDN_FILESYSPATH)?;
        let path = HSTRING::from_wide(text.as_wide());
        CoTaskMemFree(Some(text.0.cast()));
        Ok(PathBuf::from(path.to_os_string()).into())
    }
}

fn show(panel: &IFileDialog, owner: HWND) -> Result<()> {
    // SAFETY: the owner is a window of this thread, or none.
    #[allow(unsafe_code, reason = "showing a dialog")]
    unsafe {
        panel.Show((!owner.is_invalid()).then_some(owner))
    }
}

fn files(found: Result<Vec<Document>>) -> Reply {
    match found {
        Ok(files) if !files.is_empty() => Ok(Outcome::Files(files)),
        Ok(_) => Err(Refusal::Failed),
        Err(why) => Err(refusal(&why)),
    }
}

fn choose(panel: Result<IFileOpenDialog>, owner: HWND) -> Reply {
    files(panel.and_then(|panel| {
        show(&panel.cast()?, owner)?;
        // SAFETY: what was chosen, once the dialog has closed with a choice.
        #[allow(unsafe_code, reason = "reading what was chosen")]
        unsafe {
            let chosen = panel.GetResults()?;
            (0..chosen.GetCount()?)
                .map(|i| document(&chosen.GetItemAt(i)?))
                .collect()
        }
    }))
}

fn save(panel: Result<IFileSaveDialog>, owner: HWND) -> Reply {
    files(panel.and_then(|panel| {
        show(&panel.cast()?, owner)?;
        // SAFETY: as in `choose`.
        #[allow(unsafe_code, reason = "reading what was chosen")]
        let chosen = unsafe { panel.GetResult()? };
        Ok(vec![document(&chosen)?])
    }))
}

// ----------------------------------------------------------------- sharing

thread_local! {
    /// The manager whose panel is open, kept until the next.
    static SHARING: RefCell<Option<(DataTransferManager, i64)>> = const { RefCell::new(None) };
}

/// Puts `items` in the package Windows shares.
fn pack(items: &[Item], package: &DataPackage) -> Result<()> {
    let mut words = Vec::new();
    let mut files: Vec<Option<IStorageItem>> = Vec::new();
    for item in items {
        match item {
            Item::Text(text) => words.push(text.clone()),
            Item::Link(link) => match Uri::CreateUri(&HSTRING::from(link)) {
                Ok(link) => package.SetWebLink(&link)?,
                // An address Windows cannot read is still words.
                Err(_) => words.push(link.clone()),
            },
            Item::File(file) => {
                let path = file.path().unwrap_or(std::path::Path::new(""));
                let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.join()?;
                files.push(Some(file.cast()?));
            }
        }
    }
    if !words.is_empty() {
        package.SetText(&HSTRING::from(words.join("\n")))?;
    }
    if !files.is_empty() {
        // SAFETY: a `StorageFile` is agile and marshals itself, as its own
        // documentation says, so any thread may use it.
        #[allow(unsafe_code, reason = "a list whose items may go to any thread")]
        let files = unsafe { IIterable::from_unchecked(files) };
        package.SetStorageItems(&files, true)?;
    }
    // Windows shares nothing without a title.
    let title = items.first().map_or_else(String::new, |item| match item {
        Item::Text(text) | Item::Link(text) => text.lines().next().unwrap_or_default().to_owned(),
        Item::File(file) => file.name().to_owned(),
    });
    package.Properties()?.SetTitle(&HSTRING::from(title))
}

fn share(items: &[Item], once: &Once, owner: HWND) -> Result<()> {
    // Packed before the panel opens: reading a file waits, and Windows asks
    // for the package while it holds this thread.
    let package = DataPackage::new()?;
    pack(items, &package)?;
    let home = Home::here()?;
    let ticket = keep(once.clone());
    package.ShareCompleted(&TypedEventHandler::new(move |_, _| {
        home.bring(move || give(ticket, Ok(Outcome::Done)));
        Ok(())
    }))?;
    package.ShareCanceled(&TypedEventHandler::<DataPackage, IInspectable>::new(
        move |_, _| {
            home.bring(move || give(ticket, Err(Refusal::Cancelled)));
            Ok(())
        },
    ))?;
    // SAFETY: the window is one of this thread's.
    #[allow(unsafe_code, reason = "asking for the window's sharing")]
    unsafe {
        let interop: IDataTransferManagerInterop = factory::<DataTransferManager, _>()?;
        let manager: DataTransferManager = interop.GetForWindow(owner)?;
        SHARING.with_borrow_mut(|kept| {
            if let Some((old, token)) = kept.take() {
                let _ = old.RemoveDataRequested(token);
            }
        });
        let token = manager.DataRequested(&TypedEventHandler::new(
            move |_, asked: Ref<'_, DataRequestedEventArgs>| {
                asked.ok()?.Request()?.SetData(&package)
            },
        ))?;
        SHARING.set(Some((manager, token)));
        interop.ShowShareUIForWindow(owner)
    }
}

// ------------------------------------------------- answers from elsewhere

thread_local! {
    static KEPT: RefCell<Vec<Option<Once>>> = const { RefCell::new(Vec::new()) };
}

/// Keeps an answer here, and gives a number that another thread can carry.
fn keep(once: Once) -> usize {
    KEPT.with_borrow_mut(|kept| {
        kept.push(Some(once));
        kept.len().saturating_sub(1)
    })
}

fn give(ticket: usize, reply: Reply) {
    let once = KEPT.with_borrow_mut(|kept| kept.get_mut(ticket).and_then(Option::take));
    if let Some(once) = once {
        once.answer(reply);
    }
}

// ------------------------------------------------- notifying and confirming

/// Windows asks nobody: an application that has a name it knows may notify
/// until the person turns it off.
fn leave_to_notify() -> Reply {
    let setting = ToastNotificationManager::CreateToastNotifier().and_then(|n| n.Setting());
    match setting {
        Ok(NotificationSetting::Enabled) => Ok(Outcome::Done),
        // No name Windows knows: no package, and no shortcut that gives one.
        Err(_) | Ok(NotificationSetting::DisabledByManifest) => Err(Refusal::Undeclared),
        Ok(_) => Err(Refusal::Denied),
    }
}

fn confirm_person(reason: &str, once: &Once, owner: HWND) -> Result<()> {
    // SAFETY: the window is one of this thread's.
    #[allow(unsafe_code, reason = "asking Windows to confirm")]
    let asked: IAsyncOperation<UserConsentVerificationResult> = unsafe {
        factory::<UserConsentVerifier, IUserConsentVerifierInterop>()?
            .RequestVerificationForWindowAsync(owner, &HSTRING::from(reason))?
    };
    let home = Home::here()?;
    let ticket = keep(once.clone());
    asked.SetCompleted(&AsyncOperationCompletedHandler::new(
        move |asked: Ref<'_, IAsyncOperation<UserConsentVerificationResult>>, _| {
            let said = asked.ok().and_then(IAsyncOperation::GetResults);
            home.bring(move || give(ticket, confirmed(&said)));
            Ok(())
        },
    ))
}

fn confirmed(said: &Result<UserConsentVerificationResult>) -> Reply {
    match said {
        Ok(UserConsentVerificationResult::Verified) => Ok(Outcome::Done),
        Ok(UserConsentVerificationResult::Canceled) => Err(Refusal::Cancelled),
        Ok(
            UserConsentVerificationResult::DeviceNotPresent
            | UserConsentVerificationResult::NotConfiguredForUser,
        ) => Err(Refusal::NothingSetUp),
        Ok(
            UserConsentVerificationResult::DisabledByPolicy
            | UserConsentVerificationResult::RetriesExhausted,
        ) => Err(Refusal::Denied),
        _ => Err(Refusal::Failed),
    }
}
