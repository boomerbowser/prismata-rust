//! The settings of an iPhone, an iPad and an Apple TV (design 04 §4.1), read
//! from `UIKit` for the view Prismata draws in.

use std::rc::Rc;

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{class, msg_send};
use objc2_foundation::{
    NSArray, NSNotificationCenter, NSProcessInfo, NSProcessInfoPowerStateDidChangeNotification,
    NSProcessInfoThermalStateDidChangeNotification,
};
use objc2_ui_kit::{
    UIAccessibilityDarkerSystemColorsEnabled,
    UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
    UIAccessibilityIsReduceMotionEnabled, UIAccessibilityIsReduceTransparencyEnabled,
    UIAccessibilityIsVoiceOverRunning, UIAccessibilityReduceMotionStatusDidChangeNotification,
    UIAccessibilityReduceTransparencyStatusDidChangeNotification,
    UIAccessibilityVoiceOverStatusDidChangeNotification, UIFontMetrics, UITraitEnvironment,
    UIUserInterfaceStyle, UIView,
};

use super::shared::{heat, watch_all};
use crate::settings::{Notices, Scheme, Settings, SystemSettings};

/// The settings as they are for one view. Two windows of one iPad application
/// may differ, so there is one of these for each.
#[derive(Debug)]
pub struct TouchSettings {
    view: Retained<UIView>,
}

impl TouchSettings {
    /// The settings for `view`. A view is only ever held on the main thread.
    #[must_use]
    pub fn new(view: Retained<UIView>) -> Self {
        Self { view }
    }

    fn scheme(&self) -> Option<Scheme> {
        // SAFETY: a question about the view, with no input.
        #[allow(unsafe_code, reason = "reading a trait")]
        let style = unsafe { self.view.traitCollection().userInterfaceStyle() };
        match style {
            UIUserInterfaceStyle::Light => Some(Scheme::Light),
            UIUserInterfaceStyle::Dark => Some(Scheme::Dark),
            _ => None,
        }
    }

    /// How much larger the system draws body text than at its usual size.
    fn text_scale(&self) -> f64 {
        // Long enough that rounding to a pixel does not show.
        const LENGTH: u16 = 1000;
        let length = f64::from(LENGTH);
        let traits = self.view.traitCollection();
        UIFontMetrics::defaultMetrics()
            .scaledValueForValue_compatibleWithTraitCollection(length, Some(&traits))
            / length
    }
}

impl Settings for TouchSettings {
    fn read(&self) -> SystemSettings {
        let process = NSProcessInfo::processInfo();
        SystemSettings {
            scheme: self.scheme(),
            reduced_motion: Some(UIAccessibilityIsReduceMotionEnabled()),
            reduced_transparency: Some(UIAccessibilityIsReduceTransparencyEnabled()),
            more_contrast: Some(UIAccessibilityDarkerSystemColorsEnabled()),
            // Neither system replaces an application's colours, and neither
            // has an accent of the person's own.
            forced_colours: None,
            contrast: None,
            accent: None,
            // An Apple TV has no text size to choose.
            text_scale: cfg!(target_os = "ios").then(|| self.text_scale()),
            screen_reader: Some(UIAccessibilityIsVoiceOverRunning()),
            power_saving: cfg!(target_os = "ios").then(|| process.isLowPowerModeEnabled()),
            heat: heat(process.thermalState()),
        }
    }

    fn language(&self) -> Option<String> {
        super::shared::language()
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        let notice: Rc<dyn Fn()> = notice.into();
        // SAFETY: the names are constant strings the frameworks export for the
        // life of the process.
        #[allow(unsafe_code, reason = "reading the frameworks' constants")]
        let names = unsafe {
            [
                UIAccessibilityReduceMotionStatusDidChangeNotification,
                UIAccessibilityReduceTransparencyStatusDidChangeNotification,
                UIAccessibilityDarkerSystemColorsStatusDidChangeNotification,
                UIAccessibilityVoiceOverStatusDidChangeNotification,
                NSProcessInfoPowerStateDidChangeNotification,
                NSProcessInfoThermalStateDidChangeNotification,
            ]
        };
        let centre = NSNotificationCenter::defaultCenter();
        let told = Rc::clone(&notice);
        let watched = watch_all(&names.map(|name| (&*centre, name)), move || told());
        let traits = self.on_trait(notice);
        Notices::new(move || {
            drop(watched);
            drop(traits);
        })
    }
}

impl TouchSettings {
    /// Light or dark has no notice of its own, and the notice of a text size
    /// or a contrast comes before the new value can be read (S-09). The
    /// view's traits say all three once they are in force.
    fn on_trait(&self, notice: Rc<dyn Fn()>) -> Notices {
        let traits: [&AnyClass; 3] = [
            class!(UITraitUserInterfaceStyle),
            class!(UITraitPreferredContentSizeCategory),
            class!(UITraitAccessibilityContrast),
        ];
        let traits = traits.map(AsRef::<AnyObject>::as_ref);
        let traits = NSArray::from_slice(&traits);
        let block = RcBlock::new(move |_: *mut AnyObject, _: *mut AnyObject| notice());
        let view = self.view.clone();
        // SAFETY: `registerForTraitChanges:withHandler:` (iOS 17) takes a list
        // of trait classes and a block of two objects, and gives a token. The
        // block runs on the main thread, where the view and this live.
        #[allow(unsafe_code, reason = "a method the bindings do not have")]
        let token: Retained<AnyObject> =
            unsafe { msg_send![&*view, registerForTraitChanges: &*traits, withHandler: &*block] };
        Notices::new(move || {
            // SAFETY: the token this view gave, used once.
            #[allow(unsafe_code, reason = "a method the bindings do not have")]
            unsafe {
                let () = msg_send![&*view, unregisterForTraitChanges: &*token];
            }
        })
    }
}
