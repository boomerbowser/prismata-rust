//! The person's settings over the product's, and telling a change from a
//! notice.

use std::cell::Cell;
use std::rc::Rc;

use prismata_core::preferences::{Mode, Preferences};
use prismata_platform::settings::{Heat, Scheme, SystemSettings};
use prismata_platform::{NullPlatform, Platform, Watcher};

fn person(change: impl FnOnce(&mut SystemSettings)) -> SystemSettings {
    let mut settings = SystemSettings::default();
    change(&mut settings);
    settings
}

#[test]
fn a_system_that_says_nothing_changes_nothing() {
    let product = Preferences::defaults();
    assert_eq!(SystemSettings::default().over(&product), product);
}

#[test]
fn the_person_can_ask_for_less_and_never_for_more() {
    let mut product = Preferences::defaults();
    product.reduce_motion = true;
    product.reduced = true;
    let off = person(|s| {
        s.reduced_motion = Some(false);
        s.reduced_transparency = Some(false);
    });
    let out = off.over(&product);
    assert!(out.reduce_motion && out.reduced);

    let plain = Preferences::defaults();
    assert!(
        person(|s| s.reduced_motion = Some(true))
            .over(&plain)
            .reduce_motion
    );
    assert!(
        person(|s| s.reduced_transparency = Some(true))
            .over(&plain)
            .reduced
    );
    assert!(
        person(|s| s.more_contrast = Some(true))
            .over(&plain)
            .reduced
    );
    assert!(
        person(|s| s.forced_colours = Some(true))
            .over(&plain)
            .reduced
    );
}

#[test]
fn the_system_chooses_the_scheme_only_where_the_product_follows_it() {
    let dark = person(|s| s.scheme = Some(Scheme::Dark));
    let mut product = Preferences::defaults();
    product.mode = Mode::System;
    assert_eq!(dark.over(&product).mode, Mode::Dark);
    assert_eq!(SystemSettings::default().over(&product).mode, Mode::System);
    product.mode = Mode::Light;
    assert_eq!(dark.over(&product).mode, Mode::Light);
}

#[test]
fn optional_work_waits_on_low_power_and_on_heat() {
    assert!(!SystemSettings::default().spare_the_device());
    assert!(!person(|s| s.heat = Some(Heat::Warm)).spare_the_device());
    assert!(person(|s| s.heat = Some(Heat::Hot)).spare_the_device());
    assert!(person(|s| s.power_saving = Some(true)).spare_the_device());
}

/// S-09: iOS sends the notice before the value, and twice; Windows sends one
/// for a setting that did not change.
#[test]
fn a_notice_is_a_change_only_when_something_changed() {
    let platform = NullPlatform::default();
    let mut watcher = Watcher::new(platform.settings());
    platform.notice();
    assert_eq!(watcher.look(platform.settings()), None, "nothing changed");

    let dark = person(|s| s.scheme = Some(Scheme::Dark));
    platform.set_quietly(dark);
    assert_eq!(
        watcher.look(platform.settings()),
        Some(dark),
        "the value came later"
    );
    assert_eq!(watcher.look(platform.settings()), None, "told twice");
    assert_eq!(watcher.last(), dark);
}

#[test]
fn a_listener_hears_until_its_notices_are_dropped_even_from_inside() {
    let platform = NullPlatform::default();
    let heard = Rc::new(Cell::new(0));
    let slot = Rc::new(Cell::new(None));
    let (count, own) = (Rc::clone(&heard), Rc::clone(&slot));
    // This one stops itself the first time it is told.
    slot.set(Some(platform.settings().on_notice(Box::new(move || {
        count.set(count.get() + 1);
        drop(own.take());
    }))));
    let other = Rc::clone(&heard);
    let kept = platform
        .settings()
        .on_notice(Box::new(move || other.set(other.get() + 10)));
    platform.notice();
    assert_eq!(heard.get(), 11);
    platform.notice();
    assert_eq!(heard.get(), 21);
    drop(kept);
    platform.notice();
    assert_eq!(heard.get(), 21);
}
