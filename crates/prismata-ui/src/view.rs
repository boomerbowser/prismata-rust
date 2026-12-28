//! What every component is (design 01 §5, as spike S-08 settled it).

use std::any::Any;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use prismata_a11y::Says;
use prismata_text::Type;

use crate::access::Adjust;
use crate::act::Grip;
use crate::basic::Mark;
use crate::field::Asks;
use crate::focus::{Stop, Walk};
use crate::gesture::{Gesture, Wants};
use crate::input::KeyEvent;
use crate::layer::{Float, LayerId, Why};
use crate::layout::Arrange;
use crate::list::Rows;
use crate::scroll::Axis;
use crate::theme::{Axes, Theme};
use crate::tree::{ElementId, Kind, ScopeId, Tree};

/// One step from a view to a view inside it: its place in a row of views, or
/// its key in a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ViewId(pub u64);

/// Something that happened to an element.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum ViewEvent {
    /// It was pressed: by a finger, a pointer, a key, a remote, or assistive
    /// technology.
    Press,
    /// It was dragged, pinched or pressed twice, or its menu was asked for.
    Gesture(Gesture),
    /// A remote has hold of it.
    Grip(Grip),
    /// Assistive technology asks for one of the things it says can be done with
    /// it, by its place among them.
    Act(usize),
    /// It goes up or down, without a drag.
    Adjust(Adjust),
    /// Its words were changed by the person.
    Typed,
    /// Return was pressed in a field that has no use for it.
    Submit,
    /// A key was pressed while it had the focus, before the key does what it
    /// usually does.
    Key(KeyEvent),
    /// It floats, and the person wants it closed. It goes to the view that
    /// opened it.
    Dismiss(Why),
}

/// What a view did with an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "an event nobody wanted may have a meaning further out"]
pub enum EventOutcome {
    /// It was this view's, and the state may have changed.
    Handled,
    /// It was not for this view.
    Ignored,
}

/// Where views build and compare: the tree, and the way to the view at work.
#[derive(Debug)]
pub struct BuildCx<'a> {
    tree: &'a mut Tree,
    path: Vec<ViewId>,
    /// The part of the screen at work.
    scope: ScopeId,
    /// What has changed of its theme.
    changed: Axes,
    /// The view at work was described again, and is not the one there was.
    described: bool,
}

impl<'a> BuildCx<'a> {
    pub(crate) fn new(tree: &'a mut Tree) -> Self {
        Self {
            tree,
            path: Vec::new(),
            scope: ScopeId::default(),
            changed: Axes::NONE,
            described: true,
        }
    }

    /// For a screen that is the same, whose theme has changed.
    pub(crate) fn themed(tree: &'a mut Tree, changed: Axes) -> Self {
        Self {
            changed,
            described: false,
            ..Self::new(tree)
        }
    }

    pub(crate) fn theme(&self) -> Rc<Theme> {
        Rc::clone(self.tree.scope(self.scope))
    }

    pub(crate) fn changed(&self) -> Axes {
        self.changed
    }

    pub(crate) fn described(&self) -> bool {
        self.described
    }

    /// Works on a view that has just been described.
    pub(crate) fn describing<R>(&mut self, work: impl FnOnce(&mut Self) -> R) -> R {
        let was = std::mem::replace(&mut self.described, true);
        let done = work(self);
        self.described = was;
        done
    }

    pub(crate) fn add_scope(&mut self, theme: Theme) -> ScopeId {
        self.tree.add_scope(Rc::new(theme))
    }

    pub(crate) fn set_scope(&mut self, scope: ScopeId, theme: Theme) -> Axes {
        self.tree.set_scope(scope, Rc::new(theme))
    }

    pub(crate) fn remove_scope(&mut self, scope: ScopeId) {
        self.tree.remove_scope(scope);
    }

    /// Works on what is in a part with a theme of its own, of which `changed`
    /// has.
    pub(crate) fn in_scope<R>(
        &mut self,
        scope: ScopeId,
        changed: Axes,
        work: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let was = (self.scope, self.changed);
        (self.scope, self.changed) = (scope, changed);
        let done = work(self);
        (self.scope, self.changed) = was;
        done
    }

    pub(crate) fn width_for(&self, element: ElementId) -> (f64, bool) {
        self.tree.width_for(element)
    }

    pub(crate) fn set_described_for(&mut self, element: ElementId, width: f64) {
        self.tree.set_described_for(element, width);
    }

    pub(crate) fn set_rows(&mut self, list: ElementId, rows: Rows) {
        self.tree.set_rows(list, rows);
    }

    pub(crate) fn set_axis(&mut self, element: ElementId, axis: Axis) {
        self.tree.set_axis(element, axis);
    }

    pub(crate) fn wanted_rows(&self, list: ElementId) -> Option<Range<usize>> {
        self.tree.wanted_rows(list)
    }

    /// The row a list keeps, though it is out of view.
    pub(crate) fn kept_row(&self, list: ElementId) -> Option<usize> {
        self.tree.list(list)?.1.kept
    }

    pub(crate) fn moved_rows(
        &mut self,
        list: ElementId,
        moves: &[(usize, usize)],
        kept: Option<usize>,
    ) {
        if let Some((rows, list)) = self.tree.list_mut(list) {
            list.moved(rows, moves, kept);
        }
    }

    pub(crate) fn set_row_elements(
        &mut self,
        list: ElementId,
        rows: Vec<usize>,
        elements: Vec<ElementId>,
    ) {
        self.tree.set_row_elements(list, rows, elements);
    }

    pub(crate) fn open_layer(&mut self, float: Float) -> LayerId {
        self.tree.open_layer(self.path.clone(), float)
    }

    pub(crate) fn set_layer(
        &mut self,
        layer: LayerId,
        element: ElementId,
        trigger: ElementId,
        float: Float,
    ) {
        self.tree.set_layer(layer, element, trigger, float);
    }

    pub(crate) fn close_layer(&mut self, layer: LayerId) {
        self.tree.close_layer(layer);
    }

    /// Works on a view inside this one. Every view that holds others calls
    /// this for each, with the same `id` each time for the same view.
    pub fn inside<R>(&mut self, id: ViewId, work: impl FnOnce(&mut Self) -> R) -> R {
        self.path.push(id);
        let done = work(self);
        self.path.pop();
        done
    }

    /// Adds an element for the view at work.
    pub fn insert(&mut self, kind: Kind, children: Vec<ElementId>) -> ElementId {
        self.tree
            .insert(kind, children, self.path.clone(), self.scope)
    }

    /// Removes an element of the view at work.
    pub fn remove(&mut self, element: ElementId) {
        self.tree.remove(element);
    }

    /// Changes the words of a text, and how they ask to be set.
    pub fn set_text(&mut self, element: ElementId, words: &str, kind: Type) {
        self.tree.set_text(element, words, kind);
    }

    /// Changes how a group arranges what it holds.
    pub fn set_arrange(&mut self, element: ElementId, arrange: Arrange) {
        self.tree.set_arrange(element, arrange);
    }

    /// Changes an icon, or the place of an indicator.
    pub fn set_mark(&mut self, element: ElementId, mark: Mark) {
        self.tree.set_mark(element, mark);
    }

    /// Changes what a person can do with an element.
    pub fn set_stop(&mut self, element: ElementId, stop: Option<Stop>) {
        self.tree.set_stop(element, stop);
    }

    /// Changes how the focus goes through what an element holds.
    pub fn set_walk(&mut self, element: ElementId, walk: Option<Walk>) {
        self.tree.set_walk(element, walk);
    }

    /// Changes the gestures an element takes.
    pub fn set_wants(&mut self, element: ElementId, wants: Wants) {
        self.tree.set_wants(element, wants);
    }

    pub(crate) fn keep_field(&mut self, id: ElementId, asks: Asks, told: &Rc<RefCell<String>>) {
        self.tree.keep_field(id, asks, told);
    }

    pub(crate) fn set_field(&mut self, id: ElementId, kind: Kind, asks: Asks) {
        self.tree.set_field(id, kind, asks);
    }

    pub(crate) fn set_field_words(&mut self, id: ElementId, words: &str) {
        self.tree.set_field_words(id, words);
    }

    /// Changes what an element says of itself to who does not see it.
    pub fn set_says(&mut self, element: ElementId, says: Says) {
        self.tree.set_says(element, says);
    }

    /// Lets an element say something else for a while, and gives what it said.
    pub(crate) fn swap_says(
        &mut self,
        element: ElementId,
        says: Option<Box<Says>>,
    ) -> Option<Box<Says>> {
        self.tree.swap_says(element, says)
    }

    /// The gestures an element takes, as the views inside said.
    pub(crate) fn wants(&self, element: ElementId) -> Wants {
        self.tree
            .get(element)
            .map_or_default(crate::tree::Element::wants)
    }

    /// What a person can do with an element, as a view inside said.
    pub(crate) fn stop(&self, element: ElementId) -> Option<Stop> {
        self.tree.get(element)?.stop()
    }

    /// Changes what an element holds, or the order.
    pub fn set_children(&mut self, element: ElementId, children: Vec<ElementId>) {
        self.tree.set_children(element, children);
    }
}

/// Implemented by every component. Applications compose views; they rarely
/// implement this.
///
/// A view is a cheap description, made again whenever the state changes, and
/// compared with the one before.
pub trait View<S: 'static>: 'static {
    /// What it keeps from one description to the next.
    type Memo: 'static;

    /// Makes its elements, the first time.
    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo);

    /// Changes what differs from `prev`. Returns the element, which is another
    /// one where the view had to be replaced.
    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId;

    /// Removes its elements.
    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId);

    /// Hears an event for the view at `path` inside it. An empty path is this
    /// view.
    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome;

    /// This view with its type forgotten, as a component returns it.
    fn any(self) -> AnyView<S>
    where
        Self: Sized,
    {
        AnyView(Box::new(self))
    }
}

// ----------------------------------------------------------------- erasure

/// A view with its type forgotten: what every component returns. Without it a
/// deep screen is one nested type, and does not compile (S-08 §3).
pub struct AnyView<S: 'static>(Box<dyn Erased<S>>);

impl<S: 'static> core::fmt::Debug for AnyView<S> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AnyView").finish_non_exhaustive()
    }
}

type Memo = Box<dyn Any>;

trait Erased<S: 'static>: 'static {
    fn as_any(&self) -> &dyn Any;
    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Memo);
    /// Nothing where `prev` is a view of another type.
    fn rebuild(
        &self,
        prev: &dyn Any,
        state: &S,
        memo: &mut Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> Option<ElementId>;
    fn teardown(&self, memo: &mut Memo, cx: &mut BuildCx<'_>, element: ElementId);
    fn event(
        &self,
        memo: &mut Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome;
}

impl<S: 'static, V: View<S>> Erased<S> for V {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Memo) {
        let (element, memo) = View::build(self, state, cx);
        (element, Box::new(memo))
    }

    fn rebuild(
        &self,
        prev: &dyn Any,
        state: &S,
        memo: &mut Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> Option<ElementId> {
        let prev = prev.downcast_ref::<V>()?;
        let memo = memo.downcast_mut::<V::Memo>()?;
        Some(View::rebuild(self, prev, state, memo, cx, element))
    }

    fn teardown(&self, memo: &mut Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        if let Some(memo) = memo.downcast_mut::<V::Memo>() {
            View::teardown(self, memo, cx, element);
        }
    }

    fn event(
        &self,
        memo: &mut Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        match memo.downcast_mut::<V::Memo>() {
            Some(memo) => View::event(self, memo, path, event, state),
            None => EventOutcome::Ignored,
        }
    }
}

impl<S: 'static> View<S> for AnyView<S> {
    type Memo = Memo;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Memo) {
        (*self.0).build(state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if let Some(element) = (*self.0).rebuild((*prev.0).as_any(), state, memo, cx, element) {
            return element;
        }
        (*prev.0).teardown(memo, cx, element);
        let (element, new) = (*self.0).build(state, cx);
        *memo = new;
        element
    }

    fn teardown(&self, memo: &mut Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        (*self.0).teardown(memo, cx, element);
    }

    fn event(
        &self,
        memo: &mut Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        (*self.0).event(memo, path, event, state)
    }

    fn any(self) -> AnyView<S> {
        self
    }
}

// ------------------------------------------------------------ several views

/// Several views in a row: a tuple of up to twelve, a `Vec` of one kind, or an
/// `Option`. Each adds its elements to those of the view that holds them.
pub trait ViewSeq<S: 'static>: 'static {
    /// What they keep.
    type Memos: 'static;

    /// Makes their elements, and adds them to `elements`.
    fn build_seq(
        &self,
        state: &S,
        cx: &mut BuildCx<'_>,
        elements: &mut Vec<ElementId>,
    ) -> Self::Memos;

    /// Changes what differs from `prev`. `old` gives the elements there were,
    /// from this sequence's first on, and every one there is goes to `new`.
    fn rebuild_seq(
        &self,
        prev: &Self,
        state: &S,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
        new: &mut Vec<ElementId>,
    );

    /// Removes their elements, which `old` gives.
    fn teardown_seq(
        &self,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
    );

    /// Hears an event for one of them, or for a view inside one.
    fn event_seq(
        &self,
        memos: &mut Self::Memos,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome;
}

macro_rules! tuples {
    ($($view:ident $index:tt),*) => {
        impl<S: 'static, $($view: View<S>),*> ViewSeq<S> for ($($view,)*) {
            type Memos = ($($view::Memo,)*);

            #[allow(unused_variables, clippy::unused_unit, reason = "for the empty tuple")]
            fn build_seq(
                &self,
                state: &S,
                cx: &mut BuildCx<'_>,
                elements: &mut Vec<ElementId>,
            ) -> Self::Memos {
                ($({
                    let (element, memo) =
                        cx.inside(ViewId($index), |cx| self.$index.build(state, cx));
                    elements.push(element);
                    memo
                },)*)
            }

            #[allow(unused_variables, reason = "for the empty tuple")]
            fn rebuild_seq(
                &self,
                prev: &Self,
                state: &S,
                memos: &mut Self::Memos,
                cx: &mut BuildCx<'_>,
                old: &mut std::slice::Iter<'_, ElementId>,
                new: &mut Vec<ElementId>,
            ) {
                $(if let Some(element) = old.next() {
                    new.push(cx.inside(ViewId($index), |cx| {
                        self.$index
                            .rebuild(&prev.$index, state, &mut memos.$index, cx, *element)
                    }));
                })*
            }

            #[allow(unused_variables, reason = "for the empty tuple")]
            fn teardown_seq(
                &self,
                memos: &mut Self::Memos,
                cx: &mut BuildCx<'_>,
                old: &mut std::slice::Iter<'_, ElementId>,
            ) {
                $(if let Some(element) = old.next() {
                    self.$index.teardown(&mut memos.$index, cx, *element);
                })*
            }

            #[allow(unused_variables, reason = "for the empty tuple")]
            fn event_seq(
                &self,
                memos: &mut Self::Memos,
                path: &[ViewId],
                event: ViewEvent,
                state: &mut S,
            ) -> EventOutcome {
                match path {
                    $([ViewId($index), rest @ ..] => {
                        self.$index.event(&mut memos.$index, rest, event, state)
                    })*
                    _ => EventOutcome::Ignored,
                }
            }
        }
    };
}

tuples!();
tuples!(A 0);
tuples!(A 0, B 1);
tuples!(A 0, B 1, C 2);
tuples!(A 0, B 1, C 2, D 3);
tuples!(A 0, B 1, C 2, D 3, E 4);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10);
tuples!(A 0, B 1, C 2, D 3, E 4, F 5, G 6, H 7, I 8, J 9, K 10, L 11);

/// Views told apart by their place alone. Where they can move, come or go in
/// the middle, [`Keyed`](crate::basic::Keyed) keeps each one's own elements.
impl<S: 'static, V: View<S>> ViewSeq<S> for Vec<V> {
    type Memos = Vec<V::Memo>;

    fn build_seq(
        &self,
        state: &S,
        cx: &mut BuildCx<'_>,
        elements: &mut Vec<ElementId>,
    ) -> Self::Memos {
        (0..)
            .zip(self)
            .map(|(i, view)| {
                let (element, memo) = cx.inside(ViewId(i), |cx| view.build(state, cx));
                elements.push(element);
                memo
            })
            .collect()
    }

    fn rebuild_seq(
        &self,
        prev: &Self,
        state: &S,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
        new: &mut Vec<ElementId>,
    ) {
        let kept = self.len().min(prev.len());
        let here = (0..).zip(self);
        for ((i, view), (before, memo)) in here.clone().zip(prev.iter().zip(memos.iter_mut())) {
            if let Some(element) = old.next() {
                new.push(cx.inside(ViewId(i), |cx| {
                    view.rebuild(before, state, memo, cx, *element)
                }));
            }
        }
        for (before, memo) in prev.iter().zip(memos.iter_mut()).skip(kept) {
            if let Some(element) = old.next() {
                before.teardown(memo, cx, *element);
            }
        }
        memos.truncate(kept);
        for (i, view) in here.skip(kept) {
            let (element, memo) = cx.inside(ViewId(i), |cx| view.build(state, cx));
            new.push(element);
            memos.push(memo);
        }
    }

    fn teardown_seq(
        &self,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
    ) {
        for (view, memo) in self.iter().zip(memos) {
            if let Some(element) = old.next() {
                view.teardown(memo, cx, *element);
            }
        }
    }

    fn event_seq(
        &self,
        memos: &mut Self::Memos,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        let [ViewId(at), rest @ ..] = path else {
            return EventOutcome::Ignored;
        };
        let at = usize::try_from(*at).unwrap_or(usize::MAX);
        match (self.get(at), memos.get_mut(at)) {
            (Some(view), Some(memo)) => view.event(memo, rest, event, state),
            _ => EventOutcome::Ignored,
        }
    }
}

/// A view that may not be there.
impl<S: 'static, V: View<S>> ViewSeq<S> for Option<V> {
    type Memos = Option<V::Memo>;

    fn build_seq(
        &self,
        state: &S,
        cx: &mut BuildCx<'_>,
        elements: &mut Vec<ElementId>,
    ) -> Self::Memos {
        self.as_ref().map(|view| {
            let (element, memo) = cx.inside(ViewId(0), |cx| view.build(state, cx));
            elements.push(element);
            memo
        })
    }

    fn rebuild_seq(
        &self,
        prev: &Self,
        state: &S,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
        new: &mut Vec<ElementId>,
    ) {
        match (self, prev, memos.as_mut()) {
            (Some(view), Some(before), Some(memo)) => {
                if let Some(element) = old.next() {
                    new.push(cx.inside(ViewId(0), |cx| {
                        view.rebuild(before, state, memo, cx, *element)
                    }));
                }
            }
            (None, ..) => {
                prev.teardown_seq(memos, cx, old);
                *memos = None;
            }
            (Some(_), ..) => *memos = self.build_seq(state, cx, new),
        }
    }

    fn teardown_seq(
        &self,
        memos: &mut Self::Memos,
        cx: &mut BuildCx<'_>,
        old: &mut std::slice::Iter<'_, ElementId>,
    ) {
        if let (Some(view), Some(memo), Some(element)) =
            (self, memos.as_mut(), self.as_ref().and_then(|_| old.next()))
        {
            view.teardown(memo, cx, *element);
        }
    }

    fn event_seq(
        &self,
        memos: &mut Self::Memos,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        match (self, memos, path) {
            (Some(view), Some(memo), [ViewId(0), rest @ ..]) => {
                view.event(memo, rest, event, state)
            }
            _ => EventOutcome::Ignored,
        }
    }
}
