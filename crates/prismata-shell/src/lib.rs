//! Prismata's application shell (design 01 §4.2): windows, the event loop, and
//! what runs beside them.
//!
//! - [`pane`]: [`Pane`], the life of one window, with no window in it. Every
//!   host drives one.
//! - [`task`]: [`Spawner`] and [`Proxy`], for work that is not done yet.
//! - [`paint`]: [`Painter`], which draws a window.
//! - [`renderer`]: [`Renderer`], the one that does unless an application has its own.
//! - [`app`]: [`App`] and [`Window`], written once for every system.
//!
//! Plan entry F-12.
#![deny(unsafe_code)]

pub mod paint;
pub mod pane;
#[cfg(all(
    feature = "software",
    any(target_os = "macos", target_os = "linux", windows)
))]
mod plain;
pub mod renderer;
pub mod task;

pub mod app;

#[cfg_attr(
    any(target_os = "macos", target_os = "linux", windows),
    path = "desktop/mod.rs"
)]
#[cfg_attr(any(target_os = "ios", target_os = "tvos"), path = "apple/mod.rs")]
#[cfg_attr(target_os = "android", path = "android/mod.rs")]
mod host;

#[cfg(all(test, not(target_os = "android")))]
#[path = "android/says.rs"]
mod android_says;
#[cfg(any(target_os = "ios", test))]
mod usage;

/// Makes a function the beginning of an application on Android. It is the one that
/// `main` calls elsewhere, and stands in the library that the manifest names:
///
/// ```no_run
/// fn begin() -> Result<(), prismata_shell::Error> {
///     prismata_shell::App::new()?.run()
/// }
/// prismata_shell::android!(begin);
/// ```
///
/// On every other system it is nothing.
#[macro_export]
macro_rules! android {
    ($begin:expr) => {
        #[cfg(target_os = "android")]
        #[allow(unsafe_code, reason = "a name that Java looks up")]
        #[unsafe(no_mangle)]
        extern "system" fn Java_prismata_shell_PrismataActivity_application(
            env: *mut ::core::ffi::c_void,
            _: *mut ::core::ffi::c_void,
        ) {
            $crate::application(env, $begin);
        }
    };
}

#[cfg(target_os = "android")]
#[doc(hidden)]
pub use host::application;

pub use app::{App, Error, Opener, Window};
pub use host::Surface;
pub use paint::{Painter, Picture};
pub use pane::{Pane, Rest};
pub use renderer::Renderer;
pub use task::{Context, Proxy, Spawner};
