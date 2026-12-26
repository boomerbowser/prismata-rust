//! A window that is never shown, for what Windows tells only to a window, and
//! for coming home from its other threads.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Mutex, PoisonError};

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Power::RegisterPowerSettingNotification;
use windows::Win32::System::SystemServices::GUID_POWER_SAVING_STATUS;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DEVICE_NOTIFY_WINDOW_HANDLE, DefWindowProcW, PostMessageW, RegisterClassW,
    WINDOW_EX_STYLE, WINDOW_STYLE, WM_APP, WM_POWERBROADCAST, WM_SETTINGCHANGE, WM_SYSCOLORCHANGE,
    WM_THEMECHANGED, WNDCLASSW,
};
use windows::core::{Result, w};

type Work = Box<dyn FnOnce()>;

thread_local! {
    static WINDOW: OnceCell<HWND> = const { OnceCell::new() };
    static LISTENERS: RefCell<HashMap<u64, Rc<dyn Fn()>>> = RefCell::default();
    static LATER: RefCell<HashMap<u64, Work>> = RefCell::default();
    static NEXT: Cell<u64> = const { Cell::new(0) };
}

/// Asks for what [`later`] kept.
const COME: u32 = WM_APP;

fn next() -> u64 {
    let id = NEXT.get();
    NEXT.set(id.wrapping_add(1));
    id
}

/// This thread's hidden window, made the first time.
pub(super) fn window() -> Result<HWND> {
    WINDOW.with(|kept| {
        if let Some(window) = kept.get() {
            return Ok(*window);
        }
        let class = w!("prismata.hidden");
        // SAFETY: a class with this file's own procedure, and one window of
        // it. A second registration on another thread fails and is not needed.
        // The window is a top-level one that is never shown, because a
        // message-only window is not told of a changed setting.
        #[allow(unsafe_code, reason = "making a window")]
        let window = unsafe {
            let program = GetModuleHandleW(None)?.into();
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(told),
                hInstance: program,
                lpszClassName: class,
                ..WNDCLASSW::default()
            });
            let window = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                class,
                None,
                WINDOW_STYLE(0),
                0,
                0,
                0,
                0,
                None,
                None,
                Some(program),
                None,
            )?;
            // Where it cannot be asked for, energy saver is read with the rest.
            let _ = RegisterPowerSettingNotification(
                window.into(),
                &GUID_POWER_SAVING_STATUS,
                DEVICE_NOTIFY_WINDOW_HANDLE,
            );
            window
        };
        Ok(*kept.get_or_init(|| window))
    })
}

#[allow(unsafe_code, reason = "a window procedure")]
unsafe extern "system" fn told(window: HWND, what: u32, a: WPARAM, b: LPARAM) -> LRESULT {
    match what {
        WM_SETTINGCHANGE | WM_SYSCOLORCHANGE | WM_THEMECHANGED | WM_POWERBROADCAST => {
            // A listener may stop itself, or another, while it is told.
            let all: Vec<_> = LISTENERS.with_borrow(|l| l.values().cloned().collect());
            for one in all {
                quietly(|| one());
            }
        }
        COME => {
            let id = u64::try_from(a.0).unwrap_or(u64::MAX);
            if let Some(work) = LATER.with_borrow_mut(|l| l.remove(&id)) {
                quietly(work);
            }
            for bring in brought_to(window) {
                quietly(bring);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    // SAFETY: what Windows passed, handed on.
    unsafe { DefWindowProcW(window, what, a, b) }
}

/// A panic must not cross into Windows.
fn quietly(work: impl FnOnce()) {
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
}

/// Calls `notice` whenever a setting may have changed, until it is forgotten.
pub(super) fn listen(notice: Rc<dyn Fn()>) -> u64 {
    let id = next();
    LISTENERS.with_borrow_mut(|l| l.insert(id, notice));
    id
}

/// Stops one that [`listen`] began.
pub(super) fn forget(id: u64) {
    LISTENERS.with_borrow_mut(|l| l.remove(&id));
}

/// Does `work` once this thread is back at its messages.
pub(super) fn later(work: impl FnOnce() + 'static) -> Result<()> {
    let window = window()?;
    let id = next();
    LATER.with_borrow_mut(|l| l.insert(id, Box::new(work)));
    come(window, id)
}

fn come(window: HWND, id: u64) -> Result<()> {
    // SAFETY: a message with a number in it, to this file's own window.
    #[allow(unsafe_code, reason = "sending a message")]
    unsafe {
        PostMessageW(
            Some(window),
            COME,
            WPARAM(usize::try_from(id).unwrap_or(usize::MAX)),
            LPARAM(0),
        )
    }
}

type Bring = Box<dyn FnOnce() + Send>;

/// What other threads have brought, and the window each is for.
static BROUGHT: Mutex<Vec<(isize, Bring)>> = Mutex::new(Vec::new());

/// Takes what was brought for `window`, and leaves what is for others.
fn brought_to(window: HWND) -> Vec<Bring> {
    let mut all = BROUGHT.lock().unwrap_or_else(PoisonError::into_inner);
    let (here, elsewhere) = std::mem::take(&mut *all)
        .into_iter()
        .partition::<Vec<_>, _>(|(to, _)| *to == window.0 as isize);
    *all = elsewhere;
    here.into_iter().map(|(_, bring)| bring).collect()
}

/// The way home from another thread.
#[derive(Debug, Clone, Copy)]
pub(super) struct Home(isize);

impl Home {
    /// The way back to this thread.
    pub(super) fn here() -> Result<Self> {
        Ok(Self(window()?.0 as isize))
    }

    /// Does `work` on the thread this was made on.
    pub(super) fn bring(self, work: impl FnOnce() + Send + 'static) {
        BROUGHT
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((self.0, Box::new(work)));
        let _ = come(HWND(self.0 as *mut core::ffi::c_void), u64::MAX);
    }
}
