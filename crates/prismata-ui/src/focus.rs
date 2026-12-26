//! What has the focus, and what is next (design 04 §3.3).
//!
//! There is one engine for a keyboard, a remote, a game controller and a
//! switch. Tab goes from stop to stop in reading order. A part that is one stop
//! ([`Walk`]) is gone through with the arrows, and remembers where the person
//! left it. A remote goes to what is nearest on the screen, in the part it is
//! in first.
//!
//! The focus outlives the element that has it. A list row that is made anew, or
//! a menu that becomes a sheet, has other elements, so what has the focus is
//! kept as a place ([`Spot`]) and looked for again.

use prismata_core::model::KeyboardPattern;

use crate::layer::{Layer, LayerId};
use crate::layout::Frame;
use crate::scroll::has_more;
use crate::tree::{Element, ElementId, Tree};
use crate::view::ViewId;

/// What an element is to the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a thing of its own that a view says"
)]
pub struct Stop {
    /// It can be pressed.
    pub presses: bool,
    /// It can be seen and not used.
    pub disabled: bool,
    /// It comes before its neighbours.
    pub first: bool,
    /// It takes typed text.
    pub text: bool,
    /// A remote takes hold of it.
    pub grips: bool,
    /// It is another number whenever it is to have the focus.
    pub asks: u32,
    /// What it is called.
    pub name: Option<u64>,
}

impl Stop {
    /// What it is when another view of the same element says this too.
    pub(crate) fn and(self, outer: Self) -> Self {
        Self {
            presses: self.presses || outer.presses,
            disabled: self.disabled || outer.disabled,
            first: self.first || outer.first,
            text: self.text || outer.text,
            grips: self.grips || outer.grips,
            asks: if outer.asks == 0 {
                self.asks
            } else {
                outer.asks
            },
            name: outer.name.or(self.name),
        }
    }
}

/// Which keys go through a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    /// Tab: each thing in it is a stop. It is a part because a remote goes
    /// through it before it leaves, and comes back to where it was.
    #[default]
    Each,
    /// Left and Right, in reading order. All of it is one stop.
    Row,
    /// Up and Down. All of it is one stop.
    Column,
    /// All four, to what is nearest. All of it is one stop.
    Grid,
}

/// How the focus goes through a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Walk {
    /// Which keys.
    pub way: Way,
    /// After the last comes the first.
    pub around: bool,
    /// What the arrows come to is pressed, as in a radio group.
    pub chooses: bool,
}

impl Walk {
    /// Each thing in it is a stop.
    pub const EACH: Self = Self::of(Way::Each);
    /// One stop, gone through with Left and Right.
    pub const ROW: Self = Self::of(Way::Row);
    /// One stop, gone through with Up and Down.
    pub const COLUMN: Self = Self::of(Way::Column);
    /// One stop, gone through with all four arrows.
    pub const GRID: Self = Self::of(Way::Grid);

    /// The way through a component of one of core's keyboard patterns
    /// (CONTRACT §16). Nothing where each thing in it is a stop by itself. The
    /// listboxes core rules are chips in a row; a select's list, and a combobox's,
    /// is a column.
    #[must_use]
    pub const fn of_pattern(pattern: KeyboardPattern) -> Option<Self> {
        match pattern {
            KeyboardPattern::Grid => Some(Self::GRID),
            KeyboardPattern::Buttons | KeyboardPattern::Separator => None,
            KeyboardPattern::Tree | KeyboardPattern::Combobox => Some(Self::COLUMN),
            KeyboardPattern::Listbox => Some(Self::ROW),
            KeyboardPattern::RadioGroup => Some(Self::ROW.around().chooses()),
            KeyboardPattern::Menu => Some(Self::COLUMN.around()),
        }
    }

    const fn of(way: Way) -> Self {
        Self {
            way,
            around: false,
            chooses: false,
        }
    }

    /// After the last comes the first.
    #[must_use]
    pub const fn around(mut self) -> Self {
        self.around = true;
        self
    }

    /// What the arrows come to is pressed.
    #[must_use]
    pub const fn chooses(mut self) -> Self {
        self.chooses = true;
        self
    }

    fn one(self) -> bool {
        self.way != Way::Each
    }
}

/// A way on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Toward {
    /// Up.
    Up,
    /// Down.
    Down,
    /// Left.
    Left,
    /// Right.
    Right,
}

impl Toward {
    fn back(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Up,
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// A place the focus is at.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Spot {
    pub(crate) element: ElementId,
    path: Vec<ViewId>,
    name: Option<u64>,
    /// What floats, that it is in.
    pub(crate) layer: Option<LayerId>,
}

impl Spot {
    pub(crate) fn of(tree: &Tree, element: ElementId) -> Self {
        let e = tree.get(element);
        Self {
            element,
            path: e.map_or_default(|e| e.path().to_vec()),
            name: stop(tree, element).and_then(|s| s.name),
            layer: tree.layer_of(element).map(Layer::id),
        }
    }

    /// The same, in what floats in the place of what it was in.
    pub(crate) fn in_layer(self, layer: LayerId) -> Self {
        Self {
            layer: Some(layer),
            ..self
        }
    }
}

/// What an element is to the focus. What scrolls and holds nothing the focus
/// can come to is a stop itself, or a keyboard could not read it. What does hold
/// something is none, because one stop more is a nuisance (CONTRACT §9).
pub(crate) fn stop(tree: &Tree, id: ElementId) -> Option<Stop> {
    let element = tree.get(id)?;
    let said = element.stop();
    let scrolls = said.is_none() && has_more(tree, id);
    let alone = || {
        element
            .children()
            .iter()
            .all(|c| all_in(tree, *c).is_empty())
    };
    said.or_else(|| (scrolls && alone()).then(Stop::default))
}

fn goes_through(tree: &Tree, id: ElementId) -> Option<Walk> {
    tree.get(id)?.walk()
}

fn usable(tree: &Tree, id: ElementId) -> bool {
    stop(tree, id).is_some_and(|s| !s.disabled)
}

/// The parts an element is in, the innermost first.
pub(crate) fn parts(tree: &Tree, id: ElementId) -> impl Iterator<Item = ElementId> {
    let above = |id: ElementId| tree.get(id).and_then(Element::parent);
    std::iter::successors(above(id), move |id| above(*id))
        .filter(|id| goes_through(tree, *id).is_some())
}

// ------------------------------------------------------------ reading order

/// Goes through what can have the focus, in reading order.
struct Order<'a> {
    tree: &'a Tree,
    /// What has it now: it stands for the part it is in.
    at: Option<ElementId>,
    /// Goes into parts that are one stop, too.
    all: bool,
    /// Does not go into what can have the focus itself.
    flat: bool,
    out: Vec<ElementId>,
}

impl Order<'_> {
    fn visit(&mut self, id: ElementId) {
        let Some(element) = self.tree.get(id) else {
            return;
        };
        if stop(self.tree, id).is_some() {
            self.out.push(id);
            if self.flat {
                return;
            }
        }
        if !self.all && element.walk().is_some_and(Walk::one) {
            self.out.extend(entry(self.tree, id, self.at));
        } else {
            for child in element.children() {
                self.visit(*child);
            }
        }
    }

    /// Also what floats beside something in it, after what it floats beside.
    fn visit_window(&mut self, id: ElementId, layers: &mut Vec<Layer>) {
        let Some(element) = self.tree.get(id) else {
            return;
        };
        if stop(self.tree, id).is_some() {
            self.out.push(id);
        }
        let one = element.walk().is_some_and(Walk::one);
        if one {
            self.out.extend(entry(self.tree, id, self.at));
        } else {
            for child in element.children() {
                self.visit_window(*child, layers);
            }
        }
        // One at a time: what it holds may take others with it.
        while let Some(next) = layers.iter().position(|l| {
            l.trigger
                .is_some_and(|t| t == id || (one && self.tree.is_in(t, id)))
        }) {
            let layer = layers.remove(next);
            if let Some(element) = layer.element {
                self.visit_window(element, layers);
            }
        }
    }
}

/// Every element in `from` that can have the focus, and what floats not
/// counted.
pub(crate) fn all_in(tree: &Tree, from: ElementId) -> Vec<ElementId> {
    let mut order = Order {
        tree,
        at: None,
        all: true,
        flat: false,
        out: Vec::new(),
    };
    order.visit(from);
    order.out
}

/// The stops of the screen, in the order Tab goes through them. Where
/// something modal is open they are those in and over it.
pub(crate) fn stops(tree: &Tree, root: ElementId, at: Option<ElementId>) -> Vec<ElementId> {
    let modal = tree.layers().iter().rposition(|l| l.float.modal);
    let mut layers = tree
        .layers()
        .iter()
        .skip(modal.map_or(0, |m| m.saturating_add(1)))
        .cloned()
        .collect::<Vec<_>>();
    let from = match modal.and_then(|m| tree.layers().get(m)) {
        None => Some(root),
        Some(modal) => modal.element,
    };
    let mut order = Order {
        tree,
        at,
        all: false,
        flat: false,
        out: Vec::new(),
    };
    if let Some(from) = from {
        order.visit_window(from, &mut layers);
    }
    // What was opened from beneath something modal, after it.
    while !layers.is_empty() {
        if let Some(element) = layers.remove(0).element {
            order.visit_window(element, &mut layers);
        }
    }
    let here = |id: &ElementId| Some(*id) == at || usable(tree, *id);
    order.out.into_iter().filter(here).collect()
}

/// What Tab goes to from what has the focus: the next stop, or the one before.
/// Nothing at either end, where the focus leaves the library.
pub(crate) fn tab(
    tree: &Tree,
    root: ElementId,
    at: Option<ElementId>,
    back: bool,
) -> Option<ElementId> {
    let stops = stops(tree, root, at);
    let here = at.and_then(|at| stops.iter().position(|s| *s == at));
    let contained = tree.layers().iter().any(|l| l.float.modal);
    match (here, back) {
        (None, false) => stops.first(),
        (None, true) => stops.last(),
        (Some(i), false) => stops
            .get(i.saturating_add(1))
            .or_else(|| stops.first().filter(|_| contained)),
        (Some(i), true) => i
            .checked_sub(1)
            .and_then(|i| stops.get(i))
            .or_else(|| stops.last().filter(|_| contained)),
    }
    .copied()
}

// ------------------------------------------------------------------- parts

/// What is in a part and not in a part of that: its items. A part inside it
/// that is one stop stands for itself, as what the focus comes to there. What an
/// item holds is gone into with Right, and is not another item.
pub(crate) fn items(tree: &Tree, part: ElementId, at: Option<ElementId>) -> Vec<ElementId> {
    let mut order = Order {
        tree,
        at,
        all: false,
        flat: true,
        out: Vec::new(),
    };
    for child in tree.get(part).map_or(&[][..], Element::children) {
        order.visit(*child);
    }
    order.out
}

/// What the focus comes to in a part: what has it, the first by its own word,
/// what had it last, or the first that can be used.
pub(crate) fn entry(tree: &Tree, part: ElementId, at: Option<ElementId>) -> Option<ElementId> {
    if at.is_some_and(|at| at != part && tree.is_in(at, part)) {
        return at;
    }
    let items = items(tree, part, None);
    let find = |want: &dyn Fn(ElementId) -> bool| items.iter().copied().find(|id| want(*id));
    let last = tree.remembered(part);
    find(&|id| stop(tree, id).is_some_and(|s| s.first && !s.disabled))
        .or_else(|| last.and_then(|spot| same(tree, &items, spot)))
        .or_else(|| find(&|id| usable(tree, id)))
        .or_else(|| items.first().copied())
}

/// What the focus comes to when something opens: the first by its own word, or
/// else the first there is, where it is `modal`. After a `touch` that is not a
/// field, which would raise the keyboard unasked.
pub(crate) fn opening(
    tree: &Tree,
    layer: ElementId,
    modal: bool,
    touch: bool,
) -> Option<ElementId> {
    let all = all_in(tree, layer);
    let first = |id: &ElementId| stop(tree, *id).is_some_and(|s| s.first && !s.disabled);
    let marked = all.iter().copied().find(first);
    marked.or_else(|| {
        let mut order = Order {
            tree,
            at: None,
            all: false,
            flat: false,
            out: Vec::new(),
        };
        if modal {
            order.visit(layer);
        }
        let types = |id| touch && stop(tree, id).is_some_and(|s| s.text);
        let mut all = order.out.into_iter();
        all.find(|id| usable(tree, *id) && !types(*id))
    })
}

// ------------------------------------------------------------- found again

/// The very thing a spot was, among `these`: its element, one of its name, or
/// one made by the same view.
fn same(tree: &Tree, these: &[ElementId], spot: &Spot) -> Option<ElementId> {
    let find = |want: &dyn Fn(ElementId) -> bool| these.iter().copied().find(|id| want(*id));
    let named = |id| spot.name.is_some() && stop(tree, id).and_then(|s| s.name) == spot.name;
    let path = |id| tree.get(id).is_some_and(|e| e.path() == spot.path);
    find(&|id| id == spot.element)
        .or_else(|| find(&named))
        .or_else(|| find(&path))
}

/// Whether the focus can be at an element.
pub(crate) fn holds(tree: &Tree, id: ElementId) -> bool {
    stop(tree, id).is_some() && tree.reachable(id)
}

/// Finds what a spot is now. `near` also takes the nearest thing to it where
/// it is gone, as a person who only has keys needs.
pub(crate) fn find(tree: &Tree, root: ElementId, spot: &Spot, near: bool) -> Option<ElementId> {
    if holds(tree, spot.element) {
        return Some(spot.element);
    }
    let from = match spot.layer {
        None => Some(root),
        Some(id) => {
            let layer = tree.layers().iter().find(|l| l.id == id);
            layer.and_then(|l| l.element)
        }
    }?;
    let all = all_in(tree, from);
    let all: Vec<_> = all.into_iter().filter(|id| holds(tree, *id)).collect();
    if let Some(found) = same(tree, &all, spot) {
        return Some(found);
    }
    if !near {
        return None;
    }
    // Beside where it was: as much of the way to it as there still is, and then
    // what comes after it before what comes before.
    let rank = |id: &ElementId| {
        let path = tree.get(*id).map_or(&[][..], Element::path);
        let shared = path.iter().zip(&spot.path).take_while(|(a, b)| a == b);
        let shared = shared.count();
        let step = |path: &[ViewId]| path.get(shared).map_or(0, |v| v.0);
        let (now, was) = (step(path), step(&spot.path));
        (
            core::cmp::Reverse(shared),
            stop(tree, *id).is_some_and(|s| s.disabled),
            now < was,
            now.abs_diff(was),
        )
    };
    all.into_iter().min_by_key(rank)
}

// ------------------------------------------------------------ on the screen

/// How far apart two things are, for someone who goes from one toward the
/// other. Nothing where the second is not that way.
fn apart(from: Frame, to: Frame, toward: Toward) -> Option<[f64; 3]> {
    // As if the way were always to the right: from where to where along it,
    // and from where to where across.
    let turned = |f: Frame| {
        let (across, down) = ((f.x, f.x + f.width), (f.y, f.y + f.height));
        match toward {
            Toward::Right => (across, down),
            Toward::Left => ((-across.1, -across.0), down),
            Toward::Down => (down, across),
            Toward::Up => ((-down.1, -down.0), across),
        }
    };
    let (here, level) = turned(from);
    let (there, other) = turned(to);
    let ahead = (here.0 < there.0 || here.1 <= there.0) && here.1 < there.1;
    if !ahead {
        return None;
    }
    let on = (there.0 - here.1).max(0.0);
    let in_line = other.0 < level.1 && level.0 < other.1;
    let aside = ((other.0 + other.1) - (level.0 + level.1)).abs() / 2.0;
    // Up and down no row is leapt over. To the side, what is further off its
    // own row is in another.
    let across = matches!(toward, Toward::Left | Toward::Right);
    let far = if in_line || !across {
        on
    } else {
        on + 2.0 * aside
    };
    // Of two as near as each other, the one more in line.
    Some([f64::from(u8::from(!in_line)), far, aside])
}

/// Where an element stands in the window, and of a part only as much as holds
/// what the focus can come to: a row may be wide and have one thing at its
/// start.
fn filled(tree: &Tree, id: ElementId) -> Frame {
    if !is_part(tree, id) {
        return tree.in_window(id);
    }
    let all = all_in(tree, id).into_iter().map(|id| tree.in_window(id));
    let both = |a: Frame, b: Frame| {
        let (x, y) = (a.x.min(b.x), a.y.min(b.y));
        Frame {
            x,
            y,
            width: (a.x + a.width).max(b.x + b.width) - x,
            height: (a.y + a.height).max(b.y + b.height) - y,
        }
    };
    all.reduce(both).unwrap_or_else(|| tree.in_window(id))
}

/// The nearest of `these` that way.
fn nearest(tree: &Tree, from: Frame, these: &[ElementId], toward: Toward) -> Option<ElementId> {
    let mut best: Option<(ElementId, [f64; 3])> = None;
    for id in these {
        if let Some(d) = apart(from, filled(tree, *id), toward)
            && best.is_none_or(|(_, b)| d < b)
        {
            best = Some((*id, d));
        }
    }
    best.map(|(id, _)| id)
}

/// What stands in a part by itself: what can have the focus, and the parts of
/// it. What those hold is theirs.
fn units(tree: &Tree, part: ElementId) -> Vec<ElementId> {
    let mut units = Vec::new();
    let mut waiting: Vec<_> = tree.get(part).map_or_default(|e| e.children().to_vec());
    waiting.reverse();
    while let Some(id) = waiting.pop() {
        let Some(element) = tree.get(id) else {
            continue;
        };
        if stop(tree, id).is_some() {
            units.push(id);
        } else if element.walk().is_some() {
            if !all_in(tree, id).is_empty() {
                units.push(id);
            }
        } else {
            waiting.extend(element.children().iter().rev());
        }
    }
    units
}

/// What a remote goes to from what has the focus: the nearest that way in the
/// part it is in, or else in the one around that, as far out as `within`. The
/// parts up to `after` were gone through already, and have no more that way. A
/// part it comes to gives what had the focus there last, or what is nearest.
///
/// What can have the focus may hold others that can, as a card with a button.
/// They are gone into onward and come out of backward, in reading order.
pub(crate) fn toward(
    tree: &Tree,
    at: ElementId,
    toward: Toward,
    within: ElementId,
    after: Option<ElementId>,
) -> Option<ElementId> {
    let from = tree.in_window(at);
    let (onward, backward) = if tree.theme(at).reads_right_to_left() {
        (Toward::Left, Toward::Right)
    } else {
        (Toward::Right, Toward::Left)
    };
    if toward == onward
        && let Some(first) = units(tree, at).into_iter().find(|id| usable(tree, *id))
    {
        return Some(first);
    }
    let above = |id: &ElementId| tree.get(*id).and_then(Element::parent);
    let mut level = Some(at);
    let mut looks = after.is_none();
    while let Some(part) = level {
        let one = goes_through(tree, part).is_some_and(Walk::one);
        let holder = part != at && stop(tree, part).is_some();
        if !looks {
            looks = Some(part) == after;
        } else if part == within || holder || (part != at && goes_through(tree, part).is_some()) {
            // What is disabled is passed by, but for the items of one stop.
            let mut these = units(tree, part);
            these.retain(|id| {
                let here = *id == at || tree.is_in(at, *id);
                !here && (one || usable(tree, *id) || is_part(tree, *id))
            });
            while let Some(found) = next_unit(tree, part, at, &these, toward) {
                if let Some(into) = enter(tree, found, from, toward) {
                    return Some(into);
                }
                these.retain(|id| *id != found);
            }
            if holder && toward == backward && usable(tree, part) {
                return Some(part);
            }
        }
        level = if part == within { None } else { above(&part) };
    }
    None
}

/// The nearest unit that way. Of those that would come back here, one that is
/// passed on the way to it is first, or else it might be passed from
/// everywhere and never come to.
fn next_unit(
    tree: &Tree,
    part: ElementId,
    at: ElementId,
    these: &[ElementId],
    toward: Toward,
) -> Option<ElementId> {
    let from = tree.in_window(at);
    let found = nearest(tree, from, these, toward)?;
    let [_, far, _] = apart(from, filled(tree, found), toward)?;
    // What stands for the place the focus is at, among those beside it.
    let all = units(tree, part);
    let here = all.iter().copied().find(|u| tree.is_in(at, *u))?;
    let passed = these.iter().copied().filter(|id| *id != found);
    let passed = passed.filter_map(|id| {
        let [_, on, aside] = apart(from, filled(tree, id), toward)?;
        if on >= far {
            return None;
        }
        let mut others = all.clone();
        others.retain(|u| *u != id);
        let back = nearest(tree, filled(tree, id), &others, toward.back());
        (back == Some(here)).then_some((id, [on, aside]))
    });
    let nearer = |a: &(ElementId, [f64; 2]), b: &(ElementId, [f64; 2])| {
        a.1.partial_cmp(&b.1).unwrap_or(core::cmp::Ordering::Equal)
    };
    passed
        .min_by(nearer)
        .map_or(Some(found), |(id, _)| Some(id))
}

/// Whether it is a part and nothing the focus comes to itself.
fn is_part(tree: &Tree, id: ElementId) -> bool {
    stop(tree, id).is_none() && goes_through(tree, id).is_some()
}

/// What the focus comes to in a unit, from `from`.
fn enter(tree: &Tree, unit: ElementId, from: Frame, toward: Toward) -> Option<ElementId> {
    if !is_part(tree, unit) {
        return Some(unit);
    }
    let all = all_in(tree, unit);
    let first = |id: &&ElementId| stop(tree, **id).is_some_and(|s| s.first && !s.disabled);
    if let Some(first) = all.iter().find(first) {
        return Some(*first);
    }
    if let Some(last) = tree.remembered(unit).and_then(|s| same(tree, &all, s)) {
        return Some(last);
    }
    enter_units(tree, unit, from, toward)
}

/// The nearest thing in `within` that the focus can come to.
fn enter_units(tree: &Tree, within: ElementId, from: Frame, toward: Toward) -> Option<ElementId> {
    let mut these = units(tree, within);
    these.retain(|id| usable(tree, *id) || is_part(tree, *id));
    while let Some(found) = nearest(tree, from, &these, toward).or(these.first().copied()) {
        if let Some(into) = enter(tree, found, from, toward) {
            return Some(into);
        }
        these.retain(|id| *id != found);
    }
    None
}

/// What a remote goes to in what floats: beside what has the focus, where that
/// opened it, or `anywhere` that way, out of what it is in.
pub(crate) fn toward_layers(
    tree: &Tree,
    root: ElementId,
    at: ElementId,
    toward: Toward,
    anywhere: bool,
) -> Option<ElementId> {
    let from = tree.in_window(at);
    let own = |id: ElementId| tree.is_in(at, id);
    let opened = |l: &&Layer| l.trigger.is_some_and(|t| own(t) || tree.is_in(t, at));
    let layers = tree.layers().iter().filter(|l| anywhere || opened(l));
    let mut these: Vec<_> = layers.filter_map(Layer::element).collect();
    if anywhere {
        these.push(root);
    }
    these.retain(|id| !own(*id) && tree.reachable(*id));
    // The screen is all around what floats over it, and is entered last.
    let mut near = these.clone();
    near.retain(|id| *id != root);
    while let Some(found) = nearest(tree, from, &near, toward) {
        let first = usable(tree, found).then_some(found);
        if let Some(into) = first.or_else(|| enter_units(tree, found, from, toward)) {
            return Some(into);
        }
        near.retain(|id| *id != found);
    }
    // Back to what opened it, where that is this way. What is beneath may be
    // nearer, and is covered.
    let trigger = tree.layer_of(at).and_then(Layer::trigger);
    let before = trigger.and_then(|t| all_in(tree, t).into_iter().find(|id| usable(tree, *id)));
    let is_ahead = |id: &ElementId| apart(from, tree.in_window(*id), toward).is_some();
    if let Some(before) = before.filter(|o| anywhere && is_ahead(o) && tree.reachable(*o)) {
        return Some(before);
    }
    let root = these.contains(&root).then_some(root)?;
    let mut these = units(tree, root);
    these.retain(|id| usable(tree, *id) || is_part(tree, *id));
    let found = nearest(tree, from, &these, toward)?;
    enter(tree, found, from, toward)
}
