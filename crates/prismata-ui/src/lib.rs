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
//! - [`access`]: what a person who does not see the screen is told of it.
//! - [`act`]: views that hear a press or a key, and how the focus goes.
//! - [`field`]: words that a person types, and what a keyboard asks of them.
//! - [`focus`]: what has the focus, and what is next.
//! - [`physics`]: how scrolling moves on each system.
//! - [`gesture`]: drags, pinches and menus.
//! - [`form`]: whether a component is a phone's, a desk's or a room's.
//! - [`look`]: the state a component is drawn in.
//! - [`prismata_form`]: a form that is filled in and sent.
//! - [`operable`]: whether a screen can be worked with one input alone.
//! - [`route`]: where each input goes.
//! - [`scroll`]: what is larger than its place.
//! - [`stage`]: the screen as a scene, for what draws it.
//! - [`theme`]: what each part of the screen is drawn with.
//! - [`guard`]: what happens when the application's own code panics.
//!
//! Plan entries F-08, F-09 and F-11.
#![forbid(unsafe_code)]

pub mod access;
pub mod act;
pub mod audit;
pub mod basic;
pub mod field;
pub mod fit;
pub mod focus;
pub mod form;
pub mod gesture;
pub mod guard;
pub mod input;
pub mod layer;
pub mod layout;
pub mod list;
pub mod look;
pub mod operable;
pub mod physics;
pub mod prismata_form;
pub mod root;
pub mod route;
pub mod scroll;
pub mod space;
pub mod stage;
pub mod theme;
pub mod tree;
pub mod view;

pub use access::{Adjust, says};
pub use field::{Shared, field};
pub use focus::{Stop, Walk};
pub use form::{DeviceClass, Facts, Form, SizeClass};
pub use gesture::{Gesture, Wants};
pub use guard::{Guard, OnPanic};
pub use input::{InputEvent, Key, KeyEvent, Modality};
pub use layer::{Float, Place, Why};
pub use layout::{Measure, Raised, Viewport, Words};
pub use physics::Feel;
pub use prismata_a11y::{Checked, Is, Says, Takes, Value};
pub use prismata_scene::surface::Material;
pub use prismata_text::{Fonts, Room, Step, Type, Weight, Wrap};
pub use root::Root;
pub use route::Interaction;
pub use space::{Apart, Columns, Floors, Space};
pub use stage::{Canvas, Stage, Staged};
pub use theme::{Axes, Local, Reading, Theme};
pub use tree::{Change, Element, ElementId, Tree};
pub use view::{AnyView, BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};
