//! Core's spacing: the steps a layout is written in, the floors no layout goes
//! under (core's `spacing` and `floors`, rules S-1 to S-13), how far apart things
//! are by what they are to each other, and how much room there is (RS-1).

use prismata_core::generated::flat::{floors, rooms, spacing, steps};
use prismata_core::model::Between;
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
    /// `smallUnder`, on its shorter side. Enlarged text does not change what
    /// counts as small (S-11).
    #[must_use]
    pub fn small(width: f64, height: f64) -> bool {
        width.min(height) < floors::SMALL_UNDER
    }

    /// Core's floors for a surface of this density. `small` is as
    /// [`small`](Self::small) says. They stay as they are when text is enlarged,
    /// and the component grows taller (S-11).
    #[must_use]
    pub fn of(density: Density, small: bool) -> Self {
        match (density, small) {
            (Density::Comfortable, false) => floors_of!(floors::comfortable),
            (Density::Comfortable, true) => floors_of!(floors::comfortable::small),
            (Density::Compact, false) => floors_of!(floors::compact),
            (Density::Compact, true) => floors_of!(floors::compact::small),
        }
    }
}

/// The room between what floats over the screen and the window's edges (S-14).
pub(crate) fn to_the_window(density: Density) -> f64 {
    match density {
        Density::Comfortable => floors::comfortable::WINDOW,
        Density::Compact => floors::compact::WINDOW,
    }
}

/// How far apart two things are, by what they are to each other (core's
/// `steps`, RS-1). The floors say how close they may come.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Apart {
    /// A line that belongs to what it is under.
    Bound,
    /// Things of a kind.
    Item,
    /// Actions and the text that they are under.
    Group,
    /// Blocks of a view.
    Section,
    /// Parts of a view that stand by themselves.
    Region,
}

impl Apart {
    /// In points. Core gives `Bound` a least and a most, and this is the most:
    /// the least is less than the floor between two things.
    #[must_use]
    pub const fn points(self, density: Density) -> f64 {
        match density {
            Density::Comfortable => match self {
                Self::Bound => steps::comfortable::bound::MAX,
                Self::Item => steps::comfortable::ITEM,
                Self::Group => steps::comfortable::GROUP,
                Self::Section => steps::comfortable::SECTION,
                Self::Region => steps::comfortable::REGION,
            },
            Density::Compact => match self {
                Self::Bound => steps::compact::bound::MAX,
                Self::Item => steps::compact::ITEM,
                Self::Group => steps::compact::GROUP,
                Self::Section => steps::compact::SECTION,
                Self::Region => steps::compact::REGION,
            },
        }
    }

    /// The step that core names for the parts of a component. Nothing where it
    /// leaves that to what the parts are to each other.
    #[must_use]
    pub const fn named(between: Between) -> Option<Self> {
        match between {
            Between::Bound => Some(Self::Bound),
            Between::Item => Some(Self::Item),
            Between::Group => Some(Self::Group),
            Between::Section => Some(Self::Section),
            Between::Region => Some(Self::Region),
            Between::Relationship => None,
        }
    }
}

/// How many columns a container has room for (core's `rooms`, RS-1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Columns {
    /// One.
    #[default]
    One,
    /// Two.
    Two,
    /// Three.
    Three,
}

impl Columns {
    /// What a container of this width has room for. It is the container's own
    /// width, and never the window's.
    #[must_use]
    pub fn within(width: f64) -> Self {
        if width >= rooms::three::FROM {
            Self::Three
        } else if width >= rooms::two::FROM {
            Self::Two
        } else {
            Self::One
        }
    }
}
