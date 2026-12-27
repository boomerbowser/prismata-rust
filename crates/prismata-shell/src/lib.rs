//! Prismata's application shell (design 01 §4.2): windows, the event loop, and
//! what runs beside them.
//!
//! - [`pane`]: [`Pane`], the life of one window, with no window in it. Every
//!   host drives one.
//! - [`task`]: [`Spawner`] and [`Proxy`], for work that is not done yet.
//! - [`paint`]: [`Painter`], which draws a window.
//! - [`app`]: [`App`] and [`Window`], on a desktop.
//!
//! Plan entry F-12.
#![deny(unsafe_code)]

pub mod paint;
pub mod pane;
pub mod task;

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
#[path = "desktop/mod.rs"]
pub mod app;

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub use app::{App, Error, Opener, Surface, Window};
pub use paint::{Painter, Picture};
pub use pane::{Pane, Rest};
pub use task::{Context, Proxy, Spawner};
