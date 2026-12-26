//! An iPhone, an iPad or an Apple TV as one platform.

#[cfg(target_os = "ios")]
use objc2::MainThreadOnly;
use objc2::rc::Retained;
use objc2_foundation::NSProcessInfo;
use objc2_ui_kit::UIView;

use super::TouchSettings;
use crate::capabilities::{Capabilities, System};
use crate::menus::{Chosen, Menu, SystemMenus};
use crate::service::{Answer, Haptics, Panel, Platform, Refusal};
use crate::settings::Settings;

/// The services of the device, for the view Prismata draws in.
#[derive(Debug)]
pub struct TouchPlatform {
    #[cfg(target_os = "ios")]
    view: Retained<UIView>,
    settings: TouchSettings,
    #[cfg(target_os = "ios")]
    haptics: super::TouchHaptics,
}

impl TouchPlatform {
    /// The services for `view`. A view is only ever held on the main thread.
    #[must_use]
    pub fn new(view: &Retained<UIView>) -> Self {
        Self {
            settings: TouchSettings::new(view.clone()),
            #[cfg(target_os = "ios")]
            haptics: super::TouchHaptics::new(view.clone()),
            #[cfg(target_os = "ios")]
            view: view.clone(),
        }
    }
}

/// What the device does not have.
struct Absent;

impl SystemMenus for Absent {
    fn set(&self, _: &[Menu], _: Chosen) -> Result<(), Refusal> {
        // The iPad's keyboard menu is still to come (F-07).
        Err(Refusal::Unsupported)
    }
}

#[cfg(target_os = "tvos")]
impl Haptics for Absent {
    fn play(&self, _: prismata_core::haptics::Cue) -> Result<(), Refusal> {
        Err(Refusal::Unsupported)
    }
}

impl Platform for TouchPlatform {
    fn capabilities(&self) -> Capabilities {
        let version = NSProcessInfo::processInfo().operatingSystemVersion();
        let major = u32::try_from(version.majorVersion).ok();
        #[cfg(target_os = "tvos")]
        return Capabilities {
            major,
            ..Capabilities::none(System::TvOs)
        };
        #[cfg(target_os = "ios")]
        Capabilities {
            system: System::Ios,
            major,
            haptics: self.haptics.available(),
            open_file: true,
            save_file: true,
            choose_folder: true,
            choose_photos: true,
            share: true,
            print: super::sheets::prints(self.view.mtm()),
            notify: super::asking::bundled(),
            confirm_person: true,
            menu_bar: false,
        }
    }

    fn settings(&self) -> &dyn Settings {
        &self.settings
    }

    fn haptics(&self) -> &dyn Haptics {
        #[cfg(target_os = "ios")]
        return &self.haptics;
        #[cfg(target_os = "tvos")]
        &Absent
    }

    fn menus(&self) -> &dyn SystemMenus {
        &Absent
    }

    fn open(&self, panel: Panel, answer: Answer) {
        #[cfg(target_os = "ios")]
        super::sheets::open(panel, answer, &self.view);
        #[cfg(target_os = "tvos")]
        {
            let _ = panel;
            answer(Err(Refusal::Unsupported));
        }
    }
}
