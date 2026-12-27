//! What has the focus and when it shows (F-09): `verify-focus`, and plan
//! Review-focus 2.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "tests fail loudly"
)]

use std::collections::BTreeSet;

use prismata_core::preferences::Preferences;
use prismata_ui::act::{focusable, on_key, on_press, walk};
use prismata_ui::basic::{column, keyed, mark, row, text};
use prismata_ui::fit::by_room;
use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
use prismata_ui::layer::{Along, Float, Place, Side, Why, floating};
use prismata_ui::layout::{Arrange, Direction};
use prismata_ui::list::list;
use prismata_ui::{
    AnyView, Change, ElementId, EventOutcome, Guard, InputEvent, Key, KeyEvent, Measure, Modality,
    OnPanic, Room, Root, Space, Theme, View, Viewport, Walk, Words,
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
const PHONE: Viewport = Viewport {
    width: 360.0,
    height: Some(600.0),
};

#[derive(Debug, Default)]
struct State {
    pressed: Vec<u64>,
    keys: Vec<Key>,
    open: bool,
    closed: Vec<Why>,
    chosen: u64,
    disabled: BTreeSet<u64>,
    gone: BTreeSet<u64>,
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn show(describe: fn(&mut State) -> AnyView<State>) -> Screen {
    let mut root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
    draw(&mut root, &WINDOW);
    root
}

/// Lays out until nothing asks for more, as a host does frame by frame.
fn draw(root: &mut Screen, window: &Viewport) {
    let mut frames = 0;
    root.lay_out(window, &Type);
    root.take_changes();
    while root.needs_frame() {
        root.lay_out(window, &Type);
        root.take_changes();
        frames += 1;
        assert!(frames < 20, "it never comes to rest");
    }
}

/// A thing to press, 48 square, called `name`.
fn item(s: &State, name: u64) -> AnyView<State> {
    on_press(mark(48.0), move |s: &mut State| s.pressed.push(name))
        .disabled(s.disabled.contains(&name))
        .named(name)
        .any()
}

fn name(root: &Screen, id: ElementId) -> Option<u64> {
    root.tree().get(id)?.stop()?.name
}

/// What has the focus, by its name.
fn at(root: &Screen) -> Option<u64> {
    name(root, root.focus()?)
}

fn ring(root: &Screen) -> bool {
    root.focus().is_some_and(|f| root.interaction(f).ring)
}

fn find(root: &Screen, wanted: u64) -> ElementId {
    let tree = root.tree();
    let floating = tree
        .layers()
        .iter()
        .filter_map(prismata_ui::layer::Layer::element);
    let mut waiting: Vec<_> = root.element().into_iter().chain(floating).collect();
    while let Some(id) = waiting.pop() {
        if name(root, id) == Some(wanted) {
            return id;
        }
        waiting.extend(tree.get(id).expect("it lives").children());
    }
    panic!("nothing is called {wanted}");
}

fn key(root: &mut Screen, key: Key) -> EventOutcome {
    let down = KeyEvent::down(key);
    let first = root.input(&InputEvent::Key(down), NOW);
    let _ = root.input(&InputEvent::Key(down.up()), NOW);
    first
}

fn back_tab(root: &mut Screen) -> EventOutcome {
    root.input(
        &InputEvent::Key(KeyEvent::down(Key::Tab).with(Modifiers::SHIFT)),
        NOW,
    )
}

fn remote(root: &mut Screen, key: Key) -> EventOutcome {
    let down = KeyEvent::down(key).on_remote();
    let first = root.input(&InputEvent::Key(down), NOW);
    let last = root.input(&InputEvent::Key(down.up()), NOW);
    if first == EventOutcome::Handled {
        first
    } else {
        last
    }
}

fn point(root: &mut Screen, kind: PointerKind, phase: Phase, (x, y): (f64, f64)) -> EventOutcome {
    root.input(
        &InputEvent::Pointer(PointerEvent {
            id: 1,
            kind,
            phase,
            x,
            y,
            pressure: None,
            with: Modifiers::NONE,
        }),
        NOW,
    )
}

fn middle(root: &Screen, wanted: u64) -> (f64, f64) {
    let f = root.tree().in_window(find(root, wanted));
    (f.x + f.width / 2.0, f.y + f.height / 2.0)
}

fn press(root: &mut Screen, kind: PointerKind, wanted: u64) {
    let to = middle(root, wanted);
    let _ = point(root, kind, Phase::Down(Button::Primary), to);
    let _ = point(root, kind, Phase::Up(Button::Primary), to);
}

const MENU: Float = Float {
    place: Place::Beside {
        side: Side::Below,
        along: Along::Start,
        as_wide: false,
    },
    edge: Space::Xs,
    modal: false,
    dismissible: true,
};
const SHEET: Float = Float {
    place: Place::Foot,
    edge: Space::None,
    modal: true,
    dismissible: true,
};

fn close(s: &mut State, why: Why) {
    s.open = false;
    s.closed.push(why);
}

// ---------------------------------------------------------------- the ring

/// A button that opens a dialog, and one after it.
fn opens(s: &State, float: Float) -> AnyView<State> {
    let inside = s.open.then(|| {
        let field = focusable(mark(48.0)).text().named(9).any();
        column((field, item(s, 10), item(s, 11))).any()
    });
    let opener = on_press(mark(48.0), |s: &mut State| s.open = true).named(1);
    column((floating(opener, float, inside, close), item(s, 2))).any()
}

#[test]
fn a_press_shows_no_ring_and_a_key_does() {
    for kind in [
        PointerKind::Mouse,
        PointerKind::Trackpad,
        PointerKind::Pen,
        PointerKind::Touch,
    ] {
        let mut root = show(|s| opens(s, SHEET));
        press(&mut root, kind, 2);
        assert_eq!((at(&root), ring(&root)), (Some(2), false), "{kind:?}");
        // What a press opens takes the focus, and shows no ring (c80r2).
        press(&mut root, kind, 1);
        assert!(root.state().open);
        draw(&mut root, &WINDOW);
        // A finger that opens it does not raise the keyboard.
        let first = if kind == PointerKind::Touch { 10 } else { 9 };
        assert_eq!((at(&root), ring(&root)), (Some(first), false), "{kind:?}");
        // Nor does what the application asks for, after it.
        let to = find(&root, 11);
        assert!(root.set_focus(to));
        assert!(!ring(&root));
        // A key shows where it is.
        let _ = key(&mut root, Key::Tab);
        assert!(ring(&root), "{kind:?}");
    }
}

#[test]
fn what_keys_and_a_remote_open_shows_a_ring() {
    for remote_too in [false, true] {
        let mut root = show(|s| opens(s, SHEET));
        assert!(root.enter(false));
        assert!(ring(&root), "before any input the ring is drawn");
        if remote_too {
            let _ = remote(&mut root, Key::Select);
        } else {
            let _ = key(&mut root, Key::Enter);
        }
        assert_eq!((at(&root), ring(&root)), (Some(9), true));
        let _ = key(&mut root, if remote_too { Key::Back } else { Key::Escape });
        assert_eq!(root.state().closed, [Why::Back]);
        assert_eq!((at(&root), ring(&root)), (Some(1), true));
    }
}

#[test]
fn typing_in_a_field_that_was_clicked_brings_no_ring() {
    let mut root = show(|_| focusable(mark(48.0)).text().named(1).any());
    press(&mut root, PointerKind::Mouse, 1);
    for typed in [Key::Char('a'), Key::Left, Key::Enter, Key::SPACE, Key::Home] {
        assert_eq!(key(&mut root, typed), EventOutcome::Ignored);
        assert!(!ring(&root), "{typed:?}");
        assert_eq!(root.modality(), Some(Modality::Pointer));
    }
}

#[test]
fn the_ring_goes_when_a_pointer_presses_and_both_are_painted() {
    let mut root = show(|s| row((item(s, 1), item(s, 2))).any());
    let _ = key(&mut root, Key::Tab);
    root.take_changes();
    press(&mut root, PointerKind::Mouse, 2);
    let changes = root.take_changes();
    for item in [1, 2] {
        let id = find(&root, item);
        let found = changes.iter().find(|(i, _)| *i == id);
        assert!(found.is_some_and(|(_, c)| c.has(Change::PAINT)), "{item}");
    }
}

// --------------------------------------------------------- Review focus, 2

/// A select: a menu at its trigger where there is room, or a sheet. Where it is
/// a sheet, its rows stand in something else, so nothing but their names is the
/// same. `whole` makes all of it another view.
fn select(s: &State, width: f64, whole: bool) -> AnyView<State> {
    let small = width < 600.0;
    let option = |n: u64| {
        on_press(mark(48.0), move |s: &mut State| {
            s.chosen = n;
            s.open = false;
        })
        .first(s.chosen == n)
        .named(n)
        .any()
    };
    let rows = || (10..15).map(option).collect::<Vec<_>>();
    let trigger = || on_press(mark(48.0), |s: &mut State| s.open = true).named(1);
    let panel = s.open.then(|| {
        if small {
            column((text("Choose"), walk(row(rows()), Walk::ROW))).any()
        } else {
            walk(column(rows()), Walk::COLUMN).any()
        }
    });
    let float = if small { SHEET } else { MENU };
    if whole && small {
        floating(trigger().any(), float, panel, close).any()
    } else {
        floating(trigger(), float, panel, close).any()
    }
}

/// Plan Review-focus 2: the window crosses a size class while a menu is open.
/// It becomes a sheet, or the reverse, and keeps its selection and the focus.
#[test]
fn a_menu_becomes_a_sheet_and_keeps_the_focus() {
    let kept: fn(&mut State) -> AnyView<State> =
        |_| by_room(|s: &State, width| select(s, width, false)).any();
    let whole: fn(&mut State) -> AnyView<State> =
        |_| by_room(|s: &State, width| select(s, width, true)).any();
    for (what, describe) in [("a panel", kept), ("all of it", whole)] {
        for starts in [WINDOW, PHONE] {
            let mut root = show(describe);
            root.update(|s| s.chosen = 12);
            draw(&mut root, &starts);
            let _ = key(&mut root, Key::Tab);
            let _ = key(&mut root, Key::Enter);
            draw(&mut root, &starts);
            assert_eq!(at(&root), Some(12), "the one that is chosen is first");
            let small = starts == PHONE;
            let next = if small { Key::Right } else { Key::Down };
            let _ = key(&mut root, next);
            assert_eq!(at(&root), Some(13));
            for window in [PHONE, WINDOW, PHONE, WINDOW] {
                draw(&mut root, &window);
                assert!(root.state().open, "{what}");
                assert_eq!(root.state().chosen, 12, "{what}");
                assert_eq!((at(&root), ring(&root)), (Some(13), true), "{what}");
                let modal = root.tree().layers()[0].float().modal;
                assert_eq!(modal, window == PHONE, "{what}: it did change");
            }
            // It still works, and gives the focus back to what opened it.
            let _ = key(&mut root, Key::Enter);
            assert_eq!(root.state().chosen, 13, "{what}");
            assert_eq!(at(&root), Some(1), "{what}");
        }
    }
}

// ----------------------------------------------------------------- opening

#[test]
fn a_dialog_keeps_the_focus_and_gives_it_back() {
    let mut root = show(|s| opens(s, SHEET));
    let _ = key(&mut root, Key::Tab);
    let _ = key(&mut root, Key::Enter);
    let mut seen = Vec::new();
    for _ in 0..4 {
        seen.push(at(&root).expect("something"));
        assert_eq!(key(&mut root, Key::Tab), EventOutcome::Handled);
    }
    assert_eq!(seen, [9, 10, 11, 9]);
    let _ = back_tab(&mut root);
    assert_eq!(at(&root), Some(9));
    let _ = back_tab(&mut root);
    assert_eq!(at(&root), Some(11));
    // Beneath it nothing can have the focus.
    let beneath = find(&root, 2);
    assert!(!root.set_focus(beneath));
    let _ = key(&mut root, Key::Escape);
    assert_eq!(at(&root), Some(1));
}

#[test]
fn a_dialog_with_nothing_to_focus_still_gives_it_back() {
    let mut root = show(|s| {
        let opener = on_press(mark(48.0), |s: &mut State| s.open = true).named(1);
        let inside = s.open.then(|| text("Wait"));
        column((floating(opener, SHEET, inside, close), item(s, 2))).any()
    });
    let _ = key(&mut root, Key::Tab);
    let _ = key(&mut root, Key::Enter);
    draw(&mut root, &WINDOW);
    assert_eq!(root.focus(), None);
    assert_eq!(key(&mut root, Key::Tab), EventOutcome::Ignored);
    let _ = key(&mut root, Key::Escape);
    assert_eq!(at(&root), Some(1));
}

/// A dialog that holds nothing but a field does not raise the keyboard after a
/// finger, and lets the person go into it.
#[test]
fn a_finger_goes_into_a_field_by_itself() {
    let mut root = show(|s| {
        let inside = s.open.then(|| focusable(mark(48.0)).text().named(9));
        let opener = on_press(mark(48.0), |s: &mut State| s.open = true).named(1);
        floating(opener, SHEET, inside, close).any()
    });
    press(&mut root, PointerKind::Touch, 1);
    draw(&mut root, &WINDOW);
    assert_eq!(root.focus(), None);
    press(&mut root, PointerKind::Touch, 9);
    assert_eq!(at(&root), Some(9));
    root.update(|s| s.chosen = 1);
    assert_eq!(at(&root), Some(9));
}

#[test]
fn tab_goes_through_what_floats_and_closes_it_behind() {
    let mut root = show(|s| opens(s, MENU));
    let _ = key(&mut root, Key::Tab);
    let _ = key(&mut root, Key::Enter);
    draw(&mut root, &WINDOW);
    // Nothing in it asks for the focus, so it stays where it was.
    assert_eq!(at(&root), Some(1));
    for expected in [9, 10, 11] {
        let _ = key(&mut root, Key::Tab);
        assert_eq!(at(&root), Some(expected));
        assert!(root.state().open);
    }
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(2));
    assert_eq!(root.state().closed, [Why::Left]);
    assert!(root.tree().layers().is_empty());
    // And backward out of it, to what opened it.
    root.update(|s| s.open = true);
    let _ = back_tab(&mut root);
    let _ = back_tab(&mut root);
    let _ = back_tab(&mut root);
    assert_eq!(at(&root), Some(9));
    let _ = back_tab(&mut root);
    assert_eq!(at(&root), Some(1));
    assert!(!root.state().open);
}

// ------------------------------------------------------------------- parts

#[test]
fn a_part_that_is_one_stop_is_gone_through_with_arrows() {
    fn screen(s: &State, how: Walk) -> AnyView<State> {
        let items = (10..14).map(|n| item(s, n)).collect::<Vec<_>>();
        column((item(s, 1), walk(row(items), how), item(s, 2))).any()
    }
    let mut root = show(|s| screen(s, Walk::ROW));
    root.update(|s| {
        s.disabled.insert(12);
    });
    let go = |root: &mut Screen, k: Key| {
        let _ = key(root, k);
        at(root).expect("something")
    };
    assert_eq!(go(&mut root, Key::Tab), 1);
    assert_eq!(go(&mut root, Key::Tab), 10);
    assert_eq!(go(&mut root, Key::Right), 11);
    // Core's `disabledItems`: a disabled item is come to, and does nothing.
    assert_eq!(go(&mut root, Key::Right), 12);
    let _ = key(&mut root, Key::Enter);
    let _ = key(&mut root, Key::SPACE);
    assert_eq!(root.state().pressed, [0; 0]);
    assert_eq!(go(&mut root, Key::Right), 13);
    assert_eq!(go(&mut root, Key::Right), 13);
    assert_eq!(go(&mut root, Key::Tab), 2);
    // It is come back to where it was left.
    let _ = back_tab(&mut root);
    assert_eq!(at(&root), Some(13));
    assert_eq!(go(&mut root, Key::Home), 10);
    assert_eq!(go(&mut root, Key::End), 13);
    // In a language read from the right, Left goes on.
    let theme = Theme::new(Preferences::defaults()).right_to_left(true);
    root.set_theme(theme);
    draw(&mut root, &WINDOW);
    assert_eq!(go(&mut root, Key::Home), 10);
    assert_eq!(go(&mut root, Key::Left), 11);
    assert_eq!(go(&mut root, Key::Right), 10);

    let mut root = show(|s| screen(s, Walk::ROW.around().chooses()));
    assert_eq!(go(&mut root, Key::Tab), 1);
    assert_eq!(go(&mut root, Key::Tab), 10);
    assert_eq!(go(&mut root, Key::Left), 13);
    assert_eq!(go(&mut root, Key::Right), 10);
    assert_eq!(
        root.state().pressed,
        [13, 10],
        "it chooses what it comes to"
    );
}

#[test]
fn a_view_hears_a_key_before_it_does_what_it_does() {
    let mut root = show(|s| {
        let items = (10..13).map(|n| item(s, n)).collect::<Vec<_>>();
        on_key(walk(row(items), Walk::ROW), |s: &mut State, k| {
            s.keys.push(k.key);
            if k.key == Key::Right {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            }
        })
        .any()
    });
    let _ = key(&mut root, Key::Tab);
    let _ = key(&mut root, Key::Right);
    assert_eq!(at(&root), Some(10));
    let _ = key(&mut root, Key::End);
    assert_eq!(at(&root), Some(12));
    assert_eq!(root.state().keys, [Key::Right, Key::End]);
}

#[test]
fn a_long_list_is_gone_through_to_rows_that_are_not_there() {
    fn screen(s: &State) -> AnyView<State> {
        let rows = list(100_000, 48.0, |s: &State, i| {
            // Every third is a heading, which the focus passes by.
            if i % 3 == 0 {
                mark(48.0).any()
            } else {
                item(s, i as u64)
            }
        });
        column((walk(rows, Walk::COLUMN), item(s, 200_000))).any()
    }
    let mut root = show(|s| screen(s));
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(1));
    let mut go = |k: Key| {
        let _ = key(&mut root, k);
        draw(&mut root, &WINDOW);
        let id = root.focus().expect("something");
        let f = root.tree().in_window(id);
        assert!(
            f.y >= -0.01 && f.y + f.height <= 600.01,
            "it is seen: {f:?}"
        );
        assert!(root.tree().len() < 200, "few are there");
        at(&root)
    };
    assert_eq!(go(Key::End), Some(99_998));
    assert_eq!(go(Key::Up), Some(99_997));
    assert_eq!(go(Key::Up), Some(99_995));
    assert_eq!(go(Key::Home), Some(1));
    for i in 0..200_u64 {
        let expected = i / 2 * 3 + i % 2 + 1;
        assert_eq!(at(&root), Some(expected));
        let _ = key(&mut root, Key::Down);
        draw(&mut root, &WINDOW);
        let f = root.tree().in_window(root.focus().expect("something"));
        assert!(f.y >= -0.01 && f.y + f.height <= 600.01, "{f:?} is seen");
    }
    // Scrolled far away it keeps the focus, and goes on from there.
    let was = at(&root);
    let rows = {
        let item = root.focus().expect("something");
        root.tree()
            .get(item)
            .and_then(prismata_ui::Element::parent)
            .expect("a list")
    };
    root.scroll(rows, 1.0e6);
    draw(&mut root, &WINDOW);
    assert_eq!(at(&root), was);
    let _ = key(&mut root, Key::Down);
    draw(&mut root, &WINDOW);
    assert_eq!(at(&root), was.map(|w| w + 1));
    // It gives the row up when the focus goes.
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(200_000));
    root.scroll(rows, 1.0e6);
    draw(&mut root, &WINDOW);
    let there = root.tree().get(rows).expect("a list").children().to_vec();
    assert!(there.iter().all(|r| name(&root, *r) != was.map(|w| w + 1)));
}

#[test]
fn where_what_had_the_focus_goes_what_is_next_to_it_has_it() {
    fn screen(s: &State) -> AnyView<State> {
        let rows = (10..15).filter(|n| !s.gone.contains(n));
        let rows = keyed(rows.map(|n| (n, on_press(mark(48.0), |_: &mut State| {}).any())));
        column((item(s, 1), rows, item(s, 2))).any()
    }
    // By the key of its view: these have no names.
    let row = |root: &Screen| {
        let path = root.tree().get(root.focus()?)?.path().to_vec();
        path.last().map(|v| v.0)
    };
    let mut root = show(|s| screen(s));
    for _ in 0..4 {
        let _ = key(&mut root, Key::Tab);
    }
    assert_eq!(row(&root), Some(12));
    for (gone, then) in [(11, 12), (12, 13), (13, 14), (14, 10)] {
        root.update(|s| {
            s.gone.insert(gone);
        });
        assert_eq!(row(&root), Some(then), "{gone} went");
    }
    // Someone who points does not find it on something they did not press.
    let last = root.focus().expect("something");
    let f = root.tree().in_window(last);
    let on = (f.x + 5.0, f.y + 5.0);
    draw(&mut root, &WINDOW);
    let _ = point(
        &mut root,
        PointerKind::Mouse,
        Phase::Down(Button::Primary),
        on,
    );
    let _ = point(
        &mut root,
        PointerKind::Mouse,
        Phase::Up(Button::Primary),
        on,
    );
    assert_eq!(row(&root), Some(10));
    root.update(|s| {
        s.gone.insert(10);
    });
    assert_eq!(root.focus(), None);
}

/// A view of another kind in the same place has other elements and no name.
#[test]
fn a_view_that_is_replaced_keeps_the_focus() {
    let mut root = show(|s| {
        let one = on_press(mark(48.0), |_: &mut State| {});
        let one = if s.open {
            on_press(one, |_: &mut State| {}).any()
        } else {
            one.any()
        };
        column((text("words"), one, item(s, 2))).any()
    });
    let _ = key(&mut root, Key::Tab);
    let was = root.focus().expect("something");
    root.update(|s| s.open = true);
    let now = root.focus().expect("something");
    assert_ne!(now, was);
    assert_eq!(at(&root), None, "it is not the one beside it");
    // For someone who points, too.
    draw(&mut root, &WINDOW);
    let f = root.tree().in_window(now);
    let on = (f.x + 5.0, f.y + 5.0);
    let _ = point(
        &mut root,
        PointerKind::Mouse,
        Phase::Down(Button::Primary),
        on,
    );
    root.update(|s| s.open = false);
    assert!(root.focus().is_some_and(|f| f != now));
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(2));
}

#[test]
fn tab_passes_what_is_disabled_and_goes_on_from_inside_a_part() {
    let mut root = show(|s| {
        let choice = |n| {
            on_press(mark(48.0), |_: &mut State| {})
                .first(n == 11)
                .named(n)
                .any()
        };
        let part = walk(row((10..13).map(choice).collect::<Vec<_>>()), Walk::ROW);
        column((item(s, 1), item(s, 2), part, item(s, 3))).any()
    });
    root.update(|s| {
        s.disabled.insert(2);
    });
    let _ = key(&mut root, Key::Tab);
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(11), "the one that is chosen is first");
    let _ = key(&mut root, Key::Right);
    assert_eq!(at(&root), Some(12));
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(3), "from where it was, not from the first");
    // What is disabled while it has the focus keeps it, and Tab goes on.
    let _ = back_tab(&mut root);
    let _ = back_tab(&mut root);
    root.update(|s| {
        s.disabled.insert(1);
    });
    assert_eq!(at(&root), Some(1));
    let _ = key(&mut root, Key::Tab);
    assert_eq!(at(&root), Some(11));
}

#[test]
fn what_an_item_holds_is_not_another_item() {
    let mut root = show(|s| {
        let card = |n: u64| {
            on_press(row((text("card"), item(s, n + 1))), |_: &mut State| {})
                .named(n)
                .any()
        };
        walk(column((card(10), card(20), card(30))), Walk::COLUMN).any()
    });
    let mut go = |k: Key| {
        let _ = key(&mut root, k);
        at(&root).expect("something")
    };
    assert_eq!(go(Key::Tab), 10);
    assert_eq!(go(Key::Down), 20);
    assert_eq!(go(Key::Right), 21, "it is gone into");
    assert_eq!(go(Key::Down), 30, "and on from there");
    assert_eq!(go(Key::Up), 20);
    assert_eq!(go(Key::Right), 21);
    assert_eq!(go(Key::Left), 20);
}

/// A toolbar is one stop. It holds a field, whose keys are its own, and a
/// button with something open beside it.
#[test]
fn a_toolbar_with_a_field_and_a_menu() {
    let mut root = show(|s| {
        let field = focusable(mark(48.0)).text().named(11);
        let inside = s.open.then(|| row((item(s, 20), item(s, 21))));
        let opener = floating(item(s, 12), MENU, inside, close);
        let bar = walk(row((item(s, 10), field, opener, item(s, 13))), Walk::ROW);
        column((bar, item(s, 2))).any()
    });
    let mut go = |k: Key| {
        let _ = key(&mut root, k);
        at(&root).expect("something")
    };
    assert_eq!(go(Key::Tab), 10);
    assert_eq!(go(Key::Right), 11);
    assert_eq!(go(Key::Right), 11, "the caret goes, and not the focus");
    assert_eq!(go(Key::Home), 11);
    assert_eq!(go(Key::Tab), 2);
    let to = find(&root, 12);
    assert!(root.set_focus(to));
    root.update(|s| s.open = true);
    draw(&mut root, &WINDOW);
    let mut seen = Vec::new();
    for _ in 0..3 {
        let _ = key(&mut root, Key::Tab);
        seen.push(at(&root).expect("something"));
    }
    assert_eq!(seen, [20, 21, 2], "what floats is not the bar's");
}

// ------------------------------------------------------------------ a remote

#[test]
fn a_remote_goes_to_the_nearest_and_back_to_where_a_shelf_was_left() {
    fn screen(s: &State) -> AnyView<State> {
        let shelf = |from: u64| {
            let items = (from..from + 5).map(|n| item(s, n)).collect::<Vec<_>>();
            walk(row(items), Walk::EACH)
        };
        column((shelf(10), shelf(20), shelf(30))).any()
    }
    let mut root = show(|s| screen(s));
    let mut go = |k: Key| {
        let _ = remote(&mut root, k);
        at(&root).expect("something")
    };
    assert_eq!(
        go(Key::Down),
        10,
        "someone with a remote has to be somewhere"
    );
    assert_eq!(go(Key::Right), 11);
    assert_eq!(go(Key::Right), 12);
    assert_eq!(go(Key::Down), 22, "the nearest, the first time");
    assert_eq!(go(Key::Left), 21);
    assert_eq!(go(Key::Up), 12, "and then where it was left");
    assert_eq!(go(Key::Down), 21);
    assert_eq!(go(Key::Up), 12);
    assert_eq!(go(Key::Up), 12, "there is nothing that way");
    let _ = remote(&mut root, Key::Select);
    assert_eq!(root.state().pressed, [12]);
    assert_eq!(remote(&mut root, Key::Back), EventOutcome::Ignored);
}

#[test]
fn a_remote_goes_into_a_card_and_out_of_it() {
    fn card(s: &State, n: u64) -> AnyView<State> {
        let inside = row((text("card"), item(s, n + 1), item(s, n + 2)));
        on_press(inside, move |s: &mut State| s.pressed.push(n))
            .named(n)
            .any()
    }
    for turned in [false, true] {
        let mut root = show(|s| column((card(s, 10), card(s, 20))).any());
        root.set_theme(Theme::default().right_to_left(turned));
        draw(&mut root, &WINDOW);
        let (on, back) = if turned {
            (Key::Left, Key::Right)
        } else {
            (Key::Right, Key::Left)
        };
        let mut go = |k: Key| {
            let _ = remote(&mut root, k);
            at(&root).expect("something")
        };
        assert_eq!(go(on), 10);
        assert_eq!(go(Key::Down), 20);
        assert_eq!(go(on), 21);
        assert_eq!(go(on), 22);
        assert_eq!(go(back), 21);
        assert_eq!(go(back), 20);
        assert_eq!(go(Key::Up), 10);
        assert_eq!(go(on), 11);
        assert_eq!(go(Key::Down), 20, "to the card, not into it");
    }
}

/// A menu that is not modal, and asks for nothing: a remote has no other way
/// into it than that it has the focus when it opens.
#[test]
fn a_remote_goes_into_what_it_opens_and_out_again() {
    let mut root = show(|s| opens(s, MENU));
    let _ = remote(&mut root, Key::Down);
    assert_eq!(at(&root), Some(1));
    let _ = remote(&mut root, Key::Select);
    draw(&mut root, &WINDOW);
    assert_eq!(at(&root), Some(9));
    let mut go = |k: Key| {
        let _ = remote(&mut root, k);
        draw(&mut root, &WINDOW);
        (at(&root).expect("something"), root.state().open)
    };
    assert_eq!(go(Key::Down), (10, true));
    assert_eq!(go(Key::Up), (9, true));
    assert_eq!(go(Key::Up), (1, false), "out of it, and it is closed");
    assert_eq!(go(Key::Select), (9, true));
    assert_eq!(go(Key::Back), (1, false));
    // Opened by the program, it is still in the way of what is beneath it.
    root.update(|s| s.open = true);
    draw(&mut root, &WINDOW);
    let trigger = find(&root, 1);
    assert!(root.set_focus(trigger));
    let _ = remote(&mut root, Key::Down);
    assert_eq!(at(&root), Some(9));
}

// ------------------------------------------------------------ over all screens

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides as u64).expect("a side")
    }
}

/// What a random screen is made of.
#[derive(Debug, Clone)]
enum Plan {
    Item(u64),
    Words,
    Group(bool, Option<Walk>, Vec<(u64, Plan)>),
}

fn plan(dice: &mut Dice, deep: usize, next: &mut u64) -> Plan {
    *next += 1;
    if deep == 0 || dice.roll(3) == 0 {
        return if dice.roll(5) == 0 {
            Plan::Words
        } else {
            Plan::Item(*next)
        };
    }
    let how = match dice.roll(8) {
        0 => Some(Walk::EACH),
        1 => Some(Walk::ROW),
        2 => Some(Walk::COLUMN),
        3 => Some(Walk::GRID),
        4 => Some(Walk::ROW.around()),
        _ => None,
    };
    let across = match how.map(|w| w.way) {
        Some(prismata_ui::focus::Way::Row) => true,
        Some(prismata_ui::focus::Way::Column) => false,
        _ => dice.roll(2) == 0,
    };
    let some = 1 + dice.roll(4);
    let inside = (0..some)
        .map(|_| {
            *next += 1;
            (*next, plan(dice, deep - 1, next))
        })
        .collect();
    Plan::Group(across, how, inside)
}

fn view(s: &State, plan: &Plan) -> AnyView<State> {
    match plan {
        Plan::Item(n) => item(s, *n),
        Plan::Words => text("words").any(),
        Plan::Group(across, how, inside) => {
            let here = inside.iter().filter(|(k, _)| !s.gone.contains(k));
            let here = keyed(here.map(|(k, p)| (*k, view(s, p))));
            let mut arrange = Arrange::default();
            if *across {
                arrange.direction = Direction::Row;
            }
            let here = here.arrange(arrange);
            match how {
                Some(how) => walk(here, *how).any(),
                None => here.any(),
            }
        }
    }
}

type Describe = Box<dyn FnMut(&mut State) -> AnyView<State>>;
type Any = Root<State, AnyView<State>, Describe>;

fn random(seed: u64) -> (Any, Vec<u64>, Vec<u64>) {
    fn names(plan: &Plan, items: &mut Vec<u64>, keys: &mut Vec<u64>) {
        match plan {
            Plan::Item(n) => items.push(*n),
            Plan::Words => {}
            Plan::Group(_, _, inside) => {
                for (k, p) in inside {
                    keys.push(*k);
                    names(p, items, keys);
                }
            }
        }
    }
    let mut dice = Dice(seed);
    let made = plan(&mut dice, 4, &mut 0);
    let (mut items, mut keys) = (Vec::new(), Vec::new());
    names(&made, &mut items, &mut keys);
    let describe: Describe = Box::new(move |s| view(s, &made));
    let mut root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    (root, items, keys)
}

fn send(root: &mut Any, k: KeyEvent) -> EventOutcome {
    root.input(&InputEvent::Key(k), NOW)
}

fn called(root: &Any) -> Option<u64> {
    root.tree().get(root.focus()?)?.stop()?.name
}

/// Tries `one` with every seed, a few at a time. `PRISMATA_SEEDS` asks for more
/// of them than each run has.
fn over_all_screens(one: fn(u64)) {
    let more = std::env::var("PRISMATA_SEEDS").ok();
    let seeds = more.and_then(|n| n.parse().ok()).unwrap_or(3_500_u64);
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get() / 2 + 1);
    std::thread::scope(|scope| {
        for first in 0..threads {
            scope.spawn(move || (first as u64..seeds).step_by(threads).for_each(one));
        }
    });
}

/// Everything there is can be come to by keys alone, and by a remote alone, and
/// pressed; and Tab backward is Tab forward, the other way.
#[test]
fn every_screen_is_reached_by_keys_alone_and_by_a_remote_alone() {
    over_all_screens(|seed| {
        let (mut root, items, _) = random(seed);
        let mut dice = Dice(seed ^ 0xF0C5);
        for item in &items {
            if dice.roll(6) == 0 {
                root.update(|s| {
                    s.disabled.insert(*item);
                });
            }
        }
        root.lay_out(&WINDOW, &Type);
        let disabled = root.state().disabled.clone();
        // Tab, and the arrows from each stop.
        let mut seen = BTreeSet::new();
        let mut forward = Vec::new();
        let arrows = [Key::Up, Key::Down, Key::Left, Key::Right];
        while send(&mut root, KeyEvent::down(Key::Tab)) == EventOutcome::Handled {
            let here = root.focus().expect("a stop");
            forward.push(here);
            assert!(forward.len() <= items.len(), "{seed}: Tab goes round");
            let mut waiting = vec![here];
            while let Some(from) = waiting.pop() {
                for arrow in arrows {
                    assert!(root.set_focus(from));
                    let _ = send(&mut root, KeyEvent::down(arrow));
                    let to = root.focus().expect("the focus is not lost");
                    let name = root.tree().get(to).and_then(|e| e.stop()?.name);
                    if seen.insert(name.expect("an item")) {
                        waiting.push(to);
                    }
                }
            }
            assert!(root.set_focus(here));
        }
        let usable: BTreeSet<_> = items.iter().copied().collect();
        let usable: BTreeSet<_> = usable.difference(&disabled).copied().collect();
        assert!(seen.is_superset(&usable), "{seed}: {seen:?} of {usable:?}");

        // A remote, from anywhere it has been.
        let mut root = {
            let (mut root, ..) = random(seed);
            root.update(|s| s.disabled = disabled.clone());
            root.lay_out(&WINDOW, &Type);
            root
        };
        let _ = send(&mut root, KeyEvent::down(Key::Down).on_remote());
        let Some(start) = root.focus() else {
            assert!(usable.is_empty(), "{seed}");
            return;
        };
        let mut seen = BTreeSet::from([called(&root).expect("an item")]);
        let mut waiting = vec![start];
        while let Some(from) = waiting.pop() {
            for arrow in arrows {
                assert!(root.set_focus(from));
                let _ = send(&mut root, KeyEvent::down(arrow).on_remote());
                let to = root.focus().expect("the focus is not lost");
                if seen.insert(called(&root).expect("an item")) {
                    waiting.push(to);
                }
            }
        }
        assert!(
            seen.is_superset(&usable),
            "{seed}: a remote cannot reach {:?}",
            usable.difference(&seen).collect::<Vec<_>>()
        );
    });
}

/// Whatever comes and goes, someone with keys is somewhere while there is
/// anywhere to be, and is where they were while that is there.
#[test]
fn the_focus_is_never_lost_to_someone_with_keys() {
    over_all_screens(|seed| {
        let (mut root, _, keys) = random(seed);
        let mut dice = Dice(seed ^ 0x105E);
        let _ = send(&mut root, KeyEvent::down(Key::Tab));
        for turn in 0..12 {
            let was = called(&root);
            root.update(|s| {
                for _ in 0..3 {
                    let key = keys.get(dice.roll(keys.len().max(1)));
                    if let Some(key) = key.filter(|key| !s.gone.remove(key)) {
                        s.gone.insert(*key);
                    }
                }
            });
            root.lay_out(&WINDOW, &Type);
            let tree = root.tree();
            let mut waiting: Vec<_> = root.element().into_iter().collect();
            let mut there = BTreeSet::new();
            while let Some(id) = waiting.pop() {
                let element = tree.get(id).expect("it lives");
                there.extend(element.stop().and_then(|s| s.name));
                waiting.extend(element.children());
            }
            let now = called(&root);
            let told = format!("{seed}, turn {turn}: {was:?} to {now:?} of {there:?}");
            if was.is_some_and(|w| there.contains(&w)) {
                assert_eq!(now, was, "{told}");
            } else if was.is_some() {
                assert_eq!(now.is_some(), !there.is_empty(), "{told}");
            }
            if now.is_none() {
                let _ = send(&mut root, KeyEvent::down(Key::Tab));
            }
        }
    });
}
