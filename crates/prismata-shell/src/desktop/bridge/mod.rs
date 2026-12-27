//! What joins a window to its system: its settings, its keyboard, its screen
//! reader and its clipboard. Each system has a file, with the same names in it.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
pub(super) use linux::Bridge;
#[cfg(target_os = "macos")]
pub(super) use mac::Bridge;
#[cfg(windows)]
pub(super) use windows::Bridge;
