//! The views the others are made of. A component is composed of these; an
//! application meets them where it makes something of its own.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use prismata_core::icons::Icon;
use prismata_core::model::Sizing;

use core::num::NonZeroU32;

use prismata_text::{Step, Type, Weight, Wrap};

pub use crate::act::{OnPress, on_press};
use crate::layout::{Align, Arrange, Direction, Justify, Surface};
use crate::space::{Apart, Space};
use crate::tree::{ElementId, Kind};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};

/// Words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text(String, Type);

/// Words, set as running text.
pub fn text(words: impl Into<String>) -> Text {
    Text(words.into(), Type::default())
}

impl Text {
    /// Another step of core's type scale.
    #[must_use]
    pub fn step(mut self, step: Step) -> Self {
        self.1.step = step;
        self
    }

    /// Another weight than its step's. A label's marks what is chosen
    /// (CONTRACT §4).
    #[must_use]
    pub fn weight(mut self, weight: Weight) -> Self {
        self.1.weight = Some(weight);
        self
    }

    /// No more lines than this. The rest is cut with an ellipsis: the whole
    /// stays with assistive technology, and the component gives a person a way
    /// to it.
    #[must_use]
    pub fn lines(mut self, most: NonZeroU32) -> Self {
        self.1.lines = Some(most);
        self
    }

    /// How its words go onto lines.
    #[must_use]
    pub fn wrap(mut self, wrap: Wrap) -> Self {
        self.1.wrap = wrap;
        self
    }

    /// Which edge its lines keep to.
    #[must_use]
    pub fn align(mut self, align: prismata_text::Align) -> Self {
        self.1.align = align;
        self
    }

    /// Every figure as wide as the next, for a number that changes and for a
    /// column of them.
    #[must_use]
    pub fn tabular(mut self) -> Self {
        self.1.tabular = true;
        self
    }
}

impl<S: 'static> View<S> for Text {
    type Memo = ();

    fn build(&self, _: &S, cx: &mut BuildCx<'_>) -> (ElementId, ()) {
        (
            cx.insert(Kind::Text(self.0.clone(), self.1), Vec::new()),
            (),
        )
    }

    fn rebuild(
        &self,
        prev: &Self,
        _: &S,
        (): &mut (),
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self != prev {
            cx.set_text(element, &self.0, self.1);
        }
        element
    }

    fn teardown(&self, (): &mut (), cx: &mut BuildCx<'_>, element: ElementId) {
        cx.remove(element);
    }

    fn event(&self, (): &mut (), _: &[ViewId], _: ViewEvent, _: &mut S) -> EventOutcome {
        EventOutcome::Ignored
    }
}

/// An icon, or the place of an indicator.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    size: f64,
    icon: Option<&'static Icon>,
    /// The same icon as it is drawn where it is small.
    small: Option<&'static Icon>,
}

/// The place of an indicator, a square `size` points wide. The size is core's:
/// a component reads it and passes it on.
#[must_use]
pub const fn mark(size: f64) -> Mark {
    Mark {
        size,
        icon: None,
        small: None,
    }
}

/// An icon of core's set, in the colour of text. It is as large as core's own icons are,
/// unless [`Mark::sized`] says otherwise.
///
/// Its small drawing is looked up here and not where it is drawn, so that a program
/// without icons does not carry the set.
#[must_use]
pub fn icon(of: &'static Icon) -> Mark {
    Mark {
        size: prismata_core::generated::flat::component::icon::SIZE,
        icon: Some(of),
        small: of.small.and_then(prismata_core::icons::icon),
    }
}

impl Mark {
    /// The same, a square `size` points wide.
    #[must_use]
    pub const fn sized(self, size: f64) -> Self {
        Self { size, ..self }
    }

    /// How wide it is, in points.
    pub(crate) const fn size(self) -> f64 {
        self.size
    }

    /// What is drawn in its place: at 16 points and under the small drawing, where core
    /// has one.
    pub(crate) fn drawing(self) -> Option<&'static Icon> {
        const SMALL: f64 = 16.0; // lint-tokens: allow(the size that core's small drawings are for)
        let small = self.small.filter(|_| self.size <= SMALL);
        small.or(self.icon)
    }
}

impl<S: 'static> View<S> for Mark {
    type Memo = ();

    fn build(&self, _: &S, cx: &mut BuildCx<'_>) -> (ElementId, ()) {
        (cx.insert(Kind::Mark(*self), Vec::new()), ())
    }

    fn rebuild(
        &self,
        prev: &Self,
        _: &S,
        (): &mut (),
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self != prev {
            cx.set_mark(element, *self);
        }
        element
    }

    fn teardown(&self, (): &mut (), cx: &mut BuildCx<'_>, element: ElementId) {
        cx.remove(element);
    }

    fn event(&self, (): &mut (), _: &[ViewId], _: ViewEvent, _: &mut S) -> EventOutcome {
        EventOutcome::Ignored
    }
}

/// Holds several views, one after another.
#[derive(Debug, Clone)]
pub struct Group<V> {
    views: V,
    arrange: Arrange,
}

/// Several views from the top down: a tuple, a `Vec`, or an `Option`.
pub fn column<V>(views: V) -> Group<V> {
    Group {
        views,
        arrange: Arrange::default(),
    }
}

/// Several views side by side, in reading order, level with each other.
pub fn row<V>(views: V) -> Group<V> {
    Group {
        views,
        arrange: Arrange {
            direction: Direction::Row,
            align: Align::Center,
            ..Arrange::default()
        },
    }
}

impl<V> Group<V> {
    /// The room between them. Never less than core's floors.
    #[must_use]
    pub fn gap(mut self, gap: Space) -> Self {
        self.arrange.gap = gap;
        self
    }

    /// What they are to each other. Where core's rule for the component moves its
    /// parts and leaves the step between them to that, it is this one.
    #[must_use]
    pub fn apart(mut self, step: Apart) -> Self {
        self.arrange.apart = Some(step);
        self
    }

    /// The room around them, across and up and down. Never less than core's
    /// floors, on a surface.
    #[must_use]
    pub fn padding(mut self, inline: Space, block: Space) -> Self {
        (self.arrange.inline, self.arrange.block) = (inline, block);
        self
    }

    /// Where they stand across the way they follow.
    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.arrange.align = align;
        self
    }

    /// Where they stand along it, when there is room left.
    #[must_use]
    pub fn justify(mut self, justify: Justify) -> Self {
        self.arrange.justify = justify;
        self
    }

    /// Those that do not fit go to a new line.
    #[must_use]
    pub fn wrap(mut self) -> Self {
        self.arrange.wrap = true;
        self
    }

    /// It takes the room that is left beside its neighbours.
    #[must_use]
    pub fn grow(mut self) -> Self {
        self.arrange.grow = true;
        self
    }

    /// The narrowest and the widest it may be, in points of core's sizing.
    #[must_use]
    pub fn width(mut self, min: Option<f64>, max: Option<f64>) -> Self {
        (self.arrange.min_width, self.arrange.max_width) = (min, max);
        self
    }

    /// The lowest it may be: a control's height, in points of core's sizing.
    #[must_use]
    pub fn height(mut self, min: f64) -> Self {
        self.arrange.min_height = Some(min);
        self
    }

    /// How it takes width, and what it does without enough of it: core's own
    /// words for the component it is, from [`Component::sizing`].
    ///
    /// [`Component::sizing`]: prismata_core::model::Component::sizing
    #[must_use]
    pub fn sizing(mut self, sizing: Option<Sizing>) -> Self {
        self.arrange.sizing = sizing;
        self
    }

    /// It keeps its proportions: this many times as wide as it is tall.
    #[must_use]
    pub fn ratio(mut self, ratio: f64) -> Self {
        self.arrange.ratio = Some(ratio);
        self
    }

    /// It has an edge of its own, from which core's floors are measured.
    #[must_use]
    pub fn surface(mut self, surface: Surface) -> Self {
        self.arrange.surface = Some(surface);
        self
    }
}

impl<S: 'static, V: ViewSeq<S>> View<S> for Group<V> {
    type Memo = (V::Memos, Vec<ElementId>);

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let mut elements = Vec::new();
        let memos = self.views.build_seq(state, cx, &mut elements);
        let element = cx.insert(Kind::Group(self.arrange), elements.clone());
        (element, (memos, elements))
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        (memos, elements): &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self.arrange != prev.arrange {
            cx.set_arrange(element, self.arrange);
        }
        let mut new = Vec::with_capacity(elements.len());
        self.views.rebuild_seq(
            &prev.views,
            state,
            memos,
            cx,
            &mut elements.iter(),
            &mut new,
        );
        if new != *elements {
            cx.set_children(element, new.clone());
            *elements = new;
        }
        element
    }

    fn teardown(
        &self,
        (memos, elements): &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) {
        self.views.teardown_seq(memos, cx, &mut elements.iter());
        cx.remove(element);
    }

    fn event(
        &self,
        (memos, _): &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        self.views.event_seq(memos, path, event, state)
    }
}

/// Views that keep their own elements wherever they move to.
#[derive(Debug, Clone)]
pub struct Keyed<V> {
    rows: Vec<(ViewId, V)>,
    arrange: Arrange,
}

/// Views that are told apart by a key: a row's own number, and not its place.
/// Where two have the same key, the first is shown and the others are not,
/// because an event could not tell them apart.
pub fn keyed<V>(views: impl IntoIterator<Item = (u64, V)>) -> Keyed<V> {
    let mut seen = std::collections::HashSet::new();
    Keyed {
        rows: views
            .into_iter()
            .filter(|(key, _)| seen.insert(*key))
            .map(|(key, view)| (ViewId(key), view))
            .collect(),
        arrange: Arrange::default(),
    }
}

/// What one keyed view keeps, and where it was.
#[derive(Debug)]
pub struct Kept<M> {
    at: usize,
    memo: M,
    element: ElementId,
}

impl<V> Keyed<V> {
    /// How they are arranged. From the top down, unless this says otherwise.
    #[must_use]
    pub fn arrange(mut self, arrange: Arrange) -> Self {
        self.arrange = arrange;
        self
    }
}

impl<S: 'static, V: View<S>> View<S> for Keyed<V> {
    type Memo = HashMap<ViewId, Kept<V::Memo>>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let mut memos = HashMap::with_capacity(self.rows.len());
        let mut elements = Vec::with_capacity(self.rows.len());
        for (at, (key, view)) in self.rows.iter().enumerate() {
            let (element, memo) = cx.inside(*key, |cx| view.build(state, cx));
            elements.push(element);
            memos.insert(*key, Kept { at, memo, element });
        }
        (cx.insert(Kind::Group(self.arrange), elements), memos)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memos: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self.arrange != prev.arrange {
            cx.set_arrange(element, self.arrange);
        }
        // Those that are gone go first, so that their places are free.
        let mut moved = prev.rows.len() != self.rows.len();
        let here: std::collections::HashSet<_> = self.rows.iter().map(|(key, _)| *key).collect();
        for (key, view) in prev.rows.iter().filter(|(key, _)| !here.contains(key)) {
            if let Some(mut kept) = memos.remove(key) {
                view.teardown(&mut kept.memo, cx, kept.element);
                moved = true;
            }
        }
        let mut elements = Vec::with_capacity(self.rows.len());
        for (at, (key, view)) in self.rows.iter().enumerate() {
            let now = cx.inside(*key, |cx| match memos.entry(*key) {
                Entry::Occupied(mut kept) => {
                    let kept = kept.get_mut();
                    let was = (kept.at, kept.element);
                    if let Some((_, before)) = prev.rows.get(kept.at) {
                        kept.element =
                            view.rebuild(before, state, &mut kept.memo, cx, kept.element);
                    }
                    kept.at = at;
                    moved |= was != (at, kept.element);
                    kept.element
                }
                Entry::Vacant(place) => {
                    moved = true;
                    let (element, memo) = view.build(state, cx);
                    place.insert(Kept { at, memo, element }).element
                }
            });
            elements.push(now);
        }
        if moved {
            cx.set_children(element, elements);
        }
        element
    }

    fn teardown(&self, memos: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        for (key, view) in &self.rows {
            if let Some(mut kept) = memos.remove(key) {
                view.teardown(&mut kept.memo, cx, kept.element);
            }
        }
        cx.remove(element);
    }

    fn event(
        &self,
        memos: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        let [key, rest @ ..] = path else {
            return EventOutcome::Ignored;
        };
        let Some(kept) = memos.get_mut(key) else {
            return EventOutcome::Ignored;
        };
        match self.rows.get(kept.at) {
            Some((_, view)) => view.event(&mut kept.memo, rest, event, state),
            None => EventOutcome::Ignored,
        }
    }
}
