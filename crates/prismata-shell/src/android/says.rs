//! What Android says of keys, fingers and wheels, in the library's words. Nothing
//! here asks a system.

use prismata_ui::input::{
    Button, Key, Modifiers, Phase, PointerEvent, PointerKind, WheelEvent, WheelPhase,
};

/// What was held, as `KeyEvent.getMetaState` has it.
pub(super) fn modifiers(meta: i32) -> Modifiers {
    let has = |bit: i32| meta & bit != 0;
    Modifiers {
        shift: has(0x1),
        alt: has(0x2),
        control: has(0x1000),
        meta: has(0x1_0000),
    }
}

/// A key, by its number in `KeyEvent`, and the letter that it writes.
pub(super) fn key(code: i32, letter: Option<char>) -> Key {
    let function = |first: i32| {
        let on = u8::try_from(code.saturating_sub(first)).unwrap_or(0);
        Key::Function(on.saturating_add(1))
    };
    match code {
        // And a controller's B.
        4 | 97 => Key::Back,
        19 => Key::Up,
        20 => Key::Down,
        21 => Key::Left,
        22 => Key::Right,
        // The middle of a remote, and a controller's A.
        23 | 96 => Key::Select,
        61 => Key::Tab,
        66 | 160 => Key::Enter,
        67 => Key::Backspace,
        82 => Key::Menu,
        85 => Key::PlayPause,
        92 => Key::PageUp,
        93 => Key::PageDown,
        111 => Key::Escape,
        112 => Key::Delete,
        122 => Key::Home,
        123 => Key::End,
        131..=142 => function(131),
        _ => letter.map_or(Key::Other, Key::Char),
    }
}

/// One finger of a `MotionEvent`, or a pen or a mouse.
#[derive(Debug, Clone, Copy)]
pub(super) struct Touch {
    pub(super) id: i32,
    /// Its tool, as in `MotionEvent.getToolType`.
    pub(super) tool: i32,
    /// As in `MotionEvent.getActionMasked`.
    pub(super) action: i32,
    /// As in `MotionEvent.getButtonState`.
    pub(super) button: i32,
    /// In the view, in points.
    pub(super) at: (f64, f64),
    pub(super) pressure: f64,
    pub(super) meta: i32,
}

/// Nothing for an action that the library has no meaning for.
pub(super) fn pointer(touch: Touch) -> Option<PointerEvent> {
    // Every hand has a number of its own, and a mouse's is nought.
    let (id, kind) = match touch.tool {
        2 | 4 => (1, PointerKind::Pen),
        3 => (0, PointerKind::Mouse),
        _ => {
            let finger = u64::try_from(touch.id).unwrap_or(0);
            (finger.saturating_add(2), PointerKind::Touch)
        }
    };
    let button = match touch.button {
        // A mouse's second, and a pen's barrel.
        2 | 32 => Button::Secondary,
        4 => Button::Middle,
        8 => Button::Back,
        16 => Button::Forward,
        _ => Button::Primary,
    };
    let phase = match touch.action {
        0 | 5 => Phase::Down(button),
        1 | 6 => Phase::Up(button),
        2 | 7 | 9 => Phase::Move,
        3 => Phase::Cancel,
        10 => Phase::Leave,
        _ => return None,
    };
    Some(PointerEvent {
        id,
        kind,
        phase,
        x: touch.at.0,
        y: touch.at.1,
        pressure: (kind == PointerKind::Pen).then_some(touch.pressure),
        with: modifiers(touch.meta),
    })
}

/// A wheel's notch, or two fingers on a trackpad, which Android tells alike.
pub(super) fn wheel(at: (f64, f64), by: (f64, f64)) -> WheelEvent {
    WheelEvent {
        x: at.0,
        y: at.1,
        by_x: by.0,
        by_y: by.1,
        phase: WheelPhase::Notch,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test: it may panic")]
mod tests {
    use super::*;

    const FINGER: Touch = Touch {
        id: 0,
        tool: 1,
        action: 0,
        button: 0,
        at: (3.0, 4.0), // lint-tokens: allow(a test's own number)
        pressure: 1.0,
        meta: 0,
    };

    #[test]
    fn a_key_is_what_it_does_or_what_it_writes() {
        assert_eq!(key(29, Some('a')), Key::Char('a'));
        assert_eq!(key(62, Some(' ')), Key::SPACE);
        assert_eq!(key(66, Some('\n')), Key::Enter);
        assert_eq!((key(4, None), key(97, None)), (Key::Back, Key::Back));
        assert_eq!((key(23, None), key(96, None)), (Key::Select, Key::Select));
        assert_eq!((key(19, None), key(20, None)), (Key::Up, Key::Down));
        assert_eq!((key(21, None), key(22, None)), (Key::Left, Key::Right));
        assert_eq!(key(131, None), Key::Function(1));
        assert_eq!(key(142, None), Key::Function(12));
        assert_eq!(key(59, None), Key::Other);
        let with = modifiers(0x1001);
        assert!(with.control && with.shift && !with.alt && !with.meta);
    }

    #[test]
    fn every_hand_is_another() {
        let of = |tool, id| {
            let event = pointer(Touch { id, tool, ..FINGER }).unwrap();
            (event.id, event.kind)
        };
        assert_eq!(of(1, 0), (2, PointerKind::Touch));
        assert_eq!(of(1, 1), (3, PointerKind::Touch));
        assert_eq!(of(3, 0), (0, PointerKind::Mouse));
        assert_eq!(of(2, 0), (1, PointerKind::Pen));
    }

    #[test]
    fn it_goes_down_and_comes_up_with_its_button() {
        let of = |action, button| {
            let touch = Touch {
                action,
                button,
                ..FINGER
            };
            pointer(touch).map(|e| e.phase)
        };
        assert_eq!(of(0, 0), Some(Phase::Down(Button::Primary)));
        assert_eq!(of(5, 0), Some(Phase::Down(Button::Primary)));
        assert_eq!(of(1, 2), Some(Phase::Up(Button::Secondary)));
        assert_eq!(of(2, 0), Some(Phase::Move));
        assert_eq!(of(3, 0), Some(Phase::Cancel));
        assert_eq!(of(10, 0), Some(Phase::Leave));
        assert_eq!(of(11, 1), None);
    }

    #[test]
    fn a_wheel_goes_as_far_as_it_says() {
        let event = wheel((1.0, 2.0), (0.0, -2.0));
        assert!((event.y - 2.0).abs() < f64::EPSILON && event.by_y < 0.0);
        assert_eq!(event.phase, WheelPhase::Notch);
    }
}
