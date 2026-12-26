//! Which of its forms a component takes (design 04 §2, design 05 §1).
//!
//! It depends on three facts, and never on the name of the system: how wide the
//! window is, how the person last put something in, and how far away they are.
//! All three change while an application runs.

pub use prismata_core::generated::motion::DeviceClass;
use prismata_core::generated::tokens::semantic::breakpoint;
use prismata_core::types::Length;

use crate::input::Modality;

/// How wide the window is, by core's breakpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum SizeClass {
    /// Less than `sm`: a phone held upright, or a window as narrow as one.
    #[default]
    Compact,
    /// Less than `md`.
    Medium,
    /// Less than `lg`.
    Expanded,
    /// As wide as `lg`, or wider.
    Large,
}

impl SizeClass {
    /// The class of a window this many points wide.
    #[must_use]
    pub fn of(width: f64) -> Self {
        let from = |length: Length| match length {
            Length::Px(points) => width >= points,
            _ => false,
        };
        if from(breakpoint::LG) {
            Self::Large
        } else if from(breakpoint::MD) {
            Self::Expanded
        } else if from(breakpoint::SM) {
            Self::Medium
        } else {
            Self::Compact
        }
    }
}

/// How far from the screen the person is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Distance {
    /// It is in their hand.
    Hand,
    /// It is on a desk.
    Desk,
    /// It is across the room.
    Room,
}

/// What a component's form depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// How wide the window is.
    pub size: SizeClass,
    /// How the last input came.
    pub modality: Modality,
    /// How far away the person is.
    pub distance: Distance,
}

impl Default for Facts {
    /// A phone's, until a host says what it is.
    fn default() -> Self {
        Self::of(DeviceClass::Phone)
    }
}

impl Facts {
    /// What is so on a device before anything is known of the window, and
    /// before the first input.
    #[must_use]
    pub fn of(device: DeviceClass) -> Self {
        let (size, modality, distance) = match device {
            DeviceClass::Phone => (SizeClass::Compact, Modality::Touch, Distance::Hand),
            DeviceClass::Tablet => (SizeClass::Medium, Modality::Touch, Distance::Hand),
            DeviceClass::Desktop => (SizeClass::Large, Modality::Pointer, Distance::Desk),
            DeviceClass::Tv => (SizeClass::Large, Modality::Remote, Distance::Room),
        };
        Self {
            size,
            modality,
            distance,
        }
    }

    /// The form these ask for.
    #[must_use]
    pub fn form(&self) -> Form {
        match (self.distance, self.size, self.modality) {
            (Distance::Room, ..) => Form::Room,
            // A pen is held in a hand, as a phone is.
            (_, SizeClass::Compact, Modality::Touch | Modality::Pen) => Form::Compact,
            _ => Form::Regular,
        }
    }
}

/// The form a component takes. It is the same component in each: only where
/// things appear, how they go away and what drives them are different.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Form {
    /// What the [`Facts`] ask for.
    #[default]
    Auto,
    /// One hand on a narrow screen. Choices rise as sheets.
    Compact,
    /// A pointer or a keyboard, or a wide screen. Choices open beside what
    /// asked for them.
    Regular,
    /// A remote, across the room. The focus is the cursor.
    Room,
}

impl Form {
    /// This, or what `facts` ask for where it is left to them.
    #[must_use]
    pub fn with(self, facts: &Facts) -> Self {
        match self {
            Self::Auto => facts.form(),
            pinned => pinned,
        }
    }
}
