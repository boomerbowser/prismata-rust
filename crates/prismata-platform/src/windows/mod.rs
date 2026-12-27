//! Windows (design 04 §4). Everything here is used on the thread that owns the
//! application's windows.

mod board;
mod hidden;
mod keyboard;
mod panels;
#[doc(hidden)]
pub mod printing;
mod reader;
mod settings;
mod store;

use windows::System::Profile::AnalyticsInfo;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::WinRT::{RO_INIT_SINGLETHREADED, RoInitialize};

use crate::capabilities::{Capabilities, System};
use crate::menus::{Chosen, Menu, SystemMenus};
use crate::service::{Answer, Haptics, Panel, Platform, Refusal};
use crate::settings::Settings;

pub use board::WindowsClipboard;
pub use keyboard::WindowsKeyboard;
pub use reader::WindowsReader;
pub use settings::WindowsSettings;

/// Windows' services, for one window.
#[derive(Debug)]
pub struct WindowsPlatform {
    window: isize,
    settings: WindowsSettings,
}

impl WindowsPlatform {
    /// The services for `window`, an `HWND` of this thread. Zero is no window:
    /// a panel then stands on its own, and there is no sharing.
    ///
    /// # Errors
    ///
    /// [`Refusal::Failed`] where Windows gives this thread no message queue.
    pub fn new(window: isize) -> Result<Self, Refusal> {
        // SAFETY: asks for the kind of thread a window needs. An application
        // that has asked already keeps what it asked for.
        #[allow(unsafe_code, reason = "starting the Windows Runtime")]
        let _ = unsafe { RoInitialize(RO_INIT_SINGLETHREADED) };
        hidden::window().map_err(|_| Refusal::Failed)?;
        Ok(Self {
            window,
            settings: WindowsSettings::new(),
        })
    }

    fn owner(&self) -> HWND {
        HWND(self.window as *mut core::ffi::c_void)
    }
}

/// The build, which is what tells Windows 11 from 10.
fn build() -> Option<u32> {
    const BUILD: u32 = 16;
    let whole = AnalyticsInfo::VersionInfo()
        .and_then(|v| v.DeviceFamilyVersion())
        .ok()?;
    let whole: u64 = whole.to_string_lossy().parse().ok()?;
    u32::try_from((whole >> BUILD) & u64::from(u16::MAX)).ok()
}

impl Platform for WindowsPlatform {
    fn capabilities(&self) -> Capabilities {
        // Windows 11 began at this build, and calls itself 10 everywhere else.
        const ELEVEN: u32 = 22_000;
        Capabilities {
            system: System::Windows,
            major: build().map(|b| if b >= ELEVEN { 11 } else { 10 }),
            // Windows plays touch feedback on the pen or finger that touched,
            // which comes with input (F-11).
            haptics: false,
            open_file: true,
            save_file: true,
            choose_folder: true,
            choose_photos: true,
            share: self.window != 0,
            print: self.window != 0,
            notify: true,
            confirm_person: self.window != 0,
            menu_bar: false,
        }
    }

    fn settings(&self) -> &dyn Settings {
        &self.settings
    }

    fn haptics(&self) -> &dyn Haptics {
        self
    }

    fn menus(&self) -> &dyn SystemMenus {
        self
    }

    fn open(&self, panel: Panel, answer: Answer) {
        if self.capabilities().has(&panel) {
            panels::open(panel, answer, self.owner());
        } else {
            answer(Err(Refusal::Unsupported));
        }
    }
}

impl Haptics for WindowsPlatform {
    fn play(&self, _: prismata_core::haptics::Cue) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}

/// Windows draws a menu bar inside the window, where the component draws it.
impl SystemMenus for WindowsPlatform {
    fn set(&self, _: &[Menu], _: Chosen) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}
