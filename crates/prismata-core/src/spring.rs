//! Port of `core/assets/core/spring.js`, in its operand order.

use alloc::borrow::ToOwned;
use alloc::vec;
use core::f64::consts::PI;

use crate::js::{self, JsValue};
use crate::math;

use crate::ported as k;

/// A spring, normalised: every field finite, stiffness and mass positive,
/// damping not negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    /// Stiffness.
    pub stiffness: f64,
    /// Damping.
    pub damping: f64,
    /// Mass.
    pub mass: f64,
}

impl Spring {
    /// The object `normaliseSpring` returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        JsValue::Object(vec![
            ("stiffness".to_owned(), JsValue::Number(self.stiffness)),
            ("damping".to_owned(), JsValue::Number(self.damping)),
            ("mass".to_owned(), JsValue::Number(self.mass)),
        ])
    }

    /// The undamped angular frequency, `sqrt(k / m)`.
    #[must_use]
    pub fn omega(&self) -> f64 {
        math::sqrt(self.stiffness / self.mass)
    }

    /// The damping ratio, `d / (2 sqrt(k m))`.
    #[must_use]
    pub fn zeta(&self) -> f64 {
        self.damping / (2.0 * math::sqrt(self.stiffness * self.mass))
    }
}

/// `normaliseSpring(spec)`. A field counts only if it is already a finite
impl Spring {
    /// A spring from typed fields, normalised as `normaliseSpring` normalises
    /// them: a stiffness or mass that is not finite and positive, or a damping
    /// that is not finite and non-negative, takes `spring.js`'s default.
    #[must_use]
    pub fn new(stiffness: f64, damping: f64, mass: f64) -> Self {
        let pick = |value: f64, ok: bool, default: f64| {
            if value.is_finite() && ok {
                value
            } else {
                default
            }
        };
        Self {
            stiffness: pick(stiffness, stiffness > 0.0, k::DEFAULT_STIFFNESS),
            damping: pick(damping, damping >= 0.0, k::DEFAULT_DAMPING),
            mass: pick(mass, mass > 0.0, k::DEFAULT_MASS),
        }
    }

    /// A recipe's spring.
    #[must_use]
    pub fn of(recipe: &crate::generated::motion::RecipeSpring) -> Self {
        Self::new(recipe.stiffness, recipe.damping, recipe.mass)
    }

    /// The settle time of `spring.js`'s `settleTime`, in milliseconds.
    #[must_use]
    pub fn settle_ms(self) -> f64 {
        settle(self)
    }
}

/// number in range (no `Number()` coercion, unlike `preferences.js`).
#[must_use]
pub fn normalise_spring(spec: &JsValue) -> Spring {
    let empty = JsValue::Undefined;
    let s = if spec.truthy() && spec.is_object() {
        spec
    } else {
        &empty
    };
    let field = |name: &str, ok: fn(f64) -> bool, default: f64| match s.get(name) {
        JsValue::Number(n) if n.is_finite() && ok(*n) => *n,
        _ => default,
    };
    Spring {
        stiffness: field("stiffness", |v| v > 0.0, k::DEFAULT_STIFFNESS),
        damping: field("damping", |v| v >= 0.0, k::DEFAULT_DAMPING),
        mass: field("mass", |v| v > 0.0, k::DEFAULT_MASS),
    }
}

/// `dampingRatio(spec)`.
#[must_use]
pub fn damping_ratio(spec: &JsValue) -> f64 {
    normalise_spring(spec).zeta()
}

/// The displacement curve `sampleSpring` draws, for a normalised spring and a
/// time already made non-negative. 0 at rest before release, towards 1.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "spring.js tests zeta === 1 exactly, and so must the port"
)]
pub fn sample(spring: Spring, t: f64) -> f64 {
    let Spring {
        stiffness,
        damping,
        mass,
    } = spring;
    let omega = math::sqrt(stiffness / mass);
    let zeta = damping / (2.0 * math::sqrt(stiffness * mass));
    if zeta < 1.0 {
        let omega_d = omega * math::sqrt(1.0 - zeta * zeta);
        let envelope = math::exp(-zeta * omega * t);
        return 1.0
            - envelope
                * (math::cos(omega_d * t) + (zeta * omega / omega_d) * math::sin(omega_d * t));
    }
    if zeta == 1.0 {
        return 1.0 - math::exp(-omega * t) * (1.0 + omega * t);
    }
    let root = omega * math::sqrt(zeta * zeta - 1.0);
    let a = -zeta * omega + root;
    let b = -zeta * omega - root;
    1.0 - (b * math::exp(a * t) - a * math::exp(b * t)) / (b - a)
}

/// `sampleSpring(spec, tSeconds)`: `t` is `Math.max(0, Number(t) || 0)`.
#[must_use]
pub fn sample_spring(spec: &JsValue, t_seconds: &JsValue) -> f64 {
    let n = js::to_number(t_seconds);
    let t = js::max(0.0, if n.is_nan() || n == 0.0 { 0.0 } else { n });
    sample(normalise_spring(spec), t)
}

/// `settleTime(spec)`, in whole milliseconds: the first millisecond at which
/// the curve is within `REST_DISPLACEMENT` of 1 and moving slower than
/// `REST_VELOCITY` per second, or `MAX_SETTLE_MS`.
#[must_use]
pub fn settle_time(spec: &JsValue) -> f64 {
    settle(normalise_spring(spec))
}

fn settle(spring: Spring) -> f64 {
    let mut previous = sample(spring, 0.0);
    for ms in 1..=k::MAX_SETTLE_MS {
        let current = sample(spring, f64::from(ms) * k::SETTLE_STEP_SECONDS);
        let displacement = (1.0 - current).abs();
        let velocity = (current - previous).abs() / k::SETTLE_STEP_SECONDS;
        if displacement < k::REST_DISPLACEMENT && velocity < k::REST_VELOCITY {
            return f64::from(ms);
        }
        previous = current;
    }
    f64::from(k::MAX_SETTLE_MS)
}

/// `overshoots(spec)`.
#[must_use]
pub fn overshoots(spec: &JsValue) -> bool {
    damping_ratio(spec) < 1.0
}

/// `peakOvershoot(spec)`: the peak beyond the target as a fraction of travel.
#[must_use]
pub fn peak_overshoot(spec: &JsValue) -> f64 {
    let zeta = damping_ratio(spec);
    if zeta >= 1.0 {
        return 0.0;
    }
    math::exp(-PI * zeta / math::sqrt(1.0 - zeta * zeta))
}

/// What `toPlatform(spec)` returns: the recipe in `SwiftUI`'s, Compose's and
/// the web's parameters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Platform {
    /// `SwiftUI` `response`, seconds, four places.
    pub response: f64,
    /// `SwiftUI` `dampingFraction` and Compose `dampingRatio`, four places.
    pub damping_fraction: f64,
    /// Compose `stiffness`, four places.
    pub stiffness: f64,
    /// The normalised spring.
    pub web: Spring,
}

fn four_places(x: f64) -> f64 {
    js::string_to_number(&js::to_fixed(x, k::PLATFORM_PLACES))
}

/// `toPlatform(spec)`.
#[must_use]
pub fn to_platform(spec: &JsValue) -> Platform {
    let spring = normalise_spring(spec);
    let zeta = spring.zeta();
    Platform {
        response: four_places(2.0 * PI * math::sqrt(spring.mass / spring.stiffness)),
        damping_fraction: four_places(zeta),
        stiffness: four_places(spring.stiffness),
        web: spring,
    }
}

impl Platform {
    /// The object `toPlatform` returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        let pair = |a: &str, x: f64, b: &str, y: f64| {
            JsValue::Object(vec![
                (a.to_owned(), JsValue::Number(x)),
                (b.to_owned(), JsValue::Number(y)),
            ])
        };
        JsValue::Object(vec![
            (
                "swiftUI".to_owned(),
                pair(
                    "response",
                    self.response,
                    "dampingFraction",
                    self.damping_fraction,
                ),
            ),
            (
                "compose".to_owned(),
                pair(
                    "dampingRatio",
                    self.damping_fraction,
                    "stiffness",
                    self.stiffness,
                ),
            ),
            ("web".to_owned(), self.web.to_js()),
        ])
    }
}
