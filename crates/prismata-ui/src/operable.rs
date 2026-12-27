//! Whether a screen can be worked with one input alone (design 09 §6:
//! `verify-keyboard`, `verify-touch`, `verify-remote`).
//!
//! The check uses the screen as a person would, through [`Root::input`], and
//! looks at what they could not get to. It presses nothing, so a screen is as it
//! was, but for what an arrow chooses by itself in a radio group.

use std::collections::HashSet;
use std::time::Duration;

use crate::input::{
    Button, InputEvent, Key, KeyEvent, Modifiers, Phase, PointerEvent, PointerKind,
};
use crate::layer::Layer;
use crate::layout::{Measure, Viewport};
use crate::root::Root;
use crate::tree::{Element, ElementId, Tree};
use crate::view::{EventOutcome, View};
use crate::{Modality, focus};

/// The one input there is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Alone {
    /// A keyboard.
    Keyboard,
    /// A finger.
    Touch,
    /// A television's remote.
    Remote,
}

/// Why something cannot be worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Why {
    /// The focus never comes to it.
    NotReached,
    /// It can be come to only by a gesture: nothing in it, or around it, can
    /// have the focus, and so no key can do what the gesture does.
    GestureOnly,
    /// Something else is where it is, or it is out of the window and nothing
    /// scrolls there.
    Covered,
    /// It has the focus and shows no ring.
    NoRing,
    /// It shows a ring to someone who points.
    Ring,
}

/// Something that cannot be worked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Missed {
    /// What.
    pub element: ElementId,
    /// Why.
    pub why: Why,
}

/// Every element that can be reached, in reading order. What is beneath
/// something modal is not to be.
fn all(tree: &Tree, root: ElementId) -> Vec<ElementId> {
    let floating = tree.layers().iter().filter_map(Layer::element);
    let outermost = std::iter::once(root).chain(floating);
    let mut waiting: Vec<_> = outermost.filter(|id| tree.reachable(*id)).collect();
    waiting.reverse();
    let mut found = Vec::new();
    while let Some(id) = waiting.pop() {
        if let Some(element) = tree.get(id) {
            found.push(id);
            waiting.extend(element.children().iter().rev());
        }
    }
    found
}

/// What a person can do something with, now.
fn wanted(tree: &Tree, root: ElementId) -> Vec<ElementId> {
    let mut all = all(tree, root);
    all.retain(|id| focus::stop(tree, *id).is_some_and(|s| !s.disabled));
    all
}

/// Gestures that no key can stand in for.
fn gestures_alone(tree: &Tree, root: ElementId) -> Vec<Missed> {
    let mut missed = Vec::new();
    for id in all(tree, root) {
        let gestures = tree.get(id).map_or_default(Element::wants);
        // The way back from the edge is Back, and a pinch is for a picture that
        // has its own buttons; both are the component's to say.
        let asks = gestures.edge.is_none() && (gestures.across || gestures.down);
        if !(asks || gestures.menu) {
            continue;
        }
        let around = std::iter::successors(Some(id), |id| tree.get(*id)?.parent());
        let has = around.into_iter().any(|id| focus::stop(tree, id).is_some());
        if !has && focus::all_in(tree, id).is_empty() {
            let why = Why::GestureOnly;
            missed.push(Missed { element: id, why });
        }
    }
    missed
}

/// What on the screen cannot be worked with `alone`, and where the focus ring
/// shows when it should not, or does not when it should. The screen is laid out
/// in `viewport` as it goes, because what is scrolled to has to be there.
pub fn missed<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &mut Root<S, V, F>,
    alone: Alone,
    viewport: &Viewport,
    measure: &dyn Measure,
    now: Duration,
) -> Vec<Missed> {
    draw(root, viewport, measure);
    let Some(outermost) = root.element() else {
        return Vec::new();
    };
    let mut found = match alone {
        Alone::Touch => by_touch(root, viewport, measure, now),
        Alone::Keyboard | Alone::Remote => by_keys(root, alone, viewport, measure, now),
    };
    if alone != Alone::Touch {
        found.extend(gestures_alone(root.tree(), outermost));
    }
    found
}

fn draw<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &mut Root<S, V, F>,
    viewport: &Viewport,
    measure: &dyn Measure,
) {
    // Bringing something into view can bring rows, and those others.
    const FRAMES: u32 = 8;
    for _ in 0..FRAMES {
        root.lay_out(viewport, measure);
        root.take_changes();
        if !root.needs_frame() {
            break;
        }
    }
}

/// Goes everywhere the keys go, from everywhere they have been.
fn by_keys<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &mut Root<S, V, F>,
    alone: Alone,
    viewport: &Viewport,
    measure: &dyn Measure,
    now: Duration,
) -> Vec<Missed> {
    // More than this in one screen is a list, and its rows are all alike.
    const MOST: usize = 2_000;
    let remote = alone == Alone::Remote;
    let arrows = [Key::Up, Key::Down, Key::Left, Key::Right];
    let mut keys: Vec<_> = arrows.map(KeyEvent::down).to_vec();
    if remote {
        keys = keys.into_iter().map(KeyEvent::on_remote).collect();
    } else {
        let tab = KeyEvent::down(Key::Tab);
        keys.extend([tab, tab.with(Modifiers::SHIFT)]);
    }
    let before = root.focus();
    let outermost = root.element();
    let to_reach = outermost.map_or_default(|r| wanted(root.tree(), r));
    let mut missed = Vec::new();
    let mut been = HashSet::new();
    let mut waiting = Vec::new();
    // The first key, with the focus nowhere, or wherever the screen put it.
    let first = if remote { keys.first() } else { keys.last() };
    if before.is_none() {
        for key in first.into_iter().chain(keys.iter()) {
            let _ = root.input(&InputEvent::Key(*key), now);
            if root.focus().is_some() {
                break;
            }
        }
    }
    waiting.extend(root.focus());
    been.extend(root.focus());
    let mut open = root.tree().layers().len();
    while let Some(from) = waiting.pop().filter(|_| been.len() < MOST) {
        for key in &keys {
            if !root.set_focus(from) {
                break;
            }
            let _ = root.input(&InputEvent::Key(*key), now);
            let _ = root.input(&InputEvent::Key(key.up()), now);
            draw(root, viewport, measure);
            // Going out of a menu closes it, and the keys go elsewhere then.
            let now_open = root.tree().layers().len();
            if std::mem::replace(&mut open, now_open) != now_open {
                waiting = been.iter().copied().collect();
                waiting.extend(root.focus());
            }
            let Some(to) = root.focus() else {
                continue;
            };
            if been.insert(to) {
                waiting.push(to);
                if !root.interaction(to).ring {
                    let why = Why::NoRing;
                    missed.push(Missed { element: to, why });
                }
            }
        }
    }
    let live = |id: &ElementId| root.tree().get(*id).is_some() && root.tree().reachable(*id);
    let never = to_reach
        .into_iter()
        .filter(|id| !been.contains(id) && live(id));
    missed.extend(never.map(|element| Missed {
        element,
        why: Why::NotReached,
    }));
    match before {
        Some(before) => {
            root.set_focus(before);
        }
        None => root.blur(),
    }
    missed
}

/// Puts a finger on everything, and lifts it as if the system had taken it.
fn by_touch<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &mut Root<S, V, F>,
    viewport: &Viewport,
    measure: &dyn Measure,
    now: Duration,
) -> Vec<Missed> {
    let outermost = root.element();
    let mut to_reach = outermost.map_or_default(|r| wanted(root.tree(), r));
    // What only scrolls is under any finger that is on it.
    to_reach.retain(|id| root.tree().get(*id).is_some_and(|e| e.stop().is_some()));
    let mut missed = Vec::new();
    for element in to_reach {
        if root.tree().get(element).is_none() {
            continue;
        }
        root.bring_into_view(element);
        draw(root, viewport, measure);
        // What it holds may be pressed for itself, so there is to be a place on
        // it that is its own.
        let its_own = places(root.tree(), element, viewport)
            .into_iter()
            .find(|at| root.is_pressed_at(element, *at));
        let Some((x, y)) = its_own else {
            let why = Why::Covered;
            missed.push(Missed { element, why });
            continue;
        };
        let touch = |phase| {
            InputEvent::Pointer(PointerEvent {
                id: u64::MAX,
                kind: PointerKind::Touch,
                phase,
                x,
                y,
                pressure: None,
                with: Modifiers::NONE,
            })
        };
        let down = root.input(&touch(Phase::Down(Button::Primary)), now);
        let _ = root.input(&touch(Phase::Cancel), now);
        let had = root.set_focus(element);
        if root.modality() == Some(Modality::Touch) && root.interaction(element).ring {
            let why = Why::Ring;
            missed.push(Missed { element, why });
        }
        let presses = focus::stop(root.tree(), element).is_some_and(|s| s.presses);
        if !had || (presses && down == EventOutcome::Ignored) {
            let why = Why::NotReached;
            missed.push(Missed { element, why });
        }
    }
    root.blur();
    missed
}

/// Places on an element that are in the window: its middle, and a few around.
fn places(tree: &Tree, element: ElementId, viewport: &Viewport) -> Vec<(f64, f64)> {
    const PARTS: u32 = 8;
    let f = tree.in_window(element);
    let share = |i: u32| (f64::from(i) + 0.5) / f64::from(PARTS);
    let mut all = vec![(f.x + f.width / 2.0, f.y + f.height / 2.0)];
    for down in 0..PARTS {
        for across in 0..PARTS {
            all.push((f.x + f.width * share(across), f.y + f.height * share(down)));
        }
    }
    let seen = |(x, y): &(f64, f64)| {
        let tall = viewport.height.unwrap_or(f64::INFINITY);
        (0.0..viewport.width).contains(x) && (0.0..tall).contains(y)
    };
    all.retain(seen);
    all
}
