//! The screen as it is to be drawn: a [`Scene`], written from the elements where they
//! stand (design 01 §2.7). Whoever draws it needs nothing else of this crate.

use std::rc::Rc;

use prismata_core::icons::{GRID, Icon, STROKE_WIDTH};
use prismata_scene::Scene;
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{Cover, FontId, Glyph, Group, Node, Outline, Shape, Surface, TextRun};
use prismata_scene::overlay;
use prismata_scene::paint::{Paint, Stroke};
use prismata_scene::surface::{Form, LookId, Material, RecipeRef};
use prismata_text::{Block, Fonts, Room, Run};

use crate::layer::Place;
use crate::layout::{self, Arrange, Frame, HAIR};
use crate::root::Root;
use crate::scroll::{Axis, Scrolling, axis};
use crate::theme::Theme;
use crate::tree::{Element, ElementId, Kind, Tree};
use crate::view::View;

/// A screen, and what of it is kept outside its tree: what has the focus, and what is
/// pulled past its end.
#[derive(Debug, Clone, Copy)]
pub struct Stage<'a> {
    tree: &'a Tree,
    element: Option<ElementId>,
    focus: Option<ElementId>,
    scrolling: &'a Scrolling,
}

/// A window's size, and how many pixels there are to a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Canvas {
    /// How wide it is, in points.
    pub width: f64,
    /// How tall it is, in points.
    pub height: f64,
    /// How many pixels there are to a point.
    pub scale: f64,
}

/// A screen that is written.
#[derive(Debug, Clone)]
pub struct Staged {
    /// What is to be drawn, from the lowest up.
    pub scene: Scene,
    /// The themes that a [`LookId`] of the scene names. The first is the window's.
    pub looks: Vec<Rc<Theme>>,
}

/// What everything on a screen has in common while it is written.
struct Writer<'a> {
    stage: Stage<'a>,
    fonts: &'a Fonts,
    scale: f64,
    looks: Vec<Rc<Theme>>,
}

/// Where an element is met.
#[derive(Debug, Clone, Copy, Default)]
struct Here {
    x: f64,
    y: f64,
    /// It is on Resin, and nothing between the two samples what is beneath it. A Resin
    /// surface here samples nothing either (CONTRACT §2).
    on_resin: bool,
    /// It is what a dialog arrives as.
    dialog: bool,
}

impl<S: 'static, V: View<S>, F: FnMut(&mut S) -> V> Root<S, V, F> {
    /// The screen, for whoever draws it.
    pub fn stage(&self) -> Stage<'_> {
        Stage {
            tree: self.tree(),
            element: self.element(),
            focus: self.focus(),
            scrolling: self.scrolling(),
        }
    }
}

impl Stage<'_> {
    /// Writes the screen as it was last laid out. `fonts` are the ones it was laid out
    /// with, and what draws it asks them for its faces.
    #[must_use]
    pub fn write(&self, fonts: &Fonts, canvas: Canvas) -> Staged {
        let mut writer = Writer {
            stage: *self,
            fonts,
            scale: canvas.scale,
            looks: vec![Rc::clone(self.tree.window_theme())],
        };
        let whole = Frame {
            x: 0.0,
            y: 0.0,
            width: canvas.width,
            height: canvas.height,
        };
        let mut nodes = Vec::new();
        // The window's own ground.
        let ground = RecipeRef::new(Material::Plastic.id());
        nodes.extend(
            ground
                .and_then(|recipe| {
                    let shape = RoundedRect::uniform(rect(whole), 0.0);
                    let how = self.tree.window_theme().resolution();
                    Surface::new(recipe, Form::Nested, how, shape, Vec::new()).ok()
                })
                .map(Node::from),
        );
        if let Some(element) = self.element {
            writer.write(element, Here::default(), &mut nodes);
        }
        for layer in self.tree.layers() {
            let Some(element) = layer.element() else {
                continue;
            };
            let float = layer.float();
            let dialog = float.modal && !matches!(float.place, Place::Beside { .. });
            if dialog {
                nodes.push(writer.cover(element, whole).into());
            }
            let here = Here {
                dialog,
                ..Here::default()
            };
            writer.write(element, here, &mut nodes);
        }
        Staged {
            scene: Scene::new(single(canvas.width), single(canvas.height), nodes),
            looks: writer.looks,
        }
    }
}

impl Writer<'_> {
    /// The overlay under a dialog: the one that its theme has, or another where that
    /// does not go with what the dialog is made of (R-21).
    fn cover(&mut self, element: ElementId, whole: Frame) -> Cover {
        let look = self.look(element);
        let material = self.stage.tree.get(element).and_then(material_of);
        let chosen = self.stage.tree.theme(element).used().overlay;
        let on = material.map_or("", Material::id);
        let overlay = overlay::chosen(chosen, on);
        let how = self.stage.tree.theme(element).resolution();
        Cover::new(overlay, look, how, rect(whole))
    }

    /// The theme of an element, by its place among those that were met.
    fn look(&mut self, element: ElementId) -> LookId {
        let theme = self.stage.tree.theme_of(element);
        let at = self.looks.iter().position(|t| Rc::ptr_eq(t, theme));
        let at = at.unwrap_or_else(|| {
            self.looks.push(Rc::clone(theme));
            self.looks.len().saturating_sub(1)
        });
        LookId(u32::try_from(at).unwrap_or(0))
    }

    fn write(&mut self, id: ElementId, here: Here, out: &mut Vec<Node>) {
        let tree = self.stage.tree;
        let Some(element) = tree.get(id) else {
            return;
        };
        let frame = element.frame();
        let frame = Frame {
            x: here.x + frame.x,
            y: here.y + frame.y,
            ..frame
        };
        let within = Here {
            x: frame.x,
            y: frame.y,
            on_resin: here.on_resin,
            dialog: false,
        };
        match element.kind() {
            Kind::Group(arrange) => self.group(id, (element, arrange), (frame, here), within, out),
            Kind::Text(words, asked) if !words.is_empty() => {
                let style = tree.theme(id).style(*asked);
                // As it was measured: in the very width that it was given.
                let room = Room::Within(frame.width + HAIR);
                let block = self.fonts.block(words, &style, room);
                let paint = Paint::Text(self.look(id));
                self.block(&block, (frame.x, frame.y), &paint, out);
            }
            Kind::Text(..) => {}
            Kind::Mark(mark) => {
                if let Some(icon) = mark.drawing() {
                    let paint = Paint::Text(self.look(id));
                    out.extend(drawing(icon, frame, &paint).map(Node::from));
                }
            }
            Kind::Rows(_) | Kind::Scroll(_) => {
                let past = self.stage.scrolling.past(id);
                let within = match axis(tree, id) {
                    Some(Axis::Across) => Here {
                        x: within.x - past,
                        ..within
                    },
                    _ => Here {
                        y: within.y - past,
                        ..within
                    },
                };
                let mut inside = Vec::new();
                for child in element.children() {
                    self.write(*child, within, &mut inside);
                }
                out.extend(cut(frame, inside));
            }
            Kind::Field(..) => self.field(id, frame, out),
        }
    }

    fn group(
        &mut self,
        id: ElementId,
        (element, arrange): (&Element, &Arrange),
        (frame, here): (Frame, Here),
        within: Here,
        out: &mut Vec<Node>,
    ) {
        let surface = arrange.surface.and_then(|s| Some((s, s.material?)));
        let Some((surface, material)) = surface else {
            for child in element.children() {
                self.write(*child, within, out);
            }
            return;
        };
        let resin = material == Material::Resin;
        let recipe = if here.dialog && resin {
            RecipeRef::new("dialog")
        } else {
            RecipeRef::new(material.id())
        };
        let Some(recipe) = recipe else {
            return;
        };
        let form = if recipe.diffuses() && !(resin && here.on_resin) {
            Form::Opening
        } else {
            Form::Nested
        };
        let on_resin = match form {
            Form::Opening => resin,
            Form::Nested => here.on_resin || resin,
        };
        let within = Here { on_resin, ..within };
        let mut inside = Vec::new();
        for child in element.children() {
            self.write(*child, within, &mut inside);
        }
        let how = self.stage.tree.theme(id).resolution();
        let corner = single(layout::round(surface.corner, frame));
        let shape = RoundedRect::uniform(rect(frame), corner);
        let made = Surface::new(recipe, form, how, shape, inside);
        let look = self.look(id);
        out.extend(made.ok().map(|made| made.in_look(look).into()));
    }

    /// A field's words, what is selected of them and the caret, all of it within its
    /// place.
    fn field(&mut self, id: ElementId, frame: Frame, out: &mut Vec<Node>) {
        let Some(kept) = self.stage.tree.field(id) else {
            return;
        };
        let paint = Paint::Text(self.look(id));
        let editor = &kept.editor;
        let (x, y) = (frame.x - kept.back, frame.y);
        let mut inside = Vec::new();
        self.block(editor.block(), (x, y), &paint, &mut inside);
        if self.stage.focus == Some(id)
            && let Some(caret) = editor.caret()
        {
            let caret = kept.caret_at(caret);
            let bar = Frame {
                x: frame.x + caret.x,
                y: frame.y + caret.y,
                width: caret.width,
                height: caret.height,
            };
            let bar = Outline::Rect(RoundedRect::uniform(rect(bar), 0.0));
            inside.push(Shape::new(bar, Some(paint), None).into());
        }
        out.extend(cut(frame, inside));
    }

    /// Words on their lines, with their top left at `at`.
    fn block(&self, block: &Block, at: (f64, f64), paint: &Paint, out: &mut Vec<Node>) {
        let bounds = Frame {
            x: at.0,
            y: at.1,
            width: block.width(),
            height: block.height(),
        };
        for run in self.fonts.runs(block, at, self.scale) {
            let words = block.shown().get(run.text.clone()).unwrap_or_default();
            out.push(self.run(&run, words, bounds, paint).into());
        }
    }

    /// The letters stand on whole pixels already, and a scene is in points.
    fn run(&self, run: &Run, words: &str, bounds: Frame, paint: &Paint) -> TextRun {
        let points = |pixels: f32| single(f64::from(pixels) / self.scale);
        let glyphs = run.glyphs.iter();
        let glyphs = glyphs.map(|g| Glyph::new(g.id, Point::new(points(g.x), points(g.y))));
        TextRun::new(
            FontId(run.face.0),
            points(run.size),
            Point::new(0.0, 0.0),
            rect(bounds),
            paint.clone(),
            glyphs.collect(),
            words.to_owned(),
        )
        .made(run.embolden, run.skew)
    }
}

/// An icon in its box: its areas, and then its lines, which are as wide at every size. It
/// may reach past the box, and is not cut.
fn drawing(icon: &Icon, frame: Frame, paint: &Paint) -> impl Iterator<Item = Shape> {
    let by = single(frame.width / GRID);
    let at = Point::new(single(frame.x), single(frame.y));
    let read = |data: &str| (!data.is_empty()).then(|| Outline::read(data, by, at))?;
    let line = Stroke::new(single(STROKE_WIDTH), paint.clone());
    let areas = read(icon.fill).map(|path| Shape::new(path, Some(paint.clone()), None));
    let lines = read(icon.stroke).map(|path| Shape::new(path, None, Some(line)));
    areas.into_iter().chain(lines)
}

fn material_of(element: &Element) -> Option<Material> {
    match element.kind() {
        Kind::Group(arrange) => arrange.surface?.material,
        _ => None,
    }
}

/// `inside`, and nothing of it past `frame`.
fn cut(frame: Frame, inside: Vec<Node>) -> Option<Node> {
    let clip = RoundedRect::uniform(rect(frame), 0.0);
    let any = !inside.is_empty();
    any.then(|| Group::new(Affine::IDENTITY, Some(clip), 1.0, inside).into())
}

fn rect(frame: Frame) -> Rect {
    let [x, y, width, height] = [frame.x, frame.y, frame.width, frame.height].map(single);
    Rect::new(x, y, width, height)
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a place on a screen, for which single precision is plenty"
)]
fn single(value: f64) -> f32 {
    value as f32
}
