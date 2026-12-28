//! The nodes of a scene. Each is built through a constructor that fences its
//! values, and a surface's constructor enforces "Resin never contains Resin",
//! so no scene that breaks it can be made, parsed or received.

use alloc::string::String;
use alloc::vec::Vec;

use prismata_core::fidelity::Tier;
use prismata_core::preferences::Overlay;

use crate::geometry::{Affine, Point, Rect, RoundedRect, finite, length};
use crate::paint::{Paint, Stroke};
use crate::surface::{Form, LookId, RecipeRef, Resolution};

/// A font, as the text system numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FontId(pub u32);

/// An image the renderer holds, by the host's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ImageId(pub u64);

/// A texture produced outside the renderer, such as a video frame
/// (design 04 §4.6), by the host's number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

/// A hit region's number, chosen by whoever built the scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct HitId(pub u64);

/// Why a scene cannot be built as asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SceneError {
    /// A Resin plane would open inside the stratum another Resin plane
    /// opened. Resin never contains Resin (CONTRACT §2, design 02 §3): draw
    /// the inner one in [`Form::Nested`].
    ResinInResin {
        /// The record of the plane that opened the stratum.
        outer: &'static str,
        /// The record of the plane inside it.
        inner: &'static str,
    },
    /// A surface asked to open a stratum, but its recipe samples nothing.
    NothingToSample {
        /// The record.
        id: &'static str,
    },
}

impl core::fmt::Display for SceneError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::ResinInResin { outer, inner } => write!(
                f,
                "Resin never contains Resin: `{inner}` would open inside the stratum `{outer}` opened; draw it nested"
            ),
            Self::NothingToSample { id } => {
                write!(f, "`{id}` samples nothing, so it cannot open a stratum")
            }
        }
    }
}

/// One element of a path.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathEl {
    /// Start a new subpath at the point.
    MoveTo(Point),
    /// A straight line to the point.
    LineTo(Point),
    /// A quadratic curve through a control point to the second.
    QuadTo(Point, Point),
    /// A cubic curve through two control points to the third.
    CubicTo(Point, Point, Point),
    /// Close the subpath.
    Close,
}

/// The outline of a shape.
#[derive(Debug, Clone, PartialEq)]
pub enum Outline {
    /// A rounded rectangle.
    Rect(RoundedRect),
    /// A path, such as an icon's.
    Path(Vec<PathEl>),
}

impl Outline {
    /// Core's path data: the commands M, L, C and Z with a space between any two words,
    /// each coordinate `by` times as large and then moved to `at`. Nothing if it is
    /// anything else.
    #[must_use]
    pub fn read(data: &str, by: f32, at: Point) -> Option<Self> {
        let mut words = data.split_ascii_whitespace();
        let mut path = Vec::new();
        while let Some(command) = words.next() {
            let mut point = || {
                let mut along = |from: f32| {
                    let read = words.next()?.parse::<f32>().ok()?;
                    read.is_finite().then_some(from + read * by)
                };
                Some(Point::new(along(at.x())?, along(at.y())?))
            };
            path.push(match command {
                "M" => PathEl::MoveTo(point()?),
                "L" => PathEl::LineTo(point()?),
                "C" => PathEl::CubicTo(point()?, point()?, point()?),
                "Z" => PathEl::Close,
                _ => return None,
            });
        }
        // Everything after the first point is drawn from the one before it.
        let begins = matches!(path.first(), None | Some(PathEl::MoveTo(_)));
        begins.then_some(Self::Path(path))
    }

    /// The smallest rectangle holding it (for a path, holding its points and
    /// control points, which hold its curves).
    #[must_use]
    pub fn bounds(&self) -> Rect {
        match self {
            Self::Rect(r) => r.rect(),
            Self::Path(els) => {
                let mut points = els.iter().flat_map(|el| {
                    let (a, b, c) = match *el {
                        PathEl::MoveTo(p) | PathEl::LineTo(p) => (Some(p), None, None),
                        PathEl::QuadTo(p, q) => (Some(p), Some(q), None),
                        PathEl::CubicTo(p, q, r) => (Some(p), Some(q), Some(r)),
                        PathEl::Close => (None, None, None),
                    };
                    [a, b, c].into_iter().flatten()
                });
                let Some(first) = points.next() else {
                    return Rect::default();
                };
                let (mut x0, mut y0, mut x1, mut y1) = (first.x(), first.y(), first.x(), first.y());
                for p in points {
                    x0 = x0.min(p.x());
                    y0 = y0.min(p.y());
                    x1 = x1.max(p.x());
                    y1 = y1.max(p.y());
                }
                Rect::new(x0, y0, x1 - x0, y1 - y0)
            }
        }
    }
}

/// A filled and stroked outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Shape {
    outline: Outline,
    fill: Option<Paint>,
    stroke: Option<Stroke>,
}

impl Shape {
    /// `outline`, filled with `fill` and stroked with `stroke`, either of
    /// which may be absent.
    #[must_use]
    pub fn new(outline: Outline, fill: Option<Paint>, stroke: Option<Stroke>) -> Self {
        Self {
            outline,
            fill,
            stroke,
        }
    }
    /// Its outline.
    #[must_use]
    pub fn outline(&self) -> &Outline {
        &self.outline
    }
    /// Its fill.
    #[must_use]
    pub fn fill(&self) -> Option<&Paint> {
        self.fill.as_ref()
    }
    /// Its stroke.
    #[must_use]
    pub fn stroke(&self) -> Option<&Stroke> {
        self.stroke.as_ref()
    }
}

/// A shaped glyph: its number in the font and where it sits, relative to the
/// run's origin.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Glyph {
    id: u32,
    offset: Point,
}

impl Glyph {
    /// Glyph `id` at `offset` from the run's origin.
    #[must_use]
    pub fn new(id: u32, offset: Point) -> Self {
        Self { id, offset }
    }
    /// Its number in the font.
    #[must_use]
    pub fn id(self) -> u32 {
        self.id
    }
    /// Where it sits relative to the run's origin.
    #[must_use]
    pub fn offset(self) -> Point {
        self.offset
    }
}

/// A run of shaped text in one font and paint. Shaping is the text system's
/// (`prismata-text`); the scene keeps its result, the text it came from (for
/// snapshots and for people reading a dump) and the box it occupies.
#[derive(Debug, Clone, PartialEq)]
pub struct TextRun {
    font: FontId,
    size: f32,
    origin: Point,
    bounds: Rect,
    paint: Paint,
    glyphs: Vec<Glyph>,
    text: String,
    embolden: bool,
    skew: Option<f32>,
}

impl TextRun {
    /// `glyphs` of `font` at `size`, drawn from `origin` with `paint`,
    /// occupying `bounds`, shaped from `text`.
    #[must_use]
    pub fn new(
        font: FontId,
        size: f32,
        origin: Point,
        bounds: Rect,
        paint: Paint,
        glyphs: Vec<Glyph>,
        text: String,
    ) -> Self {
        Self {
            font,
            size: length(size),
            origin,
            bounds,
            paint,
            glyphs,
            text,
            embolden: false,
            skew: None,
        }
    }
    /// Its font has no weight this heavy, or no slant: its strokes are to be
    /// thickened, or to lean by so many degrees.
    #[must_use]
    pub fn made(mut self, embolden: bool, skew: Option<f32>) -> Self {
        self.embolden = embolden;
        self.skew = skew.map(finite);
        self
    }
    /// Whether its strokes are to be thickened.
    #[must_use]
    pub fn embolden(&self) -> bool {
        self.embolden
    }
    /// How far it is to lean, in degrees.
    #[must_use]
    pub fn skew(&self) -> Option<f32> {
        self.skew
    }
    /// Its font.
    #[must_use]
    pub fn font(&self) -> FontId {
        self.font
    }
    /// Its size in logical pixels.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.size
    }
    /// The point glyph offsets are measured from.
    #[must_use]
    pub fn origin(&self) -> Point {
        self.origin
    }
    /// The box it occupies.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.bounds
    }
    /// What it is painted with.
    #[must_use]
    pub fn paint(&self) -> &Paint {
        &self.paint
    }
    /// Its glyphs, in order.
    #[must_use]
    pub fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }
    /// The text it was shaped from.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// How an image is sampled when scaled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampling {
    /// Smoothly.
    Linear,
    /// Pixel by pixel, for pixel art and exact previews.
    Nearest,
}

/// An image drawn into a rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Image {
    id: ImageId,
    dest: Rect,
    sampling: Sampling,
    opacity: f32,
}

impl Image {
    /// `image` drawn into `dest` at `opacity` (clamped to `0..=1`).
    #[must_use]
    pub fn new(image: ImageId, dest: Rect, sampling: Sampling, opacity: f32) -> Self {
        Self {
            id: image,
            dest,
            sampling,
            opacity: finite(opacity).clamp(0.0, 1.0),
        }
    }
    /// Which image.
    #[must_use]
    pub fn image(self) -> ImageId {
        self.id
    }
    /// Where it is drawn.
    #[must_use]
    pub fn dest(self) -> Rect {
        self.dest
    }
    /// How it is sampled.
    #[must_use]
    pub fn sampling(self) -> Sampling {
        self.sampling
    }
    /// Its opacity.
    #[must_use]
    pub fn opacity(self) -> f32 {
        self.opacity
    }
}

/// A texture produced outside the renderer (a video frame, a camera
/// preview), drawn into a rectangle. A surface above it diffuses it like any
/// other content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct External {
    texture: TextureId,
    dest: Rect,
}

impl External {
    /// `texture` drawn into `dest`.
    #[must_use]
    pub fn new(texture: TextureId, dest: Rect) -> Self {
        Self { texture, dest }
    }
    /// Which texture.
    #[must_use]
    pub fn texture(self) -> TextureId {
        self.texture
    }
    /// Where it is drawn.
    #[must_use]
    pub fn dest(self) -> Rect {
        self.dest
    }
}

/// An area that answers a hit test with its number. It paints nothing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitRegion {
    id: HitId,
    shape: RoundedRect,
}

impl HitRegion {
    /// The region `shape`, answering with `id`.
    #[must_use]
    pub fn new(id: HitId, shape: RoundedRect) -> Self {
        Self { id, shape }
    }
    /// Its number.
    #[must_use]
    pub fn id(self) -> HitId {
        self.id
    }
    /// Its shape.
    #[must_use]
    pub fn shape(self) -> RoundedRect {
        self.shape
    }
}

/// Children drawn under a transform, a clip and an opacity.
#[derive(Debug, Clone, PartialEq)]
pub struct Group {
    transform: Affine,
    clip: Option<RoundedRect>,
    opacity: f32,
    children: Vec<Node>,
}

impl Group {
    /// `children`, under `transform`, clipped to `clip` (in the group's own
    /// coordinates) and drawn at `opacity` (clamped to `0..=1`).
    #[must_use]
    pub fn new(
        transform: Affine,
        clip: Option<RoundedRect>,
        opacity: f32,
        children: Vec<Node>,
    ) -> Self {
        Self {
            transform,
            clip,
            opacity: finite(opacity).clamp(0.0, 1.0),
            children,
        }
    }
    /// Its transform.
    #[must_use]
    pub fn transform(&self) -> Affine {
        self.transform
    }
    /// Its clip.
    #[must_use]
    pub fn clip(&self) -> Option<RoundedRect> {
        self.clip
    }
    /// Its opacity.
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.opacity
    }
    /// Its children, in paint order.
    #[must_use]
    pub fn children(&self) -> &[Node] {
        &self.children
    }
}

/// A material surface: a recipe by reference, its form, the branch of it in
/// force, its shape, and the content drawn on it.
#[derive(Debug, Clone, PartialEq)]
pub struct Surface {
    recipe: RecipeRef,
    form: Form,
    resolution: Resolution,
    shape: RoundedRect,
    look: LookId,
    children: Vec<Node>,
}

impl Surface {
    /// A surface wearing `recipe` in `form`, resolved as `resolution`, over
    /// `shape`, with `children` drawn on it.
    ///
    /// # Errors
    ///
    /// [`SceneError::NothingToSample`] when `form` is [`Form::Opening`] and
    /// the recipe names no backdrop blur; [`SceneError::ResinInResin`] when
    /// this surface is a Resin plane that opens a stratum and a Resin plane
    /// would open inside that stratum: within its children, through groups
    /// and nested surfaces, short of any surface that opens a stratum of its
    /// own. The verdict depends on the tree, never on the resolution, so a
    /// scene valid under one fallback is valid under all of them. This is
    /// the tree's sense of a stratum; the strata the renderer composites
    /// come from [`Scene::strata`](crate::Scene::strata) (see
    /// [`Form::Opening`]).
    pub fn new(
        recipe: RecipeRef,
        form: Form,
        resolution: Resolution,
        shape: RoundedRect,
        children: Vec<Node>,
    ) -> Result<Self, SceneError> {
        if form == Form::Opening && !recipe.diffuses() {
            return Err(SceneError::NothingToSample { id: recipe.id() });
        }
        if form == Form::Opening
            && recipe.is_resin_plane()
            && let Some(inner) = resin_opening_within(&children)
        {
            return Err(SceneError::ResinInResin {
                outer: recipe.id(),
                inner: inner.id(),
            });
        }
        Ok(Self {
            recipe,
            form,
            resolution,
            shape,
            look: LookId::default(),
            children,
        })
    }
    /// The same in another theme than the window's.
    #[must_use]
    pub fn in_look(mut self, look: LookId) -> Self {
        self.look = look;
        self
    }
    /// The theme it is drawn with.
    #[must_use]
    pub fn look(&self) -> LookId {
        self.look
    }
    /// Its recipe.
    #[must_use]
    pub fn recipe(&self) -> RecipeRef {
        self.recipe
    }
    /// Its form.
    #[must_use]
    pub fn form(&self) -> Form {
        self.form
    }
    /// The branch in force.
    #[must_use]
    pub fn resolution(&self) -> Resolution {
        self.resolution
    }
    /// Its shape.
    #[must_use]
    pub fn shape(&self) -> RoundedRect {
        self.shape
    }
    /// What is drawn on it, in paint order.
    #[must_use]
    pub fn children(&self) -> &[Node] {
        &self.children
    }
    /// Whether it samples what is beneath it under the branch in force.
    #[must_use]
    pub fn samples(&self) -> bool {
        self.resolution.samples(&self.recipe, self.form)
    }
}

/// The recipe of a Resin plane that opens a stratum among `nodes`, looking
/// through groups and nested surfaces but not into a surface that opens a
/// stratum (whose own construction checked what is inside it).
fn resin_opening_within(nodes: &[Node]) -> Option<RecipeRef> {
    nodes.iter().find_map(|node| match node {
        Node::Surface(s) if s.form == Form::Opening => {
            s.recipe.is_resin_plane().then_some(s.recipe)
        }
        Node::Surface(s) => resin_opening_within(&s.children),
        Node::Group(g) => resin_opening_within(&g.children),
        _ => None,
    })
}

/// The overlay that a dialog arrives over.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cover {
    overlay: Overlay,
    look: LookId,
    resolution: Resolution,
    dest: Rect,
}

impl Cover {
    /// `overlay` over `dest`, in the theme `look`, resolved as `resolution`.
    #[must_use]
    pub fn new(overlay: Overlay, look: LookId, resolution: Resolution, dest: Rect) -> Self {
        Self {
            overlay,
            look,
            resolution,
            dest,
        }
    }
    /// Which one it is.
    #[must_use]
    pub fn overlay(self) -> Overlay {
        self.overlay
    }
    /// The theme it is drawn with.
    #[must_use]
    pub fn look(self) -> LookId {
        self.look
    }
    /// The branch in force.
    #[must_use]
    pub fn resolution(self) -> Resolution {
        self.resolution
    }
    /// What it covers.
    #[must_use]
    pub fn dest(self) -> Rect {
        self.dest
    }
    /// Whether it samples what is beneath it: Glimmer and Reverie do, where no branch
    /// gives them their accessible paint.
    #[must_use]
    pub fn samples(self) -> bool {
        matches!(self.overlay, Overlay::Glimmer | Overlay::Reverie)
            && self.resolution.fallback().is_none()
            && self.resolution.fidelity() != Tier::Lite
    }
}

/// One node of a scene.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// Children under a transform, clip and opacity.
    Group(Group),
    /// A material surface and what is drawn on it.
    Surface(Surface),
    /// An overlay.
    Cover(Cover),
    /// A filled or stroked outline.
    Shape(Shape),
    /// A run of shaped text.
    Text(TextRun),
    /// An image.
    Image(Image),
    /// A texture from outside the renderer.
    External(External),
    /// A hit region.
    Hit(HitRegion),
}

impl Node {
    /// The area it paints in its own coordinates, not counting children:
    /// `None` for a group or a hit region, which paint nothing themselves.
    #[must_use]
    pub fn painted_bounds(&self) -> Option<Rect> {
        match self {
            Self::Group(_) | Self::Hit(_) => None,
            Self::Surface(s) => Some(s.shape.rect()),
            Self::Cover(c) => Some(c.dest),
            Self::Shape(s) => Some(
                s.outline
                    .bounds()
                    .inflate(s.stroke.as_ref().map_or(0.0, |k| k.width() / 2.0)),
            ),
            Self::Text(t) => Some(t.bounds),
            Self::Image(i) => Some(i.dest),
            Self::External(e) => Some(e.dest),
        }
    }
}

impl From<Group> for Node {
    fn from(value: Group) -> Self {
        Self::Group(value)
    }
}
impl From<Surface> for Node {
    fn from(value: Surface) -> Self {
        Self::Surface(value)
    }
}
impl From<Cover> for Node {
    fn from(value: Cover) -> Self {
        Self::Cover(value)
    }
}
impl From<Shape> for Node {
    fn from(value: Shape) -> Self {
        Self::Shape(value)
    }
}
impl From<TextRun> for Node {
    fn from(value: TextRun) -> Self {
        Self::Text(value)
    }
}
impl From<Image> for Node {
    fn from(value: Image) -> Self {
        Self::Image(value)
    }
}
impl From<External> for Node {
    fn from(value: External) -> Self {
        Self::External(value)
    }
}
impl From<HitRegion> for Node {
    fn from(value: HitRegion) -> Self {
        Self::Hit(value)
    }
}
