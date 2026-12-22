//! Prismata's paint model (design 01 §2.1, design 02 §3): one frame's paint
//! as an immutable display list, with material surfaces as first-class nodes
//! and the strata they composite in. No GPU types: `prismata-render` draws a
//! [`Scene`], and a product with its own renderer can draw one instead.
//!
//! - [`surface`]: a recipe of core's `surface-recipes.json` by reference, the
//!   [`Form`](surface::Form) a surface is drawn in (opening a stratum, or
//!   nested in one), and the branch of it in force.
//! - [`node`]: surfaces, groups, shapes, shaped text runs, images, external
//!   textures and hit regions. "Resin never contains Resin" (CONTRACT §2) is
//!   enforced when a surface is built, so no scene that breaks it exists.
//! - [`overlay`]: the overlay a dialog arrives over, and its paint.
//! - [`stacking`]: which material may sit on which (`surfaces.json`).
//! - [`scene`]: the [`Scene`], its strata and its hit test.
//! - [`debug`]: the scene as text, read back to an equal scene.
//!
//! Plan entry F-05. Floating point is fenced at construction (design 09 §2):
//! a scene holds no NaN and compares equal to itself.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod debug;
pub mod geometry;
pub mod node;
pub mod overlay;
pub mod paint;
pub mod scene;
pub mod stacking;
pub mod surface;

pub use scene::Scene;

// A scene is handed to the render thread as an immutable snapshot
// (design 01 §8).
const _: fn() = || {
    fn send_and_sync<T: Send + Sync>() {}
    send_and_sync::<Scene>();
};
