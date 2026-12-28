//! What a thing on a picture depends on, as one number. Two that have the same number are
//! drawn alike.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;

use vello_gpu::kurbo::PathEl;

use crate::content::{Area, Content, Icon, Mark};
use crate::plate::{Ink, Rect};

#[derive(Default)]
pub(super) struct Digest(DefaultHasher);

impl Digest {
    pub(super) fn number(&mut self, number: u64) {
        self.0.write_u64(number);
    }

    pub(super) fn bytes(&mut self, bytes: impl Iterator<Item = u8>) {
        let all: Vec<u8> = bytes.collect();
        self.0.write(&all);
    }

    pub(super) fn floats(&mut self, all: &[f32]) {
        for number in all {
            self.0.write_u32(number.to_bits());
        }
    }

    pub(super) fn done(&self) -> u64 {
        self.0.finish()
    }
}

/// Something that is painted already, and what it covers.
#[derive(Debug, Clone, Copy)]
pub(super) struct Under {
    pub(super) covers: Rect,
    pub(super) what: u64,
}

/// Words and icons, wherever `area` is: they are drawn once for a card that moves by whole
/// pixels.
pub(crate) fn content(of: &Content, area: Area, scale: f32) -> u64 {
    let mut all = Digest::default();
    #[allow(
        clippy::cast_precision_loss,
        reason = "a place on a picture, in pixels"
    )]
    let [left, top] = [area.x, area.y].map(|n| n as f32);
    let place = |rect: Rect| {
        [
            rect.x * scale - left,
            rect.y * scale - top,
            rect.width * scale,
            rect.height * scale,
        ]
    };
    all.number(area.width.into());
    all.number(area.height.into());
    all.floats(&[scale]);
    if let Some(clip) = of.clip {
        all.floats(&place(clip.rect));
        all.floats(&[clip.radius]);
    }
    let ink = |all: &mut Digest, ink: &Ink| all.floats(ink);
    for mark in &of.marks {
        match mark {
            Mark::Letters { face, run, ink: of } => {
                all.number(1);
                all.number(face.data().data.id());
                all.number(face.index().into());
                all.bytes(face.coords().iter().flat_map(|c| c.to_le_bytes()));
                all.floats(&[run.size, run.skew.unwrap_or(f32::NAN)]);
                all.number(run.embolden.into());
                all.number(u64::try_from(run.glyphs.len()).unwrap_or(0));
                for glyph in &run.glyphs {
                    all.number(glyph.id.into());
                    all.floats(&[glyph.x - left, glyph.y - top]);
                }
                ink(&mut all, of);
            }
            Mark::Icon {
                icon,
                at,
                line,
                ink: of,
            } => {
                all.number(2);
                paths(&mut all, icon);
                all.floats(&place(*at));
                all.floats(&[*line]);
                ink(&mut all, of);
            }
        }
    }
    all.done()
}

fn paths(all: &mut Digest, icon: &Icon) {
    let (parts, grid) = icon.parts();
    all.floats(&[grid]);
    for path in parts {
        all.number(u64::try_from(path.elements().len()).unwrap_or(0));
        for part in path.elements() {
            let (kind, points) = match *part {
                PathEl::MoveTo(a) => (0, [a, a, a]),
                PathEl::LineTo(a) => (1, [a, a, a]),
                PathEl::QuadTo(a, b) => (2, [a, b, b]),
                PathEl::CurveTo(a, b, c) => (3, [a, b, c]),
                PathEl::ClosePath => (4, Default::default()),
            };
            all.number(kind);
            for point in points {
                all.number(point.x.to_bits());
                all.number(point.y.to_bits());
            }
        }
    }
}
