//! A Mac's trackpad (design 07 §3): three patterns, felt while a finger rests
//! on it. The system leaves them out where the person turned them off.

use std::cell::RefCell;
use std::ptr::NonNull;
use std::rc::Rc;
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSHapticFeedbackManager, NSHapticFeedbackPattern, NSHapticFeedbackPerformanceTime,
    NSHapticFeedbackPerformer,
};
use objc2_foundation::{NSRunLoop, NSRunLoopCommonModes, NSTimer};
use prismata_core::haptics::{Cue, MacPattern};

use crate::service::{Haptics, Refusal, Spacing};

/// The Mac's touch feedback. Made and used on the main thread only.
pub struct MacHaptics {
    perform: Rc<dyn Fn(MacPattern)>,
    spacing: Spacing,
    later: RefCell<Vec<Retained<NSTimer>>>,
}

impl MacHaptics {
    /// On the main thread, the trackpad; elsewhere, nothing.
    #[must_use]
    pub fn new() -> Option<Self> {
        Self::performing(|pattern| {
            NSHapticFeedbackManager::defaultPerformer().performFeedbackPattern_performanceTime(
                match pattern {
                    MacPattern::Generic => NSHapticFeedbackPattern::Generic,
                    MacPattern::Alignment => NSHapticFeedbackPattern::Alignment,
                    MacPattern::LevelChange => NSHapticFeedbackPattern::LevelChange,
                },
                NSHapticFeedbackPerformanceTime::Now,
            );
        })
    }

    /// The same, handing each pattern to `perform` at its time instead of to
    /// the trackpad, so that a test can see them without anyone feeling them.
    #[doc(hidden)]
    #[must_use]
    pub fn performing(perform: impl Fn(MacPattern) + 'static) -> Option<Self> {
        MainThreadMarker::new().map(|_| Self {
            perform: Rc::new(perform),
            spacing: Spacing::default(),
            later: RefCell::default(),
        })
    }

    /// Lets go of what has not played yet.
    fn quiet(&self) {
        for timer in self.later.take() {
            timer.invalidate();
        }
    }

    fn after(&self, ms: f64, pattern: MacPattern) {
        let wait = Duration::from_millis(1).mul_f64(ms).as_secs_f64();
        let perform = Rc::clone(&self.perform);
        let block = RcBlock::new(move |_: NonNull<NSTimer>| perform(pattern));
        // SAFETY: the timer runs on the main run loop, the thread this was
        // made on (`performing` makes it nowhere else), so the block need not
        // be `Send`. The timer copies it and lets it go once it has fired.
        #[allow(unsafe_code, reason = "a block that runs on the thread it was made on")]
        let timer = unsafe { NSTimer::timerWithTimeInterval_repeats_block(wait, false, &block) };
        // The common modes include the one a drag runs in, where a cue is
        // most often felt.
        // SAFETY: the mode is a constant string Foundation exports for the
        // life of the process.
        #[allow(unsafe_code, reason = "reading Foundation's constant")]
        unsafe {
            NSRunLoop::mainRunLoop().addTimer_forMode(&timer, NSRunLoopCommonModes);
        }
        self.later.borrow_mut().push(timer);
    }
}

impl core::fmt::Debug for MacHaptics {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MacHaptics").finish_non_exhaustive()
    }
}

impl Drop for MacHaptics {
    fn drop(&mut self) {
        self.quiet();
    }
}

impl Haptics for MacHaptics {
    fn play(&self, cue: Cue) -> Result<(), Refusal> {
        let patterns = cue.mac();
        if patterns.is_empty() {
            return Err(Refusal::Unsupported);
        }
        if self.spacing.allows(cue, Instant::now()) {
            // The hand is on the newest thing: what an older cue had left to
            // say is dropped.
            self.quiet();
            for (ms, pattern) in patterns {
                if ms > 0.0 {
                    self.after(ms, pattern);
                } else {
                    (self.perform)(pattern);
                }
            }
        }
        Ok(())
    }
}
