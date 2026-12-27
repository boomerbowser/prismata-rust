//! What Prismata tells assistive technology (design 08): what each thing is,
//! what it is called, the state it is in, what can be done with it, and what is
//! said aloud.
//!
//! - [`is`]: [`Is`], what a thing is, and the role of core's model it has.
//! - [`says`]: [`Says`], what a component says of itself.
//! - [`reader`]: [`Reader`], which tells only what differs from last time.
//! - [`announce`]: [`Announcement`], and when there is one.
//! - [`plain`]: [`Plain`], for systems whose interface has fewer words.
//!
//! The nodes are `AccessKit`'s, which every system's adapter reads. Nothing here
//! is of one system.
//!
//! Plan entry F-11.
#![forbid(unsafe_code)]

pub mod announce;
pub mod is;
pub mod plain;
pub mod reader;
pub mod says;

pub use accesskit;
pub use announce::{Announcement, Occasion};
pub use is::{Holds, Is, Takes};
pub use plain::Plain;
pub use reader::{Reader, Screen, Source, Told};
pub use says::{Checked, Says, Value};
