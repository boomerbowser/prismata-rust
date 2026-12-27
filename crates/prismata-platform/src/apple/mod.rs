//! Apple's systems: the Mac, the iPhone and iPad, and the Apple TV.

#[cfg(any(target_os = "macos", target_os = "ios"))]
mod asking;
#[cfg(any(target_os = "macos", target_os = "ios"))]
mod board;
mod named;
mod shared;

#[cfg(target_os = "macos")]
pub mod haptics;
#[cfg(target_os = "macos")]
pub mod keyboard;
#[cfg(target_os = "macos")]
pub mod mac;
#[cfg(target_os = "macos")]
mod mac_platform;
#[cfg(target_os = "macos")]
pub mod menus;
#[cfg(target_os = "macos")]
mod panels;
#[cfg(target_os = "macos")]
pub mod reader;

#[cfg(target_os = "ios")]
mod old;
#[cfg(target_os = "ios")]
mod sheets;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod spoken;
#[cfg(target_os = "ios")]
pub mod taps;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
pub mod touch;
#[cfg(target_os = "ios")]
pub mod touch_keyboard;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod touch_platform;
#[cfg(target_os = "ios")]
pub mod touch_reader;
#[cfg(any(target_os = "ios", target_os = "tvos"))]
mod touch_words;
#[cfg(target_os = "tvos")]
pub mod tv;

#[cfg(any(target_os = "macos", target_os = "ios"))]
pub use board::AppleClipboard;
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
#[cfg(any(target_os = "ios", target_os = "tvos"))]
pub use touch_platform::TouchPlatform;
#[cfg(target_os = "tvos")]
pub use tv::TvBridge;
#[cfg(target_os = "macos")]
pub use {keyboard::MacKeyboard, reader::MacReader};
#[cfg(target_os = "ios")]
pub use {touch_keyboard::TouchKeyboard, touch_reader::TouchReader};
