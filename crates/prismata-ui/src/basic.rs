//! The views the others are made of. A component is composed of these; an
//! application meets them where it makes something of its own.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::tree::{ElementId, Kind};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId, ViewSeq};

/// Words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Text(String);

/// Words.
pub fn text(words: impl Into<String>) -> Text {
    Text(words.into())
}

impl<S: 'static> View<S> for Text {
    type Memo = ();

    fn build(&self, _: &S, cx: &mut BuildCx<'_>) -> (ElementId, ()) {
        (cx.insert(Kind::Text(self.0.clone()), Vec::new()), ())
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
            cx.set_text(element, &self.0);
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

/// Holds several views.
#[derive(Debug, Clone)]
pub struct Group<V>(V);

/// Holds several views: a tuple, a `Vec`, or an `Option`.
pub fn group<V>(views: V) -> Group<V> {
    Group(views)
}

impl<S: 'static, V: ViewSeq<S>> View<S> for Group<V> {
    type Memo = (V::Memos, Vec<ElementId>);

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let mut elements = Vec::new();
        let memos = self.0.build_seq(state, cx, &mut elements);
        let element = cx.insert(Kind::Group, elements.clone());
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
        let mut new = Vec::with_capacity(elements.len());
        self.0
            .rebuild_seq(&prev.0, state, memos, cx, &mut elements.iter(), &mut new);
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
        self.0.teardown_seq(memos, cx, &mut elements.iter());
        cx.remove(element);
    }

    fn event(
        &self,
        (memos, _): &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        self.0.event_seq(memos, path, event, state)
    }
}

/// Hears a press on the view inside it.
#[derive(Debug, Clone)]
pub struct OnPress<V, F> {
    view: V,
    press: F,
}

/// Calls `press` with the application's state when `view` is pressed. A press
/// that something inside it wanted is that one's alone.
pub fn on_press<S: 'static, V: View<S>, F: Fn(&mut S) + 'static>(
    view: V,
    press: F,
) -> OnPress<V, F> {
    OnPress { view, press }
}

impl<S: 'static, V: View<S>, F: Fn(&mut S) + 'static> View<S> for OnPress<V, F> {
    type Memo = V::Memo;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, V::Memo) {
        self.view.build(state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut V::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        self.view.rebuild(&prev.view, state, memo, cx, element)
    }

    fn teardown(&self, memo: &mut V::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        self.view.teardown(memo, cx, element);
    }

    fn event(
        &self,
        memo: &mut V::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        match (self.view.event(memo, path, event, state), event) {
            (EventOutcome::Ignored, ViewEvent::Press) => {
                (self.press)(state);
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
    }
}

/// Views that keep their own elements wherever they move to.
#[derive(Debug, Clone)]
pub struct Keyed<V>(Vec<(ViewId, V)>);

/// Views that are told apart by a key: a row's own number, and not its place.
/// Where two have the same key, the first is shown and the others are not,
/// because an event could not tell them apart.
pub fn keyed<V>(views: impl IntoIterator<Item = (u64, V)>) -> Keyed<V> {
    let mut seen = std::collections::HashSet::new();
    Keyed(
        views
            .into_iter()
            .filter(|(key, _)| seen.insert(*key))
            .map(|(key, view)| (ViewId(key), view))
            .collect(),
    )
}

/// What one keyed view keeps, and where it was.
#[derive(Debug)]
pub struct Kept<M> {
    at: usize,
    memo: M,
    element: ElementId,
}

impl<S: 'static, V: View<S>> View<S> for Keyed<V> {
    type Memo = HashMap<ViewId, Kept<V::Memo>>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let mut memos = HashMap::with_capacity(self.0.len());
        let mut elements = Vec::with_capacity(self.0.len());
        for (at, (key, view)) in self.0.iter().enumerate() {
            let (element, memo) = cx.inside(*key, |cx| view.build(state, cx));
            elements.push(element);
            memos.insert(*key, Kept { at, memo, element });
        }
        (cx.insert(Kind::Group, elements), memos)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memos: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        // Those that are gone go first, so that their places are free.
        let mut moved = prev.0.len() != self.0.len();
        let here: std::collections::HashSet<_> = self.0.iter().map(|(key, _)| *key).collect();
        for (key, view) in prev.0.iter().filter(|(key, _)| !here.contains(key)) {
            if let Some(mut kept) = memos.remove(key) {
                view.teardown(&mut kept.memo, cx, kept.element);
                moved = true;
            }
        }
        let mut elements = Vec::with_capacity(self.0.len());
        for (at, (key, view)) in self.0.iter().enumerate() {
            let now = cx.inside(*key, |cx| match memos.entry(*key) {
                Entry::Occupied(mut kept) => {
                    let kept = kept.get_mut();
                    let was = (kept.at, kept.element);
                    if let Some((_, before)) = prev.0.get(kept.at) {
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
        for (key, view) in &self.0 {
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
        match self.0.get(kept.at) {
            Some((_, view)) => view.event(&mut kept.memo, rest, event, state),
            None => EventOutcome::Ignored,
        }
    }
}
