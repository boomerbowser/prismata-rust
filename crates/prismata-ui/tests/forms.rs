//! The form a component takes, a remote's hold, the state a component is drawn
//! in, and `PrismataForm` (F-09).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

use prismata_core::model::components;
use prismata_core::state::StateFamily;
use prismata_ui::act::{Grip, focusable, on_grip, on_key, on_press, on_submit};
use prismata_ui::basic::{column, mark, row, text};
use prismata_ui::focus::Toward;
use prismata_ui::form::Distance;
use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
use prismata_ui::layer::{Along, Float, Place, Side, floating};
use prismata_ui::look::{Stands, family_of, look};
use prismata_ui::prismata_form::{Issues, Mutation, PrismataForm, Submission};
use prismata_ui::theme::{reads, themed};
use prismata_ui::{
    AnyView, DeviceClass, EventOutcome, Facts, Form, Guard, InputEvent, Interaction, Key, KeyEvent,
    Local, Measure, Modality, OnPanic, Reading, Room, Root, SizeClass, Theme, View, Viewport,
    Words,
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

const fn window(width: f64) -> Viewport {
    Viewport {
        width,
        height: Some(600.0),
    }
}

const NOW: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
struct State {
    grips: Vec<Grip>,
    value: i32,
    before: i32,
    pressed: u32,
    sent: u32,
    open: bool,
    off: bool,
    form: Option<PrismataForm<String>>,
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn show(describe: fn(&mut State) -> AnyView<State>, device: DeviceClass, width: f64) -> Screen {
    let mut root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
    root.set_device(device);
    root.lay_out(&window(width), &Type);
    root
}

fn at(root: &Screen) -> Option<u64> {
    root.tree().get(root.focus()?)?.stop()?.name
}

fn key(root: &mut Screen, event: KeyEvent, at: Duration) -> EventOutcome {
    let first = root.input(&InputEvent::Key(event), at);
    let last = root.input(&InputEvent::Key(event.up()), at);
    if first == EventOutcome::Handled {
        first
    } else {
        last
    }
}

fn remote(root: &mut Screen, k: Key) -> EventOutcome {
    key(root, KeyEvent::down(k).on_remote(), NOW)
}

fn touch(root: &mut Screen, kind: PointerKind, phase: Phase, (x, y): (f64, f64)) {
    let event = PointerEvent {
        id: 1,
        kind,
        phase,
        x,
        y,
        pressure: None,
        with: Modifiers::NONE,
    };
    let _ = root.input(&InputEvent::Pointer(event), NOW);
}

const DOWN: Phase = Phase::Down(Button::Primary);
const UP: Phase = Phase::Up(Button::Primary);

// --------------------------------------------------------------- which form

#[test]
fn a_form_is_chosen_by_width_input_and_distance() {
    use Distance::{Desk, Hand};
    use Modality::{Keyboard, Pen, Pointer, Remote, Touch};
    use SizeClass::{Compact, Large, Medium};
    let classes = [
        (0.0, SizeClass::Compact),
        (599.9, SizeClass::Compact),
        (600.0, SizeClass::Medium),
        (850.0, SizeClass::Expanded),
        (1150.0, SizeClass::Large),
    ];
    for (width, class) in classes {
        assert_eq!(SizeClass::of(width), class, "{width}");
    }
    let of = |size, modality, distance| {
        Facts {
            size,
            modality,
            distance,
        }
        .form()
    };
    assert_eq!(of(Compact, Touch, Hand), Form::Compact);
    assert_eq!(of(Compact, Pen, Hand), Form::Compact);
    assert_eq!(of(Compact, Pointer, Desk), Form::Regular);
    assert_eq!(of(Compact, Keyboard, Hand), Form::Regular);
    assert_eq!(of(Medium, Touch, Hand), Form::Regular);
    for size in [Compact, Large] {
        for modality in [Touch, Keyboard, Remote] {
            assert_eq!(of(size, modality, Distance::Room), Form::Room);
        }
    }
    let facts = Facts::of(DeviceClass::Phone);
    assert_eq!(Form::Auto.with(&facts), Form::Compact);
    assert_eq!(Form::Room.with(&facts), Form::Room);
}

thread_local! {
    static DESCRIBED: Cell<u32> = const { Cell::new(0) };
}

fn named(t: &Reading<'_>) -> AnyView<State> {
    DESCRIBED.set(DESCRIBED.get() + 1);
    text(format!("{:?}", t.form())).any()
}

/// One left to itself, one that is pinned, and one that never asks.
fn forms(_: &mut State) -> AnyView<State> {
    let pinned = Local {
        form: Some(Form::Room),
        ..Local::default()
    };
    let words = reads(|_: &State, t: &Reading<'_>| named(t));
    let other = reads(|_: &State, t: &Reading<'_>| text(format!("{:?}", t.size_class())));
    column((
        words,
        themed(pinned, reads(|_: &State, t: &Reading<'_>| named(t))),
        other,
    ))
    .any()
}

fn words(root: &Screen) -> Vec<String> {
    let tree = root.tree();
    let all = tree
        .get(root.element().expect("a screen"))
        .expect("it lives");
    let said = all
        .children()
        .iter()
        .filter_map(|id| match tree.get(*id)?.kind() {
            prismata_ui::tree::Kind::Text(words, _) => Some(words.clone()),
            _ => None,
        });
    said.collect()
}

#[test]
fn a_form_follows_what_it_depends_on_and_nothing_else_is_described() {
    let mut root = show(forms, DeviceClass::Phone, 390.0);
    assert_eq!(words(&root), ["Compact", "Room", "Compact"]);
    // It is unfolded.
    root.lay_out(&window(700.0), &Type);
    assert_eq!(words(&root), ["Regular", "Room", "Medium"]);
    root.lay_out(&window(390.0), &Type);
    assert_eq!(words(&root), ["Compact", "Room", "Compact"]);
    // A keyboard is used with it, and then a finger again.
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    assert_eq!(words(&root)[0], "Regular");
    touch(&mut root, PointerKind::Touch, DOWN, (5.0, 5.0));
    assert_eq!(words(&root)[0], "Compact");
    // What changes nothing describes nothing.
    let count = DESCRIBED.get();
    touch(&mut root, PointerKind::Touch, UP, (5.0, 5.0));
    root.lay_out(&window(400.0), &Type);
    assert_eq!(DESCRIBED.get(), count);
    // The product's own theme does not take the facts away.
    root.set_theme(Theme::default().right_to_left(true));
    assert_eq!(words(&root), ["Compact", "Room", "Compact"]);
    root.lay_out(&window(1200.0), &Type);
    root.set_theme(Theme::default());
    assert_eq!(words(&root), ["Regular", "Room", "Large"]);
    root.lay_out(&window(390.0), &Type);
    root.set_theme(Theme::default().form(Form::Regular));
    assert_eq!(words(&root)[0], "Regular");
    let root = show(forms, DeviceClass::Tv, 960.0);
    assert_eq!(words(&root)[0], "Room");
}

/// The outermost view itself is another in another form: what is laid out is the
/// one that is there now.
#[test]
fn a_screen_that_becomes_another_is_laid_out_at_once() {
    let describe: fn(&mut State) -> AnyView<State> = |_| {
        reads(|_: &State, t: &Reading<'_>| {
            if t.form() == Form::Compact {
                column((mark(48.0), mark(48.0))).any()
            } else {
                // Of another type, so that none of its elements is the same.
                row((mark(48.0), mark(48.0), mark(48.0))).any()
            }
        })
        .any()
    };
    let mut root = show(describe, DeviceClass::Phone, 390.0);
    for width in [900.0, 390.0, 700.0] {
        root.lay_out(&window(width), &Type);
        let tree = root.tree();
        let all = tree
            .get(root.element().expect("a screen"))
            .expect("it lives");
        assert_eq!(all.frame().width, width);
        for child in all.children() {
            assert_eq!(tree.get(*child).expect("it lives").frame().width, 48.0);
        }
    }
}

/// Two wrappers on one view say two things of it, and both are so.
#[test]
fn a_view_is_what_every_wrapper_says_it_is() {
    fn screen(s: &mut State) -> AnyView<State> {
        let inner = focusable(mark(48.0)).named(1).disabled(s.open);
        let pressed = on_press(inner, |s: &mut State| s.pressed += 1).disabled(s.off);
        let handle = on_press(mark(48.0), |s: &mut State| s.sent += 1).named(2);
        let handle = on_grip(handle, |s: &mut State, g| s.grips.push(g));
        row((pressed, handle)).any()
    }
    let first = |root: &Screen| {
        root.tree()
            .get(root.element()?)?
            .children()
            .first()
            .copied()
    };
    let stop = |root: &Screen| {
        let element = root.tree().get(first(root)?)?;
        element.stop().map(|s| (s.disabled, s.presses, s.name))
    };
    let mut root = show(screen, DeviceClass::Tv, 960.0);
    assert_eq!(stop(&root), Some((false, true, Some(1))), "from the first");
    // What the inner one says changes, and the outer one's word stands.
    for open in [true, false] {
        root.update(|s| s.open = open);
        assert_eq!(stop(&root), Some((open, true, Some(1))));
    }
    let writes = root.tree().writes();
    root.refresh();
    assert_eq!(
        root.tree().writes(),
        writes,
        "saying it again writes nothing"
    );
    let _ = remote(&mut root, Key::Down);
    let _ = remote(&mut root, Key::Select);
    assert_eq!((at(&root), root.state().pressed), (Some(1), 1));
    let _ = remote(&mut root, Key::Right);
    let _ = remote(&mut root, Key::Select);
    let _ = remote(&mut root, Key::Select);
    assert_eq!(root.state().grips, [Grip::Taken, Grip::LetGo]);
    // A keyboard presses what a remote takes hold of.
    let _ = key(&mut root, KeyEvent::down(Key::Enter), NOW);
    assert_eq!(root.state().sent, 1);
    // One of them says it cannot be used, and then that it can.
    for off in [true, false, true] {
        root.update(|s| s.off = off);
        assert_eq!(stop(&root), Some((off, true, Some(1))));
    }
    // Then nothing presses it, assistive technology neither: whichever of them
    // said so.
    root.update(|s| (s.off, s.open) = (false, true));
    let id = first(&root).expect("a view");
    let _ = root.send(id, prismata_ui::ViewEvent::Press);
    assert_eq!(root.state().pressed, 1);
}

/// From the moment it is made, before anything is described again.
#[test]
fn two_wrappers_are_heard_from_the_start() {
    let describe: fn(&mut State) -> AnyView<State> = |_| {
        let inner = on_press(mark(48.0), |s: &mut State| s.pressed += 1);
        focusable(inner).text().first(true).asks(7).any()
    };
    let root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
    let stop = root.tree().get(root.element().expect("a view"));
    let stop = stop
        .and_then(prismata_ui::Element::stop)
        .expect("it is one");
    assert!(stop.presses && stop.text && stop.first && !stop.disabled);
    assert_eq!(stop.asks, 7);
}

/// Plan Review-focus 2, by the form a component takes: a window crosses a size
/// class, or another hand takes over, while a menu is open.
#[test]
fn a_component_that_takes_another_form_keeps_its_focus() {
    fn select(_: &mut State) -> AnyView<State> {
        reads(|s: &State, t: &Reading<'_>| {
            let small = t.form() == Form::Compact;
            let option = |n: i32| {
                on_press(mark(48.0), move |s: &mut State| s.value = n)
                    .first(s.value == n)
                    .named(100 + u64::try_from(n).expect("a number"))
                    .any()
            };
            let rows = (0..4).map(option).collect::<Vec<_>>();
            let panel = s.open.then(|| {
                if small {
                    row((text("Choose"), column(rows))).any()
                } else {
                    column(rows).any()
                }
            });
            let beside = Place::Beside {
                side: Side::Below,
                along: Along::Start,
                as_wide: true,
            };
            let float = Float {
                place: if small { Place::Foot } else { beside },
                modal: small,
                dismissible: true,
            };
            let trigger = on_press(mark(48.0), |s: &mut State| s.open = true).named(1);
            floating(trigger, float, panel, |s: &mut State, _| s.open = false)
        })
        .any()
    }
    let mut root = show(select, DeviceClass::Phone, 390.0);
    root.update(|s| s.value = 2);
    let on = (20.0, 20.0);
    touch(&mut root, PointerKind::Touch, DOWN, on);
    touch(&mut root, PointerKind::Touch, UP, on);
    root.lay_out(&window(390.0), &Type);
    assert_eq!(at(&root), Some(102));
    for (width, modal) in [(900.0, false), (390.0, true), (610.0, false), (390.0, true)] {
        root.lay_out(&window(width), &Type);
        assert_eq!(at(&root), Some(102), "{width}");
        assert_eq!(root.tree().layers()[0].float().modal, modal, "{width}");
        assert_eq!(root.state().value, 2);
    }
    // The first key makes it a menu, and goes on from where it was.
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    assert_eq!(at(&root), Some(103));
    assert!(!root.tree().layers()[0].float().modal);
}

/// What a finger is on is still what it is when it is let go, though the form
/// changed as it went down.
#[test]
fn a_press_that_changes_the_form_still_presses() {
    let describe: fn(&mut State) -> AnyView<State> = |_| {
        reads(|_: &State, t: &Reading<'_>| {
            let press = || on_press(mark(48.0), |s: &mut State| s.pressed += 1);
            if t.form() == Form::Compact {
                column((press(),)).any()
            } else {
                press().any()
            }
        })
        .any()
    };
    let mut root = show(describe, DeviceClass::Phone, 390.0);
    let _ = key(&mut root, KeyEvent::down(Key::Function(6)), NOW);
    root.lay_out(&window(390.0), &Type);
    touch(&mut root, PointerKind::Mouse, DOWN, (5.0, 5.0));
    touch(&mut root, PointerKind::Mouse, UP, (5.0, 5.0));
    assert_eq!(root.state().pressed, 1);
}

// ----------------------------------------------------------- a remote's hold

fn held(s: &mut State) -> AnyView<State> {
    let divider = on_grip(mark(48.0), |s: &mut State, grip| {
        s.grips.push(grip);
        match grip {
            Grip::Taken => s.before = s.value,
            Grip::Step { toward, held } => {
                let far = if held > Duration::from_secs(1) { 10 } else { 1 };
                match toward {
                    Toward::Right => s.value += far,
                    Toward::Left => s.value -= far,
                    _ => {}
                }
            }
            Grip::Undone => s.value = s.before,
            Grip::LetGo => {}
        }
    });
    let divider = on_key(
        divider.named(2).disabled(s.off),
        |s: &mut State, k: KeyEvent| match k.key {
            Key::Right if !k.remote => {
                s.value += 1;
                EventOutcome::Handled
            }
            _ => EventOutcome::Ignored,
        },
    );
    let other = |n| on_press(mark(48.0), |s: &mut State| s.pressed += 1).named(n);
    row((other(1), divider, other(3))).any()
}

/// Meridian, P3-3: Select takes hold, the arrows step it, Select lets go, and
/// Back undoes.
#[test]
fn a_remote_takes_hold_steps_and_lets_go() {
    let mut root = show(held, DeviceClass::Tv, 960.0);
    let _ = remote(&mut root, Key::Right);
    let _ = remote(&mut root, Key::Right);
    assert_eq!(at(&root), Some(2));
    let on = root.focus().expect("the divider");
    let _ = remote(&mut root, Key::Select);
    assert_eq!(root.state().grips, [Grip::Taken]);
    let now = root.interaction(on);
    assert!(now.gripped && now.ring && !now.pressed);
    for _ in 0..3 {
        assert_eq!(remote(&mut root, Key::Right), EventOutcome::Handled);
    }
    assert_eq!((root.state().value, at(&root)), (3, Some(2)));
    let _ = remote(&mut root, Key::Select);
    assert_eq!(root.state().grips.last(), Some(&Grip::LetGo));
    assert!(!root.interaction(on).gripped);
    assert_eq!(root.state().value, 3);
    // Back undoes what was done since, and closes nothing.
    let _ = remote(&mut root, Key::Select);
    let _ = remote(&mut root, Key::Left);
    let _ = remote(&mut root, Key::Left);
    assert_eq!(root.state().value, 1);
    assert_eq!(remote(&mut root, Key::Back), EventOutcome::Handled);
    assert_eq!(root.state().value, 3);
    assert_eq!(remote(&mut root, Key::Back), EventOutcome::Ignored);
    // The arrows are the screen's again, and nothing was pressed.
    let _ = remote(&mut root, Key::Right);
    assert_eq!((at(&root), root.state().pressed), (Some(3), 0));
}

#[test]
fn an_arrow_that_is_held_says_for_how_long() {
    let mut root = show(held, DeviceClass::Tv, 960.0);
    let _ = remote(&mut root, Key::Right);
    let _ = remote(&mut root, Key::Right);
    let _ = remote(&mut root, Key::Select);
    let right = KeyEvent::down(Key::Right).on_remote();
    let _ = root.input(&InputEvent::Key(right), NOW);
    let again = KeyEvent {
        repeat: true,
        ..right
    };
    for i in 1..=20 {
        let _ = root.input(
            &InputEvent::Key(again),
            NOW + Duration::from_millis(100) * i,
        );
    }
    let _ = root.input(&InputEvent::Key(right.up()), NOW + Duration::from_secs(3));
    assert_eq!(root.state().value, 1 + 10 + 100);
    // Let go, it starts again.
    let _ = root.input(&InputEvent::Key(right), NOW + Duration::from_secs(4));
    assert_eq!(root.state().value, 112);
}

#[test]
fn going_on_to_something_else_lets_go() {
    let taken = || {
        let mut root = show(held, DeviceClass::Tv, 960.0);
        let _ = remote(&mut root, Key::Right);
        let _ = remote(&mut root, Key::Right);
        let _ = remote(&mut root, Key::Select);
        assert_eq!(root.state().grips, [Grip::Taken]);
        root
    };
    let mut root = taken();
    touch(&mut root, PointerKind::Touch, DOWN, (5.0, 5.0));
    assert_eq!(root.state().grips, [Grip::Taken, Grip::LetGo]);
    let mut root = taken();
    // A keyboard steps it without taking hold, and has let go first.
    let _ = key(&mut root, KeyEvent::down(Key::Right), NOW);
    assert_eq!(root.state().grips, [Grip::Taken, Grip::LetGo]);
    assert_eq!(root.state().value, 1);
    let mut root = taken();
    root.blur();
    assert_eq!(root.state().grips, [Grip::Taken, Grip::LetGo]);
    // On a keyboard Return does not take hold.
    let _ = root.enter(false);
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    let _ = key(&mut root, KeyEvent::down(Key::Enter), NOW);
    let _ = key(&mut root, KeyEvent::down(Key::SPACE), NOW);
    assert_eq!(root.state().grips.len(), 2);
    // What cannot be used any more is not held, and the arrows are free.
    let mut root = taken();
    root.update(|s| s.off = true);
    let on = root.focus().expect("it keeps the focus");
    assert!(!root.interaction(on).gripped);
    let _ = remote(&mut root, Key::Right);
    assert_eq!((at(&root), root.state().value), (Some(3), 0));
}

// --------------------------------------------------------------- the state

#[test]
fn every_state_of_every_component_has_the_family_core_gives_it() {
    let mut count = 0;
    for c in components() {
        for state in c.states() {
            let core = state.family().expect("a family");
            assert_eq!(
                family_of(c.id(), state.name()),
                core,
                "{} {}",
                c.id(),
                state.name()
            );
            count += 1;
        }
    }
    assert!(count > 1_000, "{count}");
    // A state the model does not name means what its name does.
    assert_eq!(family_of("no-such-component", "hover"), StateFamily::Convex);
}

/// Whatever is done to a component, it is drawn in a state core's model gives
/// it: a state that is not drawn in the baseline does not exist (c69db).
#[test]
fn no_component_is_drawn_in_a_state_it_does_not_have() {
    let mut held = 0;
    for c in components() {
        let has = |state: &str| c.state(state).is_some();
        for bits in 0..16_u8 {
            let on = |bit: u8| bits & (1 << bit) != 0;
            let now = Interaction {
                hovered: on(0),
                pressed: on(1),
                gripped: on(2),
                focused: on(3),
                ring: on(3),
            };
            for form in [Form::Regular, Form::Room] {
                let l = look(c.id(), None, false, now, form, Stands::Free);
                let resting = l.state == "default";
                assert!(has(l.state) || resting, "{} as {}", c.id(), l.state);
                if on(2) && matches!(l.state, "dragging" | "resizing") {
                    held += 1;
                }
            }
        }
    }
    assert!(held > 0);
    // Those a remote takes hold of all have a state for it.
    let gripped = Interaction {
        gripped: true,
        ..Interaction::default()
    };
    for id in [
        "angle-slider",
        "color-area",
        "color-wheel",
        "resizable-table",
        "resizable",
    ] {
        let l = look(id, None, false, gripped, Form::Regular, Stands::Free);
        assert!(
            matches!(l.state, "dragging" | "resizing"),
            "{id}: {}",
            l.state
        );
    }
}

/// A pointer changes everything that is pressed or chosen, but for the seven
/// that Meridian left as they are, and a press dips what leads somewhere
/// without making it the current one (HP-1, 28 December 2026).
#[test]
fn a_pointer_changes_all_but_seven() {
    use prismata_core::model::Role;
    let now = |pressed| Interaction {
        hovered: true,
        pressed,
        ..Interaction::default()
    };
    let drawn = |id, own, pressed| {
        let l = look(id, own, false, now(pressed), Form::Regular, Stands::Free);
        (l.state, l.family)
    };
    let mut still = Vec::new();
    for c in components() {
        let done = matches!(
            c.role(),
            Some(Role::Action | Role::Toggle | Role::Choice | Role::Range | Role::Navigation)
        );
        match drawn(c.id(), None, false) {
            ("hover", family) => assert_eq!(family, StateFamily::Convex, "{}", c.id()),
            _ if done => still.push(c.id()),
            _ => {}
        }
    }
    still.sort_unstable();
    let left = [
        "affix",
        "app-bar",
        "date-range-picker",
        "focus-mode",
        "focusable",
        "skip-link",
        "view-stack",
    ];
    assert_eq!(still, left);
    for id in ["nav-link", "nav-rail", "dock"] {
        assert_eq!(drawn(id, None, true), ("pressed", StateFamily::Dipped));
    }
}

/// Each of core's keyboard patterns is one the focus engine has.
#[test]
fn every_pattern_core_rules_has_a_walk() {
    use prismata_core::model::KeyboardPattern as P;
    use prismata_ui::Walk;
    let mut count = 0;
    for c in components() {
        let Some(keyboard) = c.keyboard() else {
            continue;
        };
        count += 1;
        let pattern = keyboard.pattern().expect("a pattern");
        let walk = Walk::of_pattern(pattern);
        let expected = match pattern {
            P::Buttons | P::Separator => None,
            P::Grid => Some(Walk::GRID),
            P::Tree | P::Combobox => Some(Walk::COLUMN),
            P::Listbox => Some(Walk::ROW),
            P::RadioGroup => Some(Walk::ROW.around().chooses()),
            P::Menu => Some(Walk::COLUMN.around()),
        };
        assert_eq!(walk, expected, "{}: {}", c.id(), keyboard.says());
    }
    assert_eq!(count, 14);
}

#[test]
fn one_state_is_drawn_and_the_ring_is_over_it() {
    let none = Interaction::default();
    let on = |f: fn(&mut Interaction)| {
        let mut i = none;
        f(&mut i);
        i
    };
    let hovered = on(|i| i.hovered = true);
    let pressed = on(|i| (i.hovered, i.pressed) = (true, true));
    let ring = on(|i| (i.focused, i.ring) = (true, true));
    let gripped = on(|i| (i.focused, i.ring, i.gripped) = (true, true, true));
    let of = |own, disabled, now| look("button", own, disabled, now, Form::Regular, Stands::Free);
    let told = |own, disabled, now| {
        let l = of(own, disabled, now);
        (l.state, l.family)
    };
    assert_eq!(told(None, false, none), ("default", StateFamily::Rest));
    assert_eq!(told(None, false, hovered), ("hover", StateFamily::Convex));
    assert_eq!(told(None, false, pressed), ("pressed", StateFamily::Dipped));
    assert_eq!(told(None, true, pressed), ("disabled", StateFamily::Quiet));
    assert_eq!(
        told(Some("loading"), false, pressed),
        ("loading", StateFamily::Held)
    );
    assert_eq!(told(Some("success"), false, none).0, "success");
    assert_eq!(told(Some("success"), false, hovered).0, "hover");
    let l = of(None, false, ring);
    assert_eq!((l.state, l.ring, l.rise), ("default", true, 0.0));
    // A handle that is held is one that is dragged, and core bends each in its
    // own way.
    let handle = |id| look(id, None, false, gripped, Form::Regular, Stands::Free).family;
    assert_eq!(handle("slider"), StateFamily::Dipped);
    assert_eq!(handle("drag-handle"), StateFamily::Lift);
    // Across a room the focus swells and rises (U8-3).
    for (stands, rise) in [
        (Stands::Free, 8.0),
        (Stands::InPanel, 4.0),
        (Stands::InBar, 0.0),
    ] {
        let l = look("button", None, false, ring, Form::Room, stands);
        assert_eq!(
            (l.family, l.ring, l.rise),
            (StateFamily::Convex, true, rise)
        );
    }
    let l = look("button", None, true, ring, Form::Room, Stands::Free);
    assert_eq!((l.family, l.ring, l.rise), (StateFamily::Quiet, true, 0.0));
    let l = look("button", None, false, none, Form::Room, Stands::Free);
    assert_eq!((l.family, l.rise), (StateFamily::Rest, 0.0));
}

// ------------------------------------------------------------ PrismataForm

fn check((email, name): &(String, String)) -> Result<String, Issues> {
    let mut issues = Issues::none();
    if name.is_empty() {
        issues = issues.and_on("name", "Say who you are");
    }
    if !email.contains('@') {
        issues = issues.and_on("email", "That is not an address");
    }
    if email == name {
        issues = issues.and_overall("These are the same");
    }
    if issues.is_empty() {
        Ok(format!("{name} <{email}>"))
    } else {
        Err(issues)
    }
}

fn filled(email: &str, name: &str) -> (String, String) {
    (email.to_owned(), name.to_owned())
}

#[test]
fn what_is_wrong_goes_to_its_field_and_what_is_right_is_sent_once() {
    let mut form = PrismataForm::<String>::new(["email", "name"]);
    assert_eq!(form.submit(&filled("", ""), &check), None);
    assert_eq!(form.submission(), &Submission::Failed(None));
    assert_eq!(form.issues_of("email"), ["That is not an address"]);
    assert_eq!(form.issues_of("name"), ["Say who you are"]);
    assert_eq!(form.overall(), ["These are the same"]);
    assert!(!form.failed_silently());
    // Editing one puts that one right, for now.
    form.edited("email");
    assert_eq!(form.issues_of("email"), [""; 0]);
    assert_eq!(form.issues_of("name").len(), 1);
    let sent = form
        .submit(&filled("a@b", "Ann"), &check)
        .expect("it is right");
    assert_eq!(sent.value, "Ann <a@b>");
    assert!(form.is_submitting() && form.issues_of("name").is_empty());
    assert_eq!(
        form.submit(&filled("a@b", "Ann"), &check),
        None,
        "it is on its way"
    );
    assert_eq!(form.submitted(), 2);
    form.settle(sent.ticket, Ok(()), |_| None);
    assert!(form.succeeded() && !form.is_submitting());
}

#[test]
fn a_server_s_answer_is_the_same_as_a_rule_s() {
    let mut form = PrismataForm::<String>::new(["email", "name"]);
    let right = filled("a@b", "Ann");
    let sent = form.submit(&right, &check).expect("it is right");
    form.settle(sent.ticket, Err("taken".to_owned()), |e| {
        (e == "taken").then(|| Issues::on("email", "That one is taken"))
    });
    assert_eq!(form.issues_of("email"), ["That one is taken"]);
    assert_eq!(
        form.submission(),
        &Submission::Failed(Some("taken".to_owned()))
    );
    let sent = form.submit(&right, &check).expect("it is right");
    form.settle(sent.ticket, Err("down".to_owned()), |_| None);
    assert!(form.failed_silently(), "something has to be said");
    // An answer that comes after it was given up changes nothing.
    let old = form.submit(&right, &check).expect("it is right");
    form.reset();
    assert_eq!(form.submission(), &Submission::Idle);
    form.settle(old.ticket, Err("late".to_owned()), |_| None);
    assert_eq!(form.submission(), &Submission::Idle);
    let new = form.submit(&right, &check).expect("it is right");
    form.settle(old.ticket, Ok(()), |_| None);
    assert!(form.is_submitting(), "nor to the one after it");
    form.settle(new.ticket, Ok(()), |_| None);
    assert!(form.succeeded());
}

#[test]
fn a_mutation_is_any_function_that_gives_a_future() {
    let sent = Rc::new(Cell::new(0));
    let to = Rc::clone(&sent);
    let mutation = move |value: String| {
        to.set(value.len());
        async move { if value == "bad" { Err("no") } else { Ok(()) } }
    };
    let run = |value: &str| {
        let future = mutation.send(value.to_owned());
        let mut future = std::pin::pin!(future);
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        future.as_mut().poll(&mut cx)
    };
    assert_eq!(run("good"), std::task::Poll::Ready(Ok(())));
    assert_eq!(sent.get(), 4);
    assert_eq!(run("bad"), std::task::Poll::Ready(Err("no")));
}

/// Return in a field sends the form, and the first field that something is
/// wrong with has the focus: every time, and not again while it is put right.
#[test]
fn a_form_on_a_screen_takes_the_person_to_what_is_wrong() {
    fn screen(s: &mut State) -> AnyView<State> {
        let off = s.off;
        let form = s
            .form
            .get_or_insert_with(|| PrismataForm::new(["email", "name"]));
        let field = |name: &str, n: u64| {
            let field = focusable(mark(48.0)).text().asks(form.asks(name));
            field.first(off && n == 1).named(n)
        };
        let send = |s: &mut State| {
            s.sent += 1;
            if let Some(form) = &mut s.form {
                let values = [("", ""), ("a@b", ""), ("", "Ann")];
                let (email, name) = values[usize::try_from(s.value).expect("one of them")];
                let _ = form.submit(&filled(email, name), &check);
            }
        };
        let fields = (
            field("email", 1),
            field("name", 2),
            on_press(mark(48.0), send).named(3),
        );
        on_submit(column(fields), send).any()
    }
    let mut root = show(screen, DeviceClass::Desktop, 900.0);
    assert_eq!(at(&root), None);
    let enter = KeyEvent::down(Key::Enter);
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    assert_eq!(at(&root), Some(2));
    let _ = key(&mut root, enter, NOW);
    assert_eq!((root.state().sent, at(&root)), (1, Some(1)));
    // They go elsewhere, and what they type there does not take them back.
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    root.update(|s| s.form.as_mut().expect("a form").edited("name"));
    assert_eq!(at(&root), Some(2));
    // From the button, the same; and with Return it is pressed, not sent twice.
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    let _ = key(&mut root, enter, NOW);
    assert_eq!((root.state().sent, at(&root)), (2, Some(1)));
    // Only the name is wrong, and then only the address: each has it in turn.
    for (value, field) in [(1, 2), (2, 1)] {
        root.update(|s| s.value = value);
        let _ = key(&mut root, enter, NOW);
        assert_eq!(at(&root), Some(field));
    }
    assert_eq!(root.state().sent, 4);
    // Something else about it changes, and the focus stays where it went.
    let _ = key(&mut root, KeyEvent::down(Key::Tab), NOW);
    root.update(|s| s.off = true);
    assert_eq!(at(&root), Some(2));
    // Held with another key, it is a shortcut.
    let _ = key(&mut root, enter.with(Modifiers::SHIFT), NOW);
    assert_eq!(root.state().sent, 4);
}
