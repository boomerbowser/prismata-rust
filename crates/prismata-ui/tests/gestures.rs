//! What a finger, a trackpad, a wheel and keys scroll and drag (F-09,
//! `verify-touch`; CONTRACT §9).

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use std::time::Duration;

use prismata_ui::act::{focusable, on_press, walk};
use prismata_ui::basic::{column, mark, row};
use prismata_ui::gesture::{Gesture, Pan, Pinch, Stage, Wants, on_gesture, on_menu, on_pan};
use prismata_ui::input::{Button, Phase, PointerEvent, PointerKind, WheelEvent, WheelPhase};
use prismata_ui::list::list;
use prismata_ui::root::Scrolled;
use prismata_ui::scroll::{Axis, scroll, scroll_across};
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Change, ElementId, EventOutcome, Feel, Guard, InputEvent, Key, KeyEvent, Measure,
    OnPanic, Room, Root, Theme, View, Viewport, Walk, Words,
};

struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, _: Room, _: &Theme) -> Words {
        Words {
            width: words.chars().count() as f64 * 10.0,
            height: 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

const WINDOW: Viewport = Viewport {
    width: 400.0,
    height: Some(600.0),
};
const LINE: f64 = prismata_core::generated::flat::component::action::MIN_TARGET;
const DROID: Feel = Feel::Android { density: 3.0 };

#[derive(Debug, Default)]
struct State {
    pressed: Vec<u64>,
    heard: Vec<(u64, Gesture)>,
    gone: bool,
}

type Describe = fn(&mut State) -> AnyView<State>;

/// A screen, a hand on it, and a clock.
struct Hand {
    root: Root<State, AnyView<State>, Describe>,
    now: Duration,
}

const FRAME: Duration = Duration::from_millis(8);

impl Hand {
    fn new(feel: Feel, describe: Describe) -> Self {
        let mut root = Root::new(State::default(), describe, Guard::new(OnPanic::Propagate));
        root.set_feel(feel);
        root.lay_out(&WINDOW, &Type);
        root.take_changes();
        Self {
            root,
            now: Duration::from_secs(1),
        }
    }

    fn wait(&mut self, ms: u64) {
        let until = self.now + Duration::from_millis(ms);
        while self.now < until {
            self.now += FRAME;
            self.frame();
        }
    }

    fn frame(&mut self) {
        self.root.advance(self.now);
        if self.root.needs_frame() {
            self.root.lay_out(&WINDOW, &Type);
            self.root.take_changes();
        }
    }

    /// Until nothing moves. Returns how many frames that took.
    fn rest(&mut self) -> u32 {
        let mut frames = 0;
        while self.root.needs_frame() {
            self.now += FRAME;
            self.frame();
            frames += 1;
            assert!(frames < 2_000, "it never comes to rest");
        }
        frames
    }

    fn touch(&mut self, id: u64, phase: Phase, at: (f64, f64)) -> EventOutcome {
        self.with(PointerKind::Touch, id, phase, at)
    }

    fn with(&mut self, kind: PointerKind, id: u64, phase: Phase, at: (f64, f64)) -> EventOutcome {
        let event = PointerEvent {
            id,
            kind,
            phase,
            x: at.0,
            y: at.1,
            pressure: None,
            with: prismata_ui::input::Modifiers::NONE,
        };
        self.root.input(&InputEvent::Pointer(event), self.now)
    }

    /// Drags from one place to another in so many frames, and stays down.
    fn drag(&mut self, from: (f64, f64), to: (f64, f64), frames: u32) {
        let _ = self.touch(1, DOWN, from);
        for i in 1..=frames {
            self.now += FRAME;
            let share = f64::from(i) / f64::from(frames);
            let at = (
                from.0 + (to.0 - from.0) * share,
                from.1 + (to.1 - from.1) * share,
            );
            let _ = self.touch(1, Phase::Move, at);
            self.frame();
        }
    }

    fn throw(&mut self, from: (f64, f64), to: (f64, f64), frames: u32) {
        self.drag(from, to, frames);
        let _ = self.touch(1, UP, to);
    }

    fn wheel(&mut self, phase: WheelPhase, by: (f64, f64)) -> EventOutcome {
        let event = WheelEvent {
            x: 200.0,
            y: 300.0,
            by_x: by.0,
            by_y: by.1,
            phase,
        };
        self.root.input(&InputEvent::Wheel(event), self.now)
    }

    fn key(&mut self, key: Key) -> EventOutcome {
        let down = KeyEvent::down(key);
        let first = self.root.input(&InputEvent::Key(down), self.now);
        let _ = self.root.input(&InputEvent::Key(down.up()), self.now);
        self.frame();
        first
    }

    /// What scrolls, from the outermost in.
    fn scrollers(&self) -> Vec<ElementId> {
        let tree = self.root.tree();
        let mut found = Vec::new();
        let mut waiting: Vec<_> = self.root.element().into_iter().collect();
        while let Some(id) = waiting.pop() {
            let element = tree.get(id).expect("it lives");
            if matches!(element.kind(), Kind::Scroll(_) | Kind::Rows(_)) {
                found.push(id);
            }
            waiting.extend(element.children().iter().rev());
        }
        found
    }

    fn at(&self, scroller: usize) -> Scrolled {
        let id = self.scrollers()[scroller];
        self.root.scrolled(id).expect("it scrolls")
    }

    fn pans(&self, of: u64) -> Vec<Pan> {
        let heard = self.root.state().heard.iter();
        let pans = heard.filter_map(|(n, g)| match g {
            Gesture::Pan(pan) if *n == of => Some(*pan),
            _ => None,
        });
        pans.collect()
    }
}

const DOWN: Phase = Phase::Down(Button::Primary);
const UP: Phase = Phase::Up(Button::Primary);

fn item(n: u64) -> AnyView<State> {
    on_press(mark(48.0), move |s: &mut State| s.pressed.push(n))
        .named(n)
        .any()
}

/// Forty things to press, 48 tall each.
fn tall(_: &mut State) -> AnyView<State> {
    scroll(column((0..40).map(item).collect::<Vec<_>>())).any()
}

fn long(_: &mut State) -> AnyView<State> {
    list(1_000, 48.0, |_: &State, i| item(i as u64)).any()
}

/// Rows that are swiped, in a page that scrolls.
fn swiped(_: &mut State) -> AnyView<State> {
    let row = |n: u64| {
        on_pan(item(n), Axis::Across, move |s: &mut State, pan| {
            s.heard.push((n, Gesture::Pan(pan)));
        })
        .any()
    };
    scroll(column((0..40).map(row).collect::<Vec<_>>())).any()
}

/// A wide thing in a page.
fn nested(_: &mut State) -> AnyView<State> {
    let wide = scroll_across(row((0..20).map(item).collect::<Vec<_>>()));
    let inner = column((100..140).map(item).collect::<Vec<_>>());
    scroll(column((wide, inner))).any()
}

#[test]
fn what_scrolls_takes_the_room_there_is() {
    let hand = Hand::new(Feel::Ios, tall);
    let page = hand.at(0);
    assert_eq!((page.down, page.whole, page.room), (0.0, 1920.0, 600.0));
    let hand = Hand::new(Feel::Ios, nested);
    let (page, wide) = (hand.at(0), hand.at(1));
    assert_eq!(wide.room, 400.0);
    // Core's floor between two things side by side is 16.
    assert_eq!(wide.whole, 20.0 * 48.0 + 19.0 * 16.0);
    assert_eq!(page.whole, 41.0 * 48.0, "it is as tall as what is in it");
}

#[test]
fn a_finger_scrolls_and_presses_nothing_and_one_that_taps_presses() {
    for feel in [Feel::Ios, DROID, Feel::Desktop] {
        for describe in [tall as Describe, long] {
            let mut hand = Hand::new(feel, describe);
            let slop = feel.hand(true).slop;
            hand.drag((20.0, 400.0), (20.0, 300.0), 10);
            // It follows the finger, from where that began to be a drag.
            assert_eq!(hand.at(0).down, 100.0 - slop, "{feel:?}");
            hand.wait(100);
            let _ = hand.touch(1, UP, (20.0, 300.0));
            assert_eq!(hand.root.state().pressed, [0; 0]);
            assert_eq!(hand.rest(), 0, "one that had stopped throws nothing");
            let down = hand.at(0).down;
            let _ = hand.touch(1, DOWN, (20.0, 10.0));
            let _ = hand.touch(1, Phase::Move, (22.0, 12.0));
            let _ = hand.touch(1, UP, (22.0, 12.0));
            let on = hand.root.state().pressed.clone();
            assert_eq!(on.len(), 1);
            let from = on[0] as f64 * 48.0;
            assert!((from..from + 48.0).contains(&(down + 12.0)));
        }
    }
}

#[test]
fn a_throw_goes_on_as_the_system_does_and_ends() {
    for (feel, goes) in [(Feel::Ios, true), (DROID, true), (Feel::Desktop, false)] {
        for describe in [tall as Describe, long] {
            let mut hand = Hand::new(feel, describe);
            hand.throw((20.0, 400.0), (20.0, 320.0), 10);
            let left = hand.at(0).down;
            assert_eq!(hand.root.needs_frame(), goes, "{feel:?}");
            let mut was = left;
            while hand.root.needs_frame() {
                hand.now += FRAME;
                hand.frame();
                let now = hand.at(0);
                assert!(now.down >= was && now.past == 0.0);
                was = now.down;
            }
            // The formula says where, before it goes: a thousand a second.
            let far = prismata_ui::physics::Glide::new(feel, 1000.0, false);
            let far = far.map_or(0.0, |g| g.far());
            assert!((was - left - far).abs() < 1.0, "{feel:?}: {}", was - left);
            // A late frame, or none, and it is where it would have been.
            let mut late = Hand::new(feel, describe);
            late.throw((20.0, 400.0), (20.0, 320.0), 10);
            late.now += Duration::from_secs(9);
            late.frame();
            late.rest();
            assert!((late.at(0).down - was).abs() < 0.01, "{feel:?}");
        }
    }
}

#[test]
fn a_finger_catches_what_moves_and_presses_nothing() {
    let mut hand = Hand::new(Feel::Ios, tall);
    hand.throw((20.0, 400.0), (20.0, 300.0), 8);
    hand.wait(100);
    let at = hand.at(0).down;
    let _ = hand.touch(1, DOWN, (20.0, 200.0));
    hand.wait(50);
    assert_eq!(hand.at(0).down, at);
    // It has it at once, without going far first.
    let _ = hand.touch(1, Phase::Move, (20.0, 197.0));
    assert_eq!(hand.at(0).down, at + 3.0);
    hand.wait(100);
    let _ = hand.touch(1, UP, (20.0, 197.0));
    assert_eq!(hand.root.state().pressed, [0; 0]);
}

#[test]
fn past_its_end_it_gives_as_the_system_does_and_comes_back() {
    for describe in [tall as Describe, long] {
        for end in [false, true] {
            let (from, to) = if end { (500.0, 300.0) } else { (300.0, 500.0) };
            let way = if end { 1.0 } else { -1.0 };
            for feel in [Feel::Ios, DROID, Feel::Desktop] {
                let mut hand = Hand::new(feel, describe);
                if end {
                    let page = hand.scrollers()[0];
                    hand.root.scroll(page, 1.0e6);
                    hand.rest();
                    hand.root.scroll(page, 1.0e6);
                    hand.rest();
                }
                let down = hand.at(0).down;
                hand.drag((20.0, from), (20.0, to), 20);
                let now = hand.at(0);
                assert_eq!(now.down, down, "{feel:?}");
                let pulled = 200.0 - feel.hand(true).slop;
                assert!((now.past - way * feel.band(pulled, 600.0)).abs() < 1e-9);
                let stretch = way * feel.stretched(pulled / 600.0);
                assert!((now.stretch - stretch).abs() < 1e-9);
                assert_eq!(now.past != 0.0, feel == Feel::Ios);
                assert_eq!(now.stretch != 0.0, feel == DROID);
                // Back the same way, it is as it was before anything scrolls.
                if feel != Feel::Desktop {
                    let _ = hand.touch(1, Phase::Move, (20.0, from - way * feel.hand(true).slop));
                    let now = hand.at(0);
                    assert_eq!((now.down, now.past, now.stretch), (down, 0.0, 0.0));
                    let _ = hand.touch(1, Phase::Move, (20.0, to));
                }
                hand.wait(100);
                let _ = hand.touch(1, UP, (20.0, to));
                let mut was = hand.at(0).past.abs() + hand.at(0).stretch.abs();
                let frames = {
                    let mut frames = 0;
                    while hand.root.needs_frame() {
                        hand.now += FRAME;
                        hand.frame();
                        let now = hand.at(0).past.abs() + hand.at(0).stretch.abs();
                        assert!(now <= was, "it comes straight back");
                        was = now;
                        frames += 1;
                        assert!(frames < 500);
                    }
                    frames
                };
                assert_eq!(frames > 10, feel != Feel::Desktop, "{feel:?} {frames}");
                let now = hand.at(0);
                assert_eq!((now.down, now.past, now.stretch), (down, 0.0, 0.0));
            }
        }
    }
}

#[test]
fn a_throw_into_the_end_goes_past_it_and_back() {
    for feel in [Feel::Ios, DROID] {
        for frame in [4_u64, 8, 33] {
            let mut hand = Hand::new(feel, tall);
            let page = hand.scrollers()[0];
            hand.root.scroll(page, 150.0);
            hand.throw((20.0, 200.0), (20.0, 330.0), 6);
            let mut most = 0.0_f64;
            while hand.root.needs_frame() {
                hand.now += Duration::from_millis(frame);
                hand.frame();
                let now = hand.at(0);
                assert!(now.past <= 0.0 && now.stretch <= 0.0);
                most = most.max(-now.past).max(-now.stretch * 600.0);
            }
            assert!(most > 5.0, "{feel:?} {most}");
            assert_eq!(hand.at(0).down, 0.0);
            assert_eq!(hand.at(0).past, 0.0);
        }
    }
}

/// iOS: pulled past the start and thrown back, it goes on into the page.
#[test]
fn thrown_back_over_its_end_it_goes_on() {
    let mut hand = Hand::new(Feel::Ios, tall);
    hand.drag((20.0, 200.0), (20.0, 300.0), 10);
    hand.wait(80);
    for y in [280.0, 255.0, 230.0] {
        hand.now += FRAME;
        let _ = hand.touch(1, Phase::Move, (20.0, y));
    }
    assert!(hand.at(0).past < 0.0);
    let _ = hand.touch(1, UP, (20.0, 230.0));
    hand.rest();
    assert!(hand.at(0).down > 200.0, "{:?}", hand.at(0));
}

/// CONTRACT §9: what reaches its end does not move what is around it.
#[test]
fn a_swipe_at_the_end_of_a_table_does_not_move_the_page() {
    let mut hand = Hand::new(Feel::Ios, nested);
    // Across, over the wide one: it has the finger, and the page stays.
    hand.throw((300.0, 20.0), (100.0, 30.0), 10);
    hand.rest();
    assert!(hand.at(1).down > 190.0 && hand.at(0).down == 0.0);
    // To its end, and further.
    for _ in 0..5 {
        hand.throw((380.0, 20.0), (10.0, 24.0), 4);
        hand.rest();
    }
    let end = hand.at(1);
    assert_eq!(end.down, end.whole - end.room);
    assert_eq!(hand.at(0).down, 0.0);
    // Down, over the same place: the page has it, and the wide one stays.
    hand.throw((300.0, 20.0), (305.0, -60.0), 10);
    hand.rest();
    assert!(hand.at(0).down > 60.0 && hand.at(1).down == end.down);
    // A wheel is contained in the same way.
    let mut hand = Hand::new(Feel::Desktop, |_| {
        let inner = scroll(column((0..20).map(item).collect::<Vec<_>>()));
        let page = column((inner, item(50)));
        page.any()
    });
    for _ in 0..40 {
        let _ = hand.wheel(WheelPhase::Notch, (0.0, 100.0));
        hand.frame();
    }
    let now = hand.at(0);
    assert_eq!(now.down, now.whole - now.room);
    assert_eq!(
        hand.wheel(WheelPhase::Notch, (0.0, 100.0)),
        EventOutcome::Handled
    );
}

#[test]
fn a_row_is_swiped_across_and_the_page_scrolls_down() {
    let mut hand = Hand::new(Feel::Ios, swiped);
    hand.throw((40.0, 70.0), (10.0, 74.0), 5);
    let pans = hand.pans(1);
    let stages: Vec<_> = pans.iter().map(|p| p.stage).collect();
    assert_eq!(stages[0], Stage::Began);
    assert_eq!(stages[stages.len() - 1], Stage::Ended);
    let last = pans[pans.len() - 1];
    // Ten points were what it took to be a drag.
    assert!((last.by.0 + 20.0).abs() < 0.2, "{last:?}");
    assert!((last.speed.0 + 750.0).abs() < 1.0, "{last:?}");
    assert_eq!(hand.at(0).down, 0.0);
    assert_eq!(hand.root.state().pressed, [0; 0]);
    hand.drag((40.0, 270.0), (44.0, 170.0), 5);
    assert_eq!(hand.at(0).down, 90.0);
    assert_eq!(hand.root.state().heard.len(), pans.len());
    // What the system takes is as if it had not been.
    let mut hand = Hand::new(Feel::Ios, swiped);
    hand.drag((40.0, 70.0), (5.0, 70.0), 5);
    let _ = hand.touch(1, Phase::Cancel, (5.0, 70.0));
    assert_eq!(hand.pans(1).last().map(|p| p.stage), Some(Stage::Cancelled));
    hand.drag((40.0, 70.0), (5.0, 70.0), 5);
    assert_eq!(hand.key(Key::Escape), EventOutcome::Handled);
    assert_eq!(hand.pans(1).last().map(|p| p.stage), Some(Stage::Cancelled));
    let count = hand.root.state().heard.len();
    let _ = hand.touch(1, UP, (5.0, 70.0));
    assert_eq!(hand.root.state().heard.len(), count);
}

fn dragged(_: &mut State) -> AnyView<State> {
    let wants = Wants {
        across: true,
        at_once: true,
        ..Wants::default()
    };
    let thumb = on_gesture(item(1), wants, |s: &mut State, g| {
        s.heard.push((1, g));
        EventOutcome::Handled
    });
    let edge = Wants {
        across: true,
        edge: Some(20.0),
        ..Wants::default()
    };
    let screen = column((thumb, item(2), scroll(mark(48.0))));
    on_gesture(screen, edge, |s: &mut State, g| {
        s.heard.push((9, g));
        EventOutcome::Handled
    })
    .any()
}

#[test]
fn a_mouse_drags_a_thumb_at_once_and_a_tap_takes_it_there() {
    let mut hand = Hand::new(Feel::Desktop, dragged);
    let _ = hand.with(PointerKind::Mouse, 0, DOWN, (10.0, 10.0));
    assert_eq!(hand.pans(1).len(), 1);
    let _ = hand.with(PointerKind::Mouse, 0, Phase::Move, (12.0, 10.0));
    assert_eq!(hand.pans(1)[1].by, (2.0, 0.0));
    let _ = hand.with(PointerKind::Mouse, 0, UP, (12.0, 10.0));
    assert_eq!(hand.pans(1).len(), 3);
    assert_eq!(hand.root.state().pressed, [0; 0]);
    let mut hand = Hand::new(Feel::Ios, dragged);
    let _ = hand.touch(1, DOWN, (30.0, 10.0));
    assert_eq!(hand.pans(1).len(), 0, "it may scroll yet");
    let _ = hand.touch(1, UP, (30.0, 10.0));
    let pans = hand.pans(1);
    assert_eq!((pans.len(), pans[0].from), (2, (30.0, 10.0)));
}

#[test]
fn a_drag_from_the_edge_is_one_only_from_there() {
    let mut hand = Hand::new(Feel::Ios, dragged);
    hand.throw((30.0, 200.0), (200.0, 200.0), 8);
    assert_eq!(hand.pans(9).len(), 0);
    hand.throw((8.0, 200.0), (200.0, 200.0), 8);
    assert!(hand.pans(9).len() > 2);
    // In a language read from the right, it is the other edge.
    hand.root.set_theme(Theme::default().right_to_left(true));
    hand.frame();
    let before = hand.pans(9).len();
    hand.throw((8.0, 200.0), (200.0, 200.0), 8);
    assert_eq!(hand.pans(9).len(), before);
    hand.throw((392.0, 200.0), (200.0, 200.0), 8);
    assert!(hand.pans(9).len() > before);
}

fn with_menu(s: &mut State) -> AnyView<State> {
    let menu = |n: u64| {
        on_menu(item(n), move |s: &mut State, (x, y)| {
            s.heard.push((n, Gesture::Menu(x, y)));
        })
        .any()
    };
    let some = if s.gone { 0 } else { 40 };
    scroll(column((0..some).map(menu).collect::<Vec<_>>())).any()
}

#[test]
fn a_menu_is_asked_for_in_every_way_there_is() {
    for (feel, ms) in [(Feel::Ios, 500), (DROID, 400)] {
        let mut hand = Hand::new(feel, with_menu);
        let began = hand.now;
        let _ = hand.touch(1, DOWN, (20.0, 60.0));
        assert_eq!(hand.root.wakes(), Some(began + Duration::from_millis(ms)));
        hand.root.take_changes();
        assert!(!hand.root.needs_frame(), "waiting costs no frames");
        hand.wait(ms - 10);
        assert_eq!(hand.root.state().heard, []);
        hand.wait(16);
        assert_eq!(hand.root.state().heard, [(1, Gesture::Menu(20.0, 60.0))]);
        assert_eq!(hand.root.wakes(), None);
        // It is asked for once, and nothing is pressed or scrolled as well.
        hand.wait(900);
        let _ = hand.touch(1, Phase::Move, (20.0, 10.0));
        let _ = hand.touch(1, UP, (20.0, 10.0));
        assert_eq!(hand.root.state().heard.len(), 1);
        assert_eq!(hand.root.state().pressed, [0; 0]);
        assert_eq!(hand.at(0).down, 0.0);
        // A finger that scrolls rests on nothing.
        hand.drag((20.0, 60.0), (20.0, 30.0), 3);
        assert_eq!(hand.root.wakes(), None);
    }
    let mut hand = Hand::new(Feel::Desktop, with_menu);
    let second = Phase::Down(Button::Secondary);
    let _ = hand.with(PointerKind::Mouse, 0, second, (20.0, 60.0));
    assert_eq!(
        hand.root.state().heard.last().copied(),
        Some((1, Gesture::Menu(20.0, 60.0)))
    );
    // A mouse that rests asks for nothing.
    let _ = hand.with(PointerKind::Mouse, 0, DOWN, (20.0, 60.0));
    assert_eq!(hand.root.wakes(), None);
    let _ = hand.with(PointerKind::Mouse, 0, UP, (20.0, 60.0));
    assert_eq!(hand.root.state().pressed, [1]);
    let menu = Some((1, Gesture::Menu(200.0, 72.0)));
    let _ = hand.key(Key::Menu);
    let heard = hand.root.state().heard.last().copied();
    assert_eq!(heard.map(|h| h.0), menu.map(|h| h.0));
    let shift = KeyEvent::down(Key::Function(10)).with(prismata_ui::input::Modifiers::SHIFT);
    let _ = hand.root.input(&InputEvent::Key(shift), hand.now);
    assert_eq!(hand.root.state().heard.len(), 3);
    // A remote's Select, held.
    let select = KeyEvent::down(Key::Select).on_remote();
    let _ = hand.root.input(&InputEvent::Key(select), hand.now);
    assert!(hand.root.wakes().is_some());
    hand.wait(600);
    assert_eq!(hand.root.state().heard.len(), 4);
    let _ = hand.root.input(&InputEvent::Key(select.up()), hand.now);
    assert_eq!(
        hand.root.state().pressed,
        [1],
        "held, it does not press as well"
    );
    let _ = hand.root.input(&InputEvent::Key(select), hand.now);
    hand.wait(100);
    let _ = hand.root.input(&InputEvent::Key(select.up()), hand.now);
    assert_eq!(hand.root.state().pressed, [1, 1]);
}

fn pinched(_: &mut State) -> AnyView<State> {
    let wants = Wants {
        pinch: true,
        double: true,
        ..Wants::default()
    };
    let picture = column((0..40).map(item).collect::<Vec<_>>());
    on_gesture(scroll(picture), wants, |s: &mut State, g| {
        s.heard.push((0, g));
        EventOutcome::Handled
    })
    .any()
}

#[test]
fn two_fingers_pinch_and_turn() {
    let pinches = |hand: &Hand| -> Vec<Pinch> {
        let heard = hand.root.state().heard.iter();
        let all = heard.filter_map(|(_, g)| match g {
            Gesture::Pinch(p) => Some(*p),
            _ => None,
        });
        all.collect()
    };
    let mut hand = Hand::new(Feel::Ios, pinched);
    let _ = hand.touch(1, DOWN, (20.0, 300.0));
    let _ = hand.touch(2, DOWN, (40.0, 300.0));
    let _ = hand.touch(1, Phase::Move, (15.0, 300.0));
    assert_eq!(pinches(&hand).len(), 0, "not yet");
    let _ = hand.touch(2, Phase::Move, (55.0, 300.0));
    let all = pinches(&hand);
    assert_eq!(all[0].stage, Stage::Began);
    assert_eq!(
        (all[1].scale, all[1].turn, all[1].at),
        (2.0, 0.0, (35.0, 300.0))
    );
    // A quarter, as a clock turns.
    let _ = hand.touch(1, Phase::Move, (35.0, 280.0));
    let _ = hand.touch(2, Phase::Move, (35.0, 320.0));
    let last = pinches(&hand)[3];
    assert!((last.turn - 90.0).abs() < 1e-9 && (last.scale - 2.0).abs() < 1e-9);
    let _ = hand.touch(2, UP, (35.0, 320.0));
    assert_eq!(pinches(&hand).last().map(|p| p.stage), Some(Stage::Ended));
    // The finger that is left does nothing, and nothing was pressed.
    let _ = hand.touch(1, Phase::Move, (35.0, 100.0));
    let _ = hand.touch(1, UP, (35.0, 100.0));
    assert_eq!(hand.at(0).down, 0.0);
    assert_eq!(hand.root.state().pressed, [0; 0]);
    // Two that go the same way scroll.
    let mut hand = Hand::new(Feel::Ios, pinched);
    let _ = hand.touch(1, DOWN, (20.0, 300.0));
    let _ = hand.touch(2, DOWN, (60.0, 300.0));
    for y in [295.0, 290.0, 285.0, 280.0, 270.0] {
        let _ = hand.touch(1, Phase::Move, (20.0, y));
        let _ = hand.touch(2, Phase::Move, (60.0, y));
    }
    assert_eq!(pinches(&hand).len(), 0);
    assert!((5.0..=20.0).contains(&hand.at(0).down), "as one does");
}

#[test]
fn a_second_tap_soon_and_near_is_a_double_one() {
    let mut hand = Hand::new(Feel::Ios, pinched);
    let tap = |hand: &mut Hand, at: (f64, f64), after: u64| {
        hand.wait(after);
        let _ = hand.touch(1, DOWN, at);
        let _ = hand.touch(1, UP, at);
        hand.root.state().heard.len()
    };
    assert_eq!(tap(&mut hand, (20.0, 20.0), 0), 0);
    assert_eq!(tap(&mut hand, (24.0, 20.0), 100), 1);
    assert_eq!(hand.root.state().heard, [(0, Gesture::Double(24.0, 20.0))]);
    assert_eq!(hand.root.state().pressed, [0, 0], "each presses as well");
    assert_eq!(tap(&mut hand, (24.0, 20.0), 100), 1, "a third is a first");
    assert_eq!(tap(&mut hand, (24.0, 20.0), 500), 1, "too late");
    assert_eq!(tap(&mut hand, (24.0, 320.0), 100), 1, "too far");
}

#[test]
fn a_trackpad_scrolls_what_it_began_on_and_a_mac_comes_back_from_its_end() {
    let mut hand = Hand::new(Feel::Mac, tall);
    let step = |hand: &mut Hand, phase, by| {
        hand.now += FRAME;
        let done = hand.wheel(phase, (0.0, by));
        hand.frame();
        assert!(done == EventOutcome::Handled || by == 0.0);
    };
    step(&mut hand, WheelPhase::Began, 0.0);
    for _ in 0..10 {
        step(&mut hand, WheelPhase::Moved, 12.0);
    }
    assert_eq!(hand.at(0).down, 120.0);
    step(&mut hand, WheelPhase::Ended, 0.0);
    // The system's own glide, back over the start: from there it is ours.
    let mut most = 0.0_f64;
    for i in 0..40 {
        step(&mut hand, WheelPhase::Glide, -(20.0 - f64::from(i) * 0.5));
        most = most.max(-hand.at(0).past);
    }
    step(&mut hand, WheelPhase::GlideEnded, 0.0);
    assert_eq!(hand.at(0).down, 0.0);
    assert!((10.0..200.0).contains(&most), "{most}");
    hand.rest();
    assert_eq!(hand.at(0).past, 0.0);
    // Pulled past it by fingers that are down, it gives and comes back.
    step(&mut hand, WheelPhase::Began, 0.0);
    for _ in 0..20 {
        step(&mut hand, WheelPhase::Moved, -20.0);
    }
    let pulled = Feel::Mac.band(400.0, 600.0);
    assert!((hand.at(0).past + pulled).abs() < 1e-9);
    step(&mut hand, WheelPhase::Ended, 0.0);
    assert!(hand.rest() > 10);
    assert_eq!(hand.at(0).past, 0.0);
    // What has nothing to scroll leaves it to what is around the library.
    let mut hand = Hand::new(Feel::Mac, |_| scroll(item(1)).any());
    assert_eq!(
        hand.wheel(WheelPhase::Notch, (0.0, 9.0)),
        EventOutcome::Ignored
    );
}

#[test]
fn keys_scroll_where_they_mean_nothing_else() {
    fn words(_: &mut State) -> AnyView<State> {
        scroll(column(vec![mark(48.0); 40])).any()
    }
    let mut hand = Hand::new(Feel::Desktop, words);
    // CONTRACT §9: with nothing in it to come to, it is a stop itself.
    let _ = hand.key(Key::Tab);
    assert_eq!(hand.root.focus(), hand.scrollers().first().copied());
    assert_eq!(hand.key(Key::Down), EventOutcome::Handled);
    assert_eq!(hand.at(0).down, LINE);
    let _ = hand.key(Key::PageDown);
    assert_eq!(hand.at(0).down, LINE + 576.0);
    let _ = hand.key(Key::SPACE);
    assert_eq!(hand.at(0).down, LINE + 2.0 * 576.0);
    let _ = hand.key(Key::End);
    assert_eq!(hand.at(0).down, 1320.0);
    assert_eq!(hand.key(Key::Down), EventOutcome::Ignored);
    let _ = hand.key(Key::Home);
    assert_eq!(hand.at(0).down, 0.0);
    // With something in it, it is not one.
    let mut hand = Hand::new(Feel::Desktop, tall);
    let _ = hand.key(Key::Tab);
    assert_ne!(hand.root.focus(), hand.scrollers().first().copied());
    // With nothing to read, neither.
    let mut hand = Hand::new(Feel::Desktop, |_| scroll(mark(48.0)).any());
    assert_eq!(hand.key(Key::Tab), EventOutcome::Ignored);
}

#[test]
fn a_remote_reads_what_scrolls_before_it_leaves() {
    fn screen(_: &mut State) -> AnyView<State> {
        let words = scroll(column(vec![mark(48.0); 20]));
        column((item(1), words, item(2))).any()
    }
    let mut hand = Hand::new(Feel::Room, screen);
    let go = |hand: &mut Hand, key: Key| {
        let down = KeyEvent::down(key).on_remote();
        let _ = hand.root.input(&InputEvent::Key(down), hand.now);
        hand.frame();
    };
    go(&mut hand, Key::Down);
    go(&mut hand, Key::Down);
    let words = hand.scrollers()[0];
    assert_eq!(hand.root.focus(), Some(words));
    let mut turns = 0;
    while hand.root.focus() == Some(words) {
        go(&mut hand, Key::Down);
        turns += 1;
        assert!(turns < 50);
    }
    let end = hand.at(0);
    assert_eq!(end.down, end.whole - end.room, "all of it was read");
}

/// CONTRACT §9: a focus ring never rests under the fade.
#[test]
fn what_has_the_focus_is_clear_of_the_edge_that_fades() {
    for describe in [tall as Describe, long, |s| {
        walk(long(s), Walk::COLUMN).any()
    }] {
        for feel in [Feel::Desktop, Feel::Room] {
            let mut hand = Hand::new(feel, describe);
            let clear = if feel == Feel::Room { 30.0 } else { 24.0 };
            let _ = hand.key(Key::Tab);
            let check = |hand: &mut Hand, key: Key, shift: bool| {
                let mut down = KeyEvent::down(key);
                down.with.shift = shift;
                let _ = hand.root.input(&InputEvent::Key(down), hand.now);
                hand.rest();
                let to = hand.root.focus().expect("something");
                let f = hand.root.tree().in_window(to);
                let page = hand.at(0);
                let first = page.down <= 0.01;
                let last = page.down >= page.whole - page.room - 0.01;
                assert!(first || f.y >= clear - 0.01, "{feel:?} {f:?} {page:?}");
                let foot = f.y + f.height;
                assert!(last || foot <= 600.0 - clear + 0.01, "{feel:?} {f:?}");
                assert!(f.y >= -0.01 && foot <= 600.01);
            };
            let one = hand.root.tree().get(hand.scrollers()[0]);
            let one = one.is_some_and(|e| e.walk().is_some());
            let (on, back) = if one {
                ((Key::Down, false), (Key::Up, false))
            } else {
                ((Key::Tab, false), (Key::Tab, true))
            };
            for _ in 0..30 {
                check(&mut hand, on.0, on.1);
            }
            for _ in 0..28 {
                check(&mut hand, back.0, back.1);
            }
        }
    }
}

#[test]
fn a_page_that_reads_from_the_right_scrolls_from_there() {
    let mut hand = Hand::new(Feel::Ios, |_| {
        scroll_across(row((0..20).map(item).collect::<Vec<_>>())).any()
    });
    hand.root.set_theme(Theme::default().right_to_left(true));
    hand.frame();
    let page = hand.at(0);
    let of = |hand: &Hand, n: usize| {
        let tree = hand.root.tree();
        let held = tree.get(hand.scrollers()[0]).expect("it lives").children()[0];
        tree.in_window(tree.get(held).expect("it lives").children()[n])
    };
    assert_eq!(page.down, 0.0);
    assert_eq!(of(&hand, 0).x, 400.0 - 48.0, "its first is at the right");
    // A finger that goes to the right brings what is at the left.
    hand.drag((100.0, 20.0), (200.0, 20.0), 10);
    assert_eq!(hand.at(0).down, 90.0);
    assert_eq!(of(&hand, 0).x, 400.0 - 48.0 + 90.0);
    hand.root.lay_out(&WINDOW, &Type);
    assert_eq!(of(&hand, 0).x, 400.0 - 48.0 + 90.0, "laid out, the same");
    let _ = hand.touch(1, Phase::Cancel, (200.0, 20.0));
    hand.rest();
    let _ = hand.key(Key::Left);
    assert_eq!(hand.at(0).down, 90.0 + LINE);
    let _ = hand.key(Key::Tab);
    let _ = hand.key(Key::Tab);
    assert!(hand.at(0).down < 100.0, "what has the focus came into view");
}

#[test]
fn what_goes_while_it_is_dragged_is_let_go() {
    let mut hand = Hand::new(Feel::Ios, with_menu);
    hand.throw((20.0, 400.0), (20.0, 200.0), 5);
    assert!(hand.root.needs_frame());
    hand.root.update(|s| s.gone = true);
    hand.rest();
    assert_eq!(hand.at(0).down, 0.0);
    let mut hand = Hand::new(Feel::Ios, with_menu);
    let _ = hand.touch(1, DOWN, (20.0, 60.0));
    hand.root.update(|s| s.gone = true);
    assert_eq!(hand.root.wakes(), None);
    hand.wait(900);
    assert_eq!(hand.root.state().heard, []);
}

#[test]
fn what_is_pulled_is_painted_and_a_field_keeps_its_keys() {
    let mut hand = Hand::new(Feel::Ios, tall);
    let _ = hand.touch(1, DOWN, (20.0, 200.0));
    let _ = hand.touch(1, Phase::Move, (20.0, 260.0));
    let changes = hand.root.take_changes();
    let page = hand.scrollers()[0];
    let page = changes.iter().find(|(id, _)| *id == page);
    assert!(page.is_some_and(|(_, c)| c.has(Change::PAINT)));
    let mut hand = Hand::new(Feel::Desktop, |_| {
        let field = focusable(mark(48.0)).text();
        scroll(column((field, column(vec![mark(48.0); 40])))).any()
    });
    let _ = hand.key(Key::Tab);
    for key in [Key::Down, Key::End, Key::SPACE, Key::PageDown] {
        assert_eq!(hand.key(key), EventOutcome::Ignored, "{key:?}");
    }
    assert_eq!(hand.at(0).down, 0.0);
}

/// How it comes back does not depend on how often it is drawn, or on how fast
/// the finger went on Android.
#[test]
fn an_end_is_met_when_it_is_met() {
    let go = |frame: u64| {
        let mut hand = Hand::new(Feel::Ios, tall);
        let page = hand.scrollers()[0];
        hand.root.scroll(page, 150.0);
        hand.throw((20.0, 200.0), (20.0, 330.0), 6);
        let until = hand.now + Duration::from_millis(198);
        while hand.now < until {
            hand.now += Duration::from_millis(frame);
            hand.frame();
        }
        hand.at(0).past
    };
    let (often, seldom) = (go(1), go(66));
    assert!(
        often < -5.0 && (often - seldom).abs() < 0.2,
        "{often} {seldom}"
    );
    let mut hand = Hand::new(DROID, tall);
    hand.throw((20.0, 200.0), (20.0, 400.0), 8);
    let mut was = hand.at(0).stretch;
    while hand.root.needs_frame() {
        hand.now += FRAME;
        hand.frame();
        assert!(hand.at(0).stretch >= was, "it only comes back");
        was = hand.at(0).stretch;
    }
}

#[test]
fn what_has_nothing_to_scroll_leaves_it_to_what_is_around_it() {
    let mut hand = Hand::new(Feel::Desktop, |_| {
        // The inner one is as tall as what is in it.
        let inner = scroll(column((0..13).map(item).collect::<Vec<_>>()));
        scroll(column((
            inner,
            column((20..60).map(item).collect::<Vec<_>>()),
        )))
        .any()
    });
    let _ = hand.wheel(WheelPhase::Notch, (0.0, 50.0));
    assert_eq!((hand.at(0).down, hand.at(1).down), (50.0, 0.0));
}

#[test]
fn what_is_scrolled_out_of_sight_is_not_pressed() {
    let mut hand = Hand::new(Feel::Ios, |_| {
        let page = scroll(column((100..140).map(item).collect::<Vec<_>>()));
        column((item(1), page)).any()
    });
    let page = hand.scrollers()[0];
    hand.root.scroll(page, 200.0);
    let _ = hand.touch(1, DOWN, (20.0, 20.0));
    let _ = hand.touch(1, UP, (20.0, 20.0));
    assert_eq!(hand.root.state().pressed, [1]);
}

#[test]
fn what_gets_shorter_is_still_in_view() {
    let mut hand = Hand::new(Feel::Desktop, |s| {
        let some = if s.gone { 15 } else { 40 };
        scroll(column((0..some).map(item).collect::<Vec<_>>())).any()
    });
    let page = hand.scrollers()[0];
    hand.root.scroll(page, 5_000.0);
    hand.root.update(|s| s.gone = true);
    hand.frame();
    assert_eq!(hand.at(0).down, 15.0 * 48.0 - 600.0);
    // And what is short across is as wide as its place.
    let hand = Hand::new(Feel::Desktop, |_| scroll_across(column((mark(9.0),))).any());
    assert_eq!(hand.at(0).whole, 400.0);
}

#[test]
fn a_finger_that_is_spent_holds_nothing_down() {
    let down = |hand: &Hand| {
        let tree = hand.root.tree();
        let mut waiting: Vec<_> = hand.root.element().into_iter().collect();
        while let Some(id) = waiting.pop() {
            if hand.root.interaction(id).pressed {
                return true;
            }
            waiting.extend(tree.get(id).expect("it lives").children());
        }
        false
    };
    let mut hand = Hand::new(Feel::Ios, with_menu);
    let _ = hand.touch(1, DOWN, (20.0, 60.0));
    assert!(down(&hand));
    hand.wait(600);
    assert!(!down(&hand), "its menu is open");
    // Pulled past the start, and taken by the system: it comes back.
    let _ = hand.touch(1, UP, (20.0, 60.0));
    hand.drag((20.0, 100.0), (20.0, 300.0), 5);
    let _ = hand.touch(1, Phase::Cancel, (20.0, 300.0));
    assert!(hand.at(0).past < 0.0);
    hand.rest();
    assert_eq!(hand.at(0).past, 0.0);
    // Turned in place, two fingers are as far apart as they were.
    let mut hand = Hand::new(Feel::Ios, pinched);
    let _ = hand.touch(1, DOWN, (100.0, 300.0));
    let _ = hand.touch(2, DOWN, (140.0, 300.0));
    let _ = hand.touch(1, Phase::Move, (103.0, 290.0));
    let _ = hand.touch(2, Phase::Move, (137.0, 310.0));
    // One of them alone moves far enough, and neither presses.
    let _ = hand.touch(1, UP, (103.0, 290.0));
    let _ = hand.touch(2, UP, (137.0, 310.0));
    let _ = hand.touch(1, DOWN, (10.0, 300.0));
    let _ = hand.touch(2, DOWN, (40.0, 300.0));
    assert!(down(&hand));
    let _ = hand.touch(2, Phase::Move, (90.0, 300.0));
    assert!(!down(&hand));
    let turned = |(_, g): &(u64, Gesture)| matches!(g, Gesture::Pinch(p) if p.turn > 20.0);
    assert!(hand.root.state().heard.iter().any(turned));
    assert!(!down(&hand));
}

#[test]
fn a_finger_that_went_far_and_dragged_nothing_asks_for_no_menu() {
    let mut hand = Hand::new(Feel::Ios, |_| {
        let menu = on_menu(item(1), |s: &mut State, (x, y)| {
            s.heard.push((1, Gesture::Menu(x, y)));
        });
        column((menu,)).any()
    });
    let _ = hand.touch(1, DOWN, (10.0, 10.0));
    let _ = hand.touch(1, Phase::Move, (10.0, 30.0));
    assert_eq!(hand.root.wakes(), None);
    hand.wait(900);
    assert_eq!(hand.root.state().heard, []);
}

#[test]
fn one_view_hears_what_two_wrappers_ask_for() {
    let mut hand = Hand::new(Feel::Ios, |_| {
        let swiped = on_pan(item(1), Axis::Across, |s: &mut State, pan| {
            s.heard.push((1, Gesture::Pan(pan)));
        });
        let twice = Wants {
            double: true,
            ..Wants::default()
        };
        let both = on_gesture(swiped, twice, |s: &mut State, g| {
            s.heard.push((2, g));
            EventOutcome::Handled
        });
        column((both,)).any()
    });
    hand.throw((10.0, 10.0), (40.0, 10.0), 4);
    assert!(hand.pans(1).len() > 1);
    let count = hand.root.state().heard.len();
    // A drag is not the first of two taps.
    for (x, taps) in [(40.0, 0), (41.0, 1)] {
        let _ = hand.touch(1, DOWN, (x, 10.0));
        let _ = hand.touch(1, UP, (x, 10.0));
        assert_eq!(hand.root.state().heard.len(), count + taps);
    }
    // Nor is one that dragged nothing, because nothing wanted it.
    let _ = hand.touch(1, DOWN, (20.0, 10.0));
    let _ = hand.touch(1, Phase::Move, (20.0, 34.0));
    let _ = hand.touch(1, UP, (20.0, 34.0));
    let _ = hand.touch(1, DOWN, (20.0, 34.0));
    let _ = hand.touch(1, UP, (20.0, 34.0));
    assert_eq!(hand.root.state().heard.len(), count + 1);
}
