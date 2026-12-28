//! Pictures without a graphics processor (design 02 §9): the same plates, worked out by
//! the same closed forms as `plate.wgsl`, and Vello's words on the processor.
//!
//! Nothing is blurred here, so a plate never reads what is beneath it, and rows can be
//! drawn on every core at once. Only what changed since the last picture is drawn again.
//! It counts in floating point and rounds once, at the end.

mod plate;
mod sums;

use std::collections::HashMap;
use std::fmt;
use std::ops::Range;
use std::sync::Arc;

use crate::compositor::{Size, cut, digest};
use crate::content::{Area, Content, rasterize};
use crate::grain::Grain;
use crate::plate::{Paint, Plate, Rect};
use crate::shade::Shade;
use plate::{Covers, Drawn};

/// How many pictures a shadow is kept for after it was last in one.
const FRAMES: u64 = 30;

/// A colour that is multiplied by its alpha.
type Premultiplied = [f32; 4];

fn lay(under: Premultiplied, over: Premultiplied) -> Premultiplied {
    let rest = 1.0 - over[3];
    let mut all = under;
    for (under, over) in all.iter_mut().zip(over) {
        *under = over + *under * rest;
    }
    all
}

/// Whole pixels of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// The first column.
    pub left: usize,
    /// The first row.
    pub top: usize,
    /// The column after the last.
    pub right: usize,
    /// The row after the last.
    pub foot: usize,
}

impl Part {
    fn of(rect: Rect, size: Size) -> Option<Self> {
        let cut = cut(rect.within(size.all()), size.scale, size.in_pixels())?;
        let whole = |n: u32| usize::try_from(n).unwrap_or(0);
        let (x, y, width, height) = (whole(cut.0), whole(cut.1), whole(cut.2), whole(cut.3));
        Some(Self {
            left: x,
            top: y,
            right: x.saturating_add(width),
            foot: y.saturating_add(height),
        })
    }

    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            foot: self.foot.max(other.foot),
        }
    }

    /// The columns of row `y` that are in both.
    fn columns(self, y: usize, other: Self) -> Option<Range<usize>> {
        let has = |part: Self| (part.top..part.foot).contains(&y);
        let columns = self.left.max(other.left)..self.right.min(other.right);
        (has(self) && has(other) && !columns.is_empty()).then_some(columns)
    }
}

/// Words and icons that are drawn already.
struct Words {
    /// Four bytes for each pixel, multiplied by the alpha.
    pixels: Vec<u8>,
    width: usize,
}

/// What a thing on a picture is, to tell whether it changed.
#[derive(Debug, Clone, PartialEq)]
enum What {
    Plate(Plate),
    Words(u64),
    Group(f32, Vec<(What, Part)>),
}

/// The same, ready to be drawn.
enum How {
    Plate(Box<Drawn>),
    Words(Arc<Words>),
    Group(f32, Vec<(How, Part)>),
}

type Steps = (Vec<(What, Part)>, Vec<(How, Part)>);

/// Draws row `y` of `whole` on `row`.
fn draw(steps: &[(How, Part)], y: usize, whole: Part, grain: &Grain, row: &mut [Premultiplied]) {
    for (how, part) in steps {
        let Some(columns) = part.columns(y, whole) else {
            continue;
        };
        let from = columns.start.saturating_sub(whole.left);
        let to = columns.end.saturating_sub(whole.left);
        let Some(there) = row.get_mut(from..to) else {
            continue;
        };
        match how {
            How::Plate(plate) => plate.row(y, columns.start, grain, there),
            How::Words(words) => {
                let first = y.saturating_sub(part.top).saturating_mul(words.width);
                let first = first.saturating_add(columns.start.saturating_sub(part.left));
                let pixels = words.pixels.get(first.saturating_mul(4)..);
                let pixels = pixels.unwrap_or_default().as_chunks::<4>().0;
                for (under, over) in there.iter_mut().zip(pixels) {
                    if over[3] > 0 {
                        *under = lay(*under, over.map(|c| f32::from(c) / f32::from(u8::MAX)));
                    }
                }
            }
            How::Group(opacity, inside) => {
                let mut own = there.to_vec();
                let here = Part {
                    left: columns.start,
                    right: columns.end,
                    ..whole
                };
                draw(inside, y, here, grain, &mut own);
                for (under, over) in there.iter_mut().zip(own) {
                    for (a, b) in under.iter_mut().zip(over) {
                        *a += (b - *a) * opacity;
                    }
                }
            }
        }
    }
}

/// Draws without a graphics processor. Glass is not seen through: a scene for it is
/// drawn with [`draw_plain`](crate::picture::draw_plain).
pub struct Software {
    resources: vello_cpu::Resources,
    grain: Grain,
    size: (u32, u32),
    /// The last picture, four bytes for each pixel.
    pixels: Vec<u8>,
    before: Vec<(What, Part)>,
    words: HashMap<u64, (Arc<Words>, bool)>,
    /// Shadows that were met in two pictures, and the last picture they were in. One that
    /// is met first has none yet.
    shades: HashMap<Vec<u32>, (Option<Arc<Covers>>, u64)>,
    frame: u64,
    written: usize,
    changed: Option<Part>,
    trouble: Option<String>,
}

impl fmt::Debug for Software {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Software")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

impl Default for Software {
    fn default() -> Self {
        Self {
            resources: vello_cpu::Resources::new(),
            grain: Grain::new(),
            size: (0, 0),
            pixels: Vec::new(),
            before: Vec::new(),
            words: HashMap::new(),
            shades: HashMap::new(),
            frame: 0,
            written: 0,
            changed: None,
            trouble: None,
        }
    }
}

impl Software {
    /// Draws `paints` from the first to the last. Gives the picture: red, green, blue and
    /// alpha for each pixel, from the top left on.
    pub fn draw(&mut self, size: Size, paints: &[Paint]) -> &[u8] {
        let of = size.in_pixels();
        self.trouble = None;
        self.written = 0;
        for (_, used) in self.words.values_mut() {
            *used = false;
        }
        self.frame = self.frame.saturating_add(1);
        let (now, steps) = self.steps(paints, size);
        let frame = self.frame;
        self.shades.retain(|_, (covers, last)| {
            let kept = if covers.is_some() { FRAMES } else { 1 };
            last.saturating_add(kept) >= frame
        });
        self.words.retain(|_, (_, used)| *used);
        let whole = Part::of(size.all(), size);
        if self.size == of {
            self.changed = difference(&self.before, &now);
        } else {
            self.size = of;
            self.changed = whole;
            let [width, height] = [of.0, of.1].map(|n| usize::try_from(n).unwrap_or(0));
            self.pixels.clear();
            self.pixels
                .resize(width.saturating_mul(height).saturating_mul(4), 0);
        }
        self.before = now;
        if let Some(part) = self.changed {
            self.fill(part, &steps);
        }
        &self.pixels
    }

    /// Which part of the last picture is not as it was in the one before it.
    #[must_use]
    pub fn changed(&self) -> Option<Part> {
        self.changed
    }

    /// How many layers of words and icons the last picture had to be drawn for.
    #[must_use]
    pub fn words(&self) -> usize {
        self.written
    }

    /// What the last picture lacks, in words. Nothing where all of it is there.
    #[must_use]
    pub fn trouble(&self) -> Option<&str> {
        self.trouble.as_deref()
    }

    /// Lets go of what it keeps between pictures. The next is drawn whole.
    pub fn empty(&mut self) {
        *self = Self::default();
    }

    fn steps(&mut self, paints: &[Paint], size: Size) -> Steps {
        let mut all = Steps::default();
        for paint in paints {
            let Some(part) = Part::of(paint.bounds(size.scale), size) else {
                continue;
            };
            let (what, how, part) = match paint {
                Paint::Plate(plate) => (
                    What::Plate(plate.clone()),
                    How::Plate(Box::new(self.plate(plate, size.scale))),
                    part,
                ),
                Paint::Content(content) => {
                    let Some((what, words, part)) = self.content(content, size) else {
                        continue;
                    };
                    (What::Words(what), How::Words(words), part)
                }
                Paint::Group { opacity, .. } if *opacity <= 0.0 => continue,
                Paint::Group { opacity, of } => {
                    let (what, how) = self.steps(of, size);
                    let opacity = opacity.min(1.0);
                    (What::Group(opacity, what), How::Group(opacity, how), part)
                }
            };
            all.0.push((what, part));
            all.1.push((how, part));
        }
        all
    }

    fn plate(&mut self, plate: &Plate, scale: f32) -> Drawn {
        let drawn = Drawn::new(plate, scale);
        let Some(shade) = Shade::of(plate, scale) else {
            return drawn;
        };
        let now = self.frame;
        let Some((covers, last)) = self.shades.get_mut(&shade.key) else {
            self.shades.insert(shade.key, (None, now));
            return drawn;
        };
        *last = now;
        let covers = covers.get_or_insert_with(|| Arc::new(Covers::new(&shade, scale)));
        drawn.shaded(Arc::clone(covers), shade.lies)
    }

    fn content(&mut self, content: &Content, size: Size) -> Option<(u64, Arc<Words>, Part)> {
        let seen = content.bounds(size.scale).within(size.all());
        let (x, y, width, height) = cut(seen, size.scale, size.in_pixels())?;
        let area = Area {
            x,
            y,
            width: u16::try_from(width).ok()?,
            height: u16::try_from(height).ok()?,
        };
        let part = Part::of(seen, size)?;
        let what = digest::content(content, area, size.scale);
        if let Some((words, used)) = self.words.get_mut(&what) {
            *used = true;
            return Some((what, Arc::clone(words), part));
        }
        self.written = self.written.saturating_add(1);
        let (pixels, missing) = rasterize(&mut self.resources, content, area, size.scale);
        if missing > 0 {
            self.trouble = Some(format!("{missing} letters could not be drawn"));
        }
        let words = Arc::new(Words {
            pixels: pixels.data_as_u8_slice().to_vec(),
            width: usize::from(area.width),
        });
        self.words.insert(what, (Arc::clone(&words), true));
        Some((what, words, part))
    }

    /// Draws `part` of the picture anew, on every core.
    fn fill(&mut self, part: Part, steps: &[(How, Part)]) {
        let wide = usize::try_from(self.size.0).unwrap_or(0).saturating_mul(4);
        let rows = part.foot.saturating_sub(part.top);
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        // Bands that are small enough for no core to wait long for another.
        let band = rows.div_ceil(cores.saturating_mul(4)).max(1);
        let from = part.top.saturating_mul(wide);
        let to = part.foot.saturating_mul(wide);
        let Some(there) = self.pixels.get_mut(from..to) else {
            return;
        };
        let grain = &self.grain;
        let bands = there.chunks_mut(wide.saturating_mul(band).max(1));
        let bands = std::sync::Mutex::new(bands.enumerate());
        let work = || {
            let across = part.right.saturating_sub(part.left);
            let mut row = vec![[0.0; 4]; across];
            loop {
                let next = bands.lock().map_or(None, |mut bands| bands.next());
                let Some((nth, pixels)) = next else { break };
                let first = part.top.saturating_add(nth.saturating_mul(band));
                for (y, pixels) in pixels.chunks_mut(wide.max(1)).enumerate() {
                    row.fill([0.0; 4]);
                    draw(steps, first.saturating_add(y), part, grain, &mut row);
                    let columns = part.left.saturating_mul(4)..part.right.saturating_mul(4);
                    let pixels = pixels.get_mut(columns).unwrap_or_default();
                    for (pixel, colour) in pixels.as_chunks_mut::<4>().0.iter_mut().zip(&row) {
                        *pixel = colour.map(rounded);
                    }
                }
            }
        };
        std::thread::scope(|scope| {
            for _ in 1..cores.min(rows.div_ceil(band)) {
                scope.spawn(work);
            }
            work();
        });
    }
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "between nought and 255"
)]
fn rounded(part: f32) -> u8 {
    (part.clamp(0.0, 1.0) * f32::from(u8::MAX) + 0.5) as u8
}

/// The part of a picture in which two of them are not the same: all that is in the one
/// or the other between what they begin with and what they end with alike.
fn difference(before: &[(What, Part)], now: &[(What, Part)]) -> Option<Part> {
    let same = before.iter().zip(now).take_while(|(a, b)| a == b).count();
    let (before, now) = (before.get(same..)?, now.get(same..)?);
    let last = before.iter().rev().zip(now.iter().rev());
    let same = last.take_while(|(a, b)| a == b).count();
    let changed = |all: &[(What, Part)]| {
        let many = all.len().saturating_sub(same);
        let parts = all.iter().take(many).map(|(_, part)| *part);
        parts.reduce(Part::with)
    };
    match (changed(before), changed(now)) {
        (Some(a), Some(b)) => Some(a.with(b)),
        (a, b) => a.or(b),
    }
}
