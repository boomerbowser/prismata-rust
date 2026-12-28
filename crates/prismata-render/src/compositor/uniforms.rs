//! A plate as the shader's numbers, in the places that `plate.wgsl` lists.

use crate::plate::{Fill, Plate, Rect, Shadow, Stop};

/// Four numbers, which is what a shader reads at once.
pub(super) type Four = [f32; 4];

/// How many fours there are.
pub(super) const PLACES: usize = 96;
const FILLS: usize = 12;
const FILL: usize = 10;
const SHADOWS: usize = 62;

const SOLID: f32 = 0.0;
const LINEAR: f32 = 1.0;
const RADIAL: f32 = 2.0;

/// A plate's numbers.
#[derive(Debug, Clone)]
pub(super) struct Numbers {
    all: [Four; PLACES],
    /// It has a middle that nothing of its edge reaches.
    pub(super) split: bool,
}

/// The picture it is drawn in.
#[derive(Debug, Clone, Copy)]
pub(super) struct Canvas {
    pub(super) width: f32,
    pub(super) height: f32,
    pub(super) scale: f32,
    pub(super) grain: f32,
}

fn four(rect: Rect) -> Four {
    [rect.x, rect.y, rect.width, rect.height]
}

#[allow(clippy::cast_precision_loss, reason = "a handful")]
fn count(many: usize) -> f32 {
    many as f32
}

impl Numbers {
    /// `lies` says where the plate's outer shadows are in the picture of them, where
    /// there is one. They are not worked out again then.
    pub(super) fn of(plate: &Plate, canvas: Canvas, lies: Option<Four>) -> Self {
        let mut this = Self {
            all: [[0.0; 4]; PLACES],
            split: false,
        };
        let radius = plate.radius.min(plate.rect.short_side() / 2.0);
        let fills = plate.fills.len().min(Plate::FILLS);
        let shadows = plate.shadows.iter().take(Plate::SHADOWS);
        let many = count(shadows.len());
        this.put(0, four(plate.rect));
        this.put(
            1,
            [
                radius,
                plate.feather,
                f32::from(lies.is_some()),
                count(fills),
            ],
        );
        let mut more = [0.0, 0.0, many, plate.grain];
        if let Some(clip) = plate.clip {
            this.put(2, four(clip.rect));
            more = [clip.radius, 1.0, many, plate.grain];
        }
        this.put(3, more);
        let rim = plate.rim.map_or(0.0, |rim| rim.width);
        if let Some(rim) = plate.rim {
            this.put(4, rim.ink);
        }
        this.put(5, [rim, 0.0, 0.0, 0.0]);
        if let Some(glass) = plate.glass {
            let bend = glass.bend;
            this.put(5, [rim, 1.0, glass.saturation, glass.brightness]);
            this.put(6, [bend.strength, bend.band, bend.falloff, bend.softness]);
        }
        this.put(7, [canvas.width, canvas.height, canvas.scale, canvas.grain]);
        this.put(11, lies.unwrap_or_default());
        let all = Rect::new(0.0, 0.0, canvas.width, canvas.height);
        this.put(8, four(plate.rect.grown(plate.reach()).within(all)));
        if let Some(middle) = middle(plate, radius) {
            this.put(10, four(middle));
            this.split = true;
        }
        let places = (FILLS..SHADOWS).step_by(FILL);
        for (at, fill) in places.zip(plate.fills.iter().take(fills)) {
            this.fill(at, fill, plate.rect);
        }
        let places = (SHADOWS..PLACES).step_by(2);
        for (at, shadow) in places.zip(shadows) {
            this.shadow(at, shadow);
        }
        this
    }

    fn put(&mut self, at: usize, value: Four) {
        if let Some(place) = self.all.get_mut(at) {
            *place = value;
        }
    }

    /// Where the blurred picture lies, in points.
    pub(super) fn behind(&mut self, lies: Four) {
        self.put(9, lies);
    }

    fn fill(&mut self, at: usize, fill: &Fill, rect: Rect) {
        let (kind, line, aspect, stops) = match fill {
            Fill::Solid(ink) => {
                self.put(at, [SOLID, 0.0, 0.0, 0.0]);
                self.put(at.saturating_add(2), *ink);
                return;
            }
            Fill::Linear { from, to, stops } => {
                let [a, b] = *from;
                let [c, d] = *to;
                (LINEAR, [a, b, c, d], 1.0, stops)
            }
            Fill::Radial {
                at: [x, y],
                reach: [across, down],
                stops,
            } => {
                let aspect = down * rect.height / (across * rect.width).max(f32::EPSILON);
                (RADIAL, [*x, *y, x + across, *y], aspect, stops)
            }
        };
        let many = stops.len().min(Plate::STOPS);
        self.put(at, [kind, count(many), aspect, 0.0]);
        self.put(at.saturating_add(1), line);
        for (n, stop) in stops.iter().take(many).enumerate() {
            self.put(at.saturating_add(2).saturating_add(n), stop.ink);
        }
        let place = |n: usize| stops.get(n).map_or(0.0, |stop: &Stop| stop.at);
        self.put(at.saturating_add(8), std::array::from_fn(place));
        self.put(
            at.saturating_add(9),
            std::array::from_fn(|n| place(n.saturating_add(4))),
        );
    }

    fn shadow(&mut self, at: usize, shadow: &Shadow) {
        // The sign says that it is an inner one, and the sliver keeps a sigma of
        // nought from losing it.
        let sigma = shadow.sigma + SLIVER;
        let sigma = if shadow.inner { -sigma } else { sigma };
        self.put(at, [shadow.x, shadow.y, sigma, shadow.spread]);
        self.put(at.saturating_add(1), shadow.ink);
    }

    /// All that says what it looks like. Whether its shadows are kept says only how it is
    /// drawn.
    pub(super) fn what(&self) -> impl Iterator<Item = f32> + '_ {
        let all = self.all.iter().enumerate();
        all.flat_map(|(at, four)| match (at, *four) {
            (1, [radius, feather, _, fills]) => [radius, feather, 0.0, fills],
            (11, _) => [0.0; 4],
            (_, four) => four,
        })
    }

    pub(super) fn bytes(&self) -> impl Iterator<Item = u8> + '_ {
        self.all.iter().flatten().flat_map(|n| n.to_le_bytes())
    }
}

const SLIVER: f32 = 0.001; // lint-tokens: allow(takes the place of a minus nought, and the shader takes it off)
/// A middle that is smaller saves nothing.
const WORTH_IT: f32 = 8.0; // lint-tokens: allow(a saving of time, which changes no pixel)

/// The part of a plate that nothing of its edge reaches. It is drawn with a shader that
/// knows of no edge, which takes a third of the time.
fn middle(plate: &Plate, radius: f32) -> Option<Rect> {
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
