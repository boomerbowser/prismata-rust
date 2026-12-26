//! Views a person can do something with: they hear a press or a key, and say
//! how the focus comes to them and goes on.

use std::time::Duration;

use crate::focus::{Stop, Toward, Walk};
use crate::input::KeyEvent;
use crate::tree::ElementId;
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// What [`OnPress`] and [`Focusable`] keep.
#[derive(Debug)]
pub struct StopMemo<M> {
    view: M,
    /// What a view inside says its element is, where one does.
    inside: Option<Stop>,
    /// What this one said it is, with that.
    said: Stop,
}

/// Says what `view`'s element is to the focus, with what a view inside said.
fn build_stop<S: 'static, V: View<S>>(
    view: &V,
    stop: Stop,
    state: &S,
    cx: &mut BuildCx<'_>,
) -> (ElementId, StopMemo<V::Memo>) {
    let (element, view) = view.build(state, cx);
    let inside = cx.stop(element);
    let said = inside.map_or(stop, |i| i.and(stop));
    cx.set_stop(element, Some(said));
    (element, StopMemo { view, inside, said })
}

fn rebuild_stop<S: 'static, V: View<S>>(
    (view, prev): (&V, &V),
    stop: Stop,
    state: &S,
    memo: &mut StopMemo<V::Memo>,
    cx: &mut BuildCx<'_>,
    element: ElementId,
) -> ElementId {
    let before = cx.stop(element);
    let now = view.rebuild(prev, state, &mut memo.view, cx, element);
    let after = cx.stop(now);
    // A view inside says it again only where it is something else.
    let again = now != element || after != before;
    if again {
        memo.inside = after;
    }
    let said = memo.inside.map_or(stop, |i| i.and(stop));
    if again || said != memo.said {
        memo.said = said;
        cx.set_stop(now, Some(said));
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

        /// It takes the focus whenever `times` is another number than it was,
        /// and not nought. A form gives one for the field that something is
        /// wrong with ([`PrismataForm::asks`]).
        ///
        /// [`PrismataForm::asks`]: crate::prismata_form::PrismataForm::asks
        #[must_use]
        pub fn asks(mut self, times: u32) -> Self {
            self.stop.asks = times;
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

/// What a remote does with something it has hold of (Meridian, P3-3). Select
/// takes hold, the arrows step it, Select lets go, and Back undoes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grip {
    /// Select took hold. Whatever it is now is what Back goes back to.
    Taken,
    /// An arrow steps it. `held` is how long that arrow has been down: held
    /// for longer, it may go faster.
    Step {
        /// Which arrow.
        toward: Toward,
        /// For how long.
        held: Duration,
    },
    /// Select let go of it, or the person went on to something else.
    LetGo,
    /// Back: it is to be as it was when it was taken.
    Undone,
}

/// A view a remote takes hold of.
#[derive(Debug, Clone)]
pub struct OnGrip<V, F> {
    view: V,
    grip: F,
    stop: Stop,
}

/// Lets a remote take hold of `view`: an edge, a divider, a handle, or a row
/// that is moved. While it has, the arrows are the view's. A keyboard steps it
/// without that, through [`on_key`].
pub fn on_grip<S: 'static, V: View<S>, F: Fn(&mut S, Grip) + 'static>(
    view: V,
    grip: F,
) -> OnGrip<V, F> {
    OnGrip {
        view,
        grip,
        stop: Stop {
            grips: true,
            ..Stop::default()
        },
    }
}

impl<V, F> OnGrip<V, F> {
    stop_builders!();
}

impl<S: 'static, V: View<S>, F: Fn(&mut S, Grip) + 'static> View<S> for OnGrip<V, F> {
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
            (EventOutcome::Ignored, ViewEvent::Grip(grip)) => {
                (self.grip)(state, grip);
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
    }
}

/// A form's own view: hears Return in a field that has no use for it.
#[derive(Debug, Clone)]
pub struct OnSubmit<V, F> {
    view: V,
    submit: F,
}

/// Calls `submit` when Return is pressed in a field of `view`, as pressing the
/// form's button does. The same function goes to both.
pub fn on_submit<S: 'static, V: View<S>, F: Fn(&mut S) + 'static>(
    view: V,
    submit: F,
) -> OnSubmit<V, F> {
    OnSubmit { view, submit }
}

impl<S: 'static, V: View<S>, F: Fn(&mut S) + 'static> View<S> for OnSubmit<V, F> {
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
            (EventOutcome::Ignored, ViewEvent::Submit) => {
                (self.submit)(state);
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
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
