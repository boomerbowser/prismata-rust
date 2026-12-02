//! Port of `core/assets/core/modality.js`: what an input says about how the
//! person is interacting, so that focus rings appear only when needed (the
//! comfort ruling of 17 November 2026; design 04 §3.3).
//!
//! `modality.js` also watches a document's events; a native host does that
//! itself and asks [`modality_for_key`] what each key press means. A pointer or
//! touch press always means [`Modality::Pointer`].

/// How the person is interacting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Modality {
    /// A pointer or a finger: no focus ring.
    Pointer,
    /// The keyboard (or a remote, a switch): focus rings are drawn.
    Keyboard,
}

impl Modality {
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pointer => "pointer",
            Self::Keyboard => "keyboard",
        }
    }
}

/// Keys that navigate, and so mean a keyboard user, outside a text field.
const NAVIGATION: [&str; 11] = [
    "ArrowUp",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Enter",
    " ",
    "Escape",
];
/// Keys that move focus wherever focus is, a text field included.
const ALWAYS: [&str; 3] = ["Tab", "F6", "F10"];
/// The `<input>` types that take typed text (and an absent type).
const TEXT_TYPES: [&str; 13] = [
    "text",
    "search",
    "email",
    "url",
    "tel",
    "password",
    "number",
    "date",
    "datetime-local",
    "month",
    "time",
    "week",
    "",
];

/// What received a key press, as much as [`is_text_entry`] needs to know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    /// Whether it is an element at all (`nodeType === 1`).
    pub element: bool,
    /// Its tag name, as the host reports it.
    pub tag: &'a str,
    /// Its `type` attribute, if it has one.
    pub input_type: Option<&'a str>,
    /// Whether it is content-editable.
    pub content_editable: bool,
}

/// `isTextEntry(target)`: a content-editable element, a `TEXTAREA`, or an
/// `INPUT` whose type takes typed text.
#[must_use]
pub fn is_text_entry(target: Option<&Target<'_>>) -> bool {
    let Some(target) = target.filter(|t| t.element) else {
        return false;
    };
    if target.content_editable {
        return true;
    }
    match target.tag {
        "TEXTAREA" => true,
        "INPUT" => {
            let kind = target.input_type.unwrap_or_default().to_lowercase();
            TEXT_TYPES.contains(&kind.as_str())
        }
        _ => false,
    }
}

/// A key press, as [`modality_for_key`] reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress<'a> {
    /// The key, by its `KeyboardEvent.key` name.
    pub key: &'a str,
    /// Whether Meta, Control or Alt was held.
    pub with_modifier: bool,
    /// Whether focus was in a text field ([`is_text_entry`]).
    pub in_text_entry: bool,
}

/// `modalityForKey(event)`: [`Modality::Keyboard`] for a key that moves focus
/// or navigates, `None` for one that says nothing (a letter typed, a shortcut,
/// navigation keys inside a text field).
#[must_use]
pub fn modality_for_key(press: KeyPress<'_>) -> Option<Modality> {
    if ALWAYS.contains(&press.key) {
        return Some(Modality::Keyboard);
    }
    if press.with_modifier || !NAVIGATION.contains(&press.key) || press.in_text_entry {
        return None;
    }
    Some(Modality::Keyboard)
}
