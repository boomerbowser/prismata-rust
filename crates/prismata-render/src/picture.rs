//! From a scene to what the compositor paints.

use std::sync::Arc;

use prismata_core::fidelity::Tier;
use prismata_core::surfaces::Fallback;
use prismata_scene::Scene;
use prismata_scene::geometry::{Affine, RoundedRect};
use prismata_scene::node::{Cover, FontId, Node, Outline, PathEl, Shape, Surface, TextRun};
use prismata_scene::paint::Paint as ScenePaint;
use prismata_scene::surface::{Form, LookId, Material, Resolution};
use prismata_text::{Face, FaceId, Run};

use crate::content::{Content, Icon, Mark};
use crate::look::Look;
use crate::plate::{Clip, Fill, Ink, Paint, Plate, Rect};

/// What a scene is painted with.
#[derive(Debug, Clone, Default)]
pub struct Drawing {
    /// From the lowest up.
    pub paints: Vec<Paint>,
    /// How many things of the scene there is no way to draw yet: pictures, textures from
    /// outside, surfaces that core has more to than a material, and shapes with a
    /// gradient or an outline.
    pub left_out: usize,
}

/// Where the nodes of a group are, and what cuts them off.
#[derive(Debug, Clone, Copy)]
struct Spot {
    /// How far to the right and down, in points, after they are scaled.
    x: f32,
    y: f32,
    by: f32,
    clip: Option<Clip>,
    /// It is on Frost or on Haze that `lite` painted the ground under already.
    frozen: bool,
}

struct Drawer<'a> {
    /// It can blur what is behind glass.
    blurs: bool,
    looks: &'a [Look],
    face: &'a dyn Fn(FontId) -> Option<Face>,
    /// How many pixels there are to a point.
    scale: f32,
    left_out: usize,
    /// The Plastic that was met last, and whose it is.
    ground: Option<(LookId, Rect)>,
}

/// Paints, with the words that were met last held back, so that more can join them.
#[derive(Debug, Default)]
struct Pile {
    paints: Vec<Paint>,
    held: Content,
    /// What each mark of those covers.
    covers: Vec<Rect>,
}

impl Pile {
    /// Every layer of words is a picture of its own to the graphics. So words wait while
    /// what comes next does not touch them, and a page of cards has one layer and not one
    /// to a card.
    fn plate(&mut self, plate: Plate, scale: f32) {
        let paint = Paint::Plate(plate);
        let bounds = paint.bounds(scale);
        let touches = |cover: &Rect| {
            let both = cover.within(bounds);
            both.width > 0.0 && both.height > 0.0
        };
        if self.covers.iter().any(touches) {
            self.let_go();
        }
        self.paints.push(paint);
    }

    fn mark(&mut self, mark: Mark, clip: Option<Clip>, scale: f32) {
        if self.held.clip != clip {
            self.let_go();
            self.held.clip = clip;
        }
        self.covers.extend(mark.bounds(scale));
        self.held.marks.push(mark);
    }

    fn let_go(&mut self) {
        self.covers.clear();
        let held = std::mem::take(&mut self.held);
        if !held.marks.is_empty() {
            self.paints.push(held.into());
        }
    }

    fn done(mut self) -> Vec<Paint> {
        self.let_go();
        self.paints
    }
}

/// What `scene` is painted with, on a screen of `scale` pixels to the point. `looks` are
/// those of the themes that go with it, in their order, and `face` finds the face of its
/// words.
#[must_use]
pub fn draw(
    scene: &Scene,
    looks: &[Look],
    face: &dyn Fn(FontId) -> Option<Face>,
    scale: f32,
) -> Drawing {
    drawn(scene, looks, face, scale, true)
}

/// The same for whoever cannot blur, as without a graphics processor: glass is in core's
/// own branch for that, unless a person's settings pick another.
#[must_use]
pub fn draw_plain(
    scene: &Scene,
    looks: &[Look],
    face: &dyn Fn(FontId) -> Option<Face>,
    scale: f32,
) -> Drawing {
    drawn(scene, looks, face, scale, false)
}

fn drawn(
    scene: &Scene,
    looks: &[Look],
    face: &dyn Fn(FontId) -> Option<Face>,
    scale: f32,
    blurs: bool,
) -> Drawing {
    let mut drawer = Drawer {
        blurs,
        looks,
        face,
        scale,
        left_out: 0,
        ground: None,
    };
    let mut pile = Pile::default();
    let spot = Spot {
        x: 0.0,
        y: 0.0,
        by: 1.0,
        clip: None,
        frozen: false,
    };
    drawer.nodes(scene.nodes(), spot, &mut pile);
    Drawing {
        paints: pile.done(),
        left_out: drawer.left_out,
    }
}

impl Spot {
    fn rect(self, rect: prismata_scene::geometry::Rect) -> Rect {
        Rect::new(
            self.x + rect.x() * self.by,
            self.y + rect.y() * self.by,
            rect.width() * self.by,
            rect.height() * self.by,
        )
    }

    /// A plate has one radius: that of the first corner.
    fn round(self, shape: RoundedRect) -> (Rect, f32) {
        let [radius, ..] = shape.used_radii();
        (self.rect(shape.rect()), radius * self.by)
    }

    /// In a group with this transform and clip. Nothing where it is turned or leans,
    /// or is not as wide for its height: no plate can be.
    fn within(self, transform: Affine, clip: Option<RoundedRect>) -> Option<Self> {
        let [by, turned, leaning, down, x, y] = transform.coefficients();
        let even = (by - down).abs() <= f32::EPSILON && by > 0.0;
        let straight = turned == 0.0 && leaning == 0.0;
        let mut inner = Self {
            x: self.x + x * self.by,
            y: self.y + y * self.by,
            by: self.by * by,
            ..self
        };
        if let Some(shape) = clip {
            let (rect, radius) = inner.round(shape);
            // Of two clips, the corners are round where one is wholly in the other.
            inner.clip = Some(match self.clip {
                Some(outer) => {
                    let both = rect.within(outer.rect);
                    let radius = match both {
                        _ if both == rect => radius,
                        _ if both == outer.rect => outer.radius,
                        _ => 0.0,
                    };
                    Clip { rect: both, radius }
                }
                None => Clip { rect, radius },
            });
        }
        (even && straight).then_some(inner)
    }
}

impl Drawer<'_> {
    fn how(&self, asked: Resolution) -> Resolution {
        if self.blurs || asked.fallback().is_some() {
            return asked;
        }
        let none = Some(Fallback::NoBackdropFilter);
        Resolution::new(none, asked.fidelity(), asked.atmosphere())
    }

    fn look(&self, id: LookId) -> Option<&Look> {
        let at = usize::try_from(id.0).ok()?;
        self.looks.get(at).or_else(|| self.looks.first())
    }

    fn ink(&self, paint: &ScenePaint) -> Option<Ink> {
        match paint {
            ScenePaint::Text(look) => self.look(*look).map(Look::text),
            ScenePaint::Solid(colour) => Some(colour.channels()),
            ScenePaint::Linear(_) => None,
        }
    }

    fn nodes(&mut self, nodes: &[Node], spot: Spot, pile: &mut Pile) {
        for node in nodes {
            let drawn = match node {
                Node::Group(group) => match spot.within(group.transform(), group.clip()) {
                    Some(_) if group.opacity() <= 0.0 => Some(()),
                    Some(inner) if group.opacity() >= 1.0 => {
                        self.nodes(group.children(), inner, pile);
                        Some(())
                    }
                    Some(inner) => {
                        let mut own = Pile::default();
                        self.nodes(group.children(), inner, &mut own);
                        pile.let_go();
                        pile.paints.push(Paint::Group {
                            opacity: group.opacity(),
                            of: own.done(),
                        });
                        Some(())
                    }
                    None => None,
                },
                Node::Surface(surface) => {
                    let plate = self.surface(surface, spot);
                    let drawn = plate.map(|plate| pile.plate(plate, self.scale));
                    let id = surface.recipe().id();
                    let around = self.ground;
                    if id == Material::Plastic.id() {
                        self.ground = Some((surface.look(), spot.rect(surface.shape().rect())));
                    }
                    let lite = surface.resolution().fidelity() == Tier::Lite;
                    let freezes = [Material::Frost, Material::Haze].map(Material::id);
                    let inside = Spot {
                        frozen: spot.frozen || lite && freezes.contains(&id),
                        ..spot
                    };
                    self.nodes(surface.children(), inside, pile);
                    // One with nothing in it is the ground of what comes after it.
                    if !surface.children().is_empty() {
                        self.ground = around;
                    }
                    drawn
                }
                Node::Cover(cover) => self.cover(*cover, spot).map(|paint| {
                    pile.let_go();
                    pile.paints.push(paint);
                }),
                Node::Shape(shape) => self.shape(shape, spot, pile),
                Node::Text(run) => self.text(run, spot).map(|mark| {
                    pile.mark(mark, spot.clip, self.scale);
                }),
                Node::Image(_) | Node::External(_) => None,
                // It is felt and not seen.
                Node::Hit(_) => Some(()),
            };
            if drawn.is_none() {
                self.left_out = self.left_out.saturating_add(1);
            }
        }
    }

    fn surface(&self, surface: &Surface, spot: Spot) -> Option<Plate> {
        let look = self.look(surface.look())?;
        let shape = spot.round(surface.shape());
        let nested = surface.form() == Form::Nested;
        let resin = surface.recipe().is_made_of("Resin");
        // Resin on Frost, on Haze or on Resin shows what it is on.
        let ground = self.ground.filter(|_| !(resin && (nested || spot.frozen)));
        let ground = ground.and_then(|(id, rect)| Some((self.look(id)?, rect)));
        let mut plate = look.wear(
            surface.recipe(),
            shape,
            self.how(surface.resolution()),
            ground,
        )?;
        if nested {
            plate.glass = None;
        }
        plate.clip = spot.clip;
        Some(plate)
    }

    fn cover(&self, cover: Cover, spot: Spot) -> Option<Paint> {
        let look = self.look(cover.look())?;
        let (mut plate, opacity) = look.cover(
            cover.overlay(),
            spot.rect(cover.dest()),
            self.how(cover.resolution()),
        );
        plate.clip = spot.clip;
        Some(Paint::Group {
            opacity,
            of: vec![plate.into()],
        })
    }

    fn text(&self, run: &TextRun, spot: Spot) -> Option<Mark> {
        let ink = self.ink(run.paint())?;
        let face = (self.face)(run.font())?;
        let (across, down) = (run.origin().x(), run.origin().y());
        let pixels = |from: f32, along: f32| (from + along * spot.by) * self.scale;
        let glyphs = run.glyphs().iter().map(|g| prismata_text::Glyph {
            id: g.id(),
            x: pixels(spot.x, across + g.offset().x()),
            y: pixels(spot.y, down + g.offset().y()),
        });
        let run = Run {
            face: FaceId(run.font().0),
            size: run.size() * spot.by * self.scale,
            embolden: run.embolden(),
            skew: run.skew(),
            glyphs: glyphs.collect(),
            text: 0..run.text().len(),
        };
        Some(Mark::Letters { face, run, ink })
    }

    fn shape(&self, shape: &Shape, spot: Spot, pile: &mut Pile) -> Option<()> {
        match shape.outline() {
            Outline::Rect(outline) => {
                if shape.stroke().is_some() {
                    return None;
                }
                let ink = self.ink(shape.fill()?)?;
                let (rect, radius) = spot.round(*outline);
                let plate = Plate {
                    rect,
                    radius,
                    fills: vec![Fill::Solid(ink)],
                    clip: spot.clip,
                    ..Plate::default()
                };
                pile.plate(plate, self.scale);
            }
            Outline::Path(path) => {
                let at = Rect::new(spot.x, spot.y, spot.by, spot.by);
                let path = || path.iter().map(of_kurbo);
                let mut mark = |icon, line, ink| {
                    let icon = Arc::new(icon);
                    let mark = Mark::Icon {
                        icon,
                        at,
                        line,
                        ink,
                    };
                    pile.mark(mark, spot.clip, self.scale);
                };
                // Both, or neither.
                let fill = match shape.fill() {
                    Some(fill) => Some(self.ink(fill)?),
                    None => None,
                };
                let stroke = match shape.stroke() {
                    Some(line) => Some((line.width() * spot.by, self.ink(line.paint())?)),
                    None => None,
                };
                if let Some(ink) = fill {
                    mark(Icon::filled(path()), 0.0, ink);
                }
                if let Some((line, ink)) = stroke {
                    mark(Icon::drawn(path()), line, ink);
                }
            }
        }
        Some(())
    }
}

fn of_kurbo(part: &PathEl) -> vello_gpu::kurbo::PathEl {
    use vello_gpu::kurbo::{PathEl as To, Point};
    let at = |p: &prismata_scene::geometry::Point| Point::new(p.x().into(), p.y().into());
    match part {
        PathEl::MoveTo(p) => To::MoveTo(at(p)),
        PathEl::LineTo(p) => To::LineTo(at(p)),
        PathEl::QuadTo(p, q) => To::QuadTo(at(p), at(q)),
        PathEl::CubicTo(p, q, r) => To::CurveTo(at(p), at(q), at(r)),
        PathEl::Close => To::ClosePath,
    }
}
