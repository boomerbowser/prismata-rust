//! Accessibility-tree snapshots (F-13): the outline of a screen is kept as
//! text, compared, and rewritten when blessed; every planted change is found
//! and passes again when removed.

#![allow(
    clippy::panic,
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests fail loudly, on exact values"
)]

mod common;

use std::path::{Path, PathBuf};

use common::{Counter, WINDOW, open};
use prismata_testkit::snapshot::{self, CheckError, compare};
use prismata_testkit::{Host, Setup};
use prismata_ui::act::{OnPress, on_press};
use prismata_ui::basic::{Text, text};
use prismata_ui::{AnyView, View};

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
fn the_tree_snapshot_matches_its_golden() {
    let host = open(Setup::new());
    let now = host.outline();
    snapshot::check(&golden("counter.txt"), &now).expect("the outline matches");
}

#[test]
fn a_planted_change_in_the_tree_is_found_and_passes_when_removed() {
    let host = open(Setup::new());
    let kept = host.outline();
    assert_eq!(compare(&kept, &host.outline()), Ok(()));

    // A changed label.
    let changed = kept.replace("Count: 0", "Count: 1");
    assert_ne!(changed, kept);
    let diff = compare(&kept, &changed).expect_err("a changed label is found");
    assert!(
        diff.kept
            .as_deref()
            .is_some_and(|line| line.contains("Count: 0"))
    );
    assert!(
        diff.now
            .as_deref()
            .is_some_and(|line| line.contains("Count: 1"))
    );
    assert_eq!(compare(&kept, &kept), Ok(()), "removed, it passes again");

    // A missing node: the line that names the button's words is gone.
    let mut lines: Vec<&str> = kept.lines().collect();
    let at = lines
        .iter()
        .position(|line| line.contains("Count: 0"))
        .expect("the label's line");
    lines.remove(at);
    let missing = lines.join("\n");
    let diff = compare(&kept, &missing).expect_err("a missing node is found");
    assert_eq!(diff.line, at + 1);
    assert!(diff.kept.is_some());
    assert_eq!(compare(&kept, &kept), Ok(()));

    // An extra node.
    let mut lines: Vec<&str> = kept.lines().collect();
    let extra = format!("{}extra", " ".repeat(4));
    lines.insert(at, &extra);
    let added = lines.join("\n");
    let diff = compare(&kept, &added).expect_err("an extra node is found");
    assert_eq!(diff.line, at + 1);
    assert!(
        diff.now
            .as_deref()
            .is_some_and(|line| line.contains("extra"))
    );
    assert_eq!(compare(&kept, &kept), Ok(()));
}

#[derive(Debug, Default)]
struct Leaf {
    disabled: bool,
}

fn leaf(s: &mut Leaf) -> AnyView<Leaf> {
    let button: OnPress<Text, fn(&mut Leaf)> = on_press(text("Go"), no_op as fn(&mut Leaf));
    if s.disabled {
        button.disabled(true).any()
    } else {
        button.any()
    }
}

fn no_op(_: &mut Leaf) {}

#[test]
fn a_planted_state_change_is_found() {
    let open_leaf = |disabled: bool| {
        Host::new(
            Leaf { disabled },
            leaf as fn(&mut Leaf) -> AnyView<Leaf>,
            Setup::new().viewport(WINDOW),
        )
    };
    let enabled = open_leaf(false).outline();
    let disabled = open_leaf(true).outline();
    assert_ne!(enabled, disabled, "{enabled}\n---\n{disabled}");
    let diff = compare(&enabled, &disabled).expect_err("a changed state is found");
    assert!(diff.to_string().contains("line"));
    assert_eq!(compare(&enabled, &enabled), Ok(()));
}

#[test]
fn whitespace_that_says_nothing_is_ignored() {
    let host = open(Setup::new());
    let kept = host.outline();
    let mut padded = String::new();
    for line in kept.lines() {
        padded.push_str("  ");
        padded.push_str(line);
        padded.push_str("   \n");
    }
    padded.push_str("\n\n");
    assert_eq!(compare(&kept, &padded), Ok(()));
    assert_eq!(snapshot::normalise(&padded), snapshot::normalise(&kept));
}

#[test]
fn blessing_writes_the_snapshot_and_a_planted_change_fails_the_check() {
    let path = scratch("outline-check.txt");
    let _ = std::fs::remove_file(&path);
    let host = open(Setup::new());
    let now = host.outline();

    let missing = snapshot::check_with(&path, &now, false).expect_err("the file is not there yet");
    assert!(matches!(missing, CheckError::Io(_)), "{missing:?}");

    snapshot::check_with(&path, &now, true).expect("blessing writes the file");
    assert_eq!(std::fs::read_to_string(&path).expect("it is there"), now);
    snapshot::check_with(&path, &now, false).expect("the written snapshot matches");

    let changed = now.replace("Count: 0", "Count: 1");
    let diff = snapshot::check_with(&path, &changed, false).expect_err("a planted change fails");
    assert!(matches!(diff, CheckError::Diff(_)), "{diff:?}");

    snapshot::check_with(&path, &now, false).expect("removed, the check passes");
    let _ = std::fs::remove_file(&path);
}

#[test]
fn a_change_in_the_state_after_a_press_is_in_the_snapshot() {
    let mut host = open(Setup::new());
    let before = host.outline();
    let at = common::centre_of(&host, "Count: 0");
    let _ = host.click(at);
    let after = host.outline();
    assert_ne!(before, after);
    let diff = compare(&before, &after).expect_err("the press changed the tree");
    assert_eq!(host.state(), &Counter { count: 1 });
    assert!(diff.kept.is_some() && diff.now.is_some());
}
