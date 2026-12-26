//! The comparison of two descriptions (F-08): from any screen to any other, the
//! elements end as they would be if the second had been the first.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests fail loudly"
)]

use std::collections::{HashMap, HashSet};

use prismata_ui::basic::{column, keyed, on_press, text};
use prismata_ui::tree::{Kind, Tree};
use prismata_ui::{
    AnyView, Change, ElementId, EventOutcome, Guard, OnPanic, Root, View, ViewEvent, ViewId,
};

/// A screen, as plain data.
#[derive(Debug, Clone, PartialEq)]
enum Desc {
    Words(u64),
    Row(Vec<Desc>),
    /// Told apart by key.
    List(Vec<(u64, Desc)>),
    Maybe(Option<Box<Desc>>),
    /// Adds its number to the count when it is pressed.
    Press(u64, Box<Desc>),
}

#[derive(Debug, Default)]
struct State {
    screen: Option<Desc>,
    pressed: Vec<u64>,
}

fn view(desc: &Desc) -> AnyView<State> {
    match desc {
        Desc::Words(n) => text(n.to_string()).any(),
        Desc::Row(all) => column(all.iter().map(view).collect::<Vec<_>>()).any(),
        Desc::List(all) => keyed(all.iter().map(|(k, d)| (*k, view(d)))).any(),
        Desc::Maybe(one) => column(one.as_deref().map(view)).any(),
        Desc::Press(n, inside) => {
            let n = *n;
            on_press(view(inside), move |s: &mut State| s.pressed.push(n)).any()
        }
    }
}

fn show(state: &mut State) -> AnyView<State> {
    view(state.screen.as_ref().unwrap_or(&Desc::Words(0)))
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

fn screen(desc: Desc) -> Screen {
    let state = State {
        screen: Some(desc),
        ..State::default()
    };
    Root::new(state, show, Guard::new(OnPanic::Propagate))
}

/// Numbers from a seed, the same on every machine (`SplitMix64`).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (z ^ (z >> 31)) % sides
    }

    fn desc(&mut self, deep: u32) -> Desc {
        let kinds = if deep == 0 { 1 } else { 6 };
        match self.roll(kinds) {
            2 => Desc::Row(self.some(deep, Self::desc)),
            3 => {
                let mut key = HashSet::new();
                let mut all = self.some(deep, |d, deep| (d.roll(7), d.desc(deep)));
                all.retain(|(k, _)| key.insert(*k));
                Desc::List(all)
            }
            4 => Desc::Maybe(
                (self.roll(2) == 0).then(|| Box::new(self.desc(deep.saturating_sub(1)))),
            ),
            5 => Desc::Press(self.roll(100), Box::new(self.desc(deep.saturating_sub(1)))),
            _ => Desc::Words(self.roll(4)),
        }
    }

    fn some<T>(&mut self, deep: u32, mut one: impl FnMut(&mut Self, u32) -> T) -> Vec<T> {
        (0..self.roll(5))
            .map(|_| one(self, deep.saturating_sub(1)))
            .collect()
    }

    /// The same screen with something changed: what an application really does.
    fn near(&mut self, desc: &Desc) -> Desc {
        if self.roll(6) == 0 {
            return self.desc(2);
        }
        match desc {
            Desc::Row(all) if !all.is_empty() => {
                let mut all = all.clone();
                let at = self.at(all.len());
                match self.roll(4) {
                    0 => drop(all.remove(at)),
                    1 => all.insert(at, self.desc(1)),
                    _ => all[at] = self.near(&all[at]),
                }
                Desc::Row(all)
            }
            Desc::List(all) if !all.is_empty() => {
                let mut all = all.clone();
                let (a, b) = (self.at(all.len()), self.at(all.len()));
                match self.roll(3) {
                    0 => all.swap(a, b),
                    1 => drop(all.remove(a)),
                    _ => all[a].1 = self.near(&all[a].1),
                }
                Desc::List(all)
            }
            Desc::Press(n, inside) => Desc::Press(*n, Box::new(self.near(inside))),
            Desc::Maybe(Some(inside)) => Desc::Maybe(Some(Box::new(self.near(inside)))),
            other => other.clone(),
        }
    }

    fn at(&mut self, len: usize) -> usize {
        usize::try_from(self.roll(len as u64)).expect("a place")
    }
}

/// What is shown: the kind and the way to the view, with what is inside.
#[derive(Debug, PartialEq)]
struct Seen(Kind, Vec<ViewId>, Vec<Seen>);

/// Reads the tree, and checks that each element knows its parent.
fn seen(tree: &Tree, id: ElementId, parent: Option<ElementId>) -> Seen {
    let e = tree.get(id).expect("a child that lives");
    assert_eq!(e.parent(), parent, "who holds it");
    let inside = e
        .children()
        .iter()
        .map(|c| seen(tree, *c, Some(id)))
        .collect();
    Seen(e.kind().clone(), e.path().to_vec(), inside)
}

fn all(tree: &Tree, from: ElementId) -> Vec<ElementId> {
    let mut out = vec![from];
    let mut at = 0;
    while let Some(id) = out.get(at).copied() {
        out.extend(tree.get(id).expect("it lives").children());
        at = usize::saturating_add(at, 1);
    }
    out
}

fn root(s: &Screen) -> ElementId {
    s.element().expect("a screen")
}

fn read(s: &Screen) -> Seen {
    seen(s.tree(), root(s), None)
}

#[test]
fn from_any_screen_to_any_other_the_elements_are_the_second_s() {
    let mut replaced = 0;
    for seed in 0..4000 {
        let mut dice = Dice(seed);
        let first = dice.desc(4);
        let mut live = screen(first.clone());
        let mut now = first;
        for step in 0..6 {
            now = if step % 3 == 2 {
                dice.desc(4)
            } else {
                dice.near(&now)
            };
            let before = live.element();
            live.update(|s| s.screen = Some(now.clone()));
            replaced += u32::from(before != live.element());
            let fresh = screen(now.clone());
            assert_eq!(
                read(&live),
                read(&fresh),
                "seed {seed}, step {step}: {now:?}"
            );
            // Nothing is left behind.
            assert_eq!(
                live.tree().len(),
                all(live.tree(), root(&live)).len(),
                "seed {seed}"
            );
        }
    }
    assert!(
        replaced > 1000,
        "the screens were too much alike: {replaced}"
    );
}

#[test]
fn the_same_screen_again_writes_nothing() {
    for seed in 0..2000 {
        let mut s = screen(Dice(seed).desc(4));
        s.take_changes();
        let writes = s.tree().writes();
        s.refresh();
        assert_eq!(s.tree().writes(), writes, "seed {seed}");
        assert_eq!(s.take_changes(), []);
    }
}

/// A renderer that repaints only what it is told of has to end with the right
/// picture, so every difference must be among the changes.
#[test]
fn every_difference_is_among_the_changes_and_only_once() {
    for seed in 0..3000 {
        let mut dice = Dice(seed);
        let first = dice.desc(4);
        let second = dice.near(&first);
        let mut s = screen(first);
        let copy = |s: &Screen| -> HashMap<ElementId, (Kind, Vec<ElementId>)> {
            all(s.tree(), root(s))
                .into_iter()
                .map(|id| {
                    let e = s.tree().get(id).expect("it lives");
                    (id, (e.kind().clone(), e.children().to_vec()))
                })
                .collect()
        };
        assert_eq!(s.take_changes().len(), s.tree().len(), "all of it is new");
        let before = copy(&s);
        s.update(|s| s.screen = Some(second));
        let after = copy(&s);
        let told = s.take_changes();
        let once: HashSet<_> = told.iter().map(|(id, _)| *id).collect();
        assert_eq!(once.len(), told.len(), "seed {seed}: told twice");
        for (id, now) in &after {
            if before.get(id) != Some(now) {
                assert!(once.contains(id), "seed {seed}: {id:?} is not told");
            }
        }
        assert!(
            told.iter()
                .all(|(id, what)| after.contains_key(id) && !what.is_none())
        );
        assert_eq!(s.take_changes(), [], "seed {seed}: told again");
    }
}

#[test]
fn a_press_reaches_the_innermost_view_that_wants_it() {
    /// The innermost press around each word, in the order of the tree.
    fn wants(desc: &Desc, around: Option<u64>, out: &mut Vec<Option<u64>>) {
        match desc {
            Desc::Words(_) => out.push(around),
            Desc::Row(all) => all.iter().for_each(|d| wants(d, around, out)),
            Desc::List(all) => all.iter().for_each(|(_, d)| wants(d, around, out)),
            Desc::Maybe(one) => one.iter().for_each(|d| wants(d, around, out)),
            Desc::Press(n, inside) => wants(inside, Some(*n), out),
        }
    }
    fn words(tree: &Tree, id: ElementId, out: &mut Vec<ElementId>) {
        let e = tree.get(id).expect("it lives");
        if matches!(e.kind(), Kind::Text(..)) {
            out.push(id);
        }
        e.children().iter().for_each(|c| words(tree, *c, out));
    }
    let mut heard = 0;
    for seed in 0..1500 {
        let mut dice = Dice(seed);
        let desc = dice.desc(4);
        let desc = dice.near(&desc);
        let mut s = screen(dice.desc(3));
        s.update(|s| s.screen = Some(desc.clone()));
        let (mut want, mut at) = (Vec::new(), Vec::new());
        wants(&desc, None, &mut want);
        words(s.tree(), root(&s), &mut at);
        assert_eq!(want.len(), at.len());
        for (id, want) in at.into_iter().zip(want) {
            s.update(|s| s.pressed.clear());
            let outcome = s.send(id, ViewEvent::Press);
            assert_eq!(
                s.state().pressed,
                want.into_iter().collect::<Vec<_>>(),
                "seed {seed}"
            );
            assert_eq!(outcome == EventOutcome::Handled, want.is_some());
            heard += u32::from(want.is_some());
        }
    }
    assert!(heard > 500, "{heard}");
}

fn list(keys: &[u64]) -> Desc {
    Desc::List(keys.iter().map(|k| (*k, Desc::Words(*k))).collect())
}

#[test]
fn a_row_keeps_its_element_wherever_it_moves_and_a_new_one_never_takes_its_name() {
    let mut s = screen(list(&[1, 2, 3, 4]));
    let by_key = |s: &Screen| -> HashMap<ViewId, ElementId> {
        let e = s.tree().get(root(s)).expect("a list");
        let key = |c: &ElementId| s.tree().get(*c).expect("a row").path()[0];
        e.children().iter().map(|c| (key(c), *c)).collect()
    };
    let first = by_key(&s);
    s.update(|s| s.screen = Some(list(&[4, 9, 2, 1])));
    let then = by_key(&s);
    for key in [1, 2, 4].map(ViewId) {
        assert_eq!(first[&key], then[&key], "{key:?}");
    }
    // The third row is gone, its place is taken, and its old name is nobody's.
    let gone = first[&ViewId(3)];
    assert!(s.tree().get(gone).is_none());
    assert!(!then.values().any(|id| *id == gone));
    assert_eq!(s.send(gone, ViewEvent::Press), EventOutcome::Ignored);
}

#[test]
fn a_change_is_told_as_what_it_is_and_nothing_beside_it() {
    let row = |n| Desc::Row(vec![Desc::Words(1), Desc::Row(vec![Desc::Words(n)])]);
    let mut s = screen(row(2));
    s.take_changes();
    s.update(|s| s.screen = Some(row(3)));
    let changes = s.take_changes();
    let [(id, what)] = changes.as_slice() else {
        panic!("{changes:?}");
    };
    assert_eq!(
        s.tree().get(*id).expect("it lives").kind(),
        &Kind::Text("3".into(), prismata_ui::Type::default())
    );
    assert!(what.has(Change::LAYOUT.and(Change::PAINT)) && what.has(Change::ACCESS));
}

// ---------------------------------------------------------------- panics

struct Shaky {
    count: u32,
    fails: &'static str,
}

type Fragile = Root<Shaky, AnyView<Shaky>, fn(&mut Shaky) -> AnyView<Shaky>>;

/// A view that panics while it is compared or built, on demand.
struct Trap(&'static str);

impl View<Shaky> for Trap {
    type Memo = ();
    fn build(&self, s: &Shaky, cx: &mut prismata_ui::BuildCx<'_>) -> (ElementId, ()) {
        assert!(
            s.fails != "build" || self.0 == "calm",
            "it will not be built"
        );
        View::<Shaky>::build(&text("trap"), s, cx)
    }
    fn rebuild(
        &self,
        _: &Self,
        s: &Shaky,
        (): &mut (),
        _: &mut prismata_ui::BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        assert!(
            !["compare", "build"].contains(&s.fails),
            "it will not be compared"
        );
        element
    }
    fn teardown(&self, (): &mut (), cx: &mut prismata_ui::BuildCx<'_>, element: ElementId) {
        cx.remove(element);
    }
    fn event(&self, (): &mut (), _: &[ViewId], _: ViewEvent, _: &mut Shaky) -> EventOutcome {
        EventOutcome::Ignored
    }
}

fn shaky(s: &mut Shaky) -> AnyView<Shaky> {
    assert!(s.fails != "describe", "it will not be described");
    let press = |s: &mut Shaky| {
        s.count = s.count.saturating_add(1);
        assert!(s.fails != "press", "it will not be pressed");
    };
    let trap = Trap(if s.fails == "build" { "wild" } else { "calm" });
    column((
        text(s.count.to_string()),
        on_press(text("add"), press),
        trap,
    ))
    .any()
}

#[test]
fn a_panic_of_the_application_s_leaves_the_last_good_screen_and_is_reported() {
    let said = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    // What a contained panic prints is not wanted among the results.
    std::panic::set_hook(Box::new(|_| {}));
    let words = |s: &Fragile| {
        let root = s.element().expect("a screen");
        let all = all(s.tree(), root);
        assert_eq!(all.len(), s.tree().len());
        all.iter()
            .filter_map(|id| match s.tree().get(*id)?.kind() {
                Kind::Text(words, _) => Some(words.clone()),
                Kind::Group(_) | Kind::Mark(_) | Kind::Scroll(_) | Kind::Rows(_) => None,
            })
            .collect::<Vec<_>>()
    };
    let to = std::rc::Rc::clone(&said);
    let guard = Guard::new(OnPanic::Contain).reporting(move |w| to.borrow_mut().push(w.to_owned()));
    let start = Shaky {
        count: 0,
        fails: "",
    };
    let mut s: Fragile = Root::new(start, shaky, guard);
    assert_eq!(words(&s), ["0", "add", "trap"]);

    s.update(|s| (s.count, s.fails) = (5, "describe"));
    assert_eq!(words(&s), ["0", "add", "trap"], "as it was");
    s.update(|s| (s.count, s.fails) = (6, "compare"));
    assert_eq!(words(&s), ["6", "add", "trap"], "made anew");
    s.update(|s| (s.count, s.fails) = (7, "build"));
    assert_eq!(
        words(&s),
        ["6", "add", "trap"],
        "the last that could be built"
    );
    s.update(|s| (s.count, s.fails) = (8, "press"));
    let add = s
        .tree()
        .get(s.element().expect("a screen"))
        .expect("it lives")
        .children()[1];
    assert_eq!(s.send(add, ViewEvent::Press), EventOutcome::Handled);
    assert_eq!(words(&s), ["9", "add", "trap"], "it goes on");
    s.update(|_| panic!("it will not be changed"));
    assert_eq!(words(&s), ["9", "add", "trap"]);
    let _ = std::panic::take_hook();
    let said = said.borrow();
    for one in ["described", "compared", "built", "pressed", "changed"] {
        assert!(said.iter().any(|w| w.ends_with(one)), "{one}: {said:?}");
    }
}

#[test]
fn a_panic_reaches_the_developer_where_that_is_the_policy() {
    let start = Shaky {
        count: 0,
        fails: "",
    };
    let mut s = Root::new(start, shaky, Guard::new(OnPanic::Propagate));
    let through = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        s.update(|s| s.fails = "describe");
    }));
    assert!(through.is_err());
}
