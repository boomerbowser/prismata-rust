//! The virtual clock: time moves only when a test moves it.

use std::time::Duration;

/// How long one virtual frame lasts. The library's own tests step their
/// animations by this much (`gestures.rs`); nothing here is a design value.
pub const FRAME: Duration = Duration::from_millis(8);

/// Where a new [`Clock`] starts: a second past zero, so that no time reads as
/// "never".
pub const START: Duration = Duration::from_secs(1);

/// A clock that only goes forward, and only when told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Clock {
    now: Duration,
}

impl Default for Clock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock {
    /// A clock at [`START`].
    #[must_use]
    pub const fn new() -> Self {
        Self { now: START }
    }

    /// A clock that reads `now`.
    #[must_use]
    pub const fn at(now: Duration) -> Self {
        Self { now }
    }

    /// What it reads.
    #[must_use]
    pub const fn now(&self) -> Duration {
        self.now
    }

    /// Moves it on by `by`, and is what it now reads. A sum that would pass
    /// the end of `Duration` stays at the end.
    pub fn advance(&mut self, by: Duration) -> Duration {
        self.now = self.now.saturating_add(by);
        self.now
    }

    /// Moves it on one [`FRAME`], and is what it now reads.
    pub fn tick(&mut self) -> Duration {
        self.advance(FRAME)
    }
}
