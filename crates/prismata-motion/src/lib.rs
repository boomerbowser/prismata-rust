//! Prismata's motion engine (design 03), first slice: springs in closed form.
//!
//! A [`Motion`] is one animated value: core's damped oscillator, solved for
//! any start position and velocity, so it can be retargeted in flight and can
//! take over from a finger with no seam (design 03 §2, §6). It is a value, not
//! a timer: it holds no clock and asks for nothing. The caller supplies the
//! time, which is also how a tier-3 host drives it (design 03 §10).
//!
//! Brought in from spike S-07 by plan entry F-04. The tiers, their channels and
//! the device classes are generated from core
//! (`prismata_core::generated::motion`); resolving one and measuring the
//! budgets are the rest of that entry.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod material;
pub mod timing;

use prismata_core::generated::flat::motion::MAX_DURATION;
use prismata_core::generated::motion::Recipe;
use prismata_core::generated::tokens::semantic::range::MOTION_SPEED_RANGE;
use prismata_core::math;
use prismata_core::ported::{REST_DISPLACEMENT, REST_VELOCITY, SETTLE_STEP_SECONDS};
use prismata_core::spring::Spring;

/// One animated value: a spring from where it was to where it is going.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    spring: Spring,
    from: f64,
    target: f64,
    velocity: f64,
    start: f64,
    speed: f64,
    reduced: bool,
}

#[derive(Clone, Copy)]
enum Regime {
    Under { decay: f64, omega_d: f64 },
    Critical { omega: f64 },
    Over { r1: f64, r2: f64 },
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

impl Motion {
    /// A motion released from rest at `from` towards `to`, at time `start`
    /// (seconds, on the caller's clock).
    ///
    /// Floating point is fenced (design 09 §2): a non-finite `to` leaves the
    /// value at rest where it is; a non-finite `from` starts it at its target.
    #[must_use]
    pub fn new(spring: Spring, from: f64, to: f64, start: f64) -> Self {
        Self::with_velocity(spring, from, to, 0.0, start)
    }

    /// A motion released at `from` already moving at `velocity` (units per
    /// second), as when a finger lets go.
    #[must_use]
    pub fn with_velocity(spring: Spring, from: f64, to: f64, velocity: f64, start: f64) -> Self {
        let (from, to) = match (from.is_finite(), to.is_finite()) {
            (true, true) => (from, to),
            (true, false) => (from, from),
            (false, true) => (to, to),
            (false, false) => (0.0, 0.0),
        };
        Self {
            spring,
            from,
            target: to,
            velocity: finite_or(velocity, 0.0),
            start: finite_or(start, 0.0),
            speed: 1.0,
            reduced: false,
        }
    }

    /// A motion that plays a recipe's spring, or `None` for a recipe with no
    /// spring: a continuous indicator, which only pending work may start
    /// (design 03 §7).
    #[must_use]
    pub fn for_recipe(recipe: &Recipe, from: f64, to: f64, start: f64) -> Option<Self> {
        recipe
            .spring
            .as_ref()
            .map(|spring| Self::new(Spring::of(spring), from, to, start))
    }

    /// Under reduced motion (the `still` tier) the value is at its target in
    /// the frame of the change, and nothing moves.
    #[must_use]
    pub fn reduced(mut self) -> Self {
        self.reduced = true;
        self
    }

    /// The person's motion-speed factor (design 03 §2). As `resolveDuration`
    /// does, it is clamped to core's range and anything not finite and
    /// positive reads as 1. At no speed does the motion outlast core's
    /// duration ceiling: a slow factor is raised just enough to settle by it.
    #[must_use]
    pub fn speed(mut self, factor: f64) -> Self {
        let requested = if factor.is_finite() && factor > 0.0 {
            factor.clamp(MOTION_SPEED_RANGE.min, MOTION_SPEED_RANGE.max)
        } else {
            1.0
        };
        // Only a slower-than-authored speed can reach the ceiling: every
        // recipe settles within its authored duration, far inside it.
        self.speed = if requested < 1.0 {
            let fastest_needed = settled_for_good_ms(self.spring) / MAX_DURATION;
            if requested < fastest_needed {
                fastest_needed
            } else {
                requested
            }
        } else {
            requested
        };
        self
    }

    /// Where the value is going.
    #[must_use]
    pub fn target(&self) -> f64 {
        self.target
    }

    #[allow(
        clippy::float_cmp,
        reason = "the regimes are chosen exactly as spring.js chooses them"
    )]
    fn regime(&self) -> Regime {
        let omega = self.spring.omega();
        let zeta = self.spring.zeta();
        if zeta < 1.0 {
            Regime::Under {
                decay: zeta * omega,
                omega_d: omega * math::sqrt(1.0 - zeta * zeta),
            }
        } else if zeta == 1.0 {
            Regime::Critical { omega }
        } else {
            let root = omega * math::sqrt(zeta * zeta - 1.0);
            Regime::Over {
                r1: -zeta * omega + root,
                r2: -zeta * omega - root,
            }
        }
    }

    /// Displacement from the target and its rate, `tau` spring-seconds after
    /// the start.
    #[allow(
        clippy::many_single_char_names,
        reason = "the textbook names of the solution's terms"
    )]
    fn solve(&self, tau: f64) -> (f64, f64) {
        let y0 = self.from - self.target;
        let v0 = self.velocity / self.speed;
        let omega2 = self.spring.stiffness / self.spring.mass;
        let (y, v) = match self.regime() {
            Regime::Under { decay, omega_d } => {
                let e = math::exp(-decay * tau);
                let (c, s) = (math::cos(omega_d * tau), math::sin(omega_d * tau));
                let y = e * (y0 * c + ((v0 + decay * y0) / omega_d) * s);
                let v = e * (v0 * c - ((decay * v0 + omega2 * y0) / omega_d) * s);
                (y, v)
            }
            Regime::Critical { omega } => {
                let e = math::exp(-omega * tau);
                let b = v0 + omega * y0;
                (e * (y0 + b * tau), e * (v0 - omega * b * tau))
            }
            Regime::Over { r1, r2 } => {
                let c1 = (v0 - r2 * y0) / (r1 - r2);
                let c2 = y0 - c1;
                let (e1, e2) = (math::exp(r1 * tau), math::exp(r2 * tau));
                (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
            }
        };
        // Spring time runs `speed` times as fast as the caller's clock.
        (y, v * self.speed)
    }

    /// Spring-seconds since the start, with a non-finite time read as the
    /// start (NaN, -∞) or as long after it (+∞).
    fn tau(&self, t: f64) -> f64 {
        if t.is_nan() {
            0.0
        } else if t == f64::INFINITY {
            f64::MAX
        } else {
            ((t - self.start) * self.speed).max(0.0)
        }
    }

    /// The value at time `t`. At or before the start it is exactly where the
    /// motion began, so a retarget never moves it.
    #[must_use]
    pub fn position(&self, t: f64) -> f64 {
        let tau = self.tau(t);
        if self.reduced {
            self.target
        } else if tau <= 0.0 {
            self.from
        } else {
            let y = self.solve(tau).0;
            if y.is_finite() {
                self.target + y
            } else {
                self.target
            }
        }
    }

    /// The rate of change at time `t`, units per second of the caller's clock.
    #[must_use]
    pub fn velocity(&self, t: f64) -> f64 {
        let tau = self.tau(t);
        if self.reduced {
            0.0
        } else if tau <= 0.0 {
            self.velocity
        } else {
            finite_or(self.solve(tau).1, 0.0)
        }
    }

    /// The acceleration at time `t`, from the equation of motion. It changes
    /// at a retarget, because the force follows the new target; position and
    /// velocity do not.
    #[must_use]
    pub fn acceleration(&self, t: f64) -> f64 {
        let y = self.position(t) - self.target;
        let v = self.velocity(t) / self.speed;
        let a = -(self.spring.stiffness / self.spring.mass) * y
            - (self.spring.damping / self.spring.mass) * v;
        a * self.speed * self.speed
    }

    /// Changes the target at time `t`, keeping the position and velocity the
    /// motion has then. A non-finite target is refused: the motion holds.
    pub fn retarget(&mut self, t: f64, to: f64) {
        if !to.is_finite() {
            return;
        }
        let (p, v) = (self.position(t), self.velocity(t));
        *self = Self {
            from: p,
            velocity: v,
            target: to,
            start: finite_or(t, self.start),
            ..*self
        };
    }

    /// At rest by `spring.js`'s definition, read as a fraction of this
    /// motion's own travel: within `REST_DISPLACEMENT` of the target and
    /// slower than `REST_VELOCITY` of the travel per second.
    #[must_use]
    pub fn at_rest(&self, t: f64) -> bool {
        if self.reduced {
            return true;
        }
        let travel = (self.from - self.target)
            .abs()
            .max((self.velocity / self.speed).abs());
        if travel == 0.0 {
            return true;
        }
        let displacement = (self.position(t) - self.target).abs() / travel;
        let velocity = (self.velocity(t) / self.speed).abs() / travel;
        displacement < REST_DISPLACEMENT && velocity < REST_VELOCITY
    }

    /// Whether a frame is needed at time `t`: false at rest (design 03 §7).
    #[must_use]
    pub fn needs_frame(&self, t: f64) -> bool {
        !self.at_rest(t)
    }
}

/// The milliseconds after which a spring released from rest stays at rest,
/// sampled each millisecond up to the ceiling. An under-damped spring can pass
/// the rest test at one instant and fail it on its next swing, so this is the
/// last failing millisecond plus one, not the first passing one.
fn settled_for_good_ms(spring: Spring) -> f64 {
    let unit = Motion::new(spring, 0.0, 1.0, 0.0);
    let mut last_moving = 0.0f64;
    let mut ms = 0.0f64;
    while ms <= MAX_DURATION {
        if !unit.at_rest(ms * SETTLE_STEP_SECONDS) {
            last_moving = ms;
        }
        ms += 1.0;
    }
    (last_moving + 1.0).min(MAX_DURATION)
}
