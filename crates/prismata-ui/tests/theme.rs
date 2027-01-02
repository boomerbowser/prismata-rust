//! The theme scope (F-08, design 01 §5.3): what holds for a part of the
//! screen, and what is done again when it changes.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    reason = "tests fail loudly, on exact values"
)]

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use prismata_core::fidelity::Tier;
use prismata_core::preferences::{
    AtmosphereStyle, Density, Font, Mode, Overlay, PaletteChoice, Preferences,
};
use prismata_core::surfaces::Fallback;
use prismata_platform::SystemSettings;
use prismata_platform::settings::{Accent, Contrast, Scheme};
use prismata_ui::basic::{column, on_press, text};
use prismata_ui::theme::{reads, themed};
use prismata_ui::tree::Kind;
use prismata_ui::{
    AnyView, Axes, Change, ElementId, EventOutcome, Guard, Local, OnPanic, Reading, Root, Theme,
    View, ViewEvent,
};

fn product(change: impl FnOnce(&mut Preferences)) -> Theme {
    let mut product = Preferences::defaults();
    change(&mut product);
    Theme::new(product)
}

fn words<S, V: View<S>, F: FnMut(&mut S) -> V>(root: &Root<S, V, F>) -> Vec<String> {
    let mut out = Vec::new();
    let mut waiting: Vec<ElementId> = root.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let e = root.tree().get(id).expect("it lives");
        if let Kind::Text(words, _) = e.kind() {
            out.push(words.clone());
        }
        waiting.extend(e.children().iter().rev());
    }
    out
}

/// One theme for each axis, that differs from core's own in it alone.
fn each_axis() -> Vec<(Axes, Theme)> {
    let system = |change: fn(&mut SystemSettings)| {
        let mut settings = SystemSettings::default();
        change(&mut settings);
        Theme::default().system(settings)
    };
    vec![
        (
            Axes::PALETTE,
            product(|p| p.palette = PaletteChoice::Named("tide".into())),
        ),
        (Axes::MODE, product(|p| p.mode = Mode::Dark)),
        (Axes::OVERLAY, product(|p| p.overlay = Overlay::Sky)),
        (Axes::ATMOSPHERE, product(|p| p.atmosphere += 1.0)),
        (
            Axes::ATMOSPHERE,
            product(|p| p.atmosphere_style = Some(AtmosphereStyle::Still)),
        ),
        (Axes::TRANSLUCENCY, product(|p| p.translucency += 1.0)),
        (Axes::ELEVATION, product(|p| p.elevation += 1.0)),
        (Axes::RADIUS, product(|p| p.radius += 1.0)),
        (Axes::DENSITY, product(|p| p.density = Density::Compact)),
        (Axes::EFFECTS, product(|p| p.reduced = true)),
        (Axes::FONT, product(|p| p.font = Font::System)),
        (Axes::MOTION, product(|p| p.reduce_motion = true)),
        (Axes::MOTION, product(|p| p.motion_speed = 0.5)),
        (Axes::FIDELITY, Theme::default().fidelity(Some(Tier::Lite))),
        (
            Axes::TEXT_SCALE.and(Axes::SYSTEM),
            system(|s| s.text_scale = Some(1.3)),
        ),
        (Axes::DIRECTION, Theme::default().right_to_left(true)),
        (Axes::SYSTEM, system(|s| s.screen_reader = Some(true))),
    ]
}

type Read = fn(&Reading<'_>) -> String;

/// Every axis, read by itself.
const READERS: [(Axes, Read); 15] = [
    (Axes::PALETTE, |t| format!("{:?}", t.palette())),
    (Axes::MODE, |t| format!("{:?}", t.mode())),
    (Axes::OVERLAY, |t| format!("{:?}", t.overlay())),
    (Axes::ATMOSPHERE, |t| format!("{:?}", t.atmosphere())),
    (Axes::TRANSLUCENCY, |t| format!("{:?}", t.translucency())),
    (Axes::ELEVATION, |t| format!("{:?}", t.elevation())),
    (Axes::RADIUS, |t| format!("{:?}", t.radius())),
    (Axes::DENSITY, |t| format!("{:?}", t.density())),
    (Axes::EFFECTS, |t| format!("{:?}", t.reduced())),
    (Axes::FONT, |t| format!("{:?}", t.font())),
    (Axes::MOTION, |t| format!("{:?}", t.motion())),
    (Axes::FIDELITY, |t| format!("{:?}", t.fidelity())),
    (Axes::TEXT_SCALE, |t| format!("{:?}", t.text_scale())),
    (Axes::DIRECTION, |t| format!("{:?}", t.right_to_left())),
    (Axes::SYSTEM, |t| format!("{:?}", t.system())),
];

#[test]
fn a_view_is_described_again_for_what_it_read_and_nothing_else() {
    for (changed, theme) in each_axis() {
        assert_eq!(theme.differs(&Theme::default()), changed);
        let ran = Rc::new(RefCell::new(Vec::new()));
        let log = Rc::clone(&ran);
        let describe = move |(): &mut ()| {
            let readers: Vec<_> = READERS
                .iter()
                .map(|(axis, read)| {
                    let (axis, read, log) = (*axis, *read, Rc::clone(&log));
                    reads(move |(): &(), t: &Reading<'_>| {
                        log.borrow_mut().push(axis);
                        text(read(t))
                    })
                })
                .collect();
            column(readers)
        };
        let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
        assert_eq!(ran.take().len(), READERS.len());
        let before = words(&root);
        root.set_theme(theme.clone());
        let again = ran.take();
        assert!(!again.is_empty() && again.iter().all(|a| a.meets(changed)));
        assert_eq!(
            again.len(),
            READERS.iter().filter(|(a, _)| a.meets(changed)).count()
        );
        let after = words(&root);
        for (i, (axis, _)) in READERS.iter().enumerate() {
            assert_eq!(before[i] != after[i], axis.meets(changed), "{:?}", after[i]);
        }
        // The same theme again is nothing new.
        root.set_theme(theme);
        assert_eq!(ran.take(), []);
    }
}

#[test]
fn each_axis_marks_what_has_to_be_done_again() {
    let paint = Change::PAINT;
    for (axis, theme) in each_axis() {
        let mut root = Root::new(
            (),
            |()| column((text("a"),)),
            Guard::new(OnPanic::Propagate),
        );
        root.take_changes();
        root.set_theme(theme);
        let place = Axes::DENSITY
            .and(Axes::FONT)
            .and(Axes::TEXT_SCALE)
            .and(Axes::DIRECTION);
        let changes = root.take_changes();
        if axis.meets(place) {
            assert!(changes.len() == 2 && changes.iter().all(|(_, c)| *c == Change::ALL));
        } else if axis == Axes::MOTION || axis == Axes::SYSTEM {
            assert_eq!(changes, []);
        } else {
            assert!(changes.len() == 2 && changes.iter().all(|(_, c)| *c == paint));
        }
    }
}

#[test]
fn a_part_keeps_what_it_chose_and_takes_the_rest() {
    let dark = Local {
        mode: Some(Mode::Dark),
        ..Local::default()
    };
    let say =
        || reads(|(): &(), t: &Reading<'_>| text(format!("{:?} {:?}", t.mode(), t.density())));
    let describe = move |(): &mut ()| {
        let compact = Local {
            density: Some(Density::Compact),
            ..Local::default()
        };
        column((
            say(),
            themed(dark.clone(), column((say(), themed(compact, say())))),
        ))
    };
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.set_theme(product(|p| p.mode = Mode::Light));
    assert_eq!(
        words(&root),
        ["Light Comfortable", "Dark Comfortable", "Dark Compact"]
    );
    root.take_changes();
    root.set_theme(product(|p| (p.mode, p.radius) = (Mode::Dark, 20.0)));
    root.take_changes();
    // Only the mode differs, and only outside is it not chosen already.
    root.set_theme(product(|p| (p.mode, p.radius) = (Mode::Light, 20.0)));
    let outer = root.element().expect("a screen");
    let first = root.tree().get(outer).expect("it lives").children()[0];
    let changed: Vec<_> = root.take_changes().into_iter().map(|(id, _)| id).collect();
    assert_eq!(changed, [outer, first]);
    root.set_theme(product(|p| {
        (p.mode, p.density) = (Mode::Light, Density::Compact);
    }));
    assert_eq!(
        words(&root),
        ["Light Compact", "Dark Compact", "Dark Compact"]
    );
}

#[test]
fn what_a_part_chose_itself_is_not_read_again_for_a_change_outside() {
    let ran = Rc::new(RefCell::new(0));
    let log = Rc::clone(&ran);
    let describe = move |(): &mut ()| {
        let dark = Local {
            mode: Some(Mode::Dark),
            ..Local::default()
        };
        let log = Rc::clone(&log);
        let reader = reads(move |(): &(), t: &Reading<'_>| {
            *log.borrow_mut() += 1;
            text(t.mode().as_str())
        });
        column((themed(dark, reader),))
    };
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.set_theme(product(|p| p.mode = Mode::Dark));
    root.set_theme(product(|p| p.mode = Mode::Light));
    assert_eq!((*ran.borrow(), words(&root)), (1, vec!["dark".to_owned()]));
}

/// A product can take movement and transparency away, and never give them back
/// to somebody who asked for less.
#[test]
fn no_part_overrules_the_person() {
    let everything = Local {
        reduce_motion: Some(false),
        reduced: Some(false),
        mode: Some(Mode::System),
        ..Local::default()
    };
    let person = SystemSettings {
        reduced_motion: Some(true),
        reduced_transparency: Some(true),
        scheme: Some(Scheme::Dark),
        ..SystemSettings::default()
    };
    let used = Theme::default().system(person).with(&everything);
    assert!(used.used().reduce_motion && used.used().reduced);
    assert_eq!(used.used().mode, Mode::Dark);
    // Once the person no longer asks, the part's own choice shows.
    let used = used.system(SystemSettings::default());
    assert!(!used.used().reduce_motion && !used.used().reduced);
}

/// Which of core's fallbacks somebody gets, and that a contrast theme's colours are new
/// paint when they change.
#[test]
fn a_person_s_settings_pick_the_fallback() {
    let accent = |much| Accent {
        red: much,
        green: much,
        blue: much,
    };
    let of = |canvas, text| {
        Some(Contrast {
            canvas: accent(canvas),
            text: accent(text),
        })
    };
    let asks = |change: fn(&mut SystemSettings), contrast| {
        let mut settings = SystemSettings {
            contrast,
            ..SystemSettings::default()
        };
        change(&mut settings);
        Theme::default().fidelity(Some(Tier::Lite)).system(settings)
    };
    let gets = |theme: &Theme| {
        let how = theme.resolution();
        (how.fallback(), how.fidelity())
    };
    let less = Some(Fallback::ReducedTransparency);
    let cases = [
        (asks(|_| {}, of(0.0, 1.0)), (None, Tier::Lite)),
        (
            asks(|s| s.reduced_transparency = Some(true), None),
            (less, Tier::Baseline),
        ),
        (
            asks(|s| s.more_contrast = Some(true), None),
            (less, Tier::Baseline),
        ),
        (
            asks(|s| s.forced_colours = Some(true), None),
            (less, Tier::Baseline),
        ),
        (
            asks(|s| s.forced_colours = Some(true), of(0.0, 1.0)),
            (Some(Fallback::ForcedColors), Tier::Baseline),
        ),
        (
            product(|p| p.reduced = true),
            (Some(Fallback::Opaque), Tier::Baseline),
        ),
        (Theme::default(), (None, Tier::Baseline)),
    ];
    for (theme, expected) in &cases {
        assert_eq!(gets(theme), *expected);
    }
    let black = asks(|s| s.forced_colours = Some(true), of(0.0, 1.0));
    let white = asks(|s| s.forced_colours = Some(true), of(1.0, 0.0));
    let differs = black.differs(&white);
    assert_eq!(differs, Axes::EFFECTS.and(Axes::SYSTEM));
    assert_eq!(black.differs(&black), Axes::NONE);
}

#[test]
fn a_choice_out_of_range_is_brought_into_it() {
    let with = |radius| {
        let local = Local {
            radius: Some(radius),
            ..Local::default()
        };
        Theme::default().with(&local).used().radius
    };
    assert_eq!((with(1.0e9), with(-3.0)), (28.0, 14.0));
    assert_eq!(with(f64::NAN), Theme::default().used().radius);
    for scale in [f64::NAN, f64::INFINITY, 0.0, -2.0] {
        let system = SystemSettings {
            text_scale: Some(scale),
            ..SystemSettings::default()
        };
        assert_eq!(Theme::default().system(system).text_scale(), 1.0);
    }
}

// ---------------------------------------------------------- against anew

#[derive(Debug, Clone, PartialEq)]
enum Desc {
    /// Says a word, and the axis it reads.
    Says(u64, usize),
    /// Reads an axis, and says it with what is inside.
    Reads(u64, usize, Box<Desc>),
    Part(Local, Box<Desc>),
    Group(Vec<Desc>),
}

fn view(desc: &Desc) -> AnyView<Desc> {
    match desc.clone() {
        Desc::Says(word, axis) => {
            reads(move |_: &Desc, t: &Reading<'_>| text(format!("{word} {}", READERS[axis].1(t))))
                .any()
        }
        Desc::Reads(word, axis, inside) => reads(move |_: &Desc, t: &Reading<'_>| {
            let said = READERS[axis].1(t);
            // What is inside knows what was read out here, without reading it.
            let carried = said.clone();
            let inner = reads(move |_: &Desc, _: &Reading<'_>| text(carried.clone()));
            column((text(format!("{word} {said}")), inner, view(&inside)))
        })
        .any(),
        Desc::Part(local, inside) => themed(local, view(&inside)).any(),
        Desc::Group(all) => column(all.iter().map(view).collect::<Vec<_>>()).any(),
    }
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        usize::try_from((z ^ (z >> 31)) % sides as u64).expect("a side")
    }

    fn local(&mut self) -> Local {
        Local {
            mode: [
                None,
                Some(Mode::Dark),
                Some(Mode::Light),
                Some(Mode::System),
            ][self.roll(4)],
            density: [None, Some(Density::Compact)][self.roll(2)],
            radius: [None, Some(16.0), Some(20.0)][self.roll(3)],
            reduce_motion: [None, Some(false), Some(true)][self.roll(3)],
            fidelity: [None, Some(Tier::Full)][self.roll(2)],
            ..Local::default()
        }
    }

    fn theme(&mut self) -> Theme {
        let person = SystemSettings {
            scheme: [None, Some(Scheme::Dark), Some(Scheme::Light)][self.roll(3)],
            reduced_motion: [None, Some(true)][self.roll(2)],
            text_scale: [None, Some(1.5)][self.roll(2)],
            ..SystemSettings::default()
        };
        let base = each_axis();
        let (_, theme) = &base[self.roll(base.len())];
        theme.clone().with(&self.local()).system(person)
    }

    fn desc(&mut self, deep: usize) -> Desc {
        let word = self.roll(3) as u64;
        let axis = self.roll(READERS.len());
        match self.roll(if deep == 0 { 1 } else { 5 }) {
            0 => Desc::Says(word, axis),
            1 => Desc::Reads(word, axis, Box::new(self.desc(deep - 1))),
            2 | 3 => Desc::Part(self.local(), Box::new(self.desc(deep - 1))),
            _ => Desc::Group((0..self.roll(4)).map(|_| self.desc(deep - 1)).collect()),
        }
    }

    fn near(&mut self, desc: &Desc) -> Desc {
        match desc {
            Desc::Group(all) if !all.is_empty() => {
                let mut all = all.clone();
                let at = self.roll(all.len());
                all[at] = self.near(&all[at]);
                Desc::Group(all)
            }
            Desc::Part(_, inside) if self.roll(2) == 0 => Desc::Part(self.local(), inside.clone()),
            Desc::Part(local, inside) => Desc::Part(local.clone(), Box::new(self.near(inside))),
            Desc::Reads(word, axis, inside) if self.roll(3) > 0 => {
                Desc::Reads(*word, *axis, Box::new(self.near(inside)))
            }
            _ => self.desc(2),
        }
    }
}

type Screen = Root<Desc, AnyView<Desc>, fn(&mut Desc) -> AnyView<Desc>>;

/// Each element, and the theme it is drawn with.
fn drawn(s: &Screen) -> Vec<(ElementId, Kind, Theme)> {
    let mut out = Vec::new();
    let mut waiting: Vec<_> = s.element().into_iter().collect();
    while let Some(id) = waiting.pop() {
        let e = s.tree().get(id).expect("it lives");
        out.push((id, e.kind().clone(), s.tree().theme(id).clone()));
        waiting.extend(e.children());
    }
    out
}

#[test]
fn whatever_changes_the_screen_is_as_if_made_anew() {
    for seed in 0..4000 {
        let mut dice = Dice(seed);
        let (mut desc, mut theme) = (dice.desc(5), dice.theme());
        let make = |desc: &Desc, theme: &Theme| -> Screen {
            let guard = Guard::new(OnPanic::Propagate);
            Root::with_theme(desc.clone(), |d| view(d), guard, theme.clone())
        };
        let mut s = make(&desc, &theme);
        s.take_changes();
        let mut before = drawn(&s);
        for step in 0..6 {
            if dice.roll(2) == 0 {
                theme = dice.theme();
                s.set_theme(theme.clone());
            } else {
                desc = dice.near(&desc);
                s.update(|d| *d = desc.clone());
            }
            let now = drawn(&s);
            let plain = |all: &[(ElementId, Kind, Theme)]| -> Vec<_> {
                all.iter()
                    .map(|(_, k, t)| (k.clone(), t.used().clone()))
                    .collect()
            };
            let anew = drawn(&make(&desc, &theme));
            assert_eq!(
                plain(&now),
                plain(&anew),
                "seed {seed}, step {step}: {desc:#?}"
            );
            // What is drawn with something else is told so.
            let told: HashMap<_, _> = s.take_changes().into_iter().collect();
            let was: HashMap<_, _> = before.iter().map(|(id, _, t)| (*id, t)).collect();
            for (id, _, theme) in &now {
                let seen = was.get(id).map(|t| theme.differs(t));
                if seen.is_some_and(|a| !a.is_none() && a != Axes::MOTION && a != Axes::SYSTEM)
                    && !seen.is_some_and(|a| a == Axes::MOTION.and(Axes::SYSTEM))
                {
                    assert!(told.contains_key(id), "seed {seed}, step {step}: {seen:?}");
                }
            }
            before = now;
        }
    }
}

#[test]
fn an_event_finds_its_view_inside_a_part_and_a_reader() {
    let describe = |_: &mut u32| {
        let button =
            reads(|n: &u32, _: &Reading<'_>| on_press(text(n.to_string()), |n: &mut u32| *n += 1));
        column((text("a"), themed(Local::default(), button)))
    };
    let mut root = Root::new(0, describe, Guard::new(OnPanic::Propagate));
    let outer = root.element().expect("a screen");
    let button = root.tree().get(outer).expect("it lives").children()[1];
    assert_eq!(root.send(button, ViewEvent::Press), EventOutcome::Handled);
    assert_eq!(
        (*root.state(), words(&root)),
        (1, vec!["a".into(), "1".into()])
    );
}

#[test]
fn a_theme_a_view_cannot_be_described_with_does_not_end_the_screen() {
    let describe = |(): &mut ()| {
        reads(|(): &(), t: &Reading<'_>| {
            assert!(t.mode() != Mode::Dark, "it has no dark");
            text("here")
        })
    };
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let mut root = Root::new((), describe, Guard::new(OnPanic::Contain));
    root.set_theme(product(|p| p.mode = Mode::Dark));
    let dark = words(&root);
    root.set_theme(product(|p| p.mode = Mode::Light));
    std::panic::set_hook(quiet);
    assert_eq!((dark, words(&root)), (Vec::new(), vec!["here".to_owned()]));
}

// --------------------------------------------------------------- the gate

/// Reads each axis by itself, changes to `theme`, and checks that exactly the
/// readers whose axis meets `changed` were described again, with the new
/// words, and that the same theme again is nothing new.
fn check_readers(changed: Axes, theme: &Theme, readers: &[(Axes, Read)]) -> Result<(), String> {
    let ran = Rc::new(RefCell::new(Vec::new()));
    let make = |log: Rc<RefCell<Vec<Axes>>>| {
        let readers = readers.to_vec();
        move |(): &mut ()| {
            let views: Vec<_> = readers
                .iter()
                .map(|(axis, read)| {
                    let (axis, read, log) = (*axis, *read, Rc::clone(&log));
                    reads(move |(): &(), t: &Reading<'_>| {
                        log.borrow_mut().push(axis);
                        text(read(t))
                    })
                })
                .collect();
            column(views).any()
        }
    };
    let mut root = Root::new((), make(Rc::clone(&ran)), Guard::new(OnPanic::Propagate));
    if ran.take().len() != readers.len() {
        return Err("not every reader was described on the first build".to_owned());
    }
    let before = words(&root);
    root.set_theme(theme.clone());
    let again = ran.take();
    if !again.iter().all(|axis| axis.meets(changed)) {
        return Err(format!("a reader outside {changed:?} was described again"));
    }
    let expected = readers
        .iter()
        .filter(|(axis, _)| axis.meets(changed))
        .count();
    if again.len() != expected {
        return Err(format!(
            "{changed:?}: {} readers described again, {expected} should be",
            again.len()
        ));
    }
    let after = words(&root);
    let fresh = Root::with_theme(
        (),
        make(Rc::new(RefCell::new(Vec::new()))),
        Guard::new(OnPanic::Propagate),
        theme.clone(),
    );
    if after != words(&fresh) {
        return Err(format!(
            "{changed:?}: described again does not equal made anew: {after:?} vs {:?}",
            words(&fresh)
        ));
    }
    for (at, (axis, _)) in readers.iter().enumerate() {
        let should = axis.meets(changed);
        if (before[at] != after[at]) != should {
            return Err(format!(
                "{changed:?}: reader {at} ({axis:?}) changed={}, should be {should}",
                before[at] != after[at]
            ));
        }
    }
    root.set_theme(theme.clone());
    if !ran.take().is_empty() {
        return Err("the same theme described readers again".to_owned());
    }
    Ok(())
}

/// What a change to an axis marks for redraw.
fn check_changes(axis: Axes, theme: &Theme) -> Result<(), String> {
    let paint = Change::PAINT;
    let mut root = Root::new(
        (),
        |()| column((text("a"),)),
        Guard::new(OnPanic::Propagate),
    );
    root.take_changes();
    root.set_theme(theme.clone());
    let place = Axes::DENSITY
        .and(Axes::FONT)
        .and(Axes::TEXT_SCALE)
        .and(Axes::DIRECTION);
    let changes = root.take_changes();
    if axis.meets(place) {
        if changes.len() == 2 && changes.iter().all(|(_, c)| *c == Change::ALL) {
            Ok(())
        } else {
            Err(format!(
                "{axis:?} did not mark layout and paint: {changes:?}"
            ))
        }
    } else if axis == Axes::MOTION || axis == Axes::SYSTEM {
        if changes.is_empty() {
            Ok(())
        } else {
            Err(format!("{axis:?} marked changes: {changes:?}"))
        }
    } else if changes.len() == 2 && changes.iter().all(|(_, c)| *c == paint) {
        Ok(())
    } else {
        Err(format!("{axis:?} did not mark paint alone: {changes:?}"))
    }
}

/// One axis, its theme and every reader.
fn check_axis(axis: Axes, theme: &Theme) -> Result<(), String> {
    let differs = theme.differs(&Theme::default());
    if differs != axis {
        return Err(format!("theme for {axis:?} differs in {differs:?}"));
    }
    check_readers(axis, theme, &READERS)?;
    check_changes(axis, theme)
}

/// A part that chose a mode keeps it when the theme outside changes it.
fn check_part_scope(local: Local) -> Result<(), String> {
    let ran = Rc::new(RefCell::new(0));
    let log = Rc::clone(&ran);
    let describe = move |(): &mut ()| {
        let log = Rc::clone(&log);
        let reader = reads(move |(): &(), t: &Reading<'_>| {
            *log.borrow_mut() += 1;
            text(t.mode().as_str())
        });
        column((themed(local.clone(), reader),))
    };
    let mut root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    root.set_theme(product(|p| p.mode = Mode::Dark));
    root.set_theme(product(|p| p.mode = Mode::Light));
    let said = words(&root);
    if *ran.borrow() != 1 || said != vec!["dark".to_owned()] {
        return Err(format!(
            "the part was described {} times and says {said:?}",
            *ran.borrow()
        ));
    }
    Ok(())
}

/// A part cannot give movement or transparency back to a person who asked for
/// less, and gives them back once the person no longer asks.
fn check_person_precedence() -> Result<(), String> {
    let everything = Local {
        reduce_motion: Some(false),
        reduced: Some(false),
        mode: Some(Mode::System),
        ..Local::default()
    };
    let person = SystemSettings {
        reduced_motion: Some(true),
        reduced_transparency: Some(true),
        scheme: Some(Scheme::Dark),
        ..SystemSettings::default()
    };
    let used = Theme::default().system(person).with(&everything);
    if !(used.used().reduce_motion && used.used().reduced) {
        return Err("a part gave movement or transparency back".to_owned());
    }
    if used.used().mode != Mode::Dark {
        return Err("the person's dark scheme was not kept".to_owned());
    }
    let after = used.system(SystemSettings::default());
    if after.used().reduce_motion || after.used().reduced {
        return Err("the part's own choice did not show once the person stopped asking".to_owned());
    }
    Ok(())
}

/// Each axis changes what it should and nothing else, per scope; and planted
/// mistakes in an axis, a reader and a part are found.
#[test]
fn a_part_previews_its_own_direction_and_text_size() {
    let local = Local {
        right_to_left: Some(true),
        text_scale: Some(2.0),
        ..Local::default()
    };
    let base = Theme::default();
    let part = base.with(&local);
    assert_eq!(base.differs(&part), Axes::DIRECTION.and(Axes::TEXT_SCALE));
    assert!(part.reads_right_to_left());
    assert_eq!(part.text_scale(), 2.0);
    let describe = move |(): &mut ()| {
        let local = local.clone();
        themed(
            local,
            reads(|(): &(), t: &Reading<'_>| {
                text(format!("{} {}", t.right_to_left(), t.text_scale()))
            }),
        )
        .any()
    };
    let root = Root::new((), describe, Guard::new(OnPanic::Propagate));
    assert_eq!(words(&root), vec!["true 2".to_owned()]);
}

#[test]
fn verify_theme() {
    for (axis, theme) in each_axis() {
        if let Err(why) = check_axis(axis, &theme) {
            panic!("{axis:?}: {why}");
        }
    }
    check_person_precedence().expect("the person's settings win");

    // Planted: a theme labelled one axis that differs in another.
    let wrong = Theme::default().right_to_left(true);
    assert!(
        check_axis(Axes::PALETTE, &wrong).is_err(),
        "a planted axis mismatch was not found"
    );
    // Planted: a reader that claims an axis and reads another.
    let mode = each_axis()
        .into_iter()
        .find(|(axis, _)| *axis == Axes::MODE)
        .expect("a mode theme")
        .1;
    let mut lying = READERS.to_vec();
    let at = lying
        .iter()
        .position(|(axis, _)| *axis == Axes::MODE)
        .expect("a mode reader");
    lying[at] = (Axes::MODE, |t| format!("{:?}", t.radius()));
    assert!(
        check_readers(Axes::MODE, &mode, &lying).is_err(),
        "a planted reader was not found"
    );
    // Planted: a reader that reads mode but says palette.
    let mut mislabelled = READERS.to_vec();
    let at = mislabelled
        .iter()
        .position(|(axis, _)| *axis == Axes::PALETTE)
        .expect("a palette reader");
    mislabelled[at] = (Axes::PALETTE, |t| format!("{:?}", t.mode()));
    assert!(
        check_readers(Axes::MODE, &mode, &mislabelled).is_err(),
        "a mislabelled reader was not found"
    );
    // Planted: a part that did not choose its own mode, so an outer change
    // describes it again.
    let dark = Local {
        mode: Some(Mode::Dark),
        ..Local::default()
    };
    check_part_scope(dark).expect("a part keeps what it chose");
    assert!(
        check_part_scope(Local::default()).is_err(),
        "a planted scope defect was not found"
    );
    // Planted change: a theme whose change marks the wrong work.
    let direction = Theme::default().right_to_left(true);
    assert!(
        check_changes(Axes::PALETTE, &direction).is_err(),
        "a planted change mark was not found"
    );
    println!("verify-theme: every axis changes what it should and nothing else, per scope");
}
