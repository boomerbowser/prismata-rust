//! What scrolls (CONTRACT §9, design 04 §3.6): a view larger than its place,
//! and what a finger, a trackpad, a wheel and keys do to it.
//!
//! What reaches its end stays there. Nothing of it goes on to what is around
//! it, and that is why a swipe in a table never moves the page.

use std::time::Duration;

use prismata_core::generated::flat::{component, room};

use crate::layout::{self, Frame};
use crate::physics::{Feel, Glide, Rebound};
use crate::root::{Root, Scrolled};
use crate::tree::{Change, ElementId, Kind, Tree};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// A way something can go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Axis {
    /// From side to side.
    Across,
    /// Up and down.
    Down,
}

impl Axis {
    /// The part of a place, or of a movement, along this.
    pub(crate) fn of(self, (x, y): (f64, f64)) -> f64 {
        match self {
            Self::Across => x,
            Self::Down => y,
        }
    }

    /// The one a movement is along the most.
    pub(crate) fn most((x, y): (f64, f64)) -> Self {
        if x.abs() > y.abs() {
            Self::Across
        } else {
            Self::Down
        }
    }

    pub(crate) fn long(self, frame: Frame) -> f64 {
        match self {
            Self::Across => frame.width,
            Self::Down => frame.height,
        }
    }

    pub(crate) fn from(self, frame: Frame) -> f64 {
        match self {
            Self::Across => frame.x,
            Self::Down => frame.y,
        }
    }
}

/// What the tree keeps with a view that scrolls.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Scroller {
    /// How much of it is before what is in view.
    pub(crate) down: f64,
    /// How long all of it is.
    pub(crate) whole: f64,
}

/// A view that scrolls where it is larger than its place.
#[derive(Debug, Clone)]
pub struct Scrolls<V> {
    view: V,
    axis: Axis,
}

/// `view` takes the height that is left where it stands, and what does not fit
/// is scrolled to. For many rows of one kind, [`list`](crate::list::list) has
/// only those in view.
pub fn scroll<V>(view: V) -> Scrolls<V> {
    Scrolls {
        view,
        axis: Axis::Down,
    }
}

/// `view` is as wide as it likes, and what does not fit is scrolled to from
/// side to side: core's `scroll`, for a component with less room than its
/// minimum (CONTRACT §10).
pub fn scroll_across<V>(view: V) -> Scrolls<V> {
    Scrolls {
        view,
        axis: Axis::Across,
    }
}

impl<S: 'static, V: View<S>> View<S> for Scrolls<V> {
    type Memo = (V::Memo, ElementId);

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        let (inner, memo) = self.view.build(state, cx);
        let element = cx.insert(Kind::Scroll(self.axis), vec![inner]);
        (element, (memo, inner))
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        (memo, inner): &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        if self.axis != prev.axis {
            cx.set_axis(element, self.axis);
        }
        let now = self.view.rebuild(&prev.view, state, memo, cx, *inner);
        if now != *inner {
            *inner = now;
            cx.set_children(element, vec![now]);
        }
        element
    }

    fn teardown(&self, (memo, inner): &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        self.view.teardown(memo, cx, *inner);
        cx.remove(element);
    }

    fn event(
        &self,
        (memo, _): &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        self.view.event(memo, path, event, state)
    }
}

// -------------------------------------------------------------- in the tree

/// Which way an element scrolls, where it does.
pub(crate) fn axis(tree: &Tree, id: ElementId) -> Option<Axis> {
    match tree.get(id)?.kind() {
        Kind::Rows(_) => Some(Axis::Down),
        Kind::Scroll(axis) => Some(*axis),
        _ => None,
    }
}

/// How long all of it is, how much is before what is in view, and how much is.
fn measure(tree: &Tree, id: ElementId) -> Option<Scrolled> {
    let room = axis(tree, id)?.long(tree.get(id)?.frame());
    let (down, whole) = match tree.list(id) {
        Some((rows, list)) => (list.scrolled(rows), list.whole(rows)),
        None => tree.scroller(id).map(|s| (s.down, s.whole))?,
    };
    Some(Scrolled {
        down,
        whole,
        room,
        past: 0.0,
        stretch: 0.0,
    })
}

/// Whether there is more of it than can be seen.
pub(crate) fn has_more(tree: &Tree, id: ElementId) -> bool {
    const HAIR: f64 = 0.5;
    measure(tree, id).is_some_and(|s| s.room > 0.0 && s.whole > s.room + HAIR)
}

// --------------------------------------------------------------- it moves by

/// Something that scrolls by itself, after a finger or an edge.
#[derive(Debug, Clone, Copy)]
struct Moving {
    scroller: ElementId,
    start: Duration,
    what: What,
}

#[derive(Debug, Clone, Copy)]
enum What {
    /// It goes on. This much of its way is done.
    Glide(Glide, f64),
    /// It comes back to its end: the last one, or the first.
    Back(Rebound, bool),
}

/// Something that is pulled past its end.
#[derive(Debug, Clone, Copy)]
struct Over {
    scroller: ElementId,
    /// How far the finger went, on past the last or back past the first, which
    /// is less than nothing.
    pulled: f64,
    /// What is seen of that, in points.
    past: f64,
    /// The same, as a share of Android's full stretch.
    stretch: f64,
}

/// Everything that scrolls by itself.
#[derive(Debug, Default)]
pub(crate) struct Scrolling {
    feel: Option<Feel>,
    moving: Vec<Moving>,
    over: Vec<Over>,
}

impl Scrolling {
    pub(crate) fn feel(&self) -> Feel {
        self.feel.unwrap_or(Feel::Desktop)
    }

    pub(crate) fn moves(&self) -> bool {
        !self.moving.is_empty()
    }

    /// How far something is shown past its end, in points.
    pub(crate) fn past(&self, id: ElementId) -> f64 {
        self.over(id).map_or(0.0, |over| over.past)
    }

    fn over(&self, id: ElementId) -> Option<&Over> {
        self.over.iter().find(|o| o.scroller == id)
    }
}

/// Less than this is not seen: a quarter of a point.
const SEEN: f64 = 0.25; // lint-tokens: allow(a quarter of a point is less than a pixel)
/// The same, as a share of Android's full stretch.
const SEEN_OF_A_STRETCH: f64 = 0.0025; // lint-tokens: allow(a share, not a size)

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// Says whose scrolling this is. A desktop's, until the host does.
    pub fn set_feel(&mut self, feel: Feel) {
        self.router.scrolling.feel = Some(feel);
    }

    /// Whose scrolling it is.
    pub fn feel(&self) -> Feel {
        self.router.scrolling.feel()
    }

    /// Scrolls by so many points, on where that is more than nothing: a list,
    /// or a view that [`scroll`]s. Returns how far it went, which is less at
    /// either end.
    ///
    /// What there is of it is moved at once. [`lay_out`](Self::lay_out) then
    /// brings more, where a list needs it.
    pub fn scroll(&mut self, scroller: ElementId, by: f64) -> f64 {
        let Some(was) = measure(&self.tree, scroller).filter(|_| by.is_finite()) else {
            return 0.0;
        };
        if let Some((rows, list)) = self.tree.list_mut(scroller) {
            list.scroll_to(rows, was.down + by, was.room);
        } else if let Some(state) = self.tree.scroller_mut(scroller) {
            state.down = (was.down + by).clamp(0.0, (was.whole - was.room).max(0.0));
        }
        layout::put_scrolled(&mut self.tree, scroller);
        measure(&self.tree, scroller).map_or(0.0, |now| now.down - was.down)
    }

    /// Where a list, or a view that scrolls, is scrolled to. Nothing where it
    /// is neither.
    pub fn scrolled(&self, scroller: ElementId) -> Option<Scrolled> {
        let measured = measure(&self.tree, scroller)?;
        let over = self.router.scrolling.over(scroller);
        Some(over.map_or(measured, |over| Scrolled {
            past: over.past,
            stretch: over.stretch,
            ..measured
        }))
    }

    /// Scrolls whatever holds an element by as little as brings all of it into
    /// view, clear of the edge that fades (CONTRACT §9).
    pub fn bring_into_view(&mut self, element: ElementId) {
        self.bring(element, None);
    }

    /// The same for one place in an element, given in the window.
    pub(crate) fn bring_place(&mut self, element: ElementId, place: Frame) {
        self.bring(element, Some(place));
    }

    fn bring(&mut self, element: ElementId, mut place: Option<Frame>) {
        let mut above = self
            .tree
            .get(element)
            .and_then(crate::tree::Element::parent);
        while let Some(scroller) = above {
            above = self
                .tree
                .get(scroller)
                .and_then(crate::tree::Element::parent);
            let Some(axis) = axis(&self.tree, scroller) else {
                continue;
            };
            let Some(seen) = measure(&self.tree, scroller).map(|s| s.room) else {
                continue;
            };
            let whole = self.tree.in_window(element);
            let (at, view) = (place.unwrap_or(whole), self.tree.in_window(scroller));
            let long = axis.long(at);
            let from = axis.from(at) - axis.from(view);
            let mut fade = component::scroll_area::FADE_DEPTH;
            if self.feel() == Feel::Room {
                // A television hides what is at the edge of its screen.
                fade = fade.max(match axis {
                    Axis::Across => room::safe::X,
                    Axis::Down => room::safe::Y,
                });
            }
            // What is as tall as the view has its start in view.
            let clear = fade.min(((seen - long) / 2.0).max(0.0));
            let short = from - clear;
            let far = from + long + clear - seen;
            let by = if short < 0.0 || long > seen {
                short
            } else {
                far.max(0.0)
            };
            let turned = axis == Axis::Across && self.tree.theme(scroller).reads_right_to_left();
            self.scroll(scroller, if turned { -by } else { by });
            // It went with what holds it.
            let now = self.tree.in_window(element);
            if let Some(place) = &mut place {
                place.x += now.x - whole.x;
                place.y += now.y - whole.y;
            }
        }
    }

    /// Follows a finger that has gone so many points on. At its end it gives,
    /// where the system's does.
    pub(crate) fn drag(&mut self, scroller: ElementId, by: f64) {
        let Some(room) = measure(&self.tree, scroller).map(|s| s.room) else {
            return;
        };
        let was = self
            .router
            .scrolling
            .over(scroller)
            .map_or(0.0, |o| o.pulled);
        let pulled = was + by;
        // First what is past the end comes back, and then the rest scrolls.
        let rest = if was == 0.0 {
            by
        } else if pulled * was > 0.0 {
            0.0
        } else {
            pulled
        };
        let left = rest - self.scroll(scroller, rest);
        let pulled = if rest == 0.0 && was != 0.0 {
            pulled
        } else {
            left
        };
        let feel = self.router.scrolling.feel();
        let past = feel.band(pulled, room);
        let stretch = if room > 0.0 {
            feel.stretched(pulled / room)
        } else {
            0.0
        };
        let gives = feel.pulls() || stretch != 0.0;
        self.set_over(Over {
            scroller,
            pulled: if gives { pulled } else { 0.0 },
            past,
            stretch,
        });
    }

    fn set_over(&mut self, over: Over) {
        let scrolling = &mut self.router.scrolling;
        let was = scrolling.over(over.scroller).map(|o| (o.past, o.stretch));
        scrolling.over.retain(|o| o.scroller != over.scroller);
        if over.pulled != 0.0 || over.past != 0.0 || over.stretch != 0.0 {
            scrolling.over.push(over);
        }
        if was.unwrap_or_default() != (over.past, over.stretch) {
            self.tree.mark(over.scroller, Change::PAINT);
        }
    }

    /// A finger lets go at so many points a second.
    pub(crate) fn let_go(&mut self, scroller: ElementId, speed: f64, now: Duration) {
        let feel = self.router.scrolling.feel();
        let over = self.router.scrolling.over(scroller).copied();
        let over = over.filter(|o| o.past != 0.0 || o.stretch != 0.0);
        let what = if let Some(over) = over {
            let last = over.pulled > 0.0;
            let (past, speed) = if feel.pulls() {
                (over.past.abs(), if last { speed } else { -speed })
            } else {
                // Android lets a stretch go without the finger's speed.
                (over.stretch.abs(), 0.0)
            };
            Rebound::new(feel, past, speed).map(|back| What::Back(back, last))
        } else {
            self.end_over(scroller);
            Glide::new(feel, speed, false).map(|glide| What::Glide(glide, 0.0))
        };
        if let Some(what) = what {
            self.set_moving(scroller, now, what);
        }
    }

    fn set_moving(&mut self, scroller: ElementId, start: Duration, what: What) {
        self.stop(scroller);
        self.router.scrolling.moving.push(Moving {
            scroller,
            start,
            what,
        });
    }

    /// What meets its end at so many points a second.
    pub(crate) fn hit(&mut self, scroller: ElementId, speed: f64, at: Duration) {
        let room = measure(&self.tree, scroller).map_or(0.0, |s| s.room);
        let feel = self.router.scrolling.feel();
        match Rebound::into(feel, speed.abs(), room) {
            Some(back) => self.set_moving(scroller, at, What::Back(back, speed > 0.0)),
            None => {
                self.stop(scroller);
            }
        }
    }

    /// Stops what scrolls by itself, where it is. Returns whether it did.
    pub(crate) fn stop(&mut self, scroller: ElementId) -> bool {
        let moving = &mut self.router.scrolling.moving;
        let before = moving.len();
        moving.retain(|m| m.scroller != scroller);
        moving.len() != before
    }

    fn end_over(&mut self, scroller: ElementId) {
        self.set_over(Over {
            scroller,
            pulled: 0.0,
            past: 0.0,
            stretch: 0.0,
        });
    }

    /// Moves what scrolls by itself to where it is now.
    pub(crate) fn scroll_on(&mut self, now: Duration) {
        for moving in self.router.scrolling.moving.clone() {
            let Moving {
                scroller,
                start,
                what,
            } = moving;
            if axis(&self.tree, scroller).is_none() {
                self.stop(scroller);
                continue;
            }
            let time = now.saturating_sub(start);
            match what {
                What::Glide(glide, done) => self.glide_on(moving, glide, done, time),
                What::Back(back, last) => {
                    let seen = if self.feel().pulls() {
                        SEEN
                    } else {
                        SEEN_OF_A_STRETCH
                    };
                    let past = back.at(time);
                    if back.is_over(time, seen) {
                        self.stop(scroller);
                        self.end_over(scroller);
                    } else if past < 0.0 && self.feel().pulls() {
                        // Thrown back over its end, it goes on inward.
                        let speed = back
                            .crosses()
                            .map(|(at, speed)| (start.saturating_add(at), speed));
                        self.stop(scroller);
                        self.end_over(scroller);
                        if let Some((at, speed)) = speed {
                            let inward = if last { -speed } else { speed };
                            self.let_go(scroller, inward, at);
                            self.scroll_on_one(scroller, now);
                        }
                    } else {
                        self.show_past(scroller, if last { past } else { -past });
                    }
                }
            }
        }
    }

    fn scroll_on_one(&mut self, scroller: ElementId, now: Duration) {
        let moving = self.router.scrolling.moving.iter();
        let found = moving.copied().find(|m| m.scroller == scroller);
        if let Some((moving, What::Glide(glide, done))) = found.map(|m| (m, m.what)) {
            let time = now.saturating_sub(moving.start);
            self.glide_on(moving, glide, done, time);
        }
    }

    fn glide_on(&mut self, moving: Moving, glide: Glide, done: f64, time: Duration) {
        const HAIR: f64 = 1.0 / 128.0; // lint-tokens: allow(rounding, not a size)
        let Moving {
            scroller, start, ..
        } = moving;
        let asked = glide.at(time) - done;
        let went = self.scroll(scroller, asked);
        if (asked - went).abs() > HAIR {
            // It met its end somewhere between two frames.
            let at = glide.when(done + went, time);
            self.hit(scroller, glide.speed(at), start.saturating_add(at));
            let hit = self.router.scrolling.moving.iter();
            let hit = hit.copied().find(|m| m.scroller == scroller);
            if let Some(What::Back(back, last)) = hit.map(|m| m.what) {
                let past = back.at(time.saturating_sub(at));
                self.show_past(scroller, if last { past } else { -past });
            }
        } else if glide.is_over(time) {
            self.stop(scroller);
        } else {
            let all = &mut self.router.scrolling.moving;
            if let Some(m) = all.iter_mut().find(|m| m.scroller == scroller) {
                m.what = What::Glide(glide, done + asked);
            }
        }
    }

    fn show_past(&mut self, scroller: ElementId, past: f64) {
        let feel = self.router.scrolling.feel();
        let room = measure(&self.tree, scroller).map_or(0.0, |s| s.room);
        let over = if feel.pulls() {
            Over {
                scroller,
                pulled: feel.pulled(past, room),
                past,
                stretch: 0.0,
            }
        } else {
            Over {
                scroller,
                pulled: past * room,
                past: 0.0,
                stretch: past,
            }
        };
        self.set_over(over);
    }

    /// The nearest thing around `from` that scrolls this way, and has more
    /// than can be seen.
    pub(crate) fn scroller_of(&self, from: ElementId, way: Axis) -> Option<ElementId> {
        let mut at = Some(from);
        while let Some(id) = at {
            if axis(&self.tree, id) == Some(way) && has_more(&self.tree, id) {
                return Some(id);
            }
            at = self.tree.get(id).and_then(crate::tree::Element::parent);
        }
        None
    }

    /// Forgets what is gone.
    pub(crate) fn settle_scrolling(&mut self) {
        let tree = &self.tree;
        let scrolling = &mut self.router.scrolling;
        scrolling.moving.retain(|m| tree.get(m.scroller).is_some());
        scrolling.over.retain(|o| tree.get(o.scroller).is_some());
    }
}
