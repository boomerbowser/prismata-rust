//! Prismata's text (design 08 §5): Manrope and the system's own typefaces,
//! lines in every script and both directions, and what a person selects and
//! types.
//!
//! - [`style`]: a step of core's type scale, with core's weights, and how it is
//!   set for the person's text size, spacing and reading direction.
//! - [`fonts`]: the typefaces. Letters Manrope lacks come from the system.
//! - [`block`]: words set in lines, measured in points, and their glyphs on the
//!   pixels of any screen.
//! - [`edit`]: text that a person selects, types and changes.
//! - [`typing`]: what a system's keyboard asks of that, whichever system it is.
//!
//! Lines are broken in points and never in pixels, so the same words break in
//! the same places on every screen. Only [`Block::runs`] knows a screen's
//! scale, and it stands every baseline on a whole pixel.
#![forbid(unsafe_code)]

#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

pub mod block;
pub mod edit;
pub mod fonts;
pub mod style;
pub mod typing;

pub use block::{Block, Glyph, Line, Rect, Room, Run};
pub use edit::{Editor, Erase, Go, Stretch, Unit};
pub use fonts::{Face, FaceId, Fonts};
pub use style::{Align, Family, Setting, Step, Style, Type, Weight, Wrap};
pub use typing::{Change, Entry, Typing};
