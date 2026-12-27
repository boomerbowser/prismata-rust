//! What stands over the rest: menus, popovers, tooltips, dialogs and sheets.
//!
//! [`floating`] writes one where it belongs, beside the view that opens it, and
//! it is drawn over everything in the window. It has the theme of the place it
//! was written in, and it leaves with it.
//!
//! The application says whether it is open. It hears when the person wants it
//! closed ([`Why`]), and closes it by describing the screen without it.

use prismata_core::generated::flat;

use crate::layout::Frame;
use crate::tree::ElementId;
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// The side of its trigger that a floating part opens on. It takes the other
/// one where it does not fit and there is more room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Side {
    /// Under it.
    #[default]
    Below,
    /// Over it.
    Above,
    /// Before it, in reading order.
    Before,
    /// After it, in reading order.
    After,
}

/// Which edge a floating part shares with its trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Along {
    /// Where the trigger starts.
    #[default]
    Start,
    /// Both have the same middle.
    Center,
    /// Where the trigger ends.
    End,
}

/// Where a floating part stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Beside its trigger, as a menu does. In core's model the two are one
    /// column or row, so the room between them is the density's floor (S-5).
    Beside {
        /// On which side.
        side: Side,
        /// From where along that side.
        along: Along,
        /// It is at least as wide as the trigger.
        as_wide: bool,
    },
    /// In the middle of the window, as a dialog does.
    Center,
    /// Along the bottom edge, from side to side, as a sheet does. It is attached to
    /// those three edges, and keeps its room to the top one.
    Foot,
}

/// How a part floats. The room it leaves to the window's edges is not said here:
/// it is core's floor for the density it has (S-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Float {
    /// Where it stands.
    pub place: Place,
    /// Nothing beneath it can be reached while it is open.
    pub modal: bool,
    /// Back, Escape and a press outside ask for it to be closed.
    pub dismissible: bool,
}

/// Why a floating part should close.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The system's Back, or Escape.
    Back,
    /// A press outside it.
    Outside,
    /// All of its trigger has left the view (core's `floating` rule).
    Gone,
    /// The focus has gone on to something outside it.
    Left,
}

/// The name of a layer, which is never used again.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LayerId(pub(crate) u64);

/// One part that floats, while it is open.
#[derive(Debug, Clone)]
pub struct Layer {
    pub(crate) id: LayerId,
    /// The way to the view that opened it.
    pub(crate) owner: Vec<ViewId>,
    /// Nothing while it is being built.
    pub(crate) element: Option<ElementId>,
    pub(crate) trigger: Option<ElementId>,
    pub(crate) float: Float,
    /// What it was last laid out in.
    pub(crate) limits: Option<Limits>,
}

impl Layer {
    /// Its name.
    #[must_use]
    pub fn id(&self) -> LayerId {
        self.id
    }

    /// Its outermost element. Where that stands is measured from the window's
    /// own corner.
    #[must_use]
    pub fn element(&self) -> Option<ElementId> {
        self.element
    }

    /// What it was opened from.
    #[must_use]
    pub fn trigger(&self) -> Option<ElementId> {
        self.trigger
    }

    /// How it floats.
    #[must_use]
    pub fn float(&self) -> Float {
        self.float
    }
}

// --------------------------------------------------------------- placement

/// The room a floating part may take.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Limits {
    pub(crate) least_width: f64,
    pub(crate) width: f64,
    pub(crate) height: Option<f64>,
}

/// The window, and the trigger in it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Around {
    pub(crate) width: f64,
    pub(crate) height: Option<f64>,
    pub(crate) trigger: Frame,
    /// The room between it and what floats beside it.
    pub(crate) gap: f64,
    /// The room between what floats and the window's edges (S-14).
    pub(crate) edge: f64,
    pub(crate) right_to_left: bool,
}

impl Around {
    /// Whether any of the trigger is in the window.
    pub(crate) fn sees_trigger(&self) -> bool {
        let seen = |from: f64, long: f64, room: f64| {
            let to = from + long;
            // Something with no size is where it is.
            (from < room && to > 0.0) || (long <= 0.0 && (0.0..=room).contains(&from))
        };
        let Frame {
            x,
            y,
            width,
            height,
        } = self.trigger;
        seen(x, width, self.width) && seen(y, height, self.height.unwrap_or(f64::INFINITY))
    }

    /// The room before and after the trigger, along one way.
    fn sides(&self, across: bool) -> (f64, f64) {
        let (gap, edge) = (self.gap, self.edge);
        let (from, long, room) = if across {
            (self.trigger.x, self.trigger.width, self.width)
        } else {
            let room = self.height.unwrap_or(f64::INFINITY);
            (self.trigger.y, self.trigger.height, room)
        };
        (from - gap - edge, room - edge - (from + long + gap))
    }

    pub(crate) fn limits(&self, float: Float) -> Limits {
        let edge = self.edge;
        let width = (self.width - 2.0 * edge).max(0.0);
        let height = self.height.map(|h| (h - 2.0 * edge).max(0.0));
        let whole = Limits {
            least_width: 0.0,
            width,
            height,
        };
        match float.place {
            Place::Center => whole,
            Place::Foot => Limits {
                least_width: self.width,
                width: self.width,
                height: self.height.map(|h| (h - edge).max(0.0)),
            },
            Place::Beside { side, as_wide, .. } => {
                let least_width = if as_wide {
                    self.trigger.width.min(width)
                } else {
                    0.0
                };
                let across = matches!(side, Side::Before | Side::After);
                let (before, after) = self.sides(across);
                // It does not cover what opened it, so it has one side's room.
                // Where neither has room for one row, it has the window's.
                let most = before.max(after);
                let most = if most < flat::component::action::MIN_TARGET {
                    f64::INFINITY
                } else {
                    most
                };
                if across {
                    Limits {
                        least_width: least_width.min(most),
                        width: most.min(width),
                        height,
                    }
                } else {
                    Limits {
                        least_width,
                        width,
                        height: height.map(|h| h.min(most)),
                    }
                }
            }
        }
    }

    /// Where a part of this size stands.
    pub(crate) fn place(&self, float: Float, width: f64, height: f64) -> (f64, f64) {
        const HALF: f64 = 0.5;
        let edge = self.edge;
        // Into the window, and from its start where it is larger.
        let inside = |at: f64, long: f64, room: f64| at.min(room - edge - long).max(edge);
        let tall = self.height.unwrap_or(f64::INFINITY);
        let (x, y) = match float.place {
            Place::Center => (
                (self.width - width) * HALF,
                self.height.map_or(edge, |h| (h - height) * HALF),
            ),
            // Its own height leaves the room at the top.
            Place::Foot => return (0.0, self.height.map_or(0.0, |h| (h - height).max(0.0))),
            Place::Beside { side, along, .. } => {
                let gap = self.gap;
                let t = self.trigger;
                let across = matches!(side, Side::Before | Side::After);
                let long = if across { width } else { height };
                let (before, after) = self.sides(across);
                let wants_after = match side {
                    Side::Below => true,
                    Side::Above => false,
                    Side::After => !self.right_to_left,
                    Side::Before => self.right_to_left,
                };
                let goes_after = if wants_after {
                    long <= after || after >= before
                } else {
                    long > before && after > before
                };
                let beside = |from: f64, size: f64| {
                    if goes_after {
                        from + size + gap
                    } else {
                        from - gap - long
                    }
                };
                let share = |from: f64, size: f64, own: f64, turned: bool| match along {
                    Along::Center => from + (size - own) * HALF,
                    Along::Start if !turned => from,
                    Along::End if turned => from,
                    Along::Start | Along::End => from + size - own,
                };
                if across {
                    (beside(t.x, t.width), share(t.y, t.height, height, false))
                } else {
                    let x = share(t.x, t.width, width, self.right_to_left);
                    (x, beside(t.y, t.height))
                }
            }
        };
        (inside(x, width, self.width), inside(y, height, tall))
    }
}

// -------------------------------------------------------------------- view

/// A view, and what floats beside it while it is open.
#[derive(Debug, Clone)]
pub struct Floating<A, P, D> {
    trigger: A,
    float: Float,
    panel: Option<P>,
    dismiss: D,
}

/// Shows `panel`, while there is one, over everything else. `dismiss` hears
/// that the person wants it closed.
pub fn floating<S: 'static, A, P, D: Fn(&mut S, Why) + 'static>(
    trigger: A,
    float: Float,
    panel: Option<P>,
    dismiss: D,
) -> Floating<A, P, D> {
    Floating {
        trigger,
        float,
        panel,
        dismiss,
    }
}

/// What [`Floating`] keeps.
#[derive(Debug)]
pub struct FloatingMemo<A, P> {
    trigger: A,
    open: Option<Open<P>>,
}

#[derive(Debug)]
struct Open<P> {
    layer: LayerId,
    element: ElementId,
    memo: P,
}

const TRIGGER: ViewId = ViewId(0);
const PANEL: ViewId = ViewId(1);

fn open<S: 'static, P: View<S>>(
    panel: &P,
    float: Float,
    trigger: ElementId,
    state: &S,
    cx: &mut BuildCx<'_>,
) -> Open<P::Memo> {
    // Its place among the layers comes first: what opens inside it is over it.
    let layer = cx.open_layer(float);
    let (element, memo) = cx.inside(PANEL, |cx| panel.build(state, cx));
    cx.set_layer(layer, element, trigger, float);
    Open {
        layer,
        element,
        memo,
    }
}

impl<S: 'static, A: View<S>, P: View<S>, D: Fn(&mut S, Why) + 'static> View<S>
    for Floating<A, P, D>
{
    type Memo = FloatingMemo<A::Memo, P::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let (element, trigger) = cx.inside(TRIGGER, |cx| self.trigger.build(state, cx));
        let panel = self.panel.as_ref();
        let open = panel.map(|p| open(p, self.float, element, state, cx));
        (element, FloatingMemo { trigger, open })
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let element = cx.inside(TRIGGER, |cx| {
            self.trigger
                .rebuild(&prev.trigger, state, &mut memo.trigger, cx, element)
        });
        match (&self.panel, &prev.panel, &mut memo.open) {
            (Some(panel), Some(before), Some(open)) => {
                open.element = cx.inside(PANEL, |cx| {
                    panel.rebuild(before, state, &mut open.memo, cx, open.element)
                });
                cx.set_layer(open.layer, open.element, element, self.float);
            }
            (Some(panel), _, now) => *now = Some(open(panel, self.float, element, state, cx)),
            (None, before, now) => {
                if let (Some(before), Some(mut open)) = (before, now.take()) {
                    before.teardown(&mut open.memo, cx, open.element);
                    cx.close_layer(open.layer);
                }
            }
        }
        element
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        if let (Some(panel), Some(mut open)) = (&self.panel, memo.open.take()) {
            panel.teardown(&mut open.memo, cx, open.element);
            cx.close_layer(open.layer);
        }
        self.trigger.teardown(&mut memo.trigger, cx, element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        match (path, &self.panel, &mut memo.open) {
            ([], Some(_), Some(_)) => {
                let ViewEvent::Dismiss(why) = event else {
                    return EventOutcome::Ignored;
                };
                (self.dismiss)(state, why);
                EventOutcome::Handled
            }
            ([TRIGGER, rest @ ..], ..) => self.trigger.event(&mut memo.trigger, rest, event, state),
            ([PANEL, rest @ ..], Some(panel), Some(open)) => {
                panel.event(&mut open.memo, rest, event, state)
            }
            _ => EventOutcome::Ignored,
        }
    }
}
