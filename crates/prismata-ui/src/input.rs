//! What a host tells of fingers, pointers, keys and remotes (design 04 §3).
//! Every host tells the same things, whatever its system calls them.

use prismata_core::modality;

use crate::gesture::Pinch;

/// How the last input came. Core knows two of these, and draws the focus ring
/// after one ([`Modality::rings`]). A component's form asks for the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Modality {
    /// A finger.
    Touch,
    /// A mouse or a trackpad.
    Pointer,
    /// A pen or a pencil.
    Pen,
    /// A keyboard, or a switch that sends keys.
    Keyboard,
    /// A television's remote, or a game controller.
    Remote,
}

impl Modality {
    /// Core's own word for it.
    #[must_use]
    pub fn core(self) -> modality::Modality {
        match self {
            Self::Touch | Self::Pointer | Self::Pen => modality::Modality::Pointer,
            Self::Keyboard | Self::Remote => modality::Modality::Keyboard,
        }
    }

    /// Whether what has the focus shows it with a ring.
    #[must_use]
    pub fn rings(self) -> bool {
        self.core() == modality::Modality::Keyboard
    }
}

/// What a pointer is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum PointerKind {
    /// A mouse.
    #[default]
    Mouse,
    /// A trackpad.
    Trackpad,
    /// A finger on the screen.
    Touch,
    /// A pen or a pencil.
    Pen,
}

impl PointerKind {
    /// Whether it is somewhere before it presses.
    #[must_use]
    pub fn hovers(self) -> bool {
        self != Self::Touch
    }

    /// Whether it scrolls what it drags. A mouse has a wheel for that, and a
    /// trackpad two fingers.
    #[must_use]
    pub fn scrolls(self) -> bool {
        matches!(self, Self::Touch | Self::Pen)
    }

    /// How input came, when it came from this.
    #[must_use]
    pub fn modality(self) -> Modality {
        match self {
            Self::Mouse | Self::Trackpad => Modality::Pointer,
            Self::Touch => Modality::Touch,
            Self::Pen => Modality::Pen,
        }
    }
}

/// Which button of a pointer. A finger has only the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Button {
    /// The one that presses things.
    #[default]
    Primary,
    /// The one that opens a menu: a mouse's right, a pen's barrel.
    Secondary,
    /// The wheel.
    Middle,
    /// The one that goes back.
    Back,
    /// The one that goes on again.
    Forward,
}

/// What a pointer did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Phase {
    /// It went down.
    Down(Button),
    /// It moved, down or not.
    Move,
    /// It came up.
    Up(Button),
    /// It is no longer over the window.
    Leave,
    /// The system took it, and what it had begun is not to happen.
    Cancel,
}

/// One pointer, at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PointerEvent {
    /// Which finger or pointer, for as long as it is down.
    pub id: u64,
    /// What it is.
    pub kind: PointerKind,
    /// What it did.
    pub phase: Phase,
    /// Across the window, in points.
    pub x: f64,
    /// Down the window, in points.
    pub y: f64,
    /// How hard it presses, from 0 to 1, where that is measured.
    pub pressure: Option<f64>,
    /// The keys held with it.
    pub with: Modifiers,
}

/// A key, by what it means on the person's own layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// One that types this. The space bar is one.
    Char(char),
    /// Return, on every part of a keyboard.
    Enter,
    /// Tab.
    Tab,
    /// Escape.
    Escape,
    /// The one that deletes what is before.
    Backspace,
    /// The one that deletes what is after.
    Delete,
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
    /// To the start.
    Home,
    /// To the end.
    End,
    /// A screen up.
    PageUp,
    /// A screen down.
    PageDown,
    /// The one that opens a menu.
    Menu,
    /// F1 to F35.
    Function(u8),
    /// The middle of a remote, or a controller's own.
    Select,
    /// A remote's or a phone's way back.
    Back,
    /// What starts and stops what is played.
    PlayPause,
    /// Any other, which the library leaves to the application.
    Other,
}

impl Key {
    /// The space bar.
    pub const SPACE: Self = Self::Char(' ');

    /// What core calls it, where core does.
    fn name(self) -> &'static str {
        match self {
            Self::SPACE => " ",
            Self::Enter => "Enter",
            Self::Tab => "Tab",
            Self::Escape => "Escape",
            Self::Up => "ArrowUp",
            Self::Down => "ArrowDown",
            Self::Left => "ArrowLeft",
            Self::Right => "ArrowRight",
            Self::Home => "Home",
            Self::End => "End",
            Self::PageUp => "PageUp",
            Self::PageDown => "PageDown",
            Self::Function(6) => "F6",
            Self::Function(10) => "F10",
            _ => "",
        }
    }
}

/// The keys held with another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a key of its own, held or not"
)]
pub struct Modifiers {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub control: bool,
    /// Alt, or Option on a Mac.
    pub alt: bool,
    /// Command on a Mac, or the Windows key.
    pub meta: bool,
}

impl Modifiers {
    /// None of them.
    pub const NONE: Self = Self {
        shift: false,
        control: false,
        alt: false,
        meta: false,
    };
    /// Shift alone.
    pub const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };

    /// Whether one is held that makes a key a shortcut.
    #[must_use]
    pub fn command(self) -> bool {
        self.control || self.alt || self.meta
    }
}

/// A key, at one moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyEvent {
    /// What it means.
    pub key: Key,
    /// Which key it is, wherever it is on the person's layout: its usage number
    /// in the USB keyboard page, where the host has it.
    pub code: Option<u16>,
    /// It went down, and did not come up.
    pub down: bool,
    /// It was down already, and the system repeats it.
    pub repeat: bool,
    /// What is held with it.
    pub with: Modifiers,
    /// It is on a remote or a game controller.
    pub remote: bool,
}

impl KeyEvent {
    /// A key of a keyboard going down.
    #[must_use]
    pub fn down(key: Key) -> Self {
        Self {
            key,
            code: None,
            down: true,
            repeat: false,
            with: Modifiers::NONE,
            remote: false,
        }
    }

    /// The same key coming up.
    #[must_use]
    pub fn up(self) -> Self {
        Self {
            down: false,
            repeat: false,
            ..self
        }
    }

    /// The same key, held with others.
    #[must_use]
    pub fn with(self, with: Modifiers) -> Self {
        Self { with, ..self }
    }

    /// The same key, on a remote.
    #[must_use]
    pub fn on_remote(self) -> Self {
        Self {
            remote: true,
            ..self
        }
    }

    /// How the person is using the screen, as this key tells it. Nothing for a
    /// letter that is typed, or a shortcut (core's `modalityForKey`).
    pub(crate) fn modality(self, in_text: bool) -> Option<Modality> {
        if self.remote {
            return Some(Modality::Remote);
        }
        let press = modality::KeyPress {
            key: self.key.name(),
            with_modifier: self.with.command(),
            in_text_entry: in_text,
        };
        modality::modality_for_key(press).map(|_| Modality::Keyboard)
    }
}

/// Which part of a scroll it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WheelPhase {
    /// A wheel turned by a notch, or a trackpad of which no more is known.
    Notch,
    /// Two fingers are down on a trackpad.
    Began,
    /// They moved.
    Moved,
    /// They are up.
    Ended,
    /// It goes on after them: the system's own glide.
    Glide,
    /// That is over.
    GlideEnded,
}

/// A wheel, or two fingers on a trackpad.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WheelEvent {
    /// Across the window, in points: where the pointer is.
    pub x: f64,
    /// Down the window, in points.
    pub y: f64,
    /// How far to scroll toward the right, in points.
    pub by_x: f64,
    /// How far to scroll down, in points.
    pub by_y: f64,
    /// Which part of it.
    pub phase: WheelPhase,
}

/// What a host tells.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum InputEvent {
    /// A finger, a mouse, a trackpad or a pen.
    Pointer(PointerEvent),
    /// A key of a keyboard, a remote or a controller.
    Key(KeyEvent),
    /// A wheel, or two fingers on a trackpad.
    Wheel(WheelEvent),
    /// A trackpad's own pinch.
    Pinch(Pinch),
    /// The window is no longer the one the person uses. What was begun is not
    /// to happen: the end of it would never be told.
    Away,
}
