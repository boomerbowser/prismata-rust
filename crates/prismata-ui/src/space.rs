//! Core's spacing: the steps a layout is written in, and the floors no layout
//! goes under (core's `spacing` and `floors`, rules S-1 to S-13).

use prismata_core::generated::flat::{floors, spacing};
use prismata_core::preferences::Density;

/// A step of core's spacing scale. A layout names one, and never a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum Space {
    /// None.
    #[default]
    None,
    /// `2xs`.
    Xxs,
    /// `xs`.
    Xs,
    /// `sm`.
    Sm,
    /// `md`.
    Md,
    /// `lg`.
    Lg,
    /// `xl`.
    Xl,
    /// `2xl`.
    Xxl,
}

impl Space {
    /// Every step, from none up.
    pub const ALL: [Self; 8] = [
        Self::None,
        Self::Xxs,
        Self::Xs,
        Self::Sm,
        Self::Md,
        Self::Lg,
        Self::Xl,
        Self::Xxl,
    ];

    /// In points.
    #[must_use]
    pub const fn points(self) -> f64 {
        match self {
            Self::None => 0.0,
            Self::Xxs => spacing::_2XS,
            Self::Xs => spacing::XS,
            Self::Sm => spacing::SM,
            Self::Md => spacing::MD,
            Self::Lg => spacing::LG,
            Self::Xl => spacing::XL,
            Self::Xxl => spacing::_2XL,
        }
    }
}

/// The least room there may be, in points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floors {
    /// Text to the sides of its surface (S-1).
    pub text_edge: f64,
    /// Text to the top and bottom of its surface (S-2).
    pub text_line: f64,
    /// An icon or an indicator to every edge (S-3).
    pub edge: f64,
    /// Anything to the curve of a corner (S-4).
    pub corner: f64,
    /// An icon, an indicator and a label side by side (S-5).
    pub gap: f64,
    /// A surface to the edges of the one that holds it (S-6).
    pub nest: f64,
    /// Two surfaces inside one (S-7).
    pub beside: f64,
}

macro_rules! floors_of {
    ($($from:ident)::+) => {
        Floors {
            text_edge: $($from)::+::TEXT_EDGE,
            text_line: $($from)::+::TEXT_LINE,
            edge: $($from)::+::EDGE,
            corner: $($from)::+::CORNER,
            gap: $($from)::+::GAP,
            nest: $($from)::+::NEST,
            beside: $($from)::+::BESIDE,
        }
    };
}

impl Floors {
    /// Whether a surface of this size takes the floors of small ones: core's
    /// `smallUnder`, on its shorter side. Enlarged text makes everything
    /// larger alike, so what counts as small grows with it.
    #[must_use]
    pub fn small(width: f64, height: f64, text_scale: f64) -> bool {
        width.min(height) < floors::SMALL_UNDER * enlarged(text_scale)
    }

    /// Core's floors for a surface of this density. `small` is as
    /// [`small`](Self::small) says. Enlarged text enlarges
    /// them with it, and smaller text does not make them less (S-11).
    #[must_use]
    pub fn of(density: Density, small: bool, text_scale: f64) -> Self {
        let floors = match (density, small) {
            (Density::Comfortable, false) => floors_of!(floors::comfortable),
            (Density::Comfortable, true) => floors_of!(floors::comfortable::small),
            (Density::Compact, false) => floors_of!(floors::compact),
            (Density::Compact, true) => floors_of!(floors::compact::small),
        };
        let by = enlarged(text_scale);
        Self {
            text_edge: floors.text_edge * by,
            text_line: floors.text_line * by,
            edge: floors.edge * by,
            corner: floors.corner * by,
            gap: floors.gap * by,
            nest: floors.nest * by,
            beside: floors.beside * by,
        }
    }
}

/// How much larger text makes the floors: never smaller.
fn enlarged(text_scale: f64) -> f64 {
    if text_scale.is_finite() {
        text_scale.max(1.0)
    } else {
        1.0
    }
}
