//! One screen of an application: its state, its views and its tree.

use crate::guard::Guard;
use crate::layout::{self, Measure, Metrics, Raised};
use crate::tree::{Change, Element, ElementId, Tree};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent};

/// A view that was described, and what it keeps.
struct Shown<S: 'static, V: View<S>> {
    view: V,
    memo: V::Memo,
    element: ElementId,
}

/// The state, the function that describes it, and the elements that show it.
pub struct Root<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> {
    state: S,
    describe: F,
    guard: Guard,
    tree: Tree,
    /// Nothing until a description has worked.
    shown: Option<Shown<S, V>>,
    /// What it was last laid out for, and which element.
    laid: Option<(Metrics, ElementId)>,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> core::fmt::Debug for Root<S, V, F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Root")
            .field("elements", &self.tree.len())
            .finish_non_exhaustive()
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// Describes `state` for the first time.
    pub fn new(state: S, describe: F, guard: Guard) -> Self {
        let mut root = Self {
            state,
            describe,
            guard,
            tree: Tree::default(),
            shown: None,
            laid: None,
        };
        root.refresh();
        root
    }

    /// The application's state.
    pub fn state(&self) -> &S {
        &self.state
    }

    /// Changes the state from outside an event, as when a file has loaded, and
    /// describes it again.
    pub fn update(&mut self, change: impl FnOnce(&mut S)) {
        let state = &mut self.state;
        let _ = self.guard.run(|| change(state));
        self.refresh();
    }

    /// The elements.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The outermost element, once there is one.
    pub fn element(&self) -> Option<ElementId> {
        self.shown.as_ref().map(|s| s.element)
    }

    /// What has changed since this was last asked, parents first.
    pub fn take_changes(&mut self) -> Vec<(ElementId, Change)> {
        self.element().map_or_default(|e| self.tree.take_changes(e))
    }

    /// Lays out what has changed, or all of it where `metrics` have. Returns
    /// the room that was raised to one of core's floors.
    pub fn lay_out(&mut self, metrics: &Metrics, measure: &dyn Measure) -> Vec<Raised> {
        let Some(element) = self.element() else {
            return Vec::new();
        };
        let now = Some((*metrics, element));
        let anew = self.laid != now;
        self.laid = now;
        layout::lay_out(&mut self.tree, element, metrics, measure, anew)
    }

    /// Describes the state again, and changes what differs.
    ///
    /// The last good screen stays where the application's code panics and that
    /// is contained: as it was, if it was the description that did, and made
    /// anew from the last description, if the comparison did and may have left
    /// the elements half changed.
    pub fn refresh(&mut self) {
        let Self {
            state,
            describe,
            guard,
            tree,
            shown,
            laid,
        } = self;
        let Some(view) = guard.run(|| describe(state)) else {
            return;
        };
        let state = &*state;
        let mut last = None;
        if let Some(Shown {
            view: prev,
            mut memo,
            element,
        }) = shown.take()
        {
            let done = guard.run(|| {
                let element =
                    view.rebuild(&prev, state, &mut memo, &mut BuildCx::new(tree), element);
                (element, memo)
            });
            if let Some((element, memo)) = done {
                *shown = Some(Shown {
                    view,
                    memo,
                    element,
                });
                return;
            }
            last = Some(prev);
        }
        for view in std::iter::once(view).chain(last) {
            *tree = Tree::default();
            // An element of a new tree may have the name of an old one.
            *laid = None;
            let built = guard.run(|| view.build(state, &mut BuildCx::new(tree)));
            if let Some((element, memo)) = built {
                *shown = Some(Shown {
                    view,
                    memo,
                    element,
                });
                return;
            }
        }
        // Nothing that can be shown is better than half of something.
        *tree = Tree::default();
    }

    /// Sends an event to the view that made `element`, and describes the state
    /// again if a view wanted it.
    pub fn send(&mut self, element: ElementId, event: ViewEvent) -> EventOutcome {
        let Self {
            state,
            guard,
            tree,
            shown,
            ..
        } = self;
        let (Some(shown), Some(path)) = (shown.as_mut(), tree.get(element).map(Element::path))
        else {
            return EventOutcome::Ignored;
        };
        // A callback that panicked had the event, and may have changed the
        // state before it did.
        let outcome = guard
            .run(|| shown.view.event(&mut shown.memo, path, event, state))
            .unwrap_or(EventOutcome::Handled);
        if outcome == EventOutcome::Handled {
            self.refresh();
        }
        outcome
    }
}
