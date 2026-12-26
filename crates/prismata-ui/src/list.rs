//! Long lists, of which only the rows in view are there (design 05 §4.4).
//!
//! [`list`] is told how many rows it has and how to describe one. It asks for
//! those in view and half a screen to either side, so a million rows cost what
//! thirty do.
//!
//! Where a list is scrolled to is a row and how far into it, and never a
//! distance from the top. What is in view then stays where it is while rows
//! above it turn out taller than was thought, arrive or leave.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use crate::space::Space;
use crate::tree::{ElementId, Kind};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};

/// Rows are measured in blocks of this many, so that a sum over a million of
/// them is a sum over a few thousand.
const BLOCK: usize = 256;

/// The most rows there are at once, whatever their height and the window's.
const MOST: usize = 1000;

/// What a list says of itself.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rows {
    /// How many rows it has, in view or not.
    pub count: usize,
    /// The room between two.
    pub gap: Space,
    /// How tall a row is thought to be until one was measured, in points.
    pub about: f64,
}

#[derive(Debug, Clone, Default)]
struct Block {
    sum: f64,
    known: usize,
    heights: Vec<Option<f64>>,
}

/// The heights of the rows that were measured.
#[derive(Debug, Clone, Default)]
struct Heights {
    blocks: BTreeMap<usize, Block>,
    sum: f64,
    known: usize,
}

impl Heights {
    fn get(&self, row: usize) -> Option<f64> {
        let block = self.blocks.get(&(row / BLOCK))?;
        block.heights.get(row % BLOCK).copied().flatten()
    }

    fn set(&mut self, row: usize, height: f64) {
        let block = self.blocks.entry(row / BLOCK).or_insert_with(|| Block {
            heights: vec![None; BLOCK],
            ..Block::default()
        });
        let Some(place) = block.heights.get_mut(row % BLOCK) else {
            return;
        };
        let was = place.replace(height);
        let more = height - was.unwrap_or_default();
        block.sum += more;
        self.sum += more;
        if was.is_none() {
            block.known = block.known.saturating_add(1);
            self.known = self.known.saturating_add(1);
        }
    }

    /// The sum of the measured heights before `row`, and how many they are.
    fn before(&self, row: usize) -> (f64, usize) {
        let whole = self.blocks.range(..row / BLOCK);
        let (sum, known) = whole.fold((0.0, 0_usize), |(sum, known), (_, block)| {
            (sum + block.sum, known.saturating_add(block.known))
        });
        let part = self.blocks.get(&(row / BLOCK));
        let part = part.map_or(&[][..], |b| &b.heights);
        let part = part.iter().take(row % BLOCK).flatten();
        part.fold((sum, known), |(sum, known), height| {
            (sum + height, known.saturating_add(1))
        })
    }
}

/// Where a list is scrolled to: what it hangs on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct At {
    /// A row in view, or near it.
    pub(crate) row: usize,
    /// How far its top is above the top of what is in view, in points.
    pub(crate) into: f64,
}

/// What is kept with a list's element.
#[derive(Debug, Clone, Default)]
pub(crate) struct ListState {
    /// The row each child is.
    pub(crate) rows: Vec<usize>,
    heights: Heights,
    /// The width the heights were measured at.
    width: f64,
    pub(crate) gap: f64,
    pub(crate) at: At,
    /// A row that stays though it is out of view, as one that has the focus.
    pub(crate) kept: Option<usize>,
    /// A row to bring into view once its height is known.
    pub(crate) reveal: Option<usize>,
    /// How tall rows were on average, before it was forgotten how tall each is.
    typical: f64,
}

fn number(rows: usize) -> f64 {
    u32::try_from(rows).unwrap_or(u32::MAX).into()
}

impl ListState {
    /// How tall a row that was not measured is thought to be.
    fn about(&self, rows: Rows) -> f64 {
        if self.heights.known > 0 {
            self.heights.sum / number(self.heights.known)
        } else if self.typical > 0.0 {
            self.typical
        } else {
            rows.about.max(1.0)
        }
    }

    fn forget(&mut self) {
        if self.heights.known > 0 {
            self.typical = self.heights.sum / number(self.heights.known);
        }
        self.heights = Heights::default();
    }

    /// The rows are not where they were. `moves` says where each that was there
    /// was, and is. The first of them that was in view stays where it is.
    pub(crate) fn moved(&mut self, rows: Rows, moves: &[(usize, usize)], kept: Option<usize>) {
        let seen =
            |(was, _): &&(usize, usize)| self.stands(rows, *was) + self.height(rows, *was) > 0.0;
        let top = moves.iter().find(seen);
        if let Some((was, now)) = top.or(moves.last()) {
            let into = self.scrolled(rows) - self.top(rows, *was);
            self.at = At { row: *now, into };
        }
        // Those near what is in view are measured again before it is placed.
        self.forget();
        self.kept = kept;
        self.reveal = None;
        self.rows.clear();
    }

    /// Where a row stands, from the top of what is in view.
    pub(crate) fn stands(&self, rows: Rows, row: usize) -> f64 {
        self.top(rows, row) - self.scrolled(rows)
    }

    /// Brings a row into view that was asked for, and what is in view back
    /// where it is past either end. `room` is how much can be seen.
    pub(crate) fn settle(&mut self, rows: Rows, room: f64) {
        if let Some(row) = self.reveal
            && self.heights.get(row).is_some()
        {
            self.reveal = None;
            self.bring(rows, row, room);
        }
        let down = self.scrolled(rows);
        let most = (self.whole(rows) - room).max(0.0);
        if down < 0.0 || down > most {
            self.scroll_to(rows, down, room);
        }
    }

    /// Scrolls as little as puts all of a row in view.
    fn bring(&mut self, rows: Rows, row: usize, room: f64) {
        let (stands, height) = (self.stands(rows, row), self.height(rows, row));
        if stands < 0.0 || height > room {
            self.at = At { row, into: 0.0 };
        } else if stands + height > room {
            self.at = At {
                row,
                into: height - room,
            };
        }
    }

    /// Asks for a row to be brought into view.
    pub(crate) fn show(&mut self, rows: Rows, row: usize, room: f64) {
        let row = row.min(rows.count.saturating_sub(1));
        self.bring(rows, row, room);
        self.reveal = Some(row);
    }

    fn height(&self, rows: Rows, row: usize) -> f64 {
        self.heights.get(row).unwrap_or_else(|| self.about(rows))
    }

    /// How far down the top of a row is.
    pub(crate) fn top(&self, rows: Rows, row: usize) -> f64 {
        let (sum, known) = self.heights.before(row);
        sum + number(row.saturating_sub(known)) * self.about(rows) + number(row) * self.gap
    }

    /// How tall all of it is.
    pub(crate) fn whole(&self, rows: Rows) -> f64 {
        if rows.count == 0 {
            0.0
        } else {
            self.top(rows, rows.count) - self.gap
        }
    }

    /// The row that a distance from the top is in, or in the gap below.
    fn row_at(&self, rows: Rows, down: f64) -> usize {
        let last = rows.count.saturating_sub(1);
        let (mut from, mut to) = (0, last);
        while from < to {
            // The upper of the two in the middle, so that it always narrows.
            let middle = to.saturating_sub(to.saturating_sub(from) / 2);
            if self.top(rows, middle) <= down {
                from = middle;
            } else {
                to = middle.saturating_sub(1);
            }
        }
        from
    }

    /// How far it is scrolled, in points from the top as far as is known.
    pub(crate) fn scrolled(&self, rows: Rows) -> f64 {
        self.top(rows, self.at.row) + self.at.into
    }

    /// Scrolls to `down` from the top, or as far as it goes. `room` is how
    /// much of it can be seen.
    pub(crate) fn scroll_to(&mut self, rows: Rows, down: f64, room: f64) {
        let most = (self.whole(rows) - room).max(0.0);
        let last = rows.count.checked_sub(1);
        if down >= most && last.is_some_and(|l| self.heights.get(l).is_none()) {
            // Where the end is, is only known once the last rows are.
            self.reveal = last;
        }
        let down = down.clamp(0.0, most);
        // It hangs on a row that is in view before and after, so that others
        // may turn out as tall as they like. After a leap there is none.
        let hangs = self.rows.iter().copied().find(|row| {
            let Some(height) = self.heights.get(*row) else {
                return false;
            };
            let from = self.top(rows, *row) - down;
            from < room && from + height > 0.0
        });
        let row = hangs.unwrap_or_else(|| self.row_at(rows, down));
        self.at = At {
            row,
            into: down - self.top(rows, row),
        };
    }

    /// Notes a row's height, at the width it was measured at.
    pub(crate) fn measured(&mut self, row: usize, height: f64) {
        self.heights.set(row, height);
    }

    /// Notes the width. Heights that were measured at another are forgotten.
    #[allow(clippy::float_cmp, reason = "another width is any other")]
    pub(crate) fn set_width(&mut self, width: f64) {
        if self.width != width {
            self.width = width;
            self.forget();
        }
    }

    /// The rows between two distances from the top.
    fn between(&self, rows: Rows, from: f64, to: f64) -> Range<usize> {
        if rows.count == 0 {
            return 0..0;
        }
        let first = self.row_at(rows, from.max(0.0));
        let last = self.row_at(rows, to.max(0.0));
        let end = last.saturating_add(1).min(first.saturating_add(MOST));
        first..end.min(rows.count)
    }

    /// The rows there should be, where others are needed than there are.
    pub(crate) fn wanted(&self, rows: Rows, room: f64) -> Option<Range<usize>> {
        const HALF: f64 = 0.5;
        if room <= 0.0 {
            return None;
        }
        let top = self.scrolled(rows);
        let around = |screens: f64| {
            let more = room * screens;
            self.between(rows, top - more, top + room + more)
        };
        let seen = around(0.0);
        let there = |row: &usize| self.rows.binary_search(row).is_ok();
        let missing = !seen.clone().all(|row| there(&row));
        // Those that are far away go when others come, or when they are many.
        let far = around(2.0);
        let spare = self
            .rows
            .iter()
            .filter(|row| !far.contains(row) && self.kept != Some(**row));
        let kept = self.kept.filter(|k| *k < rows.count);
        let lost = kept.is_some_and(|k| !there(&k));
        if !missing && !lost && spare.count() == 0 {
            return None;
        }
        let range = around(HALF);
        let range = if range.len() < MOST { range } else { seen };
        // Where that is what there is, asking again would not end.
        let outside = kept.filter(|k| !range.contains(k));
        let same = self.rows.len() == range.len().saturating_add(outside.iter().len())
            && range.clone().chain(outside).all(|row| there(&row));
        (!same).then_some(range)
    }
}

// -------------------------------------------------------------------- view

/// A list that describes its rows as they are needed.
pub struct List<R, K> {
    rows: Rows,
    describe: R,
    key: K,
}

impl<R, K> core::fmt::Debug for List<R, K> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("List")
            .field("rows", &self.rows)
            .finish_non_exhaustive()
    }
}

/// A list of `count` rows. `describe` makes the view of one, and `about` is how
/// tall a row usually is, in points of core's sizing.
///
/// It takes the height that is left where it stands, and scrolls inside it.
pub fn list<S: 'static, V: View<S>, R: Fn(&S, usize) -> V + 'static>(
    count: usize,
    about: f64,
    describe: R,
) -> List<R, impl Fn(&S, usize) -> u64 + 'static> {
    let rows = Rows {
        count,
        gap: Space::None,
        about: if about.is_finite() { about } else { 0.0 },
    };
    List {
        rows,
        describe,
        key: |_: &S, row: usize| u64::try_from(row).unwrap_or(u64::MAX),
    }
}

impl<R, K> List<R, K> {
    /// What tells one row from another. With it, a row keeps its elements and
    /// its place in view when others arrive or leave before it.
    #[must_use]
    pub fn key<S: 'static, N: Fn(&S, usize) -> u64 + 'static>(self, key: N) -> List<R, N> {
        List {
            rows: self.rows,
            describe: self.describe,
            key,
        }
    }

    /// The room between two rows. Never less than core's floors.
    #[must_use]
    pub fn gap(mut self, gap: Space) -> Self {
        self.rows.gap = gap;
        self
    }
}

/// A row that is there.
#[derive(Debug)]
struct Row<V, M> {
    key: u64,
    view: V,
    memo: M,
    element: ElementId,
}

/// What [`List`] keeps.
#[derive(Debug)]
pub struct ListMemo<V, M> {
    /// In the order they stand in.
    rows: BTreeMap<usize, Row<V, M>>,
}

/// How far from where it was a row is looked for, when rows came or went.
const NEAR: usize = 2000;

impl<R, K> List<R, K> {
    /// The row that has `key` now and was at `was`, of a list that had
    /// `before` rows.
    fn find<S>(&self, state: &S, key: u64, was: usize, before: usize) -> Option<usize>
    where
        K: Fn(&S, usize) -> u64,
    {
        let count = self.rows.count;
        let here = |row: usize| row < count && (self.key)(state, row) == key;
        // Most often all that changed is before it, or nothing is.
        let moved = was.saturating_add(count).checked_sub(before);
        if let Some(row) = moved.into_iter().chain([was]).find(|row| here(*row)) {
            return Some(row);
        }
        (1..NEAR).find_map(|by| {
            let near = [was.checked_sub(by), was.checked_add(by)];
            near.into_iter().flatten().find(|row| here(*row))
        })
    }
}

impl<S, V, R, K> View<S> for List<R, K>
where
    S: 'static,
    V: View<S>,
    R: Fn(&S, usize) -> V + 'static,
    K: Fn(&S, usize) -> u64 + 'static,
{
    type Memo = ListMemo<V, V::Memo>;

    fn build(&self, _: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        // Which rows are in view is known once it has a height, and laying out
        // asks again then.
        let element = cx.insert(Kind::Rows(self.rows), Vec::new());
        let rows = BTreeMap::new();
        (element, ListMemo { rows })
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        let described = cx.described();
        if self.rows != prev.rows {
            cx.set_rows(element, self.rows);
        }
        if described {
            self.follow(prev.rows.count, state, memo, cx, element);
        }
        let there = memo.rows.keys().copied().collect::<Vec<_>>();
        let wanted = cx.wanted_rows(element);
        if !described && wanted.is_none() {
            for row in memo.rows.values_mut() {
                let Row {
                    key,
                    view,
                    memo,
                    element,
                } = row;
                *element = cx.inside(ViewId(*key), |cx| {
                    view.rebuild(view, state, memo, cx, *element)
                });
            }
            let elements = memo.rows.values().map(|r| r.element).collect();
            cx.set_row_elements(element, there, elements);
            return element;
        }
        let kept = cx.kept_row(element).filter(|k| *k < self.rows.count);
        let wanted: Vec<usize> = match wanted {
            Some(range) => {
                let outside = kept.filter(|k| !range.contains(k));
                let mut all: Vec<_> = range.chain(outside).collect();
                all.sort_unstable();
                all
            }
            None => there.into_iter().filter(|r| *r < self.rows.count).collect(),
        };
        // Two rows with one key each have elements of their own.
        let mut old: HashMap<u64, Vec<Row<V, V::Memo>>> = HashMap::new();
        for row in std::mem::take(&mut memo.rows).into_values() {
            old.entry(row.key).or_default().push(row);
        }
        let mut rows = BTreeMap::new();
        for at in wanted {
            let key = (self.key)(state, at);
            let row = cx.inside(ViewId(key), |cx| {
                match old.get_mut(&key).and_then(Vec::pop) {
                    Some(mut row) if described => {
                        let view = (self.describe)(state, at);
                        row.element =
                            view.rebuild(&row.view, state, &mut row.memo, cx, row.element);
                        row.view = view;
                        row
                    }
                    Some(mut row) => {
                        row.element =
                            row.view
                                .rebuild(&row.view, state, &mut row.memo, cx, row.element);
                        row
                    }
                    None => {
                        let view = (self.describe)(state, at);
                        let (element, memo) = cx.describing(|cx| view.build(state, cx));
                        Row {
                            key,
                            view,
                            memo,
                            element,
                        }
                    }
                }
            });
            rows.insert(at, row);
        }
        for mut row in old.into_values().flatten() {
            row.view.teardown(&mut row.memo, cx, row.element);
        }
        let elements = rows.values().map(|r| r.element).collect();
        cx.set_row_elements(element, rows.keys().copied().collect(), elements);
        memo.rows = rows;
        element
    }

    fn teardown(&self, memo: &mut Self::Memo, cx: &mut BuildCx<'_>, element: ElementId) {
        for row in memo.rows.values_mut() {
            row.view.teardown(&mut row.memo, cx, row.element);
        }
        cx.remove(element);
    }

    fn event(
        &self,
        memo: &mut Self::Memo,
        path: &[ViewId],
        event: ViewEvent,
        state: &mut S,
    ) -> EventOutcome {
        let [ViewId(key), rest @ ..] = path else {
            return EventOutcome::Ignored;
        };
        match memo.rows.values_mut().find(|r| r.key == *key) {
            Some(row) => row.view.event(&mut row.memo, rest, event, state),
            None => EventOutcome::Ignored,
        }
    }
}

impl<R, K> List<R, K> {
    /// Keeps what is in view where it is, though rows came or went: finds each
    /// row that is there again.
    fn follow<S, V, M>(
        &self,
        before: usize,
        state: &S,
        memo: &ListMemo<V, M>,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) where
        K: Fn(&S, usize) -> u64,
    {
        let find = |was: usize, key: u64| self.find(state, key, was, before);
        let there = memo.rows.iter();
        let moves: Vec<_> = there
            .filter_map(|(was, row)| Some((*was, find(*was, row.key)?)))
            .collect();
        let still = moves.len() == memo.rows.len() && moves.iter().all(|(was, now)| was == now);
        if self.rows.count != before || !still {
            let kept = cx.kept_row(element);
            let kept = kept.and_then(|k| moves.iter().find(|(was, _)| *was == k));
            cx.moved_rows(element, &moves, kept.map(|(_, now)| *now));
        }
    }
}
