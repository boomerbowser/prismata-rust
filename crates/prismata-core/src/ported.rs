// lint-tokens: ported-constants
//! Values that exist only in core's JavaScript (`prismata.js`, `preferences.js`,
//! `state.js`, `spring.js`), not in any JSON core publishes.
//!
//! A port has to carry them to agree with core, and the library's rule is that
//! no value is typed in (design 01 §1.5). Both cannot hold, so this file is the
//! one place they live, each cited to the function it was read from in core
//! 4.0.0 (`4c3769c`; line numbers before the 4.0 entries are 3.2.1's, `8f8dfe1`), and `lint-tokens` counts it as an exemption it reports by name.
//! Finding S-06 / export need X-2: core should publish these as data, after
//! which this file is generated like the rest.

/// `prismata.js` line 58: how far a light-mode shadow's ink leans to the
/// palette's companion.
pub const SHADOW_TINT_LIGHT: f64 = 0.34;
/// `prismata.js` line 58, dark mode.
pub const SHADOW_TINT_DARK: f64 = 0.40;
/// `prismata.js` line 59: the light-mode shadow's base ink, before the tint.
pub const SHADOW_BASE_LIGHT: [f64; 3] = [39.0, 24.0, 68.0];
/// `prismata.js` line 59, dark mode.
pub const SHADOW_BASE_DARK: [f64; 3] = [0.0, 0.0, 0.0];
/// `prismata.js` line 62: the cast shadow's alpha, written as text and
/// interpolated as text (`'.18'`, never a number).
pub const SHADOW_CAST_ALPHA: (&str, &str) = (".18", ".55");
/// `prismata.js` line 62: the contact shadow's alpha, as text.
pub const SHADOW_CONTACT_ALPHA: (&str, &str) = (".15", ".50");
/// `prismata.js` line 62: the rim highlight, a complete CSS colour.
pub const HIGHLIGHT: (&str, &str) = ("rgba(255,255,255,.85)", "rgba(255,255,255,.17)");

/// `prismata.js` lines 73, 74, 78: each atmosphere layer's strength per unit of
/// the atmosphere preference, light then dark.
pub const ATMOSPHERE_ONE: (f64, f64) = (0.24, 0.29);
/// See [`ATMOSPHERE_ONE`].
pub const ATMOSPHERE_TWO: (f64, f64) = (0.19, 0.23);
/// See [`ATMOSPHERE_ONE`].
pub const ATMOSPHERE_GLOW: (f64, f64) = (0.14, 0.18);
/// `prismata.js` line 79: Frost's fill is the translucency plus this, capped.
pub const ACRYLIC_LIFT: f64 = 0.1;
/// `prismata.js` line 79: the cap.
pub const ACRYLIC_CAP: f64 = 0.94;
/// `prismata.js` line 148: the control edge's alpha.
pub const CONTROL_EDGE_ALPHA: f64 = 0.18;
/// `prismata.js` line 182: the four focus feathers, percent, light then dark.
pub const FOCUS_FEATHERS: ([f64; 4], [f64; 4]) =
    ([46.0, 30.0, 17.0, 8.0], [56.0, 38.0, 22.0, 11.0]);
/// `prismata.js` line 188: the focus lift's alpha.
pub const FOCUS_SHADOW_ALPHA: f64 = 0.27;
/// `prismata.js` 4.0 `resolve`: the control sheen's mix of `--pr-decorative`,
/// percent, light then dark.
pub const CONTROL_COLOR_MIX: (f64, f64) = (8.4, 7.0);
/// `prismata.js` 4.0 `resolve`: the control light's mix of `--pr-glow`.
pub const CONTROL_LIGHT_MIX: (f64, f64) = (12.6, 9.8);
/// `prismata.js` 4.0 `resolve`: the focus core's width.
pub const FOCUS_CORE_WIDTH: &str = "2px";
/// `prismata.js` 4.0 `resolve`: the focus core's offset.
pub const FOCUS_CORE_OFFSET: &str = "3px";
/// `prismata.js` 4.0 `resolve`: the focus halo's layers as (blur, spread,
/// feather number).
pub const FOCUS_RING_HALO: [(f64, f64, f64); 4] = [
    (6.0, 1.0, 1.0),
    (16.0, 3.0, 2.0),
    (30.0, 6.0, 3.0),
    (54.0, 11.0, 4.0),
];
/// `prismata.js` 4.0 `resolve`: the lift beneath the focus halo.
pub const FOCUS_RING_LIFT: [&str; 2] = [
    "0 8px 18px var(--pr-focus-feather-2)",
    "0 22px 40px var(--pr-focus-shadow)",
];
/// `prismata.js` 4.0 `resolve`: compact density tightens leading by this.
pub const COMPACT_LEADING: f64 = 0.92;
/// `prismata.js` 4.0 `resolve`: a symbol well's size before `icon.well` (R-66).
pub const SYMBOL_WELL_BASE: f64 = 32.0;
/// `prismata.js` 4.0 `resolve`: the dark dialog rim over an overlay (R-53).
pub const DIALOG_RIM_DARK: &str = "rgba(255, 255, 255, 0.4)";
/// `prismata.js` line 241: the edge's alpha, light then dark.
pub const EDGE_ALPHA: (f64, f64) = (0.25, 0.34);

/// `prismata.js` line 254: `--pr-shadow-content`'s layers as (y, blur)
/// coefficients of the elevation factor.
pub const SHADOW_CONTENT: [(f64, f64); 2] = [(2.0, 3.0), (7.0, 15.0)];
/// `prismata.js` line 255: `--pr-shadow-panel`'s rim, then its two layers.
pub const SHADOW_PANEL_RIM: &str = "inset 0 1px 0 ";
/// See [`SHADOW_PANEL_RIM`].
pub const SHADOW_PANEL: [(f64, f64); 2] = [(3.0, 5.0), (14.0, 28.0)];
/// `prismata.js` line 269: `--pr-shadow-float`'s two rims, then its two layers.
pub const SHADOW_FLOAT_RIMS: (&str, &str) = ("inset 0 2px 1px ", "inset 0 -1px 1px ");
/// See [`SHADOW_FLOAT_RIMS`].
pub const SHADOW_FLOAT: [(f64, f64); 2] = [(4.0, 7.2), (12.8, 24.0)];
/// The unit every resolved length is written in.
pub const PX: &str = "px";
/// The unit every resolved duration is written in.
pub const MS: &str = "ms";

/// Percentages: preferences are stored as percent and used as fractions
/// (`prismata.js` line 46, `state.js` line 53).
pub const PERCENT: f64 = 100.0;
/// `prismata.js` line 47 and `preferences.js` line 86: durations are rounded to
/// hundredths of a millisecond.
pub const DURATION_PRECISION: f64 = 100.0;
/// `prismata.js` line 30: `rgba()` alphas are written to three places.
pub const ALPHA_PLACES: usize = 3;

// ---- spring.js (spike S-07) ----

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

// ---- fidelity.js ----

/// `fidelity.js` line 128: under `auto`, a device reporting this much memory
/// (GB) or less resolves to `lite`.
pub const LITE_MAX_DEVICE_MEMORY: f64 = 2.0;
/// `fidelity.js` line 129: a mobile device with this many cores or fewer
/// resolves to `lite` under `auto`.
pub const LITE_MAX_MOBILE_CORES: f64 = 4.0;
