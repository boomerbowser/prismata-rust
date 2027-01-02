//! The simulated host and the virtual clock (F-13): input changes the screen,
//! time moves only when a test moves it, and the same script gives the same
//! screen and the same clock every time.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    clippy::similar_names,
    reason = "tests fail loudly, on exact values"
)]

mod common;

use std::time::Duration;

use common::{Counter, Screen, centre_of, open};
use prismata_testkit::time::{FRAME, START};
use prismata_testkit::{Clock, Host, Setup};
use prismata_ui::act::{on_key, on_press};
use prismata_ui::basic::{column, text};
use prismata_ui::input::WheelPhase;
use prismata_ui::scroll::scroll;
use prismata_ui::{AnyView, EventOutcome, Feel, InputEvent, Key, KeyEvent, View};

#[test]
fn simulated_input_changes_the_state_and_the_screen() {
    let mut host: Screen = open(Setup::new());
    assert_eq!(host.state(), &Counter::default());
    let outline = host.outline();
    assert!(outline.contains("Count: 0"), "{outline}");
    assert!(!outline.contains("Count: 1"), "{outline}");

    let at = centre_of(&host, "Count: 0");
    let _ = host.click(at);
    assert_eq!(host.state().count, 1);
    let outline = host.outline();
    assert!(outline.contains("Count: 1"), "{outline}");
    assert!(!outline.contains("Count: 0"), "{outline}");

    let at = centre_of(&host, "Count: 1");
    let _ = host.tap(at);
    assert_eq!(host.state().count, 2);
    assert!(host.outline().contains("Count: 2"));
}

#[test]
fn keys_reach_the_button() {
    let mut host: Screen = open(Setup::new());
    let _ = host.key(Key::Tab);
    let _ = host.key(Key::Enter);
    assert_eq!(host.state().count, 1, "{}", host.outline());
}

#[test]
fn the_clock_moves_only_when_told() {
    let mut host: Screen = open(Setup::new());
    assert_eq!(host.clock().now(), START);
    assert_eq!(host.clock().now(), Duration::from_secs(1));

    let at = centre_of(&host, "Count: 0");
    let _ = host.click(at);
    assert_eq!(
        host.now(),
        START,
        "input reads the clock, it does not move it"
    );

    host.tick();
    assert_eq!(host.now(), START + FRAME);
    assert_eq!(FRAME, Duration::from_millis(8));

    // Fifty milliseconds is six whole frames and two milliseconds.
    let frames = host.wait(Duration::from_millis(50)).expect("it waits");
    assert_eq!(frames, 7);
    assert_eq!(host.now(), START + FRAME + Duration::from_millis(50));

    let mut clock = Clock::new();
    assert_eq!(clock.advance(Duration::MAX), Duration::MAX);
    assert_eq!(clock.tick(), Duration::MAX);
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Page {
    seen: bool,
}

type PageHost = Host<Page, AnyView<Page>, fn(&mut Page) -> AnyView<Page>>;

fn page(state: &mut Page) -> AnyView<Page> {
    state.seen = true;
    scroll(column(
        (0..40)
            .map(|row| text(format!("Row {row}")))
            .collect::<Vec<_>>(),
    ))
    .any()
}

fn thrown() -> PageHost {
    let mut host = Host::new(
        Page::default(),
        page as fn(&mut Page) -> AnyView<Page>,
        Setup::new().viewport(common::WINDOW).feel(Feel::Ios),
    );
    let _ = host.throw(
        prismata_ui::input::PointerKind::Touch,
        (160.0, 160.0),
        (160.0, 40.0),
        6,
    );
    host
}

#[test]
fn a_throw_settles_on_the_virtual_clock() {
    let mut host = thrown();
    assert!(
        host.root().needs_frame(),
        "a throw glides until it comes to rest"
    );
    let before = host.now();
    let frames = host.rest().expect("it comes to rest");
    assert!(frames > 0, "the glide took frames");
    assert!(!host.root().needs_frame());
    assert_eq!(
        host.now(),
        before + FRAME * frames,
        "each frame is one step of the virtual clock"
    );

    let _ = host.wait(Duration::from_millis(40)).expect("it waits");
    assert_eq!(
        host.now(),
        before + FRAME * frames + Duration::from_millis(40)
    );
    let frames_at_rest = host.rest().expect("it is at rest");
    assert_eq!(frames_at_rest, 0, "at rest, nothing is laid out");
}

#[test]
fn the_same_script_gives_the_same_clock_and_screen() {
    let run = || {
        let mut host = thrown();
        let frames = host.rest().expect("it comes to rest");
        let outline = host.outline();
        let shot = host.shot().expect("it is drawn");
        (host.now(), frames, outline, shot)
    };
    let (first_now, first_frames, first_outline, first_shot) = run();
    let (second_now, second_frames, second_outline, second_shot) = run();
    assert_eq!(first_now, second_now);
    assert_eq!(first_frames, second_frames);
    assert!(first_frames > 0);
    assert_eq!(first_outline, second_outline);
    assert_eq!(first_shot, second_shot);
    assert_ne!(first_shot.pixels().len(), 0);

    // The wall clock is never consulted: the same script from the default
    // clock reads the same time at the end however long the machine took.
    assert_eq!(first_now, START + FRAME * 6 + FRAME * first_frames);
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Typed {
    typed: String,
}

fn typed(s: &mut Typed) -> AnyView<Typed> {
    let box_ = on_press(text(format!("Typed: {}", s.typed)), |_: &mut Typed| {});
    on_key(box_, |s: &mut Typed, key: KeyEvent| {
        if key.down
            && let Key::Char(character) = key.key
        {
            s.typed.push(character);
        }
        EventOutcome::Handled
    })
    .any()
}

#[test]
fn typing_and_updates_reach_the_screen() {
    let mut host = Host::new(
        Typed::default(),
        typed as fn(&mut Typed) -> AnyView<Typed>,
        Setup::new().viewport(common::WINDOW),
    );
    let _ = host.key(Key::Tab);
    host.type_text("hi");
    assert_eq!(host.state().typed, "hi");
    assert!(host.outline().contains("Typed: hi"), "{}", host.outline());
    assert_eq!(host.now(), START, "typing does not move the clock");

    host.update(|s| s.typed.push('!'));
    assert_eq!(host.state().typed, "hi!");
    assert!(host.outline().contains("Typed: hi!"));
    assert_eq!(host.now(), START);
}

#[test]
fn a_wheel_scrolls_the_page_under_the_pointer() {
    let mut host = Host::new(
        Page::default(),
        page as fn(&mut Page) -> AnyView<Page>,
        Setup::new().viewport(common::WINDOW),
    );
    let before = centre_of(&host, "Row 0").1;
    let at = centre_of(&host, "Row 3");
    let outcome = host.wheel(at, (0.0, 60.0), WheelPhase::Notch);
    assert_eq!(outcome, EventOutcome::Handled);
    let after = centre_of(&host, "Row 0").1;
    assert!(after < before, "the page moved up: {before} to {after}");
    assert_eq!(host.now(), START, "a wheel does not move the clock");
}

#[test]
fn verify_idle() {
    let mut host: Screen = open(Setup::new());
    assert_eq!(host.frames_drawn(), 1, "opening draws one frame");
    // An action, then rest.
    let at = centre_of(&host, "Count: 0");
    let _ = host.click(at);
    assert_eq!(host.rest().expect("it rests"), 0);
    let drawn = host.frames_drawn();
    let before = host.now();
    let steps = host
        .wait(Duration::from_secs(10))
        .expect("it waits ten seconds");
    assert!(steps >= 1250, "{steps}");
    assert_eq!(host.now(), before + Duration::from_secs(10));
    assert_eq!(host.frames_drawn(), drawn, "frames were drawn at rest");
    // Planted: pending work left undrawn draws a frame in the quiet ten
    // seconds, and the count finds it.
    host.root_mut().update(|s| s.count += 1);
    let drawn = host.frames_drawn();
    let _ = host.wait(Duration::from_secs(10)).expect("it waits");
    assert!(
        host.frames_drawn() > drawn,
        "a planted frame at rest was not found"
    );
    println!("verify-idle: zero frames in ten seconds on the simulated host");
}

#[test]
fn raw_input_events_go_through_the_same_clock() {
    let mut host: Screen = open(Setup::new());
    let _ = host.send(&InputEvent::Key(prismata_ui::KeyEvent::down(Key::Tab)));
    let _ = host.send(&InputEvent::Key(prismata_ui::KeyEvent::down(Key::Tab).up()));
    let _ = host.send(&InputEvent::Key(prismata_ui::KeyEvent::down(Key::Enter)));
    let _ = host.send(&InputEvent::Key(
        prismata_ui::KeyEvent::down(Key::Enter).up(),
    ));
    assert_eq!(host.state().count, 1);
    assert_eq!(host.now(), START);
}
