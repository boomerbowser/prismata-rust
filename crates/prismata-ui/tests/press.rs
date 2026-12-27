//! What a finger, a pointer and a key press (F-09).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::cast_precision_loss,
    reason = "tests fail loudly"
)]

use prismata_ui::act::{OnPress, on_press};
use prismata_ui::basic::{Mark, column, mark, row, text};
use prismata_ui::input::{Button, Phase, PointerEvent, PointerKind};
use prismata_ui::layer::{Float, Place, floating};
use prismata_ui::{
    AnyView, ElementId, EventOutcome, Guard, InputEvent, Interaction, Key, KeyEvent, Measure,
    OnPanic, Room, Root, Space, Theme, View, ViewEvent, Viewport, Words,
};

struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, _: Room, _: &Theme) -> Words {
        Words {
            width: words.chars().count() as f64 * 10.0,
            height: 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

/// Nothing here depends on when.
const NOW: std::time::Duration = std::time::Duration::ZERO;
const WINDOW: Viewport = Viewport {
    width: 800.0,
    height: Some(600.0),
};

#[derive(Debug, Default)]
struct State {
    pressed: Vec<u64>,
    disabled: bool,
    gone: bool,
    open: bool,
}

fn item(name: u64) -> OnPress<Mark, impl Fn(&mut State) + 'static> {
    on_press(mark(48.0), move |s: &mut State| s.pressed.push(name)).named(name)
}

/// A card that holds a button which may be disabled, and one beside it.
fn screen(s: &State) -> AnyView<State> {
    let inner = (!s.gone).then(|| item(2).disabled(s.disabled));
    let card = on_press(row((text("card"), column(inner))), |s: &mut State| {
        s.pressed.push(1);
    })
    .named(1);
    let dialog = Float {
        place: Place::Center,
        edge: Space::Xs,
        modal: true,
        dismissible: true,
    };
    let inside = s.open.then(|| item(4));
    let opener = floating(item(3), dialog, inside, |s: &mut State, _| s.open = false);
    column((card, opener)).any()
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn show() -> Screen {
    let mut root: Screen = Root::new(
        State::default(),
        |s| screen(s),
        Guard::new(OnPanic::Propagate),
    );
    root.lay_out(&WINDOW, &Type);
    root
}

fn find(root: &Screen, wanted: u64) -> ElementId {
    let tree = root.tree();
    let floating = tree
        .layers()
        .iter()
        .filter_map(prismata_ui::layer::Layer::element);
    let mut waiting: Vec<_> = root.element().into_iter().chain(floating).collect();
    while let Some(id) = waiting.pop() {
        let element = tree.get(id).expect("it lives");
        if element.stop().and_then(|s| s.name) == Some(wanted) {
            return id;
        }
        waiting.extend(element.children());
    }
    panic!("nothing is called {wanted}");
}

fn middle(root: &Screen, wanted: u64) -> (f64, f64) {
    let f = root.tree().in_window(find(root, wanted));
    (f.x + f.width / 2.0, f.y + f.height / 2.0)
}

fn point(
    root: &mut Screen,
    (id, kind): (u64, PointerKind),
    phase: Phase,
    (x, y): (f64, f64),
) -> EventOutcome {
    root.input(
        &InputEvent::Pointer(PointerEvent {
            id,
            kind,
            phase,
            x,
            y,
            pressure: None,
            with: prismata_ui::input::Modifiers::NONE,
        }),
        NOW,
    )
}

const MOUSE: (u64, PointerKind) = (0, PointerKind::Mouse);
const FINGER: (u64, PointerKind) = (7, PointerKind::Touch);
const OTHER: (u64, PointerKind) = (8, PointerKind::Touch);
const DOWN: Phase = Phase::Down(Button::Primary);
const UP: Phase = Phase::Up(Button::Primary);
const NONE: [u64; 0] = [];
const NOWHERE: (f64, f64) = (790.0, 590.0);

fn state(root: &Screen, name: u64) -> Interaction {
    root.interaction(find(root, name))
}

#[test]
fn letting_go_presses_and_sliding_off_does_not() {
    for with in [MOUSE, FINGER] {
        let mut root = show();
        let on = middle(&root, 3);
        let _ = point(&mut root, with, DOWN, on);
        assert!(state(&root, 3).pressed);
        assert_eq!(root.state().pressed, NONE, "not before it is let go");
        // Off it, and back on: it follows.
        let _ = point(&mut root, with, Phase::Move, NOWHERE);
        assert!(!state(&root, 3).pressed);
        let _ = point(&mut root, with, Phase::Move, on);
        assert!(state(&root, 3).pressed);
        let _ = point(&mut root, with, UP, on);
        assert_eq!(root.state().pressed, [3]);
        assert!(!state(&root, 3).pressed);

        let _ = point(&mut root, with, DOWN, on);
        let _ = point(&mut root, with, UP, NOWHERE);
        assert_eq!(root.state().pressed, [3]);
        // Nor does what the system takes, or a window that is left.
        let _ = point(&mut root, with, DOWN, on);
        let _ = point(&mut root, with, Phase::Cancel, on);
        let _ = point(&mut root, with, UP, on);
        let _ = point(&mut root, with, DOWN, on);
        let _ = root.input(&InputEvent::Away, NOW);
        assert!(!state(&root, 3).pressed);
        let _ = point(&mut root, with, UP, on);
        assert_eq!(root.state().pressed, [3]);
        // A press that began elsewhere is not this one's.
        let _ = point(&mut root, with, DOWN, NOWHERE);
        let _ = point(&mut root, with, UP, on);
        assert_eq!(root.state().pressed, [3]);
    }
}

#[test]
fn the_innermost_is_pressed_and_one_that_is_disabled_presses_nothing() {
    let mut root = show();
    let (inner, card) = (middle(&root, 2), {
        let f = root.tree().in_window(find(&root, 1));
        (f.x + 5.0, f.y + f.height / 2.0)
    });
    for at in [inner, card] {
        let _ = point(&mut root, MOUSE, DOWN, at);
        let _ = point(&mut root, MOUSE, UP, at);
    }
    assert_eq!(root.state().pressed, [2, 1]);
    root.update(|s| s.disabled = true);
    assert_eq!(
        point(&mut root, MOUSE, DOWN, inner),
        EventOutcome::Handled,
        "it does not go through to what is beneath"
    );
    assert!(!state(&root, 2).pressed && !state(&root, 1).pressed);
    let _ = point(&mut root, MOUSE, UP, inner);
    // Assistive technology cannot press it either.
    let _ = root.send(find(&root, 2), ViewEvent::Press);
    assert_eq!(root.state().pressed, [2, 1]);
}

#[test]
fn what_goes_or_is_disabled_while_it_is_held_is_not_pressed() {
    let mut root = show();
    let on = middle(&root, 2);
    let _ = point(&mut root, MOUSE, DOWN, on);
    root.update(|s| s.disabled = true);
    let _ = point(&mut root, MOUSE, UP, on);
    root.update(|s| s.disabled = false);
    let _ = point(&mut root, MOUSE, DOWN, on);
    root.update(|s| s.gone = true);
    root.lay_out(&WINDOW, &Type);
    let _ = point(&mut root, MOUSE, UP, on);
    assert_eq!(root.state().pressed, NONE);
}

#[test]
fn two_fingers_press_two_things() {
    let mut root = show();
    let (a, b) = (middle(&root, 2), middle(&root, 3));
    let _ = point(&mut root, FINGER, DOWN, a);
    let _ = point(&mut root, OTHER, DOWN, b);
    assert!(state(&root, 2).pressed && state(&root, 3).pressed);
    let _ = point(&mut root, FINGER, UP, a);
    assert!(state(&root, 3).pressed);
    let _ = point(&mut root, OTHER, UP, b);
    assert_eq!(root.state().pressed, [2, 3]);
}

#[test]
fn a_pointer_hovers_and_a_finger_does_not() {
    let mut root = show();
    let (a, b) = (middle(&root, 2), middle(&root, 3));
    let _ = point(&mut root, FINGER, Phase::Move, a);
    assert!(!state(&root, 2).hovered);
    let _ = point(&mut root, MOUSE, Phase::Move, a);
    assert!(state(&root, 2).hovered && !state(&root, 1).hovered);
    // While one is held no other looks as if it could be pressed.
    let _ = point(&mut root, MOUSE, DOWN, a);
    let _ = point(&mut root, MOUSE, Phase::Move, b);
    assert!(!state(&root, 3).hovered);
    let _ = point(&mut root, MOUSE, UP, b);
    assert!(state(&root, 3).hovered);
    // Something opens over it, and the pointer has not moved.
    root.update(|s| s.open = true);
    root.lay_out(&WINDOW, &Type);
    assert!(!state(&root, 3).hovered);
    root.update(|s| s.open = false);
    root.lay_out(&WINDOW, &Type);
    assert!(state(&root, 3).hovered);
    let _ = point(&mut root, MOUSE, Phase::Move, a);
    root.update(|s| s.disabled = true);
    root.lay_out(&WINDOW, &Type);
    assert!(!state(&root, 2).hovered);
    let _ = point(&mut root, MOUSE, Phase::Move, b);
    let _ = point(&mut root, MOUSE, Phase::Leave, b);
    assert!(!state(&root, 3).hovered);
}

#[test]
fn a_press_beside_a_dialog_closes_it_and_presses_nothing() {
    let mut root = show();
    root.update(|s| s.open = true);
    root.lay_out(&WINDOW, &Type);
    let beneath = middle(&root, 3);
    let _ = point(&mut root, MOUSE, DOWN, beneath);
    let _ = point(&mut root, MOUSE, UP, beneath);
    assert!(!root.state().open);
    assert_eq!(root.state().pressed, NONE);
}

#[test]
fn enter_presses_at_once_and_the_others_as_they_come_up() {
    let mut root = show();
    let to = find(&root, 3);
    assert!(root.set_focus(to));
    let enter = KeyEvent::down(Key::Enter);
    let _ = root.input(&InputEvent::Key(enter), NOW);
    assert_eq!(root.state().pressed, [3]);
    // Held, it presses once.
    let repeat = KeyEvent {
        repeat: true,
        ..enter
    };
    let _ = root.input(&InputEvent::Key(repeat), NOW);
    let _ = root.input(&InputEvent::Key(enter.up()), NOW);
    assert_eq!(root.state().pressed, [3]);
    for key in [
        KeyEvent::down(Key::SPACE),
        KeyEvent::down(Key::Select).on_remote(),
    ] {
        let _ = root.input(&InputEvent::Key(key), NOW);
        assert!(state(&root, 3).pressed);
        let before = root.state().pressed.len();
        let _ = root.input(&InputEvent::Key(key.up()), NOW);
        assert!(!state(&root, 3).pressed);
        assert_eq!(root.state().pressed.len(), before + 1);
        // Escape lets go of it, and closes nothing.
        let _ = root.input(&InputEvent::Key(key), NOW);
        let _ = root.input(&InputEvent::Key(KeyEvent::down(Key::Escape)), NOW);
        let _ = root.input(&InputEvent::Key(key.up()), NOW);
        assert_eq!(root.state().pressed.len(), before + 1);
        // Nor does it press what the focus has gone on to.
        let _ = root.input(&InputEvent::Key(key), NOW);
        let _ = root.input(&InputEvent::Key(KeyEvent::down(Key::Tab)), NOW);
        let _ = root.enter(false);
        let _ = root.input(&InputEvent::Key(key.up()), NOW);
        assert_eq!(root.state().pressed.len(), before + 1);
        assert!(root.set_focus(to));
    }
}

#[test]
fn a_shortcut_presses_nothing() {
    let mut root = show();
    assert!(root.set_focus(find(&root, 2)));
    let control = prismata_ui::input::Modifiers {
        control: true,
        ..Default::default()
    };
    for key in [Key::Enter, Key::SPACE, Key::Tab] {
        let key = KeyEvent::down(key).with(control);
        assert_eq!(
            root.input(&InputEvent::Key(key), NOW),
            EventOutcome::Ignored
        );
        let _ = root.input(&InputEvent::Key(key.up()), NOW);
    }
    assert_eq!(root.state().pressed, NONE);
}
