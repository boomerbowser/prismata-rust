//! What a finger means (design 04 §3.5): a press, a drag, a scroll, a menu, a
//! pinch. The recognisers are the library's own, so that what a finger drags
//! can go on at the finger's speed.
//!
//! A finger that is down may still mean several things. The first that it does
//! enough for has it, and it means nothing else until it is up. Of two that
//! want the same, the innermost has it.

use std::time::Duration;

use crate::input::{PointerEvent, PointerKind, WheelEvent, WheelPhase};
use crate::physics::{Feel, Trail};
use crate::root::Root;
use crate::scroll::{Axis, axis};
use crate::tree::{Element, ElementId};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// Which part of a movement it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Stage {
    /// It has begun.
    Began,
    /// It goes on.
    Moved,
    /// It is over, and is meant.
    Ended,
    /// It is over, and is to be as if it had not been.
    Cancelled,
}

/// A drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pan {
    /// Which part of it.
    pub stage: Stage,
    /// Where it began in the window, in points.
    pub from: (f64, f64),
    /// How far it has gone since it began to be one, across and down.
    pub by: (f64, f64),
    /// How fast it goes, in points a second.
    pub speed: (f64, f64),
}

/// Two fingers, or a trackpad's own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pinch {
    /// Which part of it.
    pub stage: Stage,
    /// The middle of it in the window, in points.
    pub at: (f64, f64),
    /// How many times as far apart as they were.
    pub scale: f64,
    /// How far they have turned, in degrees, the way a clock does.
    pub turn: f64,
}

/// What a person did with a view, besides pressing it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub enum Gesture {
    /// It was dragged.
    Pan(Pan),
    /// Its menu is asked for, at this place in the window: by a finger that
    /// rests, a second button, a key, or a remote's Select held down.
    Menu(f64, f64),
    /// It was pressed twice, at this place in the window. Each press is one as
    /// well.
    Double(f64, f64),
    /// It was pinched or turned.
    Pinch(Pinch),
}

/// Which drags a view wants.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a gesture of its own that a view wants or does not"
)]
pub struct Wants {
    /// Drags from side to side.
    pub across: bool,
    /// Drags up and down.
    pub down: bool,
    /// A mouse drags it from the moment it is down, as a slider's thumb. A
    /// finger that only taps it drags it there, too.
    pub at_once: bool,
    /// Only drags that begin this near to the leading edge of the window, in
    /// points.
    pub edge: Option<f64>,
    /// A menu.
    pub menu: bool,
    /// A double press.
    pub double: bool,
    /// A pinch.
    pub pinch: bool,
}

impl Wants {
    /// What this and another view of the same element want.
    fn and(self, other: Self) -> Self {
        Self {
            across: self.across || other.across,
            down: self.down || other.down,
            at_once: self.at_once || other.at_once,
            edge: self.edge.or(other.edge),
            menu: self.menu || other.menu,
            double: self.double || other.double,
            pinch: self.pinch || other.pinch,
        }
    }

    fn has(self, way: Axis) -> bool {
        match way {
            Axis::Across => self.across,
            Axis::Down => self.down,
        }
    }

    fn pans(self) -> bool {
        self.across || self.down
    }
}

/// Hears a gesture on the view inside it.
#[derive(Debug, Clone)]
pub struct OnGesture<V, F> {
    view: V,
    wants: Wants,
    hear: F,
}

/// Calls `hear` for each of the gestures in `wants` on `view`. What it answers
/// `Ignored` to goes on to what is around it.
pub fn on_gesture<S: 'static, V: View<S>, F: Fn(&mut S, Gesture) -> EventOutcome + 'static>(
    view: V,
    wants: Wants,
    hear: F,
) -> OnGesture<V, F> {
    OnGesture { view, wants, hear }
}

/// Calls `hear` as `view` is dragged along one axis. The other is left to what
/// is around it, so a row that is swiped is in a list that scrolls.
pub fn on_pan<S: 'static, V: View<S>, F: Fn(&mut S, Pan) + 'static>(
    view: V,
    along: Axis,
    hear: F,
) -> OnGesture<V, impl Fn(&mut S, Gesture) -> EventOutcome + 'static> {
    let wants = Wants {
        across: along == Axis::Across,
        down: along == Axis::Down,
        ..Wants::default()
    };
    on_gesture(view, wants, move |state, gesture| match gesture {
        Gesture::Pan(pan) => {
            hear(state, pan);
            EventOutcome::Handled
        }
        _ => EventOutcome::Ignored,
    })
}

/// Calls `hear` when `view`'s menu is asked for: by a finger that rests on it,
/// a second button, the menu key, or a remote's Select held down.
pub fn on_menu<S: 'static, V: View<S>, F: Fn(&mut S, (f64, f64)) + 'static>(
    view: V,
    hear: F,
) -> OnGesture<V, impl Fn(&mut S, Gesture) -> EventOutcome + 'static> {
    let wants = Wants {
        menu: true,
        ..Wants::default()
    };
    on_gesture(view, wants, move |state, gesture| match gesture {
        Gesture::Menu(x, y) => {
            hear(state, (x, y));
            EventOutcome::Handled
        }
        _ => EventOutcome::Ignored,
    })
}

impl<S: 'static, V, F> View<S> for OnGesture<V, F>
where
    V: View<S>,
    F: Fn(&mut S, Gesture) -> EventOutcome + 'static,
{
    type Memo = V::Memo;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, V::Memo) {
        let (element, memo) = self.view.build(state, cx);
        cx.set_wants(element, cx.wants(element).and(self.wants));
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
        if now != element {
            cx.set_wants(now, cx.wants(now).and(self.wants));
        } else if self.wants != prev.wants {
            // What it wants now, and no longer what it did.
            cx.set_wants(now, self.wants);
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
        match (self.view.event(memo, path, event, state), event) {
            (EventOutcome::Ignored, ViewEvent::Gesture(gesture)) => (self.hear)(state, gesture),
            (outcome, _) => outcome,
        }
    }
}

// ----------------------------------------------------------------- a finger

/// What has a finger.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Has {
    /// Nothing yet: it may press what it is on.
    Nothing,
    /// It means nothing until it is up.
    Spent,
    /// It scrolls this.
    Scroll(ElementId, Axis),
    /// It drags this, from where that began.
    Pan(ElementId, (f64, f64)),
    /// It is one of two.
    Pinch(ElementId),
}

/// A finger or a pointer that is down.
#[derive(Debug, Clone)]
pub(crate) struct Finger {
    id: u64,
    kind: PointerKind,
    since: Duration,
    from: (f64, f64),
    at: (f64, f64),
    trail: Trail,
    under: ElementId,
    has: Has,
    /// It has gone further than one that rests.
    moved: bool,
    /// The field that had the focus as it went down.
    was_in: Option<ElementId>,
}

/// Two fingers that pinch.
#[derive(Debug, Clone, Copy)]
struct Pinching {
    element: ElementId,
    fingers: [u64; 2],
    from: ((f64, f64), (f64, f64)),
    last: Pinch,
}

/// The fingers that are down, and what the last did.
#[derive(Debug, Default)]
pub(crate) struct Fingers {
    down: Vec<Finger>,
    pinching: Option<Pinching>,
    /// A trackpad's pinch, which has no fingers.
    pad: Option<ElementId>,
    tapped: Option<(Duration, (f64, f64), ElementId)>,
    /// One that came up and dragged nothing, until its press is dealt with.
    up: Option<Finger>,
    /// What a trackpad scrolls, until its fingers and their glide are over.
    wheel: Option<Wheel>,
}

#[derive(Debug, Clone, Copy)]
struct Wheel {
    scroller: Option<ElementId>,
    axis: Axis,
    /// Its own end has it now, and the rest of the glide is not read.
    over: bool,
    /// When it last moved.
    last: Duration,
}

fn far((x, y): (f64, f64), (to_x, to_y): (f64, f64)) -> (f64, f64) {
    (to_x - x, to_y - y)
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// The nearest to `from`, from it outward, that wants a gesture.
    fn wanting(&self, from: ElementId, which: impl Fn(crate::Wants) -> bool) -> Option<ElementId> {
        let mut at = Some(from);
        while let Some(id) = at {
            let element = self.tree.get(id)?;
            if which(element.wants()) {
                return Some(id);
            }
            at = element.parent();
        }
        None
    }

    fn gesture(&mut self, to: ElementId, gesture: Gesture) -> EventOutcome {
        self.send(to, ViewEvent::Gesture(gesture))
    }

    /// A finger went down on `under`. Returns whether something has it already,
    /// and it presses nothing: what scrolled, and was stopped by it, or what a
    /// mouse drags at once.
    pub(crate) fn finger_down(&mut self, event: &PointerEvent, under: ElementId) -> bool {
        let now = self.router.now;
        let at = (event.x, event.y);
        let mut finger = Finger {
            id: event.id,
            kind: event.kind,
            since: now,
            from: at,
            at,
            trail: Trail::default(),
            under,
            has: Has::Nothing,
            moved: false,
            was_in: self.typed_in(),
        };
        finger.trail.add(now, event.x, event.y);
        let mut above = Some(under);
        while let Some(id) = above.filter(|_| event.kind.scrolls()) {
            if let Some(way) = axis(&self.tree, id)
                && self.stop(id)
            {
                finger.has = Has::Scroll(id, way);
                break;
            }
            above = self.tree.get(id).and_then(Element::parent);
        }
        let caught = finger.has != Has::Nothing;
        self.router.fingers.down.retain(|f| f.id != event.id);
        self.router.fingers.down.push(finger);
        if !caught {
            self.pinch_begins();
            if event.kind.hovers()
                && let Some(to) = self.wanting(under, |w| w.at_once && w.pans())
            {
                self.pan_begins(event.id, to, at);
                return true;
            }
        }
        caught
    }

    fn finger(&mut self, id: u64) -> Option<&mut Finger> {
        self.router.fingers.down.iter_mut().find(|f| f.id == id)
    }

    fn pan_begins(&mut self, id: u64, to: ElementId, from: (f64, f64)) {
        if let Some(finger) = self.finger(id) {
            finger.has = Has::Pan(to, from);
        }
        let pan = Pan {
            stage: Stage::Began,
            from,
            by: (0.0, 0.0),
            speed: (0.0, 0.0),
        };
        let _ = self.gesture(to, Gesture::Pan(pan));
    }

    /// A finger moved. Returns whether something has it, and it no longer
    /// presses what it is on.
    pub(crate) fn finger_moved(&mut self, event: &PointerEvent) -> bool {
        let now = self.router.now;
        let feel = self.feel();
        let slop = feel.hand(!event.kind.hovers()).slop;
        let Some(finger) = self.finger(event.id) else {
            return false;
        };
        let to = (event.x, event.y);
        let step = far(finger.at, to);
        finger.at = to;
        finger.trail.add(now, event.x, event.y);
        let way = far(finger.from, to);
        finger.moved |= way.0.hypot(way.1) > slop;
        let finger = finger.clone();
        if let Some(pinching) = self.router.fingers.pinching
            && pinching.fingers.contains(&event.id)
            && self.pinch_moves(pinching, slop)
        {
            return true;
        }
        match finger.has {
            Has::Nothing if finger.moved => self.drag_begins(&finger, way, slop),
            Has::Nothing => false,
            Has::Scroll(scroller, along) => {
                // Two that scroll it together move it as one does.
                let down = self.router.fingers.down.iter();
                let all = down.filter(|f| f.has == finger.has).count().max(1);
                let all = u32::try_from(all).unwrap_or(1);
                let by = -along.of(step) / f64::from(all);
                self.drag(scroller, self.onward(scroller, along, by));
                true
            }
            Has::Pan(to, from) => {
                let pan = Pan {
                    stage: Stage::Moved,
                    from,
                    by: far(from, finger.at),
                    speed: finger.trail.speed(now),
                };
                let _ = self.gesture(to, Gesture::Pan(pan));
                true
            }
            Has::Spent | Has::Pinch(_) => true,
        }
    }

    /// The same movement in the way a thing reads.
    fn onward(&self, scroller: ElementId, along: Axis, by: f64) -> f64 {
        if along == Axis::Across && self.tree.theme(scroller).reads_right_to_left() {
            -by
        } else {
            by
        }
    }

    /// A finger has gone far enough to mean a drag. The innermost that wants
    /// one this way has it.
    fn drag_begins(&mut self, finger: &Finger, way: (f64, f64), slop: f64) -> bool {
        let along = Axis::most(way);
        let width = self.element().and_then(|r| self.tree.get(r));
        let width = width.map_or(0.0, |r| r.frame().width);
        let mut above = Some(finger.under);
        while let Some(id) = above {
            let Some(element) = self.tree.get(id) else {
                break;
            };
            above = element.parent();
            let wants = element.wants();
            let turned = self.tree.theme(id).reads_right_to_left();
            let in_from = if turned {
                width - finger.from.0
            } else {
                finger.from.0
            };
            let near = wants.edge.is_none_or(|edge| in_from <= edge);
            if wants.has(along) && near {
                // It follows from where it began to be a drag, without a jump.
                let share = slop / way.0.hypot(way.1);
                let (x, y) = finger.from;
                let from = (x + way.0 * share, y + way.1 * share);
                self.pan_begins(finger.id, id, from);
                return true;
            }
            let scrolls = finger.kind.scrolls() && axis(&self.tree, id) == Some(along);
            if scrolls && crate::scroll::has_more(&self.tree, id) {
                let has = Has::Scroll(id, along);
                let joins = self.router.fingers.down.iter().any(|f| f.has == has);
                if let Some(finger) = self.finger(finger.id) {
                    finger.has = has;
                }
                if !joins {
                    let past = along.of(way);
                    let by = past - slop.copysign(past);
                    self.drag(id, self.onward(id, along, -by));
                }
                return true;
            }
        }
        false
    }

    /// A finger came up. Returns whether something had it.
    pub(crate) fn finger_up(&mut self, event: &PointerEvent) -> bool {
        let now = self.router.now;
        let all = &mut self.router.fingers.down;
        let Some(at) = all.iter().position(|f| f.id == event.id) else {
            return false;
        };
        let mut finger = all.remove(at);
        finger.trail.add(now, event.x, event.y);
        finger.at = (event.x, event.y);
        let speed = finger.trail.speed(now);
        match finger.has {
            Has::Nothing => {
                self.router.fingers.up = Some(finger);
                false
            }
            Has::Spent => true,
            Has::Scroll(scroller, along) => {
                let speed = self.onward(scroller, along, -along.of(speed));
                self.let_go(scroller, speed, now);
                true
            }
            Has::Pan(to, from) => {
                let pan = Pan {
                    stage: Stage::Ended,
                    from,
                    by: far(from, finger.at),
                    speed,
                };
                let _ = self.gesture(to, Gesture::Pan(pan));
                true
            }
            Has::Pinch(_) => {
                self.pinch_ends(Stage::Ended);
                true
            }
        }
    }

    /// Whether the system itself selects in the field that has the focus, with its
    /// own handles, loupe and menu.
    fn selects_by_itself(&self) -> bool {
        self.feel() == Feel::Ios
    }

    /// A finger selected in a field, and came up: it did nothing else.
    pub(crate) fn finger_forgotten(&mut self, id: u64) {
        self.router.fingers.down.retain(|f| f.id != id);
    }

    /// A finger that dragged nothing came up, and has pressed what it pressed.
    pub(crate) fn tapped(&mut self) {
        let now = self.router.now;
        let Some(finger) = self.router.fingers.up.take() else {
            return;
        };
        if finger.moved {
            self.router.fingers.tapped = None;
            return;
        }
        if !finger.kind.hovers()
            && let Some(field) = self.field_at(finger.under)
            && !(self.selects_by_itself() && finger.was_in == Some(field))
        {
            let unit = self.clicked(field, finger.at, true);
            self.press_in(field, finger.at, unit, false);
        }
        if !finger.kind.hovers()
            && let Some(to) = self.wanting(finger.under, |w| w.at_once && w.pans())
        {
            self.pan_begins(finger.id, to, finger.at);
            let pan = Pan {
                stage: Stage::Ended,
                from: finger.at,
                by: (0.0, 0.0),
                speed: (0.0, 0.0),
            };
            let _ = self.gesture(to, Gesture::Pan(pan));
        }
        let Some(to) = self.wanting(finger.under, |w| w.double) else {
            self.router.fingers.tapped = None;
            return;
        };
        let hand = self.feel().hand(!finger.kind.hovers());
        let before = self.router.fingers.tapped.take();
        let twice = before.is_some_and(|(when, at, what)| {
            let (x, y) = far(at, finger.at);
            what == to && now.saturating_sub(when) <= hand.double && x.hypot(y) <= hand.near
        });
        if twice {
            let (x, y) = finger.at;
            let _ = self.gesture(to, Gesture::Double(x, y));
        } else {
            self.router.fingers.tapped = Some((now, finger.at, to));
        }
    }

    /// The system took a finger, or Escape was pressed: what it had begun is to
    /// be as if it had not been. Every finger, where `id` is nothing. Returns
    /// whether anything had one.
    pub(crate) fn finger_cancelled(&mut self, id: Option<u64>) -> bool {
        let now = self.router.now;
        let gone = |f: &Finger| id.is_none_or(|id| f.id == id);
        let (cancelled, left): (Vec<_>, Vec<_>) = std::mem::take(&mut self.router.fingers.down)
            .into_iter()
            .partition(gone);
        self.router.fingers.down = left;
        let mut had = false;
        for finger in cancelled {
            had |= finger.has != Has::Nothing;
            match finger.has {
                // It stays where it is, and comes back from past its end.
                Has::Scroll(scroller, _) => self.let_go(scroller, 0.0, now),
                Has::Pan(to, from) => {
                    let pan = Pan {
                        stage: Stage::Cancelled,
                        from,
                        by: far(from, finger.at),
                        speed: (0.0, 0.0),
                    };
                    let _ = self.gesture(to, Gesture::Pan(pan));
                }
                Has::Pinch(_) => self.pinch_ends(Stage::Cancelled),
                Has::Nothing | Has::Spent => {}
            }
        }
        had
    }

    // -------------------------------------------------------------- a pinch

    /// Two fingers are down on something that is pinched.
    fn pinch_begins(&mut self) {
        let down = &self.router.fingers.down;
        let [a, b] = down.as_slice() else {
            return;
        };
        let free = |f: &Finger| f.kind == PointerKind::Touch && !matches!(f.has, Has::Spent);
        if !free(a) || !free(b) || self.router.fingers.pinching.is_some() {
            return;
        }
        let to = self.wanting(a.under, |w| w.pinch);
        let Some(element) = to.filter(|_| to == self.wanting(b.under, |w| w.pinch)) else {
            return;
        };
        let last = Pinch {
            stage: Stage::Began,
            at: middle(a.at, b.at),
            scale: 1.0,
            turn: 0.0,
        };
        self.router.fingers.pinching = Some(Pinching {
            element,
            fingers: [a.id, b.id],
            from: (a.at, b.at),
            last,
        });
    }

    fn pinch_moves(&mut self, mut pinching: Pinching, slop: f64) -> bool {
        let at = |id: u64| {
            let mut down = self.router.fingers.down.iter();
            down.find(|f| f.id == id).map(|f| f.at)
        };
        let [first, second] = pinching.fingers;
        let (Some(a), Some(b)) = (at(first), at(second)) else {
            return false;
        };
        let (was_x, was_y) = far(pinching.from.0, pinching.from.1);
        let (x, y) = far(a, b);
        let (before, now) = (was_x.hypot(was_y).max(1.0), x.hypot(y).max(1.0));
        let turn = (was_x * y - was_y * x).atan2(was_x * x + was_y * y);
        // Turned so far, a finger has gone as far as one that drags.
        let turned = turn.abs() * before / 2.0;
        let has = self.router.fingers.down.iter();
        let mut has = has
            .filter(|f| pinching.fingers.contains(&f.id))
            .map(|f| f.has);
        let pinches = has.any(|h| h == Has::Pinch(pinching.element));
        if !pinches && (now - before).abs() < slop && turned < slop {
            // Two that go the same way scroll, as one does.
            return false;
        }
        if !pinches {
            for id in pinching.fingers {
                self.release_pointer(id);
                let was = self.finger(id).map(|f| f.has);
                if let Some(Has::Scroll(scroller, _)) = was {
                    let time = self.router.now;
                    self.let_go(scroller, 0.0, time);
                }
                if let Some(finger) = self.finger(id) {
                    finger.has = Has::Pinch(pinching.element);
                }
            }
            let _ = self.gesture(pinching.element, Gesture::Pinch(pinching.last));
        }
        pinching.last = Pinch {
            stage: Stage::Moved,
            at: middle(a, b),
            scale: now / before,
            turn: turn.to_degrees(),
        };
        self.router.fingers.pinching = Some(pinching);
        let _ = self.gesture(pinching.element, Gesture::Pinch(pinching.last));
        true
    }

    /// One finger of a pinch is gone. The other means nothing until it is up.
    fn pinch_ends(&mut self, stage: Stage) {
        let Some(pinching) = self.router.fingers.pinching.take() else {
            return;
        };
        for id in pinching.fingers {
            if let Some(finger) = self.finger(id) {
                finger.has = Has::Spent;
            }
        }
        let last = Pinch {
            stage,
            ..pinching.last
        };
        let _ = self.gesture(pinching.element, Gesture::Pinch(last));
    }

    /// A trackpad's own pinch.
    pub(crate) fn pad_pinched(&mut self, pinch: Pinch) -> EventOutcome {
        if pinch.stage == Stage::Began {
            let (x, y) = pinch.at;
            let under = self.under(x, y);
            self.router.fingers.pad = under.and_then(|u| self.wanting(u, |w| w.pinch));
        }
        let to = self.router.fingers.pad;
        if matches!(pinch.stage, Stage::Ended | Stage::Cancelled) {
            self.router.fingers.pad = None;
        }
        match to {
            Some(to) => self.gesture(to, Gesture::Pinch(pinch)),
            None => EventOutcome::Ignored,
        }
    }

    // --------------------------------------------------------------- a menu

    /// Asks for the menu of what is at `from`, or around it.
    pub(crate) fn ask_menu(&mut self, from: ElementId, (x, y): (f64, f64)) -> EventOutcome {
        match self.wanting(from, |w| w.menu) {
            Some(to) => self.gesture(to, Gesture::Menu(x, y)),
            None => EventOutcome::Ignored,
        }
    }

    /// When a finger that rests asks for a menu, the first of them.
    pub(crate) fn finger_holds(&self) -> Option<Duration> {
        let down = self.router.fingers.down.iter();
        down.filter_map(|f| self.holds_at(f)).min()
    }

    fn holds_at(&self, f: &Finger) -> Option<Duration> {
        let rests = f.has == Has::Nothing && !f.moved && f.kind.scrolls();
        let hold = self.feel().hand(true).hold;
        let menu = rests.then(|| {
            let menu = self.wanting(f.under, |w| w.menu);
            menu.or_else(|| self.field_at(f.under))
        });
        let menu = menu.flatten();
        menu.map(|_| f.since.saturating_add(hold))
    }

    /// Asks for the menus that fingers have rested for.
    pub(crate) fn fingers_rest(&mut self, now: Duration) {
        for finger in self.router.fingers.down.clone() {
            if self.holds_at(&finger).is_none_or(|at| at > now) {
                continue;
            }
            // It does not press as well, when it comes up.
            self.release_pointer(finger.id);
            if let Some(finger) = self.finger(finger.id) {
                finger.has = Has::Spent;
            }
            if let Some(field) = self.field_at(finger.under)
                && !(self.selects_by_itself() && finger.was_in == Some(field))
            {
                self.rested_in(finger.id, field, finger.at);
            }
            let _ = self.ask_menu(finger.under, finger.at);
        }
    }

    // -------------------------------------------------------------- a wheel

    /// A wheel turned, or two fingers moved on a trackpad.
    pub(crate) fn wheel(&mut self, event: &WheelEvent) -> EventOutcome {
        let now = self.router.now;
        let by = (event.by_x, event.by_y);
        let feel = self.feel();
        if event.phase == WheelPhase::Began {
            if let Some(Wheel {
                scroller: Some(scroller),
                ..
            }) = self.router.fingers.wheel.take()
            {
                self.stop(scroller);
            }
            // Fingers that are back stop what comes back from an end, too.
            let mut above = self.under(event.x, event.y);
            while let Some(id) = above {
                self.stop(id);
                above = self.tree.get(id).and_then(Element::parent);
            }
        }
        // Fingers on a trackpad scroll what they began on until they are up and
        // their glide is over. A wheel's notch scrolls what is under it.
        let held = self.router.fingers.wheel;
        let held = held.filter(|_| event.phase != WheelPhase::Notch);
        let mut wheel = match held {
            Some(wheel) => wheel,
            None if by == (0.0, 0.0) => return EventOutcome::Ignored,
            None => {
                let along = Axis::most(by);
                let under = self.under(event.x, event.y);
                Wheel {
                    scroller: under.and_then(|u| self.scroller_of(u, along)),
                    axis: along,
                    over: false,
                    last: now,
                }
            }
        };
        let since = now.saturating_sub(wheel.last);
        wheel.last = now;
        let live = wheel.scroller.filter(|s| self.tree.get(*s).is_some());
        self.router.fingers.wheel = match event.phase {
            WheelPhase::Notch | WheelPhase::GlideEnded => None,
            _ => Some(wheel),
        };
        let Some(scroller) = live else {
            return EventOutcome::Ignored;
        };
        let by = self.onward(scroller, wheel.axis, wheel.axis.of(by));
        match event.phase {
            WheelPhase::Began | WheelPhase::Moved => self.drag(scroller, by),
            WheelPhase::Ended => self.let_go(scroller, 0.0, now),
            WheelPhase::Notch => {
                self.stop(scroller);
                self.scroll(scroller, by);
            }
            WheelPhase::Glide if !wheel.over => {
                const HAIR: f64 = 1.0 / 128.0; // lint-tokens: allow(rounding, not a size)
                let left = by - self.scroll(scroller, by);
                if left.abs() > HAIR && feel.pulls() {
                    // Its own end has it from here, and the rest is not read.
                    let speed = by / since.as_secs_f64().max(f64::from(1_u8) / 240.0); // lint-tokens: allow(the shortest frame there is)
                    self.hit(scroller, speed, now);
                    wheel.over = true;
                    self.router.fingers.wheel = Some(wheel);
                }
            }
            WheelPhase::Glide | WheelPhase::GlideEnded => {}
        }
        EventOutcome::Handled
    }

    /// Forgets what is gone.
    pub(crate) fn settle_fingers(&mut self) {
        let tree = &self.tree;
        let live = |id: ElementId| tree.get(id).is_some();
        for finger in &mut self.router.fingers.down {
            let gone = match finger.has {
                Has::Nothing => !live(finger.under),
                Has::Spent => false,
                Has::Scroll(id, _) | Has::Pan(id, _) | Has::Pinch(id) => !live(id),
            };
            if gone {
                finger.has = Has::Spent;
            }
        }
        let fingers = &mut self.router.fingers;
        fingers.pinching = fingers.pinching.filter(|p| live(p.element));
        fingers.pad = fingers.pad.filter(|id| live(*id));
        fingers.tapped = fingers.tapped.filter(|(.., id)| live(*id));
    }
}

fn middle((x, y): (f64, f64), (to_x, to_y): (f64, f64)) -> (f64, f64) {
    (f64::midpoint(x, to_x), f64::midpoint(y, to_y))
}
