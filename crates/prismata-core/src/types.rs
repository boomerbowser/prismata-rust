//! The value types generated code is written in. Design 01 §9: real types, not
//! the strings the Swift and Kotlin exports carry.

/// An opaque sRGB colour, eight bits a channel, as core authors them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

impl Color {
    /// A colour from its three channels.
    #[must_use]
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// The `#RRGGBB` form core writes, upper case.
    #[must_use]
    pub fn hex(self) -> alloc::string::String {
        alloc::format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }
}

/// A colour with an alpha, for the few roles core authors as `rgba(...)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorA {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
    /// Alpha, 0 to 1.
    pub a: f64,
}

impl ColorA {
    /// A colour and an alpha.
    #[must_use]
    pub const fn rgba(r: u8, g: u8, b: u8, a: f64) -> Self {
        Self { r, g, b, a }
    }
}

/// A length, in the unit core wrote it in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Length {
    /// CSS pixels: device-independent points.
    Px(f64),
    /// Relative to the font size.
    Em(f64),
    /// A dimension core wrote with no unit (`"0"`).
    Unitless(f64),
}

/// A duration in milliseconds, kept as core's float so that scaled durations
/// are computed with the same arithmetic as `prismata.js`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ms(pub f64);

/// A cubic Bézier easing's four control values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CubicBezier(pub [f64; 4]);

/// The valid range of a preference, inclusive.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Range {
    /// The least valid value.
    pub min: f64,
    /// The greatest valid value.
    pub max: f64,
}

impl Range {
    /// A range from its bounds.
    #[must_use]
    pub const fn new(min: f64, max: f64) -> Self {
        Self { min, max }
    }
}

/// Which way a shadow layer's ink is mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toward {
    /// Mixed toward black.
    Black,
    /// Mixed toward white.
    White,
}

/// A shadow layer's ink, as core's DTCG `shadow` type writes it: a role
/// (`contact`, `cast` or `highlight`, or a palette role), optionally mixed
/// toward black or white by an amount, and given an alpha or a strength.
/// `prismata.js` resolves it per palette and mode; nothing here does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ink {
    /// The role the ink is drawn from.
    pub role: &'static str,
    /// The direction of the mix, if any.
    pub toward: Option<Toward>,
    /// How far it is mixed, 0 to 1.
    pub amount: Option<f64>,
    /// Its alpha, 0 to 1, where core states one.
    pub alpha: Option<f64>,
    /// A multiplier on the role's own alpha, where core states one.
    pub strength: Option<f64>,
}

/// One layer of a shadow, in points at 100% elevation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLayer {
    /// An inner layer: an edge line, which elevation does not scale.
    pub inner: bool,
    /// Horizontal offset.
    pub x: f64,
    /// Vertical offset.
    pub y: f64,
    /// Blur radius.
    pub blur: f64,
    /// The ink.
    pub ink: Ink,
}

/// A shadow: its layers, outermost first as core lists them.
pub type Shadow = &'static [ShadowLayer];
