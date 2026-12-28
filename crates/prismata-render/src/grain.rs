//! Frost's grain. Core publishes it as an SVG that names SVG's own turbulence
//! (`prismata_core::assets::GRAIN_SVG`), so it is worked out here as SVG 1.1
//! §15.24 says, and no picture of it is bundled.

use prismata_core::generated::flat::light::frost_grain::TILE;

/// Core's own description.
const DESCRIPTION: &str = prismata_core::assets::GRAIN_SVG;

/// SVG's tables have so many places.
const SIZE: usize = 256;

/// A square of grain that joins itself on every side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grain {
    side: u32,
    /// Red, green, blue and alpha for each pixel. The colour is not multiplied by the
    /// alpha.
    pixels: Vec<u8>,
}

/// SVG's generator: Park and Miller's minimal standard, by Schrage's method.
struct Random(i64);

impl Random {
    const M: i64 = 2_147_483_647;
    const A: i64 = 16807;

    fn next(&mut self) -> i64 {
        self.0 = self.0.wrapping_mul(Self::A).rem_euclid(Self::M);
        self.0
    }

    fn below(&mut self, most: usize) -> usize {
        let most = i64::try_from(most).unwrap_or(1).max(1);
        usize::try_from(self.next().rem_euclid(most)).unwrap_or(0)
    }
}

struct Tables {
    lattice: [usize; SIZE],
    /// Four channels, each a direction for each place.
    toward: [[[f64; 2]; SIZE]; 4],
}

impl Tables {
    fn new() -> Self {
        // A seed of nought is 1.
        let mut random = Random(1);
        let mut toward = [[[0.0; 2]; SIZE]; 4];
        for channel in &mut toward {
            for way in channel.iter_mut() {
                let mut part = || {
                    let at = random.below(SIZE.saturating_mul(2));
                    (whole(at) - whole(SIZE)) / whole(SIZE)
                };
                let (x, y) = (part(), part());
                let long = x.hypot(y);
                *way = [x / long, y / long];
            }
        }
        let mut lattice = std::array::from_fn(|at| at);
        for at in (1..SIZE).rev() {
            lattice.swap(at, random.below(SIZE));
        }
        Self { lattice, toward }
    }

    fn place(&self, at: usize) -> usize {
        self.lattice.get(at % SIZE).copied().unwrap_or(0)
    }

    /// One octave at a point, in a square that repeats every `turn` places.
    fn noise(&self, channel: usize, [x, y]: [f64; 2], turn: f64) -> f64 {
        let smooth = |t: f64| t * t * (3.0 - 2.0 * t); // lint-tokens: allow(SVG 1.1 s_curve)
        let (left, top) = (x.floor(), y.floor());
        let (rx, ry) = (x - left, y - top);
        let corner = |dx: f64, dy: f64| {
            let (cx, cy) = ((left + dx).rem_euclid(turn), (top + dy).rem_euclid(turn));
            let at = self.place(self.place(index(cx)).wrapping_add(index(cy)));
            let ways = self.toward.get(channel);
            let [gx, gy] = ways.and_then(|w| w.get(at)).copied().unwrap_or_default();
            (rx - dx) * gx + (ry - dy) * gy
        };
        let mix = |t: f64, a: f64, b: f64| a + t * (b - a);
        let (sx, sy) = (smooth(rx), smooth(ry));
        mix(
            sy,
            mix(sx, corner(0.0, 0.0), corner(1.0, 0.0)),
            mix(sx, corner(0.0, 1.0), corner(1.0, 1.0)),
        )
    }
}

#[allow(clippy::cast_precision_loss, reason = "a place in a table of 256")]
fn whole(at: usize) -> f64 {
    at as f64
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a whole number that is not negative, from `rem_euclid`"
)]
fn index(at: f64) -> usize {
    at as usize
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "within a byte, as it is clamped"
)]
fn byte(value: f64) -> u8 {
    (value.clamp(0.0, 1.0) * f64::from(u8::MAX)).round() as u8
}

/// A number that core's description gives for `name`.
fn said(name: &str) -> Option<f64> {
    let (_, after) = DESCRIPTION.split_once(&format!("{name}=\""))?;
    after.split('"').next()?.parse().ok()
}

/// Below this the sRGB curve is a straight line.
const STRAIGHT: f64 = 0.003_130_8; // lint-tokens: allow(the sRGB curve)

/// SVG's filters work in linear light, and the picture is in sRGB.
fn encoded(light: f64) -> f64 {
    let light = light.clamp(0.0, 1.0);
    if light <= STRAIGHT {
        light * 12.92 // lint-tokens: allow(the sRGB curve)
    } else {
        1.055 * light.powf(1.0 / 2.4) - 0.055 // lint-tokens: allow(the sRGB curve)
    }
}

impl Default for Grain {
    fn default() -> Self {
        Self::new()
    }
}

impl Grain {
    /// The grain at a place, in points, between the pixels nearest to it.
    #[cfg(feature = "software")]
    pub(crate) fn at(&self, x: f32, y: f32) -> [f32; 4] {
        let (x, y) = (x - 0.5, y - 0.5);
        let (left, top) = (x.floor(), y.floor());
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a place on a plate, in points"
        )]
        let whole = |n: f32| n as i64;
        let side = i64::from(self.side);
        let pixel = |across: i64, down: i64| {
            let along = |n: i64| usize::try_from(n.rem_euclid(side)).unwrap_or(0);
            let row = along(down).saturating_mul(along(side.saturating_sub(1)).saturating_add(1));
            let at = row.saturating_add(along(across)).saturating_mul(4);
            let four = self.pixels.get(at..at.saturating_add(4)).unwrap_or(&[0; 4]);
            std::array::from_fn(|c| {
                f32::from(four.get(c).copied().unwrap_or(0)) / f32::from(u8::MAX)
            })
        };
        let (across, down) = (whole(left), whole(top));
        let (right, foot) = (across.saturating_add(1), down.saturating_add(1));
        let mix = |a: [f32; 4], b: [f32; 4], by: f32| {
            let mut all = a;
            for (a, b) in all.iter_mut().zip(b) {
                *a += (b - *a) * by;
            }
            all
        };
        let above = mix(pixel(across, down), pixel(right, down), x - left);
        let below = mix(pixel(across, foot), pixel(right, foot), x - left);
        mix(above, below, y - top)
    }

    /// Core's grain, a pixel for each point.
    #[must_use]
    pub fn new() -> Self {
        let tables = Tables::new();
        let side = TILE.round();
        let octaves = said("numOctaves").map_or(0, index);
        // Stitched, as many whole turns as come nearest go into the square.
        let turns = (side * said("baseFrequency").unwrap_or(0.0)).round();
        let mut pixels = Vec::new();
        for y in 0..index(side) {
            for x in 0..index(side) {
                let [r, g, b, a] = std::array::from_fn(|channel| {
                    let (mut sum, mut turn, mut part) = (0.0, turns, 1.0);
                    for _ in 0..octaves {
                        let at = [whole(x) * turn / side, whole(y) * turn / side];
                        sum += tables.noise(channel, at, turn) * part;
                        turn *= 2.0;
                        part /= 2.0;
                    }
                    f64::midpoint(sum, 1.0)
                });
                // Saturation 0, by the weights that SVG gives.
                let grey = byte(encoded(0.213 * r + 0.715 * g + 0.072 * b)); // lint-tokens: allow(SVG's own weights for saturate)
                pixels.extend([grey, grey, grey, byte(a)]);
            }
        }
        Self {
            side: u32::try_from(index(side)).unwrap_or(0),
            pixels,
        }
    }

    /// How many pixels it has along a side.
    #[must_use]
    pub fn side(&self) -> u32 {
        self.side
    }

    /// Its pixels, four bytes for each: red, green, blue and alpha.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The mean of a channel, and how far its pixels are from it.
    fn spread(grain: &Grain, channel: usize) -> (f64, f64) {
        let all: Vec<f64> = grain
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter_map(|p| p.get(channel).copied().map(f64::from))
            .collect();
        let count = whole(all.len());
        let mean = all.iter().sum::<f64>() / count;
        let far = all.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / count;
        (mean, far.sqrt())
    }

    #[test]
    fn it_is_core_s_and_joins_itself() {
        assert_eq!(said("baseFrequency"), Some(0.86)); // lint-tokens: allow(a test of what core says)
        assert_eq!(said("numOctaves"), Some(3.0)); // lint-tokens: allow(a test of what core says)
        let grain = Grain::new();
        assert_eq!(grain.side(), 160);
        assert_eq!(grain.pixels().len(), 160 * 160 * 4);
        let (alpha, far) = spread(&grain, 3);
        assert!((alpha - 127.5).abs() < 3.0 && far > 15.0, "{alpha} {far}"); // lint-tokens: allow(a test's own numbers)
        assert_eq!(grain, Grain::new());
    }
}
