//! The catalogue application (design 05 §6, plan entry F-14).
//!
//! This first slice is the application shell: every entry of core's component
//! model, searchable, with the model's details for the chosen entry, and a
//! preview of the theme axes the library carries. A specimen screen for an
//! entry arrives with its component slice.
//!
//! - [`entries`]: core's component model as a list of [`Entry`] values, and
//!   [`search`].
//! - [`Catalogue`], [`view`] and [`begin`]: the application's state, its view
//!   and its entry point.
#![deny(unsafe_code)]

mod app;
mod entries;

pub use app::{Catalogue, begin, view};
pub use entries::{Entry, SYSTEMS, entries, search};

prismata_shell::android!(begin);
