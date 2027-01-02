//! Golden pictures (F-13): the screen is drawn on the software renderer and
//! kept as a PNG; comparing allows a tolerance in levels of 255, and every
//! planted change is found and passes again when removed.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "tests fail loudly, on exact values"
)]

mod common;

use std::path::{Path, PathBuf};

use common::{centre_of, open};
use prismata_core::preferences::{Mode, Preferences};
use prismata_testkit::Setup;
use prismata_testkit::picture::{self, Apart, CheckError, Shot, ShotError};
use prismata_ui::Theme;

/// Levels of 255 allowed between a kept picture and the one drawn now.
const TOLERANCE: u8 = 3;

fn golden(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prismata-testkit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a scratch folder");
    dir.join(name)
}

#[test]
fn the_picture_matches_its_golden() {
    let host = open(Setup::new());
    let shot = host.shot().expect("the screen is drawn");
    assert_eq!((shot.width(), shot.height()), (320, 200));
    let (pixels, _) = shot.pixels().as_chunks::<4>();
    let first = &pixels[0];
    assert!(
        pixels.iter().any(|pixel| pixel != first),
        "the picture is not one flat colour"
    );
    picture::check(&golden("counter.png"), &shot, TOLERANCE).expect("the picture matches");
}

#[test]
fn a_planted_change_in_the_picture_is_found_and_passes_when_removed() {
    let host = open(Setup::new());
    let shot = host.shot().expect("the screen is drawn");
    let kept = Shot::read_png(&golden("counter.png")).expect("the golden reads");
    assert_eq!(picture::compare(&kept, &shot, TOLERANCE), Ok(()));

    // Planted: the button was pressed, so the screen drew another label and
    // another state.
    let mut pressed = open(Setup::new());
    let at = centre_of(&pressed, "Count: 0");
    let _ = pressed.click(at);
    let _ = pressed.rest().expect("the screen comes to rest");
    let changed = pressed.shot().expect("the screen is drawn");
    let apart =
        picture::compare(&kept, &changed, TOLERANCE).expect_err("a different screen is found");
    match apart {
        Apart::Levels {
            most,
            allowed,
            over,
            at: (x, y),
            kept: one,
            now: other,
            ..
        } => {
            assert!(most > allowed, "{most} levels apart");
            assert_eq!(allowed, TOLERANCE);
            assert!(over > 0);
            assert!(x < 320 && y < 200, "({x}, {y}) is in the picture");
            assert_ne!(one, other);
        }
        other @ Apart::Size { .. } => panic!("expected pixels apart, got {other:?}"),
    }

    // Removed: the untouched screen still matches.
    assert_eq!(picture::compare(&kept, &shot, TOLERANCE), Ok(()));
}

#[test]
fn levels_up_to_the_tolerance_pass_and_one_more_fails() {
    let pixels = vec![10, 20, 30, 255, 40, 50, 60, 255];
    let kept = Shot::from_rgba(2, 1, pixels.clone()).expect("two pixels");
    let mut near = pixels.clone();
    near[0] += 3;
    near[5] -= 2;
    let near = Shot::from_rgba(2, 1, near).expect("two pixels");
    assert_eq!(picture::compare(&kept, &near, 3), Ok(()));
    let off = picture::compare(&kept, &near, 2).expect_err("two levels is not three");
    assert!(matches!(off, Apart::Levels { allowed: 2, .. }), "{off:?}");

    let mut far = pixels.clone();
    far[4] += 4;
    let far = Shot::from_rgba(2, 1, far).expect("two pixels");
    let apart =
        picture::compare(&kept, &far, TOLERANCE).expect_err("four levels is more than three");
    match apart {
        Apart::Levels {
            most,
            allowed,
            over,
            mean,
            at,
            kept: one,
            now: other,
        } => {
            assert_eq!(most, 4);
            assert_eq!(allowed, TOLERANCE);
            assert_eq!(over, 1, "one channel is over");
            assert!((mean - 4.0 / 8.0).abs() < 1.0e-9, "{mean}");
            assert_eq!(at, (1, 0));
            assert_eq!(one, [40, 50, 60, 255]);
            assert_eq!(other, [44, 50, 60, 255]);
        }
        other @ Apart::Size { .. } => panic!("expected levels, got {other:?}"),
    }

    let smaller = Shot::from_rgba(1, 1, vec![10, 20, 30, 255]).expect("one pixel");
    assert_eq!(
        picture::compare(&kept, &smaller, TOLERANCE).expect_err("a different size is found"),
        Apart::Size {
            kept: (2, 1),
            now: (1, 1),
        }
    );
}

#[test]
fn a_shot_refuses_bytes_that_are_not_four_a_pixel() {
    assert!(matches!(
        Shot::from_rgba(0, 1, Vec::new()),
        Err(ShotError::Format(_))
    ));
    assert!(matches!(
        Shot::from_rgba(1, 1, vec![1, 2, 3]),
        Err(ShotError::Format(_))
    ));
    assert!(Shot::from_rgba(1, 1, vec![1, 2, 3, 4]).is_ok());
}

#[test]
fn blessing_writes_the_png_and_a_planted_change_fails_the_check() {
    let path = scratch("picture-check.png");
    let _ = std::fs::remove_file(&path);
    let host = open(Setup::new());
    let shot = host.shot().expect("the screen is drawn");

    let missing =
        picture::check_with(&path, &shot, TOLERANCE, false).expect_err("the file is not there yet");
    assert!(
        matches!(missing, CheckError::Shot(ShotError::Io(_))),
        "{missing:?}"
    );

    picture::check_with(&path, &shot, TOLERANCE, true).expect("blessing writes the PNG");
    let kept = Shot::read_png(&path).expect("the written PNG reads");
    assert_eq!(kept.pixels(), shot.pixels());
    assert_eq!((kept.width(), kept.height()), (shot.width(), shot.height()));
    picture::check_with(&path, &shot, TOLERANCE, false).expect("the written picture matches");

    let mut pressed = open(Setup::new());
    let at = centre_of(&pressed, "Count: 0");
    let _ = pressed.click(at);
    let changed = pressed.shot().expect("the screen is drawn");
    let diff = picture::check_with(&path, &changed, TOLERANCE, false)
        .expect_err("a planted change fails the check");
    assert!(
        matches!(diff, CheckError::Diff(Apart::Levels { .. })),
        "{diff:?}"
    );

    picture::check_with(&path, &shot, TOLERANCE, false).expect("removed, the check passes");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_theme_and_scale_are_part_of_the_picture() {
    let light = open(Setup::new()).shot().expect("the screen is drawn");
    let mut dark_preferences = Preferences::defaults();
    dark_preferences.mode = Mode::Dark;
    let dark = open(Setup::new().theme(Theme::new(dark_preferences)))
        .shot()
        .expect("the dark screen is drawn");
    let apart = picture::compare(&light, &dark, TOLERANCE).expect_err("dark draws another picture");
    assert!(matches!(apart, Apart::Levels { .. }), "{apart:?}");

    let doubled = open(Setup::new().scale(2.0))
        .shot()
        .expect("the screen is drawn");
    assert_eq!((doubled.width(), doubled.height()), (640, 400));
}
