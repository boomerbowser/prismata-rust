//! Accessibility-tree snapshots: the tree as a person who does not see the
//! screen is told it, kept as text and compared (design 09 §5).
//!
//! The outline is [`prismata_a11y::Screen`]'s own `Display`, one node to a line,
//! indented by depth. Two outlines agree when their lines agree after trailing
//! space is dropped and blank lines are skipped; the same test the library's
//! accessibility tests have always used.

use std::fmt;
use std::path::Path;

use prismata_ui::{Root, View};

/// The accessibility tree of `root`, one node to a line, in pixels at `scale`
/// pixels to a point.
///
/// A host asks for this after the screen was laid out, and only while assistive
/// technology is there, as [`Root::screen`] does.
#[must_use]
pub fn outline<S: 'static, V: View<S>, F: FnMut(&mut S) -> V>(
    root: &Root<S, V, F>,
    scale: f64,
) -> String {
    root.screen(scale).to_string()
}

/// An outline with trailing space removed and blank lines dropped. Indentation
/// that every line shares is trimmed.
#[must_use]
pub fn normalise(text: &str) -> String {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim_end)
        .filter(|line| !line.trim().is_empty())
        .collect();
    let least = lines
        .iter()
        .map(|line| line.len().saturating_sub(line.trim_start().len()))
        .min()
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| line.get(least..).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where two outlines first disagree: the one-based line, and what each had
/// there. Nothing where that outline ended first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeDiff {
    /// The line both outlines reach first and disagree on, counting from 1.
    pub line: usize,
    /// The kept outline's line, where it has one.
    pub kept: Option<String>,
    /// The outline drawn now, where it has one.
    pub now: Option<String>,
}

impl fmt::Display for TreeDiff {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.line)?;
        match (&self.kept, &self.now) {
            (Some(kept), Some(now)) => write!(f, "kept `{kept}`, now `{now}`"),
            (Some(kept), None) => write!(f, "kept `{kept}`, now nothing"),
            (None, Some(now)) => write!(f, "kept nothing, now `{now}`"),
            (None, None) => f.write_str("outlines differ"),
        }
    }
}

impl std::error::Error for TreeDiff {}

/// Compares two outlines as [`normalise`] gives them.
///
/// # Errors
///
/// [`TreeDiff`] names the first line where they disagree.
pub fn compare(kept: &str, now: &str) -> Result<(), TreeDiff> {
    let kept = normalise(kept);
    let now = normalise(now);
    let left: Vec<&str> = kept.lines().collect();
    let right: Vec<&str> = now.lines().collect();
    for (at, (one, other)) in left.iter().zip(right.iter()).enumerate() {
        if one != other {
            return Err(TreeDiff {
                line: at.saturating_add(1),
                kept: Some((*one).to_owned()),
                now: Some((*other).to_owned()),
            });
        }
    }
    if left.len() != right.len() {
        let at = left.len().min(right.len());
        return Err(TreeDiff {
            line: at.saturating_add(1),
            kept: left.get(at).map(|line| (*line).to_owned()),
            now: right.get(at).map(|line| (*line).to_owned()),
        });
    }
    Ok(())
}

/// Whether `PRISMATA_BLESS` is set: kept snapshots and pictures are rewritten
/// instead of compared.
#[must_use]
pub fn blessing() -> bool {
    std::env::var_os("PRISMATA_BLESS").is_some()
}

/// Writes `now` to `path` as the new kept outline.
///
/// # Errors
///
/// The system's own, where the file cannot be written.
pub fn keep(path: &Path, now: &str) -> std::io::Result<()> {
    std::fs::write(path, now)
}

/// What checking an outline against its kept file failed with.
#[derive(Debug)]
pub enum CheckError {
    /// The kept file could not be read or written.
    Io(std::io::Error),
    /// The outline differs from the one kept.
    Diff(TreeDiff),
}

impl fmt::Display for CheckError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "the snapshot file: {error}"),
            Self::Diff(diff) => write!(f, "{diff}"),
        }
    }
}

impl std::error::Error for CheckError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Diff(diff) => Some(diff),
        }
    }
}

/// Compares `now` with the snapshot kept at `path`, or rewrites that file when
/// `PRISMATA_BLESS` is set.
///
/// # Errors
///
/// [`CheckError::Io`] where the file cannot be read or written, and
/// [`CheckError::Diff`] where the outlines disagree.
pub fn check(path: &Path, now: &str) -> Result<(), CheckError> {
    check_with(path, now, blessing())
}

/// The same as [`check`], with blessing chosen rather than read from the
/// environment.
///
/// # Errors
///
/// [`CheckError::Io`] where the file cannot be read or written, and
/// [`CheckError::Diff`] where the outlines disagree.
pub fn check_with(path: &Path, now: &str, bless: bool) -> Result<(), CheckError> {
    if bless {
        return keep(path, now).map_err(CheckError::Io);
    }
    let kept = std::fs::read_to_string(path).map_err(CheckError::Io)?;
    compare(&kept, now).map_err(CheckError::Diff)
}
