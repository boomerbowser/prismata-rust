//! What design 03 promises of the engine, on core's own 66 springs (brought in
//! from spike S-07 by plan entry F-04):
//! §2 frame-rate independence and retargeting without a seam, §6 a finger's
//! release handed to the spring, §7 nothing moving at rest, and plan
//! Review-focus 5 (suspended mid-motion, resumed minutes later).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    missing_docs,
    reason = "test code: a failure should panic loudly"
)]

use prismata_core::generated::motion::{
    Channel, DRAWER_IN, Frame, NATIVE, RECIPES, Recipe, Tier, Transform,
};
use prismata_core::spring::{self, Spring};
use prismata_motion::Motion;

/// Core's recipes that carry a spring, as (id, spring, settle seconds).
fn recipes() -> Vec<(String, Spring, f64)> {
    RECIPES
        .iter()
        .filter_map(|r| r.spring.as_ref().map(|s| (r.id.to_owned(), Spring::of(s))))
        .map(|(id, spring)| (id, spring, spring.settle_ms() / 1000.0))
        .collect()
}

#[test]
fn there_are_66_springs() {
    assert_eq!(recipes().len(), 66);
}

/// The engine's general solution, started from rest at 0 towards 1, is the
/// curve `sampleSpring` draws.
#[test]
fn general_solution_is_spring_js_curve() {
    let mut worst = 0.0f64;
    for (id, spring, settle) in recipes() {
        let motion = Motion::new(spring, 0.0, 1.0, 0.0);
        for k in 0..=40 {
            let t = settle * 1.25 * f64::from(k) / 40.0;
            let reference = spring::sample(spring, t);
            let d = (motion.position(t) - reference).abs();
            worst = worst.max(d);
            assert!(
                d <= 1e-12,
                "{id} at {t}s: {} vs {reference}",
                motion.position(t)
            );
        }
    }
    println!("general solution vs sampleSpring: worst absolute difference {worst:e}");
}

/// Design 03 §12: interrupting every recipe at ten points of its travel
/// leaves position continuous and velocity continuous.
#[test]
fn retargeting_keeps_position_and_velocity() {
    let targets = [0.3, 1.2, -0.1, 0.8, 0.0, 1.0, 0.5, 1.4, 0.2, 1.0];
    let (mut worst_p, mut worst_v, mut worst_a) = (0.0f64, 0.0f64, 0.0f64);
    for (id, spring, settle) in recipes() {
        let mut motion = Motion::new(spring, 0.0, 1.0, 0.0);
        for (i, target) in targets.iter().enumerate() {
            let t = settle * (i as f64 + 1.0) / 11.0;
            let (p, v, a) = (
                motion.position(t),
                motion.velocity(t),
                motion.acceleration(t),
            );
            motion.retarget(t, *target);
            let (dp, dv) = (
                (motion.position(t) - p).abs(),
                (motion.velocity(t) - v).abs(),
            );
            worst_p = worst_p.max(dp);
            worst_v = worst_v.max(dv);
            worst_a = worst_a.max((motion.acceleration(t) - a).abs());
            assert!(
                dp <= f64::EPSILON * 4.0,
                "{id} retarget {i}: position jumped {dp}"
            );
            assert!(dv == 0.0, "{id} retarget {i}: velocity jumped {dv}");
        }
    }
    println!(
        "retargeting: worst position jump {worst_p:e}, worst velocity jump {worst_v:e}, worst acceleration change {worst_a:.1}/s² (expected: force follows the new target)"
    );
}

/// Design 03 §2: a value at time t is computed, not accumulated, so 60, 90
/// and 120 Hz displays show the same value at the instants they share.
#[test]
fn frame_rate_independent() {
    for (id, spring, settle) in recipes() {
        let motion = Motion::new(spring, 0.0, 1.0, 0.0);
        let frames = (settle * 30.0).ceil() as u32;
        for n in 0..=frames {
            let at = |hz: u32, k: u32| motion.position(f64::from(n * k) / f64::from(hz));
            let (a, b, c) = (at(60, 2), at(90, 3), at(120, 4));
            assert!(
                a.to_bits() == b.to_bits() && b.to_bits() == c.to_bits(),
                "{id} frame {n}: {a} {b} {c}"
            );
        }
    }
}

/// Reduced motion: the state changes in the frame of the input, nothing moves.
#[test]
fn reduced_motion_arrives_at_once() {
    for (id, spring, _) in recipes() {
        let motion = Motion::new(spring, 0.0, 1.0, 2.0).reduced();
        assert_eq!(motion.position(2.0).to_bits(), 1.0f64.to_bits(), "{id}");
        assert!(motion.at_rest(2.0), "{id}");
        assert!(!motion.needs_frame(2.0), "{id}");
    }
}

/// Plan Review-focus 5: suspended mid-motion and resumed minutes later, every
/// motion is at its target and asks for no frame.
#[test]
fn resumed_after_minutes_is_at_rest() {
    for (id, spring, settle) in recipes() {
        let mut motion = Motion::new(spring, 0.0, 1.0, 0.0);
        motion.retarget(settle * 0.3, 0.25);
        let later = settle * 0.3 + 300.0;
        assert_eq!(
            motion.position(later).to_bits(),
            0.25f64.to_bits(),
            "{id}: {}",
            motion.position(later)
        );
        assert!(motion.at_rest(later) && !motion.needs_frame(later), "{id}");
    }
}

/// Design 03 §6: a drawer dragged to 40% of its travel and released at three
/// speeds. The spring starts from the finger's position and velocity.
#[test]
fn finger_release_has_no_seam() {
    let (_, drawer, _) = recipes()
        .into_iter()
        .find(|(id, _, _)| id == "drawer-in")
        .unwrap();
    for velocity in [0.5, 2.0, 6.0] {
        let release = 0.2;
        let motion = Motion::with_velocity(drawer, 0.4, 1.0, velocity, release);
        assert_eq!(motion.position(release).to_bits(), 0.4f64.to_bits());
        assert_eq!(motion.velocity(release).to_bits(), f64::to_bits(velocity));
        let mut peak = 0.0f64;
        let mut settled = None;
        for ms in 0..5000 {
            let t = release + f64::from(ms) / 1000.0;
            peak = peak.max(motion.position(t));
            if settled.is_none() && motion.at_rest(t) {
                settled = Some(ms);
            }
        }
        let settled = settled.expect("settles within five seconds");
        println!(
            "drawer-in released at {velocity} travel/s: overshoot {:.2}% of travel, at rest after {settled} ms",
            (peak - 1.0) * 100.0
        );
        // Under `still` the release goes to its target at once.
        let still = Motion::with_velocity(drawer, 0.4, 1.0, velocity, release).reduced();
        assert_eq!(still.position(release).to_bits(), 1.0f64.to_bits());
    }
}

/// The core recipes plus springs no recipe has: exactly critical (so the
/// engine's critical branch runs) and strongly over-damped.
fn every_regime() -> Vec<(String, Spring, f64)> {
    let mut all = recipes();
    for (id, k, d, m) in [
        ("critical 100/20/1", 100.0, 20.0, 1.0),
        ("critical 64/32/4", 64.0, 32.0, 4.0),
        ("over-damped 180/200/1", 180.0, 200.0, 1.0),
    ] {
        let spring = Spring {
            stiffness: k,
            damping: d,
            mass: m,
        };
        assert!(spring.zeta() >= 1.0, "{id}");
        all.push((id.to_owned(), spring, 2.0));
    }
    all
}

/// A check that can fail: retargeting to the target the motion already has
/// must not change its future at all. The new solution starts from the old
/// one's position and velocity, so the two curves must agree everywhere after.
#[test]
fn retargeting_to_the_same_target_changes_nothing() {
    let mut worst = 0.0f64;
    for (id, spring, settle) in every_regime() {
        for v0 in [0.0, 3.0, -2.0] {
            let untouched = Motion::with_velocity(spring, 0.0, 1.0, v0, 0.0);
            let mut retargeted = untouched;
            let at = settle * 0.37;
            retargeted.retarget(at, 1.0);
            for k in 1..=60 {
                let t = at + settle * f64::from(k) / 40.0;
                let dp = (retargeted.position(t) - untouched.position(t)).abs();
                let dv = (retargeted.velocity(t) - untouched.velocity(t)).abs();
                worst = worst.max(dp).max(dv / 100.0);
                assert!(
                    dp <= 1e-12 && dv <= 1e-10,
                    "{id} v0={v0} at {t}: position off {dp:e}, velocity off {dv:e}"
                );
            }
        }
    }
    println!("same-target retarget: worst divergence {worst:e}");
}

/// `velocity` is the derivative of `position`, checked numerically, from a
/// moving start, in every regime.
#[test]
fn velocity_is_the_derivative_of_position() {
    let h = 1e-6;
    let mut worst = 0.0f64;
    for (id, spring, settle) in every_regime() {
        let motion = Motion::with_velocity(spring, 0.2, 1.0, 4.0, 0.0);
        for k in 1..=40 {
            let t = settle * f64::from(k) / 40.0;
            let numeric = (motion.position(t + h) - motion.position(t - h)) / (2.0 * h);
            let analytic = motion.velocity(t);
            let error = (numeric - analytic).abs() / analytic.abs().max(1.0);
            worst = worst.max(error);
            assert!(
                error <= 1e-6,
                "{id} at {t}: numeric {numeric} analytic {analytic}"
            );
        }
    }
    println!("velocity vs central difference: worst relative error {worst:e}");
}

/// Design 03 §2 and §12: the person's speed factor scales time, inside core's
/// range, and no motion outlasts the ceiling at any speed.
#[test]
fn speed_scales_time_within_the_ceiling() {
    use prismata_core::generated::flat::motion::MAX_DURATION;
    for (id, spring, settle) in recipes() {
        let normal = Motion::new(spring, 0.0, 1.0, 0.0);
        let fast = Motion::new(spring, 0.0, 1.0, 0.0).speed(2.0);
        // Twice the speed reaches at t/2 what normal speed reaches at t.
        for k in 1..=10 {
            let t = settle * f64::from(k) / 10.0;
            assert!(
                (fast.position(t / 2.0) - normal.position(t)).abs() <= 1e-12,
                "{id} at {t}"
            );
        }
        // The slowest speed core allows, and one below it: never past the ceiling.
        for requested in [0.25, 0.1, 0.0, -1.0, f64::NAN] {
            let slow = Motion::new(spring, 0.0, 1.0, 0.0).speed(requested);
            assert!(
                slow.at_rest(MAX_DURATION / 1000.0),
                "{id} at speed {requested}: not at rest by the ceiling"
            );
        }
    }
}

/// Design 09 §2: floating point is fenced. A non-finite target is refused and
/// the motion holds; non-finite times read as the start.
#[test]
fn non_finite_input_is_fenced() {
    let spring = Spring::of(DRAWER_IN.spring.as_ref().unwrap());
    let mut motion = Motion::new(spring, 0.0, 1.0, 0.0);
    let before = motion.position(0.2);
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        motion.retarget(0.2, bad);
        assert_eq!(motion.target().to_bits(), 1.0f64.to_bits());
        assert_eq!(motion.position(0.2).to_bits(), before.to_bits());
    }
    let from_nan = Motion::new(spring, f64::NAN, 1.0, 0.0);
    assert!(from_nan.at_rest(0.0) && from_nan.position(0.0).is_finite());
    let to_nan = Motion::new(spring, 0.5, f64::NAN, 0.0);
    assert!(to_nan.at_rest(0.0) && to_nan.position(0.0).to_bits() == 0.5f64.to_bits());
    let motion = Motion::new(spring, 0.0, 1.0, 0.0);
    assert!(motion.position(f64::NAN).is_finite() && motion.velocity(f64::INFINITY).is_finite());
}

/// Every recipe with a spring can be played; the three continuous indicators,
/// which carry none, cannot be started this way (design 03 §7).
#[test]
fn recipes_with_springs_play_and_indicators_do_not() {
    let mut played = 0;
    for recipe in RECIPES {
        match Motion::for_recipe(recipe, 0.0, 1.0, 0.0) {
            Some(motion) => {
                played += 1;
                assert!(motion.needs_frame(0.01), "{}", recipe.id);
            }
            None => assert!(
                recipe.continuous.is_some(),
                "{} has no spring and is not continuous",
                recipe.id
            ),
        }
    }
    assert_eq!(played, 66);
}

// --------------------------------------------------------------- the gate

/// Core's web recipes and native recipes together: everything that can move.
fn all_recipes() -> Vec<&'static Recipe> {
    RECIPES.iter().chain(NATIVE.iter()).copied().collect()
}

/// The tolerance core states for a deformation's area.
fn volume_tolerance() -> f64 {
    let text = prismata_core::generated::motion::policies::INCOMPRESSIBILITY;
    text.split("within ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .map(|number| number.trim_end_matches('.'))
        .and_then(|number| number.parse().ok())
        .expect("core states the incompressibility tolerance")
}

/// Every spring's motion matches `sample` at samples over its travel.
fn spring_faults(recipes: &[&'static Recipe], sample: impl Fn(Spring, f64) -> f64) -> Vec<String> {
    let mut faults = Vec::new();
    for recipe in recipes {
        let Some(recipe_spring) = recipe.spring.as_ref() else {
            continue;
        };
        let spring = Spring::of(recipe_spring);
        let settle = spring.settle_ms() / 1000.0;
        let motion = Motion::new(spring, 0.0, 1.0, 0.0);
        for step in 0..=40 {
            let t = settle * 1.25 * f64::from(step) / 40.0;
            let reference = sample(spring, t);
            let off = (motion.position(t) - reference).abs();
            if off.is_nan() || off > 1e-12 {
                faults.push(format!("{} at {t}: {off:e}", recipe.id));
            }
        }
    }
    faults
}

/// Every scale and stretch in `frames` conserves area within `tolerance`.
fn volume_faults<'a>(
    frames: impl IntoIterator<Item = (&'a str, &'a [Frame])>,
    tolerance: f64,
) -> Vec<String> {
    let mut faults = Vec::new();
    for (id, keyframes) in frames {
        for frame in keyframes {
            for transform in frame.transform {
                match *transform {
                    Transform::Scale(sx, sy) => {
                        let area = sx * sy;
                        if !area.is_finite() || (area - 1.0).abs() > tolerance {
                            faults.push(format!("{id}: scale({sx}, {sy}) has area {area}"));
                        }
                    }
                    Transform::Stretch(sx) => {
                        let sy = if sx == 0.0 { f64::NAN } else { 1.0 / sx };
                        let area = sx * sy;
                        if !sx.is_finite()
                            || sx <= 0.0
                            || !area.is_finite()
                            || (area - 1.0).abs() > tolerance
                        {
                            faults.push(format!("{id}: stretch({sx}) has area {area}"));
                        }
                    }
                    Transform::Translate(..)
                    | Transform::Rotate(..)
                    | Transform::Skew(..)
                    | Transform::Perspective(..) => {}
                }
            }
        }
    }
    faults
}

/// Which tiers' channel masks leave out `state`.
fn missing_state(plays: &[&[Channel]]) -> Vec<usize> {
    plays
        .iter()
        .enumerate()
        .filter(|(_, channels)| !channels.contains(&Channel::State))
        .map(|(at, _)| at)
        .collect()
}

/// Whether a motion is already at its target and rest, asking for no frame.
fn arrives_at_once(motion: &Motion, at: f64) -> bool {
    motion.position(at).to_bits() == motion.target().to_bits()
        && motion.at_rest(at)
        && !motion.needs_frame(at)
}

static PLANTED_SCALE: [Transform; 1] = [Transform::Scale(1.2, 0.9)];
static FIXED_SCALE: [Transform; 1] = [Transform::Scale(1.2, 1.0 / 1.2)];
static ONLY_STATE: [Channel; 1] = [Channel::State];
static ONLY_MOVE: [Channel; 2] = [Channel::Transform, Channel::Opacity];

fn empty_frame(transform: &'static [Transform]) -> Frame {
    Frame {
        offset: Some(0.0),
        transform,
        opacity: None,
        clip: None,
        width: None,
        loading_slot: None,
        background_position: None,
        reveal: None,
        grow: None,
    }
}

#[test]
fn verify_behaviour() {
    let all = all_recipes();
    // Springs: every one of core's recipes with a spring matches core's curve.
    let springs = spring_faults(&all, spring::sample);
    assert!(springs.is_empty(), "{springs:#?}");
    let planted_spring = spring_faults(&all, |spring, t| spring::sample(spring, t) + 0.01);
    assert!(
        !planted_spring.is_empty(),
        "a planted spring mismatch was not found"
    );
    // Volume: every deformation in every recipe conserves area within core's
    // stated tolerance, and a planted deformation does not.
    let tolerance = volume_tolerance();
    let frames = RECIPES
        .iter()
        .chain(NATIVE.iter())
        .map(|recipe| (recipe.id, recipe.frames));
    let volume = volume_faults(frames, tolerance);
    assert!(volume.is_empty(), "{volume:#?}");
    let planted_frame = empty_frame(&PLANTED_SCALE);
    let planted = [("planted", std::slice::from_ref(&planted_frame))];
    assert!(
        !volume_faults(planted, tolerance).is_empty(),
        "a planted deformation was not found"
    );
    let fixed_frame = empty_frame(&FIXED_SCALE);
    let fixed = [("fixed", std::slice::from_ref(&fixed_frame))];
    assert!(
        volume_faults(fixed, tolerance).is_empty(),
        "the deformation found is not the one planted"
    );
    // States: every tier plays `state`, and a reduced motion is at its target
    // in the frame of its input.
    let tiers = [
        Tier::Still,
        Tier::Essential,
        Tier::Standard,
        Tier::Expressive,
    ];
    let plays: Vec<&[Channel]> = tiers.iter().map(|tier| tier.plays()).collect();
    assert_eq!(tiers.len(), 4);
    assert!(
        missing_state(&plays).is_empty(),
        "a tier leaves out state: {:?}",
        missing_state(&plays)
    );
    for pair in plays.windows(2) {
        assert!(
            pair[0].iter().all(|channel| pair[1].contains(channel)),
            "a tier is not contained in the next: {pair:?}"
        );
    }
    assert_eq!(
        missing_state(&[&ONLY_STATE, &ONLY_MOVE]),
        [1],
        "a planted tier without state was not found"
    );
    let mut immediate = 0;
    for recipe in &all {
        let Some(recipe_spring) = recipe.spring.as_ref() else {
            continue;
        };
        let spring = Spring::of(recipe_spring);
        let start = 2.0;
        let reduced = Motion::new(spring, 0.0, 1.0, start).reduced();
        assert!(
            arrives_at_once(&reduced, start),
            "{} is not at its state in the input's frame",
            recipe.id
        );
        immediate += 1;
    }
    assert!(immediate > 0);
    let spring = Spring::of(DRAWER_IN.spring.as_ref().expect("a spring"));
    let moving = Motion::new(spring, 0.0, 1.0, 2.0);
    assert!(
        !arrives_at_once(&moving, 2.0),
        "a planted motion that has not arrived was not found"
    );
    println!(
        "verify-behaviour: {immediate} springs match core, {} deformations conserve area within {tolerance}, and state is immediate in all {} tiers",
        RECIPES
            .iter()
            .chain(NATIVE.iter())
            .flat_map(|r| r.frames)
            .flat_map(|f| f.transform)
            .filter(|t| matches!(t, Transform::Scale(..) | Transform::Stretch(_)))
            .count(),
        tiers.len(),
    );
}
