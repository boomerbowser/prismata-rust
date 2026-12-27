//! What a field asks of a keyboard, in Android's numbers (`InputType` and
//! `EditorInfo`). Nothing here asks Android, so it is tried on every system.

use prismata_text::Entry;
use prismata_text::typing::{Capitals, Content, Keys, Returns};

// `android.text.InputType`.
const TEXT: i32 = 1;
const NUMBER: i32 = 2;
const PHONE: i32 = 3;
const NUMBER_SIGNED: i32 = 0x1000;
const NUMBER_DECIMAL: i32 = 0x2000;
const NUMBER_PASSWORD: i32 = 0x10;
const URI: i32 = 0x10;
const EMAIL: i32 = 0x20;
const PERSON: i32 = 0x60;
const STREET: i32 = 0x70;
const PASSWORD: i32 = 0x80;
const CAPITALS_ALL: i32 = 0x1000;
const CAPITALS_WORDS: i32 = 0x2000;
const CAPITALS_SENTENCES: i32 = 0x4000;
const CORRECTS: i32 = 0x8000;
const LINES: i32 = 0x2_0000;
const NO_SUGGESTIONS: i32 = 0x8_0000;

// `android.view.inputmethod.EditorInfo`.
const NONE: i32 = 1;
const GO: i32 = 2;
const SEARCH: i32 = 3;
const SEND: i32 = 4;
const NEXT: i32 = 5;
const DONE: i32 = 6;
/// The return key ends the line.
const ENDS_LINE: i32 = 0x4000_0000;
/// The keyboard is beside the application and never in place of it.
const BESIDE: i32 = 0x0200_0000 | 0x1000_0000;
/// Nothing that is typed is learnt.
const UNLEARNT: i32 = 0x0100_0000;

/// `EditorInfo.inputType`.
pub(super) fn kind(entry: Entry) -> i32 {
    let digits = |more| match (entry.keys, entry.secret) {
        (Keys::Digits, true) => Some(NUMBER | NUMBER_PASSWORD),
        (Keys::Digits, false) => Some(NUMBER),
        (Keys::Number, false) => Some(NUMBER | more),
        (Keys::Phone, false) => Some(PHONE),
        _ => None,
    };
    if let Some(kind) = digits(NUMBER_SIGNED | NUMBER_DECIMAL) {
        return kind;
    }
    if entry.secret {
        return TEXT | PASSWORD;
    }
    let of = match (entry.keys, entry.content) {
        (Keys::Email, _) | (_, Some(Content::Email)) => EMAIL,
        (Keys::Address, _) => URI,
        (_, Some(Content::Name | Content::GivenName | Content::FamilyName)) => PERSON,
        (_, Some(Content::Street)) => STREET,
        _ => 0,
    };
    let capitals = match entry.capitals {
        Capitals::None => 0,
        Capitals::Words => CAPITALS_WORDS,
        Capitals::Sentences => CAPITALS_SENTENCES,
        Capitals::All => CAPITALS_ALL,
    };
    let corrects = match entry.corrects {
        true => CORRECTS,
        // A person's own addresses may be offered, and words made of a name or a
        // code may not.
        false if of == 0 => NO_SUGGESTIONS,
        false => 0,
    };
    let lines = if entry.paragraphs { LINES } else { 0 };
    TEXT | of | capitals | corrects | lines
}

/// `EditorInfo.imeOptions`.
pub(super) fn options(entry: Entry) -> i32 {
    let returns = match entry.returns {
        _ if entry.paragraphs => NONE | ENDS_LINE,
        Returns::Plain | Returns::Done => DONE,
        Returns::Go => GO,
        Returns::Next => NEXT,
        Returns::Search => SEARCH,
        Returns::Send => SEND,
    };
    let kept = entry.secret || entry.content == Some(Content::OneTimeCode);
    returns | BESIDE | if kept { UNLEARNT } else { 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(change: impl FnOnce(&mut Entry)) -> Entry {
        let mut entry = Entry::default();
        change(&mut entry);
        entry
    }

    #[test]
    fn a_field_asks_for_the_keys_it_needs() {
        // `textCapSentences|textAutoCorrect`, as in Android's own.
        assert_eq!(kind(Entry::default()), 0xC001);
        assert_eq!(kind(entry(|e| e.paragraphs = true)), 0x2_C001);
        let plain = |keys| {
            kind(entry(|e| {
                e.keys = keys;
                e.corrects = false;
                e.capitals = Capitals::None;
            }))
        };
        assert_eq!(plain(Keys::Number), 0x3002);
        assert_eq!(plain(Keys::Digits), 2);
        assert_eq!(plain(Keys::Phone), 3);
        assert_eq!(plain(Keys::Email), 0x21);
        assert_eq!(plain(Keys::Address), 0x11);
        assert_eq!(plain(Keys::Search), 0x8_0001);
        let named = |content| kind(entry(|e| e.content = Some(content)));
        assert_eq!(named(Content::Name) & 0xFF0, PERSON);
        assert_eq!(named(Content::Street) & 0xFF0, STREET);
    }

    #[test]
    fn nothing_of_a_password_is_learnt() {
        let secret = entry(|e| e.secret = true);
        assert_eq!(kind(secret), 0x81);
        assert_eq!(options(secret) & UNLEARNT, UNLEARNT);
        let code = entry(|e| {
            e.secret = true;
            e.keys = Keys::Digits;
        });
        assert_eq!(kind(code), 0x12);
        let once = entry(|e| e.content = Some(Content::OneTimeCode));
        assert_eq!(options(once) & UNLEARNT, UNLEARNT);
        assert_eq!(options(Entry::default()) & UNLEARNT, 0);
    }

    #[test]
    fn the_return_key_says_what_it_does() {
        let returns = |to| options(entry(|e| e.returns = to)) & 0xFF;
        let all = [
            (Returns::Plain, 6),
            (Returns::Go, 2),
            (Returns::Next, 5),
            (Returns::Search, 3),
            (Returns::Send, 4),
        ];
        for (to, number) in all {
            assert_eq!(returns(to), number, "{to:?}");
        }
        // With lines it ends one, whatever else it was to say.
        let lines = entry(|e| {
            e.paragraphs = true;
            e.returns = Returns::Send;
        });
        assert_eq!(options(lines) & (0xFF | ENDS_LINE), NONE | ENDS_LINE);
    }
}
