//! What the operating system knows and does for a Prismata application
//! (design 04 §4 and §5): the settings the person chose, what the system can
//! do, and the panels it draws itself.
//!
//! - [`settings`]: [`SystemSettings`], and [`Watcher`], which says what
//!   changed.
//! - [`service`]: haptics, the system's panels, notices and confirmation, and
//!   the [`Refusal`] each may answer with.
//! - [`capabilities`]: what the system has, so that a component can choose its
//!   form before it asks.
//! - [`document`]: a file or folder, which on Android has no path.
//! - [`menus`]: the menu bar a system draws outside the windows.
//! - [`null`]: [`NullPlatform`], whose answers a test writes. Every component
//!   test runs against it.
//! - `apple`: macOS, iPhone, iPad and Apple TV.
//! - `android`: Android and Android TV.
//! - `windows`: Windows, except touch.
//! - `linux`: any desktop with portals.
//!
//! Plan entry F-07. Three rules came from asking the real systems (S-09), and
//! the types hold them: a notice says that something changed and never what;
//! a panel is tried and may be refused; a system may have no such setting,
//! which is not the same as its being off.
#![deny(unsafe_code)]

#[cfg(target_os = "android")]
pub mod android;
#[cfg(all(test, not(target_os = "android")))]
#[path = "android/words.rs"]
mod android_words;
pub mod capabilities;
pub mod document;
#[cfg(target_os = "linux")]
pub mod linux;
pub mod menus;
pub mod null;
pub mod service;
pub mod settings;

#[cfg(any(target_os = "macos", target_os = "ios", target_os = "tvos"))]
pub mod apple;
#[cfg(windows)]
pub mod windows;

pub use capabilities::{Capabilities, System};
pub use document::{Access, Document};
pub use null::NullPlatform;
pub use service::{Panel, Platform, Refusal};
pub use settings::{SystemSettings, Watcher};
