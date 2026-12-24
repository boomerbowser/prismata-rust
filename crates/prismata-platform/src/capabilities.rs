//! What the system has, for a component that must choose its form before it
//! asks (design 04 §4).

/// An operating system Prismata Rust runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum System {
    /// Windows.
    Windows,
    /// Linux.
    Linux,
    /// macOS.
    MacOs,
    /// iOS and iPadOS.
    Ios,
    /// tvOS.
    TvOs,
    /// Android.
    Android,
    /// Android TV.
    AndroidTv,
    /// None: [`NullPlatform`](crate::NullPlatform)'s, and any system without a
    /// backend.
    Unknown,
}

/// What this system offers. A `true` is a promise that the service exists, not
/// that it will agree: a person may refuse, and an application may lack the
/// permission. So a panel is always tried, and its
/// [`Refusal`](crate::Refusal) handled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one independent service of the system"
)]
pub struct Capabilities {
    /// The system.
    pub system: System,
    /// Its major version, where it says one.
    pub major: Option<u32>,
    /// Touch feedback.
    pub haptics: bool,
    /// Open a file.
    pub open_file: bool,
    /// Save a file.
    pub save_file: bool,
    /// Choose a folder.
    pub choose_folder: bool,
    /// Choose photos or video.
    pub choose_photos: bool,
    /// Share.
    pub share: bool,
    /// Print.
    pub print: bool,
    /// Tell the person something while the application is in the background.
    pub notify: bool,
    /// Confirm that the person is who they say.
    pub confirm_person: bool,
    /// A menu bar outside the application's windows.
    pub menu_bar: bool,
}

impl Capabilities {
    /// A system with none of them. Every component must work here.
    #[must_use]
    pub const fn none(system: System) -> Self {
        Self {
            system,
            major: None,
            haptics: false,
            open_file: false,
            save_file: false,
            choose_folder: false,
            choose_photos: false,
            share: false,
            print: false,
            notify: false,
            confirm_person: false,
            menu_bar: false,
        }
    }

    /// Whether the system has `panel`.
    #[must_use]
    pub fn has(&self, panel: &crate::Panel) -> bool {
        use crate::Panel;
        match panel {
            Panel::OpenFile { .. } => self.open_file,
            Panel::SaveFile { .. } => self.save_file,
            Panel::ChooseFolder => self.choose_folder,
            Panel::ChoosePhotos { .. } => self.choose_photos,
            Panel::Share { .. } => self.share,
            Panel::Print { .. } => self.print,
            Panel::LeaveToNotify => self.notify,
            Panel::ConfirmPerson { .. } => self.confirm_person,
        }
    }
}
