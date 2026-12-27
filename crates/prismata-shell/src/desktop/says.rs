//! What winit says, in the library's words. Nothing here asks a system.

use prismata_core::generated::flat::component::action::MIN_TARGET;
use prismata_ui::input::{
    Button, Key, KeyEvent, Modifiers, Phase, PointerEvent, PointerKind, WheelEvent, WheelPhase,
};
use winit::event::{
    ButtonSource, ElementState, MouseButton, MouseScrollDelta, PointerKind as From, ScrollSource,
    TabletToolData, TouchPhase,
};
use winit::keyboard::{self, ModifiersState, NamedKey, PhysicalKey};

pub(super) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        control: state.control_key(),
        alt: state.alt_key(),
        meta: state.meta_key(),
    }
}

fn named(key: NamedKey) -> Key {
    match key {
        NamedKey::Enter => Key::Enter,
        NamedKey::Tab => Key::Tab,
        NamedKey::Escape => Key::Escape,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::ArrowUp => Key::Up,
        NamedKey::ArrowDown => Key::Down,
        NamedKey::ArrowLeft => Key::Left,
        NamedKey::ArrowRight => Key::Right,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::ContextMenu => Key::Menu,
        NamedKey::BrowserBack => Key::Back,
        NamedKey::MediaPlayPause => Key::PlayPause,
        NamedKey::F1 => Key::Function(1),
        NamedKey::F2 => Key::Function(2),
        NamedKey::F3 => Key::Function(3),
        NamedKey::F4 => Key::Function(4),
        NamedKey::F5 => Key::Function(5),
        NamedKey::F6 => Key::Function(6),
        NamedKey::F7 => Key::Function(7),
        NamedKey::F8 => Key::Function(8),
        NamedKey::F9 => Key::Function(9),
        NamedKey::F10 => Key::Function(10),
        NamedKey::F11 => Key::Function(11),
        NamedKey::F12 => Key::Function(12),
        _ => Key::Other,
    }
}

/// A key. One that writes something is that letter, as the person's own
/// keyboard has it without Control.
pub(super) fn key(event: &winit::event::KeyEvent, with: Modifiers) -> KeyEvent {
    let letter = |key: &keyboard::Key| match key {
        keyboard::Key::Named(key) => named(*key),
        keyboard::Key::Character(words) => {
            let mut letters = words.chars();
            match (letters.next(), letters.next()) {
                (Some(letter), None) => Key::Char(letter),
                _ => Key::Other,
            }
        }
        _ => Key::Other,
    };
    // With a modifier a shortcut is meant, and not what the two together write.
    let key = if with.control || with.alt || with.meta {
        letter(&event.key_without_modifiers)
    } else {
        letter(&event.logical_key)
    };
    KeyEvent {
        key,
        code: match event.physical_key {
            PhysicalKey::Code(code) => u16::try_from(code as u32).ok(),
            PhysicalKey::Unidentified(_) => None,
        },
        down: event.state == ElementState::Pressed,
        repeat: event.repeat,
        with,
        remote: false,
    }
}

/// The letters that a key writes, where they are meant as letters: with Control
/// or Alt alone they are a shortcut, and with both they are the third letter on
/// a key.
pub(super) fn letters(event: &winit::event::KeyEvent, with: Modifiers) -> Option<&str> {
    let shortcut = with.meta || with.control != with.alt;
    let words = event.text.as_deref()?;
    let writes = event.state == ElementState::Pressed && !shortcut;
    (writes && !words.chars().any(char::is_control)).then_some(words)
}

/// Every hand has a number of its own, and a mouse's is nought.
fn whose(kind: From) -> (u64, PointerKind) {
    match kind {
        From::Touch(finger) => {
            let finger = u64::try_from(finger.into_raw()).unwrap_or(u64::MAX);
            (finger.saturating_add(2), PointerKind::Touch)
        }
        From::TabletTool(_) => (1, PointerKind::Pen),
        From::Mouse | From::Unknown | _ => (0, PointerKind::Mouse),
    }
}

/// Where and how something points.
#[derive(Debug, Clone, Copy)]
pub(super) struct Point {
    /// In the window, in points.
    pub(super) at: (f64, f64),
    pub(super) with: Modifiers,
}

pub(super) fn pointer(
    kind: From,
    phase: Phase,
    point: Point,
    pressure: Option<f64>,
) -> PointerEvent {
    let (id, kind) = whose(kind);
    PointerEvent {
        id,
        kind,
        phase,
        x: point.at.0,
        y: point.at.1,
        pressure,
        with: point.with,
    }
}

fn button(button: MouseButton) -> Option<Button> {
    Some(match button {
        MouseButton::Left => Button::Primary,
        MouseButton::Right => Button::Secondary,
        MouseButton::Middle => Button::Middle,
        MouseButton::Back => Button::Back,
        MouseButton::Forward => Button::Forward,
        _ => return None,
    })
}

fn pen_pressure(data: &TabletToolData) -> Option<f64> {
    data.force.map(|f| f.normalized(None))
}

/// A button that went down or came up. Nothing for one the library has no
/// meaning for.
pub(super) fn pressed(
    source: &ButtonSource,
    state: ElementState,
    point: Point,
) -> Option<PointerEvent> {
    let (kind, pressure) = match source {
        ButtonSource::Touch { finger_id, force } => {
            (From::Touch(*finger_id), force.map(|f| f.normalized(None)))
        }
        ButtonSource::TabletTool { kind, data, .. } => {
            (From::TabletTool(*kind), pen_pressure(data))
        }
        _ => (From::Mouse, None),
    };
    let which = source.clone().mouse_button().and_then(button)?;
    let phase = if state == ElementState::Pressed {
        Phase::Down(which)
    } else {
        Phase::Up(which)
    };
    Some(pointer(kind, phase, point, pressure))
}

/// A wheel, or two fingers on a trackpad. winit says how far the content goes,
/// and the library how far the view does.
pub(super) fn wheel(
    delta: MouseScrollDelta,
    phase: TouchPhase,
    source: ScrollSource,
    at: (f64, f64),
    scale: f64,
) -> WheelEvent {
    let (by_x, by_y) = match delta {
        // A line, as an arrow key goes.
        MouseScrollDelta::LineDelta(x, y) => (f64::from(x) * MIN_TARGET, f64::from(y) * MIN_TARGET),
        MouseScrollDelta::PixelDelta(by) => (by.x / scale, by.y / scale),
        _ => (0.0, 0.0),
    };
    let over = matches!(phase, TouchPhase::Ended | TouchPhase::Cancelled);
    let phase = match source {
        ScrollSource::Finger if phase == TouchPhase::Started => WheelPhase::Began,
        ScrollSource::Finger if over => WheelPhase::Ended,
        ScrollSource::Finger => WheelPhase::Moved,
        ScrollSource::Momentum if over => WheelPhase::GlideEnded,
        ScrollSource::Momentum => WheelPhase::Glide,
        _ => WheelPhase::Notch,
    };
    WheelEvent {
        x: at.0,
        y: at.1,
        by_x: -by_x,
        by_y: -by_y,
        phase,
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    reason = "a test: it may panic"
)]
mod tests {
    use winit::dpi::PhysicalPosition;
    use winit::event::FingerId;
    use winit::keyboard::{KeyCode, KeyLocation, NativeKeyCode};

    use super::*;

    fn pressed_key(
        logical: keyboard::Key,
        plain: &str,
        text: Option<&str>,
    ) -> winit::event::KeyEvent {
        winit::event::KeyEvent {
            physical_key: PhysicalKey::Code(KeyCode::KeyA),
            logical_key: logical,
            text: text.map(Into::into),
            location: KeyLocation::Standard,
            state: ElementState::Pressed,
            repeat: false,
            text_with_all_modifiers: None,
            key_without_modifiers: keyboard::Key::Character(plain.into()),
        }
    }

    const CONTROL: Modifiers = Modifiers {
        control: true,
        ..Modifiers::NONE
    };
    const THIRD: Modifiers = Modifiers {
        control: true,
        alt: true,
        ..Modifiers::NONE
    };

    #[test]
    fn a_key_is_its_letter_and_a_shortcut_is_the_key() {
        let character = |words: &str| keyboard::Key::Character(words.into());
        let plain = pressed_key(character("A"), "a", Some("A"));
        assert_eq!(key(&plain, Modifiers::SHIFT).key, Key::Char('A'));
        assert_eq!(letters(&plain, Modifiers::SHIFT), Some("A"));
        // What Control and a letter write together is a sign nobody typed.
        let shortcut = pressed_key(character("\u{1}"), "a", Some("\u{1}"));
        assert_eq!(key(&shortcut, CONTROL).key, Key::Char('a'));
        assert_eq!(letters(&shortcut, CONTROL), None);
        // With Alt alone it opens a menu, whatever the key would write.
        let alt = Modifiers {
            alt: true,
            ..Modifiers::NONE
        };
        assert_eq!(letters(&plain, alt), None);
        // The third letter on a key comes with both, and is written.
        let third = pressed_key(character("@"), "q", Some("@"));
        assert_eq!(letters(&third, THIRD), Some("@"));
        let enter = pressed_key(keyboard::Key::Named(NamedKey::Enter), "", Some("\r"));
        assert_eq!(key(&enter, Modifiers::NONE).key, Key::Enter);
        assert_eq!(letters(&enter, Modifiers::NONE), None);
        let mut up = plain;
        up.state = ElementState::Released;
        up.physical_key = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
        assert!(!key(&up, Modifiers::NONE).down);
        assert_eq!(key(&up, Modifiers::NONE).code, None);
        assert_eq!(letters(&up, Modifiers::NONE), None);
    }

    #[test]
    fn every_hand_is_another() {
        let point = Point {
            at: (3.0, 4.0), // lint-tokens: allow(a test's own number)
            with: Modifiers::SHIFT,
        };
        let finger = |raw| ButtonSource::Touch {
            finger_id: FingerId::from_raw(raw),
            force: None,
        };
        let down = |source: &ButtonSource| pressed(source, ElementState::Pressed, point).unwrap();
        let (one, two) = (down(&finger(0)), down(&finger(1)));
        let mouse = down(&ButtonSource::Mouse(MouseButton::Right));
        assert_eq!(
            (one.kind, mouse.kind),
            (PointerKind::Touch, PointerKind::Mouse)
        );
        assert!(one.id != two.id && one.id != mouse.id && two.id != mouse.id);
        assert_eq!(mouse.phase, Phase::Down(Button::Secondary));
        assert_eq!((mouse.x, mouse.y, mouse.with), (3.0, 4.0, Modifiers::SHIFT)); // lint-tokens: allow(a test's own number)
        // One that the library has no meaning for is nothing.
        let odd = ButtonSource::Mouse(MouseButton::Button9);
        assert_eq!(pressed(&odd, ElementState::Pressed, point), None);
    }

    #[test]
    fn a_wheel_goes_a_line_and_a_trackpad_as_far_as_the_fingers() {
        let pad = MouseScrollDelta::PixelDelta(PhysicalPosition::new(0.0, -30.0)); // lint-tokens: allow(a test's own number)
        let at = (1.0, 2.0);
        let went = |delta, phase, source| wheel(delta, phase, source, at, 2.0);
        let notch = went(
            MouseScrollDelta::LineDelta(0.0, -1.0),
            TouchPhase::Moved,
            ScrollSource::Wheel,
        );
        assert_eq!((notch.by_y, notch.phase), (MIN_TARGET, WheelPhase::Notch));
        let finger = went(pad, TouchPhase::Started, ScrollSource::Finger);
        assert_eq!((finger.by_y, finger.phase), (15.0, WheelPhase::Began)); // lint-tokens: allow(a test's own number)
        let phases = [
            (TouchPhase::Moved, ScrollSource::Finger, WheelPhase::Moved),
            (TouchPhase::Ended, ScrollSource::Finger, WheelPhase::Ended),
            (TouchPhase::Moved, ScrollSource::Momentum, WheelPhase::Glide),
            (
                TouchPhase::Ended,
                ScrollSource::Momentum,
                WheelPhase::GlideEnded,
            ),
        ];
        for (phase, source, wanted) in phases {
            assert_eq!(
                went(pad, phase, source).phase,
                wanted,
                "{phase:?} {source:?}"
            );
        }
    }
}
