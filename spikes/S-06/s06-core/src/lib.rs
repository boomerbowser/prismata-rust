//! Spike S-06: the shape of `prismata-core`.
//!
//! Generated, typed tokens (`generated`), and ports of the arithmetic that
//! exists only in core's JavaScript, held to conformance vectors core's own
//! code produced (`spikes/S-06/vectors`). Throwaway: nothing here is carried
//! into the library without going through plan entries F-02 and F-03.
#![no_std]

extern crate alloc;

pub mod generated;
pub mod js;
pub mod math;
pub mod palette;
pub mod ported;
pub mod preferences;
pub mod resolver;
pub mod state;
pub mod types;
