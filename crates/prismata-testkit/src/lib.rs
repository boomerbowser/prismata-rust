//! Prismata's test helpers, for the library's tests and for applications'
//! own (design 09 §5, plan entry F-13).
//!
//! - [`time`]: a [`Clock`] that moves only when a test moves it.
//! - [`sim`]: a [`Host`] that drives a [`Root`](prismata_ui::Root) with
//!   simulated input, on the virtual clock, with no window.
//! - [`faults`]: a [`FaultPlatform`](faults::FaultPlatform) whose services
//!   refuse as a test says, and a [`PanicLog`](faults::PanicLog) that keeps
//!   what contained callbacks reported.
//! - [`snapshot`]: the accessibility tree as text, kept and compared.
//! - [`picture`]: a [`Shot`] of the screen drawn on the software renderer,
//!   kept as PNG and compared with a tolerance in levels of 255.
//!
//! Nothing here writes a design value: colours, sizes and timings come from core
//! through the library being tested. A kept snapshot or picture is rewritten
//! when `PRISMATA_BLESS` is set, as in `prismata-text`'s goldens.
#![deny(unsafe_code)]

pub mod faults;
pub mod picture;
pub mod sim;
pub mod snapshot;
pub mod time;

pub use faults::{FaultPlatform, PanicLog};
pub use picture::Shot;
pub use sim::{Host, NotSettled, Setup};
pub use time::Clock;
