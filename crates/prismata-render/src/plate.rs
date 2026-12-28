//! What a picture is made of: plates, each a surface as a list of numbers. Lengths
//! are in points and colours in encoded sRGB, which is how they are blended (B-6).

use crate::content::Content;

/// A colour in encoded sRGB, with straight alpha, each part from 0 to 1.
pub type Ink = [f32; 4];

/// A rectangle, in points.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Its left edge.
    pub x: f32,
    /// Its top edge.
    pub y: f32,
    /// How wide it is.
    pub width: f32,
    /// How tall it is.
    pub height: f32,
}

impl Rect {
    /// A rectangle.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Its shorter side.
    #[must_use]
    pub fn short_side(self) -> f32 {
        self.width.min(self.height)
    }

    /// This, `by` larger on every side.
    #[must_use]
    pub fn grown(self, by: f32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.width + 2.0 * by,
            self.height + 2.0 * by,
        )
    }

    /// The part of it inside `of`.
    #[must_use]
    pub fn within(self, of: Self) -> Self {
        let (x, y) = (self.x.max(of.x), self.y.max(of.y));
        let right = (self.x + self.width).min(of.x + of.width);
        let foot = (self.y + self.height).min(of.y + of.height);
        Self::new(x, y, (right - x).max(0.0), (foot - y).max(0.0))
    }

    /// What holds both.
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        let right = (self.x + self.width).max(other.x + other.width);
        let foot = (self.y + self.height).max(other.y + other.height);
        Self::new(x, y, right - x, foot - y)
    }
}

/// A colour somewhere along a gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    /// Where, from 0 to 1.
    pub at: f32,
    /// The colour there.
    pub ink: Ink,
}

/// One layer of paint. Places are fractions of the plate's width and height.
#[derive(Debug, Clone, PartialEq)]
pub enum Fill {
    /// One colour.
    Solid(Ink),
    /// A gradient from one place to another.
    Linear {
        /// Where it begins.
        from: [f32; 2],
        /// Where it ends.
        to: [f32; 2],
        /// Its colours, in order.
        stops: Vec<Stop>,
    },
    /// An ellipse of light.
    Radial {
        /// Its middle.
        at: [f32; 2],
        /// How far it reaches across and down.
        reach: [f32; 2],
        /// Its colours, from the middle out.
        stops: Vec<Stop>,
    },
}

/// A shadow outside a plate, or light and shade within its edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shadow {
    /// It falls inside.
    pub inner: bool,
    /// How far to the right it lies.
    pub x: f32,
    /// How far down it lies.
    pub y: f32,
    /// The Gaussian's sigma: half of what core publishes as its blur.
    pub sigma: f32,
    /// How much larger than the plate it is, or how much further in.
    pub spread: f32,
    /// Its colour.
    pub ink: Ink,
}

/// The line along a plate's edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rim {
    /// How wide it is.
    pub width: f32,
    /// Its colour.
    pub ink: Ink,
}

/// How a glass plate pulls what is behind it toward its middle, near its edge.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Bend {
    /// How far, at the edge itself.
    pub strength: f32,
    /// How deep inside it ends.
    pub band: f32,
    /// How fast it falls off.
    pub falloff: f32,
    /// How soft the corner that it is read from is.
    pub softness: f32,
}

/// What a plate does to what is behind it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glass {
    /// The blur's sigma.
    pub sigma: f32,
    /// 1 leaves the colours as strong as they are.
    pub saturation: f32,
    /// 1 leaves them as light as they are.
    pub brightness: f32,
    /// Its bend at the edge.
    pub bend: Bend,
}

/// What a plate is cut off by.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Clip {
    /// The rectangle.
    pub rect: Rect,
    /// Its corners.
    pub radius: f32,
}

/// One surface.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Plate {
    /// Where it is.
    pub rect: Rect,
    /// Its corners.
    pub radius: f32,
    /// How soft its edge is, as Haze's.
    pub feather: f32,
    /// What it does to what is behind it.
    pub glass: Option<Glass>,
    /// Its paint, from the lowest up. No more than [`Plate::FILLS`] are drawn.
    pub fills: Vec<Fill>,
    /// Its shadows and its light, from the lowest up. No more than
    /// [`Plate::SHADOWS`] are drawn.
    pub shadows: Vec<Shadow>,
    /// The line along its edge.
    pub rim: Option<Rim>,
    /// How strong the grain is that lies over all of it.
    pub grain: f32,
    /// What cuts it off.
    pub clip: Option<Clip>,
}

impl Plate {
    /// The most layers of paint a plate has.
    pub const FILLS: usize = 5;
    /// The most colours a gradient has.
    pub const STOPS: usize = 6;
    /// The most shadows a plate has.
    pub const SHADOWS: usize = 16;

    /// How far out of its rectangle anything of it is drawn.
    #[must_use]
    pub fn reach(&self) -> f32 {
        let outer = self.shadows.iter().filter(|s| !s.inner);
        outer.fold(spill(self.feather), |most, s| {
            let sigma = s.sigma.hypot(self.feather);
            most.max(s.x.abs().max(s.y.abs()) + s.spread + spill(sigma))
        })
    }

    /// How far in from its edge anything of the edge is seen: past it there are only
    /// glass and paint.
    #[must_use]
    pub fn depth(&self) -> f32 {
        let rim = self.rim.map_or(0.0, |r| r.width);
        let edge = spill(self.feather) + rim;
        let bend = self
            .glass
            .map_or(0.0, |g| g.bend.band + SOFT * g.bend.softness + 1.0);
        let inner = self.shadows.iter().filter(|s| s.inner);
        inner.fold(edge.max(bend), |most, s| {
            let sigma = s.sigma.hypot(self.feather);
            most.max(s.x.abs().max(s.y.abs()) + s.spread + spill(sigma))
        })
    }
}

/// How far a Gaussian of `sigma` is seen.
pub(crate) fn spill(sigma: f32) -> f32 {
    GAUSSIAN_ENDS * sigma + 1.0
}

/// Past so many sigmas a Gaussian is less than a fifth of a level of 255. The
/// shader stops there, too.
const GAUSSIAN_ENDS: f32 = 3.2; // lint-tokens: allow(where a Gaussian is no longer seen, not a size)
/// And the corner that a bend is read from.
const SOFT: f32 = 3.0; // lint-tokens: allow(core's own rule for the bend: band + 3 softness + 1)

/// A middle that is smaller saves nothing.
const WORTH_IT: f32 = 8.0; // lint-tokens: allow(a saving of time, which changes no pixel)

/// The part of a plate that nothing of its edge reaches. It is drawn with a shader that
/// knows of no edge, which takes a third of the time.
pub(crate) fn plain(plate: &Plate, radius: f32) -> Option<Rect> {
    let deep = plate.depth();
    // At a corner the inset grows, so that the middle's own corner is as deep.
    let inset = if deep < radius {
        radius - (radius - deep) * std::f32::consts::FRAC_1_SQRT_2
    } else {
        deep
    };
    // Whole points, so that both halves cover whole pixels at 1x and 2x.
    let (x, y) = ((plate.rect.x + inset).ceil(), (plate.rect.y + inset).ceil());
    let right = (plate.rect.x + plate.rect.width - inset).floor();
    let foot = (plate.rect.y + plate.rect.height - inset).floor();
    let middle = Rect::new(x, y, right - x, foot - y);
    (middle.width > WORTH_IT && middle.height > WORTH_IT).then_some(middle)
}

/// What a picture is made of, from the lowest up.
#[derive(Debug, Clone)]
pub enum Paint {
    /// One surface.
    Plate(Plate),
    /// Words and icons.
    Content(Content),
    /// Several, finished first and then faded as one picture.
    Group {
        /// How much of it is seen.
        opacity: f32,
        /// What is in it.
        of: Vec<Paint>,
    },
}

impl Paint {
    /// What it covers, on a picture of `scale` pixels to the point.
    #[must_use]
    pub fn bounds(&self, scale: f32) -> Rect {
        match self {
            Self::Plate(plate) => {
                let all = plate.rect.grown(plate.reach());
                plate.clip.map_or(all, |clip| all.within(clip.rect))
            }
            Self::Content(content) => content.bounds(scale),
            Self::Group { of, .. } => {
                let mut all = of.iter().map(|paint| paint.bounds(scale));
                let first = all.next().unwrap_or_default();
                all.fold(first, Rect::with)
            }
        }
    }
}

impl From<Plate> for Paint {
    fn from(plate: Plate) -> Self {
        Self::Plate(plate)
    }
}

impl From<Content> for Paint {
    fn from(content: Content) -> Self {
        Self::Content(content)
    }
}
