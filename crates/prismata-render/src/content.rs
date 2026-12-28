//! Words and icons (design 02 §4.1): what a picture has besides surfaces. Vello draws
//! them, each [`Content`] on a picture of its own, which the compositor then lays between
//! the plates beneath and above it.

mod vello;

use std::sync::Arc;

use prismata_text::{Face, Fonts, Run};
use vello_gpu::kurbo::{Affine, BezPath, Shape as _};

use crate::plate::{Clip, Ink, Rect};

pub(crate) use vello::{Area, ContentRasterizer, Drawn, Graphics};
#[cfg(feature = "software")]
pub(crate) use vello::{Software, rasterize};

/// An icon as core draws it: lines and areas on a square grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Icon {
    lines: BezPath,
    areas: BezPath,
    grid: f32,
}

impl Icon {
    /// Core's own path data, `stroke` and `fill`, on a grid of `grid` units. Nothing if
    /// either is no path data.
    #[must_use]
    pub fn read(stroke: &str, fill: &str, grid: f32) -> Option<Self> {
        let read = |data| BezPath::from_svg(data).ok();
        let (lines, areas) = (read(stroke)?, read(fill)?);
        (grid > 0.0).then_some(Self { lines, areas, grid })
    }
}

impl Icon {
    /// An area on a grid of one unit.
    pub(crate) fn filled(path: impl Iterator<Item = vello_gpu::kurbo::PathEl>) -> Self {
        Self {
            lines: BezPath::new(),
            areas: path.collect(),
            grid: 1.0,
        }
    }

    /// Its lines and its areas, and how many units its grid has.
    pub(crate) fn parts(&self) -> ([&BezPath; 2], f32) {
        ([&self.lines, &self.areas], self.grid)
    }

    /// Lines on a grid of one unit.
    pub(crate) fn drawn(path: impl Iterator<Item = vello_gpu::kurbo::PathEl>) -> Self {
        Self {
            lines: path.collect(),
            areas: BezPath::new(),
            grid: 1.0,
        }
    }
}

/// One thing drawn with ink.
#[derive(Debug, Clone)]
pub enum Mark {
    /// Letters of one face.
    Letters {
        /// The face.
        face: Face,
        /// The letters, on the pixels of the screen they were asked for.
        run: Run,
        /// Their colour. A letter that has colours of its own keeps them.
        ink: Ink,
    },
    /// An icon.
    Icon {
        /// Its drawing.
        icon: Arc<Icon>,
        /// Its box, in points. The drawing may reach past it, and is not cut.
        at: Rect,
        /// How wide its lines are, in points. They stay so at every size.
        line: f32,
        /// Its colour.
        ink: Ink,
    },
}

/// Words and icons that lie on the same surface.
#[derive(Debug, Clone, Default)]
pub struct Content {
    /// From the lowest up.
    pub marks: Vec<Mark>,
    /// What cuts them off.
    pub clip: Option<Clip>,
}

impl Content {
    /// Adds words. `runs` are from [`Fonts::runs`], for the scale of the picture that this
    /// is drawn on.
    pub fn write(&mut self, fonts: &Fonts, runs: Vec<Run>, ink: Ink) {
        let marks = runs.into_iter().filter_map(|run| {
            let face = fonts.face(run.face)?;
            Some(Mark::Letters { face, run, ink })
        });
        self.marks.extend(marks);
    }

    /// Some of its letters may be pictures.
    #[cfg(feature = "software")]
    pub(crate) fn has_pictures(&self) -> bool {
        self.marks.iter().any(|mark| match mark {
            Mark::Letters { face, .. } => face.has_pictures(),
            Mark::Icon { .. } => false,
        })
    }

    /// What it may cover, in points, on a picture of `scale` pixels to the point.
    #[must_use]
    pub fn bounds(&self, scale: f32) -> Rect {
        let marks = self.marks.iter().filter_map(|mark| mark.bounds(scale));
        let all = marks.reduce(Rect::with).unwrap_or_default();
        self.clip.map_or(all, |clip| all.within(clip.rect))
    }
}

impl Mark {
    pub(crate) fn bounds(&self, scale: f32) -> Option<Rect> {
        match self {
            Self::Letters { face, run, .. } => {
                let [left, up, right, down] = face.reach(run.size);
                let leans = lean(run).abs() * up.max(down);
                let more = leans + thicker(run) + 1.0;
                let each = run
                    .glyphs
                    .iter()
                    .map(|g| Rect::new(g.x - left, g.y - up, left + right, up + down).grown(more));
                let all = each.reduce(Rect::with)?;
                Some(Rect::new(
                    all.x / scale,
                    all.y / scale,
                    all.width / scale,
                    all.height / scale,
                ))
            }
            Self::Icon { icon, at, line, .. } => {
                let placed = placed(icon, *at, 1.0);
                let both = [&icon.lines, &icon.areas].into_iter();
                let both = both.filter(|path| !path.is_empty());
                let all = both.map(|path| moved(path, placed).bounding_box());
                let all = all.reduce(|a, b| a.union(b))?;
                #[allow(clippy::cast_possible_truncation, reason = "a length in points")]
                let [x, y, width, height] =
                    [all.x0, all.y0, all.width(), all.height()].map(|n| n as f32);
                Some(Rect::new(x, y, width, height).grown(line / 2.0 + 1.0 / scale))
            }
        }
    }
}

/// From an icon's grid to pixels.
fn placed(icon: &Icon, at: Rect, scale: f32) -> Affine {
    let [x, y, width, height] = [at.x, at.y, at.width, at.height].map(|n| f64::from(n * scale));
    let grid = f64::from(icon.grid);
    Affine::new([width / grid, 0.0, 0.0, height / grid, x, y])
}

fn moved(path: &BezPath, by: Affine) -> BezPath {
    let mut path = path.clone();
    path.apply_affine(by);
    path
}

/// How far a face without a slant leans, across for each pixel up.
fn lean(run: &Run) -> f32 {
    run.skew.map_or(0.0, |by| by.to_radians().tan())
}

/// How much further out each edge is drawn, in pixels, where a face has no weight that is
/// heavy enough: from a 48th of the size for small letters to a 64th for large ones. The
/// baseline has none of these, because Manrope has every weight.
fn thicker(run: &Run) -> f32 {
    const SMALL: (f32, f32) = (9.0, 1.0 / 48.0); // lint-tokens: allow(how renderers thicken a face, not a size of the design)
    const LARGE: (f32, f32) = (36.0, 1.0 / 64.0); // lint-tokens: allow(as above)
    if !run.embolden {
        return 0.0;
    }
    let along = ((run.size - SMALL.0) / (LARGE.0 - SMALL.0)).clamp(0.0, 1.0);
    run.size * (SMALL.1 + (LARGE.1 - SMALL.1) * along)
}
