//! Rules that hold for any words in any room.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    reason = "a test may fail loudly"
)]

mod common;

use std::num::NonZeroU32;

use common::{Dice, fonts, style};
use icu_segmenter::GraphemeClusterSegmenter;
use prismata_core::js::{JsValue, to_js_string};
use prismata_core::preferences::{Density, Preferences};
use prismata_text::{Align, Block, Family, Fonts, Room, Setting, Step, Style, Type, Weight, Wrap};

/// A letter's worth of single precision.
const NEAR: f64 = 0.05;

fn random_style(dice: &mut Dice, wrap: Wrap) -> Style {
    Style::new(
        Type {
            wrap,
            align: dice.of(&[Align::Start, Align::Centre, Align::End]),
            tabular: dice.roll(4) == 0,
            ..Type::of(dice.of(&Step::ALL))
        },
        &Setting {
            density: dice.of(&[Density::Comfortable, Density::Compact]),
            scale: dice.of(&[0.85, 1.0, 1.0, 1.3, 2.0]),
            right_to_left: dice.roll(2) == 0,
            ..Setting::default()
        },
    )
}

fn letters(words: &str) -> Vec<usize> {
    GraphemeClusterSegmenter::new().segment_str(words).collect()
}

/// Every byte is on one line, in order, and every line is inside the block.
fn whole(block: &Block, room: Option<f64>, why: &str) {
    let mut at = 0;
    let mut foot = 0.0;
    for line in block.lines() {
        assert_eq!(line.text.start, at, "{why}");
        at = line.text.end;
        assert!((line.area.y - foot).abs() < NEAR, "{why}");
        foot = line.area.y + line.area.height;
        assert!(line.baseline > line.area.y && line.baseline < foot, "{why}");
        if room.is_none() {
            assert!(line.area.x > -NEAR, "{why}: {line:?}");
        }
        if let Some(wide) = room {
            let letters = letters(block.shown()[line.text.clone()].trim_end()).len() - 1;
            // One letter that is wider than its room is all that may be.
            let one = letters == 1;
            let inside = line.area.x > -NEAR && line.area.x + line.area.width < wide + NEAR;
            assert!(inside || one, "{why}: {line:?}");
        }
    }
    assert_eq!(at, block.shown().len(), "{why}");
    assert!((foot - block.height()).abs() < NEAR, "{why}");
}

#[test]
fn any_words_keep_to_their_room() {
    let fonts = fonts();
    let mut dice = Dice(1);
    for round in 0..1500 {
        let words = dice.words(12);
        let style = random_style(&mut dice, Wrap::Fill);
        let why = format!("{round}: {words:?} {style:?}");

        let widest = fonts.block(&words, &style, Room::Widest);
        whole(&widest, None, &why);
        let newlines = words.matches('\n').count();
        assert_eq!(widest.lines().count(), newlines + 1, "{why}");

        // Given the width it asked for, it breaks nowhere else.
        let again = fonts.block(&words, &style, Room::Within(widest.width()));
        assert_eq!(again.lines().count(), newlines + 1, "{why}");

        let narrowest = fonts.block(&words, &style, Room::Narrowest);
        whole(&narrowest, None, &why);
        // No word is broken while there is another way.
        for line in narrowest.lines().skip(1) {
            let before = words[..line.text.start].chars().next_back().unwrap();
            let after = words[line.text.start..].chars().next();
            let inside =
                before.is_ascii_alphabetic() && after.is_some_and(|c| c.is_ascii_alphabetic());
            assert!(!inside, "{why}: broken at {}", line.text.start);
        }

        let room = 20.0 + dice.roll(400) as f64;
        let block = fonts.block(&words, &style, Room::Within(room));
        whole(&block, Some(room), &why);
        assert_eq!(block.shown(), words);
        assert_eq!(block.cut(), None);
        for other in [&narrowest, &block] {
            assert!((other.above() - widest.above()).abs() < NEAR, "{why}");
            assert!((other.below() - widest.below()).abs() < NEAR, "{why}");
        }
    }
}

#[test]
fn a_cut_text_shows_all_there_is_room_for() {
    let fonts = fonts();
    let mut dice = Dice(2);
    let mut cut = 0;
    for round in 0..600 {
        let words = dice.words(14);
        let lines = 1 + dice.roll(3);
        let mut style = random_style(&mut dice, dice_wrap(round));
        let kind = Type {
            lines: NonZeroU32::new(u32::try_from(lines).unwrap()),
            ..style.kind()
        };
        style = Style::new(kind, &Setting::default());
        let room = 40.0 + dice.roll(260) as f64;
        let why = format!("{round}: {words:?} in {room}, {lines} lines");
        let block = fonts.block(&words, &style, Room::Within(room));
        let Some(kept) = block.cut() else {
            assert_eq!(block.shown(), words, "{why}");
            assert!(block.lines().count() <= lines, "{why}");
            continue;
        };
        cut += 1;
        let places = letters(&words);
        assert!(places.contains(&kept), "{why}: half a letter");
        assert!(!words[..kept].ends_with(char::is_whitespace), "{why}");
        assert_eq!(block.shown(), format!("{}…", &words[..kept]), "{why}");
        if kept > 0 {
            assert!(block.lines().count() <= lines, "{why}");
        }
        // One letter more would not have fitted.
        let next = places
            .iter()
            .find(|p| **p > kept && !words[kept..**p].trim().is_empty());
        if let Some(next) = next {
            let more = format!("{}…", words[..*next].trim_end());
            let plain = Style::new(
                Type {
                    lines: None,
                    ..kind
                },
                &Setting::default(),
            );
            let more = fonts.block(&more, &plain, Room::Within(room));
            assert!(more.lines().count() > lines, "{why}: {}", more.shown());
        }
    }
    assert!(cut > 200, "{cut}");
}

fn dice_wrap(round: usize) -> Wrap {
    if round.is_multiple_of(3) {
        Wrap::Balance
    } else {
        Wrap::Fill
    }
}

#[test]
fn balanced_lines_are_as_many_and_no_wider() {
    let fonts = fonts();
    let mut dice = Dice(3);
    let mut better = 0;
    for round in 0..500 {
        let words = dice.words(12);
        let seed = dice.0;
        let fill = random_style(&mut dice, Wrap::Fill);
        let balance = random_style(&mut Dice(seed), Wrap::Balance);
        let room = 60.0 + dice.roll(400) as f64;
        let why = format!("{round}: {words:?} {fill:?}");
        let a = fonts.block(&words, &fill, Room::Within(room));
        let b = fonts.block(&words, &balance, Room::Within(room));
        whole(&b, Some(room), &why);
        assert_eq!(a.lines().count(), b.lines().count(), "{why}");
        assert!(b.width() < a.width() + NEAR, "{why}");
        better += usize::from(b.width() < a.width() - 4.0);
        // They keep to the same edge, or to the same middle.
        if a.lines().count() > 1 {
            let first = |block: &Block| block.lines().next().unwrap().area;
            let (a, b) = (first(&a), first(&b));
            let left = b.x - a.x;
            let right = b.x + b.width - a.x - a.width;
            let apart = match balance.kind().align {
                Align::Centre => f64::midpoint(left, right).abs(),
                _ => left.abs().min(right.abs()),
            };
            assert!(apart < 1.0, "{why}");
        }
    }
    assert!(better > 100, "{better}");
}

#[test]
fn every_baseline_is_on_a_whole_pixel_and_no_letter_leaves_its_place() {
    let fonts = fonts();
    let mut dice = Dice(4);
    for _ in 0..200 {
        let words = dice.words(10);
        let style = random_style(&mut dice, Wrap::Fill);
        let block = fonts.block(&words, &style, Room::Within(200.0));
        let at = (dice.roll(900) as f64 / 7.0, dice.roll(900) as f64 / 7.0);
        let one = fonts.runs(&block, at, 1.0);
        for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 2.625, 3.0] {
            let runs = fonts.runs(&block, at, scale);
            assert_eq!(runs.len(), one.len());
            for (run, plain) in runs.iter().zip(&one) {
                assert_eq!(run.face, plain.face);
                assert!((f64::from(run.size) - f64::from(plain.size) * scale).abs() < 0.001);
                for (g, p) in run.glyphs.iter().zip(&plain.glyphs) {
                    assert_eq!(g.id, p.id);
                    let x = f64::from(p.x) * scale;
                    assert!((f64::from(g.x) - x).abs() < 0.01, "{} {x}", g.x);
                    // No more than half a pixel, and half of one at 100 %.
                    let y = f64::from(p.y) * scale;
                    assert!((f64::from(g.y) - y).abs() <= 0.5 + 0.5 * scale + 0.01);
                }
                if words.is_ascii() {
                    assert!(run.glyphs.iter().all(|g| g.y.fract() == 0.0));
                }
            }
        }
    }
}

#[test]
fn a_step_is_cores_size_leading_and_weight() {
    // Core's own resolver says what each step is, in the web's units.
    for density in [Density::Comfortable, Density::Compact] {
        let preferences = Preferences {
            density,
            ..Preferences::defaults()
        };
        let mode = JsValue::String("light".to_owned());
        let resolved = prismata_core::resolver::resolve(&preferences.to_js(), &mode).unwrap();
        let number = |name: &str| -> f64 {
            let (_, value) = resolved.iter().find(|(n, _)| n == name).unwrap();
            let text = to_js_string(value);
            text.trim_end_matches(|c: char| c.is_ascii_alphabetic())
                .parse()
                .unwrap()
        };
        let fonts = fonts();
        for step in Step::ALL {
            if step == Step::Label {
                continue;
            }
            let style = Style::new(
                Type::of(step),
                &Setting {
                    density,
                    ..Setting::default()
                },
            );
            let name = step.name();
            let size = number(&format!("--pr-text-{name}-size"));
            assert!((style.size() - size).abs() < 0.006, "{name}");
            let leading = number(&format!("--pr-text-{name}-leading"));
            let two = fonts.block("H\nH", &style, Room::Widest);
            assert!((two.height() - 2.0 * leading * size).abs() < NEAR, "{name}");
            let tracking = number(&format!("--pr-text-{name}-tracking"));
            let wide = |words| fonts.block(words, &style, Room::Widest).width();
            // Ten more letters bring ten more spaces.
            let plain = Style::new(
                Type {
                    weight: Some(step.weight()),
                    ..Type::of(Step::Body)
                },
                &Setting {
                    scale: size / 16.0,
                    ..Setting::default()
                },
            );
            let untracked = |words| fonts.block(words, &plain, Room::Widest).width();
            let spaces =
                (wide("HHHHHHHHHHH") - wide("H")) - (untracked("HHHHHHHHHHH") - untracked("H"));
            assert!(
                (spaces - 10.0 * tracking * size).abs() < NEAR,
                "{name}: {spaces}"
            );
        }
    }
}

#[test]
fn core_weighs_labels_and_headings() {
    assert_eq!(Weight::Label.value(), 750.0);
    let fonts = fonts();
    let face = |weight| {
        let kind = Type {
            weight: Some(weight),
            ..Type::default()
        };
        let block = fonts.block("Aa", &Style::new(kind, &Setting::default()), Room::Widest);
        let runs = fonts.runs(&block, (0.0, 0.0), 1.0);
        assert!(!runs[0].embolden, "Manrope has every weight core asks for");
        fonts.face(runs[0].face).unwrap().coords()[0]
    };
    let all = [
        Weight::Body,
        Weight::Subheading,
        Weight::Heading,
        Weight::Label,
    ]
    .map(face);
    assert!(all.is_sorted_by(|a, b| a < b), "{all:?}");
    assert!(all[0] > 0, "0 is Manrope's own default, ExtraLight");
}

#[test]
fn letters_that_join_are_not_pulled_apart_or_together() {
    let fonts = fonts();
    let wide = |words, step| fonts.block(words, &style(step), Room::Widest).width();
    // Core sets display text at -0.055 em. Arabic letters are one stroke, and
    // are as far apart as the face has them, in proportion to their size.
    let per_size = |words, step| wide(words, step) / style(step).size();
    let (large, plain) = (
        per_size("الإعدادات", Step::Display),
        per_size("الإعدادات", Step::Body),
    );
    assert!((large - plain).abs() < 0.005, "{large} {plain}");
    // Beside Latin letters, only the Latin ones are drawn together.
    assert!(per_size("Settings", Step::Display) < per_size("Settings", Step::Body));
}

#[test]
fn figures_take_the_persons_direction_and_words_their_own() {
    let fonts = fonts();
    let set = |words: &str, right_to_left| {
        let setting = Setting {
            right_to_left,
            ..Setting::default()
        };
        fonts.block(
            words,
            &Style::new(Type::default(), &setting),
            Room::Within(300.0),
        )
    };
    assert!(!set("Save", true).is_right_to_left());
    assert!(set("حفظ", false).is_right_to_left());
    assert!(set("12:30 – 14:00", true).is_right_to_left());
    assert!(!set("12:30 – 14:00", false).is_right_to_left());
    // Both keep to the edge the person starts at.
    for words in ["Save", "حفظ"] {
        let line = set(words, true).lines().next().unwrap().area;
        assert!(
            (line.x + line.width - 300.0).abs() < NEAR,
            "{words}: {line:?}"
        );
        assert!(set(words, false).lines().next().unwrap().area.x.abs() < NEAR);
    }
}

#[test]
fn tabular_figures_are_all_as_wide() {
    let fonts = fonts();
    let wide = |words: &str, tabular| {
        let kind = Type {
            tabular,
            ..Type::default()
        };
        fonts
            .block(words, &Style::new(kind, &Setting::default()), Room::Widest)
            .width()
    };
    assert!((wide("1111", true) - wide("8888", true)).abs() < 0.001);
    assert!(wide("1111", false) < wide("8888", false) - 1.0);
}

#[test]
fn words_that_stay_on_one_line_do() {
    let fonts = fonts();
    let kind = Type {
        wrap: Wrap::Never,
        ..Type::default()
    };
    let one = Style::new(kind, &Setting::default());
    let block = fonts.block("Settings and Bluetooth", &one, Room::Within(40.0));
    assert_eq!(block.lines().count(), 1);
    let many = fonts.block(
        "Settings and Bluetooth",
        &style(Step::Body),
        Room::Within(40.0),
    );
    assert!(many.lines().count() > 2);
}

#[test]
fn no_words_and_no_room_and_no_font_are_all_answered() {
    let fonts = fonts();
    let empty = fonts.block("", &style(Step::Body), Room::Widest);
    assert_eq!(empty.width(), 0.0);
    assert!((empty.height() - 25.6).abs() < NEAR, "{}", empty.height());
    for room in [0.0, -5.0, f64::NAN, f64::INFINITY] {
        let block = fonts.block("Save it", &style(Step::Body), Room::Within(room));
        whole(&block, None, &format!("{room}"));
    }
    let cut = Type {
        lines: NonZeroU32::new(1),
        ..Type::default()
    };
    let none = fonts.block(
        "Save it",
        &Style::new(cut, &Setting::default()),
        Room::Within(0.0),
    );
    assert_eq!((none.shown(), none.cut()), ("…", Some(0)));
    let least = fonts.block(
        "Save it",
        &Style::new(cut, &Setting::default()),
        Room::Narrowest,
    );
    assert_eq!(
        least.shown(),
        "…",
        "one that may be cut is as narrow as that"
    );
    assert_eq!(fonts.add(b"not a font".to_vec()), Vec::<String>::new());
    for scale in [f64::NAN, 0.0, -1.0, f64::INFINITY] {
        let setting = Setting {
            scale,
            ..Setting::default()
        };
        assert_eq!(Style::new(Type::default(), &setting).size(), 16.0);
    }
}

#[test]
fn the_systems_fonts_draw_what_manrope_cannot() {
    let fonts = Fonts::new();
    // What every machine that runs this has a face for. A bare Linux runner
    // may have none, and says so by drawing nothing of its own.
    let faces = |words: &str, family| {
        let setting = Setting {
            family,
            ..Setting::default()
        };
        let block = fonts.block(words, &Style::new(Type::default(), &setting), Room::Widest);
        fonts.runs(&block, (0.0, 0.0), 1.0)
    };
    let latin = faces("Save", Family::Manrope);
    let greek_and_more = faces("Save 設定 الإعدادات ไทย हिन्दी 🙂", Family::Manrope);
    assert_eq!(latin[0].face, greek_and_more[0].face);
    if cfg!(any(target_os = "macos", target_os = "windows")) {
        let missing = greek_and_more
            .iter()
            .flat_map(|r| &r.glyphs)
            .filter(|g| g.id == 0);
        assert_eq!(missing.count(), 0);
        assert_ne!(faces("Save", Family::System)[0].face, latin[0].face);
    }
}

#[test]
fn the_room_above_is_to_the_capitals_and_the_room_below_to_their_foot() {
    let fonts = fonts();
    // Manrope's own numbers, in 2000ths of its size (`OS/2`, `hhea`).
    let (capital, up, down) = (0.72, 1.066, 0.3);
    for step in Step::ALL {
        let style = style(step);
        for words in ["Save", "gap", "حفظ"] {
            let block = fonts.block(words, &style, Room::Widest);
            let size = style.size();
            // As much of a line's extra height is above its letters as below.
            let extra = (block.height() - (up + down) * size) / 2.0;
            let foot = extra + up * size;
            assert!(
                (block.above() - (foot - capital * size)).abs() < 0.02 * size,
                "{step:?}"
            );
            assert!(
                (block.below() - (extra + down * size)).abs() < 0.02 * size,
                "{step:?}"
            );
            // And a line is as tall as core says for its step.
            assert!((block.height() - style.line()).abs() < 0.01, "{step:?}");
        }
    }
}

#[test]
fn a_text_is_the_same_whenever_it_is_asked_for() {
    let fonts = Fonts::bundled();
    let body = style(Step::Body);
    let wide = |words: &str| fonts.block(words, &body, Room::Widest).width();
    let (first, arabic) = (wide("Settings"), wide("حفظ"));
    // More than are kept, and then more again.
    for n in 0..2500 {
        assert!(wide(&n.to_string()) > 0.0);
    }
    assert_eq!(wide("Settings"), first);
    // A font that comes later draws what was an empty box before.
    fonts.add(common::ARABIC.to_vec());
    assert_ne!(wide("حفظ"), arabic);
}
