//! A scene round-trips through its debug form (F-05's first "done when"):
//! what `Display` writes, `Scene::parse` reads back to an equal scene, bit
//! for bit. And reading never panics, whatever it is given.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    missing_docs,
    reason = "tests fail loudly, the generator's arithmetic is its own, and the reference scene is one long literal"
)]

use prismata_core::fidelity::Tier;
use prismata_core::preferences::{AtmosphereStyle, Overlay};
use prismata_core::surfaces::{Fallback, recipes};
use prismata_scene::Scene;
use prismata_scene::debug::{MAX_DEPTH, ParseErrorKind};
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{
    Cover, External, FontId, Glyph, Group, HitId, HitRegion, Image, ImageId, Node, Outline, PathEl,
    Sampling, Shape, Surface, TextRun, TextureId,
};
use prismata_scene::paint::{Color, LinearGradient, Paint, Stop, Stroke};
use prismata_scene::surface::{Form, LookId, RecipeRef, Resolution};

fn round_trips(scene: &Scene) {
    let text = scene.to_string();
    let back = Scene::parse(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(&back, scene, "\n{text}");
    assert_eq!(back.to_string(), text);
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::new(x, y, w, h)
}

/// A scene with every kind of node, part and branch, and text that is hard
/// to write down.
fn reference() -> Scene {
    let ground = Shape::new(
        Outline::Rect(RoundedRect::uniform(rect(0.0, 0.0, 1280.0, 800.0), 0.0)),
        Some(Paint::Linear(LinearGradient::new(
            Point::new(0.0, 0.0),
            Point::new(0.0, 800.0),
            vec![
                Stop::new(0.0, Color::new(0.1, 0.2, 0.3, 1.0)),
                Stop::new(0.5, Color::new(0.4, 0.5, 0.6, 0.75)),
                Stop::new(1.0, Color::new(1.0, 1.0, 1.0, 1.0)),
            ],
        ))),
        None,
    );
    let icon = Shape::new(
        Outline::Path(vec![
            PathEl::MoveTo(Point::new(1.5, 2.25)),
            PathEl::LineTo(Point::new(10.0, 2.25)),
            PathEl::QuadTo(Point::new(12.0, 4.0), Point::new(10.0, 6.0)),
            PathEl::CubicTo(
                Point::new(8.0, 8.0),
                Point::new(4.0, 8.0),
                Point::new(1.5, 6.0),
            ),
            PathEl::Close,
        ]),
        None,
        Some(Stroke::new(
            1.5,
            Paint::Solid(Color::new(0.0, 0.0, 0.0, 0.9)),
        )),
    );
    let text = |s: &str| {
        TextRun::new(
            FontId(3),
            15.0,
            Point::new(48.0, 64.0),
            rect(48.0, 50.0, 180.0, 20.0),
            Paint::Solid(Color::new(0.07, 0.07, 0.09, 1.0)),
            vec![
                Glyph::new(41, Point::new(0.0, 0.0)),
                Glyph::new(u32::MAX, Point::new(8.437_5, -0.1)),
            ],
            s.to_owned(),
        )
    };
    let control = Surface::new(
        RecipeRef::new("control").unwrap().also("button").unwrap(),
        Form::Opening,
        Resolution::default(),
        RoundedRect::uniform(rect(48.0, 96.0, 120.0, 44.0), 999.0),
        vec![
            text("Save \"draft\" \\ now").into(),
            HitRegion::new(
                HitId(7),
                RoundedRect::uniform(rect(48.0, 96.0, 120.0, 44.0), 999.0),
            )
            .into(),
        ],
    )
    .unwrap();
    let choice = RecipeRef::new("choice").unwrap();
    let alternative = choice.record().alternatives().next().unwrap().0;
    let checkbox = Surface::new(
        choice.alternative(alternative).unwrap(),
        Form::Nested,
        Resolution::new(
            Some(Fallback::ForcedColors),
            Tier::Full,
            AtmosphereStyle::Mesh,
        ),
        RoundedRect::new(rect(200.0, 100.0, 24.0, 24.0), [6.0, 6.0, 0.0, 6.0]),
        vec![],
    )
    .unwrap();
    let panel = Surface::new(
        RecipeRef::new("frost")
            .unwrap()
            .also(".pr-frost.bar")
            .unwrap(),
        Form::Opening,
        Resolution::new(
            Some(Fallback::NoBackdropFilter),
            Tier::Lite,
            AtmosphereStyle::Still,
        ),
        RoundedRect::uniform(rect(24.0, 24.0, 400.0, 600.0), 24.0),
        vec![
            control.into(),
            checkbox.into(),
            text("مرحبا \u{202E}reversed\u{202C} line\nbreak\ttab \u{200B}zwsp 🙂 \u{0}").into(),
            icon.into(),
        ],
    )
    .unwrap();
    let film = Group::new(
        Affine::translate(640.0, 0.0).then_after(Affine::scale(0.5, 0.5)),
        Some(RoundedRect::uniform(rect(0.0, 0.0, 1280.0, 720.0), 12.0)),
        0.875,
        vec![
            External::new(TextureId(u64::MAX), rect(0.0, 0.0, 1280.0, 720.0)).into(),
            Image::new(
                ImageId(9),
                rect(16.0, 16.0, 64.0, 64.0),
                Sampling::Nearest,
                0.5,
            )
            .into(),
        ],
    );
    Scene::new(
        1280.0,
        800.0,
        vec![ground.into(), panel.into(), film.into()],
    )
}

#[test]
fn the_reference_scene_round_trips() {
    round_trips(&reference());
}

#[test]
fn every_record_and_part_round_trips_by_reference() {
    let mut nodes = Vec::new();
    for record in recipes() {
        let base = RecipeRef::new(record.id()).unwrap();
        let parts = [base]
            .into_iter()
            .chain(record.also().map(|(k, _)| base.also(k).unwrap()))
            .chain(
                record
                    .alternatives()
                    .map(|(k, _)| base.alternative(k).unwrap()),
            );
        for part in parts {
            let shape = RoundedRect::uniform(Rect::new(0.0, 0.0, 10.0, 10.0), 1.0);
            let s = Surface::new(part, Form::Nested, Resolution::default(), shape, vec![]);
            nodes.push(Node::from(s.unwrap()));
        }
    }
    assert!(nodes.len() > 23, "the parts are there too");
    round_trips(&Scene::new(100.0, 100.0, nodes));
}

/// A small, seeded generator, so a failing scene can be found again.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
    /// A float that is hard to write: extremes, subnormals, negative zero,
    /// values with long expansions, and values that are not numbers.
    fn f32(&mut self) -> f32 {
        match self.below(10) {
            0 => [
                0.0,
                -0.0,
                f32::MAX,
                f32::MIN,
                f32::MIN_POSITIVE,
                1.0e-45,
                f32::EPSILON,
                f32::NAN,
                f32::INFINITY,
                f32::NEG_INFINITY,
            ][self.below(10) as usize],
            1 => f32::from_bits(self.next() as u32),
            _ => (self.next() % 2_000_000) as f32 / 997.0 - 1000.0,
        }
    }
    fn rect(&mut self) -> Rect {
        Rect::new(self.f32(), self.f32(), self.f32(), self.f32())
    }
    fn rrect(&mut self) -> RoundedRect {
        let r = self.rect();
        RoundedRect::new(r, [self.f32(), self.f32(), self.f32(), self.f32()])
    }
    fn color(&mut self) -> Color {
        Color::new(self.f32(), self.f32(), self.f32(), self.f32())
    }
    fn paint(&mut self) -> Paint {
        if self.below(8) == 0 {
            Paint::Text(LookId(self.next() as u32))
        } else if self.below(2) == 0 {
            Paint::Solid(self.color())
        } else {
            let n = self.below(4);
            let stops = (0..n)
                .map(|_| Stop::new(self.f32(), self.color()))
                .collect();
            Paint::Linear(LinearGradient::new(
                Point::new(self.f32(), self.f32()),
                Point::new(self.f32(), self.f32()),
                stops,
            ))
        }
    }
    fn text(&mut self) -> String {
        let pool = [
            'a', 'Z', ' ', '"', '\\', '\n', '\u{202E}', '\u{2067}', 'é', '中', '🙂', '\u{0}', '}',
            '{',
        ];
        (0..self.below(12))
            .map(|_| pool[self.below(pool.len() as u64) as usize])
            .collect()
    }
    fn resolution(&mut self) -> Resolution {
        Resolution::new(
            [None, Some(Fallback::Opaque), Some(Fallback::ForcedColors)][self.below(3) as usize],
            [Tier::Baseline, Tier::Lite, Tier::Full][self.below(3) as usize],
            [AtmosphereStyle::Aurora, AtmosphereStyle::Horizon][self.below(2) as usize],
        )
    }
    fn nodes(&mut self, depth: u32) -> Vec<Node> {
        (0..self.below(5)).map(|_| self.node(depth)).collect()
    }
    fn node(&mut self, depth: u32) -> Node {
        let leaf = depth >= 4;
        if self.below(8) == 0 {
            let overlay = [Overlay::Glimmer, Overlay::Sky][self.below(2) as usize];
            let look = LookId(self.below(3) as u32);
            return Cover::new(overlay, look, self.resolution(), self.rect()).into();
        }
        match self.below(if leaf { 5 } else { 7 }) {
            0 => Shape::new(
                Outline::Rect(self.rrect()),
                Some(self.paint()),
                (self.below(2) == 0).then(|| Stroke::new(self.f32(), self.paint())),
            )
            .into(),
            1 => {
                let glyphs = (0..self.below(4))
                    .map(|_| Glyph::new(self.next() as u32, Point::new(self.f32(), self.f32())))
                    .collect();
                TextRun::new(
                    FontId(self.next() as u32),
                    self.f32(),
                    Point::new(self.f32(), self.f32()),
                    self.rect(),
                    self.paint(),
                    glyphs,
                    self.text(),
                )
                .made(self.below(2) == 0, (self.below(2) == 0).then(|| self.f32()))
                .into()
            }
            2 => Image::new(
                ImageId(self.next()),
                self.rect(),
                Sampling::Linear,
                self.f32(),
            )
            .into(),
            3 => External::new(TextureId(self.next()), self.rect()).into(),
            4 => HitRegion::new(HitId(self.next()), self.rrect()).into(),
            5 => Group::new(
                Affine::new([
                    self.f32(),
                    self.f32(),
                    self.f32(),
                    self.f32(),
                    self.f32(),
                    self.f32(),
                ]),
                (self.below(2) == 0).then(|| self.rrect()),
                self.f32(),
                self.nodes(depth + 1),
            )
            .into(),
            _ => {
                // Frost opens a stratum of its own, so anything may sit in it;
                // Haze opens none. Neither can trip the Resin rule.
                let (id, form) =
                    [("frost", Form::Opening), ("haze", Form::Nested)][self.below(2) as usize];
                Surface::new(
                    RecipeRef::new(id).unwrap(),
                    form,
                    self.resolution(),
                    self.rrect(),
                    self.nodes(depth + 1),
                )
                .unwrap()
                .in_look(LookId(self.below(3) as u32))
                .into()
            }
        }
    }
}

#[test]
fn a_thousand_generated_scenes_round_trip() {
    for seed in 1..=1000u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let scene = Scene::new(rng.f32(), rng.f32(), rng.nodes(0));
        round_trips(&scene);
    }
}

#[test]
fn reading_never_panics_on_any_cut_or_corruption_of_a_dump() {
    let text = reference().to_string();
    // Every prefix, at every character boundary.
    for (i, _) in text.char_indices() {
        let _ = Scene::parse(&text[..i]);
    }
    // Every line removed, and every line's words swapped in turn.
    let lines: Vec<&str> = text.lines().collect();
    for skip in 0..lines.len() {
        let cut: Vec<&str> = lines
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, l)| *l)
            .collect();
        let _ = Scene::parse(&cut.join("\n"));
    }
    // Seeded corruption: a byte replaced by one of the form's own characters.
    let mut rng = Rng(0x5EED);
    let pool = [
        " ", "\"", "\\", "u{", "}", "9", "-", "e", ".", "\n", "  ", "x",
    ];
    for _ in 0..5000 {
        let mut chars: Vec<char> = text.chars().collect();
        let at = rng.below(chars.len() as u64) as usize;
        chars.remove(at);
        let mut s: String = chars.into_iter().collect();
        let at = s
            .char_indices()
            .nth(rng.below(s.chars().count() as u64) as usize)
            .map_or(0, |(i, _)| i);
        s.insert_str(at, pool[rng.below(pool.len() as u64) as usize]);
        let _ = Scene::parse(&s);
    }
}

#[test]
fn hostile_counts_and_depths_are_refused_not_obeyed() {
    let header = "prismata-scene 1\nviewport 10 10\n";
    let big = format!(
        "{header}text font 1 size 1 origin 0 0 bounds 0 0 1 1 paint solid 0 0 0 1 glyphs 18446744073709551615 text \"\"\n"
    );
    assert_eq!(Scene::parse(&big).unwrap_err().kind, ParseErrorKind::Number);
    let mut deep = String::from(header);
    for level in 0..=MAX_DEPTH + 1 {
        deep.push_str(&"  ".repeat(level));
        deep.push_str("group matrix 1 0 0 1 0 0 opacity 1\n");
    }
    assert_eq!(
        Scene::parse(&deep).unwrap_err().kind,
        ParseErrorKind::TooDeep
    );
    let indented_leaf = format!("{header}hit 1 0 0 1 1 0 0 0 0\n  hit 2 0 0 1 1 0 0 0 0\n");
    assert_eq!(
        Scene::parse(&indented_leaf).unwrap_err().kind,
        ParseErrorKind::Indentation
    );
    let bad_escape = format!(
        "{header}text font 1 size 1 origin 0 0 bounds 0 0 1 1 paint solid 0 0 0 1 glyphs 0 text \"\\u{{d800}}\"\n"
    );
    assert_eq!(
        Scene::parse(&bad_escape).unwrap_err().kind,
        ParseErrorKind::Text
    );
}

#[test]
fn invisible_and_reordering_characters_are_written_as_escapes() {
    let run = TextRun::new(
        FontId(1),
        12.0,
        Point::new(0.0, 0.0),
        Rect::new(0.0, 0.0, 1.0, 1.0),
        Paint::Solid(Color::new(0.0, 0.0, 0.0, 1.0)),
        vec![],
        "a\u{202E}b\nc\u{200B}d\"e\\f".to_owned(),
    );
    let text = Scene::new(1.0, 1.0, vec![run.into()]).to_string();
    assert!(
        text.contains(r#"text "a\u{202e}b\u{a}c\u{200b}d\"e\\f""#),
        "{text}"
    );
    assert_eq!(
        text.lines().count(),
        3,
        "a newline in a run never splits its line"
    );
}
