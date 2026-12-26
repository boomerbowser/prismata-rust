//! What happens when the application's own code panics (design 09 §2).

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::rc::Rc;

/// What to do with a panic of the application's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnPanic {
    /// Let it through, so that the developer sees it.
    Propagate,
    /// Keep the last good screen, and report it.
    Contain,
}

impl Default for OnPanic {
    /// Through in a debug build, contained in a release build.
    fn default() -> Self {
        if cfg!(debug_assertions) {
            Self::Propagate
        } else {
            Self::Contain
        }
    }
}

type Report = Rc<dyn Fn(&str)>;

/// Runs the application's code.
#[derive(Clone, Default)]
pub struct Guard {
    policy: OnPanic,
    report: Option<Report>,
}

impl core::fmt::Debug for Guard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Guard")
            .field("policy", &self.policy)
            .finish_non_exhaustive()
    }
}

impl Guard {
    /// With this policy.
    #[must_use]
    pub fn new(policy: OnPanic) -> Self {
        Self {
            policy,
            report: None,
        }
    }

    /// Tells `report` each panic that is contained, in the panic's own words.
    #[must_use]
    pub fn reporting(mut self, report: impl Fn(&str) + 'static) -> Self {
        self.report = Some(Rc::new(report));
        self
    }

    /// Runs `work`. Nothing where it panicked and that was contained.
    pub(crate) fn run<R>(&self, work: impl FnOnce() -> R) -> Option<R> {
        // What the work was changing may be half changed. Whoever calls this
        // puts right what is the library's; the state is the application's.
        match catch_unwind(AssertUnwindSafe(work)) {
            Ok(done) => Some(done),
            Err(why) if self.policy == OnPanic::Propagate => resume_unwind(why),
            Err(why) => {
                let words = why
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| why.downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("a panic with no words");
                if let Some(report) = &self.report {
                    report(words);
                }
                None
            }
        }
    }
}
