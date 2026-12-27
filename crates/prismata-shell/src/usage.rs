//! Keys by their number in the USB keyboard page, which is how an iPhone and an
//! iPad name them. Nothing here asks a system.

use prismata_ui::Key;

/// The key of a number, where it does not write. `letter` is what it writes
/// without a modifier.
pub(crate) fn key(usage: u16, letter: Option<char>) -> Key {
    match usage {
        0x28 | 0x58 => Key::Enter,
        0x29 => Key::Escape,
        0x2A => Key::Backspace,
        0x2B => Key::Tab,
        0x3A..=0x45 => function(usage, 0x3A, 1),
        0x4A => Key::Home,
        0x4B => Key::PageUp,
        0x4C => Key::Delete,
        0x4D => Key::End,
        0x4E => Key::PageDown,
        0x4F => Key::Right,
        0x50 => Key::Left,
        0x51 => Key::Down,
        0x52 => Key::Up,
        0x65 => Key::Menu,
        0x68..=0x73 => function(usage, 0x68, 13),
        // Shift, Control and the like are told with the keys they change.
        0xE0..=0xE7 => Key::Other,
        _ => letter
            .filter(|l| !l.is_control())
            .map_or(Key::Other, Key::Char),
    }
}

fn function(usage: u16, first: u16, is: u8) -> Key {
    let on = u8::try_from(usage.saturating_sub(first)).unwrap_or(0);
    Key::Function(is.saturating_add(on))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_is_what_it_does_or_what_it_writes() {
        assert_eq!(key(0x04, Some('q')), Key::Char('q'));
        assert_eq!(key(0x2C, Some(' ')), Key::SPACE);
        assert_eq!(key(0x28, Some('\r')), Key::Enter);
        assert_eq!(key(0x52, None), Key::Up);
        assert_eq!(key(0x51, None), Key::Down);
        assert_eq!(key(0x3A, None), Key::Function(1));
        assert_eq!(key(0x45, None), Key::Function(12));
        assert_eq!(key(0x68, None), Key::Function(13));
        assert_eq!(key(0xE1, None), Key::Other);
        assert_eq!(key(0x39, Some('\u{10}')), Key::Other);
    }
}
