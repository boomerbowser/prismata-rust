//! What floats over the screen (F-08): where it stands, what closes it, and
//! what it keeps from being reached.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    reason = "tests fail loudly, on exact values"
)]

use std::fmt::Write as _;

use prismata_core::preferences::{Density, Mode};
use prismata_ui::audit::audit;
use prismata_ui::basic::{column, mark, on_press, row, text};
use prismata_ui::layer::{Along, Float, Layer, Place, Side, Why, floating};
use prismata_ui::layout::{Align, Frame, Surface};
use prismata_ui::theme::{reads, themed};
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Change, ElementId, EventOutcome, Guard, Local, Measure, OnPanic, Reading, Room, Root,
    Theme, View, ViewEvent, Viewport, Words,
};

/// Every letter is 10 wide and every line 20 tall, and nothing wraps.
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

/// Core's floor between things side by side, in the comfortable density.
const GAP: f64 = 16.0;
/// And between what floats and the window's edge.
const EDGE: f64 = 16.0;

const WINDOW: Viewport = Viewport {
    width: 800.0,
    height: Some(600.0),
};

fn beside(side: Side, along: Along) -> Place {
    Place::Beside {
        side,
        along,
        as_wide: false,
    }
}

fn menu(place: Place) -> Float {
    Float {
        place,
        modal: false,
        dismissible: true,
    }
}

fn dialog(dismissible: bool) -> Float {
    Float {
        place: Place::Center,
        modal: true,
        dismissible,
    }
}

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

fn guard() -> Guard {
    Guard::new(OnPanic::Propagate)
}

fn right(f: Frame) -> f64 {
    f.x + f.width
}

fn foot(f: Frame) -> f64 {
    f.y + f.height
}

/// A trigger of `wide` with its corner at `x`, `y`, and a square panel open.
fn at(x: f64, y: f64, wide: f64, panel: f64, float: Float, theme: Theme) -> (Frame, Frame) {
    // Room before the trigger that no floor and no step of spacing is in.
    let describe = move |(): &mut ()| {
        let trigger = floating(mark(wide), float, Some(mark(panel)), |(): &mut (), _| {});
        let across = row((column(()).width(Some(x), Some(x)), trigger)).align(Align::Start);
        column((column(()).height(y), across))
    };
    let mut root = Root::with_theme((), describe, guard(), theme);
    root.lay_out(&WINDOW, &Type);
    let layer = &root.tree().layers()[0];
    let get = |id: Option<ElementId>| root.tree().in_window(id.expect("it is there"));
    (get(layer.trigger()), get(layer.element()))
}

#[test]
fn a_part_stands_beside_its_trigger_and_inside_the_window() {
    let sides = [Side::Below, Side::Above, Side::Before, Side::After];
    let (mut flipped, mut kept) = (0, 0);
    for seed in 0..6000 {
        let mut dice = Dice(seed);
        let (side, along) = (
            sides[dice.roll(4)],
            [Along::Start, Along::Center, Along::End][dice.roll(3)],
        );
        let wide = 24.0 + dice.roll(80) as f64;
        let panel = 20.0 + dice.roll(400) as f64;
        let (x, y) = (dice.roll(696) as f64, dice.roll(496) as f64);
        let turned = dice.roll(2) == 0;
        let theme = Theme::default().right_to_left(turned);
        let (t, p) = at(x, y, wide, panel, menu(beside(side, along)), theme);
        let told = format!("seed {seed}: {side:?} {along:?} {turned}: {t:?} {p:?}");
        let (gap, edge) = (GAP, EDGE);
        let after = side == Side::Below || side == if turned { Side::Before } else { Side::After };
        let across = matches!(side, Side::Before | Side::After);
        let (before_room, after_room) = if across {
            (t.x - gap - edge, 800.0 - edge - gap - right(t))
        } else {
            (t.y - gap - edge, 600.0 - edge - gap - foot(t))
        };
        let (wanted, other) = if after {
            (after_room, before_room)
        } else {
            (before_room, after_room)
        };
        if panel > wanted.max(other) {
            continue;
        }
        assert!(p.x >= edge && p.y >= edge, "{told}");
        assert!(
            right(p) <= 800.0 - edge && foot(p) <= 600.0 - edge,
            "{told}"
        );
        let goes_after = after == (panel <= wanted);
        kept += usize::from(goes_after == after);
        flipped += usize::from(goes_after != after);
        let (from, to) = if across {
            (p.x - right(t), t.x - right(p))
        } else {
            (p.y - foot(t), t.y - foot(p))
        };
        assert_eq!(if goes_after { from } else { to }, gap, "{told}");
        // Along the side it shares an edge, unless the window's is nearer.
        let (own, theirs, room) = if across {
            ((p.y, foot(p)), (t.y, foot(t)), 600.0)
        } else {
            ((p.x, right(p)), (t.x, right(t)), 800.0)
        };
        let starts = (along == Along::Start) == (across || !turned);
        let shares = match along {
            Along::Center => (own.0 + own.1 - theirs.0 - theirs.1).abs() < 0.01,
            _ if starts => own.0 == theirs.0,
            _ => own.1 == theirs.1,
        };
        let moved = own.0 == edge || (own.1 - (room - edge)).abs() < 0.01;
        assert!(shares || moved, "{told}");
    }
    assert!(kept > 1000 && flipped > 300, "{kept} {flipped}");
}

#[test]
fn a_dialog_is_centred_and_a_sheet_is_along_the_foot() {
    let theme = Theme::default;
    let (_, p) = at(10.0, 10.0, 24.0, 200.0, dialog(true), theme());
    assert_eq!((p.x, p.y), (300.0, 200.0));
    let describe = |(): &mut ()| {
        let sheet = Float {
            place: Place::Foot,
            ..dialog(true)
        };
        floating(
            text("a"),
            sheet,
            Some(column((text("b"),))),
            |(): &mut (), _| {},
        )
    };
    let mut root = Root::new((), describe, guard());
    root.lay_out(&WINDOW, &Type);
    let sheet = root.tree().layers()[0].element().expect("it is there");
    // It is attached to the foot and to both sides.
    let expected = Frame {
        x: 0.0,
        y: 600.0 - 20.0,
        width: 800.0,
        height: 20.0,
    };
    assert_eq!(root.tree().in_window(sheet), expected);
}

#[test]
fn a_menu_is_as_wide_as_its_trigger_and_no_taller_than_its_side() {
    let place = Place::Beside {
        side: Side::Below,
        along: Along::Start,
        as_wide: true,
    };
    let describe = move |rows: &mut usize| {
        let list = column((0..*rows).map(|_| text("row")).collect::<Vec<_>>());
        let trigger = column((text("a"),)).width(Some(300.0), Some(300.0));
        let menu = floating(trigger, menu(place), Some(list), |_: &mut usize, _| {});
        column((column(()).height(100.0), menu)).align(Align::Start)
    };
    let mut root = Root::new(3, describe, guard());
    let mut open = |rows| {
        root.update(|r| *r = rows);
        root.lay_out(&WINDOW, &Type);
        root.tree()
            .in_window(root.tree().layers()[0].element().expect("it is there"))
    };
    let few = open(3);
    assert_eq!(
        (few.x, few.y, few.width, few.height),
        (EDGE, 120.0 + GAP, 300.0, 60.0)
    );
    // It stops at the window's edge, and never covers what opened it.
    let many = open(200);
    assert_eq!((many.y, foot(many)), (120.0 + GAP, 600.0 - EDGE));
}

/// The window can change while a part is open, as when a phone is turned.
#[test]
fn an_open_part_follows_the_window() {
    let describe = |(): &mut ()| {
        let sheet = Float {
            place: Place::Foot,
            ..dialog(true)
        };
        let panel = column((row((mark(24.0), column(()).grow())),));
        floating(text("a"), sheet, Some(panel), |(): &mut (), _| {})
    };
    let mut root = Root::new((), describe, guard());
    for (width, height) in [(800.0, 600.0), (600.0, 800.0), (320.0, 500.0)] {
        let window = Viewport {
            width,
            height: Some(height),
        };
        root.lay_out(&window, &Type);
        let sheet = root.tree().layers()[0].element().expect("it is there");
        let across = root.tree().get(sheet).expect("it lives").children()[0];
        let (sheet, across) = (root.tree().in_window(sheet), root.tree().in_window(across));
        assert_eq!((sheet.width, foot(sheet)), (width, height));
        assert_eq!(across.width, sheet.width);
    }
}

/// A trigger that fills the window leaves no side for its menu, which then
/// covers it instead of being nowhere.
#[test]
fn a_menu_with_no_side_to_stand_on_covers_its_trigger() {
    let float = menu(beside(Side::Below, Along::Start));
    let (t, p) = at(0.0, 0.0, 590.0, 100.0, float, Theme::default());
    assert_eq!((t.height, p.height), (590.0, 100.0));
    assert_eq!(foot(p), 600.0 - EDGE);
}

// ------------------------------------------------------------------ closing

/// A menu, and a menu in that, over a page; and a dialog.
#[derive(Debug, Clone, Default, PartialEq)]
struct State {
    menu: bool,
    submenu: bool,
    dialog: Option<bool>,
    down: f64,
    pressed: Vec<&'static str>,
    heard: Vec<(&'static str, Why)>,
}

fn button(name: &'static str) -> AnyView<State> {
    let wide = column((text(name),)).width(Some(100.0), Some(100.0));
    on_press(wide, move |s: &mut State| s.pressed.push(name)).any()
}

fn page(s: &State) -> AnyView<State> {
    let inner = floating(
        button("more"),
        menu(beside(Side::After, Along::Start)),
        s.submenu.then(|| button("deep")),
        |s: &mut State, why| {
            s.submenu = false;
            s.heard.push(("submenu", why));
        },
    );
    let outer = floating(
        button("open"),
        menu(beside(Side::Below, Along::Start)),
        s.menu.then(|| column((button("first"), inner))),
        |s: &mut State, why| {
            (s.menu, s.submenu) = (false, false);
            s.heard.push(("menu", why));
        },
    );
    let ask = floating(
        button("ask"),
        dialog(s.dialog == Some(true)),
        s.dialog.map(|_| button("yes")),
        |s: &mut State, why| {
            s.dialog = None;
            s.heard.push(("dialog", why));
        },
    );
    column((column(()).height(s.down), outer, ask))
        .align(Align::Start)
        .any()
}

type Page = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn show(state: State) -> Page {
    let mut root: Page = Root::new(state, |s| page(s), guard());
    root.lay_out(&WINDOW, &Type);
    root
}

fn find(root: &Page, name: &str) -> ElementId {
    let tree = root.tree();
    let floating = tree.layers().iter().filter_map(Layer::element);
    let mut waiting: Vec<_> = root.element().into_iter().chain(floating).collect();
    while let Some(id) = waiting.pop() {
        let e = tree.get(id).expect("it lives");
        if matches!(e.kind(), Kind::Text(w, _) if w == name) {
            return e.parent().expect("a button");
        }
        waiting.extend(e.children());
    }
    panic!("no {name}")
}

fn open() -> State {
    State {
        menu: true,
        submenu: true,
        ..State::default()
    }
}

#[test]
fn back_closes_the_topmost_part_and_one_at_a_time() {
    let mut root = show(State {
        dialog: Some(true),
        ..open()
    });
    // The dialog was described last, and is over both.
    let heard = [
        ("dialog", Why::Back),
        ("submenu", Why::Back),
        ("menu", Why::Back),
    ];
    for n in 1..=3 {
        assert_eq!(root.back(), EventOutcome::Handled);
        assert_eq!(root.state().heard, heard[..n]);
        assert_eq!(root.tree().layers().len(), 3 - n);
    }
    assert_eq!(root.back(), EventOutcome::Ignored);
}

#[test]
fn back_is_not_passed_by_a_dialog_that_must_be_answered() {
    let mut root = show(State {
        dialog: Some(false),
        ..open()
    });
    assert_eq!(root.back(), EventOutcome::Handled);
    assert_eq!(root.press_outside(1.0, 1.0), EventOutcome::Handled);
    assert_eq!(
        (root.state().heard.len(), root.tree().layers().len()),
        (0, 3)
    );
}

#[test]
fn a_press_outside_closes_what_it_is_outside_of() {
    let middle = |root: &Page, name| {
        let f = root.tree().in_window(find(root, name));
        (f.x + f.width / 2.0, f.y + f.height / 2.0)
    };
    let menu = ("menu", Why::Outside);
    let submenu = ("submenu", Why::Outside);
    for (at, heard) in [
        ("deep", vec![]),
        // The submenu's own trigger closes it by itself.
        ("more", vec![]),
        ("first", vec![submenu]),
        ("open", vec![submenu]),
        ("elsewhere", vec![submenu, menu]),
    ] {
        let mut root = show(open());
        let (x, y) = if at == "elsewhere" {
            (700.0, 500.0)
        } else {
            middle(&root, at)
        };
        assert_eq!(root.press_outside(x, y), EventOutcome::Ignored, "{at}");
        assert_eq!(root.state().heard, heard, "{at}");
    }
    // Over a dialog the press stops there, whatever is beneath.
    let mut root = show(State {
        dialog: Some(true),
        ..open()
    });
    let (x, y) = middle(&root, "yes");
    assert_eq!(root.press_outside(x, y), EventOutcome::Ignored);
    assert_eq!(root.press_outside(1.0, 1.0), EventOutcome::Handled);
    assert_eq!(root.state().heard, [("dialog", Why::Outside)]);
}

#[test]
fn nothing_beneath_a_dialog_can_be_reached() {
    let mut root = show(State {
        dialog: Some(true),
        ..open()
    });
    for name in ["open", "ask", "first", "deep"] {
        let id = find(&root, name);
        assert!(!root.tree().reachable(id));
        assert_eq!(root.send(id, ViewEvent::Press), EventOutcome::Ignored);
    }
    let yes = find(&root, "yes");
    assert_eq!(root.send(yes, ViewEvent::Press), EventOutcome::Handled);
    let _ = root.back();
    let deep = find(&root, "deep");
    assert_eq!(root.send(deep, ViewEvent::Press), EventOutcome::Handled);
    assert_eq!(root.state().pressed, ["yes", "deep"]);
}

/// Core's `floating` rule: a part follows its trigger while any of that is
/// visible, and closes once all of it has left the view.
#[test]
fn a_part_follows_its_trigger_and_closes_once_that_is_gone() {
    let mut root = show(State {
        menu: true,
        ..State::default()
    });
    for down in [0.0, 300.0, 581.0, 599.0] {
        root.update(|s| s.down = down);
        root.lay_out(&WINDOW, &Type);
        let (t, m) = (
            root.tree().in_window(find(&root, "open")),
            root.tree().in_window(find(&root, "first")),
        );
        assert_eq!(t.y, down);
        assert!(
            m.y == foot(t) + GAP || foot(m) + 20.0 == t.y - GAP,
            "{t:?} {m:?}"
        );
    }
    root.update(|s| s.down = 600.0);
    root.lay_out(&WINDOW, &Type);
    assert_eq!(root.state().heard, [("menu", Why::Gone)]);
    assert_eq!(root.tree().layers().len(), 0);
}

#[test]
fn a_part_that_only_moves_is_not_laid_out_again() {
    let mut root = show(State {
        menu: true,
        ..State::default()
    });
    root.take_changes();
    root.update(|s| s.down = 40.0);
    root.lay_out(&WINDOW, &Type);
    let menu = root.tree().layers()[0].element().expect("it is there");
    let changes = root.take_changes();
    let of = |id| changes.iter().find(|(c, _)| *c == id).map(|(_, w)| *w);
    assert_eq!(of(menu), Some(Change::PAINT.and(Change::ACCESS)));
    assert_eq!(of(find(&root, "first")), None);
    // At rest, nothing at all.
    root.refresh();
    root.lay_out(&WINDOW, &Type);
    assert_eq!(root.take_changes(), []);
}

#[test]
fn a_part_has_the_theme_of_the_place_it_was_written_in() {
    let describe = |(): &mut ()| {
        let local = Local {
            density: Some(Density::Compact),
            ..Local::default()
        };
        let panel = reads(|(): &(), t: &Reading<'_>| {
            column((text(t.mode().as_str()),)).surface(Surface {
                corner: 0.0,
                small: false,
                ..Surface::default()
            })
        });
        let place = beside(Side::Below, Along::Start);
        themed(
            local,
            floating(text("a"), menu(place), Some(panel), |(): &mut (), _| {}),
        )
    };
    let mut root = Root::new((), describe, guard());
    let mut dark = prismata_core::preferences::Preferences::defaults();
    dark.mode = Mode::Dark;
    root.set_theme(Theme::new(dark));
    root.lay_out(&WINDOW, &Type);
    let panel = root.tree().layers()[0].element().expect("it is there");
    let words = root.tree().get(panel).expect("it lives").children()[0];
    let words = root.tree().get(words).expect("it lives");
    assert_eq!(
        words.kind(),
        &Kind::Text("dark".into(), prismata_ui::Type::default())
    );
    // Compact's own floor for text at the sides.
    assert_eq!(words.frame().x, 12.0);
    assert_eq!(audit(root.tree(), panel), []);
}

/// Whatever opens and closes, in whatever order, the screen is as if made
/// anew, and nothing of what closed is left.
#[test]
fn whatever_opens_and_closes_leaves_nothing_behind() {
    let say = |root: &Page| -> Vec<String> {
        let tree = root.tree();
        let mut all = Vec::new();
        let floating = tree.layers().iter().filter_map(Layer::element);
        for from in root.element().into_iter().chain(floating) {
            let mut said = String::new();
            let mut waiting = vec![from];
            while let Some(id) = waiting.pop() {
                let e = tree.get(id).expect("it lives");
                let _ = writeln!(said, "{:?} {:?}", e.kind(), tree.in_window(id));
                waiting.extend(e.children());
            }
            all.push(said);
        }
        // Which is over which is the order they opened in.
        all.sort();
        all
    };
    for seed in 0..3000 {
        let mut dice = Dice(seed);
        let mut root = show(State::default());
        for step in 0..8 {
            let state = State {
                menu: dice.roll(2) == 0,
                submenu: dice.roll(2) == 0,
                dialog: [None, Some(true), Some(false)][dice.roll(3)],
                down: dice.roll(500) as f64,
                ..State::default()
            };
            root.update(|s| *s = state.clone());
            root.lay_out(&WINDOW, &Type);
            let anew = show(state);
            assert_eq!(say(&root), say(&anew), "seed {seed}, step {step}");
            assert_eq!(
                root.tree().len(),
                anew.tree().len(),
                "seed {seed}, step {step}"
            );
            let order: Vec<_> = root.tree().layers().iter().map(Layer::id).collect();
            assert!(order.is_sorted(), "{order:?}");
            for layer in root.tree().layers() {
                // What opened inside a part is over it.
                let trigger = layer.trigger().expect("a trigger");
                let holder = root.tree().layers().iter().find(|l| {
                    let mut id = Some(trigger);
                    while let Some(up) = id.filter(|id| l.element() != Some(*id)) {
                        id = root
                            .tree()
                            .get(up)
                            .and_then(prismata_ui::tree::Element::parent);
                    }
                    id.is_some()
                });
                assert!(holder.is_none_or(|h| h.id() < layer.id()));
            }
        }
    }
}

/// Core's S-14: what floats keeps from the window's edges, in both densities, and a
/// sheet from the one it is not attached to.
#[test]
fn what_floats_keeps_its_room_to_the_window() {
    let rows = || column((0..200).map(|_| text("a row")).collect::<Vec<_>>());
    let places = [
        Place::Center,
        beside(Side::Below, Along::Start),
        Place::Foot,
    ];
    for (density, edge) in [(Density::Comfortable, 16.0), (Density::Compact, 8.0)] {
        for place in places {
            let float = Float {
                place,
                ..dialog(true)
            };
            let local = Local {
                density: Some(density),
                ..Local::default()
            };
            let describe = move |(): &mut ()| {
                let panel = Some(rows());
                themed(
                    local.clone(),
                    floating(text("a"), float, panel, |(): &mut (), _| {}),
                )
            };
            let mut root = Root::new((), describe, guard());
            root.lay_out(&WINDOW, &Type);
            let part = root.tree().layers()[0].element().expect("it is there");
            let p = root.tree().in_window(part);
            let told = format!("{density:?} {place:?}: {p:?}");
            if place == Place::Foot {
                let expected = (0.0, 800.0, edge, 600.0);
                assert_eq!((p.x, right(p), p.y, foot(p)), expected, "{told}");
            } else {
                assert!(p.x >= edge && right(p) <= 800.0 - edge, "{told}");
                assert!(p.y >= edge && foot(p) == 600.0 - edge, "{told}");
            }
        }
    }
}
