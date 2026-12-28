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

use crate::shade::Shade;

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
