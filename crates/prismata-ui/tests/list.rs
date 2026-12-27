//! Long lists (F-08, design 05 §4.4): only the rows in view are there, and what
//! is in view never moves by itself.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    reason = "tests fail loudly, on exact values"
)]

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use prismata_ui::audit::audit;
use prismata_ui::basic::{column, mark, on_press, text};
use prismata_ui::layout::Surface;
use prismata_ui::list::list;
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Change, ElementId, EventOutcome, Guard, Measure, OnPanic, Room, Root, Space, Theme,
    View, ViewEvent, Viewport, Words,
};

/// Every letter is 10 wide and every line 20 tall; lines break anywhere.
struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, room: Room, _: &Theme) -> Words {
        let whole = words.chars().count() as f64 * 10.0;
        let limit = match room {
            Room::Widest => f64::INFINITY,
            Room::Narrowest => 10.0,
            Room::Within(w) => w.max(10.0),
        };
        Words {
            width: whole.min(limit),
            height: (whole / limit).ceil().max(1.0) * 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

const WINDOW: Viewport = Viewport {
    width: 400.0,
    height: Some(600.0),
};

/// How tall the row with this number is.
fn tall(id: u64) -> f64 {
    20.0 + (id * 37 % 90) as f64
}

#[derive(Debug, Default)]
struct State {
    ids: Vec<u64>,
    pressed: Vec<u64>,
}

type Page = Root<State, AnyView<State>, Box<dyn FnMut(&mut State) -> AnyView<State>>>;

/// A list of rows as tall as their numbers say. `asked` counts descriptions.
fn page(ids: Vec<u64>, asked: &Rc<Cell<usize>>) -> Page {
    let asked = Rc::clone(asked);
    let describe = move |s: &mut State| {
        let asked = Rc::clone(&asked);
        let rows = list(s.ids.len(), 50.0, move |s: &State, i| {
            asked.set(asked.get() + 1);
            let id = s.ids[i];
            on_press(column((mark(tall(id)),)), move |s: &mut State| {
                s.pressed.push(id);
            })
        });
        column((rows.key(|s: &State, i| s.ids[i]).gap(Space::Xs),)).any()
    };
    let state = State {
        ids,
        ..State::default()
    };
    let mut root: Page = Root::new(state, Box::new(describe), Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    root
}

fn the_list<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(root: &Root<S, V, F>) -> ElementId {
    let mut waiting: Vec<_> = root.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let e = root.tree().get(id).expect("it lives");
        if matches!(e.kind(), Kind::Rows(_)) {
            return id;
        }
        waiting.extend(e.children());
    }
    panic!("no list")
}

/// The rows that are in view: their number, where they start, and the element.
fn seen(root: &Page) -> BTreeMap<u64, (f64, ElementId)> {
    let id = the_list(root);
    let height = root.tree().get(id).expect("it lives").frame().height;
    rows(root)
        .into_iter()
        .filter(|(id, (y, _))| *y < height && y + tall(*id) > 0.0)
        .collect()
}

/// All the rows there are. A row's height tells which it is, with its place.
fn rows(root: &Page) -> BTreeMap<u64, (f64, ElementId)> {
    let list = root.tree().get(the_list(root)).expect("it lives");
    let there = list.children().iter().map(|c| {
        let row = root.tree().get(*c).expect("it lives");
        let id = row.path().last().expect("a key").0;
        assert_eq!(row.frame().height, tall(id));
        (id, (row.frame().y, *c))
    });
    there.collect()
}

/// What is in view has no hole in it, and is in order.
fn whole(root: &Page) {
    let list = the_list(root);
    let s = root.scrolled(list).expect("a list");
    let there = rows(root);
    let order: Vec<_> = root
        .state()
        .ids
        .iter()
        .filter(|i| there.contains_key(*i))
        .collect();
    let near = |a: f64, b: f64| (a - b).abs() < 0.01;
    let mut covered = Vec::new();
    for pair in order.windows(2) {
        let (a, b) = (there[pair[0]].0, there[pair[1]].0);
        if a + tall(*pair[0]) + 8.0 > 0.0 && b < s.room {
            assert!(near(a + tall(*pair[0]) + 8.0, b), "{pair:?}: {a} {b}");
        }
        covered.push(a);
    }
    let first = seen(root)
        .into_values()
        .map(|(y, _)| y)
        .fold(f64::INFINITY, f64::min);
    let end = seen(root)
        .into_iter()
        .map(|(i, (y, _))| y + tall(i))
        .fold(0.0, f64::max);
    assert!(
        first <= 8.0 && (s.down > 0.0 || near(first, 0.0)),
        "{first} {s:?}"
    );
    assert!(end >= s.room - 8.01 || near(s.down + s.room, s.whole) || s.whole < s.room);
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

#[test]
fn a_million_rows_cost_what_is_in_view() {
    let asked = Rc::default();
    let mut root = page((0..1_000_000).collect(), &asked);
    let list = the_list(&root);
    // 600 points of rows, half a screen more, and what was looked for.
    assert!(
        root.tree().len() < 90 && asked.get() < 60,
        "{} {asked:?}",
        root.tree().len()
    );
    whole(&root);
    // Far away, and all the way down.
    for by in [1.0e6, 3.0e7, 1.0e9, -1.0e9] {
        root.scroll(list, by);
        root.lay_out(&WINDOW, &Type);
        whole(&root);
        assert!(root.tree().len() < 90, "{}", root.tree().len());
    }
    assert_eq!(root.scrolled(list).expect("a list").down, 0.0);
    root.scroll(list, 1.0e9);
    root.lay_out(&WINDOW, &Type);
    let end = seen(&root)[&999_999].0 + tall(999_999);
    assert!((end - 600.0).abs() < 0.01, "{end}");
    assert!(asked.get() < 400, "{asked:?}");
}

#[test]
fn a_scroll_moves_what_is_in_view_by_exactly_that_much() {
    let (mut common, mut past) = (0, 0);
    for seed in 0..60 {
        let mut dice = Dice(seed);
        let mut root = page((0..2000).collect(), &Rc::default());
        let list = the_list(&root);
        for _ in 0..60 {
            let by =
                [30.0, 200.0, 900.0, 4000.0][dice.roll(4)] * (dice.roll(200) as f64 / 100.0 - 0.9);
            let before = seen(&root);
            let at = root.scrolled(list).expect("a list").down;
            let went = root.scroll(list, by);
            assert!(went == 0.0 || (went > 0.0) == (by > 0.0));
            assert!(went.abs() <= by.abs() + 0.001);
            past += usize::from(went.abs() < by.abs() - 1.0);
            root.lay_out(&WINDOW, &Type);
            whole(&root);
            for (id, (y, element)) in seen(&root) {
                if let Some((was, same)) = before.get(&id) {
                    assert!(
                        (y - (was - went)).abs() < 0.01,
                        "seed {seed}: {id} {was} {went} {y}"
                    );
                    assert_eq!(element, *same, "a row in view keeps its elements");
                    common += 1;
                }
            }
            assert!(at >= 0.0);
        }
    }
    assert!(common > 5000 && past > 20, "{common} {past}");
}

/// Rows arrive, leave and change places all over, and those in view stay where
/// they are, on the elements they had.
#[test]
fn what_is_in_view_stays_when_rows_come_and_go() {
    let mut held = 0;
    for seed in 0..150 {
        let mut dice = Dice(seed);
        let mut next = 10_000;
        let mut root = page((0..600).collect(), &Rc::default());
        let list = the_list(&root);
        for _ in 0..12 {
            root.scroll(list, dice.roll(6000) as f64 - 2000.0);
            root.lay_out(&WINDOW, &Type);
            let before = seen(&root);
            let top = before
                .iter()
                .min_by(|a, b| a.1.0.total_cmp(&b.1.0))
                .map(|(id, _)| *id);
            let top = top.expect("a row");
            let at = root
                .state()
                .ids
                .iter()
                .position(|i| *i == top)
                .expect("there");
            let what = dice.roll(3);
            let many = 1 + dice.roll(40);
            root.update(|s| match what {
                // Before what is in view.
                0 => {
                    let place = dice.roll(at + 1);
                    let new: Vec<_> = (0..many as u64).map(|i| next + i).collect();
                    s.ids.splice(place..place, new);
                }
                1 => {
                    let from = at.saturating_sub(many);
                    s.ids.drain(from..at);
                }
                // The row at the top itself, or what is after it.
                _ => {
                    s.ids.remove(at);
                }
            });
            next += many as u64;
            root.lay_out(&WINDOW, &Type);
            whole(&root);
            let s = root.scrolled(list).expect("a list");
            // At either end there is not enough to stay for.
            let end = s.down < 1.0 || s.down + s.room > s.whole - 1.0;
            for (id, (y, element)) in seen(&root) {
                if let Some((was, same)) = before.get(&id) {
                    assert!(
                        end || (y - was).abs() < 0.01,
                        "seed {seed} {what}: {id} {was} {y}"
                    );
                    assert_eq!(element, *same);
                    held += usize::from(!end);
                }
            }
        }
    }
    assert!(held > 5000, "{held}");
}

/// Numbers whose rows are 20 tall, and two whose rows are 109.
const SHORT: u64 = 90;
const TALL: [u64; 2] = [17, 107];

/// The end is the end, though the last rows are nothing like the others.
#[test]
fn the_end_is_reached_though_the_last_rows_are_taller() {
    let short = (1..1000).map(|i| i * SHORT);
    let tall_ones = (0..12).map(|i| TALL[0] + 90 * i);
    let mut root = page(short.chain(tall_ones).collect(), &Rc::default());
    let list = the_list(&root);
    root.scroll(list, 1.0e9);
    root.lay_out(&WINDOW, &Type);
    whole(&root);
    let end = TALL[0] + 90 * 11;
    assert!((seen(&root)[&end].0 + tall(end) - 600.0).abs() < 0.01);
}

/// Near the start what is above has to be as tall as it was, or there would not
/// be enough of it.
#[test]
fn a_row_leaves_near_the_start_and_the_next_stays() {
    let ids = TALL.into_iter().chain((1..500).map(|i| i * SHORT));
    let mut root = page(ids.collect(), &Rc::default());
    let list = the_list(&root);
    root.scroll(list, 109.0 + 8.0 + 30.0);
    root.lay_out(&WINDOW, &Type);
    let was = seen(&root)[&SHORT].0;
    assert_eq!(was, 109.0 + 8.0 - 30.0);
    root.update(|s| {
        s.ids.remove(1);
    });
    root.lay_out(&WINDOW, &Type);
    assert_eq!(seen(&root)[&SHORT].0, was);
}

/// Heights that were measured at another width say nothing any more.
#[test]
fn a_turned_window_measures_rows_anew() {
    let describe = |(): &mut ()| column((list(100, 20.0, |(): &(), _| text("x".repeat(60))),));
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    let list = the_list(&root);
    for _ in 0..20 {
        root.scroll(list, 250.0);
        root.lay_out(&WINDOW, &Type);
    }
    assert_eq!(root.scrolled(list).expect("a list").whole, 100.0 * 40.0);
    let narrow = Viewport {
        width: 200.0,
        ..WINDOW
    };
    root.lay_out(&narrow, &Type);
    assert_eq!(root.scrolled(list).expect("a list").whole, 100.0 * 60.0);
}

#[test]
fn a_row_that_was_never_seen_can_be_brought_into_view() {
    for seed in 0..80 {
        let mut dice = Dice(seed);
        let mut root = page((0..5000).collect(), &Rc::default());
        let list = the_list(&root);
        for _ in 0..10 {
            let row = dice.roll(5000);
            root.reveal(list, row);
            root.lay_out(&WINDOW, &Type);
            whole(&root);
            let (y, _) = seen(&root)[&(row as u64)];
            assert!(
                y >= -0.01 && y + tall(row as u64) <= 600.01,
                "seed {seed}: {row} {y}"
            );
            // One that is in view already does not move anything.
            let was = root.scrolled(list);
            root.reveal(list, row);
            root.lay_out(&WINDOW, &Type);
            assert_eq!(root.scrolled(list), was);
        }
    }
}

#[test]
fn the_row_with_the_focus_stays_while_it_is_out_of_view() {
    let mut root = page((0..5000).collect(), &Rc::default());
    let list = the_list(&root);
    let (_, element) = rows(&root)[&3];
    root.keep_row(list, Some(3));
    for by in [3000.0, 90_000.0, -40_000.0] {
        root.scroll(list, by);
        root.lay_out(&WINDOW, &Type);
        whole(&root);
        assert_eq!(rows(&root)[&3].1, element);
    }
    // Also when rows arrive before it, and it hears events there.
    root.update(|s| {
        s.ids.splice(0..0, 20_000..20_010);
    });
    root.lay_out(&WINDOW, &Type);
    assert_eq!(rows(&root)[&3].1, element);
    assert_eq!(root.send(element, ViewEvent::Press), EventOutcome::Handled);
    assert_eq!(root.state().pressed, [3]);
    // Once it is let go it leaves with the others.
    root.keep_row(list, None);
    root.lay_out(&WINDOW, &Type);
    assert!(!rows(&root).contains_key(&3) && root.tree().get(element).is_none());
}

#[test]
fn a_small_scroll_lays_nothing_out() {
    let asked = Rc::default();
    let mut root = page((0..5000).collect(), &asked);
    let list = the_list(&root);
    root.take_changes();
    let before = asked.get();
    assert_eq!(root.scroll(list, 40.0), 40.0);
    root.lay_out(&WINDOW, &Type);
    let changes = root.take_changes();
    assert!(!changes.is_empty() && asked.get() == before);
    for (id, what) in changes {
        assert_eq!(what, Change::PAINT.and(Change::ACCESS));
        assert_eq!(root.tree().get(id).expect("it lives").parent(), Some(list));
    }
    // And at rest, nothing at all is done.
    root.refresh();
    root.lay_out(&WINDOW, &Type);
    assert_eq!(root.take_changes(), []);
}

/// A narrower window breaks lines in every row, and the row at the top is still
/// at the top.
#[test]
fn the_row_at_the_top_stays_when_the_window_is_turned() {
    let describe = |(): &mut ()| {
        column((list(4000, 20.0, |(): &(), i| {
            text("x".repeat(20 + i * 13 % 60))
        }),))
    };
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    let list = the_list(&root);
    let top = |root: &Root<(), _, _>| {
        let tree = root.tree();
        let rows = tree
            .get(list)
            .expect("it lives")
            .children()
            .iter()
            .map(|c| {
                let row = tree.get(*c).expect("it lives");
                (
                    row.frame().y,
                    row.path().last().expect("a key").0,
                    row.frame().height,
                )
            });
        rows.filter(|(y, _, tall)| y + tall > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id, _)| id)
    };
    root.scroll(list, 9000.0);
    root.lay_out(&WINDOW, &Type);
    let was = top(&root);
    for width in [200.0, 900.0, 120.0, 400.0] {
        let window = Viewport { width, ..WINDOW };
        root.lay_out(&window, &Type);
        assert_eq!(top(&root), was, "{width}");
    }
}

#[test]
fn a_list_on_a_surface_keeps_the_floors_and_leaves_with_it() {
    let describe = |open: &mut bool| {
        let corner = 28.0;
        let card = |rows| {
            column((text("Title"), rows)).surface(Surface {
                corner,
                small: false,
                ..Surface::default()
            })
        };
        let row = |_: &bool, i: usize| {
            column((text(format!("row {i}")),)).surface(Surface {
                corner: 12.0,
                small: false,
                ..Surface::default()
            })
        };
        column(open.then(|| card(list(3000, 50.0, row)).grow()))
    };
    let mut root = Root::new(true, describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    let list = the_list(&root);
    for by in [0.0, 333.0, 1.0e6] {
        root.scroll(list, by);
        root.lay_out(&WINDOW, &Type);
        assert_eq!(audit(root.tree(), root.element().expect("a screen")), []);
        let tree = root.tree();
        let rows = tree.get(list).expect("it lives").children();
        let at = |id: &ElementId| tree.get(*id).expect("it lives").frame();
        for pair in rows.windows(2) {
            // Two surfaces are core's floor apart (S-7).
            assert_eq!(at(&pair[1]).y - at(&pair[0]).y - at(&pair[0]).height, 16.0);
        }
        assert!(at(&list).height < 600.0 && rows.len() < 40);
    }
    root.update(|open| *open = false);
    assert_eq!(root.tree().len(), 1);
}

#[test]
fn no_list_is_too_short_or_too_odd() {
    let asked = Rc::default();
    for ids in [vec![], vec![7], vec![7, 7, 7], (0..5).collect()] {
        let count = ids.len();
        let mut root = page(ids, &asked);
        let list = the_list(&root);
        for by in [100.0, -100.0, f64::NAN, f64::INFINITY] {
            assert_eq!(root.scroll(list, by), 0.0);
        }
        root.reveal(list, 99);
        root.keep_row(list, Some(99));
        root.lay_out(&WINDOW, &Type);
        let there = root.tree().get(list).expect("it lives").children().len();
        assert_eq!(there, count);
        root.update(|s| s.ids.clear());
        root.lay_out(&WINDOW, &Type);
        assert_eq!(root.tree().len(), 2);
    }
    // Rows thinner than a hair do not all come at once.
    let describe = |(): &mut ()| column((list(100_000, f64::NAN, |(): &(), _| mark(0.01)),));
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.lay_out(&WINDOW, &Type);
    assert!(root.tree().len() <= 1002, "{}", root.tree().len());
}
