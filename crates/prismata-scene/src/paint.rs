//! What content is filled and stroked with.
//!
//! Colours here are content colours, already resolved: the renderer turns a
//! recipe's token references into colours itself, so a surface node carries
//! its recipe by reference and never a colour.

use crate::surface::LookId;
use alloc::vec::Vec;

use crate::geometry::{Point, finite, length};

/// An sRGB colour with straight (not premultiplied) alpha, each channel in
/// `0..=1`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color {
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

fn unit(value: f32) -> f32 {
    finite(value).clamp(0.0, 1.0)
}

impl Color {
    /// The colour `(r, g, b, a)`, each clamped to `0..=1`.
    #[must_use]
    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: unit(r),
            g: unit(g),
            b: unit(b),
            a: unit(a),
        }
    }
    /// The channels `[r, g, b, a]`.
    #[must_use]
    pub fn channels(self) -> [f32; 4] {
        [self.r, self.g, self.b, self.a]
    }
}

/// One stop of a gradient.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    offset: f32,
    color: Color,
}

impl Stop {
    /// `color` at `offset` along the gradient, clamped to `0..=1`.
    #[must_use]
    pub fn new(offset: f32, color: Color) -> Self {
        Self {
            offset: unit(offset),
            color,
        }
    }
    /// Where it sits along the gradient.
    #[must_use]
    pub fn offset(self) -> f32 {
        self.offset
    }
    /// Its colour.
    #[must_use]
    pub fn color(self) -> Color {
        self.color
    }
}

/// A fill.
#[derive(Debug, Clone, PartialEq)]
pub enum Paint {
    /// The colour of text, in this theme. The renderer reads it, as it does a
    /// surface's.
    Text(LookId),
    /// One colour.
    Solid(Color),
    /// A linear gradient.
    Linear(LinearGradient),
}

/// A linear gradient from `start` to `end`.
#[derive(Debug, Clone, PartialEq)]
pub struct LinearGradient {
    start: Point,
    end: Point,
    stops: Vec<Stop>,
}

impl LinearGradient {
    /// A gradient through `stops`. As CSS fixes a stop placed before the one
    /// ahead of it, each offset is raised to at least the one before.
    #[must_use]
    pub fn new(start: Point, end: Point, stops: Vec<Stop>) -> Self {
        let mut floor = 0.0f32;
        let stops = stops
            .into_iter()
            .map(|s| {
                floor = floor.max(s.offset);
                Stop::new(floor, s.color)
            })
            .collect();
        Self { start, end, stops }
    }
    /// Where it starts.
    #[must_use]
    pub fn start(&self) -> Point {
        self.start
    }
    /// Where it ends.
    #[must_use]
    pub fn end(&self) -> Point {
        self.end
    }
    /// Its stops, in order.
    #[must_use]
    pub fn stops(&self) -> &[Stop] {
        &self.stops
    }
}

/// An outline drawn along a shape's edge.
#[derive(Debug, Clone, PartialEq)]
pub struct Stroke {
    width: f32,
    paint: Paint,
}

impl Stroke {
    /// A line `width` wide, painted with `paint`.
    #[must_use]
    pub fn new(width: f32, paint: Paint) -> Self {
        Self {
            width: length(width),
            paint,
        }
    }
    /// Its width.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.width
    }
    /// What it is painted with.
    #[must_use]
    pub fn paint(&self) -> &Paint {
        &self.paint
    }
}
