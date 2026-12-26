//! How scrolling moves on each system (design 04 §3.6).
//!
//! These are the systems' own numbers and curves, measured in spike S-09 §6
//! from each system's own view, and not Prismata's: a person's hand knows how
//! their phone scrolls. Everything here is a formula of the time since a finger
//! left, so a frame that is late lands where it should.
//!
//! Nothing asks which system it runs on. The host says so ([`Feel`]), and every
//! one of them is tested on any.

use std::time::Duration;

/// A moment as a number of seconds.
fn seconds(time: Duration) -> f64 {
    time.as_secs_f64()
}

/// Whose scrolling it is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Feel {
    /// iPhone and iPad.
    Ios,
    /// A Mac. Its events carry the glide, and only the edge is the library's.
    Mac,
    /// Android, whose glide depends on how fine its screen is.
    Android {
        /// Pixels to a point.
        density: f64,
    },
    /// Windows and Linux: what is delivered is what is done.
    Desktop,
    /// A television: the focus scrolls, and nothing else does.
    Room,
}

/// How long and how far a finger does before it means something, where a system
/// says so.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hand {
    /// How far a finger goes before it drags, in points.
    pub slop: f64,
    /// How long it rests before it asks for a menu.
    pub hold: Duration,
    /// How soon a second tap comes to be a double one.
    pub double: Duration,
    /// How near to the first it is, in points.
    pub near: f64,
}

impl Feel {
    /// What a finger, or a mouse, means on this system.
    #[must_use]
    pub fn hand(self, finger: bool) -> Hand {
        // Each system's own: UIKit's recognisers, Android's ViewConfiguration,
        // and SM_CXDRAG and the double-click time of a desktop.
        let (slop, hold, double, near) = match (self, finger) {
            (Self::Android { .. }, true) => (8.0, 400, 300, 100.0), // lint-tokens: allow(Android's ViewConfiguration)
            (_, true) => (10.0, 500, 350, 45.0), // lint-tokens: allow(UIKit's recognisers)
            (_, false) => (4.0, 500, 500, 4.0), // lint-tokens: allow(a desktop's drag and double click)
        };
        Hand {
            slop,
            hold: Duration::from_millis(hold),
            double: Duration::from_millis(double),
            near,
        }
    }

    /// Whether content is pulled past its end, or stays there. Android
    /// stretches the picture of it instead ([`stretched`](Self::stretched)).
    #[must_use]
    pub fn pulls(self) -> bool {
        matches!(self, Self::Ios | Self::Mac)
    }

    /// How far past its end content is shown, for a finger that went `pulled`
    /// past it, in a view `room` long.
    #[must_use]
    pub fn band(self, pulled: f64, room: f64) -> f64 {
        let Some((give, slack)) = self.elastic().filter(|_| room > 0.0) else {
            return 0.0;
        };
        let by = (pulled.abs() - slack).max(0.0);
        (room * (1.0 - 1.0 / (by * give / room + 1.0))).copysign(pulled)
    }

    /// How far a finger went, for content that is shown `past` its end: a
    /// finger that catches it on its way back goes on from there.
    #[must_use]
    pub fn pulled(self, past: f64, room: f64) -> f64 {
        let Some((give, slack)) = self.elastic().filter(|_| room > 0.0) else {
            return 0.0;
        };
        let share = (past.abs() / room).min(1.0 - f64::EPSILON);
        if share <= 0.0 {
            return 0.0;
        }
        (room / give * (1.0 / (1.0 - share) - 1.0) + slack).copysign(past)
    }

    /// How much of a finger's way content gives past its end, and how far it
    /// goes before it gives at all.
    fn elastic(self) -> Option<(f64, f64)> {
        match self {
            Self::Ios => Some((0.55, 0.0)), // lint-tokens: allow(S-09 6, UIScrollView)
            Self::Mac => Some((0.075, 28.0)), // lint-tokens: allow(S-09 6, NSScrollView)
            _ => None,
        }
    }

    /// How much of its full stretch Android gives a pull of this much of the
    /// view's length, from 0 to 1.
    #[must_use]
    pub fn stretched(self, pulled: f64) -> f64 {
        const FULL: f64 = 0.016; // lint-tokens: allow(EdgeEffect's intensity)
        const BEND: f64 = 0.33; // lint-tokens: allow(EdgeEffect's scroll constant)
        if !matches!(self, Self::Android { .. }) {
            return 0.0;
        }
        let far = pulled.abs().min(1.0);
        let curve = 1.0 - (-far * core::f64::consts::E / BEND).exp();
        ((FULL * far + FULL * curve) / (2.0 * FULL)).copysign(pulled)
    }
}

/// Where a point of Android's stretched picture is read from. `at` is its place
/// in the view, from 0 at the end that is pulled, and `stretch` is 1 at full.
#[must_use]
pub fn stretch_reads(at: f64, stretch: f64) -> f64 {
    const MOST: f64 = 0.032; // lint-tokens: allow(EdgeEffect at full stretch)
    const STRENGTH: f64 = 0.7; // lint-tokens: allow(the stretch shader's own)
    let over = MOST * stretch;
    let off = 1.0 - at;
    1.0 / (1.0 + over) - off / (1.0 + over * (1.0 - STRENGTH + STRENGTH * off))
}

// ------------------------------------------------------------------- a glide

/// Content that goes on after the finger left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glide {
    /// The speed it left at, in points a second.
    speed: f64,
    curve: Curve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Curve {
    /// The speed keeps this much of itself each second, as a logarithm.
    Decay { rate: f64 },
    /// Android's: this far, over this many seconds, along its spline.
    Spline { far: f64, lasts: f64 },
}

/// What is left of iOS's speed after a millisecond.
const NORMAL: f64 = 0.998; // lint-tokens: allow(UIScrollView.DecelerationRate.normal)
/// The same, for content that comes to rest at stops.
const FAST: f64 = 0.99; // lint-tokens: allow(UIScrollView.DecelerationRate.fast)
/// The speed at which iOS's glide is over, in points a second.
const STILL: f64 = 10.0; // lint-tokens: allow(S-09 6, UIScrollView)
const MILLI: f64 = 1000.0; // lint-tokens: allow(milliseconds to a second)

impl Glide {
    /// The glide after a finger left at `speed` points a second. `fast` is for
    /// what comes to rest at stops, as a carousel. Nothing where the system has
    /// none of its own, or the finger was as good as still.
    #[must_use]
    pub fn new(feel: Feel, speed: f64, fast: bool) -> Option<Self> {
        if !speed.is_finite() {
            return None;
        }
        match feel {
            Feel::Ios => {
                let rate = MILLI * if fast { FAST } else { NORMAL }.ln();
                let curve = Curve::Decay { rate };
                (speed.abs() > STILL).then_some(Self { speed, curve })
            }
            Feel::Android { density } => {
                // ViewConfiguration's least and most, and OverScroller's own.
                const LEAST: f64 = 50.0; // lint-tokens: allow(getScaledMinimumFlingVelocity)
                const MOST: f64 = 8000.0; // lint-tokens: allow(getScaledMaximumFlingVelocity)
                if speed.abs() < LEAST || density <= 0.0 || !density.is_finite() {
                    return None;
                }
                let speed = speed.clamp(-MOST, MOST);
                let (far, lasts) = spline_of(speed.abs() * density, density);
                let far = (far / density).copysign(speed);
                let curve = Curve::Spline { far, lasts };
                Some(Self { speed, curve })
            }
            Feel::Mac | Feel::Desktop | Feel::Room => None,
        }
    }

    /// How long it lasts, in seconds.
    fn lasts(&self) -> f64 {
        match self.curve {
            Curve::Decay { rate } => ((STILL / self.speed.abs()).ln() / rate).max(0.0),
            Curve::Spline { lasts, .. } => lasts,
        }
    }

    /// How far it goes in all. It is known when the finger leaves, and says
    /// which stop content that has stops goes to.
    #[must_use]
    pub fn far(&self) -> f64 {
        self.at_seconds(f64::INFINITY)
    }

    /// How far it has gone after this long.
    #[must_use]
    pub fn at(&self, time: Duration) -> f64 {
        self.at_seconds(seconds(time))
    }

    fn at_seconds(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, self.lasts());
        match self.curve {
            Curve::Decay { rate } => self.speed * (rate * t).exp_m1() / rate,
            Curve::Spline { far, lasts } => far * spline(t / lasts).0,
        }
    }

    /// Its speed after this long, in points a second.
    #[must_use]
    pub fn speed(&self, time: Duration) -> f64 {
        self.speed_seconds(seconds(time))
    }

    fn speed_seconds(&self, t: f64) -> f64 {
        if t >= self.lasts() {
            return 0.0;
        }
        match self.curve {
            Curve::Decay { rate } => self.speed * (rate * t).exp(),
            Curve::Spline { far, lasts } => far / lasts * spline(t / lasts).1,
        }
    }

    /// Whether it has come to rest.
    #[must_use]
    pub fn is_over(&self, time: Duration) -> bool {
        seconds(time) >= self.lasts()
    }

    /// When it had gone this `far`, at the latest `by`.
    #[must_use]
    pub fn when(&self, far: f64, by: Duration) -> Duration {
        const HALVINGS: u32 = 40;
        let (mut from, mut to) = (0.0, seconds(by));
        for _ in 0..HALVINGS {
            let middle = f64::midpoint(from, to);
            if self.at_seconds(middle).abs() < far.abs() {
                from = middle;
            } else {
                to = middle;
            }
        }
        Duration::from_secs_f64(to.max(0.0))
    }
}

/// How far, in pixels, and how long Android's glide goes from so many pixels a
/// second: `OverScroller`'s own formula.
fn spline_of(speed: f64, density: f64) -> (f64, f64) {
    const FRICTION: f64 = 0.015; // lint-tokens: allow(ViewConfiguration.getScrollFriction)
    const BEND: f64 = 0.35; // lint-tokens: allow(OverScroller's INFLEXION)
    // Gravity, inches to a metre, points to an inch, and how it looks right.
    const EARTH: f64 = 9.80665 * 39.37 * 160.0 * 0.84; // lint-tokens: allow(OverScroller's physical coefficient)
    const DENSEST: f64 = 0.78; // lint-tokens: allow(OverScroller's DECELERATION_RATE)
    const SPARSEST: f64 = 0.9; // lint-tokens: allow(OverScroller's DECELERATION_RATE)
    let rate = DENSEST.ln() / SPARSEST.ln();
    let drag = FRICTION * EARTH * density;
    let pull = (BEND * speed / drag).ln();
    let far = drag * (rate / (rate - 1.0) * pull).exp();
    (far, (pull / (rate - 1.0)).exp())
}

/// How much of the way Android's glide is at this much of its time, and how
/// fast, as a share of its length by a share of its time.
fn spline(time: f64) -> (f64, f64) {
    const BEND: f64 = 0.35; // lint-tokens: allow(OverScroller's INFLEXION)
    const THIRD: f64 = 3.0; // lint-tokens: allow(a cubic's own)
    const HALVINGS: u32 = 40;
    if time >= 1.0 {
        return (1.0, 0.0);
    }
    // Two cubics of one parameter: the time it is, and how far it is by then.
    let cubic = |x: f64, a: f64, b: f64| {
        let rest = 1.0 - x;
        THIRD * x * rest * (rest * a + x * b) + x * x * x
    };
    let slope = |x: f64, a: f64, b: f64| {
        let rest = 1.0 - x;
        THIRD * (rest * rest * a + 2.0 * rest * x * (b - a) + x * x * (1.0 - b))
    };
    let (time_a, time_b) = (0.5 * BEND, BEND);
    let (far_a, far_b) = (0.5, 1.0);
    let (mut from, mut to) = (0.0, 1.0);
    for _ in 0..HALVINGS {
        let middle = f64::midpoint(from, to);
        if cubic(middle, time_a, time_b) < time {
            from = middle;
        } else {
            to = middle;
        }
    }
    let x = f64::midpoint(from, to);
    let along = slope(x, time_a, time_b).max(f64::EPSILON);
    (cubic(x, far_a, far_b), slope(x, far_a, far_b) / along)
}

// ----------------------------------------------------------------- the edge

/// Content that comes back to its end, or runs into it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rebound {
    /// Past the end at the start, in points or as a share of a full stretch.
    past: f64,
    /// Outward, by the second.
    speed: f64,
    spring: Spring,
    /// When it was as far as a stretch goes, and from where it then came back.
    full: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Spring {
    /// It comes back as soon as it can without going past.
    Critical { rate: f64 },
    /// Android's.
    Stretch,
}

const STRETCH_RATE: f64 = 24.657; // lint-tokens: allow(EdgeEffect's NATURAL_FREQUENCY)
const STRETCH_DAMPING: f64 = 0.98; // lint-tokens: allow(EdgeEffect's DAMPING_RATIO)

impl Rebound {
    /// It is `past` its end, and leaves at `speed`: points, and points a
    /// second, both outward. Let go while it is held still, the speed is nought. Nothing on a system whose content stays at its end.
    ///
    /// On Android both are shares of a full stretch, and a glide's speed comes
    /// from [`Rebound::into`].
    #[must_use]
    pub fn new(feel: Feel, past: f64, speed: f64) -> Option<Self> {
        let spring = match feel {
            Feel::Ios => Spring::Critical { rate: 10.9 }, // lint-tokens: allow(S-09 6, UIScrollView)
            Feel::Mac => Spring::Critical { rate: 12.5 }, // lint-tokens: allow(S-09 6, NSScrollView)
            Feel::Android { .. } => Spring::Stretch,
            Feel::Desktop | Feel::Room => return None,
        };
        let mut made = Self {
            past,
            speed,
            spring,
            full: None,
        };
        if spring == Spring::Stretch {
            made.full = made.reaches_full();
        }
        let moves = past != 0.0 || speed != 0.0;
        (moves && past.is_finite() && speed.is_finite()).then_some(made)
    }

    /// A glide that meets the end of a view `room` long at `speed` points a
    /// second.
    #[must_use]
    pub fn into(feel: Feel, speed: f64, room: f64) -> Option<Self> {
        const ABSORBS: f64 = 13.0; // lint-tokens: allow(S-09 6, EdgeEffect.onAbsorb)
        match feel {
            Feel::Android { .. } if room > 0.0 => Self::new(feel, 0.0, ABSORBS * speed / room),
            _ => Self::new(feel, 0.0, speed),
        }
    }

    /// The first moment it is stretched as far as it goes.
    fn reaches_full(&self) -> Option<f64> {
        const STEPS: u32 = 240;
        let step = 1.0 / f64::from(STEPS);
        let far = |t: f64| self.free(t).0.abs();
        let past = (1..STEPS).map(|i| f64::from(i) * step);
        let first = past.into_iter().find(|t| far(*t) >= 1.0)?;
        let (mut from, mut to) = (first - step, first);
        for _ in 0..STEPS / 8 {
            let middle = f64::midpoint(from, to);
            if far(middle) >= 1.0 {
                to = middle;
            } else {
                from = middle;
            }
        }
        Some(to)
    }

    /// Where it would be if nothing stopped it, and its speed.
    fn free(&self, t: f64) -> (f64, f64) {
        let (x, v) = (self.past, self.speed);
        match self.spring {
            Spring::Critical { rate } => {
                let fade = (-rate * t).exp();
                ((x + v * t) * fade, (v - rate * (x + v * t)) * fade)
            }
            Spring::Stretch => stretch(x, v, t),
        }
    }

    fn now(&self, t: f64) -> (f64, f64) {
        match self.full {
            // At full stretch it stops dead, and comes back from there.
            Some(full) if t > full => stretch(1.0_f64.copysign(self.free(full).0), 0.0, t - full),
            _ => self.free(t),
        }
    }

    /// How far past the end it is after this long.
    #[must_use]
    pub fn at(&self, time: Duration) -> f64 {
        self.now(seconds(time)).0
    }

    /// When it goes back over its end, thrown inward, and how fast it is then.
    /// Nothing where it comes to rest there.
    pub(crate) fn crosses(&self) -> Option<(Duration, f64)> {
        let inward = self.past * self.speed < 0.0;
        if !inward || self.spring == Spring::Stretch {
            return None;
        }
        let t = -self.past / self.speed;
        Some((Duration::from_secs_f64(t), self.now(t).1.abs()))
    }

    /// Whether it is back: nothing that can be seen is left. `least` is the
    /// smallest difference that can be.
    #[must_use]
    pub fn is_over(&self, time: Duration, least: f64) -> bool {
        let (past, speed) = self.now(seconds(time));
        let rate = match self.spring {
            Spring::Critical { rate } => rate,
            Spring::Stretch => STRETCH_RATE,
        };
        past.abs() < least && speed.abs() < least * rate
    }
}

fn stretch(x: f64, v: f64, t: f64) -> (f64, f64) {
    let fade = STRETCH_DAMPING * STRETCH_RATE;
    let turn = STRETCH_RATE * (1.0 - STRETCH_DAMPING * STRETCH_DAMPING).sqrt();
    let (sine, cosine) = (turn * t).sin_cos();
    let swing = (v + fade * x) / turn;
    let far = x * cosine + swing * sine;
    let on = swing * turn * cosine - x * turn * sine;
    let left = (-fade * t).exp();
    (left * far, left * (on - fade * far))
}

// ---------------------------------------------------------- a finger's speed

/// The last few places of a finger, for the speed it leaves at.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trail {
    places: Vec<(Duration, f64, f64)>,
}

/// What is older says nothing of how a finger leaves.
const RECENT: Duration = Duration::from_millis(100);
/// A finger that has not moved for this long is still.
const RESTS: Duration = Duration::from_millis(40);

impl Trail {
    /// Notes where it is.
    pub fn add(&mut self, at: Duration, x: f64, y: f64) {
        // Two at one moment have no speed between them.
        self.places
            .retain(|(t, ..)| *t < at && at.saturating_sub(*t) <= RECENT);
        self.places.push((at, x, y));
    }

    /// How fast it goes, across and down, in points a second: the slope of the
    /// line nearest to its last places.
    #[must_use]
    pub fn speed(&self, now: Duration) -> (f64, f64) {
        let Some((last, ..)) = self.places.last() else {
            return (0.0, 0.0);
        };
        if now.saturating_sub(*last) > RESTS {
            return (0.0, 0.0);
        }
        let from = |t: &Duration| -seconds(last.saturating_sub(*t));
        let mut count = 0.0;
        let (mut t_sum, mut x_sum, mut y_sum) = (0.0, 0.0, 0.0);
        for (t, x, y) in &self.places {
            count += 1.0;
            t_sum += from(t);
            x_sum += x;
            y_sum += y;
        }
        let (t_mean, x_mean, y_mean) = (t_sum / count, x_sum / count, y_sum / count);
        let (mut spread, mut across, mut down) = (0.0, 0.0, 0.0);
        for (t, x, y) in &self.places {
            let t = from(t) - t_mean;
            spread += t * t;
            across += t * (x - x_mean);
            down += t * (y - y_mean);
        }
        if spread > 0.0 {
            (across / spread, down / spread)
        } else {
            (0.0, 0.0)
        }
    }
}
