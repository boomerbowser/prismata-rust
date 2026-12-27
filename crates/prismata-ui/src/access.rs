//! What a person who does not see the screen is told of it (design 08).
//!
//! A component says what it is with [`says`], and nothing else: its words, its
//! state and what can be done with it are read off the screen itself. So what is
//! heard is what is there, and neither can fall behind the other.
//!
//! [`Root::read`] gives what a system's adapter has to be told, and
//! [`Root::act`] does what comes back. [`unheard`] finds what a person would
//! miss.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use prismata_a11y::accesskit::{
    Action, ActionData, ActionRequest, Affine, Node, NodeId, Rect, Role, ScrollUnit, TextDirection,
    TextPosition, TextSelection, TreeUpdate,
};
use prismata_a11y::announce::joined;
use prismata_a11y::{
    Announcement, Checked, Holds, Is, Occasion, Reader, Says, Screen, Source, Takes, Told, Value,
};

use crate::field::Shared;
use crate::focus;
use crate::layer::Layer;
use crate::root::{Root, Scrolled};
use crate::route::steps;
use crate::scroll::{Axis, axis};
use crate::tree::{Element, ElementId, Kind, Tree};
use crate::view::{BuildCx, EventOutcome, View, ViewEvent, ViewId};
use prismata_text::typing::Change;
use prismata_text::{Editor, Stretch};

// ------------------------------------------------------------------- views

/// How something goes up or down, without a drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Adjust {
    /// A step more.
    More,
    /// A step less.
    Less,
    /// To this very number.
    To(f64),
}

/// What [`Spoken`], [`OnAct`] and [`OnAdjust`] keep.
#[derive(Debug)]
pub struct SaysMemo<M> {
    view: M,
    /// What the views inside say of the element.
    inside: Option<Box<Says>>,
}

/// What an element says, with what the view around it says.
fn both(inside: Option<&Says>, outer: Says) -> Says {
    inside.cloned().unwrap_or_default().and(outer)
}

fn build_says<S: 'static, V: View<S>>(
    view: &V,
    says: Says,
    state: &S,
    cx: &mut BuildCx<'_>,
) -> (ElementId, SaysMemo<V::Memo>) {
    let (element, view) = view.build(state, cx);
    let inside = cx.swap_says(element, None);
    cx.set_says(element, both(inside.as_deref(), says));
    (element, SaysMemo { view, inside })
}

fn rebuild_says<S: 'static, V: View<S>>(
    (view, prev): (&V, &V),
    says: Says,
    state: &S,
    memo: &mut SaysMemo<V::Memo>,
    cx: &mut BuildCx<'_>,
    element: ElementId,
) -> ElementId {
    // The views inside compare with what they said themselves, and not with what
    // this one made of it.
    let said = cx.swap_says(element, memo.inside.take());
    let now = view.rebuild(prev, state, &mut memo.view, cx, element);
    memo.inside = cx.swap_says(now, said.filter(|_| now == element));
    cx.set_says(now, both(memo.inside.as_deref(), says));
    now
}

/// A view that says what it is.
#[derive(Debug, Clone)]
pub struct Spoken<V> {
    view: V,
    says: Says,
}

/// Says what `view` is to a person who does not see it.
///
/// What is written on it is its name already, and what can be done with it is
/// known from the views that hear it.
pub fn says<V>(view: V, is: Is) -> Spoken<V> {
    Spoken {
        view,
        says: Says {
            is: Some(is),
            ..Says::default()
        },
    }
}

/// It is nothing to a person who does not see it, and neither is what it holds:
/// a picture that only decorates.
pub fn unspoken<V>(view: V) -> Spoken<V> {
    Spoken {
        view,
        says: Says {
            hidden: true,
            ..Says::default()
        },
    }
}

impl<V> Spoken<V> {
    /// What it is called, where that is not what is written on it: an icon's
    /// button has nothing written on it, and a field has its label beside it.
    #[must_use]
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.says.name = Some(name.into());
        self
    }

    /// More about it: what it is for, or what is wrong with it.
    #[must_use]
    pub fn detail(mut self, detail: Option<impl Into<String>>) -> Self {
        self.says.detail = detail.map(Into::into);
        self
    }

    /// What it is set to.
    #[must_use]
    pub fn value(mut self, value: Value) -> Self {
        self.says.value = Some(value);
        self
    }

    /// Whether it is the one that is chosen, or one of those.
    #[must_use]
    pub fn selected(mut self, selected: bool) -> Self {
        self.says.selected = Some(selected);
        self
    }

    /// Whether it is on.
    #[must_use]
    pub fn checked(mut self, checked: impl Into<Checked>) -> Self {
        self.says.checked = Some(checked.into());
        self
    }

    /// Whether what it opens is open.
    #[must_use]
    pub fn expanded(mut self, expanded: bool) -> Self {
        self.says.expanded = Some(expanded);
        self
    }

    /// What it shows while it is empty.
    #[must_use]
    pub fn example(mut self, example: impl Into<String>) -> Self {
        self.says.example = Some(example.into());
        self
    }

    /// It is at work.
    #[must_use]
    pub fn busy(mut self, busy: bool) -> Self {
        self.says.busy = busy;
        self
    }

    /// It has to be filled in, or chosen.
    #[must_use]
    pub fn required(mut self, required: bool) -> Self {
        self.says.required = required;
        self
    }

    /// It can be read and not changed.
    #[must_use]
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.says.read_only = read_only;
        self
    }

    /// This is wrong with it. It is said with it, after its name.
    #[must_use]
    pub fn wrong(mut self, wrong: Option<impl Into<String>>) -> Self {
        if let Some(wrong) = wrong {
            self.says.invalid = true;
            self.says.detail = Some(wrong.into());
        }
        self
    }

    /// More than one of what it holds may be chosen.
    #[must_use]
    pub fn many(mut self, many: bool) -> Self {
        self.says.many = many;
        self
    }

    /// How many of its own kind it is inside.
    #[must_use]
    pub fn depth(mut self, depth: usize) -> Self {
        self.says.depth = Some(depth);
        self
    }
}

impl<S: 'static, V: View<S>> View<S> for Spoken<V> {
    type Memo = SaysMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        build_says(&self.view, self.says.clone(), state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        rebuild_says(
            (&self.view, &prev.view),
            self.says.clone(),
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

/// A view with something to be done with it, by name.
#[derive(Debug, Clone)]
pub struct OnAct<V, F> {
    view: V,
    name: String,
    act: F,
}

/// Names something that can be done with `view` besides pressing it. Whatever a
/// swipe, a drag to another place or a double press does is one of these too, or
/// a person who cannot do that could not have it done.
pub fn on_act<S: 'static, V: View<S>, F: Fn(&mut S) + 'static>(
    view: V,
    name: impl Into<String>,
    act: F,
) -> OnAct<V, F> {
    OnAct {
        view,
        name: name.into(),
        act,
    }
}

impl<V, F> OnAct<V, F> {
    fn says(&self) -> Says {
        Says {
            acts: vec![self.name.clone()],
            ..Says::default()
        }
    }
}

impl<S: 'static, V: View<S>, F: Fn(&mut S) + 'static> View<S> for OnAct<V, F> {
    type Memo = SaysMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        build_says(&self.view, self.says(), state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        rebuild_says(
            (&self.view, &prev.view),
            self.says(),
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
            // Those inside come first, and this is the next.
            (EventOutcome::Ignored, ViewEvent::Act(at))
                if at == memo.inside.as_ref().map_or(0, |s| s.acts.len()) =>
            {
                (self.act)(state);
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
    }
}

/// A view that goes up and down by steps.
#[derive(Debug, Clone)]
pub struct OnAdjust<V, F> {
    view: V,
    adjust: F,
}

/// Calls `adjust` when assistive technology takes `view` a step up or down, or to
/// a number.
pub fn on_adjust<S: 'static, V: View<S>, F: Fn(&mut S, Adjust) + 'static>(
    view: V,
    adjust: F,
) -> OnAdjust<V, F> {
    OnAdjust { view, adjust }
}

fn adjusts() -> Says {
    Says {
        adjusts: true,
        ..Says::default()
    }
}

impl<S: 'static, V: View<S>, F: Fn(&mut S, Adjust) + 'static> View<S> for OnAdjust<V, F> {
    type Memo = SaysMemo<V::Memo>;

    fn build(&self, state: &S, cx: &mut BuildCx<'_>) -> (ElementId, Self::Memo) {
        build_says(&self.view, adjusts(), state, cx)
    }

    fn rebuild(
        &self,
        prev: &Self,
        state: &S,
        memo: &mut Self::Memo,
        cx: &mut BuildCx<'_>,
        element: ElementId,
    ) -> ElementId {
        rebuild_says(
            (&self.view, &prev.view),
            adjusts(),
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
            (EventOutcome::Ignored, ViewEvent::Adjust(how)) => {
                (self.adjust)(state, how);
                EventOutcome::Handled
            }
            (outcome, _) => outcome,
        }
    }
}

// ------------------------------------------------------------- the tree told

/// The window's own node. No element has this name: it would be the last of
/// four thousand million, in the last of as many generations.
pub const WINDOW: NodeId = NodeId(u64::MAX);

/// An element's node.
#[must_use]
pub fn node_of(element: ElementId) -> NodeId {
    NodeId(element.to_bits())
}

/// The bit that no element's name has, unless as many of its place were used as
/// a machine makes in years.
const RUN: u64 = 1 << 63;

/// The name of one stretch of a field's words. It has the field's place in it,
/// some of its generation, and which stretch it is.
fn run_of(field: ElementId, at: usize) -> NodeId {
    const WHICH: u32 = 44;
    let at = u64::try_from(at).unwrap_or(u64::MAX) & 0x7_FFFF;
    NodeId(RUN | (at << WHICH) | (field.to_bits() & ((1 << WHICH) - 1)))
}

/// A place in what a field shows, as assistive technology has it: a stretch, and
/// a letter in it.
fn position(id: ElementId, all: &[Stretch], line: usize, at: usize) -> TextPosition {
    let on = all.iter().enumerate().filter(|(_, s)| s.line == line);
    // The last that begins before it, or the first of its line.
    let found = on
        .clone()
        .rfind(|(_, s)| s.start <= at)
        .or(on.clone().next());
    let (which, letter) = found.map_or((0, 0), |(which, stretch)| {
        let mut end = stretch.start;
        let before = stretch.lengths.iter().take_while(|long| {
            end = end.saturating_add(usize::from(**long));
            end <= at
        });
        (which, before.count())
    });
    TextPosition {
        node: run_of(id, which),
        character_index: letter,
    }
}

/// The same, back: where in what is shown, in bytes. Nothing where it is not of
/// this field, or no longer.
pub(crate) fn place_in(id: ElementId, editor: &Editor, position: TextPosition) -> Option<usize> {
    let all = editor.stretches();
    let named = |(at, _): &(usize, &Stretch)| run_of(id, *at) == position.node;
    let (_, stretch) = all.iter().enumerate().find(named)?;
    let before = stretch.lengths.iter().take(position.character_index);
    Some(before.fold(stretch.start, |at, long| {
        at.saturating_add(usize::from(*long))
    }))
}

fn element_of(node: NodeId) -> ElementId {
    ElementId::from_bits(node.0)
}

/// What an element is to who does not see it. Nothing where it only holds
/// others in place.
fn kind(tree: &Tree, id: ElementId) -> Option<Is> {
    let element = tree.get(id)?;
    if let Some(is) = element.says().and_then(|s| s.is) {
        return Some(is);
    }
    if let Some(stop) = element.stop() {
        return Some(if stop.text {
            Is::Field(Takes::Words)
        } else if stop.presses {
            Is::Button
        } else {
            Is::Group
        });
    }
    match element.kind() {
        Kind::Text(words, _) if words.trim().is_empty() => None,
        Kind::Text(..) => Some(Is::Text),
        Kind::Rows(_) => Some(Is::List),
        _ if element.says().is_some() || modal(tree, id) => Some(if modal(tree, id) {
            Is::Dialog
        } else {
            Is::Group
        }),
        _ => None,
    }
}

fn modal(tree: &Tree, id: ElementId) -> bool {
    let is = |l: &Layer| l.element() == Some(id) && l.float().modal;
    tree.layers().iter().any(is)
}

fn hidden(element: &Element) -> bool {
    element.says().is_some_and(|s| s.hidden)
}

/// Whether anything can be done with something that an element holds.
fn holds_stops(tree: &Tree, id: ElementId) -> bool {
    let children = tree.get(id).map_or(&[][..], Element::children);
    children.iter().any(|child| {
        tree.get(*child).is_some_and(|e| {
            !hidden(e) && (focus::stop(tree, *child).is_some() || holds_stops(tree, *child))
        })
    })
}

/// The words that are seen on an element, in the order they are read. What can
/// be used by itself, inside it, has its own.
fn shown(tree: &Tree, id: ElementId, words: &mut Vec<String>) {
    let Some(element) = tree.get(id) else {
        return;
    };
    if let Kind::Text(text, _) = element.kind() {
        words.push(text.clone());
    }
    for child in element.children() {
        let Some(inside) = tree.get(*child).filter(|e| !hidden(e)) else {
            continue;
        };
        if inside.stop().is_some() {
            continue;
        }
        match inside.says().and_then(|s| s.name.clone()) {
            Some(name) => words.push(name),
            None => shown(tree, *child, words),
        }
    }
}

fn written(tree: &Tree, id: ElementId) -> String {
    let mut words = Vec::new();
    shown(tree, id, &mut words);
    joined(words)
}

/// What an element is called.
fn name(tree: &Tree, id: ElementId, is: Is) -> Option<String> {
    let element = tree.get(id)?;
    let said = element.says().and_then(|s| s.name.clone());
    // What holds things reads them one by one, but nothing would read words that
    // are the thing itself.
    let is_words = matches!(element.kind(), Kind::Text(..)) && is.holds() == Holds::Things;
    said.or_else(|| (is_words || is.holds() == Holds::Name).then(|| written(tree, id)))
        .filter(|name| !name.trim().is_empty())
}

/// Goes through the screen once.
struct Telling<'a> {
    tree: &'a Tree,
    scrolled: &'a dyn Fn(ElementId) -> Option<Scrolled>,
    nodes: HashMap<NodeId, Node>,
    /// What each is.
    kinds: HashMap<NodeId, Is>,
}

/// Where something stands in the window.
type Corner = (f64, f64);

impl Telling<'_> {
    /// Tells of an element and what it holds. `holder` is where the nearest node
    /// around it stands and `at` where its parent does, both in the window.
    /// `row` is which row of a list it is. Returns the nodes for that nearest one
    /// to hold.
    fn visit(
        &mut self,
        id: ElementId,
        holder: Corner,
        at: Corner,
        row: Option<usize>,
    ) -> Vec<NodeId> {
        let tree = self.tree;
        let Some(element) = tree.get(id).filter(|e| !hidden(e)) else {
            return Vec::new();
        };
        let frame = element.frame();
        let here = (at.0 + frame.x, at.1 + frame.y);
        let mut is = kind(tree, id);
        // A row that says nothing else is a row.
        let plain = element.says().is_none_or(|s| s.is.is_none()) && element.stop().is_none();
        if row.is_some() && plain {
            is = Some(Is::Row);
        }
        let scrolls = axis(tree, id).filter(|_| crate::scroll::has_more(tree, id));
        if is.is_none() && scrolls.is_none() {
            return self.inside(id, holder, here);
        }
        let Some(is) = is else {
            let mut node = Node::new(Role::ScrollView);
            self.can(id, &Says::default(), &mut node);
            return vec![self.hold(id, node, holder, here)];
        };
        let mut node = Node::new(is.node());
        self.describe(id, is, &mut node);
        if let Some(row) = row {
            node.set_position_in_set(row);
        }
        self.kinds.insert(node_of(id), is);
        let presses = element.stop().is_some_and(|s| s.presses);
        match is.holds() {
            Holds::Things => vec![self.hold(id, node, holder, here)],
            // Something wrong in a row, or the way to undo what a message says,
            // is read by itself. Then so are the words beside it.
            _ if !presses && is.holds() == Holds::Name && holds_stops(tree, id) => {
                if !matches!(is, Is::Status | Is::Alert) {
                    node.clear_label();
                }
                vec![self.hold(id, node, holder, here)]
            }
            _ => {
                self.write(id, &mut node);
                self.put(id, node, holder, here);
                // An iPhone reaches nothing in what can be pressed. So what can
                // be used by itself comes after it, and not in it.
                let mut all = vec![node_of(id)];
                all.extend(self.stops(id, holder, here));
                all
            }
        }
    }

    /// A node with what it holds.
    fn hold(&mut self, id: ElementId, mut node: Node, holder: Corner, here: Corner) -> NodeId {
        let children = self.inside(id, here, here);
        let is = self.kinds.get(&node_of(id)).copied();
        self.count(id, is, &children, &mut node);
        node.set_children(children);
        self.put(id, node, holder, here)
    }

    fn put(&mut self, id: ElementId, mut node: Node, holder: Corner, here: Corner) -> NodeId {
        let frame = self.tree.get(id).map_or_default(Element::frame);
        // Where it stands is told as its place in what holds it, so that what
        // scrolls is told by itself and not with everything in it.
        let by = (here.0 - holder.0, here.1 - holder.1);
        if by != (0.0, 0.0) {
            node.set_transform(Affine::translate(by));
        }
        node.set_bounds(Rect::new(0.0, 0.0, frame.width, frame.height));
        self.language(id, &mut node);
        if let Some(way) = axis(self.tree, id) {
            node.set_clips_children();
            self.scrolling(id, way, &mut node);
        }
        let name = node_of(id);
        self.nodes.insert(name, node);
        name
    }

    /// The words of a field, line by line, and what is selected of them.
    fn write(&mut self, id: ElementId, node: &mut Node) {
        let Some(kept) = self.tree.field(id) else {
            return;
        };
        let stretches = kept.editor.stretches();
        let names = |at: usize| {
            let same = |other: usize| {
                let line = |at: usize| stretches.get(at).map(|s| s.line);
                (line(other) == line(at)).then(|| run_of(id, other))
            };
            let before = at.checked_sub(1).and_then(same);
            (before, same(at.saturating_add(1)))
        };
        let mut children = Vec::new();
        for (at, stretch) in stretches.iter().enumerate() {
            let mut run = Node::new(Role::TextRun);
            run.set_value(stretch.words.clone());
            run.set_character_lengths(stretch.lengths.clone());
            run.set_character_positions(stretch.places.clone());
            run.set_character_widths(stretch.widths.clone());
            run.set_word_starts(stretch.begins.clone());
            run.set_text_direction(if stretch.from_right {
                TextDirection::RightToLeft
            } else {
                TextDirection::LeftToRight
            });
            let p = stretch.place;
            let left = p.x - kept.back;
            run.set_bounds(Rect::new(left, p.y, left + p.width, p.y + p.height));
            let (before, after) = names(at);
            if let Some(before) = before {
                run.set_previous_on_line(before);
            }
            if let Some(after) = after {
                run.set_next_on_line(after);
            }
            let name = run_of(id, at);
            children.push(name);
            self.nodes.insert(name, run);
        }
        node.set_children(children);
        let [anchor, focus] = kept
            .editor
            .ends_shown()
            .map(|(line, at)| position(id, &stretches, line, at));
        node.set_text_selection(TextSelection { anchor, focus });
        node.add_action(Action::SetTextSelection);
        if !kept.is_read_only() {
            node.add_action(Action::ReplaceSelectedText);
            node.add_action(Action::SetValue);
        }
    }

    /// The window says what the whole is in, and a part what is another.
    fn language(&self, id: ElementId, node: &mut Node) {
        let own = self.tree.theme(id).language_name();
        let above = self.tree.get(id).and_then(Element::parent);
        let around = match above {
            Some(around) => self.tree.theme(around).language_name(),
            None => self.tree.language(),
        };
        if let Some(own) = own.filter(|own| around != Some(own)) {
            node.set_language(own);
        }
    }

    fn inside(&mut self, id: ElementId, holder: Corner, here: Corner) -> Vec<NodeId> {
        let Some(element) = self.tree.get(id) else {
            return Vec::new();
        };
        let rows = self.tree.list(id).map(|(_, list)| &list.rows);
        let mut all = Vec::new();
        for (at, child) in element.children().iter().enumerate() {
            let row = rows.and_then(|rows| rows.get(at)).copied();
            all.extend(self.visit(*child, holder, here, row));
        }
        all
    }

    /// What can be used by itself, in something that is read as one.
    fn stops(&mut self, id: ElementId, holder: Corner, here: Corner) -> Vec<NodeId> {
        let tree = self.tree;
        let mut all = Vec::new();
        for child in tree.get(id).map_or(&[][..], Element::children) {
            let Some(element) = tree.get(*child).filter(|e| !hidden(e)) else {
                continue;
            };
            if element.stop().is_some() {
                all.extend(self.visit(*child, holder, here, None));
            } else {
                let frame = element.frame();
                let there = (here.0 + frame.x, here.1 + frame.y);
                all.extend(self.stops(*child, holder, there));
            }
        }
        all
    }

    /// How many there are, and which is which.
    fn count(&mut self, id: ElementId, is: Option<Is>, children: &[NodeId], node: &mut Node) {
        if let Some((rows, _)) = self.tree.list(id) {
            node.set_size_of_set(rows.count);
            return;
        }
        let Some(is) = is else {
            return;
        };
        let mut count = 0_usize;
        for child in children {
            let of = self.kinds.get(child).and_then(|k| k.is_one_of());
            if of.is_some_and(|of| of.contains(&is))
                && let Some(node) = self.nodes.get_mut(child)
            {
                node.set_position_in_set(count);
                count = count.saturating_add(1);
            }
        }
        if count > 0 {
            node.set_size_of_set(count);
        }
    }

    fn describe(&self, id: ElementId, is: Is, node: &mut Node) {
        let tree = self.tree;
        let Some(element) = tree.get(id) else {
            return;
        };
        let silent = Says::default();
        let says = element.says().unwrap_or(&silent);
        if let Some(name) = name(tree, id, is) {
            // Text is its words, and everything else is called by them.
            if is == Is::Text {
                node.set_value(name);
            } else {
                node.set_label(name);
            }
        }
        says.tell(is, node);
        if is != Is::Field(Takes::Password) {
            let typed = tree.field(id).is_some();
            let words = match &says.value {
                // They are told line by line.
                _ if typed => None,
                Some(Value::Words(words)) => Some(words.clone()),
                Some(Value::Number { words, .. }) => words.clone(),
                None => (is.holds() == Holds::Value).then(|| written(tree, id)),
            };
            if let Some(words) = words.filter(|w| !w.is_empty()) {
                node.set_value(words);
            }
        }
        if is == Is::Dialog || is == Is::Warning {
            node.set_modal();
        }
        let floats = tree.layers().iter().filter(|l| l.trigger() == Some(id));
        for layer in floats.filter_map(Layer::element) {
            if kind(tree, layer).is_some() && tree.reachable(id) {
                node.push_controlled(node_of(layer));
            }
        }
        self.can(id, says, node);
    }

    /// What can be done with it.
    fn can(&self, id: ElementId, says: &Says, node: &mut Node) {
        let Some(element) = self.tree.get(id) else {
            return;
        };
        node.add_action(Action::ScrollIntoView);
        let stop = focus::stop(self.tree, id);
        if stop.is_some_and(|s| s.disabled) {
            node.set_disabled();
            return;
        }
        if stop.is_some() {
            node.add_action(Action::Focus);
        }
        if stop.is_some_and(|s| s.presses) {
            node.add_action(Action::Click);
            match says.expanded {
                Some(true) => node.add_action(Action::Collapse),
                Some(false) => node.add_action(Action::Expand),
                None => {}
            }
        }
        if element.wants().menu {
            node.add_action(Action::ShowContextMenu);
        }
        if says.adjusts && !says.read_only {
            node.add_action(Action::Increment);
            node.add_action(Action::Decrement);
            node.add_action(Action::SetValue);
        }
        if !says.acts.is_empty() {
            node.add_action(Action::CustomAction);
            // No adapter passes these on. The bridge finds the adapter's own
            // object by this name, and gives them to it.
            node.set_author_id(node_of(id).0.to_string());
        }
    }

    fn scrolling(&self, id: ElementId, way: Axis, node: &mut Node) {
        let Some(now) = (self.scrolled)(id) else {
            return;
        };
        let most = (now.whole - now.room).max(0.0);
        let (down, more) = (now.down.clamp(0.0, most), now.down < most);
        let turned = self.tree.theme(id).reads_right_to_left();
        match way {
            Axis::Down => {
                node.set_scroll_y(down);
                node.set_scroll_y_min(0.0);
                node.set_scroll_y_max(most);
            }
            Axis::Across => {
                node.set_scroll_x(down);
                node.set_scroll_x_min(0.0);
                node.set_scroll_x_max(most);
            }
        }
        let (back, on) = match way {
            Axis::Down => (Action::ScrollUp, Action::ScrollDown),
            Axis::Across if turned => (Action::ScrollRight, Action::ScrollLeft),
            Axis::Across => (Action::ScrollLeft, Action::ScrollRight),
        };
        if down > 0.0 {
            node.add_action(back);
        }
        if more {
            node.add_action(on);
        }
    }
}

/// How many announcements wait at once. Where nobody listens they are not kept
/// for ever.
const WAITING: usize = 8;

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// Everything there is on the screen for who does not see it, in pixels:
    /// `scale` is how many there are to a point. A host asks after it was laid
    /// out, and only while assistive technology is there.
    pub fn screen(&self, scale: f64) -> Screen {
        let tree = self.tree();
        let scrolled = |id| self.scrolled(id);
        let mut telling = Telling {
            tree,
            scrolled: &scrolled,
            nodes: HashMap::new(),
            kinds: HashMap::new(),
        };
        // Nothing beneath something modal is there at all: the adapters would
        // let a person walk out of it (S-01, S-02).
        let from = tree.layers().iter().rposition(|l| l.float().modal);
        let mut children = Vec::new();
        let screen = self.element().filter(|_| from.is_none());
        let floating = tree.layers().iter().skip(from.unwrap_or_default());
        let floating = floating.filter_map(Layer::element);
        for id in screen.into_iter().chain(floating) {
            let corner = (0.0, 0.0);
            children.extend(telling.visit(id, corner, corner, None));
        }
        let mut window = Node::new(Role::Window);
        window.set_children(children);
        window.set_transform(Affine::scale(scale));
        if let Some(viewport) = self.viewport() {
            let height = viewport.height.unwrap_or_default();
            window.set_bounds(Rect::new(0.0, 0.0, viewport.width, height));
        }
        if let Some(language) = self.theme().language_name() {
            window.set_language(language);
        }
        telling.nodes.insert(WINDOW, window);
        let mut focus = self.focus();
        while let Some(at) = focus.filter(|at| !telling.nodes.contains_key(&node_of(*at))) {
            focus = tree.get(at).and_then(Element::parent);
        }
        Screen {
            nodes: telling.nodes,
            window: WINDOW,
            focus: focus.map_or(WINDOW, node_of),
        }
    }

    /// What has to be told that `reader` was not told before. A host does this
    /// once a frame, after the screen was laid out, while assistive technology
    /// is there; `scale` is how many pixels there are to a point.
    pub fn read(&mut self, reader: &mut Reader, scale: f64) -> Told {
        let screen = self.screen(scale);
        // One that was there before is not opened again by what changes in it.
        let asks = [Role::Dialog, Role::AlertDialog];
        let opened =
            |(id, node): &(&NodeId, &Node)| asks.contains(&node.role()) && !reader.knows(**id);
        let opened = screen.nodes.iter().filter(opened);
        let said = opened.map(|(_, node)| {
            let words = [node.label(), node.description()];
            joined(words.into_iter().flatten().map(str::to_owned))
        });
        let mut say: Vec<_> = said
            .filter(|words| !words.is_empty())
            .map(|words| Announcement {
                words,
                occasion: Occasion::Opened,
            })
            .collect();
        say.append(&mut self.asked);
        let update = reader.tell(screen);
        Told { update, say }
    }

    /// Says something aloud to who does not see the screen. Only what changed,
    /// and what they could not find out (design 08 §7): that a list has other
    /// things in it now, or that something they wait for is done.
    pub fn announce(&mut self, words: impl Into<String>, urgent: bool) {
        if self.asked.len() >= WAITING {
            self.asked.remove(0);
        }
        let occasion = if urgent {
            Occasion::Urgent
        } else {
            Occasion::Asked
        };
        self.asked.push(Announcement {
            words: words.into(),
            occasion,
        });
    }

    /// Does what assistive technology asks. `Ignored` where that is no longer
    /// there, or cannot be done.
    pub fn act(&mut self, request: &ActionRequest) -> EventOutcome {
        let id = element_of(request.target_node);
        let there = self.tree().get(id).is_some() && self.tree().reachable(id);
        if !there {
            return EventOutcome::Ignored;
        }
        let can = !self.is_disabled(id);
        let outcome = match (request.action, &request.data) {
            (Action::Focus, _) => done(self.set_focus(id)),
            (Action::Blur, _) => {
                self.blur();
                EventOutcome::Handled
            }
            (Action::ScrollIntoView, _) => {
                self.bring_into_view(id);
                EventOutcome::Handled
            }
            (
                Action::ScrollUp | Action::ScrollDown | Action::ScrollLeft | Action::ScrollRight,
                _,
            ) => self.scroll_as_asked(id, request),
            _ if !can => EventOutcome::Handled,
            (Action::Click, _) => self.send(id, ViewEvent::Press),
            (Action::Expand | Action::Collapse, _) => {
                let says = self.tree().get(id).and_then(Element::says);
                let open = says.and_then(|s| s.expanded);
                if open == Some(request.action == Action::Collapse) {
                    self.send(id, ViewEvent::Press)
                } else {
                    EventOutcome::Handled
                }
            }
            (Action::Increment, _) => self.send(id, ViewEvent::Adjust(Adjust::More)),
            (Action::Decrement, _) => self.send(id, ViewEvent::Adjust(Adjust::Less)),
            (Action::SetValue, Some(ActionData::NumericValue(to))) if to.is_finite() => {
                self.send(id, ViewEvent::Adjust(Adjust::To(*to)))
            }
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(to))) => {
                done(self.select_as_told(id, to))
            }
            (Action::ReplaceSelectedText, Some(ActionData::Value(words))) => {
                let (words, over) = (words.to_string(), None);
                done(self.change_in(id, Change::Insert { words, over }))
            }
            (Action::SetValue, Some(ActionData::Value(words))) => {
                let (words, over) = (words.to_string(), Some(0..usize::MAX));
                done(self.change_in(id, Change::Insert { words, over }))
            }
            (Action::CustomAction, Some(ActionData::CustomAction(which))) => {
                match usize::try_from(*which) {
                    Ok(which) => self.send(id, ViewEvent::Act(which)),
                    Err(_) => EventOutcome::Ignored,
                }
            }
            (Action::ShowContextMenu, _) => {
                let f = self.tree().in_window(id);
                self.ask_menu(id, (f.x + f.width / 2.0, f.y + f.height / 2.0))
            }
            _ => EventOutcome::Ignored,
        };
        self.show_states();
        outcome
    }

    fn scroll_as_asked(&mut self, id: ElementId, request: &ActionRequest) -> EventOutcome {
        let Some((now, way)) = self.scrolled(id).zip(axis(self.tree(), id)) else {
            return EventOutcome::Ignored;
        };
        let turned = self.tree().theme(id).reads_right_to_left();
        let forward = match (request.action, way) {
            (Action::ScrollDown, Axis::Down) => true,
            (Action::ScrollUp, Axis::Down) => false,
            (Action::ScrollRight, Axis::Across) => !turned,
            (Action::ScrollLeft, Axis::Across) => turned,
            _ => return EventOutcome::Ignored,
        };
        let (line, page) = steps(now.room);
        let by = match request.data {
            Some(ActionData::ScrollUnit(ScrollUnit::Item)) => line,
            _ => page,
        };
        self.stop(id);
        done(self.scroll(id, if forward { by } else { -by }) != 0.0)
    }
}

fn done(yes: bool) -> EventOutcome {
    if yes {
        EventOutcome::Handled
    } else {
        EventOutcome::Ignored
    }
}

/// A [`Shared`] root as a bridge to assistive technology holds it.
#[derive(Debug)]
pub struct Listened<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> {
    root: Shared<S, V, F>,
    reader: RefCell<Reader>,
    /// What was said to who asked for all of it, and not yet aloud.
    waiting: RefCell<Vec<Announcement>>,
    scale: Cell<f64>,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Listened<S, V, F> {
    /// A root, as a bridge reads it.
    #[must_use]
    pub fn new(root: &Shared<S, V, F>) -> Self {
        Self {
            root: root.clone(),
            reader: RefCell::new(Reader::new()),
            waiting: RefCell::default(),
            scale: Cell::new(1.0),
        }
    }

    fn told(&self) -> Option<Told> {
        let mut root = self.root.0.try_borrow_mut().ok()?;
        let mut reader = self.reader.try_borrow_mut().ok()?;
        Some(root.read(&mut reader, self.scale.get()))
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Source for Listened<S, V, F> {
    fn whole(&self) -> Option<TreeUpdate> {
        self.reader.try_borrow_mut().ok()?.forget();
        let told = self.told()?;
        self.waiting.borrow_mut().extend(told.say);
        told.update
    }

    fn changes(&self) -> Told {
        let mut told = self.told().unwrap_or_default();
        let mut say = self.waiting.take();
        say.append(&mut told.say);
        Told { say, ..told }
    }

    fn act(&self, request: &ActionRequest) {
        if let Ok(mut root) = self.root.0.try_borrow_mut() {
            let _ = root.act(request);
        }
    }

    fn set_scale(&self, scale: f64) {
        self.scale.set(scale);
    }

    fn node(&self, node: NodeId) -> Option<Node> {
        self.reader.try_borrow().ok()?.node(node).cloned()
    }

    fn focus(&self) -> Option<NodeId> {
        self.reader.try_borrow().ok()?.focus()
    }

    fn named(&self) -> Vec<NodeId> {
        let reader = self.reader.try_borrow();
        reader.map_or_default(|reader| reader.named())
    }
}

// ------------------------------------------------------------------ the check

/// What is wrong with what a person hears.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Fault {
    /// It has no name, and is only what it is: "button".
    NoName,
    /// What is written on it is not in its name, so a person who says what they
    /// see is not understood.
    NotAsShown,
    /// It can be dragged, pressed twice or pinched, and nothing it says can be
    /// done does the same.
    GestureOnly,
    /// Something is wrong with it, and what is not said.
    WrongUnsaid,
    /// Its number is not between the least and the most it can be.
    OutOfRange,
    /// It is hidden from who does not see it, and can be used.
    Hidden,
}

/// Something a person would miss.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unheard {
    /// What.
    pub element: ElementId,
    /// Why.
    pub fault: Fault,
}

/// Words without what does not matter to who says them.
fn spoken(words: &str) -> String {
    let letters = words
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' });
    let plain: String = letters.collect::<String>().to_lowercase();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether everything that is written on something is in its name, one after the
/// other.
fn as_shown(tree: &Tree, id: ElementId, name: &str) -> bool {
    let mut words = Vec::new();
    shown(tree, id, &mut words);
    let name = format!(" {} ", spoken(name));
    let mut rest = name.as_str();
    let mut words = words.iter().map(|w| spoken(w)).filter(|w| !w.is_empty());
    words.all(|words| {
        // What comes after them, with the space that ends them.
        let from = rest.find(&format!(" {words} "));
        let end = from.map(|at| at.saturating_add(words.len()).saturating_add(1));
        let after = end.and_then(|end| rest.get(end..));
        rest = after.unwrap_or_default();
        after.is_some()
    })
}

/// What a person who does not see the screen would miss on it (design 09 §6:
/// `verify-a11y`). It looks at everything that is there now, beneath something
/// modal too.
#[must_use]
pub fn unheard(tree: &Tree, root: ElementId) -> Vec<Unheard> {
    let floating = tree.layers().iter().filter_map(Layer::element);
    let mut waiting: Vec<_> = std::iter::once(root)
        .chain(floating)
        .map(|id| (id, false))
        .collect();
    waiting.reverse();
    let mut found = Vec::new();
    while let Some((id, covered)) = waiting.pop() {
        let Some(element) = tree.get(id) else {
            continue;
        };
        let covered = covered || hidden(element);
        waiting.extend(
            element
                .children()
                .iter()
                .rev()
                .map(|child| (*child, covered)),
        );
        let mut fault = |fault| found.push(Unheard { element: id, fault });
        if covered {
            if element.stop().is_some_and(|s| !s.disabled) {
                fault(Fault::Hidden);
            }
            continue;
        }
        let silent = Says::default();
        let says = element.says().unwrap_or(&silent);
        let wants = element.wants();
        // The way back from the edge is Back, and what floats goes away with it.
        let floats = |l: &Layer| l.element() == Some(id) && l.float().dismissible;
        let goes = wants.edge.is_some() || tree.layers().iter().any(floats);
        let drags = (wants.across || wants.down) && !goes;
        if (drags || wants.double || wants.pinch) && says.acts.is_empty() && !says.adjusts {
            fault(Fault::GestureOnly);
        }
        let Some(is) = kind(tree, id) else {
            continue;
        };
        let name = name(tree, id, is);
        if name.is_none() && (is.needs_name() || element.stop().is_some()) {
            fault(Fault::NoName);
        }
        if let Some(name) = name
            && is.holds() == Holds::Name
            && !as_shown(tree, id, &name)
        {
            fault(Fault::NotAsShown);
        }
        if says.invalid && says.detail.is_none() {
            fault(Fault::WrongUnsaid);
        }
        if let Some(Value::Number {
            now: Some(now),
            least,
            most,
            ..
        }) = &says.value
            && !(least..=most).contains(&now)
        {
            fault(Fault::OutOfRange);
        }
    }
    found
}
