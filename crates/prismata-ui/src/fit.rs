//! Views that depend on the room they get.
//!
//! Core's sizing contract says when a component runs out of room and what it
//! does then (CONTRACT §10). Layout does the rules that only move things:
//! `stack`, `reflow`, `wrap` and `grow`. Where a component becomes another one,
//! as segments become a select, it is described for its room with [`by_room`].

use prismata_core::generated::flat::sizing;

use crate::layout::Arrange;
use crate::tree::{ElementId, Kind};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// A view described for the width it gets.
pub struct ByRoom<F>(F);

impl<F> core::fmt::Debug for ByRoom<F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ByRoom").finish_non_exhaustive()
    }
}

/// A view that is described for the width it gets, in points. It takes all the
/// width there is, and is described again when that changes: before anything is
/// shown, because laying out does it ([`Root::lay_out`](crate::Root::lay_out)).
///
/// Until it was first laid out it is described for core's smallest screen.
pub fn by_room<S: 'static, V: View<S>, F: Fn(&S, f64) -> V + 'static>(describe: F) -> ByRoom<F> {
    ByRoom(describe)
}

/// What [`ByRoom`] keeps.
#[derive(Debug)]
pub struct ByRoomMemo<V, M> {
    view: V,
    memo: M,
    inner: ElementId,
}

impl<S: 'static, V: View<S>, F: Fn(&S, f64) -> V + 'static> View<S> for ByRoom<F> {
    type Memo = ByRoomMemo<V, V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let width = sizing::SMALLEST_SCREEN;
        let view = (self.0)(state, width);
        let (inner, memo) = view.build(state, cx);
        let arrange = Arrange {
            fills: true,
            ..Arrange::default()
        };
        let element = cx.insert(Kind::Group(arrange), vec![inner]);
        cx.set_described_for(element, width);
        (element, ByRoomMemo { view, memo, inner })
    }

    fn rebuild(
        &self,
        _: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let ByRoomMemo {
            view: prev,
            memo,
            inner,
        } = memo;
        let (width, other) = cx.width_for(element);
        let now = if cx.described() || other {
            let view = (self.0)(state, width);
            cx.set_described_for(element, width);
            let now = cx.describing(|cx| view.rebuild(prev, state, memo, cx, *inner));
            *prev = view;
            now
        } else {
            prev.rebuild(prev, state, memo, cx, *inner)
        };
        if now != *inner {
            *inner = now;
            cx.set_children(element, vec![now]);
        }
        element
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        memo.view.teardown(&mut memo.memo, cx, memo.inner);
        cx.remove(element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        memo.view.event(&mut memo.memo, path, event, state)
    }
}
