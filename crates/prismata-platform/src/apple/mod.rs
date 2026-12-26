//! Apple's systems: macOS, and the settings and touch of iPhone, iPad and
//! Apple TV. Their panels follow in F-07.

mod shared;

#[cfg(target_os = "macos")]
pub mod haptics;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "macos")]
mod mac_platform;
#[cfg(target_os = "macos")]
pub mod menus;
#[cfg(target_os = "macos")]
mod panels;

#[cfg(target_os = "ios")]
pub mod taps;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
pub mod touch;

#[cfg(target_os = "macos")]
pub use haptics::MacHaptics;
#[cfg(target_os = "macos")]
pub use mac::MacSettings;
#[cfg(target_os = "macos")]
pub use mac_platform::MacPlatform;
#[cfg(target_os = "macos")]
pub use menus::MacMenus;
#[cfg(target_os = "ios")]
pub use taps::TouchHaptics;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
pub use touch::TouchSettings;
