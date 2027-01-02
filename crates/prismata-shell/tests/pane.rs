//! One window's life, with no window: when it is drawn, when it sleeps, and
//! what work beside it does to it.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    reason = "a test: it may panic"
)]

use std::cell::{Cell, RefCell};
use std::future::poll_fn;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Poll, Waker};
use std::time::Duration;

use prismata_core::preferences::Preferences;
use prismata_platform::SystemSettings;
use prismata_shell::pane::{Extent, Kind};
use prismata_shell::task::Waken;
use prismata_shell::{Pane, Picture, Proxy, Rest, Spawner};
use prismata_ui::act::on_press;
use prismata_ui::basic::{column, text};
use prismata_ui::field::field;
use prismata_ui::gesture::on_menu;
use prismata_ui::input::{Button, Modifiers, Phase, PointerEvent, PointerKind};
use prismata_ui::tree::Kind as Is;
use prismata_ui::{AnyView, DeviceClass, Feel, Fonts, Guard, InputEvent, OnPanic, View};

#[derive(Default)]
struct State {
    count: u32,
    name: String,
    menus: u32,
}

const PHONE: Kind = Kind {
    device: DeviceClass::Phone,
    feel: Feel::Ios,
};
const EXTENT: Extent = Extent {
    width: 300.0,
    height: 400.0,
    scale: 2.0,
};

struct Bench {
    pane: Pane,
    proxy: Proxy<State>,
    described: Rc<Cell<u32>>,
    /// What was drawn, a list of words for each time.
    drawn: Rc<RefCell<Vec<Vec<String>>>>,
    times: Arc<AtomicU32>,
}

fn waken() -> (Waken, Arc<AtomicU32>) {
    let count = Arc::new(AtomicU32::new(0));
    let bell = Arc::clone(&count);
    let waken = Arc::new(move || {
        bell.fetch_add(1, Ordering::SeqCst);
    });
    (waken, count)
}

impl Bench {
    fn new() -> Self {
        Self::for_kind(PHONE)
    }

    fn for_kind(kind: Kind) -> Self {
        let (waken, times) = waken();
        let proxy = Proxy::new(waken);
        let described = Rc::new(Cell::new(0));
        let count = Rc::clone(&described);
        let describe = move |s: &mut State| -> AnyView<State> {
            count.set(count.get() + 1);
            let more = on_press(text(format!("{} times", s.count)), |s: &mut State| {
                s.count += 1;
            });
            let more = on_menu(more, |s: &mut State, _| {
                s.menus += 1;
            });
            let name = field(&s.name, |s: &mut State, w| w.clone_into(&mut s.name));
            column((more, name, text(format!("{} menus", s.menus)))).any()
        };
        let mut pane = Pane::new(
            State::default(),
            describe,
            Preferences::defaults(),
            kind,
            Rc::new(Fonts::bundled()),
            proxy.clone(),
            Guard::new(OnPanic::Propagate),
        );
        pane.resize(EXTENT);
        Self {
            pane,
            proxy,
            described,
            drawn: Rc::default(),
            times,
        }
    }

    fn frame(&mut self, at: u64) -> bool {
        let drawn = Rc::clone(&self.drawn);
        let mut painter = move |picture: &Picture<'_>| {
            assert_eq!((picture.width, picture.scale), (300.0, 2.0));
            let mut words = Vec::new();
            picture.each(|_, element| {
                if let Is::Text(word, _) = element.kind() {
                    words.push(word.clone());
                }
            });
            drawn.borrow_mut().push(words);
        };
        self.pane.frame(ms(at), &mut painter)
    }

    fn last(&self) -> Vec<String> {
        self.drawn.borrow().last().cloned().unwrap()
    }

    fn finger(&self, phase: Phase, at: u64) {
        let event = PointerEvent {
            id: 1,
            kind: PointerKind::Touch,
            phase,
            x: 5.0,
            y: 5.0,
            pressure: None,
            with: Modifiers::NONE,
        };
        let _ = self.pane.input(&InputEvent::Pointer(event), ms(at));
    }
}

fn ms(at: u64) -> Duration {
    Duration::from_millis(at)
}

/// Design 01 §6: where nothing changed nothing is drawn, and the graphics
/// processor rests.
#[test]
fn it_is_drawn_once_for_each_change_and_then_rests() {
    let mut bench = Bench::new();
    assert_eq!(bench.pane.rest(), Rest::Frame);
    assert!(bench.frame(0));
    assert_eq!(bench.last(), ["0 times", "0 menus"]);
    assert_eq!(bench.pane.rest(), Rest::Idle);
    assert!(!bench.frame(1), "there is nothing to draw");
    let described = bench.described.get();
    bench.finger(Phase::Down(Button::Primary), 10);
    bench.finger(Phase::Up(Button::Primary), 20);
    assert_eq!(bench.pane.rest(), Rest::Frame);
    assert!(bench.frame(20));
    assert_eq!(bench.last(), ["1 times", "0 menus"]);
    assert_eq!(bench.described.get(), described + 1);
    assert_eq!(bench.pane.rest(), Rest::Idle);
    // Another size, and a picture that was lost, are drawn with nothing changed.
    bench.pane.resize(EXTENT);
    assert_eq!(bench.pane.rest(), Rest::Idle, "it is the same size");
    bench.pane.resize(Extent {
        height: 500.0,
        ..EXTENT
    });
    assert_eq!(bench.pane.rest(), Rest::Frame);
    assert!(bench.frame(25));
    bench.pane.lost();
    assert!(bench.frame(30));
    assert_eq!(bench.drawn.borrow().len(), 4);
}

/// No input and no pending work: zero frames drawn over ten seconds, on every
/// kind of host, and a planted pending change is seen.
#[test]
fn verify_idle() {
    let kinds = [
        PHONE,
        Kind {
            device: DeviceClass::Tablet,
            feel: Feel::Android { density: 2.0 },
        },
        Kind {
            device: DeviceClass::Desktop,
            feel: Feel::Desktop,
        },
        Kind {
            device: DeviceClass::Tv,
            feel: Feel::Room,
        },
    ];
    for kind in kinds {
        let mut bench = Bench::for_kind(kind);
        assert_eq!(bench.pane.rest(), Rest::Frame, "{kind:?}");
        assert!(bench.frame(0), "{kind:?}");
        assert_eq!(bench.pane.rest(), Rest::Idle, "{kind:?}");
        let drawn = bench.drawn.borrow().len();
        // Ten seconds at 125 frames a second: 1250 frames of 8 ms.
        for tick in 1..=1250 {
            assert_eq!(bench.pane.rest(), Rest::Idle, "{kind:?} at {tick}");
            assert!(!bench.frame(tick * 8), "{kind:?}: drew at {tick}");
        }
        assert_eq!(bench.drawn.borrow().len(), drawn, "{kind:?}");
        // Planted: a change waiting to be brought home asks for a frame.
        bench.proxy.update(|s| s.count += 1);
        bench.pane.bring();
        assert_eq!(bench.pane.rest(), Rest::Frame, "{kind:?} planted");
        assert!(
            bench.frame(10_008),
            "{kind:?}: a planted change was not drawn"
        );
    }
    println!("verify-idle: zero frames in ten seconds on every kind of host");
}

/// A finger that rests asks for a menu with no other word from the system, so
/// the host is told when to wake.
#[test]
fn it_wakes_for_a_finger_that_rests() {
    let mut bench = Bench::new();
    bench.frame(0);
    bench.finger(Phase::Down(Button::Primary), 100);
    bench.frame(100);
    let Rest::Until(at) = bench.pane.rest() else {
        panic!("{:?}", bench.pane.rest());
    };
    assert!(at > ms(100) && at < ms(2000), "{at:?}");
    bench.pane.advance(at.checked_sub(ms(1)).unwrap());
    assert_eq!(bench.pane.rest(), Rest::Until(at));
    bench.pane.advance(at);
    assert_eq!(bench.pane.rest(), Rest::Frame);
    bench.frame(u64::try_from(at.as_millis()).unwrap());
    assert_eq!(bench.last(), ["0 times", "1 menus"]);
}

#[test]
fn what_cannot_be_seen_is_not_drawn() {
    let mut bench = Bench::new();
    bench.frame(0);
    bench.finger(Phase::Down(Button::Primary), 10);
    bench.pane.set_hidden(true, ms(11));
    // What was begun is not to happen: its end was told to nobody.
    bench.finger(Phase::Up(Button::Primary), 12);
    bench.proxy.update(|s| s.name = "Tea".into());
    bench.pane.bring();
    assert_eq!(bench.pane.rest(), Rest::Idle);
    assert!(!bench.frame(20));
    bench.pane.set_hidden(false, ms(30));
    assert!(bench.frame(30));
    assert_eq!(bench.last(), ["0 times", "0 menus"]);
    // Nor is a window with no room in it.
    bench.pane.resize(Extent::default());
    assert_eq!(bench.pane.rest(), Rest::Idle);
}

/// Text that is being composed outlives the window's being put away, another
/// size, other settings and a lost picture (Review focus 1).
#[test]
fn what_is_composed_outlives_the_window() {
    use prismata_text::Change;
    let mut bench = Bench::new();
    bench.frame(0);
    let _ = bench.pane.input(
        &InputEvent::Key(prismata_ui::KeyEvent::down(prismata_ui::Key::Tab)),
        ms(1),
    );
    let _ = bench.pane.input(
        &InputEvent::Key(prismata_ui::KeyEvent::down(prismata_ui::Key::Tab)),
        ms(2),
    );
    let typing = bench.pane.typing();
    assert!(typing.change(Change::Compose {
        words: "にほ".into(),
        selected: Some(2..2),
        over: None,
    }));
    let before = typing.standing().unwrap();
    assert_eq!(before.composing, Some(0..2));
    bench.frame(3);
    bench.pane.set_hidden(true, ms(4));
    bench.pane.set_hidden(false, ms(5));
    bench.pane.lost();
    let larger = SystemSettings {
        text_scale: Some(1.5),
        ..SystemSettings::default()
    };
    bench.pane.set_settings(larger);
    bench.frame(6);
    assert_eq!(typing.standing(), Some(before));
    assert_eq!(typing.words(0..9), "にほ");
    // Another view has another keyboard, which knows nothing of what this one
    // had begun, and must not put its own in the place of it.
    bench.pane.unseat();
    assert_eq!(typing.standing().unwrap().composing, None);
    assert!(typing.change(Change::Compose {
        words: "ん".into(),
        selected: Some(1..1),
        over: None,
    }));
    assert_eq!(typing.words(0..9), "にほん");
}

#[test]
fn work_elsewhere_comes_home_and_is_described_once() {
    let mut bench = Bench::new();
    bench.frame(0);
    let described = bench.described.get();
    let proxy = bench.proxy.clone();
    std::thread::spawn(move || {
        for _ in 0..3 {
            proxy.update(|s| s.count += 1);
        }
    })
    .join()
    .unwrap();
    assert_eq!(bench.times.load(Ordering::SeqCst), 3);
    assert_eq!(
        bench.pane.rest(),
        Rest::Idle,
        "not before the host brings it"
    );
    bench.pane.bring();
    assert!(bench.frame(1));
    assert_eq!(bench.last(), ["3 times", "0 menus"]);
    assert_eq!(bench.described.get(), described + 1);
    bench.pane.bring();
    assert_eq!(bench.pane.rest(), Rest::Idle);
}

#[test]
fn a_task_goes_on_only_when_it_can() {
    let (waken, times) = waken();
    let spawner = Spawner::new(waken);
    let polled = Rc::new(Cell::new(0));
    let door: Arc<Mutex<(bool, Option<Waker>)>> = Arc::default();
    let (count, waits, other) = (Rc::clone(&polled), Arc::clone(&door), spawner.clone());
    let done = Rc::new(Cell::new(false));
    let ends = Rc::clone(&done);
    spawner.spawn(async move {
        poll_fn(|context| {
            count.set(count.get() + 1);
            let mut door = waits.lock().unwrap();
            if door.0 {
                return Poll::Ready(());
            }
            door.1 = Some(context.waker().clone());
            Poll::Pending
        })
        .await;
        // It may begin another from within.
        other.spawn(async move { ends.set(true) });
    });
    assert_eq!((times.load(Ordering::SeqCst), polled.get()), (1, 0));
    spawner.run();
    spawner.run();
    assert_eq!((polled.get(), spawner.waiting()), (1, 1), "it only waits");
    let bell = {
        let mut door = door.lock().unwrap();
        door.0 = true;
        door.1.take().unwrap()
    };
    std::thread::spawn(move || bell.wake()).join().unwrap();
    assert_eq!(times.load(Ordering::SeqCst), 2);
    spawner.run();
    assert!(!done.get(), "what it began waits for the next time");
    spawner.run();
    assert!(done.get());
    assert_eq!(spawner.waiting(), 0);
}

/// One that is always ready does not keep the window from being drawn.
#[test]
fn a_restless_task_gives_way() {
    let (waken, _) = waken();
    let spawner = Spawner::new(waken);
    let polled = Rc::new(Cell::new(0));
    let count = Rc::clone(&polled);
    spawner.spawn(poll_fn(move |context| {
        count.set(count.get() + 1);
        context.waker().wake_by_ref();
        Poll::Pending
    }));
    for round in 1..=3 {
        spawner.run();
        assert_eq!(polled.get(), round);
    }
}
