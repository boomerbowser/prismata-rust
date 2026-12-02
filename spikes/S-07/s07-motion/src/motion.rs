//! The engine's own solution: the same oscillator, from any position and
//! velocity, so that a motion can be retargeted in flight (design 03 §2) and
//! handed over from a finger (§6). `spring.js` solves only the release from
//! rest; `tests/behaviour.rs` shows this solution draws its curve.
//!
//! Time is the caller's, in seconds. Nothing here holds a clock or a timer:
//! a motion is a value, and asking it about a time is all there is.

use s06_core::math;

use crate::ported as k;
use crate::spring::Spring;

/// One animated value: a spring from where it was to where it is going.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    spring: Spring,
    from: f64,
    target: f64,
    velocity: f64,
    start: f64,
    reduced: bool,
}

#[derive(Clone, Copy)]
enum Regime {
    Under { decay: f64, omega_d: f64 },
    Critical { omega: f64 },
    Over { r1: f64, r2: f64 },
}

impl Motion {
    /// A motion released from rest at `from` towards `to`, at time `start`.
    #[must_use]
    pub fn new(spring: Spring, from: f64, to: f64, start: f64) -> Self {
        Self::with_velocity(spring, from, to, 0.0, start)
    }

    /// A motion released at `from` already moving at `velocity` (units per
    /// second), as when a finger lets go.
    #[must_use]
    pub fn with_velocity(spring: Spring, from: f64, to: f64, velocity: f64, start: f64) -> Self {
        Self {
            spring,
            from,
            target: to,
            velocity,
            start,
            reduced: false,
        }
    }

    /// Under reduced motion (the `still` tier) the value is at its target in
    /// the frame of the change, and nothing moves.
    #[must_use]
    pub fn reduced(mut self) -> Self {
        self.reduced = true;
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

    /// Displacement from the target and its rate, `tau` seconds after start.
    #[allow(
        clippy::many_single_char_names,
        reason = "the textbook names of the solution's terms"
    )]
    fn solve(&self, tau: f64) -> (f64, f64) {
        let y0 = self.from - self.target;
        let v0 = self.velocity;
        let omega2 = self.spring.stiffness / self.spring.mass;
        match self.regime() {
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
        }
    }

    /// The value at time `t`. Before or at the start it is exactly where the
    /// motion began, so a retarget never moves it.
    #[must_use]
    pub fn position(&self, t: f64) -> f64 {
        let tau = t - self.start;
        if self.reduced {
            self.target
        } else if tau <= 0.0 {
            self.from
        } else {
            self.target + self.solve(tau).0
        }
    }

    /// The rate of change at time `t`, units per second.
    #[must_use]
    pub fn velocity(&self, t: f64) -> f64 {
        let tau = t - self.start;
        if self.reduced {
            0.0
        } else if tau <= 0.0 {
            self.velocity
        } else {
            self.solve(tau).1
        }
    }

    /// The acceleration at time `t`, from the equation of motion. It changes
    /// at a retarget, because the force follows the new target; position and
    /// velocity do not.
    #[must_use]
    pub fn acceleration(&self, t: f64) -> f64 {
        let y = self.position(t) - self.target;
        let v = self.velocity(t);
        -(self.spring.stiffness / self.spring.mass) * y
            - (self.spring.damping / self.spring.mass) * v
    }

    /// Changes the target at time `t`, keeping the position and velocity the
    /// motion has at `t`.
    pub fn retarget(&mut self, t: f64, to: f64) {
        let (p, v) = (self.position(t), self.velocity(t));
        *self = Self {
            from: p,
            velocity: v,
            target: to,
            start: t,
            ..*self
        };
    }

    /// At rest by `spring.js`'s definition: within `REST_DISPLACEMENT` of the
    /// target and slower than `REST_VELOCITY` per second.
    #[must_use]
    pub fn at_rest(&self, t: f64) -> bool {
        self.reduced
            || ((self.position(t) - self.target).abs() < k::REST_DISPLACEMENT
                && self.velocity(t).abs() < k::REST_VELOCITY)
    }

    /// Whether a frame is needed at time `t`. False at rest: nothing moves,
    /// and the engine asks for nothing (design 03 §7).
    #[must_use]
    pub fn needs_frame(&self, t: f64) -> bool {
        !self.at_rest(t)
    }
}
