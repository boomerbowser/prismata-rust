//! Prismata's tokens, recipes and arithmetic, with no renderer.
//!
//! The crate of design 01 §2.1. It draws nothing, reads no clock, opens no
//! file and needs nothing beyond `alloc`, so a game engine, an embedded
//! display or another toolkit can depend on it alone.
//!
//! - [`generated`]: every token and the flat file's values, typed, from the
//!   `@prismata/core` release named by [`generated::CORE_VERSION`] (F-02).
//! - [`types`]: the value types the generated code is written in;
//!   [`surfaces`]: core's surface recipes, read through typed views over a
//!   generated [`json::Json`] tree.
//! - The ports of core's JavaScript (F-03), each held to conformance vectors
//!   that core's own code produced from the same release
//!   (`tests/conformance.rs`): [`preferences`], [`resolver`], [`palette`],
//!   [`state`], [`spring`], [`modality`], [`presets`] and [`fidelity`].
//! - [`js`]: the JavaScript semantics those functions are defined over, since
//!   they accept untrusted values (preferences read back from storage,
//!   options a product passes in); [`math`]: the maths, through `libm`.
//! - [`ported`]: the values that exist only in core's JavaScript, cited by
//!   line, until core publishes them (`export-needs.md` X-2).
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod fidelity;
pub mod generated;
pub mod haptics;
pub mod js;
pub mod json;
pub mod math;
pub mod modality;
pub mod model;
pub mod palette;
pub mod ported;
pub mod preferences;
pub mod presets;
pub mod resolver;
pub mod spring;
pub mod state;
pub mod surfaces;
pub mod types;
