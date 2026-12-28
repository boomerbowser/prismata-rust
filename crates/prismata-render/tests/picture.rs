//! From a scene to a picture: that words which wait for others are still where they
//! belong, and what groups do to what is in them.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "a test: it may panic, and says what it saw"
)]

mod gpu;

use gpu::{Picture, device, read};
use prismata_core::icons::{GRID, STROKE_WIDTH, icon as named};
use prismata_core::preferences::{Overlay, PaletteChoice, Preferences};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::content::{Content, Icon, Mark};
use prismata_render::look::Look;
use prismata_render::picture::{Drawing, draw};
use prismata_render::plate::{Paint, Rect as Place};
use prismata_render::wgpu;
use prismata_scene::Scene;
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{Cover, FontId, Glyph, Group, Node, Outline, Shape, Surface, TextRun};
use prismata_scene::paint::{Color, Paint as Ink, Stroke};
use prismata_scene::surface::{Form, LookId, Material, RecipeRef, Resolution};
use prismata_text::{FaceId, Fonts, Room, Setting, Step, Style, Type};

const WIDE: f32 = 200.0;
const TALL: f32 = 140.0;
const SCALE: f32 = 2.0;

fn looks() -> Vec<Look> {
    let other = Preferences {
        palette: PaletteChoice::Named("ember".to_owned()),
        ..Preferences::defaults()
    };
    [Preferences::defaults(), other]
        .iter()
        .map(|p| Look::new(p, false).unwrap())
        .collect()
}

fn surface(material: Material, form: Form, at: Rect, children: Vec<Node>) -> Surface {
    let recipe = RecipeRef::new(material.id()).unwrap();
    let shape = RoundedRect::uniform(at, 12.0);
    Surface::new(recipe, form, Resolution::default(), shape, children).unwrap()
}

fn ground() -> Node {
    let all = Rect::new(0.0, 0.0, WIDE, TALL);
    surface(Material::Plastic, Form::Nested, all, Vec::new()).into()
}

fn words(fonts: &Fonts, text: &str, x: f32, y: f32) -> Vec<Node> {
    let style = Style::new(Type::of(Step::Body), &Setting::default());
    let block = fonts.block(text, &style, Room::Widest);
    let runs = fonts.runs(&block, (x.into(), y.into()), SCALE.into());
    let bounds = Rect::new(x, y, block.width() as f32, block.height() as f32);
    let runs = runs.iter().map(|run| {
        let glyphs = run.glyphs.iter();
        let glyphs = glyphs.map(|g| Glyph::new(g.id, Point::new(g.x / SCALE, g.y / SCALE)));
        let (font, size) = (FontId(run.face.0), run.size / SCALE);
        let from = Point::new(0.0, 0.0);
        let ink = Ink::Text(LookId::default());
        TextRun::new(
            font,
            size,
            from,
            bounds,
            ink,
            glyphs.collect(),
            text.to_owned(),
        )
        .into()
    });
    runs.collect()
}

fn drawn(fonts: &Fonts, nodes: Vec<Node>) -> Drawing {
    let face = |font: FontId| fonts.face(FaceId(font.0));
    draw(&Scene::new(WIDE, TALL, nodes), &looks(), &face, SCALE)
}

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    compositor: Compositor,
}

impl Bench {
    fn new() -> Option<Self> {
        let Some((device, queue, _)) = device() else {
            println!("picture: no graphics processor here, so nothing is drawn");
            return None;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        Some(Self {
            compositor: Compositor::new(&device, &queue, format),
            device,
            queue,
        })
    }

    fn see(&mut self, paints: &[Paint]) -> Picture {
        let size = Size {
            width: WIDE,
            height: TALL,
            scale: SCALE,
        };
        // Each is drawn with nothing kept from the one before it.
        self.compositor.empty();
        let drawn = self.compositor.draw(size, paints).clone();
        assert_eq!(self.compositor.trouble(), None);
        read(&self.device, &self.queue, &drawn)
    }
}

fn apart(a: &Picture, b: &Picture) -> f32 {
    let pairs = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    pairs.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()))
}

/// The same numbers on every run (xorshift).
struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }
}

/// Words wait while nothing touches them, so that a page has few layers of them. What is
/// seen has to be what it would be if each were drawn in its turn.
#[test]
fn words_that_wait_are_where_they_belong() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let fonts = Fonts::bundled();
    let (mut dice, mut fewer) = (Dice(0x2545_f491_4f6c_dd1d), 0);
    for round in 0..40 {
        let mut nodes = vec![ground()];
        for _ in 0..8 {
            let (x, y) = (dice.roll(150) as f32, dice.roll(110) as f32);
            if dice.roll(2) == 0 {
                nodes.extend(words(&fonts, "Words", x, y));
                continue;
            }
            let at = Rect::new(
                x,
                y,
                20.0 + dice.roll(80) as f32,
                20.0 + dice.roll(50) as f32,
            );
            let (material, form) = [
                (Material::Frost, Form::Opening),
                (Material::Resin, Form::Opening),
                (Material::Haze, Form::Nested),
                (Material::Stone, Form::Nested),
            ][dice.roll(4) as usize];
            nodes.push(surface(material, form, at, Vec::new()).into());
        }
        let together = drawn(&fonts, nodes.clone());
        let each = nodes
            .into_iter()
            .map(|node| drawn(&fonts, vec![node]).paints);
        let each: Vec<Paint> = each.flatten().collect();
        fewer += each.len() - together.paints.len();
        let far = apart(&bench.see(&together.paints), &bench.see(&each));
        // Two layers of letters that touch are rounded once more than one is.
        assert!(far <= 2.0, "round {round}: {far} levels apart");
    }
    assert!(fewer > 40, "{fewer}");
}

/// Cards beside each other have one layer of words.
#[test]
fn a_page_of_cards_has_one_layer_of_words() {
    let fonts = Fonts::bundled();
    let mut nodes = vec![ground()];
    for at in 0..4 {
        let y = 4.0 + 34.0 * at as f32;
        let place = Rect::new(8.0, y, 180.0, 28.0);
        let inside = words(&fonts, "A card", 20.0, y + 2.0);
        nodes.push(surface(Material::Stone, Form::Nested, place, inside).into());
    }
    let paints = drawn(&fonts, nodes).paints;
    let layers = paints.iter().filter(|p| matches!(p, Paint::Content(_)));
    assert_eq!((layers.count(), paints.len()), (1, 6));
}

/// A group moves, grows and cuts off what is in it: words and plates alike.
#[test]
fn a_group_places_what_is_in_it() {
    let fonts = Fonts::bundled();
    let inside = || {
        let at = Rect::new(10.0, 10.0, 40.0, 30.0);
        let mut all = vec![surface(Material::Stone, Form::Nested, at, Vec::new()).into()];
        all.extend(words(&fonts, "In", 60.0, 10.0));
        all
    };
    let clip = |x, y, w, h, r| Some(RoundedRect::uniform(Rect::new(x, y, w, h), r));
    let inner = Group::new(
        Affine::scale(2.0, 2.0),
        clip(0.0, 0.0, 90.0, 60.0, 5.0),
        1.0,
        inside(),
    );
    let outer = Group::new(
        Affine::translate(3.0, 4.0),
        clip(0.0, 0.0, 100.0, 400.0, 7.0),
        1.0,
        vec![inner.into()],
    );
    let paints = drawn(&fonts, vec![outer.into()]).paints;
    let [Paint::Plate(plate), Paint::Content(content)] = paints.as_slice() else {
        panic!("{paints:?}");
    };
    assert_eq!(plate.rect, Place::new(23.0, 24.0, 80.0, 60.0));
    assert_eq!(plate.radius, 24.0);
    // The two clips cross, and so what is left of them has no round corner.
    let cut = plate.clip.unwrap();
    assert_eq!(
        (cut.rect, cut.radius),
        (Place::new(3.0, 4.0, 100.0, 120.0), 0.0)
    );
    assert_eq!(content.clip, plate.clip);
    let alone = drawn(&fonts, words(&fonts, "In", 60.0, 10.0)).paints;
    let (moved, was) = (paints[1].clone(), alone[0].clone());
    let first = |paint: &Paint| match paint {
        Paint::Content(c) => match &c.marks[0] {
            prismata_render::content::Mark::Letters { run, .. } => {
                (run.size, run.glyphs[0].x, run.glyphs[0].y)
            }
            other @ prismata_render::content::Mark::Icon { .. } => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    };
    let (moved, was) = (first(&moved), first(&was));
    let expected = (
        was.0 * 2.0,
        was.1 * 2.0 + 3.0 * SCALE,
        was.2 * 2.0 + 4.0 * SCALE,
    );
    assert_eq!(moved, expected);
}

/// One clip in another keeps its corners, whichever of the two it is.
#[test]
fn the_inner_of_two_clips_keeps_its_corners() {
    let fonts = Fonts::bundled();
    let (small, large) = (
        Rect::new(10.0, 10.0, 20.0, 20.0),
        Rect::new(0.0, 0.0, 90.0, 90.0),
    );
    for (outer, inner) in [((small, 4.0), (large, 9.0)), ((large, 9.0), (small, 4.0))] {
        let group = |(rect, r), of| {
            let clip = Some(RoundedRect::uniform(rect, r));
            Node::from(Group::new(Affine::IDENTITY, clip, 1.0, of))
        };
        let plate = surface(Material::Stone, Form::Nested, large, Vec::new()).into();
        let nodes = vec![group(outer, vec![group(inner, vec![plate])])];
        let paints = drawn(&fonts, nodes).paints;
        let Paint::Plate(plate) = &paints[0] else {
            panic!("{paints:?}");
        };
        let clip = plate.clip.unwrap();
        assert_eq!(
            (clip.rect, clip.radius),
            (Place::new(10.0, 10.0, 20.0, 20.0), 4.0)
        );
    }
}

/// Words that are cut off by two different edges are two layers, each with its own.
#[test]
fn words_with_two_clips_are_two_layers() {
    let fonts = Fonts::bundled();
    let clips = [
        Rect::new(0.0, 0.0, 50.0, 50.0),
        Rect::new(80.0, 0.0, 50.0, 50.0),
    ];
    let groups = clips.map(|rect| {
        let clip = Some(RoundedRect::uniform(rect, 0.0));
        let inside = words(&fonts, "Cut", rect.x() + 5.0, 5.0);
        Group::new(Affine::IDENTITY, clip, 1.0, inside).into()
    });
    let paints = drawn(&fonts, groups.to_vec()).paints;
    let cut = paints.iter().map(|paint| match paint {
        Paint::Content(content) => content.clip.unwrap().rect.x,
        other => panic!("{other:?}"),
    });
    assert_eq!(cut.collect::<Vec<_>>(), [0.0, 80.0]);
}

/// A theme is the surface's own, glass that is nested samples nothing, and the overlay is
/// one picture at its opacity.
#[test]
fn a_surface_has_its_theme_and_its_form() {
    let fonts = Fonts::bundled();
    let at = Rect::new(10.0, 10.0, 90.0, 50.0);
    let opens = surface(Material::Resin, Form::Opening, at, Vec::new());
    let nested = surface(Material::Resin, Form::Nested, at, Vec::new());
    let cover = Cover::new(Overlay::Glimmer, LookId(1), Resolution::default(), at);
    let nodes = vec![
        opens.clone().into(),
        opens.in_look(LookId(1)).into(),
        nested.into(),
        cover.into(),
    ];
    let paints = drawn(&fonts, nodes).paints;
    let [
        Paint::Plate(a),
        Paint::Plate(b),
        Paint::Plate(c),
        Paint::Group { opacity, of },
    ] = paints.as_slice()
    else {
        panic!("{paints:?}");
    };
    let (looks, place) = (looks(), Place::new(10.0, 10.0, 90.0, 50.0));
    assert_eq!(*a, looks[0].plate(Material::Resin, place, 12.0));
    assert_eq!(*b, looks[1].plate(Material::Resin, place, 12.0));
    assert_ne!(a, b);
    assert!(a.glass.is_some() && c.glass.is_none());
    assert_eq!(
        (c.fills.clone(), c.shadows.clone()),
        (a.fills.clone(), a.shadows.clone())
    );
    let (veil, seen) = looks[1].overlay(Overlay::Glimmer, place);
    assert_eq!(*opacity, seen);
    assert!(matches!(&of[..], [Paint::Plate(p)] if *p == veil));
}

/// An icon's paths are the very picture of the icon, and in a group that makes things
/// larger its lines are wider too.
#[test]
fn an_icon_is_drawn_from_its_paths() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let fonts = Fonts::bundled();
    let of = named("heart-filled").unwrap();
    let both = named("tag").unwrap();
    let ink = Ink::Solid(Color::new(0.0, 0.0, 0.0, 1.0));
    let (grid, line) = (GRID as f32, STROKE_WIDTH as f32);
    for (icon, by) in [(of, 1.0), (both, 1.0), (both, 2.0)] {
        let read = |data| Outline::read(data, 24.0 / grid, Point::new(20.0, 10.0)).unwrap();
        let areas = Shape::new(read(icon.fill), Some(ink.clone()), None);
        let lines = Shape::new(
            read(icon.stroke),
            None,
            Some(Stroke::new(line, ink.clone())),
        );
        let larger = Affine::scale(by, by);
        let group = Group::new(larger, None, 1.0, vec![areas.into(), lines.into()]);
        let drawing = drawn(&fonts, vec![ground(), group.into()]);
        assert_eq!(drawing.left_out, 0);
        let whole = Mark::Icon {
            icon: std::sync::Arc::new(Icon::read(icon.stroke, icon.fill, grid).unwrap()),
            at: Place::new(20.0 * by, 10.0 * by, 24.0 * by, 24.0 * by),
            line: line * by,
            ink: [0.0, 0.0, 0.0, 1.0],
        };
        let mut paints = drawn(&fonts, vec![ground()]).paints;
        let empty = bench.see(&paints);
        paints.push(
            Content {
                marks: vec![whole],
                clip: None,
            }
            .into(),
        );
        let (a, b) = (bench.see(&drawing.paints), bench.see(&paints));
        assert!(apart(&a, &b) <= 1.0, "{}: {}", icon.id, apart(&a, &b));
        assert!(apart(&a, &empty) > 100.0, "{} is not there", icon.id);
    }
}

/// What cannot be drawn yet is counted, and what is not seen is not.
#[test]
fn what_is_left_out_is_counted() {
    let fonts = Fonts::bundled();
    let at = RoundedRect::uniform(Rect::new(0.0, 0.0, 9.0, 9.0), 2.0);
    let ink = Ink::Solid(Color::new(0.0, 0.0, 0.0, 1.0));
    let shape = Shape::new(Outline::Rect(at), Some(ink), None);
    let turned = Affine::new([0.0, 1.0, -1.0, 0.0, 0.0, 0.0]);
    let turned = Group::new(turned, None, 1.0, vec![shape.clone().into()]);
    let unseen = Group::new(Affine::IDENTITY, None, 0.0, vec![shape.clone().into()]);
    let nodes = vec![shape.into(), turned.into(), unseen.into()];
    let drawing = drawn(&fonts, nodes);
    assert_eq!((drawing.paints.len(), drawing.left_out), (1, 1));
}

/// A window's texture has the very picture, whatever larger or smaller size it has.
#[test]
fn a_window_shows_the_picture() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let fonts = Fonts::bundled();
    let mut nodes = vec![ground()];
    nodes.extend(words(&fonts, "Shown", 20.0, 20.0));
    let picture = bench.see(&drawn(&fonts, nodes).paints);
    for (width, height) in [(400, 280), (200, 100), (500, 300)] {
        let window = bench.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        bench.compositor.show(&window);
        let shown = read(&bench.device, &bench.queue, &window);
        for y in 0..shown.height.min(picture.height) {
            for x in 0..shown.width.min(picture.width) {
                let (a, b) = (y * shown.width + x, y * picture.width + x);
                assert_eq!(shown.rgb[a], picture.rgb[b], "{x}, {y} of {width}");
            }
        }
    }
}
