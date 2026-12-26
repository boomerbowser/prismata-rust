//! Layout, and core's spacing floors (F-08, `verify-floors`): whatever room a
//! layout asks for, what comes out keeps every floor, measured by the audit.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    clippy::cast_precision_loss,
    reason = "tests fail loudly, on exact values"
)]

use std::cell::Cell;
use std::collections::HashMap;

use prismata_core::preferences::Density;
use prismata_ui::audit::audit;
use prismata_ui::basic::{column, mark, row, text};
use prismata_ui::layout::{Align, Frame, Justify, Surface};
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Change, ElementId, Floors, Guard, Measure, Metrics, OnPanic, Room, Root, Space, View,
    Words,
};

/// Every letter is half as wide as a line is tall, and lines break at spaces.
#[derive(Default)]
struct Type {
    asked: Cell<u32>,
}

const LINE: f64 = 20.0;

impl Measure for Type {
    fn words(&self, words: &str, room: Room) -> Words {
        self.asked.set(self.asked.get() + 1);
        let wide = |w: &str| w.chars().count() as f64 * LINE / 2.0;
        let limit = match room {
            Room::Widest => f64::INFINITY,
            Room::Narrowest => 0.0,
            Room::Within(w) => w,
        };
        let (mut lines, mut now, mut widest) = (1.0, 0.0, 0.0_f64);
        for word in words.split(' ') {
            let space = if now > 0.0 { LINE / 2.0 } else { 0.0 };
            if now > 0.0 && now + space + wide(word) > limit {
                lines += 1.0;
                now = wide(word);
            } else {
                now += space + wide(word);
            }
            widest = widest.max(now);
        }
        Words {
            width: widest,
            height: lines * LINE,
            above: 3.0,
            below: 3.0,
        }
    }
}

fn metrics(density: Density, text_scale: f64) -> Metrics {
    Metrics {
        width: 4000.0,
        height: None,
        density,
        text_scale,
        right_to_left: false,
    }
}

const COMFORTABLE: Density = Density::Comfortable;

#[derive(Debug, Clone, PartialEq)]
enum Desc {
    Words(usize),
    Mark(f64),
    Group(Vec<Desc>, Look),
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Look {
    across: bool,
    gap: Space,
    inline: Space,
    block: Space,
    align: Align,
    corner: Option<f64>,
    small: bool,
}

fn view(desc: &Desc) -> AnyView<Desc> {
    match desc {
        Desc::Words(n) => text(vec!["word"; *n].join(" ")).any(),
        Desc::Mark(size) => mark(*size).any(),
        Desc::Group(all, look) => {
            let all: Vec<_> = all.iter().map(view).collect();
            let group = if look.across { row(all) } else { column(all) };
            let group = group
                .gap(look.gap)
                .padding(look.inline, look.block)
                .align(look.align);
            match look.corner {
                Some(corner) => group
                    .surface(Surface {
                        corner,
                        small: look.small,
                    })
                    .any(),
                None => group.any(),
            }
        }
    }
}

type Screen = Root<Desc, AnyView<Desc>, fn(&mut Desc) -> AnyView<Desc>>;

fn screen(desc: Desc) -> Screen {
    Root::new(desc, |d| view(d), Guard::new(OnPanic::Propagate))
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

    fn look(&mut self, surface: bool) -> Look {
        // Mostly too little, which is what the floors are for.
        let mut space = || Space::ALL[self.roll(8).min(self.roll(8))];
        let (gap, inline, block) = (space(), space(), space());
        Look {
            across: self.roll(2) == 0,
            gap,
            inline,
            block,
            align: [Align::Start, Align::Center, Align::End, Align::Stretch][self.roll(4)],
            corner: surface.then(|| [0.0, 8.0, 18.0, 28.0, 40.0][self.roll(5)]),
            small: self.roll(3) == 0,
        }
    }

    fn desc(&mut self, deep: usize) -> Desc {
        match self.roll(if deep == 0 { 3 } else { 7 }) {
            0 | 1 => Desc::Words(self.roll(4)),
            2 => Desc::Mark([16.0, 18.0, 24.0][self.roll(3)]),
            n => self.group(deep, n > 4),
        }
    }

    fn group(&mut self, deep: usize, surface: bool) -> Desc {
        let look = self.look(surface);
        Desc::Group(
            (0..=self.roll(4)).map(|_| self.desc(deep - 1)).collect(),
            look,
        )
    }

    fn near(&mut self, desc: &Desc) -> Desc {
        match desc {
            Desc::Group(all, look) => {
                let mut all = all.clone();
                let mut look = *look;
                let at = self.roll(all.len());
                match self.roll(5) {
                    0 => look = self.look(look.corner.is_some()),
                    1 => all.push(self.desc(1)),
                    _ => all[at] = self.near(&all[at]),
                }
                Desc::Group(all, look)
            }
            _ => self.desc(1),
        }
    }
}

fn root(s: &Screen) -> ElementId {
    s.element().expect("a screen")
}

fn frames(s: &Screen) -> Vec<(Kind, Frame)> {
    let mut out = Vec::new();
    let mut waiting = vec![root(s)];
    while let Some(id) = waiting.pop() {
        let e = s.tree().get(id).expect("it lives");
        out.push((e.kind().clone(), e.frame()));
        waiting.extend(e.children());
    }
    out
}

#[test]
fn whatever_room_is_asked_for_every_floor_is_kept() {
    let mut raised = 0;
    let mut rules = HashMap::<&str, u32>::new();
    for seed in 0..6000 {
        let mut dice = Dice(seed);
        let desc = dice.group(4, true);
        let density = [COMFORTABLE, Density::Compact][dice.roll(2)];
        let scale = [0.8, 1.0, 1.0, 1.3, 2.0][dice.roll(5)];
        let metrics = metrics(density, scale);
        let mut s = screen(desc.clone());
        let told = s.lay_out(&metrics, &Type::default());
        raised += told.len();
        for one in &told {
            assert!(one.given > one.asked);
            *rules.entry(one.rule).or_default() += 1;
        }
        let found = audit(s.tree(), root(&s), &metrics);
        assert!(
            found.is_empty(),
            "seed {seed}: {found:#?}\n{desc:#?}\n{:#?}",
            frames(&s)
        );
    }
    assert!(
        raised > 10_000,
        "the layouts asked for enough by themselves: {raised}"
    );
    for rule in ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "S-7"] {
        assert!(
            rules.get(rule).is_some_and(|n| *n > 100),
            "{rule}: {rules:?}"
        );
    }
}

/// The audit has to find what layout is there to prevent. So each rule is
/// broken on purpose, by laying out for floors of nothing like core's.
#[test]
fn the_audit_finds_every_rule_that_is_broken() {
    let mut found = HashMap::<&str, u32>::new();
    for seed in 0..2000 {
        let mut dice = Dice(seed);
        let mut s = screen(dice.group(4, true));
        // Laid out for compact, and measured as comfortable with large text.
        s.lay_out(&metrics(Density::Compact, 1.0), &Type::default());
        for one in audit(s.tree(), root(&s), &metrics(COMFORTABLE, 2.0)) {
            assert!(one.measured < one.floor);
            *found.entry(one.rule).or_default() += 1;
        }
    }
    for rule in ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "S-7"] {
        assert!(
            found.get(rule).is_some_and(|n| *n > 100),
            "{rule}: {found:?}"
        );
    }
}

#[test]
fn laying_out_what_changed_ends_where_laying_out_all_of_it_does() {
    let (mut part, mut whole) = (0, 0);
    for seed in 0..2500 {
        let mut dice = Dice(seed);
        let mut now = dice.group(4, true);
        let metrics = metrics(COMFORTABLE, 1.0);
        let type_ = Type::default();
        let mut s = screen(now.clone());
        s.lay_out(&metrics, &type_);
        for step in 0..5 {
            now = dice.near(&now);
            s.update(|d| *d = now.clone());
            type_.asked.set(0);
            s.lay_out(&metrics, &type_);
            part += type_.asked.get();
            let mut fresh = screen(now.clone());
            type_.asked.set(0);
            fresh.lay_out(&metrics, &type_);
            whole += type_.asked.get();
            assert_eq!(frames(&s), frames(&fresh), "seed {seed}, step {step}");
        }
    }
    assert!(
        part * 2 < whole,
        "most of it was measured again: {part} of {whole}"
    );
}

/// Where every element stands.
fn stand(s: &Screen) -> HashMap<ElementId, Frame> {
    let mut out = HashMap::new();
    let mut waiting = vec![root(s)];
    while let Some(id) = waiting.pop() {
        let e = s.tree().get(id).expect("it lives");
        out.insert(id, e.frame());
        waiting.extend(e.children());
    }
    out
}

#[test]
fn what_moved_is_painted_and_read_again() {
    let mut moved = 0;
    for seed in 0..2500 {
        let mut dice = Dice(seed);
        let first = dice.group(4, true);
        let second = dice.near(&first);
        let (metrics, type_) = (metrics(COMFORTABLE, 1.0), Type::default());
        let mut s = screen(first);
        s.lay_out(&metrics, &type_);
        s.take_changes();
        let before = stand(&s);
        s.update(|d| *d = second);
        s.lay_out(&metrics, &type_);
        let after = stand(&s);
        let told: HashMap<_, _> = s.take_changes().into_iter().collect();
        for (id, _) in after.iter().filter(|(id, now)| before.get(id) != Some(now)) {
            let what = told.get(id).copied().unwrap_or(Change::NONE);
            assert!(
                what.has(Change::PAINT.and(Change::ACCESS)),
                "seed {seed}: {id:?}"
            );
            moved += 1;
        }
        assert!(
            told.values().all(|w| !w.has(Change::LAYOUT)),
            "it was laid out"
        );
    }
    assert!(moved > 2500, "{moved}");
}

#[test]
fn a_screen_at_rest_is_not_laid_out_or_measured() {
    let (metrics, type_) = (metrics(COMFORTABLE, 1.0), Type::default());
    let mut s = screen(Dice(5).group(4, true));
    s.lay_out(&metrics, &type_);
    s.take_changes();
    type_.asked.set(0);
    s.refresh();
    assert_eq!(s.lay_out(&metrics, &type_), []);
    assert_eq!((type_.asked.get(), s.take_changes()), (0, Vec::new()));
}

fn only(desc: AnyView<()>, metrics: &Metrics) -> Vec<Frame> {
    let desc = Cell::new(Some(desc));
    let describe = move |(): &mut ()| desc.take().expect("described once");
    let mut s = Root::new((), describe, Guard::new(OnPanic::Propagate));
    s.lay_out(metrics, &Type::default());
    let root = s.element().expect("a screen");
    let mut out = Vec::new();
    let mut waiting = vec![root];
    while let Some(id) = waiting.pop() {
        let e = s.tree().get(id).expect("it lives");
        out.push(e.frame());
        waiting.extend(e.children().iter().rev());
    }
    out
}

#[test]
fn the_floors_are_cores_and_grow_with_the_text() {
    use prismata_core::generated::flat::floors::{comfortable, compact};
    let of = |density, small, scale| Floors::of(density, small, scale);
    assert_eq!(
        of(COMFORTABLE, false, 1.0).text_edge,
        comfortable::TEXT_EDGE
    );
    assert_eq!(of(COMFORTABLE, true, 1.0).gap, comfortable::small::GAP);
    assert_eq!(of(Density::Compact, false, 1.0).nest, compact::NEST);
    assert_eq!(of(Density::Compact, true, 1.0).edge, compact::small::EDGE);
    let twice = of(COMFORTABLE, false, 2.0);
    assert_eq!(twice.text_line, comfortable::TEXT_LINE * 2.0);
    assert_eq!(twice.corner, comfortable::CORNER * 2.0);
    // Smaller text takes nothing away.
    assert_eq!(of(COMFORTABLE, false, 0.5), of(COMFORTABLE, false, 1.0));
    let small = |height, scale| Floors::small(200.0, height, scale);
    assert!(small(43.0, 1.0) && !small(44.0, 1.0));
    assert!(small(87.0, 2.0) && !small(88.0, 2.0));
}

/// Read from right to left, everything stands where it did in a mirror.
#[test]
fn right_to_left_is_the_mirror_of_left_to_right() {
    for seed in 0..1500 {
        let desc = Dice(seed).group(4, true);
        let there = metrics(COMFORTABLE, 1.0);
        let back = Metrics {
            right_to_left: true,
            ..there
        };
        let (mut one, mut other) = (screen(desc.clone()), screen(desc));
        one.lay_out(&there, &Type::default());
        other.lay_out(&back, &Type::default());
        let mut waiting = vec![root(&one)];
        while let Some(id) = waiting.pop() {
            let get = |s: &Screen, id| s.tree().get(id).expect("it lives").frame();
            let width = get(&one, id).width;
            for child in one.tree().get(id).expect("it lives").children() {
                let (a, b) = (get(&one, *child), get(&other, *child));
                assert!(
                    (b.x - (width - a.x - a.width)).abs() < 0.01 && (a.y - b.y).abs() < 0.01,
                    "seed {seed}: {a:?} {b:?} in {width}"
                );
                waiting.push(*child);
            }
        }
        assert_eq!(audit(other.tree(), root(&other), &back), []);
    }
}

/// A button as core's floors make it: a label and an icon on a surface, with
/// no room asked for.
#[test]
fn a_button_gets_the_room_core_gives_it() {
    let button = |small| {
        row((mark(18.0), text("Save")))
            .surface(Surface {
                corner: 20.0,
                small,
            })
            .height(40.0)
    };
    let floors = Floors::of(COMFORTABLE, true, 1.0);
    let screen = column((button(true),)).align(Align::Start);
    let all = only(screen.any(), &metrics(COMFORTABLE, 1.0));
    let [_, surface, icon, label] = all.as_slice() else {
        panic!("{all:?}");
    };
    // Across, the sides of the text decide; between, the gap.
    assert_eq!(icon.x, floors.text_edge);
    assert_eq!(label.x - icon.x - icon.width, floors.gap);
    assert_eq!(surface.width - label.x - label.width, floors.text_edge);
    assert_eq!(surface.height, 40.0);
}

#[test]
fn text_wraps_grows_its_surface_and_never_leaves_it() {
    let card = || {
        column((text(["word"; 30].join(" ")),)).surface(Surface {
            corner: 18.0,
            small: false,
        })
    };
    let mut before = 0.0;
    for width in [1600.0, 800.0, 400.0, 320.0] {
        let metrics = Metrics {
            width,
            ..metrics(COMFORTABLE, 1.0)
        };
        let all = only(card().any(), &metrics);
        let [surface, words] = all.as_slice() else {
            panic!("{all:?}");
        };
        assert!(
            surface.width <= width && surface.height > before,
            "{width}: {all:?}"
        );
        assert!(
            words.x + words.width <= surface.width - 24.0,
            "{width}: {all:?}"
        );
        before = surface.height;
    }
}

#[test]
fn a_row_shares_grows_and_wraps() {
    let narrow = Metrics {
        width: 400.0,
        ..metrics(COMFORTABLE, 1.0)
    };
    let field = column((text("a"),)).grow();
    let all = only(row((field, mark(24.0))).gap(Space::Md).any(), &narrow);
    assert_eq!(
        (all[1].width, all[3].x),
        (400.0 - 24.0 - 16.0, 400.0 - 24.0)
    );

    let apart = row((mark(24.0), mark(24.0))).justify(Justify::Between);
    assert_eq!(only(apart.any(), &narrow)[2].x, 400.0 - 24.0);

    let chips = row((0..12).map(|_| mark(40.0)).collect::<Vec<_>>())
        .gap(Space::Md)
        .wrap();
    let all = only(chips.any(), &narrow);
    // Seven of 40 with 16 between fit in 400; the rest go below.
    assert_eq!((all[7].y, all[8].x, all[8].y), (0.0, 0.0, 40.0 + 16.0));
}

#[test]
fn no_number_a_component_gives_breaks_layout() {
    for wrong in [f64::NAN, f64::INFINITY, -1.0e9, f64::MIN_POSITIVE] {
        let desc = column((mark(wrong), text("word"))).surface(Surface {
            corner: wrong,
            small: false,
        });
        let odd = Metrics {
            width: wrong,
            height: Some(wrong),
            density: COMFORTABLE,
            text_scale: wrong,
            right_to_left: true,
        };
        for metrics in [odd, metrics(COMFORTABLE, 1.0)] {
            for f in only(
                column((desc.clone(),))
                    .width(Some(wrong), Some(wrong))
                    .any(),
                &metrics,
            ) {
                assert!(
                    [f.x, f.y, f.width, f.height].iter().all(|v| v.is_finite()),
                    "{f:?}"
                );
                assert!(f.width >= 0.0 && f.height >= 0.0, "{wrong}: {f:?}");
            }
        }
    }
}
