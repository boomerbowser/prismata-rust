//! The menu bar a system draws outside the application's windows
//! (design 04 §4.5). Where a system has none, the `menubar` component draws
//! these same menus in the window.

use std::rc::Rc;

use crate::service::Refusal;

/// A key that a menu item answers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// A character, as the key gives it without Shift.
    Character(char),
    /// Return.
    Enter,
    /// Escape.
    Escape,
    /// The key that deletes backwards.
    Backspace,
    /// The key that deletes forwards.
    Delete,
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
    /// A function key, counted from 1.
    Function(u8),
}

/// A shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is one key held down, and any may be held with any"
)]
pub struct Shortcut {
    /// The key.
    pub key: Key,
    /// The system's own shortcut key: Command on a Mac, Control elsewhere.
    pub primary: bool,
    /// Shift.
    pub shift: bool,
    /// Option on a Mac, Alt elsewhere.
    pub alt: bool,
    /// Control on a Mac. Elsewhere it is `primary`.
    pub control: bool,
}

impl Shortcut {
    /// `key` with the system's own shortcut key.
    #[must_use]
    pub const fn primary(key: Key) -> Self {
        Self {
            key,
            primary: true,
            shift: false,
            alt: false,
            control: false,
        }
    }

    /// The same, with Shift.
    #[must_use]
    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }
}

/// Something the application does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    /// What the application is told when it is chosen.
    pub id: u64,
    /// Its label.
    pub label: String,
    /// Its shortcut.
    pub shortcut: Option<Shortcut>,
    /// Whether it can be chosen now.
    pub enabled: bool,
    /// Whether it is ticked.
    pub checked: bool,
}

/// Something the system does itself. The application gives the words, because
/// they come in its own language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SystemAction {
    /// Show the About panel.
    About,
    /// Hide the application.
    Hide,
    /// Hide the others.
    HideOthers,
    /// Show every application.
    ShowAll,
    /// Put the window in the Dock.
    Minimise,
    /// Zoom the window.
    Zoom,
    /// Bring every window of the application to the front.
    BringAllToFront,
}

/// One row of a menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuItem {
    /// Something the application does.
    Action(Action),
    /// Something the system does.
    System(SystemAction, String),
    /// A line between groups.
    Separator,
    /// A menu inside this one.
    Menu(Menu),
}

/// What the system adds to a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuRole {
    /// The list of the application's open windows.
    Windows,
    /// The search over every menu.
    Help,
    /// What other applications offer to do with the selection.
    Services,
}

/// A menu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Menu {
    /// Its label. A Mac shows the application's name in place of the first's.
    pub label: String,
    /// What the system adds to it.
    pub role: Option<MenuRole>,
    /// Its rows.
    pub items: Vec<MenuItem>,
}

/// Told the [`Action::id`] that was chosen.
pub type Chosen = Rc<dyn Fn(u64)>;

/// The system's own menu bar.
pub trait SystemMenus {
    /// Puts `menus` in the menu bar, in place of what was there.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unsupported`] where the system has no menu bar: the
    /// component draws one in the window.
    fn set(&self, menus: &[Menu], chosen: Chosen) -> Result<(), Refusal>;
}
