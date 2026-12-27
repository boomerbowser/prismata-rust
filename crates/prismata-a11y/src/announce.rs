//! What is said aloud without being asked for (design 08 §7).
//!
//! Little is. Something is said only when it changed and a person who does not
//! see it could not find that out. A thing that says how it is
//! ([`Is::Status`](crate::Is::Status), [`Is::Alert`](crate::Is::Alert)) is read
//! when it changes and needs none of these.

/// Why something is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Occasion {
    /// A dialog opened. Narrator, NVDA and Orca read one by themselves; `VoiceOver`
    /// and `TalkBack` read only the button that has the focus (S-01, S-02), so a
    /// host says this there and nowhere else.
    Opened,
    /// The application, or a component, had something to say. It waits its turn.
    Asked,
    /// The same, and it cannot wait.
    Urgent,
}

/// Something to say.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Announcement {
    /// The words.
    pub words: String,
    /// Why.
    pub occasion: Occasion,
}

/// Joins what is read one after the other, with a pause between.
#[must_use]
pub fn joined(parts: impl IntoIterator<Item = String>) -> String {
    let mut all = String::new();
    for part in parts {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if all.ends_with(char::is_alphanumeric) || all.ends_with([')', ']', '"', '”', '’']) {
            all.push_str(", ");
        } else if !all.is_empty() {
            all.push(' ');
        }
        all.push_str(part);
    }
    all
}
