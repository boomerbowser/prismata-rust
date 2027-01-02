//! At rest nothing is laid out or painted (F-08, `verify-idle`): the tree says
//! that it needs a frame when something changed, and only then.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    reason = "tests fail loudly"
)]

use prismata_core::preferences::{Mode, Preferences};
use prismata_ui::basic::{column, mark, text};
use prismata_ui::fit::by_room;
use prismata_ui::layer::{Along, Float, Place, Side, floating};
use prismata_ui::list::list;
use prismata_ui::theme::reads;
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, ElementId, Guard, Measure, OnPanic, Reading, Room, Root, Theme, View, Viewport, Words,
};

struct Type;

impl Measure for Type {
    fn words(&self, words: &str, _: prismata_ui::Type, _: Room, _: &Theme) -> Words {
        Words {
            width: f64::from(u32::try_from(words.len()).expect("short")) * 8.0,
            height: 20.0,
            above: 3.0,
            below: 3.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct State {
    word: &'static str,
    open: bool,
    unseen: u32,
}

/// One of everything that could keep a screen awake.
fn screen(s: &State) -> AnyView<State> {
    let menu = Float {
        place: Place::Beside {
            side: Side::Below,
            along: Along::Start,
            as_wide: false,
        },
        modal: false,
        dismissible: true,
    };
    let item = s.open.then(|| text("item"));
    column((
        text(s.word),
        reads(|_: &State, t: &Reading<'_>| text(t.mode().as_str())),
        by_room(|_: &State, width| text(format!("{width}"))),
        floating(text("menu"), menu, item, |s: &mut State, _| s.open = false),
        list(10_000, 30.0, |_: &State, _| mark(30.0)),
    ))
    .any()
}

type Screen = Root<State, AnyView<State>, fn(&mut State) -> AnyView<State>>;

const WINDOW: Viewport = Viewport {
    width: 400.0,
    height: Some(600.0),
};

/// Draws, as a host does: only where a frame is needed. Returns whether it was.
fn frame(root: &mut Screen, window: &Viewport) -> bool {
    let needed = root.needs_frame();
    if needed {
        root.lay_out(window, &Type);
        root.take_changes();
    }
    needed
}

fn rows(root: &Screen) -> ElementId {
    let tree = root.tree();
    let all = tree
        .get(root.element().expect("a screen"))
        .expect("it lives");
    let list = all.children().iter().copied().find(|id| {
        let element = tree.get(*id).expect("it lives");
        matches!(element.kind(), Kind::Rows(_))
    });
    list.expect("a list")
}

type Act = fn(&mut Screen);

fn acts() -> [(&'static str, bool, Act); 12] {
    [
        ("nothing", false, |_| {}),
        ("described again", false, Screen::refresh),
        ("a state that is not shown", false, |r| {
            r.update(|s| s.unseen += 1);
        }),
        ("a word", true, |r| r.update(|s| s.word = "second")),
        ("the same word", false, |r| r.update(|s| s.word = "second")),
        ("a menu opens", true, |r| r.update(|s| s.open = true)),
        ("a menu closes", true, |r| r.update(|s| s.open = false)),
        ("a scroll", true, |r| {
            r.scroll(rows(r), 12.0);
        }),
        ("a long scroll", true, |r| {
            r.scroll(rows(r), 90_000.0);
        }),
        ("a scroll past the start", true, |r| {
            r.scroll(rows(r), -1.0e9);
        }),
        ("a scroll at the start", false, |r| {
            r.scroll(rows(r), -50.0);
        }),
        ("dark", true, |r| {
            let mut dark = Preferences::defaults();
            dark.mode = Mode::Dark;
            r.set_theme(Theme::new(dark));
        }),
    ]
}

/// The first of 1200 frames after `root` at rest at 120 frames a second that
/// was drawn, if any.
fn busy_within(root: &mut Screen, window: &Viewport) -> Option<u32> {
    (0..1200).find(|_| frame(root, window))
}

#[test]
fn a_frame_is_drawn_for_a_change_and_none_at_rest() {
    let state = State {
        word: "first",
        open: false,
        unseen: 0,
    };
    let mut root: Screen = Root::new(state, |s| screen(s), Guard::new(OnPanic::Propagate));
    assert!(frame(&mut root, &WINDOW));
    // What each does, and whether anything on the screen is different for it.
    for (what, shows, act) in acts() {
        act(&mut root);
        assert_eq!(frame(&mut root, &WINDOW), shows, "{what}");
        // Ten seconds at 120 frames a second.
        for tick in 0..1200 {
            assert!(!frame(&mut root, &WINDOW), "{what}: still busy at {tick}");
        }
    }
}

#[test]
fn verify_idle() {
    let state = State {
        word: "first",
        open: false,
        unseen: 0,
    };
    let mut root: Screen = Root::new(state, |s| screen(s), Guard::new(OnPanic::Propagate));
    assert!(frame(&mut root, &WINDOW));
    for (what, shows, act) in acts() {
        act(&mut root);
        assert_eq!(frame(&mut root, &WINDOW), shows, "{what}");
        assert!(root.wakes().is_none(), "{what}: pending work at rest");
        if let Some(tick) = busy_within(&mut root, &WINDOW) {
            panic!("{what}: frame drawn at rest at tick {tick}");
        }
    }
    // Planted: a screen with a change still pending draws a frame in the quiet
    // ten seconds, and the check finds it.
    let mut busy: Screen = Root::new(
        State {
            word: "first",
            open: false,
            unseen: 0,
        },
        |s| screen(s),
        Guard::new(OnPanic::Propagate),
    );
    assert!(frame(&mut busy, &WINDOW));
    busy.update(|s| s.word = "changed");
    assert!(
        busy_within(&mut busy, &WINDOW).is_some(),
        "a planted frame at rest was not found"
    );
    println!("verify-idle: zero frames in ten seconds at rest, over all 12 actions");
}
