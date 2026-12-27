//! One screen of an application: its state, its views and its tree.

use std::rc::Rc;

use prismata_a11y::Announcement;

use crate::field::{Clipboard, OwnClipboard};
use crate::form::{DeviceClass, Facts, SizeClass};
use crate::guard::Guard;
use crate::layer::{Around, Layer, LayerId, Place, Why};
use crate::layout::{self, Bounds, Measure, Raised, Viewport};
use crate::route::Router;
use crate::theme::{Axes, Theme};
use crate::tree::{Change, Element, ElementId, ScopeId, Tree};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// Where a list, or a view that scrolls, is scrolled to, in points along the
/// way it does. Rows that were never in view count as tall as the others are on
/// average.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrolled {
    /// How much of it is above what is in view.
    pub down: f64,
    /// How tall all of it is.
    pub whole: f64,
    /// How much of it is in view.
    pub room: f64,
    /// How far past its end it is shown, in points: on past the last, or back
    /// past the first, which is less than nothing. What it holds is drawn so
    /// far from where it stands.
    pub past: f64,
    /// How far it is stretched on Android, as a share of the most, the same
    /// way ([`stretch_reads`](crate::physics::stretch_reads)).
    pub stretch: f64,
}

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
    pub(crate) tree: Tree,
    /// What the person is doing with it.
    pub(crate) router: Router,
    device: DeviceClass,
    /// Nothing until a description has worked.
    shown: Option<Shown<S, V>>,
    pub(crate) clipboard: Rc<dyn Clipboard>,
    /// What waits to be said aloud.
    pub(crate) asked: Vec<Announcement>,
    /// What it was last laid out for, and which element.
    laid: Option<(Viewport, ElementId)>,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> core::fmt::Debug for Root<S, V, F> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Root")
            .field("elements", &self.tree.len())
            .finish_non_exhaustive()
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// Describes `state` for the first time, with core's own theme.
    pub fn new(state: S, describe: F, guard: Guard) -> Self {
        Self::with_theme(state, describe, guard, Theme::default())
    }

    /// Describes `state` for the first time, with this theme.
    pub fn with_theme(state: S, describe: F, guard: Guard, theme: Theme) -> Self {
        let mut root = Self {
            state,
            describe,
            guard,
            tree: Tree::new(Rc::new(theme)),
            router: Router::default(),
            device: DeviceClass::Phone,
            shown: None,
            clipboard: Rc::new(OwnClipboard::default()),
            asked: Vec::new(),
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

    /// What it was last laid out for.
    pub(crate) fn viewport(&self) -> Option<Viewport> {
        self.laid.map(|(viewport, _)| viewport)
    }

    /// What scrolls by itself or past its end.
    pub(crate) fn scrolling(&self) -> &crate::scroll::Scrolling {
        &self.router.scrolling
    }

    /// The elements.
    pub fn tree(&self) -> &Tree {
        &self.tree
    }

    /// The outermost element, once there is one.
    pub fn element(&self) -> Option<ElementId> {
        self.shown.as_ref().map(|s| s.element)
    }

    /// What has changed since this was last asked, parents first, and what
    /// floats after what is beneath it.
    pub fn take_changes(&mut self) -> Vec<(ElementId, Change)> {
        let floating = self.tree.layers().iter().filter_map(Layer::element);
        let outermost: Vec<_> = self.element().into_iter().chain(floating).collect();
        self.tree.see_layers();
        let mut changes = Vec::new();
        for element in outermost {
            changes.extend(self.tree.take_changes(element));
        }
        changes
    }

    /// Lays out what has changed, or all of it where `viewport` has, and puts
    /// everything that floats in its place. Returns the room that was raised
    /// to one of core's floors.
    ///
    /// What floats beside a trigger that has left the view is told to close
    /// (core's `floating` rule), and the screen without it is laid out. So is
    /// what a view describes for the room it turns out to have.
    pub fn lay_out(&mut self, viewport: &Viewport, measure: &dyn Measure) -> Vec<Raised> {
        // Closing one part can take another's trigger away, and a view
        // described for its room can hold another, but not for ever.
        const ROUNDS: u32 = 8;
        let mut raised = Vec::new();
        for _ in 0..ROUNDS {
            let (more, gone) = self.lay_out_once(viewport, measure);
            raised.extend(more);
            let mut heard = false;
            for layer in gone {
                heard |= self.dismiss(layer, Why::Gone) == EventOutcome::Handled;
            }
            if self.tree.any_misfit() {
                self.compare_as_it_is(Axes::NONE);
            } else if !heard {
                break;
            }
        }
        self.tree.fit_fields();
        self.laid_out();
        raised
    }

    /// Also returns the layers whose trigger is out of view.
    fn lay_out_once(
        &mut self,
        viewport: &Viewport,
        measure: &dyn Measure,
    ) -> (Vec<Raised>, Vec<LayerId>) {
        let Some(element) = self.element() else {
            return (Vec::new(), Vec::new());
        };
        let now = Some((*viewport, element));
        let anew = self.laid != now;
        self.laid = now;
        // A form that the new width asks for is laid out in the first place.
        self.see_facts();
        // Another form may be another view altogether, with elements of its own.
        let Some(element) = self.element() else {
            return (Vec::new(), Vec::new());
        };
        let anew = anew || self.laid != Some((*viewport, element));
        self.laid = Some((*viewport, element));
        let tree = &mut self.tree;
        let screen = Bounds::Screen(*viewport);
        let mut raised = layout::lay_out(tree, element, screen, measure, anew);
        let mut gone = Vec::new();
        // From the lowest up: what a part was opened from may float itself.
        for layer in tree.layers().to_vec() {
            let Some(element) = layer.element else {
                continue;
            };
            let around = Around {
                width: viewport.width,
                height: viewport.height,
                trigger: layer.trigger.map_or_default(|t| tree.in_window(t)),
                gap: layout::floors_of(tree.theme(element), false).gap,
                edge: crate::space::to_the_window(tree.theme(element).used().density),
                right_to_left: tree.theme(element).reads_right_to_left(),
            };
            if matches!(layer.float.place, Place::Beside { .. }) && !around.sees_trigger() {
                gone.push(layer.id);
            }
            let limits = around.limits(layer.float);
            if layer.limits != Some(limits) {
                tree.set_limits(layer.id, limits);
                tree.mark(element, Change::LAYOUT);
            }
            let bounds = Bounds::Float(limits);
            raised.extend(layout::lay_out(tree, element, bounds, measure, false));
            layout::put(tree, element, |width, height| {
                around.place(layer.float, width, height)
            });
        }
        (raised, gone)
    }

    /// Whether there is anything to lay out or to paint. Where there is not, no
    /// frame is drawn and the graphics processor rests (design 01 §6).
    ///
    /// What scrolls by itself is in this. Other movement is not: whatever plays
    /// it says so for itself.
    pub fn needs_frame(&self) -> bool {
        let floating = self.tree.layers().iter().filter_map(Layer::element);
        let mut outermost = self.element().into_iter().chain(floating);
        let changed = |e: &Element| !e.changed().and(e.changed_under()).is_none();
        self.tree.any_misfit()
            || self.router.scrolling.moves()
            || self.tree.layers_differ()
            || outermost.any(|id| self.tree.get(id).is_some_and(changed))
    }

    /// Brings a row of a list into view, by scrolling as little as that takes,
    /// when it is next laid out. Assistive technology names rows that are not
    /// there, and so does a search.
    pub fn reveal(&mut self, list: ElementId, row: usize) {
        let Some(room) = self.scrolled(list).map(|s| s.room) else {
            return;
        };
        if let Some((rows, list)) = self.tree.list_mut(list) {
            list.show(rows, row, room);
        }
        layout::put_scrolled(&mut self.tree, list);
    }

    /// Keeps a row of a list there while it is out of view, as the one that has
    /// the focus.
    pub fn keep_row(&mut self, list: ElementId, row: Option<usize>) {
        if let Some((_, list)) = self.tree.list_mut(list) {
            list.kept = row;
        }
    }

    /// Asks the view that opened a layer to close it.
    pub(crate) fn dismiss(&mut self, layer: LayerId, why: Why) -> EventOutcome {
        let owner = self.tree.layers().iter().find(|l| l.id() == layer);
        let Some(owner) = owner.map(|l| l.owner.clone()) else {
            return EventOutcome::Ignored;
        };
        self.tell(&owner, ViewEvent::Dismiss(why))
    }

    /// The system's Back, or Escape. The topmost part that can be closed is
    /// asked to. A modal one that cannot be is not passed by.
    pub fn back(&mut self) -> EventOutcome {
        let layers = self.tree.layers().iter().rev();
        let mut top = layers.filter(|l| l.float.dismissible || l.float.modal);
        match top.next().map(|l| (l.id, l.float.dismissible)) {
            Some((layer, true)) => self.dismiss(layer, Why::Back),
            Some((_, false)) => EventOutcome::Handled,
            None => EventOutcome::Ignored,
        }
    }

    /// Whether [`back`](Self::back) would do something. Android asks before a
    /// person goes back, so that it can show them what they go back to.
    pub fn goes_back(&self) -> bool {
        let mut layers = self.tree.layers().iter();
        self.holds() || layers.any(|l| l.float.dismissible || l.float.modal)
    }

    /// A press at a point of the window, before it goes to what is there. What
    /// floats, and has the point outside it, is asked to close. Returns
    /// `Handled` where something modal keeps the press from what is beneath.
    ///
    /// A press on a part's own trigger is not outside it: the trigger closes
    /// what it opened by itself.
    pub fn press_outside(&mut self, x: f64, y: f64) -> EventOutcome {
        let holds = |id: Option<ElementId>| {
            id.is_some_and(|id| {
                let f = self.tree.in_window(id);
                (f.x..f.x + f.width).contains(&x) && (f.y..f.y + f.height).contains(&y)
            })
        };
        let mut close = Vec::new();
        let mut outcome = EventOutcome::Ignored;
        for layer in self.tree.layers().iter().rev() {
            if holds(layer.element) {
                break;
            }
            let own = !layer.float.modal && holds(layer.trigger);
            if layer.float.dismissible && !own {
                close.push(layer.id);
            }
            if layer.float.modal {
                outcome = EventOutcome::Handled;
                break;
            }
        }
        for layer in close {
            let _ = self.dismiss(layer, Why::Outside);
        }
        outcome
    }

    /// Describes the state again, and changes what differs.
    ///
    /// The last good screen stays where the application's code panics and that
    /// is contained: as it was, if it was the description that did, and made
    /// anew from the last description, if the comparison did and may have left
    /// the elements half changed.
    pub fn refresh(&mut self) {
        self.describe_again();
        self.settle();
    }

    fn describe_again(&mut self) {
        let (state, describe) = (&mut self.state, &mut self.describe);
        let Some(view) = self.guard.run(|| describe(state)) else {
            return;
        };
        let Some(Shown {
            view: prev,
            mut memo,
            element,
        }) = self.shown.take()
        else {
            self.show([view]);
            return;
        };
        let (state, tree) = (&self.state, &mut self.tree);
        let done = self.guard.run(|| {
            let mut cx = BuildCx::new(tree);
            let element = view.rebuild(&prev, state, &mut memo, &mut cx, element);
            (element, memo)
        });
        if let Some((element, memo)) = done {
            self.shown = Some(Shown {
                view,
                memo,
                element,
            });
        } else {
            self.show([view, prev]);
        }
    }

    /// Draws the screen with another theme, as when the person changes a
    /// setting. The state is not described again: only the views that read
    /// something of the theme that has changed are.
    pub fn set_theme(&mut self, mut theme: Theme) {
        theme.facts = self.facts();
        self.put_theme(theme);
    }

    fn put_theme(&mut self, theme: Theme) {
        let changed = self.tree.set_scope(ScopeId::default(), Rc::new(theme));
        if changed.is_none() {
            return;
        }
        if self.shown.is_none() {
            // It may be the theme that a view could not be described with.
            self.refresh();
            return;
        }
        self.compare_as_it_is(changed);
    }

    /// Says what the application runs on. A phone, until the host does.
    pub fn set_device(&mut self, device: DeviceClass) {
        self.device = device;
        self.see_facts();
    }

    /// What components choose their form by.
    pub fn facts(&self) -> Facts {
        let own = Facts::of(self.device);
        Facts {
            size: self.laid.map_or(own.size, |(v, _)| SizeClass::of(v.width)),
            modality: self.modality().unwrap_or(own.modality),
            ..own
        }
    }

    /// Describes again what depends on the window's width or on how the last
    /// input came, where that is another than it was.
    pub(crate) fn see_facts(&mut self) {
        let facts = self.facts();
        if self.theme().facts != facts {
            let mut theme = self.theme().clone();
            theme.facts = facts;
            self.put_theme(theme);
        }
    }

    /// Goes through the views there are, for those that depend on something
    /// besides the state: what `changed` of the theme, or their room.
    fn compare_as_it_is(&mut self, changed: Axes) {
        self.compare(changed);
        self.settle();
    }

    fn compare(&mut self, changed: Axes) {
        let Some(Shown {
            view,
            mut memo,
            element,
        }) = self.shown.take()
        else {
            return;
        };
        let (state, tree) = (&self.state, &mut self.tree);
        let done = self.guard.run(|| {
            let mut cx = BuildCx::themed(tree, changed);
            let element = view.rebuild(&view, state, &mut memo, &mut cx, element);
            (element, memo)
        });
        if let Some((element, memo)) = done {
            self.shown = Some(Shown {
                view,
                memo,
                element,
            });
        } else {
            self.show([view]);
        }
    }

    /// The theme of the whole screen.
    pub fn theme(&self) -> &Theme {
        self.tree.scope(ScopeId::default())
    }

    /// Makes all the elements anew, from the first of `views` that works.
    fn show<const N: usize>(&mut self, views: [V; N]) {
        for view in views {
            self.clear();
            let (state, tree) = (&self.state, &mut self.tree);
            let built = self
                .guard
                .run(|| view.build(state, &mut BuildCx::new(tree)));
            if let Some((element, memo)) = built {
                self.shown = Some(Shown {
                    view,
                    memo,
                    element,
                });
                return;
            }
        }
        // Nothing that can be shown is better than half of something.
        self.clear();
    }

    fn clear(&mut self) {
        self.tree = self.tree.anew();
        self.laid = None;
    }

    /// Sends an event to the view that made `element`, and describes the state
    /// again if a view wanted it. Nothing is sent beneath a modal part: a
    /// screen reader can name an element that a finger cannot reach.
    pub fn send(&mut self, element: ElementId, event: ViewEvent) -> EventOutcome {
        match self.tree.get(element).map(|e| e.path().to_vec()) {
            // Assistive technology can press what a finger cannot.
            Some(_) if event == ViewEvent::Press && self.is_disabled(element) => {
                EventOutcome::Handled
            }
            Some(path) if self.tree.reachable(element) => self.tell(&path, event),
            _ => EventOutcome::Ignored,
        }
    }

    fn tell(&mut self, path: &[ViewId], event: ViewEvent) -> EventOutcome {
        let Some(shown) = &mut self.shown else {
            return EventOutcome::Ignored;
        };
        let state = &mut self.state;
        // A callback that panicked had the event, and may have changed the
        // state before it did.
        let outcome = self
            .guard
            .run(|| shown.view.event(&mut shown.memo, path, event, state))
            .unwrap_or(EventOutcome::Handled);
        if outcome == EventOutcome::Handled {
            self.refresh();
        }
        outcome
    }
}
