//! Prismata's interface: views as values, and the element tree they are
//! compared with (design 01 §5 and §6).
//!
//! - [`view`]: [`View`], what every component is; [`AnyView`], what every
//!   component returns; and [`ViewSeq`], several in a row.
//! - [`tree`]: the elements that persist, and what about each has changed.
//! - [`basic`]: the views the others are made of.
//! - [`root`]: [`Root`], one screen of an application: its state, its views
//!   and its tree.
//! - [`layout`] and [`space`]: where everything stands, in core's spacing.
//! - [`audit`]: measures core's floors on what came out.
//! - [`guard`]: what happens when the application's own code panics.
//!
//! Plan entry F-08, in slices. The theme scope, overlays and virtual lists
//! follow.
#![forbid(unsafe_code)]

pub mod audit;
pub mod basic;
pub mod guard;
pub mod layout;
pub mod root;
pub mod space;
pub mod tree;
pub mod view;

pub use guard::{Guard, OnPanic};
pub use layout::{Measure, Metrics, Raised, Room, Words};
pub use root::Root;
pub use space::{Floors, Space};
pub use tree::{Change, Element, ElementId, Tree};
pub use view::{AnyView, BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};
