//! The fault-injecting platform and guard (F-13, design 09 §3 and §5): a
//! service refuses as told, and a callback's panic is contained, reported and
//! leaves a screen that still answers.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    reason = "tests fail loudly, on exact values"
)]

mod common;

use std::cell::RefCell;
use std::panic::AssertUnwindSafe;
use std::rc::Rc;

use common::WINDOW;
use prismata_core::haptics::Cue;
use prismata_platform::capabilities::{Capabilities, System};
use prismata_platform::menus::{Chosen, Menu};
use prismata_platform::service::{Outcome, Panel, Platform, Refusal};
use prismata_testkit::{FaultPlatform, Host, PanicLog, Setup};
use prismata_ui::act::on_press;
use prismata_ui::basic::{column, text};
use prismata_ui::field::field;
use prismata_ui::input::{Button, Phase, PointerKind, WheelPhase};
use prismata_ui::{AnyView, Key, View};

type Answer = Rc<RefCell<Option<Result<Outcome, Refusal>>>>;

fn ask(platform: &FaultPlatform, panel: Panel) -> Answer {
    let told: Answer = Rc::new(RefCell::new(None));
    let into = Rc::clone(&told);
    platform.open(
        panel,
        Box::new(move |answer| {
            into.borrow_mut().replace(answer);
        }),
    );
    told
}

fn equipped() -> Capabilities {
    Capabilities {
        haptics: true,
        choose_folder: true,
        menu_bar: true,
        ..Capabilities::none(System::Unknown)
    }
}

#[test]
fn with_no_capability_every_service_says_it_is_unsupported() {
    let platform = FaultPlatform::default();
    assert_eq!(platform.haptics().play(Cue::Tap), Err(Refusal::Unsupported));
    assert_eq!(
        platform.menus().set(&[], Rc::new(|_| {})),
        Err(Refusal::Unsupported)
    );
    let told = ask(&platform, Panel::ChooseFolder);
    assert_eq!(*told.borrow(), Some(Err(Refusal::Unsupported)));
    assert_eq!(platform.opened(), vec![Panel::ChooseFolder]);
    assert_eq!(platform.played(), Vec::<Cue>::new());
    assert_eq!(platform.menu_bar(), Vec::<Menu>::new());

    // A refusal is kept for when the service is there, and does not turn an
    // absent one into a present one.
    platform.refuse_haptic(Refusal::Denied);
    assert_eq!(platform.haptics().play(Cue::Tap), Err(Refusal::Unsupported));
}

#[test]
fn a_haptic_refusal_is_told_and_the_cues_that_played_are_kept() {
    let platform = FaultPlatform::new(equipped());
    assert_eq!(platform.haptics().play(Cue::Tap), Ok(()));
    platform.refuse_haptic(Refusal::Failed);
    assert_eq!(platform.haptics().play(Cue::Release), Err(Refusal::Failed));
    assert_eq!(platform.haptics().play(Cue::Select), Ok(()));
    assert_eq!(platform.played(), vec![Cue::Tap, Cue::Select]);
}

#[test]
fn a_menu_refusal_keeps_the_bar_it_had() {
    let platform = FaultPlatform::new(equipped());
    let heard: Rc<RefCell<Option<u64>>> = Rc::new(RefCell::new(None));
    let to = Rc::clone(&heard);
    let chosen: Chosen = Rc::new(move |id| {
        to.borrow_mut().replace(id);
    });
    let menu = Menu {
        label: "File".to_owned(),
        role: None,
        items: Vec::new(),
    };
    platform
        .menus()
        .set(std::slice::from_ref(&menu), Rc::clone(&chosen))
        .expect("it is set");
    assert_eq!(platform.menu_bar(), vec![menu.clone()]);
    assert!(platform.choose(7));
    assert_eq!(*heard.borrow(), Some(7));

    platform.refuse_menu(Refusal::Denied);
    assert_eq!(platform.menus().set(&[], chosen), Err(Refusal::Denied));
    assert_eq!(
        platform.menu_bar(),
        vec![menu],
        "the refused bar is not taken"
    );
}

#[test]
fn a_panel_refuses_or_answers_as_told_and_a_slow_one_waits_to_be_closed() {
    let platform = FaultPlatform::new(equipped());
    platform.refuse_panel(Refusal::Denied);
    let told = ask(&platform, Panel::ChooseFolder);
    assert_eq!(*told.borrow(), Some(Err(Refusal::Denied)));

    platform.will_answer(Ok(Outcome::Done));
    let told = ask(&platform, Panel::ChooseFolder);
    assert_eq!(*told.borrow(), Some(Ok(Outcome::Done)));

    platform.slow_panels();
    let told = ask(&platform, Panel::ChooseFolder);
    assert_eq!(*told.borrow(), None, "a slow panel has not answered yet");
    assert!(platform.close(), "it was open");
    assert_eq!(*told.borrow(), Some(Err(Refusal::Cancelled)));
    assert!(!platform.close(), "nothing is open now");
    assert_eq!(
        platform.opened(),
        vec![
            Panel::ChooseFolder,
            Panel::ChooseFolder,
            Panel::ChooseFolder
        ]
    );
}

#[test]
fn the_platform_still_reads_settings_its_inner_one_was_given() {
    let platform = FaultPlatform::default();
    let settings = prismata_platform::SystemSettings {
        reduced_motion: Some(true),
        ..prismata_platform::SystemSettings::default()
    };
    platform.set(settings);
    assert_eq!(platform.settings().read().reduced_motion, Some(true));
}

#[derive(Debug, Default)]
struct Boom {
    count: u32,
}

fn boom(s: &mut Boom) -> AnyView<Boom> {
    on_press(text(format!("Count: {}", s.count)), |s: &mut Boom| {
        s.count += 1;
        assert_ne!(s.count, 1, "planted failure");
    })
    .any()
}

type BoomHost = Host<Boom, AnyView<Boom>, fn(&mut Boom) -> AnyView<Boom>>;

fn boom_host(log: &PanicLog) -> BoomHost {
    Host::new(
        Boom::default(),
        boom as fn(&mut Boom) -> AnyView<Boom>,
        Setup::new().viewport(WINDOW).guard(log.guard()),
    )
}

fn centre_of_text<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    host: &Host<S, V, F>,
    words: &str,
) -> (f64, f64) {
    let tree = host.root().tree();
    let mut waiting: Vec<prismata_ui::ElementId> = host.root().element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let element = tree.get(id).expect("it lives");
        if let prismata_ui::tree::Kind::Text(text, _) = element.kind()
            && text == words
        {
            let frame = tree.in_window(id);
            return (frame.x + frame.width / 2.0, frame.y + frame.height / 2.0);
        }
        waiting.extend(element.children().iter().rev());
    }
    panic!("no text {words:?} on the screen");
}

#[test]
fn a_contained_panic_is_reported_and_the_screen_carries_on() {
    let log = PanicLog::new();
    assert!(log.is_empty());
    let mut host = boom_host(&log);
    let at = centre_of_text(&host, "Count: 0");
    let _ = host.click(at);
    assert_eq!(log.len(), 1);
    assert!(
        log.reports()[0].contains("planted failure"),
        "{:?}",
        log.reports()
    );
    assert_eq!(host.state().count, 1);
    assert!(host.outline().contains("Count: 1"));

    // The screen still answers: the next press runs the callback and does not
    // panic again.
    let at = centre_of_text(&host, "Count: 1");
    let _ = host.click(at);
    assert_eq!(host.state().count, 2);
    assert_eq!(log.len(), 1, "no second panic");
    assert_eq!(log.take().len(), 1);
    assert!(log.is_empty());
}

#[test]
fn a_propagated_panic_reaches_the_test() {
    let log = PanicLog::new();
    let mut host = Host::new(
        Boom::default(),
        boom as fn(&mut Boom) -> AnyView<Boom>,
        Setup::new()
            .viewport(WINDOW)
            .guard(prismata_ui::Guard::new(prismata_ui::OnPanic::Propagate)),
    );
    let at = centre_of_text(&host, "Count: 0");
    let raised = std::panic::catch_unwind(AssertUnwindSafe(|| {
        let _ = host.click(at);
    }));
    assert!(raised.is_err(), "the panic is not contained");
    assert!(log.is_empty(), "the log was not the guard");
}

// --------------------------------------------------------------- the gate

#[derive(Debug, Default)]
struct Faulty {
    count: u32,
    armed: u32,
    planted: bool,
    broken: bool,
    name: String,
}

fn faulty(s: &mut Faulty) -> AnyView<Faulty> {
    let press = on_press(text(format!("Count: {}", s.count)), |s: &mut Faulty| {
        if s.armed > 0 {
            s.armed -= 1;
            if s.planted {
                s.broken = true;
            }
            panic!("planted callback panic");
        }
        if !s.broken {
            s.count += 1;
        }
    });
    let name = field(&s.name, |s: &mut Faulty, words| {
        words.clone_into(&mut s.name);
    });
    column((text("Faults"), press, name, text("Ready"))).any()
}

type FaultHost = Host<Faulty, AnyView<Faulty>, fn(&mut Faulty) -> AnyView<Faulty>>;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides as u64).expect("a side")
    }

    fn point(&mut self) -> (f64, f64) {
        let x = 20.0 + self.roll(260) as f64;
        let y = 20.0 + self.roll(140) as f64;
        (x, y)
    }
}

/// Drives a screen through random inputs with service refusals and contained
/// callback panics planted along the way, then checks it still answers.
fn fault_suite(planted: bool) -> Result<(), String> {
    let log = PanicLog::new();
    let mut host: FaultHost = Host::new(
        Faulty {
            planted,
            ..Faulty::default()
        },
        faulty as fn(&mut Faulty) -> AnyView<Faulty>,
        Setup::new().viewport(WINDOW).guard(log.guard()),
    );
    let platform = FaultPlatform::new(equipped());

    // A planted callback panic first, so the suite exercises containment.
    host.update(|s| s.armed = 1);
    let at = centre_of_text(&host, "Count: 0");
    let _ = host.click(at);
    if log.is_empty() {
        return Err("the planted callback panic was not reported".to_owned());
    }
    for report in log.take() {
        if !report.contains("planted callback panic") {
            return Err(format!("a panic that was not planted: {report}"));
        }
    }

    let mut dice = Dice(if planted { 0xFA017 } else { 0xF137 });
    for step in 0..40 {
        match dice.roll(12) {
            0 => {
                let label = format!("Count: {}", host.state().count);
                let at = centre_of_text(&host, &label);
                let _ = host.click(at);
            }
            1 => {
                let label = format!("Count: {}", host.state().count);
                let at = centre_of_text(&host, &label);
                let _ = host.tap(at);
            }
            2 => {
                let _ = host.key(Key::Tab);
            }
            3 => {
                let _ = host.key(Key::Enter);
            }
            4 => {
                let word = ["a", "Tea", "にほ"][dice.roll(3)];
                host.type_text(word);
            }
            5 => {
                let label = format!("Count: {}", host.state().count);
                let at = centre_of_text(&host, &label);
                let _ = host.wheel(at, (0.0, 20.0), WheelPhase::Notch);
            }
            6 => {
                // A release with no press, and another release; no device
                // should produce them, and neither may end the screen.
                let _ = host.touch(9, Phase::Up(Button::Primary), dice.point());
                let _ = host.touch(9, Phase::Cancel, dice.point());
            }
            7 => {
                let label = format!("Count: {}", host.state().count);
                let at = centre_of_text(&host, &label);
                let _ = host.throw(PointerKind::Touch, at, (at.0 + 50.0, at.1 + 20.0), 3);
            }
            8 => {
                host.update(|s| s.armed = s.armed.saturating_add(1));
            }
            9 => match dice.roll(4) {
                0 => {
                    platform.refuse_haptic(Refusal::Denied);
                    if platform.haptics().play(Cue::Tap) != Err(Refusal::Denied) {
                        return Err(format!("step {step}: a haptic refusal was not reported"));
                    }
                }
                1 => {
                    platform.refuse_menu(Refusal::Denied);
                    let chosen: Chosen = Rc::new(|_| {});
                    if platform.menus().set(&[], chosen) != Err(Refusal::Denied) {
                        return Err(format!("step {step}: a menu refusal was not reported"));
                    }
                }
                2 => {
                    platform.refuse_panel(Refusal::Cancelled);
                    let told = ask(&platform, Panel::ChooseFolder);
                    if *told.borrow() != Some(Err(Refusal::Cancelled)) {
                        return Err(format!("step {step}: a panel refusal was not reported"));
                    }
                }
                _ => {
                    platform.slow_panels();
                    let told = ask(&platform, Panel::ChooseFolder);
                    if told.borrow().is_some() {
                        return Err(format!("step {step}: a slow panel answered at once"));
                    }
                    let _ = platform.close();
                    if *told.borrow() != Some(Err(Refusal::Cancelled)) {
                        return Err(format!("step {step}: a closed panel was not cancelled"));
                    }
                }
            },
            10 => {
                let at = dice.point();
                let _ = host.click(at);
            }
            _ => {
                let _ = host.key(Key::Escape);
            }
        }
        if host.root().element().is_none() {
            return Err(format!("step {step}: the screen has no tree"));
        }
        let outline = host.outline();
        if !outline.contains("Count:") || !outline.contains("Faults") {
            return Err(format!("step {step}: the tree lost its screen: {outline}"));
        }
        host.rest().map_err(|e| format!("step {step}: {e}"))?;
        for report in log.take() {
            if !report.contains("planted callback panic") {
                return Err(format!(
                    "step {step}: a panic that was not planted: {report}"
                ));
            }
        }
    }

    // No fault is pending now: the tree must still answer.
    host.update(|s| s.armed = 0);
    host.rest().map_err(|e| e.to_string())?;
    let before = host.state().count;
    let label = format!("Count: {before}");
    let at = centre_of_text(&host, &label);
    let _ = host.click(at);
    if host.state().count != before + 1 {
        return Err(format!(
            "the tree is not responsive: count is {} after {before}",
            host.state().count
        ));
    }
    if !host.outline().contains(&format!("Count: {}", before + 1)) {
        return Err("the screen does not show the new count".to_owned());
    }
    Ok(())
}

#[test]
fn verify_faults() {
    fault_suite(false).expect("the fault-injection suite ends with a responsive tree and no panic");
    let wrong = fault_suite(true).expect_err("a planted unresponsive tree was not found");
    assert!(wrong.contains("responsive"), "{wrong}");
    println!("verify-faults: the fault-injection suite ends with a responsive tree and no panic");
}
