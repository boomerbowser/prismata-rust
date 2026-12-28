//! Prismata's renderer: the materials, overlays, light and depth of the baseline,
//! drawn with `wgpu` (design 02).
//!
//! - [`plate`]: a [`Plate`](plate::Plate), one surface as a list of numbers, and
//!   [`Paint`](plate::Paint), what a picture is made of.
//! - [`look`]: [`Look`](look::Look), core's values for the five materials and the
//!   five overlays in one palette and mode.
//! - [`grain`]: Frost's grain, made from core's own description of it.
//! - [`content`]: words and icons, which Vello draws.
//! - [`picture`]: from a scene to all of those.
//! - [`compositor`]: [`Compositor`](compositor::Compositor), which draws all of it.
//!
//! - [`software`]: [`Software`](software::Software), which draws it without a graphics
//!   processor.
//!
//! Plan entry F-06. No value of the design is written here: they come from
//! `prismata-core`, and the shaders are given all of them.
#![deny(unsafe_code)]

pub mod compositor;
pub mod content;
pub mod grain;
pub mod look;
pub mod picture;
pub mod plate;
mod shade;
#[cfg(feature = "software")]
pub mod software;

pub use wgpu;
