//! Where everything stands (design 01 §6): Taffy's flexbox over the element
//! tree itself, for the parts that have changed and no others.
//!
//! Core's floors are held here (S-10): room that a layout asks for and that is
//! under a floor is raised to it, and [`Raised`] says so.
//! [`audit`](crate::audit) then measures what came out, by other means.

use std::collections::HashMap;
use std::rc::Rc;

use prismata_core::model::{self, Below, Sizing, SizingKind};
use prismata_core::preferences::Density;
use prismata_scene::surface::Material;
use prismata_text::{Fonts, Room, Type};
use taffy::prelude::{
    AlignItems, AlignSelf, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap,
    JustifyContent, LengthPercentage, LengthPercentageAuto, NodeId, Rect, Size,
};
use taffy::{Cache, CacheTree, Layout, LayoutInput, LayoutOutput, RunMode, Style};

use crate::audit::things;
use crate::layer::Limits;
use crate::list::Rows;
use crate::scroll::Axis;
use crate::space::{Apart, Floors, Space};
use crate::theme::Theme;
use crate::tree::{Change, Element, ElementId, Kind, Tree};

/// The way things stand after one another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// In reading order, side by side.
    Row,
    /// From the top down.
    #[default]
    Column,
}

/// Where things stand across the way they follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// At the start.
    Start,
    /// In the middle.
    Center,
    /// At the end.
    End,
    /// From one side to the other.
    #[default]
    Stretch,
}

/// Where things stand along the way they follow, when there is room left.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    /// At the start.
    #[default]
    Start,
    /// In the middle.
    Center,
    /// At the end.
    End,
    /// Apart, with the room between them.
    Between,
}

/// A surface: something with an edge of its own, which the floors are measured
/// from.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Surface {
    /// The radius of its corners, in points. More than half its height is a
    /// pill.
    pub corner: f64,
    /// It is meant to be lower than a touch target, and takes the floors of
    /// small ones ([`Floors::small`]). One that comes out taller, because its
    /// text wrapped, takes the others after all.
    pub small: bool,
    /// What it is made of. Without one its edge is measured and nothing of it is
    /// seen.
    pub material: Option<Material>,
}

/// How a group arranges what it holds.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Arrange {
    /// The way they follow one another.
    pub direction: Direction,
    /// The room between them.
    pub gap: Space,
    /// The room around them, across.
    pub inline: Space,
    /// The room around them, above and below.
    pub block: Space,
    /// Where they stand across the way they follow.
    pub align: Align,
    /// Where they stand along it.
    pub justify: Justify,
    /// In a row, those that do not fit go to a new line.
    pub wrap: bool,
    /// It takes the room that is left beside its neighbours.
    pub grow: bool,
    /// The narrowest it may be, in points.
    pub min_width: Option<f64>,
    /// The widest.
    pub max_width: Option<f64>,
    /// The lowest: a control's height. What it holds can make it taller.
    pub min_height: Option<f64>,
    /// It has an edge of its own.
    pub surface: Option<Surface>,
    /// How it takes width, and what it does without enough, as core says for
    /// the component it is.
    pub sizing: Option<Sizing>,
    /// What its parts are to each other, where core leaves the step between them
    /// to that once they have moved.
    pub apart: Option<Apart>,
    /// How wide it is for its height, where it keeps its proportions.
    pub ratio: Option<f64>,
    /// It takes all the width there is, by itself.
    pub(crate) fills: bool,
}

impl Arrange {
    fn below(&self) -> Option<Below> {
        self.sizing.and_then(|s| s.below())
    }

    /// Whether what it holds takes width as it would in `other`.
    pub(crate) fn holds_alike(&self, other: &Self) -> bool {
        (self.direction, self.align, self.stacks())
            == (other.direction, other.align, other.stacks())
    }

    /// The room between its parts once its rule has moved them, in points: the
    /// step that core names, or the one that suits what they are to each other.
    fn moved(&self, density: Density) -> Option<f64> {
        let between = self.sizing.and_then(|s| s.between())?;
        let step = Apart::named(between).or(self.apart)?;
        Some(step.points(density))
    }

    /// Its parts go onto further rows. A column has nothing to do for that.
    fn wraps(&self) -> bool {
        self.direction == Direction::Row && (self.wrap || self.below() == Some(Below::Wrap))
    }

    /// Its parts go one above the other without the room to be side by side.
    fn stacks(&self) -> bool {
        self.direction == Direction::Row
            && matches!(self.below(), Some(Below::Stack | Below::Reflow))
    }
}

/// The size of words that were measured, in points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Words {
    /// How wide the widest line is.
    pub width: f64,
    /// How tall all the lines are.
    pub height: f64,
    /// From the top of the first line to the top of its capital letters.
    pub above: f64,
    /// From the foot of the last line's letters to its bottom.
    pub below: f64,
}

/// Measures words. [`Fonts`] does it with real ones; a test may answer by
/// itself.
pub trait Measure {
    /// How much room `words` take in `room`, set as `kind` asks and in the
    /// typeface and at the size that `theme` says.
    ///
    /// `above` and `below` are the same in every `room`: core's floors are
    /// measured to the capital letters, and not to the line around them.
    fn words(&self, words: &str, kind: Type, room: Room, theme: &Theme) -> Words;
}

impl Measure for Fonts {
    fn words(&self, words: &str, kind: Type, room: Room, theme: &Theme) -> Words {
        let block = self.block(words, &theme.style(kind), room);
        Words {
            width: block.width(),
            height: block.height(),
            above: block.above(),
            below: block.below(),
        }
    }
}

/// Where an element stands, in points, from the top left of what holds it,
/// whichever way the person reads.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Frame {
    /// Across.
    pub x: f64,
    /// Down.
    pub y: f64,
    /// How wide.
    pub width: f64,
    /// How tall.
    pub height: f64,
}

/// Room that was raised to a floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Raised {
    /// The element whose room it is.
    pub element: ElementId,
    /// Core's rule.
    pub rule: &'static str,
    /// The points asked for.
    pub asked: f64,
    /// The points given.
    pub given: f64,
}

/// The room a screen has.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    /// How wide it is, in points.
    pub width: f64,
    /// How tall, or nothing where it may be as tall as it likes.
    pub height: Option<f64>,
}

/// The room for an outermost element.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Bounds {
    /// It is the screen, and takes all of it.
    Screen(Viewport),
    /// It floats, and takes what it needs.
    Float(Limits),
}

impl Bounds {
    fn width(self) -> f64 {
        match self {
            Self::Screen(v) => v.width,
            Self::Float(l) => l.width,
        }
    }

    fn height(self) -> Option<f64> {
        match self {
            Self::Screen(v) => v.height,
            Self::Float(l) => l.height,
        }
    }
}

/// Keeps an outermost element in its room, with the `least` and the `most` it
/// asks for itself. Returns the two it has.
fn within(style: &mut Style, bounds: Bounds, least: f64, most: Option<f64>) -> (f64, Option<f64>) {
    match bounds {
        // A screen is as wide as it is, whatever is on it.
        Bounds::Screen(viewport) => {
            style.size.width = Dimension::length(single(viewport.width));
            if let Some(height) = viewport.height {
                style.size.height = Dimension::length(single(height));
            }
            (least, most)
        }
        Bounds::Float(limits) => {
            let widest = most.map_or(limits.width, |w| w.min(limits.width));
            style.max_size.width = LengthPercentageAuto::length(single(widest));
            let least = least.max(limits.least_width).min(widest);
            if least > 0.0 {
                style.min_size.width = LengthPercentageAuto::length(single(least));
            }
            if let Some(height) = limits.height {
                style.max_size.height = LengthPercentageAuto::length(single(height));
            }
            (least, Some(widest))
        }
    }
}

/// What an element holds, down to the next surface.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Holds {
    /// The least there is above and below the letters of any text.
    text: Option<f64>,
    mark: bool,
    surface: bool,
}

impl Holds {
    fn and(self, other: Self) -> Self {
        Self {
            text: match (self.text, other.text) {
                (Some(a), Some(b)) => Some(a.min(b)),
                (a, b) => a.or(b),
            },
            mark: self.mark || other.mark,
            surface: self.surface || other.surface,
        }
    }
}

/// What only shows once there are sizes. It only ever goes one way, so laying
/// out ends.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Found {
    /// The room across that the curve of its corners asks for.
    clear: f64,
    /// It was meant to be small, and is not.
    large: bool,
    /// All the width there is, where that is less than its minimum.
    tight: Option<f64>,
    /// What it holds needs, where that is more than its maximum. That gives
    /// way so far, and no further: nothing is clipped.
    full: Option<f64>,
}

/// What layout keeps with an element.
#[derive(Debug, Clone, Default)]
pub(crate) struct Laid {
    ready: Ready,
    is_stacked: bool,
    cache: Cache,
    layout: Layout,
    holds: Holds,
    /// What was found out about it once it had a size.
    found: Found,
    /// The room across that it has.
    inline: f64,
    /// What it holds needs, where it has a maximum.
    needs: f64,
    /// Above and below the letters of a text.
    pub(crate) letters: (f64, f64),
    pub(crate) frame: Frame,
}

impl Laid {
    /// Whether it holds text, a mark and a surface, down to the next surface,
    /// and the least there is above and below the letters of a text.
    pub(crate) fn holds(&self) -> (Option<f64>, bool, bool) {
        (self.holds.text, self.holds.mark, self.holds.surface)
    }
}

/// An element, ready for Taffy.
#[derive(Debug, Clone, Default)]
struct Ready {
    style: Style,
    /// Its style for what holds it, where that is not its own: only what holds
    /// it keeps it to its maximum.
    as_item: Option<Box<Style>>,
    /// Its style where what holds it has gone from side by side to one above
    /// the other, and its own where it has.
    under_stacked: Option<Box<Style>>,
    stacked: Option<Box<Style>>,
    /// The narrowest and the widest it may be.
    least: f64,
    most: Option<f64>,
    /// Core gives it a maximum.
    limited: bool,
    /// It is drawn at one size, whatever the room.
    fixed: bool,
}

/// Lays out `root` and what is under it. Returns the room that was raised, for
/// a development build to show.
///
/// `anew` is for a first time, and for when the viewport has changed: every
/// element is then looked at. Otherwise only what is marked is, and what it
/// moves. An element that ends somewhere else, or at another size, is marked
/// as to be painted and read again.
pub(crate) fn lay_out(
    tree: &mut Tree,
    root: ElementId,
    bounds: Bounds,
    measure: &dyn Measure,
    anew: bool,
) -> Vec<Raised> {
    // Nearly everything is done after one round. More room for one surface can
    // make the one around it need more too, so there are a few.
    const ROUNDS: u32 = 8;
    if !anew
        && tree
            .get(root)
            .is_none_or(|e| !e.changed().and(e.changed_under()).has(Change::LAYOUT))
    {
        return Vec::new();
    }
    // What was found out about a surface depends on everything around it, so
    // it is found out again. Core's own components leave enough room by
    // themselves, and are not in this.
    for id in all_found(tree, root) {
        tree.mark(id, Change::LAYOUT);
    }
    let mut raised = Vec::new();
    let mut before = HashMap::new();
    let mut whole = anew;
    for round in 0..=ROUNDS {
        let task = Task {
            root,
            bounds,
            measure,
            whole,
            again: round > 0,
        };
        prepare(tree, root, Arrange::default(), &task, &mut raised);
        for id in compute(tree, &task) {
            if let Some(laid) = tree.laid_mut(id) {
                before.entry(id).or_insert(laid.frame);
                // The outermost stays where whoever laid it out puts it.
                let (x, y) = if id == root {
                    (laid.frame.x, laid.frame.y)
                } else {
                    let at = laid.layout.location;
                    (at.x.into(), at.y.into())
                };
                laid.frame = Frame {
                    x,
                    y,
                    width: laid.layout.size.width.into(),
                    height: laid.layout.size.height.into(),
                };
            }
        }
        if round == ROUNDS || !look_again(tree, root, round > 1) {
            break;
        }
        whole = false;
    }
    for (id, was) in before {
        if tree.get(id).is_some_and(|e| e.frame() != was) {
            tree.mark(id, Change::PAINT.and(Change::ACCESS));
        }
    }
    raised
}

/// Puts an outermost element where `place` says one of its size stands.
pub(crate) fn put(tree: &mut Tree, id: ElementId, place: impl FnOnce(f64, f64) -> (f64, f64)) {
    if let Some(laid) = tree.laid_mut(id) {
        let was = laid.frame;
        (laid.frame.x, laid.frame.y) = place(was.width, was.height);
        if laid.frame != was {
            tree.mark(id, Change::PAINT.and(Change::ACCESS));
        }
    }
}

/// One round of laying out.
struct Task<'a> {
    root: ElementId,
    bounds: Bounds,
    measure: &'a dyn Measure,
    /// Every element, and not only those that are marked.
    whole: bool,
    /// What the round before found out holds.
    again: bool,
}

fn compute(tree: &mut Tree, task: &Task<'_>) -> Vec<ElementId> {
    let mut engine = Engine {
        tree,
        measure: task.measure,
        placed: Vec::new(),
        nothing: Style {
            display: Display::None,
            ..Style::default()
        },
    };
    let screen = Size {
        width: AvailableSpace::Definite(single(task.bounds.width())),
        height: task
            .bounds
            .height()
            .map_or(AvailableSpace::MaxContent, |h| {
                AvailableSpace::Definite(single(h))
            }),
    };
    taffy::compute_root_layout(&mut engine, node(task.root), screen);
    engine.placed
}

/// Gives each element that needs it a style and an empty cache, from the
/// leaves up, because what a surface holds decides the room it gives.
fn prepare(
    tree: &mut Tree,
    id: ElementId,
    above: Arrange,
    task: &Task<'_>,
    raised: &mut Vec<Raised>,
) -> Holds {
    let Some(element) = tree.get(id) else {
        return Holds::default();
    };
    if !task.whole
        && !element
            .changed()
            .and(element.changed_under())
            .has(Change::LAYOUT)
    {
        return element.laid().holds;
    }
    let kind = element.kind().clone();
    let found = if task.again {
        element.laid().found
    } else {
        Found::default()
    };
    let theme = Rc::clone(tree.scope(element.scope()));
    let mut letters = (0.0, 0.0);
    let words = match &kind {
        Kind::Text(words, asked) if !words.is_empty() => Some((words.as_str(), *asked)),
        // Whatever will be typed stands as these do.
        Kind::Field(asked, _) => Some((LETTER, *asked)),
        _ => None,
    };
    if let Some((words, asked)) = words {
        let size = task.measure.words(words, asked, Room::Widest, &theme);
        letters = (size.above, size.below);
    }
    let arrange = match &kind {
        Kind::Group(arrange) => *arrange,
        // A list is as wide as it can be, and so is a field.
        Kind::Rows(_) | Kind::Field(..) => Arrange {
            fills: true,
            ..Arrange::default()
        },
        _ => Arrange::default(),
    };
    let mut inside = Holds::default();
    for child in element.children().to_vec() {
        inside = inside.and(prepare(tree, child, arrange, task, raised));
    }
    let mut inline = 0.0;
    let (holds, mut style, given) = match kind {
        Kind::Text(..) | Kind::Field(..) => (
            Holds {
                text: Some(letters.0.min(letters.1)),
                ..Holds::default()
            },
            // By itself it gives way down to its longest word, and no further.
            Style::default(),
            Vec::new(),
        ),
        Kind::Mark(mark) => (
            Holds {
                mark: true,
                ..Holds::default()
            },
            square(mark.size()),
            Vec::new(),
        ),
        Kind::Rows(rows) => {
            let raised = row_gap(tree, id, rows, inside, &theme);
            (inside, scrolls(Axis::Down), raised)
        }
        Kind::Scroll(axis) => (inside, scrolls(axis), Vec::new()),
        Kind::Group(arrange) => {
            let small = arrange.surface.is_some_and(|s| s.small) && !found.large;
            let floors = floors_of(&theme, small);
            let (given, raised) = room(id, &arrange, inside, &floors, found.clear);
            inline = given.inline;
            let holds = if arrange.surface.is_some() {
                Holds {
                    surface: true,
                    ..Holds::default()
                }
            } else {
                inside
            };
            (holds, style(&arrange, given), raised)
        }
    };
    if theme.reads_right_to_left() {
        style.direction = taffy::Direction::Rtl;
    }
    let taken = Taken::of(&arrange, theme.used().density, found);
    let bounds = (id == task.root).then_some(task.bounds);
    let mut ready = ready(style, &arrange, &above, taken, bounds);
    step_apart(&mut ready, &arrange, inside, &theme);
    tree.laid_out(id);
    if let Some(laid) = tree.laid_mut(id) {
        laid.found = found;
        laid.inline = inline;
        laid.needs = 0.0;
        laid.letters = letters;
        laid.ready = ready;
        laid.is_stacked = false;
        laid.holds = holds;
        laid.cache.clear();
        raised.retain(|r| r.element != id);
        raised.extend(given);
    }
    holds
}

/// The room a group gives, in points.
#[derive(Debug, Clone, Copy)]
struct Given {
    gap: f64,
    inline: f64,
    block: f64,
}

/// The room a group asks for, raised to the floors.
fn room(
    id: ElementId,
    arrange: &Arrange,
    inside: Holds,
    floors: &Floors,
    clear: f64,
) -> (Given, Vec<Raised>) {
    let mut raised = Vec::new();
    let mut raise = |asked: f64, floors: &[(bool, &'static str, f64)]| {
        let mut given = asked;
        for (_, rule, floor) in floors.iter().filter(|(applies, ..)| *applies) {
            if *floor > given {
                given = *floor;
                raised.push(Raised {
                    element: id,
                    rule,
                    asked,
                    given,
                });
            }
        }
        given
    };
    let row = arrange.direction == Direction::Row;
    let gap = raise(
        arrange.gap.points(),
        &[
            // Only what stands side by side: a title and the line under it are
            // one text to the eye.
            (
                row && (inside.text.is_some() || inside.mark),
                "S-5",
                floors.gap,
            ),
            (inside.surface, "S-7", floors.beside),
        ],
    );
    let (mut inline, mut block) = (arrange.inline.points(), arrange.block.points());
    if arrange.surface.is_some() {
        inline = raise(
            inline,
            &[
                (inside.text.is_some(), "S-1", floors.text_edge),
                (inside.mark, "S-3", floors.edge),
                (inside.surface, "S-6", floors.nest),
                (true, "S-4", clear),
            ],
        );
        block = raise(
            block,
            &[
                (
                    inside.text.is_some(),
                    "S-2",
                    floors.text_line - inside.text.unwrap_or_default(),
                ),
                (inside.mark, "S-3", floors.edge),
                (inside.surface, "S-6", floors.nest),
            ],
        );
    }
    let given = Given { gap, inline, block };
    (given, raised)
}

/// The width a group takes, in points at the density there is.
#[derive(Debug, Clone, Copy)]
struct Taken {
    kind: Option<SizingKind>,
    least: Option<f64>,
    most: Option<f64>,
    /// The most is this much of what holds it.
    share: Option<f64>,
    ratio: Option<f64>,
}

impl Taken {
    fn of(arrange: &Arrange, density: Density, found: Found) -> Self {
        let sizing = arrange.sizing;
        let at = |size: model::Size| match density {
            Density::Comfortable => size.comfortable,
            Density::Compact => size.compact,
        };
        let least = sizing.and_then(|s| s.min()).map(at);
        let most = sizing.and_then(|s| s.max()).map(at);
        // Core names one maximum that is a part of the thread, and not a width.
        let shares = sizing.and_then(|s| s.max_name()) == Some("bubble");
        Self {
            kind: if arrange.fills {
                Some(SizingKind::Fill)
            } else {
                sizing.and_then(|s| s.kind())
            },
            least: least.map(|l| found.tight.map_or(l, |t| t.min(l))),
            most: match found.full {
                Some(needs) => Some(needs),
                None => most.filter(|_| !shares),
            },
            share: most.filter(|_| shares && found.full.is_none()),
            ratio: arrange.ratio.filter(|r| r.is_finite() && *r > 0.0),
        }
    }

    /// It takes all the width there is.
    fn fills(self) -> bool {
        matches!(
            self.kind,
            Some(SizingKind::Fill | SizingKind::Ratio | SizingKind::Container)
        )
    }

    /// `side_by_side` is how it stands with its neighbours, and `stretched`
    /// whether it would be made as wide as what holds it.
    fn apply(self, style: &mut Style, side_by_side: bool, stretched: bool) {
        match self.kind {
            None | Some(SizingKind::None) => {}
            Some(SizingKind::Hug | SizingKind::Fixed) => {
                if stretched && !side_by_side {
                    style.align_self = Some(AlignSelf::FLEX_START);
                }
                if self.kind == Some(SizingKind::Fixed) {
                    style.flex_shrink = 0.0;
                }
            }
            Some(SizingKind::Fill | SizingKind::Ratio | SizingKind::Container) => {
                if side_by_side {
                    // Its neighbours have what they need first, and it has the
                    // rest.
                    style.flex_grow = 1.0;
                    style.flex_basis = Dimension::length(single(self.least.unwrap_or_default()));
                } else {
                    style.size.width = Dimension::percent(1.0);
                }
            }
        }
        if let Some(most) = self.most {
            style.max_size.width = LengthPercentageAuto::length(single(most));
        }
        if let Some(share) = self.share {
            style.max_size.width = LengthPercentageAuto::percent(single(share));
        }
        style.aspect_ratio = self.ratio.map(single);
    }
}

/// Puts the step of a component between its parts, for where its rule has moved
/// them (RS-1).
fn step_apart(ready: &mut Ready, arrange: &Arrange, inside: Holds, theme: &Theme) {
    let Some(step) = arrange.moved(theme.used().density) else {
        return;
    };
    // Two surfaces keep their floor, whatever the step is.
    let least = if inside.surface {
        floors_of(theme, false).beside
    } else {
        0.0
    };
    let step = LengthPercentage::length(single(step.max(least)));
    if arrange.wraps() {
        ready.style.gap.height = step;
    }
    if let Some(stacked) = &mut ready.stacked {
        stacked.gap.height = step;
    }
}

/// `bounds` is for an outermost element.
fn ready(
    style: Style,
    arrange: &Arrange,
    above: &Arrange,
    taken: Taken,
    bounds: Option<Bounds>,
) -> Ready {
    let (mut style, under_stacked, mut stacked) = sized(style, arrange, above, taken);
    let limited = taken.most.or(taken.share).is_some();
    let as_item = limited.then(|| Box::new(style.clone()));
    if limited {
        style.max_size.width = LengthPercentageAuto::auto();
        if let Some(stacked) = &mut stacked {
            stacked.max_size.width = LengthPercentageAuto::auto();
        }
    }
    let (mut least, mut most) = (taken.least.unwrap_or_default(), taken.most);
    if let Some(bounds) = bounds {
        most = match (arrange.max_width, most) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        least = if taken.fills() {
            f64::INFINITY
        } else {
            least.max(arrange.min_width.unwrap_or_default())
        };
        (least, most) = within(&mut style, bounds, least, most);
    }
    Ready {
        style,
        as_item,
        under_stacked,
        stacked,
        least,
        most,
        limited,
        fixed: taken.kind == Some(SizingKind::Fixed),
    }
}

/// Gives a list the room between its rows, raised to the floors.
fn row_gap(
    tree: &mut Tree,
    id: ElementId,
    rows: Rows,
    inside: Holds,
    theme: &Theme,
) -> Vec<Raised> {
    let arrange = Arrange {
        gap: rows.gap,
        ..Arrange::default()
    };
    let (given, raised) = room(id, &arrange, inside, &floors_of(theme, false), 0.0);
    if let Some((_, list)) = tree.list_mut(id) {
        list.gap = given.gap;
    }
    raised
}

/// The style of what scrolls inside its place. Up and down it has the height
/// that is left.
fn scrolls(axis: Axis) -> Style {
    let (hidden, shown) = (taffy::Overflow::Scroll, taffy::Overflow::Visible);
    let down = axis == Axis::Down;
    Style {
        overflow: taffy::Point {
            x: if down { shown } else { hidden },
            y: if down { hidden } else { shown },
        },
        flex_grow: if down { 1.0 } else { 0.0 },
        ..Style::default()
    }
}

/// A mark's style: it never gives way.
fn square(size: f64) -> Style {
    let long = Dimension::length(single(size));
    Style {
        size: Size {
            width: long,
            height: long,
        },
        flex_shrink: 0.0,
        ..Style::default()
    }
}

/// An element's style with the width it takes; the one it has where the row it
/// is in has stacked; and its own where it is a row that has.
fn sized(
    mut style: Style,
    arrange: &Arrange,
    above: &Arrange,
    taken: Taken,
) -> (Style, Option<Box<Style>>, Option<Box<Style>>) {
    let mut under_stacked = None;
    if arrange.sizing.is_some() || arrange.fills || arrange.grow {
        if above.stacks() {
            let mut other = style.clone();
            other.flex_grow = 0.0;
            taken.apply(&mut other, false, true);
            under_stacked = Some(Box::new(other));
        }
        let side_by_side = above.direction == Direction::Row;
        taken.apply(&mut style, side_by_side, above.align == Align::Stretch);
    }
    let stacked = arrange.stacks().then(|| {
        Box::new(Style {
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::STRETCH,
            justify_content: JustifyContent::FLEX_START,
            ..style.clone()
        })
    });
    (style, under_stacked, stacked)
}

/// A group, as Taffy takes one.
fn style(arrange: &Arrange, given: Given) -> Style {
    let Given { gap, inline, block } = given;
    Style {
        display: Display::Flex,
        flex_direction: if arrange.direction == Direction::Row {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        flex_wrap: if arrange.wraps() {
            FlexWrap::Wrap
        } else {
            FlexWrap::NoWrap
        },
        gap: Size {
            width: LengthPercentage::length(single(gap)),
            height: LengthPercentage::length(single(gap)),
        },
        padding: Rect {
            left: LengthPercentage::length(single(inline)),
            right: LengthPercentage::length(single(inline)),
            top: LengthPercentage::length(single(block)),
            bottom: LengthPercentage::length(single(block)),
        },
        align_items: match arrange.align {
            Align::Start => AlignItems::FLEX_START,
            Align::Center => AlignItems::CENTER,
            Align::End => AlignItems::FLEX_END,
            Align::Stretch => AlignItems::STRETCH,
        },
        justify_content: match arrange.justify {
            Justify::Start => JustifyContent::FLEX_START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::FLEX_END,
            Justify::Between => JustifyContent::SPACE_BETWEEN,
        },
        flex_grow: if arrange.grow { 1.0 } else { 0.0 },
        min_size: Size {
            width: arrange.min_width.map_or(LengthPercentageAuto::auto(), |w| {
                LengthPercentageAuto::length(single(w))
            }),
            height: arrange
                .min_height
                .map_or(LengthPercentageAuto::auto(), |h| {
                    LengthPercentageAuto::length(single(h))
                }),
        },
        max_size: Size {
            width: arrange.max_width.map_or(LengthPercentageAuto::auto(), |w| {
                LengthPercentageAuto::length(single(w))
            }),
            height: LengthPercentageAuto::auto(),
        },
        ..Style::default()
    }
}

/// How far across something `down` from the top has to start, for its own
/// corner to be `floor` from the curve of the surface's (S-4).
///
/// The curve is a quarter of a circle of `radius` about a point that far in.
/// What starts further down than that point is beside a straight edge.
fn clear_of_corner(radius: f64, down: f64, floor: f64) -> f64 {
    let (down, reach) = (radius - down, radius - floor);
    if down <= 0.0 {
        0.0
    } else if reach <= down {
        // Too near the straight edge itself, so it has to be past the curve.
        radius
    } else {
        radius - (reach * reach - down * down).sqrt()
    }
}

/// The surfaces something was found out about.
fn all_found(tree: &Tree, root: ElementId) -> Vec<ElementId> {
    let mut found = Vec::new();
    let mut waiting = vec![root];
    while let Some(id) = waiting.pop() {
        if let Some(element) = tree.get(id) {
            if element.laid().found != Found::default() {
                found.push(id);
            }
            waiting.extend(element.children());
        }
    }
    found
}

/// The width there is for an element, where that is less than its minimum. It
/// then has that: core's minimums fit the smallest screen, and nothing may
/// leave a narrower place sideways either.
fn tightness(tree: &Tree, element: &Element, arrange: &Arrange, theme: &Theme) -> Option<f64> {
    let least = Taken::of(arrange, theme.used().density, Found::default()).least?;
    let above = tree.get(element.parent()?)?;
    let room = (above.frame().width - 2.0 * above.laid().inline).max(0.0);
    let has = element.laid().found.tight.unwrap_or(least).min(least);
    (has > room + HAIR).then_some(room)
}

/// Looks at each surface now that it has a size, and marks those that need
/// more room after all. Returns whether there are any.
///
/// How round a corner really is depends on how tall the surface came out, and
/// how near its curve is on where the things in it stand.
fn look_again(tree: &mut Tree, root: ElementId, coarse: bool) -> bool {
    let mut more = Vec::new();
    let mut waiting = vec![root];
    while let Some(id) = waiting.pop() {
        let Some(element) = tree.get(id) else {
            continue;
        };
        waiting.extend(element.children());
        let Kind::Group(arrange) = element.kind() else {
            continue;
        };
        let mut found = element.laid().found;
        let theme = tree.scope(element.scope());
        found.tight = tightness(tree, element, arrange, theme).or(found.tight);
        let laid = element.laid();
        if laid.ready.limited && laid.needs > element.frame().width + HAIR {
            found.full = Some(laid.needs);
        }
        let Some(surface) = arrange.surface else {
            if found != element.laid().found {
                more.push((id, found));
            }
            continue;
        };
        let whole = element.frame();
        let small = Floors::small(whole.width, whole.height);
        found.large |= surface.small && !small;
        let floor = floors_of(theme, small).corner;
        let radius = round(surface.corner, whole);
        let mut lacks = 0.0_f64;
        for thing in things(tree, id) {
            let right = whole.width - thing.at.x - thing.at.width;
            let below = whole.height - thing.at.y - thing.at.height;
            // A side that something is over is not made better by more room.
            let sides = [thing.at.x, right].into_iter().filter(|side| *side >= 0.0);
            let near = sides.fold(f64::INFINITY, f64::min);
            for down in [thing.at.y, below] {
                lacks = lacks.max(clear_of_corner(radius, down, floor) - near);
            }
        }
        if lacks > HAIR {
            let inline = element.laid().inline;
            // Past the whole of the curve is always far enough.
            let clear = (inline + lacks).min(radius.max(inline));
            // Room across can make a narrow surface rounder, which asks for a
            // little more, and so on. Whole points come to an end sooner.
            found.clear = if coarse { clear.ceil() } else { clear };
        }
        if found != element.laid().found {
            more.push((id, found));
        }
    }
    let any = !more.is_empty();
    for (id, found) in more {
        if let Some(laid) = tree.laid_mut(id) {
            laid.found = found;
        }
        tree.mark(id, Change::LAYOUT);
    }
    any
}

/// Core's floors for a surface drawn with `theme`.
pub(crate) fn floors_of(theme: &Theme, small: bool) -> Floors {
    Floors::of(theme.used().density, small)
}

/// How round the corners of a surface of this size really are.
pub(crate) fn round(corner: f64, whole: Frame) -> f64 {
    const HALF: f64 = 0.5;
    let most = whole.width.min(whole.height).max(0.0) * HALF;
    if corner.is_nan() {
        0.0
    } else {
        corner.clamp(0.0, most)
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "Taffy works in single precision, which holds a screen's points to a ten-thousandth"
)]
fn single(points: f64) -> f32 {
    if points.is_finite() {
        points as f32
    } else {
        0.0
    }
}

fn node(id: ElementId) -> NodeId {
    NodeId::from(id.to_bits())
}

fn element(id: NodeId) -> ElementId {
    ElementId::from_bits(id.into())
}

/// The element tree, as Taffy reads and writes one.
struct Engine<'a> {
    tree: &'a mut Tree,
    measure: &'a dyn Measure,
    placed: Vec<ElementId>,
    /// For a name that finds nothing, which Taffy never asks for: it only
    /// names what the tree gave it.
    nothing: Style,
}

impl Engine<'_> {
    /// A group's own style, for what it holds.
    fn style(&self, id: NodeId) -> &Style {
        self.tree.get(element(id)).map_or(&self.nothing, |e| {
            let laid = e.laid();
            match &laid.ready.stacked {
                Some(stacked) if laid.is_stacked => stacked,
                _ => &laid.ready.style,
            }
        })
    }

    /// An element's style, for what holds it.
    fn item_style(&self, id: NodeId) -> &Style {
        self.tree.get(element(id)).map_or(&self.nothing, |e| {
            let above = e.parent().and_then(|p| self.tree.get(p));
            match &e.laid().ready.under_stacked {
                Some(under) if above.is_some_and(|a| a.laid().is_stacked) => under,
                _ => e
                    .laid()
                    .ready
                    .as_item
                    .as_deref()
                    .unwrap_or(&e.laid().ready.style),
            }
        })
    }
}

impl taffy::TraversePartialTree for Engine<'_> {
    type ChildIter<'a>
        =
        std::iter::Map<std::iter::Copied<std::slice::Iter<'a, ElementId>>, fn(ElementId) -> NodeId>
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        self.tree
            .get(element(parent))
            .map_or(&[][..], |e| e.children())
            .iter()
            .copied()
            .map(node)
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.tree
            .get(element(parent))
            .map_or(0, |e| e.children().len())
    }

    fn get_child_id(&self, parent: NodeId, at: usize) -> NodeId {
        self.tree
            .get(element(parent))
            .and_then(|e| e.children().get(at).copied())
            .map_or(parent, node)
    }
}

impl taffy::LayoutPartialTree for Engine<'_> {
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type CustomIdent = <Style as taffy::CoreStyle>::CustomIdent;

    fn get_core_container_style(&self, id: NodeId) -> &Style {
        self.style(id)
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        if let Some(laid) = self.tree.laid_mut(element(id)) {
            laid.layout = *layout;
            self.placed.push(element(id));
        }
    }

    fn compute_child_layout(&mut self, id: NodeId, input: LayoutInput) -> LayoutOutput {
        taffy::compute_cached_layout(self, id, input, |engine, id, input| {
            let kind = engine.tree.get(element(id)).map(crate::tree::Element::kind);
            let mut output = match kind {
                Some(Kind::Group(_)) => group_in(engine, id, input),
                Some(Kind::Rows(_)) => rows_in(engine, id, input),
                Some(Kind::Scroll(axis)) => scroll_in(engine, id, *axis, input),
                Some(Kind::Field(asked, lines)) => {
                    let asked = (*asked, *lines);
                    field_in(engine, id, asked, input)
                }
                kind => {
                    let (words, asked) = match kind {
                        Some(Kind::Text(words, asked)) => (words.as_str(), *asked),
                        _ => ("", Type::default()),
                    };
                    let measure = engine.measure;
                    let theme = engine.tree.theme(element(id));
                    taffy::compute_leaf_layout(
                        input,
                        engine.style(id),
                        |_, _| 0.0,
                        |known, room| words_in(measure, theme, (words, asked), known, room),
                    )
                }
            };
            if input.run_mode == RunMode::PerformLayout {
                taffy::compute_oof_layout(engine, id, &mut output);
            }
            output
        })
    }
}

/// Less than anyone can see, and more than single precision loses on a screen.
pub(crate) const HAIR: f64 = 1.0 / 128.0; // lint-tokens: allow(rounding, not a size)

/// Lays out a group in the room it is offered.
///
/// Where nothing says how wide it is, it is as wide as what it holds would be
/// without breaking a line, or the room where that is less, but no narrower
/// than its longest word. Taffy leaves that to its caller: by itself it gives
/// a row what its parts start from, however little is offered and whatever is
/// in them.
///
/// A row whose parts go one above the other when they run out of room (core's
/// `stack` and `reflow`) does so here, where the room is known: it is a row
/// while every part has its minimum.
fn group_in(engine: &mut Engine<'_>, id: NodeId, input: LayoutInput) -> LayoutOutput {
    let stacks = |engine: &mut Engine<'_>, is: bool| {
        if let Some(laid) = engine.tree.laid_mut(element(id)) {
            laid.is_stacked = is;
        }
    };
    let laid = engine.tree.get(element(id)).map(Element::laid);
    if laid.is_some_and(|l| l.ready.stacked.is_some()) {
        let room = match (input.known_dimensions.width, input.available_space.width) {
            (Some(width), _) | (None, AvailableSpace::Definite(width)) => width,
            // As narrow as it can be is one above the other.
            (None, AvailableSpace::MinContent) => 0.0,
            (None, AvailableSpace::MaxContent) => f32::INFINITY,
        };
        stacks(engine, false);
        let least = width_of(engine, id, input, AvailableSpace::MinContent);
        stacks(engine, least > room + single(HAIR));
    }
    let mut fits = input;
    if input.known_dimensions.width.is_none() {
        // Core's minimum is raised to what the parts need, and never the other
        // way: nothing is clipped. `look_again` lifts a maximum they need more
        // than.
        let laid = engine.tree.get(element(id)).map(Element::laid);
        let own = laid.map_or((0.0, None), |l| {
            (single(l.ready.least), l.ready.most.map(single))
        });
        let narrowest = if laid.is_some_and(|l| l.ready.fixed) {
            AvailableSpace::MaxContent
        } else {
            AvailableSpace::MinContent
        };
        let least = width_of(engine, id, input, narrowest).max(own.0);
        let width = if input.available_space.width == AvailableSpace::MinContent {
            least
        } else {
            let most = width_of(engine, id, input, AvailableSpace::MaxContent).max(own.0);
            match input.available_space.width {
                AvailableSpace::Definite(room) => least.max(room).min(most),
                _ => most,
            }
        };
        let width = own.1.map_or(width, |most| width.min(most));
        fits.known_dimensions.width = Some(width);
    }
    let laid = engine.tree.get(element(id)).map(Element::laid);
    if laid.is_some_and(|l| l.ready.limited && l.needs <= 0.0) {
        let needs = width_of(engine, id, input, AvailableSpace::MinContent);
        if let Some(laid) = engine.tree.laid_mut(element(id)) {
            laid.needs = needs.into();
        }
    }
    taffy::compute_flexbox_layout(engine, id, fits)
}

/// Lays out the rows of a list that are there, one under the other from where
/// it is scrolled to.
fn rows_in(engine: &mut Engine<'_>, id: NodeId, input: LayoutInput) -> LayoutOutput {
    let list = element(id);
    let input = as_screen(engine, list, input);
    let children = engine
        .tree
        .get(list)
        .map_or_default(|e| e.children().to_vec());
    let widest = |engine: &mut Engine<'_>, room: AvailableSpace| {
        let alone = LayoutInput {
            run_mode: RunMode::ComputeSize,
            sizing_mode: taffy::SizingMode::InherentSize,
            axis: taffy::RequestedAxis::Horizontal,
            known_dimensions: Size::NONE,
            available_space: Size {
                width: room,
                height: AvailableSpace::MaxContent,
            },
            ..input
        };
        children.iter().fold(0.0_f32, |widest, child| {
            let output =
                taffy::LayoutPartialTree::compute_child_layout(engine, node(*child), alone);
            widest.max(output.size.width)
        })
    };
    let width = match (input.known_dimensions.width, input.available_space.width) {
        (Some(width), _) | (None, AvailableSpace::Definite(width)) => width,
        (None, room) => widest(engine, room),
    };
    let done = input.run_mode == RunMode::PerformLayout;
    let mut outputs = Vec::new();
    if done {
        if let Some((_, list)) = engine.tree.list_mut(list) {
            list.set_width(width.into());
        }
        let row = LayoutInput {
            sizing_mode: taffy::SizingMode::InherentSize,
            axis: taffy::RequestedAxis::Both,
            known_dimensions: Size {
                width: Some(width),
                height: None,
            },
            parent_size: Size {
                width: Some(width),
                height: None,
            },
            available_space: Size {
                width: AvailableSpace::Definite(width),
                height: AvailableSpace::MaxContent,
            },
            ..input
        };
        for child in &children {
            let output = taffy::LayoutPartialTree::compute_child_layout(engine, node(*child), row);
            outputs.push(output.size);
        }
    }
    let Some((rows, state)) = engine.tree.list_mut(list) else {
        return LayoutOutput::HIDDEN;
    };
    let there = state.rows.clone();
    for (row, size) in there.iter().zip(&outputs) {
        state.measured(*row, size.height.into());
    }
    let whole = single(state.whole(rows));
    let height = match (input.known_dimensions.height, input.available_space.height) {
        (Some(height), _) => height,
        (None, AvailableSpace::Definite(room)) => whole.min(room),
        // It scrolls, so what holds it can be as low as it likes.
        (None, AvailableSpace::MinContent) => 0.0,
        (None, AvailableSpace::MaxContent) => whole,
    };
    if done {
        state.settle(rows, height.into());
        let stand: Vec<_> = there
            .iter()
            .map(|row| single(state.stands(rows, *row)))
            .collect();
        for ((child, size), y) in children.iter().zip(outputs).zip(stand) {
            let layout = Layout {
                location: taffy::Point { x: 0.0, y },
                size,
                ..Layout::default()
            };
            taffy::LayoutPartialTree::set_unrounded_layout(engine, node(*child), &layout);
        }
    }
    LayoutOutput::from_outer_size(Size { width, height })
}

/// The size of the screen, for something that scrolls and is all of it. Taffy
/// leaves what is not a box of its own to say so itself.
fn as_screen(engine: &Engine<'_>, id: ElementId, input: LayoutInput) -> LayoutInput {
    let Some(style) = engine.tree.get(id).map(|e| &e.laid().ready.style) else {
        return input;
    };
    let own = |size: Dimension| (!size.is_auto()).then(|| size.value());
    LayoutInput {
        known_dimensions: Size {
            width: input.known_dimensions.width.or(own(style.size.width)),
            height: input.known_dimensions.height.or(own(style.size.height)),
        },
        ..input
    }
}

/// Lays out what scrolls: what it holds is as long as it likes.
fn scroll_in(engine: &mut Engine<'_>, id: NodeId, axis: Axis, input: LayoutInput) -> LayoutOutput {
    let scroller = element(id);
    let input = as_screen(engine, scroller, input);
    let held = engine.tree.get(scroller).map(Element::children);
    let Some(child) = held.and_then(|c| c.first().copied()) else {
        return LayoutOutput::HIDDEN;
    };
    let long = AvailableSpace::MaxContent;
    let (known, room) = (input.known_dimensions, input.available_space);
    let ask = |engine: &mut Engine<'_>, known: Size<Option<f32>>, room: Size<AvailableSpace>| {
        let inner = LayoutInput {
            sizing_mode: taffy::SizingMode::InherentSize,
            axis: taffy::RequestedAxis::Both,
            known_dimensions: known,
            parent_size: known,
            available_space: room,
            ..input
        };
        taffy::LayoutPartialTree::compute_child_layout(engine, node(child), inner).size
    };
    // As much as it wants, up to the room; and as little as anyone likes,
    // because it scrolls.
    let fits = |known: Option<f32>, room: AvailableSpace, whole: f32| match (known, room) {
        (Some(size), _) => size,
        (None, AvailableSpace::Definite(room)) => whole.min(room),
        (None, AvailableSpace::MinContent) => 0.0,
        (None, AvailableSpace::MaxContent) => whole,
    };
    let (size, whole) = match axis {
        Axis::Down => {
            let width = match (known.width, room.width) {
                (Some(width), _) | (None, AvailableSpace::Definite(width)) => width,
                (None, _) => {
                    let room = Size {
                        height: long,
                        ..room
                    };
                    ask(engine, Size::NONE, room).width
                }
            };
            let inner = Size {
                width: Some(width),
                height: None,
            };
            let held = Size {
                width: AvailableSpace::Definite(width),
                height: long,
            };
            let whole = ask(engine, inner, held).height;
            let height = fits(known.height, room.height, whole);
            (Size { width, height }, whole)
        }
        Axis::Across => {
            let inner = Size {
                width: None,
                height: known.height,
            };
            let held = Size {
                width: long,
                ..room
            };
            // At least as wide as its place: what is short fills it.
            let wide = ask(engine, inner, held);
            let width = fits(known.width, room.width, wide.width);
            let whole = wide.width.max(width);
            let inner = Size {
                width: Some(whole),
                ..inner
            };
            let height = ask(engine, inner, held).height;
            let height = known.height.unwrap_or(height);
            (Size { width, height }, whole)
        }
    };
    if input.run_mode == RunMode::PerformLayout {
        put_held(engine, (scroller, child), axis, size, whole);
    }
    LayoutOutput::from_outer_size(size)
}

/// Puts what a scroller holds where it is scrolled to, once both have a size.
fn put_held(
    engine: &mut Engine<'_>,
    (scroller, child): (ElementId, ElementId),
    axis: Axis,
    size: Size<f32>,
    whole: f32,
) {
    let mut inner = size;
    match axis {
        Axis::Down => inner.height = whole,
        Axis::Across => inner.width = whole,
    }
    if let Some(state) = engine.tree.scroller_mut(scroller) {
        let room = match axis {
            Axis::Down => size.height,
            Axis::Across => size.width,
        };
        state.whole = whole.into();
        state.down = state.down.min((whole - room).max(0.0).into());
    }
    let turned = engine.tree.theme(scroller).reads_right_to_left();
    let down = engine
        .tree
        .scroller(scroller)
        .map_or(0.0, |s| single(s.down));
    let location = match axis {
        Axis::Down => taffy::Point { x: 0.0, y: -down },
        Axis::Across if turned => taffy::Point {
            x: size.width - whole + down,
            y: 0.0,
        },
        Axis::Across => taffy::Point { x: -down, y: 0.0 },
    };
    let layout = Layout {
        location,
        size: inner,
        ..Layout::default()
    };
    taffy::LayoutPartialTree::set_unrounded_layout(engine, node(child), &layout);
}

/// Where what is in a scroller stands, for where that is scrolled to.
fn stands(tree: &Tree, id: ElementId, state: crate::scroll::Scroller) -> (f64, f64) {
    let room = tree.get(id).map_or_default(|e| e.frame().width);
    match crate::scroll::axis(tree, id) {
        Some(Axis::Across) if tree.theme(id).reads_right_to_left() => {
            (room - state.whole + state.down, 0.0)
        }
        Some(Axis::Across) => (-state.down, 0.0),
        _ => (0.0, -state.down),
    }
}

/// Puts the rows of a list where they stand now that it was scrolled. No
/// row is laid out for that.
pub(crate) fn put_scrolled(tree: &mut Tree, id: ElementId) {
    if let Some(state) = tree.scroller(id) {
        let at = stands(tree, id, state);
        if let Some(child) = tree.get(id).and_then(|e| e.children().first().copied()) {
            put(tree, child, |_, _| at);
        }
        return;
    }
    let Some(room) = tree.get(id).map(|e| e.frame().height) else {
        return;
    };
    let Some((rows, list)) = tree.list_mut(id) else {
        return;
    };
    list.settle(rows, room);
    let stand: Vec<_> = list
        .rows
        .iter()
        .map(|row| single(list.stands(rows, *row)))
        .collect();
    let children = tree.get(id).map_or_default(|e| e.children().to_vec());
    for (child, y) in children.into_iter().zip(stand) {
        put(tree, child, |_, _| (0.0, y.into()));
    }
}

/// The width a group has as it stands, at its narrowest or its widest.
fn width_of(engine: &mut Engine<'_>, id: NodeId, input: LayoutInput, room: AvailableSpace) -> f32 {
    let alone = LayoutInput {
        run_mode: RunMode::ComputeSize,
        // Whoever asked may have wanted the height alone.
        axis: taffy::RequestedAxis::Horizontal,
        // What was given its width does not take one by itself as well: a part
        // that fills would say it cannot be narrower than it was told to be.
        sizing_mode: if input.known_dimensions.width.is_some() {
            taffy::SizingMode::ContentSize
        } else {
            input.sizing_mode
        },
        known_dimensions: Size::NONE,
        available_space: Size {
            width: room,
            ..input.available_space
        },
        ..input
    };
    let wraps = engine.tree.get(element(id)).filter(|e| match e.kind() {
        Kind::Group(arrange) => arrange.wraps(),
        _ => false,
    });
    if let Some(row) = wraps.filter(|_| room == AvailableSpace::MinContent) {
        // One part to a line. Taffy would take what a part starts from, and
        // one that fills starts from its minimum, whatever is in it.
        let around = 2.0 * single(row.laid().inline);
        let parts = row.children().to_vec();
        // A part's own size counts, though the row's was not asked for.
        let part_alone = LayoutInput {
            sizing_mode: taffy::SizingMode::InherentSize,
            ..alone
        };
        let widest = parts.into_iter().map(|part| {
            taffy::LayoutPartialTree::compute_child_layout(engine, node(part), part_alone)
                .size
                .width
        });
        return widest.fold(0.0, f32::max) + around;
    }
    taffy::compute_flexbox_layout(engine, id, alone).size.width
}

/// A letter with nothing special about it, for how tall a line is.
const LETTER: &str = "x";

/// A field takes the width there is, and is as tall as its words, or as the
/// lines it has at the least.
fn field_in(
    engine: &mut Engine<'_>,
    id: NodeId,
    (asked, lines): (Type, core::num::NonZeroU32),
    input: LayoutInput,
) -> LayoutOutput {
    let element = element(id);
    let theme = engine.tree.theme(element);
    let measure = engine.measure;
    let words = engine.tree.field(element).map_or("", |k| k.editor.words());
    let paragraphs = matches!(engine.tree.field(element), Some(k) if k.paragraphs());
    let line = measure.words(LETTER, asked, Room::Widest, theme).height;
    let least = line * f64::from(lines.get());
    let size = |known: Size<Option<f32>>, room: Size<AvailableSpace>| {
        let wide = known.width.unwrap_or(match room.width {
            AvailableSpace::Definite(width) => width,
            // What asks how wide it would be gets no answer that a word it holds
            // could change.
            _ => 0.0,
        });
        let tall = if paragraphs && wide > 0.0 {
            let room = Room::Within(f64::from(wide));
            measure.words(words, asked, room, theme).height
        } else {
            0.0
        };
        Size {
            width: wide,
            height: known.height.unwrap_or(single(tall.max(least))),
        }
    };
    taffy::compute_leaf_layout(input, engine.style(id), |_, _| 0.0, size)
}

fn words_in(
    measure: &dyn Measure,
    theme: &Theme,
    (words, asked): (&str, Type),
    known: Size<Option<f32>>,
    room: Size<AvailableSpace>,
) -> Size<f32> {
    let within = match (known.width, room.width) {
        // A text that is given the very width it asked for must not break: in
        // single precision that width can come back a hair less.
        (Some(width), _) | (None, AvailableSpace::Definite(width)) => {
            Room::Within(f64::from(width) + HAIR)
        }
        (None, AvailableSpace::MaxContent) => Room::Widest,
        (None, AvailableSpace::MinContent) => Room::Narrowest,
    };
    let size = if words.is_empty() {
        Words::default()
    } else {
        measure.words(words, asked, within, theme)
    };
    Size {
        width: known.width.unwrap_or(single(size.width)),
        height: known.height.unwrap_or(single(size.height)),
    }
}

impl CacheTree for Engine<'_> {
    fn cache_get(&self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.tree.get(element(id))?.laid().cache.get(input)
    }

    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        if let Some(laid) = self.tree.laid_mut(element(id)) {
            laid.cache.store(input, output);
        }
    }

    fn cache_clear(&mut self, id: NodeId) {
        if let Some(laid) = self.tree.laid_mut(element(id)) {
            laid.cache.clear();
        }
    }
}

/// Nothing leaves the flow here: what floats over the rest is the overlay
/// layer's (F-08), which has a tree of its own.
impl taffy::LayoutContainingBlock for Engine<'_> {
    type OofItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_oof_item_style(&self, id: NodeId) -> &Style {
        self.style(id)
    }

    fn clear_hoisted_children(&mut self, _: NodeId) {}

    fn add_hoisted_children(&mut self, _: NodeId, _: &[NodeId]) {}
}

impl taffy::LayoutFlexboxContainer for Engine<'_> {
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;
    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: NodeId) -> &Style {
        self.style(id)
    }

    fn get_flexbox_child_style(&self, id: NodeId) -> &Style {
        self.item_style(id)
    }
}
