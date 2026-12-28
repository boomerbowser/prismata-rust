//! What a text asks for, and how that is set for a person.

use core::num::NonZeroU32;

use prismata_core::generated::flat::typography::{self, scale};
use prismata_core::ported::COMPACT_LEADING;
use prismata_core::preferences::Density;

/// A step of core's type scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Step {
    /// The largest, twice the reading size.
    Display,
    /// A screen's title.
    Title,
    /// A section's.
    Heading,
    /// The one beneath it.
    Subheading,
    /// Running text, at the reading size.
    #[default]
    Body,
    /// Smaller than running text.
    Caption,
    /// A control's own words. Not every label is as heavy: a component says its own
    /// ([`Type::weight`]) where the baseline draws another.
    Label,
}

impl Step {
    /// All of them.
    pub const ALL: [Self; 7] = [
        Self::Display,
        Self::Title,
        Self::Heading,
        Self::Subheading,
        Self::Body,
        Self::Caption,
        Self::Label,
    ];

    /// The step that core's component model names, such as `"caption"`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.name() == name)
    }

    /// Core's name for it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Display => "display",
            Self::Title => "title",
            Self::Heading => "heading",
            Self::Subheading => "subheading",
            Self::Body => "body",
            Self::Caption => "caption",
            Self::Label => "label",
        }
    }

    /// The weight core sets it in.
    #[must_use]
    pub const fn weight(self) -> Weight {
        match self {
            Self::Display | Self::Title | Self::Heading => Weight::Heading,
            Self::Subheading => Weight::Subheading,
            Self::Body | Self::Caption => Weight::Body,
            Self::Label => Weight::Label,
        }
    }

    /// Core's record of it.
    fn entry(self) -> Option<scale::Entry> {
        let all = scale::ENTRIES.iter();
        let mut its = all.filter(|(name, _)| *name == self.name());
        its.next().map(|(_, entry)| *entry)
    }
}

/// How heavy the letters are, by what core uses the weight for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    /// Running text.
    Body,
    /// A heading of the lowest rank.
    Subheading,
    /// Headings.
    Heading,
    /// A control's words. It also marks what is chosen (CONTRACT §4).
    Label,
}

impl Weight {
    /// Its place on the typeface's own scale, which core says with each step.
    #[must_use]
    pub const fn value(self) -> f64 {
        match self {
            Self::Body => scale::body::WEIGHT,
            Self::Subheading => scale::subheading::WEIGHT,
            Self::Heading => scale::heading::WEIGHT,
            Self::Label => scale::label::WEIGHT,
        }
    }
}

/// How words go onto lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Wrap {
    /// Each line takes as many as it has room for.
    #[default]
    Fill,
    /// The lines come out about as long as each other, and no more of them
    /// than there would have been.
    Balance,
    /// They stay on one line, however long it is.
    Never,
}

/// Which edge the lines keep to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Align {
    /// Where the person starts to read.
    #[default]
    Start,
    /// The middle.
    Centre,
    /// The other edge.
    End,
}

/// The typeface asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Family {
    /// Manrope, with the system's for letters it lacks.
    #[default]
    Manrope,
    /// The face the system's own interface is set in.
    System,
}

/// What a text asks for. The rest is the person's (see [`Setting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Type {
    /// The step of the scale.
    pub step: Step,
    /// Its weight, where that is not the step's own.
    pub weight: Option<Weight>,
    /// How its words go onto lines.
    pub wrap: Wrap,
    /// Which edge its lines keep to.
    pub align: Align,
    /// The most lines it may have. What is left over is cut, with an ellipsis.
    pub lines: Option<NonZeroU32>,
    /// Every figure is as wide as the next, so that a number that changes does
    /// not shake and a column of them lines up.
    pub tabular: bool,
}

impl Type {
    /// A text of this step.
    #[must_use]
    pub fn of(step: Step) -> Self {
        Self {
            step,
            ..Self::default()
        }
    }
}

/// How a person has their text.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Setting<'a> {
    /// The typeface.
    pub family: Family,
    /// The spacing. A tighter one brings lines nearer and never makes letters
    /// smaller.
    pub density: Density,
    /// How much larger they want text.
    pub scale: f64,
    /// They read from right to left.
    pub right_to_left: bool,
    /// Their language, as `"ja"` or `"zh-Hant"`. Chinese, Japanese and Korean
    /// draw the same letter differently.
    pub language: Option<&'a str>,
}

impl Default for Setting<'_> {
    fn default() -> Self {
        Self {
            family: Family::default(),
            density: Density::Comfortable,
            scale: 1.0,
            right_to_left: false,
            language: None,
        }
    }
}

/// A text as it is set: everything that decides where a letter goes.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub(crate) kind: Type,
    pub(crate) family: Family,
    pub(crate) size: f64,
    /// How far apart its lines are, as many times the size of its letters.
    pub(crate) leading: f64,
    pub(crate) tracking: f64,
    pub(crate) weight: f64,
    pub(crate) right_to_left: bool,
    pub(crate) language: Option<String>,
}

impl Style {
    /// `kind`, set for a person.
    #[must_use]
    pub fn new(kind: Type, setting: &Setting<'_>) -> Self {
        let entry = kind.step.entry().unwrap_or(scale::Entry {
            ratio: 1.0,
            leading: 1.0,
            tracking: "0",
            weight: Weight::Body.value(),
        });
        let scale = if setting.scale.is_finite() && setting.scale > 0.0 {
            setting.scale
        } else {
            1.0
        };
        let size = typography::READING_SIZE * entry.ratio * scale;
        let tighter = match setting.density {
            Density::Compact => COMPACT_LEADING,
            Density::Comfortable => 1.0,
        };
        Self {
            kind,
            family: setting.family,
            size,
            leading: entry.leading * tighter,
            tracking: ems(entry.tracking) * size,
            weight: kind.weight.unwrap_or(kind.step.weight()).value(),
            right_to_left: setting.right_to_left,
            language: setting.language.map(str::to_owned),
        }
    }

    /// How large its letters are, in points.
    #[must_use]
    pub fn size(&self) -> f64 {
        self.size
    }

    /// How far apart its lines are, in points.
    #[must_use]
    pub fn line(&self) -> f64 {
        self.leading * self.size
    }

    /// What it was asked for as.
    #[must_use]
    pub fn kind(&self) -> Type {
        self.kind
    }
}

/// Core's `"-0.055em"` as a part of the letters' size.
fn ems(tracking: &str) -> f64 {
    tracking
        .strip_suffix("em")
        .unwrap_or(tracking)
        .parse()
        .unwrap_or(0.0)
}
