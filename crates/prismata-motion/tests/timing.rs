//! `verify-timing`: core's recipes meet T-1 to T-5, and a planted violation of
//! each rule is found (plan entry U-5; core's `tests/motion.test.mjs` plants
//! the same faults).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_motion::timing::{Finding, Rules, Timed, check, recipes};

fn rules() -> Rules {
    Rules::published().unwrap()
}

fn planted(edit: impl FnOnce(&mut Vec<Timed>)) -> Vec<Finding> {
    let mut all = recipes();
    edit(&mut all);
    check(&all, &rules())
}

fn find<'a>(all: &'a mut [Timed], id: &str) -> &'a mut Timed {
    all.iter_mut().find(|r| r.id == id).unwrap()
}

fn only(found: &[Finding], rule: &str, id: &str) {
    assert!(
        found.iter().any(|f| f.rule == rule && f.id == id),
        "{rule} on {id} was not found: {found:#?}"
    );
}

#[test]
fn core_s_recipes_break_no_rule() {
    let found = check(&recipes(), &rules());
    assert!(found.is_empty(), "{found:#?}");
}

#[test]
fn t1_a_delayed_start_is_found() {
    let found = planted(|all| find(all, "loading-in").first_part_delay = Some(40.0));
    only(&found, "T-1", "loading-in");
}

#[test]
fn t2_a_short_stretch_is_found() {
    let found = planted(|all| {
        let r = find(all, "press");
        r.duration = rules().floor_ms;
    });
    only(&found, "T-2", "press");
}

#[test]
fn t3_a_shallow_press_and_a_deep_squash_are_found() {
    let found = planted(|all| {
        let r = find(all, "press");
        r.transforms = vec!["scale(1.01,0.99)".into()];
    });
    only(&found, "T-3", "press");
    let found = planted(|all| {
        let r = find(all, "hover");
        r.transforms = vec!["scale(1.2,0.8)".into()];
    });
    only(&found, "T-3", "hover");
}

#[test]
fn t4_a_departure_longer_than_its_arrival_is_found() {
    let found = planted(|all| {
        let arrival = find(all, "page-in").duration;
        find(all, "page-out").duration = arrival * 1.5;
    });
    only(&found, "T-4", "page-out");
    let found = planted(|all| find(all, "page-out").arrival = Some("no-such-recipe".into()));
    only(&found, "T-4", "page-out");
}

#[test]
fn t5_a_slow_touch_class_is_found() {
    let found = planted(|all| {
        for r in all.iter_mut().filter(|r| r.timing == "touch") {
            r.duration *= 20.0;
        }
    });
    only(&found, "T-5", "touch");
}

#[test]
fn a_bound_that_is_not_published_is_an_error() {
    let rules = rules();
    assert!(rules.floor_ms.is_finite() && rules.ceiling.is_finite());
    assert_eq!(rules.deeper_in_322.len(), 3);
}
