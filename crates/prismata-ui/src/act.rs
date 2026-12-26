//! Views a person can do something with: they hear a press or a key, and say
//! how the focus comes to them and goes on.

use crate::focus::{Stop, Walk};
use crate::input::KeyEvent;
use crate::tree::ElementId;
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// What [`OnPress`] and [`Focusable`] keep.
#[derive(Debug)]
pub struct StopMemo<M> {
    view: M,
    /// A view inside says itself what its element is to the focus.
    inside: bool,
}

/// Says what `view`'s element is to the focus, unless a view inside did.
fn build_stop<S: 'static, V: View<S>>(
    view: &V,
    stop: Stop,
    state: &S,
    cx: &mut BuildCx<'_>,
) -> (ElementId, StopMemo<V::Memo>) {
    let (element, view) = view.build(state, cx);
    let inside = cx.stop(element).is_some();
    if !inside {
        cx.set_stop(element, Some(stop));
    }
    (element, StopMemo { view, inside })
}

fn rebuild_stop<S: 'static, V: View<S>>(
    (view, prev): (&V, &V),
    stop: Stop,
    state: &S,
    memo: &mut StopMemo<V::Memo>,
    cx: &mut BuildCx<'_>,
    element: ElementId,
) -> ElementId {
    let now = view.rebuild(prev, state, &mut memo.view, cx, element);
    if now != element {
        memo.inside = cx.stop(now).is_some();
    }
    if !memo.inside {
        cx.set_stop(now, Some(stop));
    }
    now
}

macro_rules! stop_builders {
    () => {
        /// It can be seen and not used. The focus passes it by, except in a
        /// part that is one stop, where it is come to and read as disabled
        /// (core's `disabledItems` rule).
        #[must_use]
        pub fn disabled(mut self, disabled: bool) -> Self {
            self.stop.disabled = disabled;
            self
        }

        /// The focus comes to it before its neighbours: when what holds it
        /// opens, and when the focus goes into its part. The item that is
        /// selected is the first, and so is a dialog's safest action.
        #[must_use]
        pub fn first(mut self, first: bool) -> Self {
            self.stop.first = first;
            self
        }

        /// What it is called among what floats with it, or on the screen. It
        /// keeps the focus where another view of that name takes its place,
        /// as when a menu becomes a sheet.
        #[must_use]
        pub fn named(mut self, name: u64) -> Self {
            self.stop.name = Some(name);
            self
        }
    };
}

/// Hears a press on the view inside it.
#[derive(Debug, Clone)]
pub struct OnPress<V, F> {
    view: V,
    press: F,
    stop: Stop,
}

/// Calls `press` with the application's state when `view` is pressed: by a
/// finger, a pointer, a key, a remote or assistive technology. A press that
/// something inside it wanted is that one's alone. The focus comes to it.
pub fn on_press<S: 'static, V: View<S>, F: Fn(&mut S) + 'static>(
    view: V,
    press: F,
) -> OnPress<V, F> {
    OnPress {
        view,
        press,
        stop: Stop {
            presses: true,
            ..Stop::default()
        },
    }
}

impl<V, F> OnPress<V, F> {
    stop_builders!();
}

impl<S: 'static, V: View<S>, F: Fn(&mut S) + 'static> View<S> for OnPress<V, F> {
    type Memo = StopMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        build_stop(&self.view, self.stop, state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        rebuild_stop(
            (&self.view, &prev.view),
            self.stop,
            state,
            memo,
            cx,
            element,
        )
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        self.view.teardown(&mut memo.view, cx, element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        match (self.view.event(&mut memo.view, path, event, state), event) {
            (EventOutcome::Ignored, ViewEvent::Press) => {
                // What is around a disabled view does not get its press.
                if !self.stop.disabled {
                    (self.press)(state);
                }
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
    }
}

/// A view the focus comes to, that is not pressed.
#[derive(Debug, Clone)]
pub struct Focusable<V> {
    view: V,
    stop: Stop,
}

/// Lets the focus come to `view`.
pub fn focusable<V>(view: V) -> Focusable<V> {
    Focusable {
        view,
        stop: Stop::default(),
    }
}

impl<V> Focusable<V> {
    stop_builders!();

    /// It takes typed text. The keys that move in text are its own, and typing
    /// in it brings no focus ring (core's `modality.js`).
    #[must_use]
    pub fn text(mut self) -> Self {
        self.stop.text = true;
        self
    }
}

impl<S: 'static, V: View<S>> View<S> for Focusable<V> {
    type Memo = StopMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        build_stop(&self.view, self.stop, state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        rebuild_stop(
            (&self.view, &prev.view),
            self.stop,
            state,
            memo,
            cx,
            element,
        )
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        self.view.teardown(&mut memo.view, cx, element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        self.view.event(&mut memo.view, path, event, state)
    }
}

/// Hears the keys that are pressed while something in the view has the focus.
#[derive(Debug, Clone)]
pub struct OnKey<V, F> {
    view: V,
    key: F,
}

/// Calls `key` for each key pressed while `view`, or something in it, has the
/// focus. A key it answers `Handled` to does nothing else.
pub fn on_key<S: 'static, V: View<S>, F: Fn(&mut S, KeyEvent) -> EventOutcome + 'static>(
    view: V,
    key: F,
) -> OnKey<V, F> {
    OnKey { view, key }
}

impl<S: 'static, V, F> View<S> for OnKey<V, F>
where
    V: View<S>,
    F: Fn(&mut S, KeyEvent) -> EventOutcome + 'static,
{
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
            (EventOutcome::Ignored, ViewEvent::Key(key)) => (self.key)(state, key),
            (outcome, _) => outcome,
        }
    }
}

/// A view that says how the focus goes through what it holds.
#[derive(Debug, Clone)]
pub struct Walked<V> {
    view: V,
    walk: Walk,
}

/// The focus goes through what `view` holds in this way, and remembers which
/// of it had it last.
pub fn walk<V>(view: V, walk: Walk) -> Walked<V> {
    Walked { view, walk }
}

impl<S: 'static, V: View<S>> View<S> for Walked<V> {
    type Memo = V::Memo;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, V::Memo) {
        let (element, memo) = self.view.build(state, cx);
        cx.set_walk(element, Some(self.walk));
        (element, memo)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut V::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let now = self.view.rebuild(&prev.view, state, memo, cx, element);
        if now != element || self.walk != prev.walk {
            cx.set_walk(now, Some(self.walk));
        }
        now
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
        self.view.event(memo, path, event, state)
    }
}
