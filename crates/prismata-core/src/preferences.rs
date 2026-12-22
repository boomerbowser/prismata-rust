//! Port of `core/assets/core/preferences.js`, and the typed preferences both of
//! core's normalisers produce.
//!
//! Core has **two** normalisers that disagree on coercion (S-06 finding):
//! `preferences.js` `normalisePreferences` runs `Number()` over a ranged value,
//! so `"40"` becomes 40 and `null` becomes 0 and then the range's minimum;
//! `prismata.js` `normalize` takes only a value that is already a finite number.
//! This module ports the first; [`crate::resolver::normalize`] the second.

use alloc::borrow::ToOwned;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::generated::flat;
use crate::generated::tokens::semantic::range as ranges;
use crate::js::{self, JsValue};
use crate::ported::DURATION_PRECISION;
use crate::types::Range;

/// The colour scheme a preference asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Light.
    Light,
    /// Dark.
    Dark,
    /// Follow the system.
    System,
}

/// Spacing density.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Density {
    /// The default.
    Comfortable,
    /// Tighter spacing; type never shrinks.
    Compact,
}

/// The typeface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Font {
    /// Manrope, bundled.
    Manrope,
    /// The system face.
    System,
}

/// The overlay a dialog arrives over (R-20): the five of the Mirage family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Overlay {
    /// Glimmer, from Resin: the default.
    Glimmer,
    /// Reverie, from Frost.
    Reverie,
    /// Oasis, from Haze.
    Oasis,
    /// Aura, from Stone.
    Aura,
    /// Sky, from Plastic.
    Sky,
}

impl Overlay {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "glimmer" => Some(Self::Glimmer),
            "reverie" => Some(Self::Reverie),
            "oasis" => Some(Self::Oasis),
            "aura" => Some(Self::Aura),
            "sky" => Some(Self::Sky),
            _ => None,
        }
    }
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Glimmer => "glimmer",
            Self::Reverie => "reverie",
            Self::Oasis => "oasis",
            Self::Aura => "aura",
            Self::Sky => "sky",
        }
    }
    /// All five, in core's order.
    pub const ALL: [Self; 5] = [
        Self::Glimmer,
        Self::Reverie,
        Self::Oasis,
        Self::Aura,
        Self::Sky,
    ];
}

/// Plastic's atmosphere recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtmosphereStyle {
    /// `aurora`
    Aurora,
    /// `horizon`
    Horizon,
    /// `spotlight`
    Spotlight,
    /// `mesh`
    Mesh,
    /// `still`
    Still,
}

// The choice sets. These are NOT in any JSON core publishes: they are
// `CHOICES` and `ATMOSPHERE_STYLES` in preferences.js and inline arrays in
// prismata.js. They are names, not values, so they are typed here as enums;
// S-06 records them under export need X-1 (a choice set belongs in the tokens).
impl Mode {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "light" => Some(Self::Light),
            "dark" => Some(Self::Dark),
            "system" => Some(Self::System),
            _ => None,
        }
    }
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Light => "light",
            Self::Dark => "dark",
            Self::System => "system",
        }
    }
}

impl Density {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "comfortable" => Some(Self::Comfortable),
            "compact" => Some(Self::Compact),
            _ => None,
        }
    }
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Comfortable => "comfortable",
            Self::Compact => "compact",
        }
    }
}

impl Font {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "manrope" => Some(Self::Manrope),
            "system" => Some(Self::System),
            _ => None,
        }
    }
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manrope => "manrope",
            Self::System => "system",
        }
    }
}

impl AtmosphereStyle {
    /// Parses core's name for it.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "aurora" => Some(Self::Aurora),
            "horizon" => Some(Self::Horizon),
            "spotlight" => Some(Self::Spotlight),
            "mesh" => Some(Self::Mesh),
            "still" => Some(Self::Still),
            _ => None,
        }
    }
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Aurora => "aurora",
            Self::Horizon => "horizon",
            Self::Spotlight => "spotlight",
            Self::Mesh => "mesh",
            Self::Still => "still",
        }
    }
}

/// Which palette the preferences name.
#[derive(Debug, Clone, PartialEq)]
pub enum PaletteChoice {
    /// A palette by key. Under [`Defaults::Bare`] any string is kept, as
    /// `preferences.js` keeps it.
    Named(String),
    /// A palette object (a generated palette travels as itself).
    Entry(JsValue),
}

/// Normalised preferences: every value inside its range, every choice inside
/// its set.
#[derive(Debug, Clone, PartialEq)]
pub struct Preferences {
    /// The palette.
    pub palette: PaletteChoice,
    /// The colour scheme.
    pub mode: Mode,
    /// The overlay.
    pub overlay: Overlay,
    /// Plastic's atmosphere, percent.
    pub atmosphere: f64,
    /// Frost's translucency, percent.
    pub translucency: f64,
    /// The shadow scale, percent.
    pub elevation: f64,
    /// The content radius, px.
    pub radius: f64,
    /// Density.
    pub density: Density,
    /// Reduced transparency.
    pub reduced: bool,
    /// Typeface.
    pub font: Font,
    /// Reduced motion.
    pub reduce_motion: bool,
    /// The motion speed multiplier.
    pub motion_speed: f64,
    /// Plastic's atmosphere recipe, only when one was given.
    pub atmosphere_style: Option<AtmosphereStyle>,
}

impl Preferences {
    /// Core's defaults (`prismata.json` `default`). A default whose name does
    /// not parse falls back to the first choice; a unit test asserts every
    /// generated default parses, so the fallback is never taken.
    #[must_use]
    pub fn defaults() -> Self {
        Self {
            palette: PaletteChoice::Named(flat::default::PALETTE.to_owned()),
            mode: Mode::parse(flat::default::MODE).unwrap_or(Mode::Light),
            overlay: Overlay::parse(flat::default::OVERLAY).unwrap_or(Overlay::Glimmer),
            atmosphere: flat::default::ATMOSPHERE,
            translucency: flat::default::TRANSLUCENCY,
            elevation: flat::default::ELEVATION,
            radius: flat::default::RADIUS,
            density: Density::parse(flat::default::DENSITY).unwrap_or(Density::Comfortable),
            reduced: flat::default::REDUCED,
            font: Font::parse(flat::default::FONT).unwrap_or(Font::Manrope),
            reduce_motion: flat::default::REDUCE_MOTION,
            motion_speed: flat::default::MOTION_SPEED,
            atmosphere_style: None,
        }
    }

    /// The object core returns, in core's key order.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        let palette = match &self.palette {
            PaletteChoice::Named(name) => JsValue::String(name.clone()),
            PaletteChoice::Entry(entry) => entry.clone(),
        };
        let mut out: Vec<(String, JsValue)> = vec![
            ("palette".to_owned(), palette),
            (
                "mode".to_owned(),
                JsValue::String(self.mode.as_str().to_owned()),
            ),
            (
                "overlay".to_owned(),
                JsValue::String(self.overlay.as_str().to_owned()),
            ),
            ("atmosphere".to_owned(), JsValue::Number(self.atmosphere)),
            (
                "translucency".to_owned(),
                JsValue::Number(self.translucency),
            ),
            ("elevation".to_owned(), JsValue::Number(self.elevation)),
            ("radius".to_owned(), JsValue::Number(self.radius)),
            (
                "density".to_owned(),
                JsValue::String(self.density.as_str().to_owned()),
            ),
            ("reduced".to_owned(), JsValue::Bool(self.reduced)),
            (
                "font".to_owned(),
                JsValue::String(self.font.as_str().to_owned()),
            ),
            ("reduceMotion".to_owned(), JsValue::Bool(self.reduce_motion)),
            ("motionSpeed".to_owned(), JsValue::Number(self.motion_speed)),
        ];
        if let Some(style) = self.atmosphere_style {
            out.push((
                "atmosphereStyle".to_owned(),
                JsValue::String(style.as_str().to_owned()),
            ));
        }
        JsValue::Object(out)
    }
}

/// The ranged preferences, with the field each sets. The ranges are generated
/// from the tokens' `$extensions`, not typed in.
pub(crate) const RANGED: [(&str, Range); 5] = [
    ("atmosphere", ranges::ATMOSPHERE_RANGE),
    ("translucency", ranges::TRANSLUCENCY_RANGE),
    ("elevation", ranges::ELEVATION_RANGE),
    ("radius", ranges::RADIUS_RANGE),
    ("motionSpeed", ranges::MOTION_SPEED_RANGE),
];

pub(crate) fn set_ranged(prefs: &mut Preferences, key: &str, value: f64) {
    match key {
        "atmosphere" => prefs.atmosphere = value,
        "translucency" => prefs.translucency = value,
        "elevation" => prefs.elevation = value,
        "radius" => prefs.radius = value,
        "motionSpeed" => prefs.motion_speed = value,
        _ => {}
    }
}

/// `clamp(value, [min, max])` as core writes it: `Math.max(min, Math.min(max, value))`.
#[must_use]
pub fn clamp(value: f64, range: Range) -> f64 {
    js::max(range.min, js::min(range.max, value))
}

/// `isPaletteEntry(value)`: an object whose `modes.light` and `modes.dark` both
/// carry a string `primary` and `surface`. Nothing else is checked, which is
/// why a hand-made entry passing it can still fail inside `resolve()`.
#[must_use]
pub fn is_palette_entry(value: &JsValue) -> bool {
    value.truthy()
        && value.is_object()
        && ["light", "dark"].iter().all(|mode| {
            let modes = value.get("modes");
            let m = modes.get(mode);
            modes.truthy()
                && m.truthy()
                && m.get("primary").as_str().is_some()
                && m.get("surface").as_str().is_some()
        })
}

/// What `defaults` `normalisePreferences` was given: with a `palettes` table
/// (a string palette must name one of the authored six) or without one (any
/// string is kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Defaults {
    /// `defaults` without `palettes`.
    Bare,
    /// `defaults` with a `palettes` table of the authored palettes.
    Named,
}

/// `normalisePreferences(input, defaults)`.
#[must_use]
pub fn normalise_preferences(input: &JsValue, defaults: Defaults) -> Preferences {
    let empty = JsValue::Undefined;
    let source = if input.is_object() { input } else { &empty };
    let mut state = Preferences::defaults();
    for (key, range) in RANGED {
        let value = js::to_number(source.get(key));
        if value.is_finite() {
            set_ranged(&mut state, key, clamp(value, range));
        }
    }
    if let Some(mode) = source.get("mode").as_str().and_then(Mode::parse) {
        state.mode = mode;
    }
    if let Some(density) = source.get("density").as_str().and_then(Density::parse) {
        state.density = density;
    }
    if let Some(font) = source.get("font").as_str().and_then(Font::parse) {
        state.font = font;
    }
    if let Some(overlay) = source.get("overlay").as_str().and_then(Overlay::parse) {
        state.overlay = overlay;
    }
    if let Some(style) = source
        .get("atmosphereStyle")
        .as_str()
        .and_then(AtmosphereStyle::parse)
    {
        state.atmosphere_style = Some(style);
    }
    if let JsValue::Bool(b) = source.get("reduced") {
        state.reduced = *b;
    }
    if let JsValue::Bool(b) = source.get("reduceMotion") {
        state.reduce_motion = *b;
    }
    let palette = source.get("palette");
    let named = |name: &str| flat::PALETTES.iter().any(|p| p.key == name);
    match (palette.as_str(), defaults) {
        (Some(name), Defaults::Named) if named(name) => {
            state.palette = PaletteChoice::Named(name.to_owned());
        }
        _ if is_palette_entry(palette) => state.palette = PaletteChoice::Entry(palette.clone()),
        (Some(name), Defaults::Bare) => state.palette = PaletteChoice::Named(name.to_owned()),
        _ => {}
    }
    state
}

/// `resolveDuration(base, motionSpeed, reduceMotion)`, in milliseconds.
///
/// The ceiling is `motion.maxDuration` from the flat file. `preferences.js`
/// states the same 5000 a second time as its own `DURATION_CEILING` (S-06
/// finding: two statements of one value).
#[must_use]
pub fn resolve_duration(base: &JsValue, motion_speed: &JsValue, reduce_motion: &JsValue) -> f64 {
    if reduce_motion.is_true() {
        return 0.0;
    }
    let requested = js::to_number(motion_speed);
    let speed = if requested.is_finite() && requested > 0.0 {
        clamp(requested, ranges::MOTION_SPEED_RANGE)
    } else {
        1.0
    };
    let duration = js::to_number(base);
    if !duration.is_finite() || duration <= 0.0 {
        return 0.0;
    }
    js::round(js::min(flat::motion::MAX_DURATION, duration / speed) * DURATION_PRECISION)
        / DURATION_PRECISION
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_generated_default_parses() {
        assert!(Mode::parse(flat::default::MODE).is_some());
        assert!(Density::parse(flat::default::DENSITY).is_some());
        assert!(Font::parse(flat::default::FONT).is_some());
        assert!(Overlay::parse(flat::default::OVERLAY).is_some());
    }
}
