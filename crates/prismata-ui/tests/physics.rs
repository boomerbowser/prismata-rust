//! Scrolling, held against what each system's own view did (S-09 §6). The
//! recordings are in `recorded/`: every frame, as the system drew it.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::float_cmp,
    reason = "tests fail loudly"
)]

use std::time::Duration;

use prismata_ui::physics::{Feel, Glide, Rebound, Trail, stretch_reads};

const IOS: &str = include_str!("recorded/ios.txt");
const MAC: &str = include_str!("recorded/mac.txt");
const ANDROID: &str = include_str!("recorded/android.txt");

fn after(seconds: f64) -> Duration {
    Duration::from_secs_f64(seconds.max(0.0))
}

fn numbers(line: &str) -> Vec<f64> {
    let words = line.split_whitespace();
    words.filter_map(|w| w.parse().ok()).collect()
}

/// The largest difference from the frames. When the finger left is the one
/// thing a view does not say, so the nearest is looked for, by the millisecond.
fn worst(frames: &[(f64, f64)], late: std::ops::Range<i32>, at: impl Fn(Duration) -> f64) -> f64 {
    let tell = |late: i32| {
        let from = frames[0].0 + f64::from(late) / 1000.0;
        let off = frames.iter().map(|(t, y)| (at(after(t - from)) - y).abs());
        off.fold(0.0, f64::max)
    };
    late.map(tell).fold(f64::INFINITY, f64::min)
}

/// The frames that came when they should. The simulator stalled now and then,
/// once for 0.6 seconds, and what it drew next was where it had meant to be.
fn on_time(frames: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let pairs = frames.windows(2).filter(|w| w[1].0 - w[0].0 < 0.025);
    pairs.map(|w| w[1]).collect()
}

struct Release {
    fast: bool,
    from: f64,
    speed: f64,
    ends: f64,
    frames: Vec<(f64, f64)>,
}

fn releases() -> Vec<Release> {
    let mut all: Vec<Release> = Vec::new();
    for line in IOS.lines().skip(2) {
        let n = numbers(line);
        if line.starts_with("release") {
            all.push(Release {
                fast: n[0] < 0.995,
                from: n[1],
                speed: n[2],
                ends: n[3],
                frames: Vec::new(),
            });
        } else {
            let last = all.last_mut().expect("a release first");
            last.frames.push((n[0], n[1]));
        }
    }
    all
}

/// Within 2 points of the iPhone's own, frame by frame, but for the one case
/// S-09 names.
#[test]
fn an_iphone_glides_and_comes_back_as_its_own_view_does() {
    let (mut glides, mut rebounds) = (0, 0);
    for r in releases() {
        if r.speed == 0.0 {
            continue;
        }
        let told = format!("from {} at {}", r.from, r.speed);
        let glide = Glide::new(Feel::Ios, r.speed, r.fast).expect("fast enough");
        let ends = r.from + glide.far();
        if r.from >= 0.0 && ends >= 0.0 {
            glides += 1;
            assert!((ends - r.ends).abs() < 0.4, "{told}: ends at {ends}");
            let frames = on_time(&r.frames[1..]);
            let off = worst(&frames, -140..140, |t| r.from + glide.at(t));
            assert!(off < 2.0, "{told}: off by {off}");
            continue;
        }
        rebounds += 1;
        // Into the edge, or let go past it. Down is less than nothing here.
        let (past, speed) = if r.from < 0.0 {
            (-r.from, -r.speed)
        } else {
            let hit = glide.when(r.from, Duration::from_secs(5));
            (0.0, -glide.speed(hit))
        };
        let back = Rebound::new(Feel::Ios, past, speed).expect("it moves");
        let past: Vec<_> = r
            .frames
            .iter()
            .filter(|f| f.1 < 0.0)
            .skip(1)
            .copied()
            .collect();
        let off = worst(&past, -140..140, |t| -back.at(t));
        let most = if r.from < -200.0 { 4.9 } else { 1.8 };
        assert!(off < most, "{told}: off by {off}");
    }
    assert_eq!((glides, rebounds), (5, 5));
}

#[test]
fn a_mac_gives_and_comes_back_as_its_own_view_does() {
    let of = |what: &str| -> Vec<(f64, f64)> {
        let lines = MAC.lines().filter(|l| l.starts_with(what));
        lines.map(numbers).map(|n| (n[0], n[1])).collect()
    };
    for (pulled, past) in of("pull") {
        let ours = Feel::Mac.band(pulled, 800.0);
        assert!((ours - past).abs() < 0.7, "{pulled}: {ours}, not {past}");
        if past > 0.0 {
            let again = Feel::Mac.band(Feel::Mac.pulled(past, 800.0), 800.0);
            assert!((again - past).abs() < 1e-9);
        }
    }
    // The reader stalled once, near a twentieth of a second (S-09).
    let back = of("back");
    let back: Vec<_> = back
        .windows(2)
        .filter(|w| w[1].1 != w[0].1)
        .map(|w| w[1])
        .collect();
    let back: Vec<_> = back
        .into_iter()
        .filter(|f| f.1 > 0.0 && f.0 > 0.06)
        .collect();
    let ours = Rebound::new(Feel::Mac, back[0].1, 0.0).expect("it moves");
    let off = worst(&back, 0..1, |t| ours.at(t));
    assert!(off < 1.8, "off by {off}");
}

#[test]
fn android_glides_and_stretches_as_its_own_do() {
    let mut cases: Vec<(String, Vec<(f64, f64)>)> = Vec::new();
    for line in ANDROID.lines().skip(1) {
        if line.starts_with("start") {
            cases.push((line.to_owned(), Vec::new()));
        } else if line.starts_with("go") {
            let told = &mut cases.last_mut().expect("a case").0;
            told.push(' ');
            told.push_str(line);
        } else {
            let n = numbers(line);
            cases
                .last_mut()
                .expect("a case")
                .1
                .push((n[0] / 1000.0, n[1]));
        }
    }
    let feel = Feel::Android { density: 3.5 };
    let mut seen = 0;
    for (told, frames) in &cases {
        let word = |name: &str| {
            let found = told.split_whitespace().find_map(|w| w.strip_prefix(name));
            found.and_then(|v| v.parse::<f64>().ok())
        };
        let value = word("value=").expect("a value");
        let Some(went) = word("t=") else {
            continue;
        };
        seen += 1;
        let went = went / 1000.0;
        if told.contains("mode=fling") {
            let glide = Glide::new(feel, value / 3.5, false).expect("fast enough");
            let ends = word("final=").expect("an end");
            assert!((glide.far() * 3.5 - ends).abs() < 1.1, "{told}");
            for (t, y) in frames {
                let off = glide.at(after(t - went)) * 3.5 - y;
                assert!(off.abs() < 1.5, "{told}: off by {off} at {t}");
            }
            continue;
        }
        let ours = if told.contains("mode=release") {
            Rebound::new(feel, word("distance=").expect("a distance"), 0.0)
        } else {
            Rebound::into(feel, value, 3120.0)
        };
        let ours = ours.expect("it moves");
        // It is read before a frame's step, and so a frame behind.
        let frames: Vec<_> = frames.iter().filter(|f| f.0 > went).copied().collect();
        let off = (4..21).map(|late| {
            let from = went + f64::from(late) / 1000.0;
            let off = frames
                .iter()
                .map(|(t, d)| (ours.at(after(t - from)) - d).abs());
            off.fold(0.0, f64::max)
        });
        let off = off.fold(f64::INFINITY, f64::min);
        let most = match value {
            v if v > 10_000.0 => 0.14,
            v if v > 2_000.0 => 0.05,
            _ => 0.01,
        };
        assert!(off < most, "{told}: off by {off}");
    }
    assert_eq!(seen, 9);
}

#[test]
fn every_curve_is_whole_and_ends() {
    let feels = [
        Feel::Ios,
        Feel::Mac,
        Feel::Android { density: 1.0 },
        Feel::Android { density: 3.5 },
        Feel::Desktop,
        Feel::Room,
    ];
    let tick = Duration::from_micros(500);
    for feel in feels {
        for speed in [
            -20_000.0,
            -900.0,
            -60.0,
            0.0,
            5.0,
            60.0,
            900.0,
            7_999.0,
            f64::NAN,
        ] {
            let glide = Glide::new(feel, speed, false);
            let own = matches!(feel, Feel::Ios | Feel::Android { .. });
            assert_eq!(
                glide.is_some(),
                own && speed.abs() >= 50.0,
                "{feel:?} {speed}"
            );
            let Some(glide) = glide else { continue };
            let (mut t, mut was) = (Duration::ZERO, 0.0);
            while !glide.is_over(t) {
                t += tick;
                let now = glide.at(t);
                // Its speed is the slope of where it is.
                let slope = (now - was) / tick.as_secs_f64();
                let speed = glide.speed(t.checked_sub(tick / 2).expect("later"));
                let near = speed.abs() * 0.02 + 12.0;
                assert!(
                    (slope - speed).abs() < near,
                    "{feel:?}: {slope}, not {speed}"
                );
                assert!(now.abs() >= was.abs(), "it never turns");
                was = now;
                assert!(t < Duration::from_secs(20), "{feel:?} {speed} never ends");
            }
            assert!((was - glide.far()).abs() < 1e-9);
            let half = glide.when(glide.far() / 2.0, t);
            assert!((glide.at(half) - glide.far() / 2.0).abs() < 1e-4);
        }
        for (past, speed) in [(100.0, 0.0), (0.0, 3_000.0), (-40.0, 500.0), (0.0, 0.0)] {
            let share = matches!(feel, Feel::Android { .. });
            let by = if share { 0.01 } else { 1.0 };
            let Some(back) = Rebound::new(feel, past * by, speed * by) else {
                assert!(matches!(feel, Feel::Desktop | Feel::Room) || past == speed);
                continue;
            };
            let mut t = Duration::ZERO;
            while !back.is_over(t, 0.25 * by) {
                t += tick;
                assert!(
                    !share || back.at(t).abs() <= 1.0 + 1e-6,
                    "past full stretch"
                );
                assert!(t < Duration::from_secs(3), "{feel:?} {past} {speed}");
            }
        }
        // What is pulled past the end follows, ever less, and never leaves.
        let mut was = 0.0;
        for pulled in 1..2_000 {
            let past = feel.band(f64::from(pulled), 600.0);
            assert!((was..600.0).contains(&past));
            assert_eq!(
                past > 0.0,
                feel.pulls() && (feel != Feel::Mac || pulled > 28)
            );
            let back = feel.band(-f64::from(pulled), 600.0);
            assert!((back + past).abs() < 1e-12);
            was = past;
        }
    }
    let droid = Feel::Android { density: 2.0 };
    assert!((droid.stretched(1.0) - 1.0).abs() < 0.001);
    for at in [0.0, 0.3, 1.0] {
        assert!((stretch_reads(at, 0.0) - at).abs() < 1e-12);
    }
}

#[test]
fn a_finger_leaves_as_fast_as_it_went() {
    let mut trail = Trail::default();
    assert_eq!(trail.speed(Duration::ZERO), (0.0, 0.0));
    let ms = Duration::from_millis;
    for i in 0..30_u32 {
        // It speeds up at the end, and only that counts.
        let down = if i < 15 { 0.0 } else { f64::from(i - 15) * 8.0 };
        trail.add(ms(u64::from(i) * 8), f64::from(i), down);
    }
    let (across, down) = trail.speed(ms(29 * 8 + 5));
    assert!((across - 125.0).abs() < 1e-6 && (down - 1000.0).abs() < 1e-6);
    assert_eq!(trail.speed(ms(29 * 8 + 60)), (0.0, 0.0), "it had stopped");
}
