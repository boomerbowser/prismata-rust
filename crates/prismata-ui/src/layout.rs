//! Where everything stands (design 01 §6): Taffy's flexbox over the element
//! tree itself, for the parts that have changed and no others.
//!
//! Core's floors are held here (S-10): room that a layout asks for and that is
//! under a floor is raised to it, and [`Raised`] says so.
//! [`audit`](crate::audit) then measures what came out, by other means.

use std::collections::HashMap;
use std::rc::Rc;

use taffy::prelude::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, FlexWrap, JustifyContent,
    LengthPercentage, LengthPercentageAuto, NodeId, Rect, Size,
};
use taffy::{Cache, CacheTree, Layout, LayoutInput, LayoutOutput, RunMode, Style};

use crate::audit::things;
use crate::layer::Limits;
use crate::space::{Floors, Space};
use crate::theme::Theme;
use crate::tree::{Change, ElementId, Kind, Tree};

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
    /// Those that do not fit go to a new line.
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
}

/// The width text may take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Room {
    /// All it wants: no line is broken.
    Widest,
    /// As little as it can: every line is broken where it may be.
    Narrowest,
    /// This many points.
    Within(f64),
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

/// Measures words. `prismata-text` does it with real fonts (F-10); a test
/// answers by itself.
pub trait Measure {
    /// How much room `words` take in `room`, in the typeface and at the size
    /// that `theme` says.
    ///
    /// `above` and `below` are the same in every `room`: core's floors are
    /// measured to the capital letters, and not to the line around them.
    fn words(&self, words: &str, room: Room, theme: &Theme) -> Words;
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

/// Keeps an outermost element in its room. `widest` is what it asked for
/// itself.
fn within(style: &mut Style, bounds: Bounds, widest: Option<f64>) {
    match bounds {
        // A screen is as wide as it is, whatever is on it.
        Bounds::Screen(viewport) => {
            style.size.width = Dimension::length(single(viewport.width));
            if let Some(height) = viewport.height {
                style.size.height = Dimension::length(single(height));
            }
        }
        Bounds::Float(limits) => {
            let widest = widest.map_or(limits.width, |w| w.min(limits.width));
            style.max_size.width = LengthPercentageAuto::length(single(widest));
            if limits.least_width > 0.0 {
                let least = limits.least_width.min(widest);
                style.min_size.width = LengthPercentageAuto::length(single(least));
            }
            if let Some(height) = limits.height {
                style.max_size.height = LengthPercentageAuto::length(single(height));
            }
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

/// What only shows on a surface that has a size. Both only ever grow, so
/// laying out ends.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Found {
    /// The room across that the curve of its corners asks for.
    clear: f64,
    /// It was meant to be small, and is not.
    large: bool,
}

/// What layout keeps with an element.
#[derive(Debug, Clone, Default)]
pub(crate) struct Laid {
    style: Style,
    cache: Cache,
    layout: Layout,
    holds: Holds,
    /// What was found out about it once it had a size.
    found: Found,
    /// Above and below the letters of a text.
    pub(crate) letters: (f64, f64),
    /// The room across that it has.
    inline: f64,
    pub(crate) frame: Frame,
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
        prepare(tree, root, &task, &mut raised);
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
fn prepare(tree: &mut Tree, id: ElementId, task: &Task<'_>, raised: &mut Vec<Raised>) -> Holds {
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
    if let Kind::Text(words) = &kind
        && !words.is_empty()
    {
        let size = task.measure.words(words, Room::Widest, &theme);
        letters = (size.above, size.below);
    }
    let widest = match &kind {
        Kind::Group(arrange) => arrange.max_width,
        _ => None,
    };
    let mut inside = Holds::default();
    for child in element.children().to_vec() {
        inside = inside.and(prepare(tree, child, task, raised));
    }
    let mut inline = 0.0;
    let (holds, mut style, given) = match kind {
        Kind::Text(_) => (
            Holds {
                text: Some(letters.0.min(letters.1)),
                ..Holds::default()
            },
            // By itself it gives way down to its longest word, and no further.
            Style::default(),
            Vec::new(),
        ),
        Kind::Mark(size) => (
            Holds {
                mark: true,
                ..Holds::default()
            },
            Style {
                size: Size {
                    width: Dimension::length(single(size)),
                    height: Dimension::length(single(size)),
                },
                flex_shrink: 0.0,
                ..Style::default()
            },
            Vec::new(),
        ),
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
    if id == task.root {
        within(&mut style, task.bounds, widest);
    }
    tree.laid_out(id);
    if let Some(laid) = tree.laid_mut(id) {
        laid.found = found;
        laid.inline = inline;
        laid.letters = letters;
        laid.style = style;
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
        flex_wrap: if arrange.wrap {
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
        let Kind::Group(Arrange {
            surface: Some(surface),
            ..
        }) = element.kind()
        else {
            continue;
        };
        let whole = element.frame();
        let mut found = element.laid().found;
        let theme = tree.scope(element.scope());
        let small = Floors::small(whole.width, whole.height, theme.text_scale());
        found.large |= surface.small && !small;
        let floor = floors_of(theme, small).corner;
        let radius = round(surface.corner, whole);
        let mut lacks = 0.0_f64;
        for thing in things(tree, id) {
            let right = whole.width - thing.at.x - thing.at.width;
            let below = whole.height - thing.at.y - thing.at.height;
            for down in [thing.at.y, below] {
                let needs = clear_of_corner(radius, down, floor);
                lacks = lacks.max(needs - thing.at.x.min(right));
            }
        }
        if lacks > HAIR {
            let clear = element.laid().inline + lacks;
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
    Floors::of(theme.used().density, small, theme.text_scale())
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
    fn style(&self, id: NodeId) -> &Style {
        self.tree
            .get(element(id))
            .map_or(&self.nothing, |e| &e.laid().style)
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
                kind => {
                    let words = match kind {
                        Some(Kind::Text(words)) => words.as_str(),
                        _ => "",
                    };
                    let measure = engine.measure;
                    let theme = engine.tree.theme(element(id));
                    taffy::compute_leaf_layout(
                        input,
                        engine.style(id),
                        |_, _| 0.0,
                        |known, room| words_in(measure, theme, words, known, room),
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

/// Lays out a group in the room it is offered. Taffy gives one with nothing to
/// stretch it the room of its longest unbroken line, however little is offered.
/// So that text wraps instead of leaving the screen, one that is wider than its
/// room takes the room, or its longest word where that is wider still.
fn group_in(engine: &mut Engine<'_>, id: NodeId, input: LayoutInput) -> LayoutOutput {
    let output = taffy::compute_flexbox_layout(engine, id, input);
    let (None, AvailableSpace::Definite(room)) =
        (input.known_dimensions.width, input.available_space.width)
    else {
        return output;
    };
    if output.size.width <= room {
        return output;
    }
    let mut narrow = input;
    narrow.available_space.width = AvailableSpace::MinContent;
    narrow.run_mode = RunMode::ComputeSize;
    let least = taffy::compute_flexbox_layout(engine, id, narrow).size.width;
    let mut fits = input;
    fits.known_dimensions.width = Some(least.max(room).min(output.size.width));
    taffy::compute_flexbox_layout(engine, id, fits)
}

fn words_in(
    measure: &dyn Measure,
    theme: &Theme,
    words: &str,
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
        measure.words(words, within, theme)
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
        self.style(id)
    }
}
