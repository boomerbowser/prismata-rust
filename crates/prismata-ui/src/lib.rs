//! Prismata's interface: views as values, and the element tree they are
//! compared with (design 01 §5 and §6).
//!
//! - [`view`]: [`View`], what every component is; [`AnyView`], what every
//!   component returns; and [`ViewSeq`], several in a row.
//! - [`tree`]: the elements that persist, and what about each has changed.
//! - [`basic`]: the views the others are made of.
//! - [`root`]: [`Root`], one screen of an application: its state, its views
//!   and its tree.
//! - [`guard`]: what happens when the application's own code panics.
//!
//! Plan entry F-08, first slice. Layout, the theme scope, overlays and
//! virtual lists follow.
#![forbid(unsafe_code)]

pub mod basic;
pub mod guard;
pub mod root;
pub mod tree;
pub mod view;

pub use guard::{Guard, OnPanic};
pub use root::Root;
pub use tree::{Change, Element, ElementId, Tree};
pub use view::{AnyView, BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};
