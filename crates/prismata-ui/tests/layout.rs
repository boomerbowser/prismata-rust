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

use prismata_core::model::component;
use prismata_core::preferences::{Density, Preferences};
use prismata_platform::SystemSettings;
use prismata_ui::audit::audit;
use prismata_ui::basic::{column, mark, row, text};
use prismata_ui::layout::{Align, Frame, Justify, Surface};
use prismata_ui::scroll::{Axis, scroll, scroll_across};
use prismata_ui::theme::themed;
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Change, ElementId, Floors, Guard, Local, Measure, OnPanic, Room, Root, Space, Theme,
    View, Viewport, Words,
};

/// Every letter is half as wide as a line is tall, and lines break at spaces.
#[derive(Default)]
struct Type {
    asked: Cell<u32>,
}

const LINE: f64 = 20.0;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, room: Room, _: &Theme) -> Words {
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

/// Wider than any of the random screens needs.
const WIDE: Viewport = Viewport {
    width: 12_000.0,
    height: None,
};

fn theme(density: Density, text_scale: f64) -> Theme {
    Theme::new(Preferences {
        density,
        ..Preferences::defaults()
    })
    .system(SystemSettings {
        text_scale: Some(text_scale),
        ..SystemSettings::default()
    })
}

const COMFORTABLE: Density = Density::Comfortable;

#[derive(Debug, Clone, PartialEq)]
enum Desc {
    Words(usize),
    Mark(f64),
    Group(Vec<Desc>, Look),
    /// A part with a density of its own.
    Part(Density, Box<Desc>),
    /// It scrolls, across or down.
    Scroll(bool, Box<Desc>),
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
    /// The component of core's whose sizing it has.
    sizing: Option<&'static str>,
}

fn view(desc: &Desc) -> AnyView<Desc> {
    match desc {
        Desc::Words(n) => text(vec!["word"; *n].join(" ")).any(),
        Desc::Mark(size) => mark(*size).any(),
        Desc::Part(density, inside) => {
            let local = Local {
                density: Some(*density),
                ..Local::default()
            };
            themed(local, view(inside)).any()
        }
        Desc::Scroll(true, inside) => scroll_across(view(inside)).any(),
        Desc::Scroll(false, inside) => scroll(view(inside)).any(),
        Desc::Group(all, look) => {
            let all: Vec<_> = all.iter().map(view).collect();
            let group = if look.across { row(all) } else { column(all) };
            let group = group
                .gap(look.gap)
                .padding(look.inline, look.block)
                .align(look.align)
                .sizing(look.sizing.and_then(|id| component(id)?.sizing()));
            match look.corner {
                Some(corner) => group
                    .surface(Surface {
                        corner,
                        small: look.small,
                        ..Surface::default()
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

fn themed_screen(desc: Desc, theme: Theme) -> Screen {
    Root::with_theme(desc, |d| view(d), Guard::new(OnPanic::Propagate), theme)
}

/// One component for each way core has of taking width.
const SIZED: [&str; 9] = [
    "button",
    "text-input",
    "transfer",
    "button-group",
    "master-detail",
    "badge",
    "text",
    "authored-bubble",
    "burger",
];

struct Dice {
    seed: u64,
    /// Whether groups have the sizing of core's components.
    sized: bool,
}

#[allow(non_snake_case, reason = "it reads as the dice of one seed")]
fn Dice(seed: u64) -> Dice {
    Dice { seed, sized: true }
}

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.seed = self.seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.seed;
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
            sizing: self
                .sized
                .then(|| SIZED.get(self.roll(2 * SIZED.len())).copied())
                .flatten(),
        }
    }

    fn desc(&mut self, deep: usize) -> Desc {
        match self.roll(if deep == 0 { 3 } else { 9 }) {
            0 | 1 => Desc::Words(self.roll(4)),
            2 => Desc::Mark([16.0, 18.0, 24.0][self.roll(3)]),
            6 => {
                let density = [COMFORTABLE, Density::Compact][self.roll(2)];
                Desc::Part(density, Box::new(self.group(deep, true)))
            }
            8 => Desc::Scroll(self.roll(2) == 0, Box::new(self.group(deep, true))),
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
            Desc::Part(density, inside) => match self.roll(3) {
                0 => Desc::Part(
                    [COMFORTABLE, Density::Compact][self.roll(2)],
                    inside.clone(),
                ),
                _ => Desc::Part(*density, Box::new(self.near(inside))),
            },
            Desc::Scroll(across, inside) => match self.roll(4) {
                0 => Desc::Scroll(!across, inside.clone()),
                _ => Desc::Scroll(*across, Box::new(self.near(inside))),
            },
            _ => self.desc(1),
        }
    }
}

/// How far left and right anything on the screen reaches, from its own corner.
fn reach(s: &Screen) -> (f64, f64) {
    let (mut left, mut right) = (0.0_f64, 0.0_f64);
    let mut waiting: Vec<_> = vec![(root(s), 0.0)];
    while let Some((id, from)) = waiting.pop() {
        let element = s.tree().get(id).expect("it lives");
        let from = from + element.frame().x;
        if id != root(s) {
            left = left.min(from);
            right = right.max(from + element.frame().width);
        }
        // What scrolls across passes under its edges.
        if !matches!(element.kind(), Kind::Scroll(Axis::Across)) {
            waiting.extend(element.children().iter().map(|c| (*c, from)));
        }
    }
    (left, right)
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

/// The same with Manrope's letters, whose capitals and feet are where they are.
#[test]
fn every_floor_is_kept_around_real_letters() {
    check_real_letters(200).expect("letters keep every floor");
}

/// Whatever room is asked for, every floor is kept and every rule raises
/// layouts that ask for too little.
fn check_real_letters(seeds: u64) -> Result<usize, String> {
    let fonts = prismata_ui::Fonts::bundled();
    let mut done = 0;
    for seed in 0..seeds {
        let mut dice = Dice(seed);
        let desc = dice.group(4, true);
        let density = [COMFORTABLE, Density::Compact][dice.roll(2)];
        let scale = [0.8, 1.0, 1.0, 1.3, 2.0][dice.roll(5)];
        let mut s = themed_screen(desc.clone(), theme(density, scale));
        s.lay_out(&WIDE, &fonts);
        let found = audit(s.tree(), root(&s));
        if !found.is_empty() {
            return Err(format!("seed {seed}: {found:#?}\n{desc:#?}"));
        }
        done += 1;
    }
    Ok(done)
}

fn check_any_room(seeds: u64) -> Result<(usize, HashMap<&'static str, u32>), String> {
    let mut raised = 0;
    let mut rules = HashMap::<&'static str, u32>::new();
    for seed in 0..seeds {
        let mut dice = Dice(seed);
        let desc = dice.group(4, true);
        let density = [COMFORTABLE, Density::Compact][dice.roll(2)];
        let scale = [0.8, 1.0, 1.0, 1.3, 2.0][dice.roll(5)];
        let mut s = themed_screen(desc.clone(), theme(density, scale));
        let told = s.lay_out(&WIDE, &Type::default());
        raised += told.len();
        for one in &told {
            if one.given <= one.asked {
                return Err(format!("seed {seed}: {}", one.rule));
            }
            *rules.entry(one.rule).or_default() += 1;
        }
        let found = audit(s.tree(), root(&s));
        if !found.is_empty() {
            return Err(format!(
                "seed {seed}: {found:#?}\n{desc:#?}\n{:#?}",
                frames(&s)
            ));
        }
    }
    Ok((raised, rules))
}

#[test]
fn whatever_room_is_asked_for_every_floor_is_kept() {
    let (raised, rules) = check_any_room(6000).expect("every room keeps every floor");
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

/// Text wraps where there is less room, in whatever it is nested, and only a
/// screen narrower than its longest words and its marks is left.
fn check_narrow(seeds: u64) -> Result<usize, String> {
    let mut narrowed = 0;
    for seed in 0..seeds {
        // How narrow it can be is only known without core's minimums,
        // which give way to the place itself.
        let mut dice = Dice { seed, sized: false };
        let density = [COMFORTABLE, Density::Compact][dice.roll(2)];
        let mut s = themed_screen(dice.group(3, true), theme(density, 1.0));
        let mut far = |width: f64| {
            s.lay_out(&Viewport { width, ..WIDE }, &Type::default());
            (reach(&s), audit(s.tree(), root(&s)))
        };
        let ((_, widest), _) = far(4000.0);
        // As narrow as it goes. What is squeezed has pushed out of the room at
        // its sides, which is at most 48 points for each surface around it.
        let ((left, right), _) = far(1.0);
        let least = right - left + 200.0;
        for part in [0.0, 0.3, 0.7] {
            let width = least + (widest - least).max(0.0) * part;
            let ((left, right), found) = far(width);
            if left < 0.0 || right > width {
                return Err(format!("seed {seed}: {left} to {right} in {width}"));
            }
            if !found.is_empty() {
                return Err(format!("seed {seed} in {width}: {found:#?}"));
            }
            narrowed += usize::from(width < widest);
        }
    }
    Ok(narrowed)
}

#[test]
fn a_narrow_screen_wraps_and_still_keeps_every_floor() {
    let narrowed = check_narrow(3000).expect("a narrow screen keeps every floor");
    assert!(narrowed > 2500, "{narrowed}");
}

/// A surface is never narrower than its longest word and the room around it.
#[test]
fn a_surface_holds_its_longest_word_whatever_the_room() {
    let card = row((text("word incomprehensible"),)).surface(Surface {
        corner: 0.0,
        small: false,
        ..Surface::default()
    });
    let all = only(column((card,)).align(Align::Start).any(), 100.0);
    assert_eq!(all[1].width, 16.0 * LINE / 2.0 + 2.0 * 24.0);
}

/// Beside a long text, a short one keeps its word whole.
#[test]
fn a_short_label_is_not_broken_to_make_room() {
    let long = ["word"; 40].join(" ");
    let all = only(row((text("Save"), text(long))).gap(Space::Md).any(), 320.0);
    assert_eq!((all[1].width, all[1].height), (40.0, LINE));
    assert!(all[2].x + all[2].width <= 320.0);
}

/// The audit has to find what layout is there to prevent. So each rule is
/// broken on purpose, by laying out for floors of nothing like core's.
fn check_audit_finds_planted(seeds: u64) -> Result<HashMap<&'static str, u32>, String> {
    let mut found = HashMap::<&'static str, u32>::new();
    for seed in 0..seeds {
        let mut dice = Dice(seed);
        let desc = dice.group(4, true);
        // Laid out for compact, and measured as comfortable with large text.
        let mut s = themed_screen(desc, theme(Density::Compact, 1.0));
        s.lay_out(&WIDE, &Type::default());
        s.set_theme(theme(COMFORTABLE, 2.0));
        for one in audit(s.tree(), root(&s)) {
            if one.measured.is_nan() || one.floor.is_nan() || one.measured >= one.floor {
                return Err(format!("seed {seed}: {one:?}"));
            }
            *found.entry(one.rule).or_default() += 1;
        }
    }
    Ok(found)
}

#[test]
fn the_audit_finds_every_rule_that_is_broken() {
    let found = check_audit_finds_planted(2000).expect("a broken floor is found");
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
        let type_ = Type::default();
        let mut s = screen(now.clone());
        s.lay_out(&WIDE, &type_);
        for step in 0..5 {
            now = dice.near(&now);
            s.update(|d| *d = now.clone());
            type_.asked.set(0);
            s.lay_out(&WIDE, &type_);
            part += type_.asked.get();
            let mut fresh = screen(now.clone());
            type_.asked.set(0);
            fresh.lay_out(&WIDE, &type_);
            whole += type_.asked.get();
            assert_eq!(frames(&s), frames(&fresh), "seed {seed}, step {step}");
        }
    }
    assert!(
        part * 3 < whole * 2,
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
        let type_ = Type::default();
        let mut s = screen(first);
        s.lay_out(&WIDE, &type_);
        s.take_changes();
        let before = stand(&s);
        s.update(|d| *d = second);
        s.lay_out(&WIDE, &type_);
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
    let type_ = Type::default();
    let mut s = screen(Dice(5).group(4, true));
    s.lay_out(&WIDE, &type_);
    s.take_changes();
    type_.asked.set(0);
    s.refresh();
    assert_eq!(s.lay_out(&WIDE, &type_), []);
    assert_eq!((type_.asked.get(), s.take_changes()), (0, Vec::new()));
}

fn only(desc: AnyView<()>, width: f64) -> Vec<Frame> {
    only_in(desc, &Viewport { width, ..WIDE }, Theme::default())
}

fn only_in(desc: AnyView<()>, viewport: &Viewport, theme: Theme) -> Vec<Frame> {
    let desc = Cell::new(Some(desc));
    let describe = move |(): &mut ()| desc.take().expect("described once");
    let mut s = Root::with_theme((), describe, Guard::new(OnPanic::Propagate), theme);
    s.lay_out(viewport, &Type::default());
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
fn the_floors_are_cores_and_stay_when_text_grows() {
    use prismata_core::generated::flat::floors::{comfortable, compact};
    let of = Floors::of;
    assert_eq!(of(COMFORTABLE, false).text_edge, comfortable::TEXT_EDGE);
    assert_eq!(of(COMFORTABLE, true).gap, comfortable::small::GAP);
    assert_eq!(of(Density::Compact, false).nest, compact::NEST);
    assert_eq!(of(Density::Compact, true).edge, compact::small::EDGE);
    assert!(Floors::small(200.0, 43.0) && !Floors::small(200.0, 44.0));
    // The words are larger, the room beside them is as it was, and the card is
    // taller for it (S-11).
    let card = |scale| {
        let card = column((text("word"),)).surface(Surface {
            corner: 0.0,
            small: false,
            ..Surface::default()
        });
        let all = only_in(
            card.any(),
            &Viewport {
                width: 300.0,
                ..WIDE
            },
            theme(COMFORTABLE, scale),
        );
        (all[1].x, all[0].height)
    };
    let (usual, larger) = (card(1.0), card(2.0));
    assert_eq!(
        (usual.0, larger.0),
        (comfortable::TEXT_EDGE, comfortable::TEXT_EDGE)
    );
    assert!(larger.1 >= usual.1);
}

/// A part with a density of its own keeps that density's floors, and what is
/// around it keeps its own.
#[test]
fn a_part_has_the_room_of_its_own_density() {
    let card = || {
        column((text("word"),)).surface(Surface {
            corner: 0.0,
            small: false,
            ..Surface::default()
        })
    };
    let local = Local {
        density: Some(Density::Compact),
        ..Local::default()
    };
    let screen = column((card(), themed(local, card()))).gap(Space::Md);
    let all = only(screen.any(), WIDE.width);
    let edge = |density| Floors::of(density, false).text_edge;
    assert_eq!(
        (all[2].x, all[4].x),
        (edge(COMFORTABLE), edge(Density::Compact))
    );
}

/// Read from right to left, everything stands where it did in a mirror.
#[test]
fn right_to_left_is_the_mirror_of_left_to_right() {
    for seed in 0..1500 {
        let desc = Dice(seed).group(4, true);
        let back = Theme::default().right_to_left(true);
        let (mut one, mut other) = (screen(desc.clone()), themed_screen(desc, back));
        one.lay_out(&WIDE, &Type::default());
        other.lay_out(&WIDE, &Type::default());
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
        assert_eq!(audit(other.tree(), root(&other)), []);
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
                ..Surface::default()
            })
            .height(40.0)
    };
    let floors = Floors::of(COMFORTABLE, true);
    let screen = column((button(true),)).align(Align::Start);
    let all = only(screen.any(), WIDE.width);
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
            ..Surface::default()
        })
    };
    let mut before = 0.0;
    for width in [1600.0, 800.0, 400.0, 320.0] {
        let all = only(card().any(), width);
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
    let narrow = 400.0;
    let field = column((text("a"),)).grow();
    let all = only(row((field, mark(24.0))).gap(Space::Md).any(), narrow);
    assert_eq!(
        (all[1].width, all[3].x),
        (400.0 - 24.0 - 16.0, 400.0 - 24.0)
    );

    let apart = row((mark(24.0), mark(24.0))).justify(Justify::Between);
    assert_eq!(only(apart.any(), narrow)[2].x, 400.0 - 24.0);

    let chips = row((0..12).map(|_| mark(40.0)).collect::<Vec<_>>())
        .gap(Space::Md)
        .wrap();
    let all = only(chips.any(), narrow);
    // Seven of 40 with 16 between fit in 400; the rest go below.
    assert_eq!((all[7].y, all[8].x, all[8].y), (0.0, 0.0, 40.0 + 16.0));
}

#[test]
fn no_number_a_component_gives_breaks_layout() {
    for wrong in [f64::NAN, f64::INFINITY, -1.0e9, f64::MIN_POSITIVE] {
        let desc = column((mark(wrong), text("word"))).surface(Surface {
            corner: wrong,
            small: false,
            ..Surface::default()
        });
        let odd = Viewport {
            width: wrong,
            height: Some(wrong),
        };
        for viewport in [odd, WIDE] {
            let desc = column((desc.clone(),))
                .width(Some(wrong), Some(wrong))
                .height(wrong);
            for f in only_in(desc.any(), &viewport, theme(COMFORTABLE, wrong)) {
                assert!(
                    [f.x, f.y, f.width, f.height].iter().all(|v| v.is_finite()),
                    "{f:?}"
                );
                assert!(f.width >= 0.0 && f.height >= 0.0, "{wrong}: {f:?}");
            }
        }
    }
}

/// Every floor is core's, no text, icon or indicator crosses one at any
/// scale factor and text size, and a planted break is found.
#[test]
fn verify_floors() {
    use prismata_core::generated::flat::floors::{comfortable, compact};
    let of = Floors::of;
    assert_eq!(of(COMFORTABLE, false).text_edge, comfortable::TEXT_EDGE);
    assert_eq!(of(COMFORTABLE, false).text_line, comfortable::TEXT_LINE);
    assert_eq!(of(COMFORTABLE, false).edge, comfortable::EDGE);
    assert_eq!(of(COMFORTABLE, false).corner, comfortable::CORNER);
    assert_eq!(of(COMFORTABLE, false).gap, comfortable::GAP);
    assert_eq!(of(COMFORTABLE, false).nest, comfortable::NEST);
    assert_eq!(of(COMFORTABLE, false).beside, comfortable::BESIDE);
    assert_eq!(of(COMFORTABLE, true).gap, comfortable::small::GAP);
    assert_eq!(of(Density::Compact, false).nest, compact::NEST);
    assert_eq!(of(Density::Compact, true).edge, compact::small::EDGE);
    assert!(Floors::small(200.0, 43.0) && !Floors::small(200.0, 44.0));

    // A deterministic sweep over every density and text size, with real
    // letters, and then more random screens with real letters.
    let fonts = prismata_ui::Fonts::bundled();
    let mut real = 0;
    for density in [COMFORTABLE, Density::Compact] {
        for scale in [0.8f64, 1.0, 1.3, 2.0] {
            for seed in 0..3u64 {
                let desc = Dice(seed).group(4, true);
                let mut s = themed_screen(desc.clone(), theme(density, scale));
                s.lay_out(&WIDE, &fonts);
                let found = audit(s.tree(), root(&s));
                assert!(
                    found.is_empty(),
                    "density {density:?} scale {scale}: {found:#?}\n{desc:#?}"
                );
                real += 1;
            }
        }
    }
    real += check_real_letters(80).expect("letters keep every floor");
    let (raised, rules) = check_any_room(1500).expect("every room keeps every floor");
    assert!(raised > 10_000, "layouts asked for too little: {raised}");
    for rule in ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "S-7"] {
        assert!(
            rules.get(rule).is_some_and(|n| *n > 20),
            "{rule}: {rules:?}"
        );
    }
    let narrow = check_narrow(800).expect("a narrow screen keeps every floor");
    assert!(narrow > 500, "{narrow}");
    let broken = check_audit_finds_planted(800).expect("broken floors are found");
    for rule in ["S-1", "S-2", "S-3", "S-4", "S-5", "S-6", "S-7"] {
        assert!(
            broken.get(rule).is_some_and(|n| *n > 20),
            "{rule}: {broken:?}"
        );
    }
    // A planted defect: laid out for compact and measured as comfortable with
    // large text. The audit finds it; laid out for its own theme, it is gone.
    let mut planted = None;
    for seed in 0..800 {
        let mut dice = Dice(seed);
        let desc = dice.group(4, true);
        let mut s = themed_screen(desc.clone(), theme(Density::Compact, 1.0));
        s.lay_out(&WIDE, &Type::default());
        s.set_theme(theme(COMFORTABLE, 2.0));
        let found = audit(s.tree(), root(&s));
        if !found.is_empty() {
            assert!(found.iter().all(|f| f.measured < f.floor));
            let mut fixed = themed_screen(desc, theme(COMFORTABLE, 2.0));
            fixed.lay_out(&WIDE, &Type::default());
            assert_eq!(audit(fixed.tree(), root(&fixed)), []);
            planted = Some(found.len());
            break;
        }
    }
    assert!(planted.is_some(), "a planted floor break was not found");
    println!(
        "verify-floors: every floor is kept over {real} real-letter screens and {raised} raised layouts, and a planted break is found"
    );
}
