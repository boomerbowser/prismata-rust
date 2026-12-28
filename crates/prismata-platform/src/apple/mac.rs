//! macOS's settings (design 04 §4.1), read from `AppKit` and Foundation.

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor, NSColorSpace,
    NSSystemColorsDidChangeNotification, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSArray, NSDistributedNotificationCenter, NSNotificationCenter, NSProcessInfo,
    NSProcessInfoPowerStateDidChangeNotification, NSProcessInfoThermalStateDidChangeNotification,
    NSString,
};

use super::shared::{heat, watch_all};
use crate::settings::{Accent, Notices, Scheme, Settings, SystemSettings};

/// The Mac's settings. `AppKit` answers on the main thread only, so this can be
/// made there and nowhere else.
#[derive(Debug)]
pub struct MacSettings {
    main: MainThreadMarker,
}

impl MacSettings {
    /// On the main thread, the settings; elsewhere, nothing.
    #[must_use]
    pub fn new() -> Option<Self> {
        MainThreadMarker::new().map(|main| Self { main })
    }

    fn scheme(&self) -> Option<Scheme> {
        // SAFETY: both are constant strings that AppKit exports for the life
        // of the process.
        #[allow(unsafe_code, reason = "reading AppKit's constants")]
        let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let look = NSApplication::sharedApplication(self.main).effectiveAppearance();
        // The increased-contrast appearances have names of their own, and match
        // to the plain one they are made from.
        let best = look.bestMatchFromAppearancesWithNames(&NSArray::from_slice(&[light, dark]))?;
        Some(if &*best == dark {
            Scheme::Dark
        } else {
            Scheme::Light
        })
    }
}

fn accent() -> Option<Accent> {
    let colour =
        NSColor::controlAccentColor().colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    Some(Accent {
        red: colour.redComponent(),
        green: colour.greenComponent(),
        blue: colour.blueComponent(),
    })
}

impl Settings for MacSettings {
    fn read(&self) -> SystemSettings {
        let workspace = NSWorkspace::sharedWorkspace();
        let process = NSProcessInfo::processInfo();
        SystemSettings {
            scheme: self.scheme(),
            reduced_motion: Some(workspace.accessibilityDisplayShouldReduceMotion()),
            reduced_transparency: Some(workspace.accessibilityDisplayShouldReduceTransparency()),
            more_contrast: Some(workspace.accessibilityDisplayShouldIncreaseContrast()),
            // Increase Contrast keeps the application's colours.
            forced_colours: None,
            contrast: None,
            // macOS has no text size for every application.
            text_scale: None,
            screen_reader: Some(workspace.isVoiceOverEnabled()),
            power_saving: Some(process.isLowPowerModeEnabled()),
            heat: heat(process.thermalState()),
            accent: accent(),
        }
    }

    fn language(&self) -> Option<String> {
        super::shared::language()
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        // The light or dark change is told to every process, under a name that
        // AppKit has no constant for.
        let everyone = NSDistributedNotificationCenter::defaultCenter();
        let theme = NSString::from_str("AppleInterfaceThemeChangedNotification");
        // SAFETY: the names are constant strings the frameworks export for the
        // life of the process.
        #[allow(unsafe_code, reason = "reading the frameworks' constants")]
        let (display, colours, power, thermal) = unsafe {
            (
                NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
                NSSystemColorsDidChangeNotification,
                NSProcessInfoPowerStateDidChangeNotification,
                NSProcessInfoThermalStateDidChangeNotification,
            )
        };
        let own = NSNotificationCenter::defaultCenter();
        let workspace = NSWorkspace::sharedWorkspace().notificationCenter();
        watch_all(
            &[
                (&everyone, &theme),
                (&workspace, display),
                (&own, colours),
                (&own, power),
                (&own, thermal),
            ],
            notice,
        )
    }
}
