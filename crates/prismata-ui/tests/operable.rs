//! `verify-keyboard`, `verify-touch` and `verify-remote` on a test component
//! (F-09): one screen with something of everything a component can be made of,
//! in each of the three forms, worked with one input alone. Each check also
//! finds what is planted for it.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::cast_precision_loss,
    clippy::arithmetic_side_effects,
    reason = "tests fail loudly"
)]

use std::time::Duration;

use prismata_ui::act::{Grip, focusable, on_grip, on_key, on_press, walk};
use prismata_ui::basic::{column, mark, row, text};
use prismata_ui::gesture::{on_menu, on_pan};
use prismata_ui::input::{Button, Phase, PointerEvent, PointerKind};
use prismata_ui::layer::{Along, Float, Place, Side, floating};
use prismata_ui::list::list;
use prismata_ui::operable::{Alone, Missed, Why, missed};
use prismata_ui::scroll::{Axis, scroll, scroll_across};
use prismata_ui::theme::reads;
use prismata_ui::{
    AnyView, DeviceClass, ElementId, EventOutcome, Form, Guard, InputEvent, Key, KeyEvent, Measure,
    OnPanic, Reading, Room, Root, Space, Theme, View, Viewport, Walk, Words,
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

const NOW: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct State {
    pressed: u32,
    menu: bool,
    dialog: bool,
    value: f64,
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn press() -> AnyView<State> {
    on_press(mark(48.0), |s: &mut State| s.pressed += 1).any()
}

/// A slider's thumb: dragged by a finger, stepped by keys, held by a remote.
fn thumb() -> AnyView<State> {
    let held = on_grip(mark(48.0), |s: &mut State, grip| {
        if let Grip::Step { .. } = grip {
            s.value += 1.0;
        }
    });
    let keys = on_key(held, |_: &mut State, _| EventOutcome::Ignored);
    on_pan(keys, Axis::Across, |s: &mut State, pan| s.value = pan.by.0).any()
}

/// A select, in the form there is.
fn select(s: &State, form: Form) -> AnyView<State> {
    let options = (0..6).map(|_| press()).collect::<Vec<_>>();
    let options = walk(column(options), Walk::COLUMN.around());
    let place = match form {
        Form::Compact => Place::Foot,
        Form::Room => Place::Center,
        _ => Place::Beside {
            side: Side::Below,
            along: Along::Start,
            as_wide: true,
        },
    };
    let float = Float {
        place,
        edge: Space::Xs,
        modal: form != Form::Regular,
        dismissible: true,
    };
    let trigger = on_press(mark(48.0), |s: &mut State| s.menu = true);
    let panel = s.menu.then_some(options);
    floating(trigger, float, panel, |s: &mut State, _| s.menu = false).any()
}

fn dialog(s: &State) -> AnyView<State> {
    let float = Float {
        place: Place::Center,
        edge: Space::Md,
        modal: true,
        dismissible: true,
    };
    let inside = s.dialog.then(|| {
        let field = focusable(mark(48.0)).text().any();
        let words = scroll(column(vec![mark(48.0); 30]));
        column((field, words, row((press(), press()))))
    });
    let trigger = on_press(mark(48.0), |s: &mut State| s.dialog = true);
    floating(trigger, float, inside, |s: &mut State, _| s.dialog = false).any()
}

/// The test component.
fn everything(_: &mut State) -> AnyView<State> {
    reads(|s: &State, t: &Reading<'_>| {
        let form = t.form();
        let bar = walk(row((press(), press(), press())), Walk::ROW);
        let card = on_press(row((text("a card"), press())), |s: &mut State| {
            s.pressed += 1;
        });
        let card = on_menu(card, |s: &mut State, _| s.pressed += 1);
        let shelf = scroll_across(row((0..14).map(|_| press()).collect::<Vec<_>>()));
        let disabled = on_press(mark(48.0), |_: &mut State| {}).disabled(true);
        let rows = walk(list(60, 48.0, |_: &State, _| press()), Walk::COLUMN);
        let top = row((select(s, form), thumb(), dialog(s), disabled));
        column((bar, top, card, walk(shelf, Walk::EACH), rows))
    })
    .any()
}

const DEVICES: [(DeviceClass, f64, f64); 4] = [
    (DeviceClass::Phone, 390.0, 844.0),
    (DeviceClass::Tablet, 820.0, 1180.0),
    (DeviceClass::Desktop, 1280.0, 800.0),
    (DeviceClass::Tv, 960.0, 540.0),
];

fn look(
    describe: fn(&mut State) -> AnyView<State>,
    alone: Alone,
    (device, width, height): (DeviceClass, f64, f64),
    set: fn(&mut State),
) -> (Vec<Missed>, Screen) {
    let mut root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
    root.set_device(device);
    root.update(set);
    let window = Viewport {
        width,
        height: Some(height),
    };
    let found = missed(&mut root, alone, &window, &Type, NOW);
    (found, root)
}

type Set = fn(&mut State);

fn is_worked_with(alone: Alone) {
    let states: [(&str, Set); 3] = [
        ("closed", |_| {}),
        ("its menu open", |s| s.menu = true),
        ("its dialog open", |s| s.dialog = true),
    ];
    for device in DEVICES {
        for (what, set) in states {
            let (found, root) = look(everything, alone, device, set);
            assert_eq!(found, [], "{alone:?} on {device:?}, {what}");
            assert_eq!(root.state().pressed, 0, "looking presses nothing");
        }
    }
}

fn finds(alone: Alone, describe: fn(&mut State) -> AnyView<State>, why: Why) {
    let (found, _) = look(
        describe,
        alone,
        (DeviceClass::Desktop, 1280.0, 800.0),
        |_| {},
    );
    assert_eq!(found.len(), 1, "{why:?} {found:?}");
    assert!(found.iter().all(|m| m.why == why), "{found:?}");
}

/// A row that is swiped and nothing else: no key can do it.
fn swiped(_: &mut State) -> AnyView<State> {
    let row = on_pan(row((text("a row"),)), Axis::Across, |s: &mut State, _| {
        s.value = 1.0;
    });
    column((row, press())).any()
}

#[test]
fn verify_keyboard() {
    is_worked_with(Alone::Keyboard);
    finds(Alone::Keyboard, swiped, Why::GestureOnly);
    // An item that takes the arrows for itself, and gives none back.
    finds(
        Alone::Keyboard,
        |_| {
            let greedy = on_key(press(), |_: &mut State, _| EventOutcome::Handled);
            walk(row((greedy, press())), Walk::ROW).any()
        },
        Why::NotReached,
    );
}

#[test]
fn verify_touch() {
    is_worked_with(Alone::Touch);
    // Beside the window, where nothing scrolls.
    finds(
        Alone::Touch,
        |_| row((row((mark(1300.0),)), press())).any(),
        Why::Covered,
    );
    // All of it is under what it holds.
    finds(
        Alone::Touch,
        |_| {
            let outer = on_press(column((press(),)), |_: &mut State| {});
            row((outer,)).any()
        },
        Why::Covered,
    );
}

#[test]
fn verify_remote() {
    is_worked_with(Alone::Remote);
    finds(Alone::Remote, swiped, Why::GestureOnly);
    finds(
        Alone::Remote,
        |_| {
            let greedy = on_key(press(), |_: &mut State, _| EventOutcome::Handled);
            row((greedy, press())).any()
        },
        Why::NotReached,
    );
}

/// Everything that shows a ring.
fn rings(root: &Screen) -> Vec<ElementId> {
    let mut waiting: Vec<_> = root.element().into_iter().collect();
    let mut found = Vec::new();
    while let Some(id) = waiting.pop() {
        if root.interaction(id).ring {
            found.push(id);
        }
        waiting.extend(root.tree().get(id).expect("it lives").children());
    }
    found
}

/// Presses everything there is with `kind`, has the program focus it as well,
/// and gives what shows a ring for it.
fn rings_after(root: &mut Screen, kind: PointerKind) -> Vec<ElementId> {
    let mut found = Vec::new();
    let mut waiting: Vec<_> = root.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        waiting.extend(root.tree().get(id).expect("it lives").children());
        let f = root.tree().in_window(id);
        for phase in [Phase::Down(Button::Primary), Phase::Cancel] {
            let event = PointerEvent {
                id: 1,
                kind,
                phase,
                x: f.x + 5.0,
                y: f.y + 5.0,
                pressure: None,
                with: prismata_ui::input::Modifiers::NONE,
            };
            let _ = root.input(&InputEvent::Pointer(event), NOW);
            found.extend(rings(root));
        }
        root.set_focus(id);
        found.extend(rings(root));
    }
    found
}

/// The checks of touch and of keys look at the ring, too: `verify-focus`, on
/// every part of the component, after every kind of pointer. It finds a ring
/// that is there after a press, and one that is not after a key.
#[test]
fn verify_focus() {
    for device in DEVICES {
        for alone in [Alone::Keyboard, Alone::Touch, Alone::Remote] {
            let (found, _) = look(everything, alone, device, |_| {});
            assert_eq!(found, [], "{alone:?} on {device:?}");
        }
        for kind in [
            PointerKind::Mouse,
            PointerKind::Trackpad,
            PointerKind::Pen,
            PointerKind::Touch,
        ] {
            let (_, mut root) = look(everything, Alone::Touch, device, |_| {});
            let found = rings_after(&mut root, kind);
            assert_eq!(found, [], "{kind:?} on {device:?}");
        }
    }
    // Planted: one ring, where a key has been. It is found.
    let (_, mut root) = look(everything, Alone::Touch, DEVICES[2], |_| {});
    let first = |id| root.tree().get(id)?.children().first().copied();
    let first = root
        .element()
        .and_then(first)
        .and_then(first)
        .expect("a button");
    assert!(root.set_focus(first));
    let tab = InputEvent::Key(KeyEvent::down(Key::Tab));
    let _ = root.input(&tab, NOW);
    assert_eq!(rings(&root).len(), 1, "a ring is found where there is one");
}
