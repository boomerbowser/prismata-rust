//! Geometry in logical pixels, with floating point fenced at construction
//! (design 09 §2): a value that is not finite becomes 0, and a length that
//! cannot be negative is at least 0. A scene therefore holds no NaN, compares
//! equal to itself, and prints and parses back to the same bits.

/// A value that is finite, or 0.
pub(crate) fn finite(value: f32) -> f32 {
    if value.is_finite() { value } else { 0.0 }
}

/// A length: finite and not negative.
pub(crate) fn length(value: f32) -> f32 {
    finite(value).max(0.0)
}

/// A point.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    x: f32,
    y: f32,
}

impl Point {
    /// The point `(x, y)`.
    #[must_use]
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            x: finite(x),
            y: finite(y),
        }
    }
    /// Its horizontal coordinate.
    #[must_use]
    pub fn x(self) -> f32 {
        self.x
    }
    /// Its vertical coordinate.
    #[must_use]
    pub fn y(self) -> f32 {
        self.y
    }
}

/// An axis-aligned rectangle.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    x: f32,
    y: f32,
    width: f32,
    height: f32,
}

impl Rect {
    /// The rectangle at `(x, y)`, `width` by `height`.
    #[must_use]
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x: finite(x),
            y: finite(y),
            width: length(width),
            height: length(height),
        }
    }
    /// Its left edge.
    #[must_use]
    pub fn x(self) -> f32 {
        self.x
    }
    /// Its top edge.
    #[must_use]
    pub fn y(self) -> f32 {
        self.y
    }
    /// Its width.
    #[must_use]
    pub fn width(self) -> f32 {
        self.width
    }
    /// Its height.
    #[must_use]
    pub fn height(self) -> f32 {
        self.height
    }
    /// Its right edge.
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }
    /// Its bottom edge.
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }
    /// Whether it covers no area.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.width <= 0.0 || self.height <= 0.0
    }
    /// Whether `point` is inside: the left and top edges are, the right and
    /// bottom are not, so two rectangles that meet share no point.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        point.x >= self.x && point.x < self.right() && point.y >= self.y && point.y < self.bottom()
    }
    /// Whether the two share any area. Rectangles that only touch do not.
    #[must_use]
    pub fn overlaps(self, other: Rect) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }
    /// The area both cover, or `None`.
    #[must_use]
    pub fn intersection(self, other: Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        (right > x && bottom > y).then(|| Rect::new(x, y, right - x, bottom - y))
    }
    /// The rectangle grown by `by` on every side (shrunk, if negative).
    #[must_use]
    pub fn inflate(self, by: f32) -> Rect {
        let by = finite(by);
        Rect::new(
            self.x - by,
            self.y - by,
            self.width + 2.0 * by,
            self.height + 2.0 * by,
        )
    }
}

/// A rectangle with rounded corners, as CSS's `border-radius` draws one.
///
/// The radii are kept as given (top-left, top-right, bottom-right,
/// bottom-left), as CSS keeps a computed `999px`; [`RoundedRect::used_radii`]
/// scales them down where adjacent corners would overlap (CSS Backgrounds 3
/// §5.5), which is how a `999px` radius becomes a pill.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RoundedRect {
    rect: Rect,
    radii: [f32; 4],
}

impl RoundedRect {
    /// `rect` with `radii` at its top-left, top-right, bottom-right and
    /// bottom-left corners.
    #[must_use]
    pub fn new(rect: Rect, radii: [f32; 4]) -> Self {
        Self {
            rect,
            radii: radii.map(length),
        }
    }
    /// `rect` with every corner at `radius`.
    #[must_use]
    pub fn uniform(rect: Rect, radius: f32) -> Self {
        Self::new(rect, [radius; 4])
    }
    /// The rectangle it rounds.
    #[must_use]
    pub fn rect(self) -> Rect {
        self.rect
    }
    /// The radii as given.
    #[must_use]
    pub fn radii(self) -> [f32; 4] {
        self.radii
    }
    /// The radii as drawn: every one scaled by the same factor, the largest
    /// that keeps each side's two radii within its length.
    #[must_use]
    pub fn used_radii(self) -> [f32; 4] {
        let [tl, tr, br, bl] = self.radii;
        let (w, h) = (self.rect.width, self.rect.height);
        let factor = [(w, tl + tr), (h, tr + br), (w, br + bl), (h, bl + tl)]
            .into_iter()
            .filter(|&(_, sum)| sum > 0.0)
            .map(|(side, sum)| side / sum)
            .fold(1.0f32, f32::min);
        self.radii.map(|r| r * factor)
    }
    /// Whether `point` is inside the rounded shape.
    #[must_use]
    pub fn contains(self, point: Point) -> bool {
        if !self.rect.contains(point) {
            return false;
        }
        let [tl, tr, br, bl] = self.used_radii();
        let r = self.rect;
        // Each corner: its radius and the centre of its arc.
        let corners = [
            (
                tl,
                r.x + tl,
                r.y + tl,
                point.x < r.x + tl && point.y < r.y + tl,
            ),
            (
                tr,
                r.right() - tr,
                r.y + tr,
                point.x > r.right() - tr && point.y < r.y + tr,
            ),
            (
                br,
                r.right() - br,
                r.bottom() - br,
                point.x > r.right() - br && point.y > r.bottom() - br,
            ),
            (
                bl,
                r.x + bl,
                r.bottom() - bl,
                point.x < r.x + bl && point.y > r.bottom() - bl,
            ),
        ];
        corners.into_iter().all(|(radius, cx, cy, in_corner)| {
            !in_corner || {
                let (dx, dy) = (point.x - cx, point.y - cy);
                dx * dx + dy * dy <= radius * radius
            }
        })
    }
}

/// A 2D affine transform, `[a, b, c, d, e, f]`, mapping `(x, y)` to
/// `(a·x + c·y + e, b·x + d·y + f)` as CSS's `matrix()` does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Affine([f32; 6]);

impl Default for Affine {
    fn default() -> Self {
        Self::IDENTITY
    }
}

#[allow(
    clippy::many_single_char_names,
    reason = "the matrix's coefficients go by CSS's names for them, a to f"
)]
impl Affine {
    /// The transform that changes nothing.
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    /// The transform `[a, b, c, d, e, f]`.
    #[must_use]
    pub fn new(coefficients: [f32; 6]) -> Self {
        Self(coefficients.map(finite))
    }
    /// A move by `(x, y)`.
    #[must_use]
    pub fn translate(x: f32, y: f32) -> Self {
        Self::new([1.0, 0.0, 0.0, 1.0, x, y])
    }
    /// A scale by `(x, y)` about the origin.
    #[must_use]
    pub fn scale(x: f32, y: f32) -> Self {
        Self::new([x, 0.0, 0.0, y, 0.0, 0.0])
    }
    /// Its coefficients.
    #[must_use]
    pub fn coefficients(self) -> [f32; 6] {
        self.0
    }
    /// This transform applied after `inner`: a point goes through `inner`
    /// first.
    #[must_use]
    pub fn then_after(self, inner: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [a2, b2, c2, d2, e2, f2] = inner.0;
        Affine::new([
            a * a2 + c * b2,
            b * a2 + d * b2,
            a * c2 + c * d2,
            b * c2 + d * d2,
            a * e2 + c * f2 + e,
            b * e2 + d * f2 + f,
        ])
    }
    /// Where `point` goes.
    #[must_use]
    pub fn apply(self, point: Point) -> Point {
        let [a, b, c, d, e, f] = self.0;
        Point::new(a * point.x + c * point.y + e, b * point.x + d * point.y + f)
    }
    /// The transform that undoes this one, or `None` when it flattens the
    /// plane (a zero scale) and nothing can be undone.
    #[must_use]
    pub fn inverse(self) -> Option<Affine> {
        let [a, b, c, d, e, f] = self.0;
        let det = a * d - b * c;
        if det == 0.0 || !det.is_finite() {
            return None;
        }
        let (ia, ib, ic, id) = (d / det, -b / det, -c / det, a / det);
        Some(Affine::new([
            ia,
            ib,
            ic,
            id,
            -(ia * e + ic * f),
            -(ib * e + id * f),
        ]))
    }
    /// The smallest axis-aligned rectangle holding `rect` once transformed.
    #[must_use]
    pub fn map_rect(self, rect: Rect) -> Rect {
        let corners = [
            self.apply(Point::new(rect.x, rect.y)),
            self.apply(Point::new(rect.right(), rect.y)),
            self.apply(Point::new(rect.right(), rect.bottom())),
            self.apply(Point::new(rect.x, rect.bottom())),
        ];
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in corners {
            x0 = x0.min(p.x);
            y0 = y0.min(p.y);
            x1 = x1.max(p.x);
            y1 = y1.max(p.y);
        }
        Rect::new(x0, y0, x1 - x0, y1 - y0)
    }
}
