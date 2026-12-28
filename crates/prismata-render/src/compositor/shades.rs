//! Outer shadows, drawn once and kept (design 02 §8): they are more than half of what a
//! list of Resin cards costs (S-04 §5).
//!
//! What is kept is how much there is of each shadow, one in each channel. The plate's own
//! shader reads that and gives it its colour, so how it is blended is as it was, and what
//! eight bits lose is lost of the coverage and not of a faint colour. Along the straight
//! part of a side a shadow does not change. So that part is left out of the picture, and
//! all plates with the same corners and shadows have one between them, in every theme.

use std::collections::HashMap;

use wgpu::TextureView;

use super::uniforms::Four;
use crate::plate::{Plate, Rect, Shadow, spill};

/// The outer shadows of a plate, wherever it is.
#[derive(Debug, Clone)]
pub(super) struct Shade {
    /// All that they depend on, as bits.
    pub(super) key: Vec<u32>,
    /// What is drawn: the plate without the straight part of its sides.
    pub(super) plate: Plate,
    /// How large the picture is, in pixels.
    pub(super) size: (u32, u32),
    /// How much of half of each side is left out, and where the middle is, in points.
    pub(super) lies: Four,
}

impl Shade {
    /// Nothing where a plate has no outer shadow, or more than there are channels, or one
    /// too large to be kept.
    pub(super) fn of(plate: &Plate, scale: f32) -> Option<Self> {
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

    fn bytes(&self) -> u64 {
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
/// How much is kept in all, in bytes.
const MOST: u64 = 16 << 20;
/// How many frames a shadow is kept for after it was last seen.
const FRAMES: u64 = 120;

struct Kept {
    view: TextureView,
    bytes: u64,
    last: u64,
}

/// The shadows that are kept.
#[derive(Default)]
pub(super) struct Shades {
    kept: HashMap<Vec<u32>, Kept>,
    /// Those that were met once, and when. One that is met again is drawn. A button that
    /// grows has another shadow in every frame, and none of them is worth keeping.
    met: HashMap<Vec<u32>, u64>,
    bytes: u64,
    frame: u64,
}

/// What there is for a shadow.
pub(super) enum Has {
    /// Its picture.
    Kept(TextureView),
    /// Nothing yet, and it should be drawn now.
    Wanted,
    /// Nothing, and the plate draws it by itself.
    Not,
}

impl Shades {
    pub(super) fn begin(&mut self) {
        self.frame = self.frame.saturating_add(1);
        let now = self.frame;
        self.met.retain(|_, met| met.saturating_add(1) >= now);
        self.kept
            .retain(|_, kept| kept.last.saturating_add(FRAMES) >= now);
        self.bytes = self.kept.values().map(|kept| kept.bytes).sum();
    }

    pub(super) fn find(&mut self, shade: &Shade) -> Has {
        if let Some(kept) = self.kept.get_mut(&shade.key) {
            kept.last = self.frame;
            return Has::Kept(kept.view.clone());
        }
        if self.met.insert(shade.key.clone(), self.frame).is_none() {
            return Has::Not;
        }
        if self.room_for(shade.bytes()) {
            Has::Wanted
        } else {
            Has::Not
        }
    }

    /// Makes room by letting go of what was not seen for longest. What this frame has
    /// stays.
    fn room_for(&mut self, bytes: u64) -> bool {
        while self.bytes.saturating_add(bytes) > MOST {
            let old = self.kept.iter().filter(|(_, kept)| kept.last < self.frame);
            let old = old
                .min_by_key(|(_, kept)| kept.last)
                .map(|(key, _)| key.clone());
            let Some(kept) = old.and_then(|key| self.kept.remove(&key)) else {
                return false;
            };
            self.bytes = self.bytes.saturating_sub(kept.bytes);
        }
        true
    }

    pub(super) fn keep(&mut self, shade: Shade, view: TextureView) {
        let bytes = shade.bytes();
        self.met.remove(&shade.key);
        self.bytes = self.bytes.saturating_add(bytes);
        let last = self.frame;
        self.kept.insert(shade.key, Kept { view, bytes, last });
    }

    /// How much is kept, in bytes.
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }

    pub(super) fn empty(&mut self) {
        self.kept.clear();
        self.met.clear();
        self.bytes = 0;
    }
}
