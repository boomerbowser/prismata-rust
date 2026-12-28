//! The elements that persist between two descriptions of a screen
//! (design 01 §6). The tree is not generic: nothing in it knows the
//! application's types.

use core::num::NonZeroU32;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use prismata_a11y::Says;
use prismata_text::{Fonts, Type};

use crate::basic::Mark;
use crate::field::Kept;
use crate::focus::{Spot, Stop, Walk};
use crate::gesture::Wants;
use crate::layer::{Float, Layer, LayerId, Limits};
use crate::layout::{Arrange, Frame, Laid};
use crate::list::{ListState, Rows};
use crate::scroll::{Axis, Scroller};
use crate::theme::{Axes, Theme};
use crate::view::ViewId;

/// An element of a [`Tree`].
///
/// It names one element for as long as that lives, and nothing afterwards: the
/// place may be used again, under another generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ElementId {
    index: u32,
    generation: u32,
}

impl ElementId {
    /// As one number, for a tree that names its nodes by number.
    pub(crate) fn to_bits(self) -> u64 {
        (u64::from(self.generation) << u32::BITS) | u64::from(self.index)
    }

    pub(crate) fn from_bits(bits: u64) -> Self {
        let half = |bits: u64| u32::try_from(bits & u64::from(u32::MAX)).unwrap_or(u32::MAX);
        Self {
            index: half(bits),
            generation: half(bits >> u32::BITS),
        }
    }
}

/// A part of the screen with a theme of its own. The first is the whole of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ScopeId(usize);

/// What about an element has changed since the last frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Change(u8);

impl Change {
    /// Nothing.
    pub const NONE: Self = Self(0);
    /// Its size or place may be another.
    pub const LAYOUT: Self = Self(1);
    /// It looks different.
    pub const PAINT: Self = Self(1 << 1);
    /// Assistive technology reads it differently.
    pub const ACCESS: Self = Self(1 << 2);
    /// All of these.
    pub const ALL: Self = Self(Self::LAYOUT.0 | Self::PAINT.0 | Self::ACCESS.0);

    /// Both.
    #[must_use]
    pub const fn and(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Whether every part of `other` is in this.
    #[must_use]
    pub const fn has(self, other: Self) -> bool {
        self.0 & other.0 == other.0
    }

    /// This without any part of `other`.
    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    /// Whether it is nothing.
    #[must_use]
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }
}

/// What an element is.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// It holds others, arranged like this.
    Group(Arrange),
    /// Words, and how they ask to be set.
    Text(String, Type),
    /// An icon, or the place of an indicator.
    Mark(Mark),
    /// Rows, of which those in view are there.
    Rows(Rows),
    /// It holds one that may be longer than it is this way.
    Scroll(Axis),
    /// Words that a person changes, how they are set, and how many lines it has
    /// at the least.
    Field(Type, NonZeroU32),
}

/// One element.
#[derive(Debug, Clone)]
pub struct Element {
    kind: Kind,
    parent: Option<ElementId>,
    children: Vec<ElementId>,
    path: Vec<ViewId>,
    /// What of its own has changed.
    own: Change,
    /// What has changed anywhere under it.
    under: Change,
    laid: Laid,
    scope: ScopeId,
    /// What a person can do with it.
    stop: Option<Stop>,
    /// How the focus goes through what it holds.
    walk: Option<Walk>,
    /// The gestures it takes.
    wants: Wants,
    /// What it says of itself to who does not see it. Most say nothing.
    says: Option<Box<Says>>,
}

impl Element {
    pub(crate) fn scope(&self) -> ScopeId {
        self.scope
    }

    pub(crate) fn laid(&self) -> &Laid {
        &self.laid
    }

    /// Where it stands in what holds it, since it was last laid out.
    #[must_use]
    pub fn frame(&self) -> Frame {
        self.laid.frame
    }

    /// What it is.
    #[must_use]
    pub fn kind(&self) -> &Kind {
        &self.kind
    }

    /// The element that holds it. The root has none.
    #[must_use]
    pub fn parent(&self) -> Option<ElementId> {
        self.parent
    }

    /// The elements it holds, in order.
    #[must_use]
    pub fn children(&self) -> &[ElementId] {
        &self.children
    }

    /// The way from the root view to the view that made it, for an event.
    #[must_use]
    pub fn path(&self) -> &[ViewId] {
        &self.path
    }

    /// What a person can do with it. Nothing where the focus never comes.
    #[must_use]
    pub fn stop(&self) -> Option<Stop> {
        self.stop
    }

    /// How the focus goes through what it holds, where it says so.
    #[must_use]
    pub fn walk(&self) -> Option<Walk> {
        self.walk
    }

    /// The gestures it takes.
    #[must_use]
    pub fn wants(&self) -> Wants {
        self.wants
    }

    /// What it says of itself to who does not see it, where it says something.
    #[must_use]
    pub fn says(&self) -> Option<&Says> {
        self.says.as_deref()
    }

    /// What of its own has changed since the last frame.
    #[must_use]
    pub fn changed(&self) -> Change {
        self.own
    }

    /// What has changed anywhere under it, so that a walk may pass it by.
    #[must_use]
    pub fn changed_under(&self) -> Change {
        self.under
    }
}

#[derive(Debug, Clone, Default)]
struct Place {
    generation: u32,
    element: Option<Element>,
}

/// The retained tree.
#[derive(Debug, Clone)]
pub struct Tree {
    /// The theme of each part. The first is always there.
    root: Rc<Theme>,
    scopes: Vec<Option<Rc<Theme>>>,
    /// What stands over the rest, the topmost last.
    layers: Vec<Layer>,
    /// One has opened, closed or changed since the last frame.
    layers_differ: bool,
    opened: u64,
    /// The elements described for a width, and which.
    described_for: HashMap<ElementId, f64>,
    /// What is kept with each list.
    lists: HashMap<ElementId, ListState>,
    /// Where each view that scrolls is scrolled to.
    scrollers: HashMap<ElementId, Scroller>,
    /// What is kept with each field.
    pub(crate) fields: HashMap<ElementId, Kept>,
    /// The typefaces that fields are set in.
    fonts: OnceCell<Rc<Fonts>>,
    /// What had the focus last, in each part it goes through in its own way.
    remembered: HashMap<ElementId, Spot>,
    /// What is to have the focus, because its view asked.
    pub(crate) asked: Option<ElementId>,
    /// The first generation of a new place. A tree made in the place of
    /// another starts after all of that one's, so that no name of an old
    /// element is a new one's.
    first: u32,
    places: Vec<Place>,
    free: Vec<u32>,
    live: usize,
    writes: u64,
}

impl Tree {
    /// An empty one, drawn with `theme`.
    pub(crate) fn new(theme: Rc<Theme>) -> Self {
        Self {
            root: theme,
            scopes: Vec::new(),
            layers: Vec::new(),
            layers_differ: false,
            opened: 0,
            described_for: HashMap::new(),
            lists: HashMap::new(),
            scrollers: HashMap::new(),
            fields: HashMap::new(),
            fonts: OnceCell::new(),
            remembered: HashMap::new(),
            asked: None,
            first: 0,
            places: Vec::new(),
            free: Vec::new(),
            live: 0,
            writes: 0,
        }
    }

    /// An empty one in the place of this, in which no element and no layer has
    /// the name of one that was here.
    pub(crate) fn anew(&self) -> Self {
        let last = self.places.iter().map(|p| p.generation).max();
        Self {
            opened: self.opened,
            first: last.unwrap_or(self.first).saturating_add(1),
            fonts: self.fonts.clone(),
            ..Self::new(Rc::clone(&self.root))
        }
    }

    /// What stands over the rest, the topmost last.
    #[must_use]
    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// Whether a layer has opened, closed or changed since the last frame.
    pub(crate) fn layers_differ(&self) -> bool {
        self.layers_differ
    }

    pub(crate) fn see_layers(&mut self) {
        self.layers_differ = false;
    }

    /// Adds a layer over all there are.
    pub(crate) fn open_layer(&mut self, owner: Vec<ViewId>, float: Float) -> LayerId {
        self.wrote();
        self.layers_differ = true;
        self.opened = self.opened.wrapping_add(1);
        let id = LayerId(self.opened);
        self.layers.push(Layer {
            id,
            owner,
            element: None,
            trigger: None,
            float,
            limits: None,
        });
        id
    }

    pub(crate) fn set_layer(
        &mut self,
        id: LayerId,
        element: ElementId,
        trigger: ElementId,
        float: Float,
    ) {
        let Some(layer) = self.layers.iter_mut().find(|l| l.id == id) else {
            return;
        };
        let now = (Some(element), Some(trigger), float);
        if (layer.element, layer.trigger, layer.float) != now {
            (layer.element, layer.trigger, layer.float) = now;
            self.layers_differ = true;
            self.wrote();
        }
    }

    pub(crate) fn close_layer(&mut self, id: LayerId) {
        self.wrote();
        self.layers_differ = true;
        self.layers.retain(|l| l.id != id);
    }

    pub(crate) fn set_limits(&mut self, id: LayerId, limits: Limits) {
        if let Some(layer) = self.layers.iter_mut().find(|l| l.id == id) {
            layer.limits = Some(limits);
        }
    }

    /// The width to describe an element for, and whether it is another than
    /// it was described for.
    #[allow(
        clippy::float_cmp,
        reason = "it is described for the very width it has"
    )]
    pub(crate) fn width_for(&self, id: ElementId) -> (f64, bool) {
        let was = self.described_for.get(&id).copied().unwrap_or_default();
        let laid = self.get(id).map_or_default(Element::frame).width;
        if laid > 0.0 {
            (laid, laid != was)
        } else {
            (was, false)
        }
    }

    pub(crate) fn set_described_for(&mut self, id: ElementId, width: f64) {
        self.described_for.insert(id, width);
    }

    /// A list, and what is kept with it.
    pub(crate) fn list(&self, id: ElementId) -> Option<(Rows, &ListState)> {
        match self.get(id)?.kind {
            Kind::Rows(rows) => Some((rows, self.lists.get(&id)?)),
            _ => None,
        }
    }

    pub(crate) fn list_mut(&mut self, id: ElementId) -> Option<(Rows, &mut ListState)> {
        match self.get(id)?.kind {
            Kind::Rows(rows) => Some((rows, self.lists.get_mut(&id)?)),
            _ => None,
        }
    }

    pub(crate) fn scroller(&self, id: ElementId) -> Option<Scroller> {
        self.scrollers.get(&id).copied()
    }

    pub(crate) fn scroller_mut(&mut self, id: ElementId) -> Option<&mut Scroller> {
        self.scrollers.get_mut(&id)
    }

    /// Changes which way something scrolls. It is then at its start.
    pub(crate) fn set_axis(&mut self, id: ElementId, axis: Axis) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        element.kind = Kind::Scroll(axis);
        self.scrollers.insert(id, Scroller::default());
        self.wrote();
        self.mark(id, Change::ALL);
    }

    /// The rows a list should have, where it needs others than it has.
    pub(crate) fn wanted_rows(&self, id: ElementId) -> Option<Range<usize>> {
        let (rows, list) = self.list(id)?;
        list.wanted(rows, self.get(id)?.frame().height)
    }

    /// Changes what a list says of itself.
    pub(crate) fn set_rows(&mut self, id: ElementId, rows: Rows) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        element.kind = Kind::Rows(rows);
        self.wrote();
        self.mark(id, Change::ALL);
    }

    /// Changes which rows of a list are there, and their elements.
    pub(crate) fn set_row_elements(
        &mut self,
        id: ElementId,
        rows: Vec<usize>,
        elements: Vec<ElementId>,
    ) {
        let same = self.get(id).is_some_and(|e| e.children == elements);
        if let Some(list) = self.lists.get_mut(&id) {
            if same && list.rows == rows {
                return;
            }
            list.rows = rows;
        }
        self.set_children(id, elements);
    }

    /// Whether any element has another width than it was described for, or a
    /// list needs other rows than it has.
    pub(crate) fn any_misfit(&self) -> bool {
        self.described_for.keys().any(|id| self.width_for(*id).1)
            || self.lists.keys().any(|id| self.wanted_rows(*id).is_some())
    }

    /// Where an element stands in the window.
    #[must_use]
    pub fn in_window(&self, id: ElementId) -> Frame {
        let mut frame = self.get(id).map_or_default(Element::frame);
        let mut above = self.get(id).and_then(Element::parent);
        while let Some(element) = above.and_then(|id| self.get(id)) {
            frame.x += element.frame().x;
            frame.y += element.frame().y;
            above = element.parent();
        }
        frame
    }

    /// Whether an element can be reached: nothing modal is open over it.
    #[must_use]
    pub fn reachable(&self, id: ElementId) -> bool {
        let Some(modal) = self.layers.iter().rposition(|l| l.float.modal) else {
            return true;
        };
        let mut outermost = id;
        while let Some(above) = self.get(outermost).and_then(Element::parent) {
            outermost = above;
        }
        self.layers
            .iter()
            .skip(modal)
            .any(|l| l.element == Some(outermost))
    }

    /// The theme of a part, or of the whole where it is gone.
    pub(crate) fn scope(&self, id: ScopeId) -> &Rc<Theme> {
        id.0.checked_sub(1)
            .and_then(|i| self.scopes.get(i)?.as_ref())
            .unwrap_or(&self.root)
    }

    /// The theme of the whole window.
    pub(crate) fn window_theme(&self) -> &Rc<Theme> {
        &self.root
    }

    /// The theme an element is drawn with, to be kept.
    pub(crate) fn theme_of(&self, id: ElementId) -> &Rc<Theme> {
        self.scope(self.get(id).map_or_default(|e| e.scope))
    }

    /// The theme an element is drawn with.
    #[must_use]
    pub fn theme(&self, id: ElementId) -> &Theme {
        self.scope(self.get(id).map_or_default(|e| e.scope))
    }

    /// The language of the whole.
    pub(crate) fn language(&self) -> Option<&str> {
        self.root.language_name()
    }

    /// Adds a part with a theme of its own.
    pub(crate) fn add_scope(&mut self, theme: Rc<Theme>) -> ScopeId {
        let at = self.scopes.iter().position(Option::is_none);
        let at = at.unwrap_or_else(|| {
            self.scopes.push(None);
            self.scopes.len().saturating_sub(1)
        });
        if let Some(place) = self.scopes.get_mut(at) {
            *place = Some(theme);
        }
        ScopeId(at.saturating_add(1))
    }

    /// Forgets a part, once its elements are gone.
    pub(crate) fn remove_scope(&mut self, id: ScopeId) {
        if let Some(place) = id.0.checked_sub(1).and_then(|i| self.scopes.get_mut(i)) {
            *place = None;
        }
    }

    /// Gives a part another theme, and marks what is drawn with it. Returns
    /// what differs.
    pub(crate) fn set_scope(&mut self, id: ScopeId, theme: Rc<Theme>) -> Axes {
        let changed = theme.differs(self.scope(id));
        if changed.is_none() {
            return changed;
        }
        match id.0.checked_sub(1) {
            None => self.root = theme,
            Some(i) => {
                if let Some(place) = self.scopes.get_mut(i) {
                    *place = Some(theme);
                }
            }
        }
        let touches = changed.touches();
        if !touches.is_none() {
            let drawn: Vec<_> = (0_u32..)
                .zip(&self.places)
                .filter(|(_, p)| p.element.as_ref().is_some_and(|e| e.scope == id))
                .map(|(index, p)| ElementId {
                    index,
                    generation: p.generation,
                })
                .collect();
            for element in drawn {
                self.mark(element, touches);
            }
        }
        changed
    }

    /// An element, while it lives.
    #[must_use]
    pub fn get(&self, id: ElementId) -> Option<&Element> {
        let place = self.places.get(usize::try_from(id.index).ok()?)?;
        (place.generation == id.generation)
            .then_some(place.element.as_ref())
            .flatten()
    }

    fn get_mut(&mut self, id: ElementId) -> Option<&mut Element> {
        let place = self.places.get_mut(usize::try_from(id.index).ok()?)?;
        (place.generation == id.generation)
            .then_some(place.element.as_mut())
            .flatten()
    }

    /// How many elements live.
    #[must_use]
    pub fn len(&self) -> usize {
        self.live
    }

    /// Whether none do.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.live == 0
    }

    /// How often the tree was written to, since it was made. A test reads the
    /// difference: a view that says what it said before writes nothing.
    #[must_use]
    pub fn writes(&self) -> u64 {
        self.writes
    }

    fn wrote(&mut self) {
        self.writes = self.writes.wrapping_add(1);
    }

    /// Adds an element that holds `children`, which had no parent. It has none
    /// itself until it is made another's child.
    pub(crate) fn insert(
        &mut self,
        kind: Kind,
        children: Vec<ElementId>,
        path: Vec<ViewId>,
        scope: ScopeId,
    ) -> ElementId {
        self.wrote();
        let under = children
            .iter()
            .filter_map(|c| self.get(*c))
            .fold(Change::NONE, |all, c| all.and(c.own).and(c.under));
        let element = Element {
            kind,
            parent: None,
            children,
            path,
            own: Change::ALL,
            under,
            laid: Laid::default(),
            scope,
            stop: None,
            walk: None,
            wants: Wants::default(),
            says: None,
        };
        let index = self.free.pop().unwrap_or_else(|| {
            self.places.push(Place {
                generation: self.first,
                element: None,
            });
            // Four thousand million elements do not fit in memory.
            u32::try_from(self.places.len().saturating_sub(1)).unwrap_or(u32::MAX)
        });
        let mut id = ElementId {
            index,
            generation: 0,
        };
        if let Some(place) = usize::try_from(index)
            .ok()
            .and_then(|i| self.places.get_mut(i))
        {
            id.generation = place.generation;
            place.element = Some(element);
            self.live = self.live.saturating_add(1);
        }
        match self.get(id).map(Element::kind) {
            Some(Kind::Rows(_)) => {
                self.lists.insert(id, ListState::default());
            }
            Some(Kind::Scroll(_)) => {
                self.scrollers.insert(id, Scroller::default());
            }
            _ => {}
        }
        self.adopt(id);
        id
    }

    /// Tells `id`'s children who holds them.
    fn adopt(&mut self, id: ElementId) {
        let children = self.get(id).map_or_default(|e| e.children.clone());
        for child in children {
            if let Some(child) = self.get_mut(child) {
                child.parent = Some(id);
            }
        }
    }

    /// Removes one element. The views under it remove their own.
    pub(crate) fn remove(&mut self, id: ElementId) {
        if self.get(id).is_none() {
            return;
        }
        self.wrote();
        self.described_for.remove(&id);
        self.lists.remove(&id);
        self.scrollers.remove(&id);
        self.fields.remove(&id);
        self.remembered.remove(&id);
        if let Some(place) = usize::try_from(id.index)
            .ok()
            .and_then(|i| self.places.get_mut(i))
        {
            place.element = None;
            // A place whose generations are used up is never used again.
            if let Some(next) = place.generation.checked_add(1) {
                place.generation = next;
                self.free.push(id.index);
            }
            self.live = self.live.saturating_sub(1);
        }
    }

    /// Changes the words of a text.
    pub(crate) fn set_text(&mut self, id: ElementId, words: &str, kind: Type) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        if let Kind::Text(now, asked) = &mut element.kind {
            *asked = kind;
            now.clear();
            now.push_str(words);
            self.wrote();
            self.mark(id, Change::ALL);
        }
    }

    /// The typefaces that fields are set in: Manrope alone, until a host says.
    pub(crate) fn fonts(&self) -> Rc<Fonts> {
        let own = || Rc::new(Fonts::bundled());
        Rc::clone(self.fonts.get_or_init(own))
    }

    pub(crate) fn set_fonts(&mut self, fonts: Rc<Fonts>) {
        self.fonts = OnceCell::from(fonts);
        self.set_fields_anew();
    }

    /// Changes what an element is, where that holds nothing.
    pub(crate) fn set_kind(&mut self, id: ElementId, kind: Kind) {
        if let Some(element) = self.get_mut(id) {
            element.kind = kind;
            self.wrote();
            self.mark(id, Change::ALL);
        }
    }

    /// Changes how a group arranges what it holds.
    pub(crate) fn set_arrange(&mut self, id: ElementId, arrange: Arrange) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        if let Kind::Group(now) = &mut element.kind {
            let turned = !now.holds_alike(&arrange);
            *now = arrange;
            let children = element.children.clone();
            self.wrote();
            self.mark(id, Change::ALL);
            if turned {
                // The width each of them takes depends on how they stand.
                for child in children {
                    self.mark(child, Change::LAYOUT);
                }
            }
        }
    }

    /// Changes what a person can do with an element.
    pub(crate) fn set_stop(&mut self, id: ElementId, stop: Option<Stop>) {
        if let Some(element) = self.get_mut(id)
            && element.stop != stop
        {
            let asks = |s: Option<Stop>| s.map_or(0, |s| s.asks);
            let asked = asks(stop) != 0 && asks(stop) != asks(element.stop);
            element.stop = stop;
            if asked {
                self.asked = Some(id);
            }
            self.wrote();
            self.mark(id, Change::PAINT.and(Change::ACCESS));
        }
    }

    /// Changes the gestures an element takes.
    pub(crate) fn set_wants(&mut self, id: ElementId, wants: Wants) {
        if let Some(element) = self.get_mut(id)
            && element.wants != wants
        {
            element.wants = wants;
            self.wrote();
            // Assistive technology names each as an action.
            self.mark(id, Change::ACCESS);
        }
    }

    /// Changes what an element says of itself.
    pub(crate) fn set_says(&mut self, id: ElementId, says: Says) {
        let says = (!says.is_silent()).then_some(says);
        if let Some(element) = self.get_mut(id)
            && element.says.as_deref() != says.as_ref()
        {
            element.says = says.map(Box::new);
            self.wrote();
            self.mark(id, Change::ACCESS);
        }
    }

    /// Puts other words in an element's mouth for a while, and gives back its
    /// own. Nothing counts as changed.
    pub(crate) fn swap_says(
        &mut self,
        id: ElementId,
        says: Option<Box<Says>>,
    ) -> Option<Box<Says>> {
        let element = self.get_mut(id)?;
        std::mem::replace(&mut element.says, says)
    }

    /// Changes how the focus goes through what an element holds.
    pub(crate) fn set_walk(&mut self, id: ElementId, walk: Option<Walk>) {
        if let Some(element) = self.get_mut(id)
            && element.walk != walk
        {
            element.walk = walk;
            self.wrote();
            self.mark(id, Change::ACCESS);
        }
    }

    pub(crate) fn remembered(&self, id: ElementId) -> Option<&Spot> {
        self.remembered.get(&id)
    }

    pub(crate) fn remember(&mut self, id: ElementId, spot: Spot) {
        self.remembered.insert(id, spot);
    }

    /// The list an element is in, and the row it is in or is.
    pub(crate) fn row_of(&self, id: ElementId) -> Option<(ElementId, usize)> {
        let mut child = id;
        while let Some(above) = self.get(child)?.parent {
            if let Some((_, list)) = self.list(above) {
                let children = self.get(above)?.children.iter();
                let at = children.into_iter().position(|c| *c == child)?;
                return Some((above, *list.rows.get(at)?));
            }
            child = above;
        }
        None
    }

    /// Whether an element is `above` or anywhere under it.
    pub(crate) fn is_in(&self, id: ElementId, above: ElementId) -> bool {
        let mut at = Some(id);
        while let Some(id) = at {
            if id == above {
                return true;
            }
            at = self.get(id).and_then(Element::parent);
        }
        false
    }

    /// The layer an element is in. Nothing for one of the screen itself.
    pub(crate) fn layer_of(&self, id: ElementId) -> Option<&Layer> {
        let within = |l: &&Layer| l.element.is_some_and(|e| self.is_in(id, e));
        self.layers.iter().find(within)
    }

    /// Changes a mark: its size, or its icon alone.
    pub(crate) fn set_mark(&mut self, id: ElementId, mark: Mark) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        if let Kind::Mark(now) = &mut element.kind {
            let moves = *now != now.sized(mark.size());
            *now = mark;
            self.wrote();
            self.mark(id, if moves { Change::ALL } else { Change::PAINT });
        }
    }

    pub(crate) fn laid_mut(&mut self, id: ElementId) -> Option<&mut Laid> {
        self.get_mut(id).map(|e| &mut e.laid)
    }

    /// Notes that an element's layout, and that of all under it, is dealt with.
    pub(crate) fn laid_out(&mut self, id: ElementId) {
        if let Some(element) = self.get_mut(id) {
            element.own = element.own.without(Change::LAYOUT);
            element.under = element.under.without(Change::LAYOUT);
        }
    }

    /// Changes what an element holds, or the order.
    pub(crate) fn set_children(&mut self, id: ElementId, children: Vec<ElementId>) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        element.children = children;
        self.wrote();
        self.adopt(id);
        // What is new under it has changed too, and a walk has to find it.
        let under = self
            .get(id)
            .map_or_default(|e| e.children.as_slice())
            .iter()
            .filter_map(|c| self.get(*c))
            .fold(Change::NONE, |all, c| all.and(c.own).and(c.under));
        if let Some(element) = self.get_mut(id) {
            element.under = element.under.and(under);
        }
        self.mark(id, Change::ALL);
    }

    /// Notes a change of `id`, and that everything above holds one.
    pub(crate) fn mark(&mut self, id: ElementId, what: Change) {
        let Some(element) = self.get_mut(id) else {
            return;
        };
        element.own = element.own.and(what);
        let mut all = element.own.and(element.under);
        let mut above = element.parent;
        while let Some(id) = above {
            let Some(element) = self.get_mut(id) else {
                break;
            };
            if element.under.has(all) {
                // Everything above it was told then.
                break;
            }
            element.under = element.under.and(all);
            all = all.and(element.under);
            above = element.parent;
        }
    }

    /// The elements at and under `from` that have changed, parents first, and
    /// what about each. They count as seen from here on.
    ///
    /// Only the parts of the tree that hold a change are visited.
    pub fn take_changes(&mut self, from: ElementId) -> Vec<(ElementId, Change)> {
        let mut changes = Vec::new();
        let mut waiting = vec![from];
        while let Some(id) = waiting.pop() {
            let Some(element) = self.get_mut(id) else {
                continue;
            };
            let own = std::mem::take(&mut element.own);
            let under = std::mem::take(&mut element.under);
            if !under.is_none() {
                waiting.extend(element.children.iter().rev());
            }
            if !own.is_none() {
                changes.push((id, own));
            }
        }
        changes
    }
}
