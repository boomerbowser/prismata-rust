//! Prismata's tokens, recipes and arithmetic, with no renderer.
//!
//! The crate of design 01 §2.1: generated from `@prismata/core`'s published
//! files (plan entry F-02) and ported from its JavaScript under conformance
//! vectors (F-03). It draws nothing, reads no clock, opens no file and needs
//! nothing beyond `alloc`, so a game engine, an embedded display or another
//! toolkit can depend on it alone.
//!
//! Plan entry F-01 created it empty, with the workspace's lints and gates.
#![no_std]
#![forbid(unsafe_code)]
