//! One plate on the processor: `plate.wgsl`, line by line, without its glass. What the
//! arithmetic means is said there.
#![allow(
    clippy::many_single_char_names,
    clippy::manual_midpoint,
    reason = "it has the names and the terms of the shader, to be read beside it"
)]

use std::f32::consts::{FRAC_1_SQRT_2, TAU};

use std::sync::Arc;

use super::{Premultiplied, lay, rounded};
use crate::grain::Grain;
use crate::plate::{Fill, Ink, Plate, Rect, Shadow, Stop};
use crate::shade::Shade;

type Two = [f32; 2];

/// Error function, to 1.5 parts in ten million.
fn erf(x: f32) -> f32 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let y =
        ((((1.061_405_4 * t - 1.453_152) * t) + 1.421_413_8) * t - 0.284_496_72) * t + 0.254_829_6;
    let y = 1.0 - y * t * (-a * a).exp();
    if x < 0.0 { -y } else { y }
}

/// How long a line is. `hypot` guards against numbers that no picture has, and takes ten
/// times as long.
#[allow(clippy::imprecise_flops, reason = "as above")]
fn long(x: f32, y: f32) -> f32 {
    (x * x + y * y).sqrt()
}

fn phi(x: f32) -> f32 {
    0.5 + 0.5 * erf(x * FRAC_1_SQRT_2)
}

fn inverse_normal(v: f32) -> f32 {
    let p = v.clamp(1e-5, 0.999_99);
    let t = (-2.0 * p.min(1.0 - p).ln()).sqrt();
    let above = (0.010_328 * t + 0.802_853) * t + 2.515_517;
    let below = ((0.001_308 * t + 0.189_269) * t + 1.432_788) * t + 1.0;
    let x = t - above / below;
    if p < 0.5 { -x } else { x }
}

/// The chance that two normals with correlation `rho` are below `a` and `b`.
fn both(a: f32, b: f32, rho: f32) -> f32 {
    const AT: [(f32, f32); 5] = [
        (0.046_910_08, 0.118_463_44),
        (0.230_765_34, 0.239_314_34),
        (0.5, 0.284_444_44),
        (0.769_234_66, 0.239_314_34),
        (0.953_089_9, 0.118_463_44),
    ];
    let top = rho.asin();
    let sum: f32 = AT
        .iter()
        .map(|(x, weight)| {
            let s = (top * x).sin();
            weight * ((a * b * s - 0.5 * (a * a + b * b)) / (1.0 - s * s)).exp()
        })
        .sum();
    (phi(a) * phi(b) + sum * top / TAU).clamp(0.0, 1.0)
}

fn distance([x, y]: Two, [w, h]: Two, r: f32) -> f32 {
    let (across, down) = (x.abs() - (w - r), y.abs() - (h - r));
    long(across.max(0.0), down.max(0.0)) + across.max(down).min(0.0) - r
}

/// A shape, from its middle: half its size, and its corner.
#[derive(Debug, Clone, Copy)]
struct Shape {
    half: Two,
    radius: f32,
}

impl Shape {
    fn grown(self, by: f32) -> Self {
        Self {
            half: self.half.map(|side| side + by),
            radius: self.radius + by,
        }
    }

    /// How much of a pixel is in it.
    fn covers(self, at: Two, scale: f32) -> f32 {
        (0.5 - distance(at, self.half, self.radius) * scale).clamp(0.0, 1.0)
    }

    /// The same after a Gaussian of `sigma`.
    fn soft(self, at: Two, sigma: f32, scale: f32) -> f32 {
        const NONE: f32 = 0.02; // lint-tokens: allow(as in the shader: it is no blur at all)
        const FAR: f32 = 3.2; // lint-tokens: allow(where a Gaussian is no longer seen)
        const ROWS: u8 = 24;
        let [w, h] = self.half;
        if w <= 0.0 || h <= 0.0 {
            return 0.0;
        }
        if sigma < NONE {
            return self.covers(at, scale);
        }
        let r = self.radius.clamp(0.0, w.min(h));
        let k = FRAC_1_SQRT_2 / sigma;
        let far = FAR * sigma;
        let away = distance(at, self.half, r);
        if away > far {
            return 0.0;
        }
        if away < -far {
            return 1.0;
        }
        let [x, y] = at;
        let span = |x: f32, half: f32| 0.5 * (erf((x + half) * k) - erf((x - half) * k));
        if r < 0.01 || x.abs() + far < w - r || y.abs() + far < h - r {
            return span(x, w) * span(y, h);
        }
        let (low, high) = ((-h).max(y - far), h.min(y + far));
        if high <= low {
            return 0.0;
        }
        let step = (high - low) / f32::from(ROWS);
        (0..ROWS)
            .map(|row| {
                let there = low + (f32::from(row) + 0.5) * step;
                let e = (there.abs() - (h - r)).max(0.0);
                let half = w - r + (r * r - e * e).max(0.0).sqrt();
                span(there - y, 0.5 * step) * span(x, half)
            })
            .sum()
    }
}

fn mix(a: f32, b: f32, by: f32) -> f32 {
    a + (b - a) * by
}

fn multiplied([r, g, b, a]: Ink) -> Premultiplied {
    [r * a, g * a, b * a, a]
}

/// A plate's outer shadows, worked out before: how much there is of each, one in each
/// channel.
#[derive(Debug)]
pub(super) struct Covers {
    pixels: Vec<[u8; 4]>,
    width: usize,
}

impl Covers {
    pub(super) fn new(shade: &Shade, scale: f32) -> Self {
        let whole = |n: u32| usize::try_from(n).unwrap_or(0);
        let (width, height) = (whole(shade.size.0), whole(shade.size.1));
        let plate = Drawn::new(&shade.plate, scale);
        let places = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        let pixels = places.map(|(x, y)| {
            let at = [
                plate.point(x) - plate.middle[0],
                plate.point(y) - plate.middle[1],
            ];
            let edge = plate.shape.soft(at, plate.plate.feather, scale);
            let mut all = [0; 4];
            for (much, shadow) in all.iter_mut().zip(&plate.plate.shadows) {
                *much = rounded(plate.thrown(shadow, at, edge));
            }
            all
        });
        Self {
            pixels: pixels.collect(),
            width,
        }
    }

    /// How much there is at a place on the picture, in pixels.
    fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let (x, y) = ((x - 0.5).max(0.0), (y - 0.5).max(0.0));
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a place on a picture, in pixels"
        )]
        let (left, top) = (x as usize, y as usize);
        let (across, down) = (x.fract(), y.fract());
        let last = self.width.saturating_sub(1);
        let row = |y: usize| {
            let from = y.saturating_mul(self.width);
            let pixel = |x: usize| {
                let at = from.saturating_add(x.min(last));
                self.pixels
                    .get(at)
                    .copied()
                    .unwrap_or_default()
                    .map(f32::from)
            };
            (pixel(left), pixel(left.saturating_add(1)))
        };
        let ((a, b), (c, d)) = (row(top), row(top.saturating_add(1)));
        let mut all = a;
        for (((a, b), c), d) in all.iter_mut().zip(b).zip(c).zip(d) {
            *a = mix(mix(*a, b, across), mix(c, d, across), down) / f32::from(u8::MAX);
        }
        all
    }
}

/// A plate, ready to be drawn.
#[derive(Debug, Clone)]
pub(super) struct Drawn {
    plate: Plate,
    shape: Shape,
    middle: Two,
    scale: f32,
    /// What nothing of the edge reaches, and its colour where that is one.
    plain: Option<Rect>,
    colour: Option<Premultiplied>,
    /// Its outer shadows, where they are kept, and where they lie.
    shades: Option<(Arc<Covers>, [f32; 4])>,
}

impl Drawn {
    pub(super) fn new(plate: &Plate, scale: f32) -> Self {
        let rect = plate.rect;
        let radius = plate.radius.min(rect.short_side() / 2.0);
        let solid = |fill: &Fill| match fill {
            Fill::Solid(ink) => Some(multiplied(*ink)),
            _ => None,
        };
        let colour: Option<Vec<_>> = plate.fills.iter().map(solid).collect();
        let colour = colour.filter(|_| plate.grain <= 0.0 && plate.clip.is_none());
        Self {
            shape: Shape {
                half: [rect.width / 2.0, rect.height / 2.0],
                radius,
            },
            middle: [rect.x + rect.width / 2.0, rect.y + rect.height / 2.0],
            scale,
            plain: crate::plate::plain(plate, radius),
            colour: colour.map(|all| all.into_iter().fold([0.0; 4], lay)),
            shades: None,
            plate: plate.clone(),
        }
    }

    /// The same with its outer shadows from their picture.
    pub(super) fn shaded(mut self, covers: Arc<Covers>, lies: [f32; 4]) -> Self {
        self.shades = Some((covers, lies));
        self
    }

    /// The middle of a pixel, in points.
    fn point(&self, pixel: usize) -> f32 {
        #[allow(
            clippy::cast_precision_loss,
            reason = "a place on a picture, in pixels"
        )]
        let pixel = pixel as f32;
        (pixel + 0.5) / self.scale
    }

    /// Draws the pixels of row `y` from column `x` on, over what is there.
    pub(super) fn row(&self, y: usize, x: usize, grain: &Grain, row: &mut [Premultiplied]) {
        let down = self.point(y);
        for (at, under) in row.iter_mut().enumerate() {
            let here = [self.point(x.saturating_add(at)), down];
            let plain = self.plain.is_some_and(|p| {
                let [x, y] = here;
                x >= p.x && x < p.x + p.width && y >= p.y && y < p.y + p.height
            });
            let over = match self.colour {
                Some(colour) if plain => colour,
                _ if plain => self.inside(here, grain),
                _ => self.pixel(here, grain),
            };
            *under = lay(*under, over);
        }
    }

    fn cut(&self, [x, y]: Two) -> f32 {
        self.plate.clip.map_or(1.0, |clip| {
            let half = [clip.rect.width / 2.0, clip.rect.height / 2.0];
            let at = [x - clip.rect.x - half[0], y - clip.rect.y - half[1]];
            let shape = Shape {
                half,
                radius: clip.radius,
            };
            shape.covers(at, self.scale)
        })
    }

    fn fills(&self, [x, y]: Two) -> Premultiplied {
        let rect = self.plate.rect;
        let at = [(x - rect.x) / rect.width, (y - rect.y) / rect.height];
        let fills = self.plate.fills.iter().take(Plate::FILLS);
        fills.fold([0.0; 4], |under, fill| {
            lay(under, multiplied(colour(fill, at, rect)))
        })
    }

    fn grained(&self, body: Premultiplied, [x, y]: Two, grain: &Grain) -> Premultiplied {
        let much = self.plate.grain;
        if much <= 0.0 {
            return body;
        }
        let rect = self.plate.rect;
        let [r, g, b, a] = grain.at(x - rect.x, y - rect.y);
        lay(body, multiplied([r, g, b, a * much]))
    }

    fn inside(&self, here: Two, grain: &Grain) -> Premultiplied {
        let body = self.grained(self.fills(here), here, grain);
        let cut = self.cut(here);
        body.map(|c| c * cut)
    }

    fn pixel(&self, here: Two, grain: &Grain) -> Premultiplied {
        let at = [here[0] - self.middle[0], here[1] - self.middle[1]];
        let cut = self.cut(here);
        if cut <= 0.0 {
            return [0.0; 4];
        }
        let feather = self.plate.feather;
        let edge = self.shape.soft(at, feather, self.scale);
        let mut body = if edge > 0.0 {
            self.fills(here)
        } else {
            [0.0; 4]
        };
        let mut outer = [0.0; 4];
        let shades = self.shades.as_ref().filter(|_| edge < 1.0);
        let mut kept = shades.map(|(covers, [left, top, x, y])| {
            let place = |at: f32, less: f32, middle: f32| {
                ((at.abs() - less).max(0.0).copysign(at) + middle) * self.scale
            };
            covers
                .at(place(at[0], *left, *x), place(at[1], *top, *y))
                .into_iter()
        });
        for shadow in self.plate.shadows.iter().take(Plate::SHADOWS) {
            let [r, g, b, a] = shadow.ink;
            if shadow.inner && edge > 0.0 {
                let much = self.within(shadow, at, edge);
                body = lay(body, multiplied([r, g, b, a * much]));
            } else if !shadow.inner && edge < 1.0 {
                let much = kept.as_mut().and_then(Iterator::next);
                let much = much.unwrap_or_else(|| self.thrown(shadow, at, edge));
                outer = lay(outer, multiplied([r, g, b, a * much]));
            }
        }
        if let Some(rim) = self.plate.rim.filter(|rim| rim.width > 0.0) {
            let whole = self.shape.covers(at, self.scale);
            let within = self.shape.grown(-rim.width).covers(at, self.scale);
            let line = (whole - within).clamp(0.0, 1.0) / whole.max(1e-4);
            let [r, g, b, a] = rim.ink;
            body = lay(body, multiplied([r, g, b, a * line]));
        }
        let body = self.grained(body, here, grain);
        let mut all = outer;
        for (outer, body) in all.iter_mut().zip(body) {
            *outer = mix(*outer, body, edge) * cut;
        }
        all
    }

    fn within(&self, shadow: &Shadow, [x, y]: Two, edge: f32) -> f32 {
        let feather = self.plate.feather;
        let wide = shadow.sigma.hypot(feather);
        let shape = Shape {
            half: self.shape.half.map(|side| side - shadow.spread),
            radius: (self.shape.radius - shadow.spread).max(0.0),
        };
        let much = 1.0 - shape.soft([x - shadow.x, y - shadow.y], wide, self.scale);
        if feather <= 0.0 {
            return much;
        }
        let together = both(inverse_normal(much), inverse_normal(edge), -feather / wide);
        (together / edge.max(1e-3)).clamp(0.0, 1.0)
    }

    fn thrown(&self, shadow: &Shadow, [x, y]: Two, edge: f32) -> f32 {
        let feather = self.plate.feather;
        let wide = shadow.sigma.hypot(feather);
        let shape = self.shape.grown(shadow.spread);
        let much = shape.soft([x - shadow.x, y - shadow.y], wide, self.scale);
        if feather <= 0.0 {
            return much;
        }
        let together = both(inverse_normal(much), -inverse_normal(edge), -feather / wide);
        (together / (1.0 - edge).max(1e-3)).clamp(0.0, 1.0)
    }
}

/// A fill's colour at a place on its plate, as a part of its size.
fn colour(fill: &Fill, [x, y]: Two, rect: Rect) -> Ink {
    let (along, stops) = match fill {
        Fill::Solid(ink) => return *ink,
        Fill::Linear { from, to, stops } => {
            let line = [
                (to[0] - from[0]) * rect.width,
                (to[1] - from[1]) * rect.height,
            ];
            let q = [(x - from[0]) * rect.width, (y - from[1]) * rect.height];
            let long = line[0] * line[0] + line[1] * line[1];
            ((q[0] * line[0] + q[1] * line[1]) / long, stops)
        }
        Fill::Radial { at, reach, stops } => {
            let far = long((x - at[0]) / reach[0], (y - at[1]) / reach[1]);
            (far, stops)
        }
    };
    let stops = stops.iter().take(Plate::STOPS);
    let mut before: Option<&Stop> = None;
    for stop in stops {
        if along <= stop.at {
            return before.map_or(stop.ink, |last| {
                let by = (along - last.at) / (stop.at - last.at).max(1e-6);
                let mut ink = last.ink;
                for (a, b) in ink.iter_mut().zip(stop.ink) {
                    *a = mix(*a, b, by);
                }
                ink
            });
        }
        before = Some(stop);
    }
    before.map_or([0.0; 4], |last| last.ink)
}
