//! Apple's systems. macOS so far; iOS, iPadOS and tvOS follow in F-07.

pub mod haptics;
pub mod mac;
pub mod menus;
mod panels;

use objc2::MainThreadMarker;
use objc2_foundation::NSProcessInfo;

pub use haptics::MacHaptics;
pub use mac::MacSettings;
pub use menus::MacMenus;

use crate::capabilities::{Capabilities, System};
use crate::menus::SystemMenus;
use crate::service::{Answer, Haptics, Panel, Platform};
use crate::settings::Settings;

/// A Mac's services. Made and asked on the main thread only.
#[derive(Debug)]
pub struct MacPlatform {
    main: MainThreadMarker,
    settings: MacSettings,
    haptics: MacHaptics,
    menus: MacMenus,
}

impl MacPlatform {
    /// On the main thread, the Mac; elsewhere, nothing.
    #[must_use]
    pub fn new() -> Option<Self> {
        Some(Self {
            main: MainThreadMarker::new()?,
            settings: MacSettings::new()?,
            haptics: MacHaptics::new()?,
            menus: MacMenus::new()?,
        })
    }
}

impl Platform for MacPlatform {
    fn capabilities(&self) -> Capabilities {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        Capabilities {
            system: System::MacOs,
            major: u32::try_from(version.majorVersion).ok(),
            haptics: true,
            open_file: true,
            save_file: true,
            choose_folder: true,
            // The photo picker is still to come (F-07).
            choose_photos: false,
            share: true,
            print: true,
            notify: panels::bundled(),
            confirm_person: true,
            menu_bar: true,
        }
    }

    fn settings(&self) -> &dyn Settings {
        &self.settings
    }

    fn haptics(&self) -> &dyn Haptics {
        &self.haptics
    }

    fn menus(&self) -> &dyn SystemMenus {
        &self.menus
    }

    fn open(&self, panel: Panel, answer: Answer) {
        panels::open(panel, answer, self.main);
    }
}
