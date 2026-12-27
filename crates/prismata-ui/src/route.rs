//! Where each input goes (design 04 §3): what is under a finger, what has the
//! focus, and what a key does where no view wants it for itself.

use std::time::Duration;

use prismata_core::generated::flat::component;
use prismata_text::Unit;
use prismata_text::typing::Change as Typed;

use crate::act::Grip;
use crate::field::change_of;
use crate::focus::{self, Spot, Stop, Toward, Walk, Way};
use crate::gesture::Fingers;
use crate::input::{Button, InputEvent, Key, KeyEvent, Modality, Modifiers, Phase, PointerEvent};
use crate::layer::{Layer, LayerId, Why};
use crate::root::Root;
use crate::scroll::{Axis, Scrolling};
use crate::tree::{Change, Element, ElementId, Kind, Tree};
use crate::view::{EventOutcome, View, ViewEvent, ViewId};

/// What a person is doing with an element, for what draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a state of its own, and any may be together"
)]
pub struct Interaction {
    /// A pointer is over it, and nothing is pressed elsewhere.
    pub hovered: bool,
    /// It is held down, and letting go would press it.
    pub pressed: bool,
    /// Keys go to it.
    pub focused: bool,
    /// It shows the focus ring: it has the focus, and the last input was not a
    /// finger, a pointer or a pen.
    pub ring: bool,
    /// A remote has hold of it, and the arrows are its own.
    pub gripped: bool,
}

/// What holds something down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    Pointer(u64),
    Key(Key),
}

#[derive(Debug, Clone, Copy)]
struct Pressing {
    by: By,
    target: ElementId,
    since: Duration,
    /// It would be pressed if it were let go now.
    over: bool,
}

/// Something that floats, and what had the focus before it did.
#[derive(Debug)]
struct Opener {
    layer: LayerId,
    /// The view that opened it.
    owner: Vec<ViewId>,
    before: Option<Spot>,
    trigger: Option<Spot>,
    /// The focus has come into it.
    entered: bool,
    /// It took the focus, even where nothing in it could have it.
    took: bool,
}

/// A row that is to have the focus, once it is there.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    part: ElementId,
    list: ElementId,
    row: usize,
    /// Where to look on, when nothing in the row can have it.
    onward: bool,
    chooses: bool,
}

/// What the person is doing with a screen.
#[derive(Debug, Default)]
pub(crate) struct Router {
    /// The latest moment that was told.
    pub(crate) now: Duration,
    /// Nothing until the first input: then the ring is drawn, as core has it.
    modality: Option<Modality>,
    focus: Option<Spot>,
    /// The lists that keep a row for it.
    keeping: Vec<ElementId>,
    openers: Vec<Opener>,
    pressing: Vec<Pressing>,
    /// Where something that hovers is.
    pointer: Option<(f64, f64)>,
    hovered: Option<ElementId>,
    wanted: Option<Wanted>,
    /// What a remote has hold of. It has the focus, too.
    gripped: Option<ElementId>,
    /// The arrow that steps it, and since when that is down.
    steps: Option<(Key, Duration)>,
    pub(crate) scrolling: Scrolling,
    pub(crate) fingers: Fingers,
    /// The last presses in a field, one soon after the other: when and where the
    /// last was, in which, and how many there were.
    clicks: Option<(Duration, (f64, f64), ElementId, u32)>,
    /// The pointer that selects in a field as it goes, and which.
    selecting: Option<(u64, ElementId)>,
    /// What the system says the key means that is going down now.
    means: Option<Typed>,
    /// What is to be brought into view, once it has been laid out.
    bring: Option<ElementId>,
    /// What was last told to whatever draws.
    shown: Vec<(ElementId, Interaction)>,
}

/// The topmost element at a point of the window. Nothing beneath something
/// that floats there, or beneath something modal.
fn at_point(tree: &Tree, root: ElementId, x: f64, y: f64) -> Option<ElementId> {
    for layer in tree.layers().iter().rev() {
        let found = layer.element.and_then(|e| deepest(tree, e, x, y));
        if found.is_some() || layer.float.modal {
            return found;
        }
    }
    deepest(tree, root, x, y)
}

/// The deepest element at a point given in what holds `id`.
fn deepest(tree: &Tree, id: ElementId, x: f64, y: f64) -> Option<ElementId> {
    let element = tree.get(id)?;
    let frame = element.frame();
    let (x, y) = (x - frame.x, y - frame.y);
    let inside = (0.0..frame.width).contains(&x) && (0.0..frame.height).contains(&y);
    // Only what scrolls has more in it than can be seen.
    if !inside && matches!(element.kind(), Kind::Rows(_) | Kind::Scroll(_)) {
        return None;
    }
    let children = element.children().iter().rev();
    let found = children.into_iter().find_map(|c| deepest(tree, *c, x, y));
    found.or(inside.then_some(id))
}

/// The nearest to `id`, from it outward, that `wants`.
fn outward(tree: &Tree, id: ElementId, wants: impl Fn(ElementId) -> bool) -> Option<ElementId> {
    let mut at = Some(id);
    while let Some(id) = at {
        if wants(id) {
            return Some(id);
        }
        at = tree.get(id).and_then(Element::parent);
    }
    None
}

/// How far a key scrolls: by a line, which is as much as the least there is to
/// touch, and by a page, which leaves what was under the fade in view.
pub(crate) fn steps(room: f64) -> (f64, f64) {
    let line = component::action::MIN_TARGET;
    (line, (room - component::scroll_area::FADE_DEPTH).max(line))
}

fn presses(tree: &Tree, id: ElementId) -> bool {
    focus::stop(tree, id).is_some_and(|s| s.presses)
}

impl Router {
    fn at(&self) -> Option<ElementId> {
        self.focus.as_ref().map(|f| f.element)
    }

    fn rings(&self) -> bool {
        self.modality.is_none_or(Modality::rings)
    }

    fn interaction(&self, id: ElementId) -> Interaction {
        let focused = self.at() == Some(id);
        let elsewhere = self.pressing.iter().any(|p| p.target != id);
        Interaction {
            hovered: self.hovered == Some(id) && !elsewhere,
            pressed: self.pressing.iter().any(|p| p.target == id && p.over),
            focused,
            ring: focused && self.rings(),
            gripped: self.gripped == Some(id),
        }
    }
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// How the last input came. Nothing before the first.
    pub fn modality(&self) -> Option<Modality> {
        self.router.modality
    }

    /// Whether a remote has hold of something, and its arrows are that's.
    pub fn holds(&self) -> bool {
        self.router.gripped.is_some()
    }

    /// What has the focus.
    pub fn focus(&self) -> Option<ElementId> {
        self.router.at()
    }

    /// What a person is doing with an element.
    pub fn interaction(&self, element: ElementId) -> Interaction {
        self.router.interaction(element)
    }

    /// Gives the focus to an element, as the application or assistive
    /// technology asks. It shows a ring only where the person was using keys
    /// (Meridian, c80r2). Returns whether it can have it.
    pub fn set_focus(&mut self, element: ElementId) -> bool {
        let can = focus::holds(&self.tree, element);
        if can {
            self.take(element, true);
            self.show_states();
        }
        can
    }

    /// Takes the focus from whatever has it.
    pub fn blur(&mut self) {
        self.drop_focus();
        self.show_states();
    }

    /// The focus comes in from what is around the library, at its first stop
    /// or, `back`, at its last. Returns whether there is one.
    pub fn enter(&mut self, back: bool) -> bool {
        let root = self.element();
        let Some(to) = root.and_then(|r| focus::tab(&self.tree, r, None, back)) else {
            return false;
        };
        self.take(to, true);
        self.show_states();
        true
    }

    /// Takes one input. `Ignored` says that it means nothing here and may mean
    /// something to what is around the library: a Tab past the last stop, a
    /// Back with nothing to close.
    ///
    /// `at` is when it happened, on the host's own clock, which only goes on:
    /// the one that [`advance`](Self::advance) is given.
    pub fn input(&mut self, event: &InputEvent, at: Duration) -> EventOutcome {
        self.advance(at);
        let outcome = match event {
            InputEvent::Pointer(event) => self.pointer(event),
            InputEvent::Key(event) => self.key(*event),
            InputEvent::Wheel(event) => {
                self.router.pointer = Some((event.x, event.y));
                let outcome = self.wheel(event);
                self.hover();
                outcome
            }
            InputEvent::Pinch(pinch) => self.pad_pinched(*pinch),
            InputEvent::Away => {
                self.finger_cancelled(None);
                self.router.pressing.clear();
                self.router.selecting = None;
                self.router.pointer = None;
                self.router.hovered = None;
                EventOutcome::Handled
            }
        };
        // Only now: what was pressed is still what it was when it was.
        self.see_facts();
        self.show_states();
        outcome
    }

    /// Takes a key that a system has given a meaning in a field, as a Mac does
    /// with a person's own key bindings. Whatever is around the field hears the
    /// key first, and then it means that.
    pub fn input_meaning(&mut self, event: KeyEvent, means: Typed, at: Duration) -> EventOutcome {
        self.router.means = Some(means);
        let outcome = self.input(&InputEvent::Key(event), at);
        self.router.means = None;
        outcome
    }

    /// It is `now` this late: what scrolls by itself is where it is by now, and
    /// what was held long enough asks for its menu. A host does this before
    /// every frame, and when [`wakes`](Self::wakes) says.
    pub fn advance(&mut self, now: Duration) {
        self.router.now = self.router.now.max(now);
        let now = self.router.now;
        self.scroll_on(now);
        self.fingers_rest(now);
        for held in self.router.pressing.clone() {
            if self.holds_key(&held).is_some_and(|at| at <= now) {
                self.release(held.by);
                let f = self.tree.in_window(held.target);
                let middle = (f.x + f.width / 2.0, f.y + f.height / 2.0);
                let _ = self.ask_menu(held.target, middle);
            }
        }
        self.show_states();
    }

    /// When something is to happen that no input brings: a finger will have
    /// rested for long enough. At rest nothing is.
    pub fn wakes(&self) -> Option<Duration> {
        let held = self
            .router
            .pressing
            .iter()
            .filter_map(|p| self.holds_key(p));
        held.chain(self.finger_holds()).min()
    }

    /// When a remote's Select, held down, asks for a menu.
    fn holds_key(&self, held: &Pressing) -> Option<Duration> {
        let select = held.by == By::Key(Key::Select);
        let wants = |id| self.tree.get(id).is_some_and(|e| e.wants().menu);
        let menu = select && outward(&self.tree, held.target, wants).is_some();
        let long = self.feel().hand(true).hold;
        menu.then(|| held.since.saturating_add(long))
    }

    // ------------------------------------------------------------- pointers

    fn pointer(&mut self, event: &PointerEvent) -> EventOutcome {
        let PointerEvent { id, kind, x, y, .. } = *event;
        if kind.hovers() {
            let gone = matches!(event.phase, Phase::Leave);
            self.router.pointer = (!gone).then_some((x, y));
            self.hover();
        }
        let by = By::Pointer(id);
        match event.phase {
            Phase::Down(button) => self.pointer_down(event, button),
            Phase::Move if self.router.selecting.is_some_and(|(by, _)| by == id) => {
                if let Some((_, field)) = self.router.selecting {
                    self.drag_in(field, (x, y));
                }
                EventOutcome::Handled
            }
            Phase::Up(Button::Primary)
                if self.router.selecting.take_if(|(by, _)| *by == id).is_some() =>
            {
                self.release(by);
                self.finger_forgotten(id);
                EventOutcome::Handled
            }
            Phase::Move if self.finger_moved(event) => {
                self.release(by);
                EventOutcome::Handled
            }
            Phase::Move => {
                let mut pressing = std::mem::take(&mut self.router.pressing);
                for p in pressing.iter_mut().filter(|p| p.by == by) {
                    p.over = self.is_over(p.target, x, y);
                }
                let held = pressing.iter().any(|p| p.by == by);
                self.router.pressing = pressing;
                if held {
                    EventOutcome::Handled
                } else {
                    EventOutcome::Ignored
                }
            }
            Phase::Up(Button::Primary) if self.finger_up(event) => {
                self.release(by);
                EventOutcome::Handled
            }
            Phase::Up(Button::Primary) => {
                let over = |p: &Pressing| self.is_over(p.target, x, y);
                let pressed = self.router.pressing.iter().find(|p| p.by == by);
                let pressed = pressed.filter(|p| over(p)).copied();
                let held = self.release(by);
                if !kind.hovers()
                    && let Some(under) = self.under(x, y)
                    && (pressed.is_some() || !held)
                {
                    self.focus_under(under);
                }
                let outcome = match pressed {
                    Some(p) => self.send(p.target, ViewEvent::Press),
                    None if held => EventOutcome::Handled,
                    None => EventOutcome::Ignored,
                };
                self.tapped();
                outcome
            }
            Phase::Up(_) | Phase::Leave => EventOutcome::Ignored,
            Phase::Cancel => {
                self.router.selecting.take_if(|(by, _)| *by == id);
                self.release(by);
                self.finger_cancelled(Some(id));
                EventOutcome::Handled
            }
        }
    }

    fn pointer_down(&mut self, event: &PointerEvent, button: Button) -> EventOutcome {
        let PointerEvent { id, kind, x, y, .. } = *event;
        let by = By::Pointer(id);
        self.let_go_of_grip();
        self.router.modality = Some(kind.modality());
        self.router.wanted = None;
        self.hover();
        let menu = button == Button::Secondary;
        if button != Button::Primary && !menu {
            return EventOutcome::Ignored;
        }
        if self.press_outside(x, y) == EventOutcome::Handled {
            return EventOutcome::Handled;
        }
        let Some(under) = self.under(x, y) else {
            return EventOutcome::Ignored;
        };
        if kind.hovers() {
            self.focus_under(under);
        }
        let field = self.field_at(under);
        if menu {
            if let Some(field) = field {
                self.point_for_menu(field, (x, y));
            }
            return self.ask_menu(under, (x, y));
        }
        if let Some(field) = field.filter(|_| kind.hovers()) {
            let unit = self.clicked(field, (x, y), false);
            self.press_in(field, (x, y), unit, event.with.shift);
            self.router.selecting = Some((id, field));
            return EventOutcome::Handled;
        }
        if self.finger_down(event, under) {
            return EventOutcome::Handled;
        }
        match outward(&self.tree, under, |id| presses(&self.tree, id)) {
            Some(target) if self.enabled(target) => {
                self.router.pressing.push(Pressing {
                    by,
                    target,
                    since: self.router.now,
                    over: true,
                });
                EventOutcome::Handled
            }
            Some(_) => EventOutcome::Handled,
            None => EventOutcome::Ignored,
        }
    }

    /// The field that an element is, or is in, where it can be used.
    pub(crate) fn field_at(&self, under: ElementId) -> Option<ElementId> {
        let field = outward(&self.tree, under, |id| self.tree.field(id).is_some());
        field.filter(|id| self.enabled(*id))
    }

    /// Counts a press in a field, and says how much it selects.
    pub(crate) fn clicked(&mut self, field: ElementId, at: (f64, f64), finger: bool) -> Unit {
        let now = self.router.now;
        let hand = self.feel().hand(finger);
        let before = self.router.clicks.take().filter(|(when, was, what, _)| {
            let far = (at.0 - was.0).hypot(at.1 - was.1);
            *what == field && now.saturating_sub(*when) <= hand.double && far <= hand.near
        });
        // After the third comes the first again.
        let count = before.map_or(0, |(.., count)| count % 3).saturating_add(1);
        self.router.clicks = Some((now, at, field, count));
        match count {
            1 => Unit::Letter,
            2 => Unit::Word,
            _ => Unit::Paragraph,
        }
    }

    /// A menu is about what is selected, or about the word it is asked for on.
    fn point_for_menu(&mut self, field: ElementId, at: (f64, f64)) {
        let f = self.tree.in_window(field);
        let within = self.editor(field).is_some_and(|(editor, back)| {
            let (x, y) = (at.0 - f.x + back, at.1 - f.y);
            let on = |r: &prismata_text::Rect| {
                (r.x..r.x + r.width).contains(&x) && (r.y..r.y + r.height).contains(&y)
            };
            editor.highlights().iter().any(on)
        });
        if !within {
            self.press_in(field, at, Unit::Word, false);
        }
    }

    /// A finger rested in a field. It selects the word there, and more as it
    /// goes on.
    pub(crate) fn rested_in(&mut self, id: u64, field: ElementId, at: (f64, f64)) {
        self.take(field, false);
        self.press_in(field, at, Unit::Word, false);
        self.router.selecting = Some((id, field));
    }

    pub(crate) fn release_pointer(&mut self, id: u64) {
        self.release(By::Pointer(id));
    }

    pub(crate) fn under(&self, x: f64, y: f64) -> Option<ElementId> {
        at_point(&self.tree, self.element()?, x, y)
    }

    /// Whether a finger at a place would have this, and nothing in it.
    pub(crate) fn is_pressed_at(&self, element: ElementId, (x, y): (f64, f64)) -> bool {
        let under = self.under(x, y);
        let stop = under.and_then(|u| outward(&self.tree, u, |id| self.stop_of(id).is_some()));
        stop == Some(element)
    }

    /// Whether a point is on an element, or on something in it.
    fn is_over(&self, target: ElementId, x: f64, y: f64) -> bool {
        self.under(x, y).is_some_and(|u| self.tree.is_in(u, target))
    }

    fn enabled(&self, id: ElementId) -> bool {
        self.stop_of(id).is_some_and(|s| !s.disabled)
    }

    pub(crate) fn is_disabled(&self, id: ElementId) -> bool {
        self.stop_of(id).is_some_and(|s| s.disabled)
    }

    fn stop_of(&self, id: ElementId) -> Option<Stop> {
        focus::stop(&self.tree, id)
    }

    /// Lets go. Returns whether anything was held.
    fn release(&mut self, by: By) -> bool {
        let before = self.router.pressing.len();
        self.router.pressing.retain(|p| p.by != by);
        self.router.pressing.len() != before
    }

    /// What is under the pointer now, that something can be done with.
    fn hover(&mut self) {
        let under = self.router.pointer.and_then(|(x, y)| self.under(x, y));
        let under = under.and_then(|u| outward(&self.tree, u, |id| self.stop_of(id).is_some()));
        self.router.hovered = under.filter(|u| self.enabled(*u));
    }

    /// Moves the focus to what was pressed, or takes it away where nothing
    /// there can have it.
    fn focus_under(&mut self, under: ElementId) {
        match outward(&self.tree, under, |id| self.enabled(id)) {
            Some(to) => self.take(to, false),
            None => self.drop_focus(),
        }
    }

    // ----------------------------------------------------------------- keys

    fn key(&mut self, event: KeyEvent) -> EventOutcome {
        let by = By::Key(event.key);
        if !event.down {
            let pressing = self.router.pressing.iter().find(|p| p.by == by).copied();
            self.release(by);
            return match pressing {
                Some(p) if p.over && self.grips(p.target) => {
                    self.router.gripped = Some(p.target);
                    self.send(p.target, ViewEvent::Grip(Grip::Taken))
                }
                Some(p) if p.over => self.send(p.target, ViewEvent::Press),
                Some(_) => EventOutcome::Handled,
                None => EventOutcome::Ignored,
            };
        }
        let at = self.router.at();
        let in_text = at.and_then(|at| self.stop_of(at));
        let in_text = in_text.is_some_and(|s| s.text);
        if let Some(modality) = event.modality(in_text) {
            self.router.modality = Some(modality);
        }
        if let Some(gripped) = self.router.gripped {
            if event.remote {
                return self.grip_by(gripped, event);
            }
            self.let_go_of_grip();
        }
        // Escape while something is held lets go of it, and does no more.
        if matches!(event.key, Key::Escape | Key::Back) {
            let held = !self.router.pressing.is_empty();
            self.router.pressing.clear();
            if self.finger_cancelled(None) || held {
                return EventOutcome::Handled;
            }
        }
        if let Some(at) = at
            && self.send(at, ViewEvent::Key(event)) == EventOutcome::Handled
        {
            return EventOutcome::Handled;
        }
        if let Some(field) = self.typed_in().filter(|_| !event.remote) {
            let paragraphs = self
                .tree
                .field(field)
                .is_some_and(crate::field::Kept::paragraphs);
            let means = self.router.means.take();
            if let Some(change) = means.or_else(|| change_of(&event, self.feel(), paragraphs)) {
                // A shortcut that did nothing is still the field's.
                let _ = self.change_in(field, change);
                return EventOutcome::Handled;
            }
            if event.key == Key::Enter && event.with == Modifiers::NONE {
                let _ = self.change_in(field, Typed::Finish);
            }
        }
        if event.with.command() {
            return EventOutcome::Ignored;
        }
        match event.key {
            Key::Tab => self.tab(event.with.shift),
            Key::Escape | Key::Back => self.back(),
            Key::Enter if in_text && event.with == Modifiers::NONE => match at {
                Some(at) => self.send(at, ViewEvent::Submit),
                None => EventOutcome::Ignored,
            },
            _ if in_text && !event.remote => EventOutcome::Ignored,
            Key::Menu => self.menu_by_key(),
            Key::Function(10) if event.with.shift => self.menu_by_key(),
            // What has nothing to press is read a screen at a time.
            Key::SPACE if event.with.shift || !self.can_press() => self.scroll_by_key(event),
            Key::Enter | Key::SPACE | Key::Select if event.with == Modifiers::NONE => {
                self.press_by(event)
            }
            Key::PageUp | Key::PageDown => self.scroll_by_key(event),
            // What scrolls and holds nothing else is read before it is left.
            Key::Up | Key::Down | Key::Left | Key::Right
                if self.reads(at) && self.scroll_by_key(event) == EventOutcome::Handled =>
            {
                EventOutcome::Handled
            }
            Key::Up => self.arrow_or_scroll(Toward::Up, event),
            Key::Down => self.arrow_or_scroll(Toward::Down, event),
            Key::Left => self.arrow_or_scroll(Toward::Left, event),
            Key::Right => self.arrow_or_scroll(Toward::Right, event),
            Key::Home | Key::End => match self.end(event.key == Key::End) {
                EventOutcome::Ignored => self.scroll_by_key(event),
                EventOutcome::Handled => EventOutcome::Handled,
            },
            _ => EventOutcome::Ignored,
        }
    }

    fn grips(&self, id: ElementId) -> bool {
        self.stop_of(id).is_some_and(|s| s.grips && !s.disabled)
    }

    /// A remote's key, while it has hold of something: every one is that's.
    fn grip_by(&mut self, gripped: ElementId, event: KeyEvent) -> EventOutcome {
        let toward = match event.key {
            Key::Up => Toward::Up,
            Key::Down => Toward::Down,
            Key::Left => Toward::Left,
            Key::Right => Toward::Right,
            Key::Select | Key::Back | Key::Escape if !event.repeat => {
                self.router.gripped = None;
                self.router.steps = None;
                let end = if event.key == Key::Select {
                    Grip::LetGo
                } else {
                    Grip::Undone
                };
                let _ = self.send(gripped, ViewEvent::Grip(end));
                return EventOutcome::Handled;
            }
            // What is played or stopped is not in its way.
            Key::PlayPause | Key::Other => return EventOutcome::Ignored,
            _ => return EventOutcome::Handled,
        };
        let now = self.router.now;
        let since = match self.router.steps {
            Some((key, since)) if key == event.key && event.repeat => since,
            _ => now,
        };
        self.router.steps = Some((event.key, since));
        let held = now.saturating_sub(since);
        let _ = self.send(gripped, ViewEvent::Grip(Grip::Step { toward, held }));
        EventOutcome::Handled
    }

    /// Lets go of what a remote has hold of, because the person went on to
    /// something else.
    fn let_go_of_grip(&mut self) {
        self.router.steps = None;
        if let Some(gripped) = self.router.gripped.take() {
            let _ = self.send(gripped, ViewEvent::Grip(Grip::LetGo));
        }
    }

    fn can_press(&self) -> bool {
        let at = self.router.at();
        let target = at.and_then(|at| outward(&self.tree, at, |id| presses(&self.tree, id)));
        target.is_some()
    }

    fn menu_by_key(&mut self) -> EventOutcome {
        let Some(at) = self.router.at() else {
            return EventOutcome::Ignored;
        };
        let f = self.tree.in_window(at);
        self.ask_menu(at, (f.x + f.width / 2.0, f.y + f.height / 2.0))
    }

    /// Whether what has the focus only scrolls.
    fn reads(&self, at: Option<ElementId>) -> bool {
        let element = at.and_then(|at| self.tree.get(at));
        element.is_some_and(|e| e.stop().is_none())
    }

    fn arrow_or_scroll(&mut self, way: Toward, event: KeyEvent) -> EventOutcome {
        match self.arrow(way, event.remote) {
            // On a television the focus scrolls, and nothing else does.
            EventOutcome::Ignored if !event.remote => self.scroll_by_key(event),
            outcome => outcome,
        }
    }

    /// Scrolls what the focus is in, or what is under the pointer, or the first
    /// thing on the screen that scrolls. `Ignored` where it is at its end.
    fn scroll_by_key(&mut self, event: KeyEvent) -> EventOutcome {
        let way = match event.key {
            Key::Left | Key::Right => Axis::Across,
            _ => Axis::Down,
        };
        let pointed = || self.router.pointer.and_then(|(x, y)| self.under(x, y));
        let from = self.router.at().or_else(pointed);
        let scroller = from.and_then(|from| self.scroller_of(from, way));
        let Some(scroller) = scroller.or_else(|| self.first_scroller(way)) else {
            return EventOutcome::Ignored;
        };
        let Some(now) = self.scrolled(scroller) else {
            return EventOutcome::Ignored;
        };
        let (line, page) = steps(now.room);
        let turned = self.tree.theme(scroller).reads_right_to_left();
        let by = match event.key {
            Key::Up => -line,
            Key::Left if !turned => -line,
            Key::Right if turned => -line,
            Key::PageUp => -page,
            Key::SPACE if event.with.shift => -page,
            Key::PageDown | Key::SPACE => page,
            Key::Home => -now.whole,
            Key::End => now.whole,
            _ => line,
        };
        self.stop(scroller);
        if self.scroll(scroller, by) == 0.0 {
            EventOutcome::Ignored
        } else {
            EventOutcome::Handled
        }
    }

    fn first_scroller(&self, way: Axis) -> Option<ElementId> {
        let modal = self.tree.layers().iter().rfind(|l| l.float.modal);
        let from = modal.map_or(self.element(), Layer::element);
        let mut waiting: Vec<_> = from.into_iter().collect();
        while let Some(id) = waiting.pop() {
            let scrolls = crate::scroll::axis(&self.tree, id) == Some(way);
            if scrolls && crate::scroll::has_more(&self.tree, id) {
                return Some(id);
            }
            let children = self.tree.get(id).map_or(&[][..], Element::children);
            waiting.extend(children.iter().rev());
        }
        None
    }

    /// Enter presses as it goes down, and the others as they come up.
    fn press_by(&mut self, event: KeyEvent) -> EventOutcome {
        let target = self.router.at();
        let grips = target.filter(|at| event.key == Key::Select && self.grips(*at));
        let press = |at| outward(&self.tree, at, |id| presses(&self.tree, id));
        let Some(target) = grips.or_else(|| target.and_then(press)) else {
            return EventOutcome::Ignored;
        };
        if event.repeat || !self.enabled(target) {
            return EventOutcome::Handled;
        }
        let by = By::Key(event.key);
        self.release(by);
        if event.key == Key::Enter {
            return self.send(target, ViewEvent::Press);
        }
        self.router.pressing.push(Pressing {
            by,
            target,
            since: self.router.now,
            over: true,
        });
        EventOutcome::Handled
    }

    fn tab(&mut self, back: bool) -> EventOutcome {
        let Some(root) = self.element() else {
            return EventOutcome::Ignored;
        };
        let at = self.router.at();
        let to = focus::tab(&self.tree, root, at, back);
        let to = to.map(|to| Spot::of(&self.tree, to));
        self.leave(to.as_ref());
        // What is closed by it may have taken what was next away, too.
        let to = to.and_then(|to| focus::find(&self.tree, self.element()?, &to, false));
        match to {
            Some(to) => {
                self.take(to, true);
                // What is typed next takes the place of what is there.
                if self.tree.field(to).is_some_and(|k| !k.paragraphs()) {
                    let _ = self.change_in(to, Typed::SelectAll);
                }
                EventOutcome::Handled
            }
            None => EventOutcome::Ignored,
        }
    }

    /// Asks what the focus goes out of, on its way to `to`, to close.
    fn leave(&mut self, to: Option<&Spot>) {
        // What holds it, and what that was opened from.
        let mut left = Vec::new();
        let mut at = self.router.at();
        while let Some(layer) = at.and_then(|at| self.tree.layer_of(at)) {
            let holds = to.is_some_and(|to| {
                let mut inside = Some(to.element);
                while let Some(l) = inside.and_then(|id| self.tree.layer_of(id)) {
                    if l.id == layer.id {
                        return true;
                    }
                    inside = l.trigger;
                }
                false
            });
            if holds || layer.float.modal {
                break;
            }
            if layer.float.dismissible {
                left.push(layer.id);
            }
            at = layer.trigger;
        }
        for layer in left {
            let _ = self.dismiss(layer, Why::Left);
        }
    }

    fn arrow(&mut self, way: Toward, remote: bool) -> EventOutcome {
        let Some(root) = self.element() else {
            return EventOutcome::Ignored;
        };
        let Some(at) = self.router.at() else {
            // Someone with a remote has to be somewhere.
            return if remote && self.enter(false) {
                EventOutcome::Handled
            } else {
                EventOutcome::Ignored
            };
        };
        // Through the part it is in, and where that ends, the one around it.
        let parts = self.single_stops(at);
        let (mut around, mut after) = (None, None);
        for (part, walk) in parts.iter().copied() {
            let turned = self.tree.theme(at).reads_right_to_left();
            let onward = match (walk.way, way) {
                (Way::Column, Toward::Down) => Some(true),
                (Way::Column, Toward::Up) => Some(false),
                (Way::Row, Toward::Right) => Some(!turned),
                (Way::Row, Toward::Left) => Some(turned),
                _ => None,
            };
            if let Some(onward) = onward {
                if self.step(part, walk, at, onward) {
                    return EventOutcome::Handled;
                }
                after = Some(part);
                if walk.around && around.is_none() {
                    around = Some((part, walk, !onward));
                }
            } else if let Some(to) = focus::toward(&self.tree, at, way, part, after) {
                self.come_to(to, walk.chooses);
                return EventOutcome::Handled;
            }
        }
        if remote {
            let layer = self.tree.layer_of(at);
            let outermost = layer.and_then(|l| l.element).unwrap_or(root);
            // What it opened is over what is beneath, and comes first.
            let to = focus::toward_layers(&self.tree, root, at, way, false)
                .or_else(|| focus::toward(&self.tree, at, way, outermost, after))
                .or_else(|| focus::toward_layers(&self.tree, root, at, way, true));
            if let Some(to) = to {
                let to = Spot::of(&self.tree, to);
                self.leave(Some(&to));
                let to = self
                    .element()
                    .and_then(|r| focus::find(&self.tree, r, &to, false));
                if let Some(to) = to {
                    self.take(to, true);
                }
                return EventOutcome::Handled;
            }
        }
        // Only where nothing around it goes on does one start again.
        if let Some((part, walk, last)) = around
            && self.reach_end(part, walk, at, last)
        {
            return EventOutcome::Handled;
        }
        // At its end the arrow is still the part's, and scrolls nothing.
        if parts.is_empty() || remote {
            EventOutcome::Ignored
        } else {
            EventOutcome::Handled
        }
    }

    /// The focus comes to an item of a part that is one stop.
    fn come_to(&mut self, to: ElementId, chooses: bool) {
        self.take(to, true);
        if chooses && self.enabled(to) {
            let _ = self.send(to, ViewEvent::Press);
        }
    }

    /// Goes to the next item of a part, or the one before. Returns whether
    /// there is one, or a row that will be there.
    fn step(&mut self, part: ElementId, walk: Walk, at: ElementId, onward: bool) -> bool {
        let tree = &self.tree;
        let items = focus::items(tree, part, Some(at));
        let here = items.iter().position(|i| tree.is_in(at, *i));
        let by = |i: usize| {
            if onward {
                i.checked_add(1)
            } else {
                i.checked_sub(1)
            }
        };
        let next = here.and_then(by).and_then(|i| items.get(i)).copied();
        // In a long list the row that is next may not be there.
        if let Some((list, row)) = tree.row_of(at).filter(|(l, _)| tree.is_in(*l, part)) {
            let next_row = next
                .and_then(|n| tree.row_of(n))
                .filter(|(l, _)| *l == list);
            let missing = self.missing_row(list, row, onward, next_row.map(|(_, r)| r));
            if let Some(row) = missing {
                let chooses = walk.chooses;
                return self.want(Wanted {
                    part,
                    list,
                    row,
                    onward,
                    chooses,
                });
            }
        }
        match next {
            Some(to) => self.come_to(to, walk.chooses),
            None => return false,
        }
        true
    }

    /// The first row that is not there on the way from `row`, before `next`.
    fn missing_row(
        &self,
        list: ElementId,
        row: usize,
        onward: bool,
        next: Option<usize>,
    ) -> Option<usize> {
        let (rows, state) = self.tree.list(list)?;
        let mut at = row;
        loop {
            at = if onward {
                at.checked_add(1).filter(|r| *r < rows.count)?
            } else {
                at.checked_sub(1)?
            };
            if state.rows.binary_search(&at).is_err() {
                return Some(at);
            }
            if Some(at) == next {
                return None;
            }
        }
    }

    /// Home and End: the first or the last item of a part that is one stop.
    fn end(&mut self, last: bool) -> EventOutcome {
        let Some(at) = self.router.at() else {
            return EventOutcome::Ignored;
        };
        let Some((part, walk)) = self.single_stops(at).first().copied() else {
            return EventOutcome::Ignored;
        };
        self.reach_end(part, walk, at, last);
        EventOutcome::Handled
    }

    /// The parts an element is in that are one stop each, the innermost first.
    fn single_stops(&self, at: ElementId) -> Vec<(ElementId, Walk)> {
        let parts = focus::parts(&self.tree, at);
        let walked = parts.filter_map(|p| Some((p, self.tree.get(p)?.walk()?)));
        walked.filter(|(_, w)| w.way != Way::Each).collect()
    }

    fn reach_end(&mut self, part: ElementId, walk: Walk, at: ElementId, last: bool) -> bool {
        let tree = &self.tree;
        let in_list = tree.row_of(at).filter(|(l, _)| tree.is_in(*l, part));
        if let Some((list, _)) = in_list {
            let count = tree.list(list).map_or(0, |(rows, _)| rows.count);
            return self.want(Wanted {
                part,
                list,
                row: if last { count.saturating_sub(1) } else { 0 },
                onward: !last,
                chooses: walk.chooses,
            });
        }
        let items = focus::items(tree, part, Some(at));
        let to = if last { items.last() } else { items.first() };
        let to = to.copied().filter(|to| !tree.is_in(at, *to));
        if let Some(to) = to {
            self.come_to(to, walk.chooses);
        }
        to.is_some()
    }

    /// Gives the focus to a row, now or once it is there.
    fn want(&mut self, mut wanted: Wanted) -> bool {
        self.router.wanted = None;
        let list = wanted.list;
        loop {
            let there = self.tree.list(list).map(|(rows, state)| {
                let there = state.rows.binary_search(&wanted.row).is_ok();
                (rows.count, there)
            });
            let Some((count, there)) = there else {
                return false;
            };
            if !there {
                self.reveal(list, wanted.row);
                self.router.wanted = Some(wanted);
                return true;
            }
            let items = focus::items(&self.tree, wanted.part, None);
            let row = Some((list, wanted.row));
            let found = items.into_iter().find(|i| self.tree.row_of(*i) == row);
            if let Some(to) = found {
                self.come_to(to, wanted.chooses);
                return true;
            }
            let next = if wanted.onward {
                wanted.row.checked_add(1).filter(|r| *r < count)
            } else {
                wanted.row.checked_sub(1)
            };
            let Some(next) = next else {
                return false;
            };
            wanted.row = next;
        }
    }

    // ------------------------------------------------------------ the focus

    /// Gives the focus to an element. `bring` also brings it into view, which
    /// something that was pressed is.
    fn take(&mut self, to: ElementId, bring: bool) {
        if self.router.gripped.is_some_and(|g| g != to) {
            self.let_go_of_grip();
        }
        if self.router.at() != Some(to) {
            self.leave_typing();
            // A key that was held on another thing does not press this.
            self.router
                .pressing
                .retain(|p| matches!(p.by, By::Pointer(_)));
        }
        self.router.wanted = None;
        let spot = Spot::of(&self.tree, to);
        let parts: Vec<_> = focus::parts(&self.tree, to).collect();
        for part in parts {
            self.tree.remember(part, spot.clone());
        }
        self.router.focus = Some(spot);
        self.keep_rows();
        if bring {
            let mut at = to;
            while let Some((list, row)) = self.tree.row_of(at) {
                self.reveal(list, row);
                at = list;
            }
            // Once it is laid out: a row that was not there has no place yet.
            self.router.bring = Some(to);
        }
    }

    /// What was composed in the field that has the focus is finished.
    fn leave_typing(&mut self) {
        let field = self.router.at().filter(|at| self.tree.field(*at).is_some());
        if let Some(field) = field {
            self.leave_field(field);
        }
    }

    fn drop_focus(&mut self) {
        self.let_go_of_grip();
        self.leave_typing();
        self.router.focus = None;
        self.router.wanted = None;
        self.router
            .pressing
            .retain(|p| matches!(p.by, By::Pointer(_)));
        self.keep_rows();
    }

    /// Lists keep the row that has the focus, and no longer one that had it.
    fn keep_rows(&mut self) {
        let mut rows = Vec::new();
        let mut at = self.router.at();
        while let Some((list, row)) = at.and_then(|at| self.tree.row_of(at)) {
            rows.push((list, row));
            at = Some(list);
        }
        let lists = rows.iter().map(|(list, _)| *list).collect();
        for list in std::mem::replace(&mut self.router.keeping, lists) {
            if rows.iter().all(|(l, _)| *l != list) {
                self.keep_row(list, None);
            }
        }
        for (list, row) in rows {
            self.keep_row(list, Some(row));
        }
    }

    // ------------------------------------------------ after the tree changed

    /// Finds everything again after the state was described: what has the
    /// focus, what is held, and what has opened or closed.
    pub(crate) fn settle(&mut self) {
        let Some(root) = self.element() else {
            self.router.pressing.clear();
            return;
        };
        let tree = &self.tree;
        let live = |p: &Pressing| presses(tree, p.target);
        self.router.pressing.retain(live);
        self.settle_scrolling();
        self.settle_fingers();
        let gripped = self.router.gripped;
        self.router.gripped = gripped.filter(|g| self.grips(*g) && self.tree.reachable(*g));
        self.closed();
        self.opened();
        // What asked for the focus has it, before what had it.
        let asked = self.tree.asked.take();
        if let Some(asked) = asked.filter(|a| focus::holds(&self.tree, *a)) {
            self.take(asked, true);
        }
        if let Some(spot) = self.router.focus.clone() {
            // A finger does not need what is beside it, and a field that took
            // the focus by itself would raise the keyboard.
            let near = self.router.rings();
            match focus::find(&self.tree, root, &spot, near) {
                Some(id) if id == spot.element => self.keep_rows(),
                Some(id) => self.take(id, false),
                None => self.drop_focus(),
            }
        }
        self.show_states();
    }

    /// Where what had the focus has closed, it goes back to what had it before.
    fn closed(&mut self) {
        let open = |tree: &Tree, id: LayerId| tree.layers().iter().any(|l| l.id == id);
        while let Some(at) = self
            .router
            .openers
            .iter()
            .rposition(|o| !open(&self.tree, o.layer))
        {
            let opener = self.router.openers.remove(at);
            let had = self.router.focus.as_ref().map(|f| f.layer);
            // Something modal takes the focus even where nothing in it can
            // have it.
            let had = had.map_or(opener.took, |l| l == Some(opener.layer));
            if !had {
                continue;
            }
            // A menu that became a sheet: another view of the same place has
            // opened one in its stead.
            let known = |id| self.router.openers.iter().any(|o| o.layer == id);
            let layers = self.tree.layers().iter();
            let heir = layers
                .rev()
                .find(|l| l.owner == opener.owner && !known(l.id));
            if let Some(heir) = heir.map(Layer::id) {
                let focus = self.router.focus.clone();
                let spot = focus.map(|spot| spot.in_layer(heir));
                let root = self.element();
                let find = |spot: &Spot| focus::find(&self.tree, root?, spot, false);
                let found = spot.as_ref().and_then(find);
                self.router.openers.push(Opener {
                    layer: heir,
                    entered: found.is_some(),
                    ..opener
                });
                self.router.focus = spot.filter(|_| found.is_some());
                continue;
            }
            let rings = self.router.rings();
            self.router.focus = opener.before.or(opener.trigger.filter(|_| rings));
        }
    }

    /// The focus goes into what has opened, where that asks for it.
    fn opened(&mut self) {
        for i in 0..self.tree.layers().len() {
            let Some(layer) = self.tree.layers().get(i).cloned() else {
                break;
            };
            let known = self.router.openers.iter().position(|o| o.layer == layer.id);
            let known = known.unwrap_or_else(|| {
                let trigger = layer.trigger.and_then(|t| {
                    let all = focus::all_in(&self.tree, t);
                    Some(Spot::of(&self.tree, *all.first()?))
                });
                self.router.openers.push(Opener {
                    layer: layer.id,
                    owner: layer.owner.clone(),
                    before: self.router.focus.clone(),
                    trigger,
                    entered: false,
                    took: false,
                });
                self.router.openers.len().saturating_sub(1)
            });
            let waits = |o: &Opener| !o.entered;
            if !self.router.openers.get(known).is_some_and(waits) {
                continue;
            }
            // A remote has no other way to what has opened.
            let remote = self.router.modality == Some(Modality::Remote);
            let modal = layer.float.modal || (remote && layer.float.dismissible);
            let to = layer.element;
            let touch = self.router.modality == Some(Modality::Touch);
            let to = to.and_then(|e| focus::opening(&self.tree, e, modal, touch));
            let to = to.filter(|to| focus::holds(&self.tree, *to));
            // The person was there first.
            let there = self.router.focus.as_ref();
            let there = there.is_some_and(|f| f.layer == Some(layer.id));
            if to.is_some() || modal {
                if let Some(opener) = self.router.openers.get_mut(known) {
                    opener.entered = there || to.is_some();
                    opener.took = true;
                }
                match to {
                    _ if there => {}
                    Some(to) => self.take(to, true),
                    None => self.drop_focus(),
                }
            }
        }
    }

    /// After laying out: other things may be under the pointer, and a row that
    /// was waited for may be there.
    pub(crate) fn laid_out(&mut self) {
        if let Some(wanted) = self.router.wanted.take() {
            let there = self
                .tree
                .list(wanted.list)
                .is_some_and(|(_, state)| state.rows.binary_search(&wanted.row).is_ok());
            // One look is enough: laying out has brought it, or cannot.
            if there {
                self.want(wanted);
            }
        }
        if let Some(to) = self.router.bring.take() {
            self.bring_into_view(to);
        }
        self.hover();
        self.show_states();
    }

    /// Notes what looks different for what the person is doing.
    pub(crate) fn show_states(&mut self) {
        let router = &self.router;
        let focus = router.at();
        let mut all: Vec<_> = router.pressing.iter().map(|p| p.target).collect();
        all.extend(router.hovered.into_iter().chain(focus));
        all.sort_unstable();
        all.dedup();
        let now = all.into_iter().map(|id| (id, router.interaction(id)));
        let now: Vec<_> = now.filter(|(_, i)| *i != Interaction::default()).collect();
        let was = std::mem::replace(&mut self.router.shown, now.clone());
        let of = |all: &[(ElementId, Interaction)], id| {
            let found = all.iter().find(|(i, _)| *i == id);
            found.map_or_default(|(_, i)| *i)
        };
        for (id, _) in was.iter().chain(&now) {
            let (before, after) = (of(&was, *id), of(&now, *id));
            if before.focused != after.focused {
                self.tree.mark(*id, Change::PAINT.and(Change::ACCESS));
            } else if before != after {
                self.tree.mark(*id, Change::PAINT);
            }
        }
    }
}
