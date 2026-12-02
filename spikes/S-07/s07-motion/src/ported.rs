// lint-tokens: ported-constants
//! Values that exist only in `spring.js`, not in any JSON core publishes
//! (S-07 finding; export need X-2). Cited to `spring.js` at core `51e876c`.

/// `REST_DISPLACEMENT` (line 31): rest is within this fraction of the target.
pub const REST_DISPLACEMENT: f64 = 0.001;
/// `REST_VELOCITY` (line 32): and moving slower than this fraction per second.
pub const REST_VELOCITY: f64 = 0.001;
/// `MAX_SETTLE_MS` (line 36): a settle time always terminates. The same 5000
/// is `motion.maxDuration` in the tokens: one value stated twice.
pub const MAX_SETTLE_MS: u32 = 5000;
/// `DEFAULTS` (line 38): what a missing or invalid field becomes.
pub const DEFAULT_STIFFNESS: f64 = 180.0;
/// See [`DEFAULT_STIFFNESS`].
pub const DEFAULT_DAMPING: f64 = 22.0;
/// See [`DEFAULT_STIFFNESS`].
pub const DEFAULT_MASS: f64 = 1.0;
/// `settleTime` (line 86): it samples once a millisecond.
pub const SETTLE_STEP_SECONDS: f64 = 0.001;
/// `toPlatform` (line 120): platform parameters are written to four places.
pub const PLATFORM_PLACES: usize = 4;
