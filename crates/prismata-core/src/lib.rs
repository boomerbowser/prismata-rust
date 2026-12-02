//! Prismata's tokens, recipes and arithmetic, with no renderer.
//!
//! The crate of design 01 §2.1: generated from `@prismata/core`'s published
//! files (plan entry F-02) and ported from its JavaScript under conformance
//! vectors (F-03). It draws nothing, reads no clock, opens no file and needs
//! nothing beyond `alloc`, so a game engine, an embedded display or another
//! toolkit can depend on it alone.
//!
//! - [`generated`]: every token and the flat file's values, typed, from the
//!   release named by [`generated::CORE_VERSION`]. Never edited by hand.
//! - [`types`]: the value types the generated code is written in.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod generated;
pub mod types;
