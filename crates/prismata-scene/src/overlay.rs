//! The overlay a dialog arrives over (R-17 to R-20): one of the five, and the
//! paint it takes under the resolution in force (CONTRACT §2, "Overlays").
//!
//! The overlay record in `surface-recipes.json` carries no paint per
//! overlay; each overlay's paint is a resolved custom property, so the scene
//! names the property and the renderer reads its value from the theme.

use alloc::format;
use alloc::string::String;

use prismata_core::fidelity::Tier;
use prismata_core::js::JsValue;
use prismata_core::preferences::Overlay;
use prismata_core::state::overlay_for;
use prismata_core::surfaces::Fallback;

use crate::surface::Resolution;

/// What an overlay is painted with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OverlayPaint {
    /// A resolved property, such as `--pr-overlay-glimmer` or its
    /// `-accessible` form.
    Token(String),
    /// Forced colours: the system's `Canvas` at the accessible opacity
    /// (`overlay.accessible.opacity`).
    ForcedColors,
}

/// The overlay a product chose, as it applies over a panel of `panel`
/// material (`frost`, `resin`, …): `overlay_for` keeps a Frost panel off
/// Reverie (R-21).
#[must_use]
pub fn chosen(choice: Overlay, panel: &str) -> Overlay {
    let name = overlay_for(
        &JsValue::String(choice.as_str().into()),
        &JsValue::String(panel.into()),
    );
    Overlay::parse(name).unwrap_or(Overlay::Glimmer)
}

/// The paint of `overlay` under `resolution`. Opaque effects and reduced
/// transparency take each overlay's accessible paint; no backdrop sampling
/// and the `lite` tier take it for Glimmer and Reverie, the two that sample;
/// forced colours paint the system's canvas.
#[must_use]
pub fn paint(overlay: Overlay, resolution: &Resolution) -> OverlayPaint {
    let name = overlay.as_str();
    let samples = matches!(overlay, Overlay::Glimmer | Overlay::Reverie);
    let accessible = match resolution.fallback() {
        Some(Fallback::ForcedColors) => return OverlayPaint::ForcedColors,
        Some(Fallback::Opaque | Fallback::ReducedTransparency) => true,
        Some(Fallback::NoBackdropFilter) => samples,
        None => samples && resolution.fidelity() == Tier::Lite,
    };
    OverlayPaint::Token(if accessible {
        format!("--pr-overlay-{name}-accessible")
    } else {
        format!("--pr-overlay-{name}")
    })
}
