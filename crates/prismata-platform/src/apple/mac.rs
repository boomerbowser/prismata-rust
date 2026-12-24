//! macOS's settings (design 04 §4.1), read from `AppKit` and Foundation.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{NSObjectProtocol, ProtocolObject};
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSColor, NSColorSpace,
    NSSystemColorsDidChangeNotification, NSWorkspace,
    NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_foundation::{
    NSArray, NSDistributedNotificationCenter, NSNotification, NSNotificationCenter,
    NSNotificationName, NSOperationQueue, NSProcessInfo,
    NSProcessInfoPowerStateDidChangeNotification, NSProcessInfoThermalState,
    NSProcessInfoThermalStateDidChangeNotification, NSString,
};

use crate::settings::{Accent, Heat, Notices, Scheme, Settings, SystemSettings};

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

fn heat(state: NSProcessInfoThermalState) -> Option<Heat> {
    match state {
        NSProcessInfoThermalState::Nominal => Some(Heat::Normal),
        NSProcessInfoThermalState::Fair => Some(Heat::Warm),
        NSProcessInfoThermalState::Serious => Some(Heat::Hot),
        NSProcessInfoThermalState::Critical => Some(Heat::Critical),
        _ => None,
    }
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
            // macOS has no text size for every application.
            text_scale: None,
            screen_reader: Some(workspace.isVoiceOverEnabled()),
            power_saving: Some(process.isLowPowerModeEnabled()),
            heat: heat(process.thermalState()),
            accent: accent(),
        }
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        let block = RcBlock::new(move |_: NonNull<NSNotification>| notice());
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
        let watched: Vec<_> = [
            (&*everyone as &NSNotificationCenter, &*theme),
            (&*workspace, display),
            (&*own, colours),
            (&*own, power),
            (&*own, thermal),
        ]
        .into_iter()
        .map(|(centre, name)| watch(centre, name, &block))
        .collect();
        Notices::new(move || {
            for (centre, token) in watched {
                // SAFETY: the token is what this centre gave when it began to
                // watch, and is used once.
                #[allow(unsafe_code, reason = "giving back the centre's own token")]
                unsafe {
                    centre.removeObserver((*token).as_ref());
                };
            }
        })
    }
}

type Token = Retained<ProtocolObject<dyn NSObjectProtocol>>;

fn watch(
    centre: &NSNotificationCenter,
    name: &NSNotificationName,
    block: &RcBlock<dyn Fn(NonNull<NSNotification>)>,
) -> (Retained<NSNotificationCenter>, Token) {
    // SAFETY: the block is called on the main queue, the thread it was made on
    // (`MacSettings` exists only there), so it need not be `Send`. The centre
    // copies it and lets it go with the token.
    #[allow(unsafe_code, reason = "a block that runs on the thread it was made on")]
    let token = unsafe {
        centre.addObserverForName_object_queue_usingBlock(
            Some(name),
            None,
            Some(&NSOperationQueue::mainQueue()),
            block,
        )
    };
    (centre.retain(), token)
}
