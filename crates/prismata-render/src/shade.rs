//! The outer shadows of a plate as a picture of their own, which all plates with the same
//! corners and shadows have between them (`compositor/shades.rs` says how it is used).

use crate::plate::{Plate, Rect, Shadow, spill};

/// The outer shadows of a plate, wherever it is.
#[derive(Debug, Clone)]
pub(crate) struct Shade {
    /// All that they depend on, as bits.
    pub(crate) key: Vec<u32>,
    /// What is drawn: the plate without the straight part of its sides.
    pub(crate) plate: Plate,
    /// How large the picture is, in pixels.
    pub(crate) size: (u32, u32),
    /// How much of half of each side is left out, and where the middle is, in points.
    pub(crate) lies: [f32; 4],
}

impl Shade {
    /// Nothing where a plate has no outer shadow, or more than there are channels, or one
    /// too large to be kept.
    pub(crate) fn of(plate: &Plate, scale: f32) -> Option<Self> {
        let drawn = plate.shadows.iter().take(Plate::SHADOWS);
        let outer: Vec<Shadow> = drawn.filter(|s| !s.inner).copied().collect();
        if outer.is_empty()
            || outer.len() > CHANNELS
            || plate.rect.width <= 0.0
            || plate.rect.height <= 0.0
        {
            return None;
        }
        let radius = plate.radius.min(plate.rect.short_side() / 2.0);
        // How far along a side its corner is still felt.
        let felt = |along: fn(&Shadow) -> f32| {
            let of = |s: &Shadow| {
                let corner = (radius + s.spread).max(0.0) - s.spread;
                corner + along(s).abs() + spill(s.sigma.hypot(plate.feather))
            };
            outer.iter().map(of).fold(radius, f32::max).ceil()
        };
        // In whole pixels, so that a plate that stands on them reads what is on them.
        let cut = |side: f32, felt: f32| ((side / 2.0 - felt).max(0.0) * scale).floor() / scale;
        let less = [
            cut(plate.rect.width, felt(|s| s.x)),
            cut(plate.rect.height, felt(|s| s.y)),
        ];
        let [across, down] = [
            plate.rect.width - 2.0 * less[0],
            plate.rect.height - 2.0 * less[1],
        ];
        let around = (plate.reach() * scale).ceil();
        let pixels = |side: f32| (side * scale).ceil() + 2.0 * around;
        let (width, height) = (pixels(across), pixels(down));
        if width.max(height) > LARGEST {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "at least 2 and no more than LARGEST"
        )]
        let size = (width as u32, height as u32);
        let around = around / scale;
        let rect = Rect::new(around, around, across, down);
        let key = [across, down, radius, plate.feather, scale].into_iter();
        let key = key.chain(outer.iter().flat_map(|s| [s.x, s.y, s.sigma, s.spread]));
        Some(Self {
            key: key.map(f32::to_bits).collect(),
            plate: Plate {
                rect,
                radius,
                feather: plate.feather,
                shadows: outer,
                ..Plate::default()
            },
            size,
            lies: [less[0], less[1], around + across / 2.0, around + down / 2.0],
        })
    }

    pub(crate) fn bytes(&self) -> u64 {
        let (width, height) = self.size;
        u64::from(width)
            .saturating_mul(u64::from(height))
            .saturating_mul(4)
    }
}

/// How many shadows a picture has room for. Core gives no plate more.
const CHANNELS: usize = 4;
/// The longest side of a picture that is kept, in pixels.
const LARGEST: f32 = 1024.0; // lint-tokens: allow(a limit of memory, which changes no pixel)
