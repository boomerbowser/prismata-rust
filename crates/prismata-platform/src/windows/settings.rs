//! Windows' settings (design 04 §4.1).

use windows::System::Power::{EnergySaverStatus, PowerManager};
use windows::UI::Color;
use windows::UI::ViewManagement::{AccessibilitySettings, UIColorType, UIElementType, UISettings};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::BOOL;

use super::hidden;
use crate::settings::{Accent, Contrast, Notices, Scheme, Settings, SystemSettings};

/// Windows' settings.
#[derive(Debug, Default)]
pub struct WindowsSettings(());

impl WindowsSettings {
    /// The settings of the person who is signed in.
    #[must_use]
    pub fn new() -> Self {
        Self(())
    }
}

fn of_windows(colour: Color) -> Accent {
    let part = |v: u8| f64::from(v) / f64::from(u8::MAX);
    Accent {
        red: part(colour.R),
        green: part(colour.G),
        blue: part(colour.B),
    }
}

/// A setting that is on or off.
fn asked(what: SYSTEM_PARAMETERS_INFO_ACTION) -> Option<bool> {
    let mut on = BOOL(0);
    // SAFETY: each of the two questions asked here writes one BOOL.
    #[allow(unsafe_code, reason = "asking Windows for a setting")]
    let answered = unsafe {
        SystemParametersInfoW(
            what,
            0,
            Some((&raw mut on).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    answered.is_ok().then(|| on.as_bool())
}

impl Settings for WindowsSettings {
    fn read(&self) -> SystemSettings {
        // One that was made before a change can keep the old value (S-09).
        let now = UISettings::new().ok();
        let colour = |which| now.as_ref()?.GetColorValue(which).ok();
        let forced = AccessibilitySettings::new()
            .and_then(|a| a.HighContrast())
            .ok();
        let element = |which| {
            let colour = now.as_ref()?.UIElementColor(which).ok();
            colour.map(of_windows)
        };
        SystemSettings {
            // Windows has no word for it: its own background says it.
            scheme: colour(UIColorType::Background).map(|c| {
                if c.R < u8::MAX / 2 {
                    Scheme::Dark
                } else {
                    Scheme::Light
                }
            }),
            reduced_motion: asked(SPI_GETCLIENTAREAANIMATION).map(|on| !on),
            reduced_transparency: now
                .as_ref()
                .and_then(|n| n.AdvancedEffectsEnabled().ok())
                .map(|on| !on),
            // A contrast theme replaces the colours, and is the only way here
            // to ask for more contrast.
            more_contrast: None,
            forced_colours: forced,
            contrast: forced.filter(|on| *on).and_then(|_| {
                Some(Contrast {
                    canvas: element(UIElementType::Window)?,
                    text: element(UIElementType::WindowText)?,
                })
            }),
            text_scale: now.as_ref().and_then(|n| n.TextScaleFactor().ok()),
            screen_reader: asked(SPI_GETSCREENREADER),
            power_saving: PowerManager::EnergySaverStatus()
                .ok()
                .map(|s| s == EnergySaverStatus::On),
            // Windows keeps this to itself.
            heat: None,
            accent: colour(UIColorType::Accent).map(of_windows),
        }
    }

    fn language(&self) -> Option<String> {
        let all = windows::System::UserProfile::GlobalizationPreferences::Languages().ok()?;
        all.GetAt(0).ok().map(|first| first.to_string_lossy())
    }

    fn on_notice(&self, notice: Box<dyn Fn()>) -> Notices {
        if hidden::window().is_err() {
            return Notices::none();
        }
        let id = hidden::listen(notice.into());
        Notices::new(move || hidden::forget(id))
    }
}
