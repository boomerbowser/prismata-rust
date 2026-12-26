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
//! - [`fit`]: views that depend on the room they get.
//! - [`layer`]: what stands over the rest.
//! - [`list`]: long lists, of which only the rows in view are there.
//! - [`audit`]: measures core's floors on what came out.
//! - [`input`]: what a host tells of fingers, pointers, keys and remotes.
//! - [`act`]: views that hear a press or a key, and how the focus goes.
//! - [`focus`]: what has the focus, and what is next.
//! - [`physics`]: how scrolling moves on each system.
//! - [`gesture`]: drags, pinches and menus.
//! - [`route`]: where each input goes.
//! - [`scroll`]: what is larger than its place.
//! - [`theme`]: what each part of the screen is drawn with.
//! - [`guard`]: what happens when the application's own code panics.
//!
//! Plan entries F-08 and F-09.
#![forbid(unsafe_code)]

pub mod act;
pub mod audit;
pub mod basic;
pub mod fit;
pub mod focus;
pub mod gesture;
pub mod guard;
pub mod input;
pub mod layer;
pub mod layout;
pub mod list;
pub mod physics;
pub mod root;
pub mod route;
pub mod scroll;
pub mod space;
pub mod theme;
pub mod tree;
pub mod view;

pub use focus::{Stop, Walk};
pub use gesture::{Gesture, Wants};
pub use guard::{Guard, OnPanic};
pub use input::{InputEvent, Key, KeyEvent, Modality};
pub use layer::{Float, Place, Why};
pub use layout::{Measure, Raised, Room, Viewport, Words};
pub use physics::Feel;
pub use root::Root;
pub use route::Interaction;
pub use space::{Floors, Space};
pub use theme::{Axes, Local, Reading, Theme};
pub use tree::{Change, Element, ElementId, Tree};
pub use view::{AnyView, BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};
