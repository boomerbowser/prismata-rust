//! Words and icons: that both of Vello's renderers draw the same, and what the
//! compositor does with them.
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

use std::sync::Arc;

use gpu::{Picture, device, read};
use prismata_render::compositor::{Compositor, Letters, Size};
use prismata_render::content::{Content, Icon, Mark};
use prismata_render::plate::{Clip, Fill, Ink, Paint, Plate, Rect};
use prismata_render::wgpu;
use prismata_text::{Fonts, Room, Setting, Step, Style, Type};

const BLACK: Ink = [0.0, 0.0, 0.0, 1.0];
const WHITE: Ink = [1.0; 4];
const SIZE: Size = Size {
    width: 200.0,
    height: 120.0,
    scale: 2.0,
};
const ARABIC: &[u8] = include_bytes!("../../prismata-text/tests/fonts/NotoNaskhArabic-subset.ttf");
const JAPANESE: &[u8] = include_bytes!("../../prismata-text/tests/fonts/NotoSansCJKjp-subset.otf");

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    fonts: Fonts,
    graphics: Compositor,
    software: Compositor,
}

impl Bench {
    /// Nothing where there is nothing to draw with, which is said.
    fn new() -> Option<Self> {
        let Some((device, queue, _)) = device() else {
            println!("content: no graphics processor here, so nothing is drawn");
            return None;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let one = |by| Compositor::new(&device, &queue, format).with_letters(by);
        let fonts = Fonts::bundled();
        fonts.add(ARABIC.to_vec());
        fonts.add(JAPANESE.to_vec());
        Some(Self {
            graphics: one(Letters::Graphics),
            software: one(Letters::Software),
            fonts,
            device,
            queue,
        })
    }

    /// Drawn by both, which have to agree. Gives the graphics processor's.
    fn draw(&mut self, size: Size, paints: &[Paint]) -> Picture {
        // One rounding of a letter's edge, and one of laying it.
        self.draw_within(3.0, size, paints)
    }

    /// The same, where the two may be `most` levels apart.
    fn draw_within(&mut self, most: f32, size: Size, paints: &[Paint]) -> Picture {
        let mut both = [&mut self.graphics, &mut self.software].map(|compositor| {
            let drawn = compositor.draw(size, paints).clone();
            assert_eq!(compositor.trouble(), None);
            read(&self.device, &self.queue, &drawn)
        });
        let far = apart(&both[0], &both[1]);
        assert!(far <= most, "the two renderers are {far} levels apart");
        std::mem::replace(
            &mut both[0],
            Picture {
                width: 0,
                height: 0,
                rgb: Vec::new(),
            },
        )
    }

    fn words(&self, text: &str, at: (f64, f64), scale: f32, ink: Ink) -> Content {
        let style = Style::new(Type::of(Step::Body), &Setting::default());
        let block = self.fonts.block(text, &style, Room::Within(180.0));
        let mut content = Content::default();
        let runs = self.fonts.runs(&block, at, scale.into());
        content.write(&self.fonts, runs, ink);
        content
    }
}

fn apart(a: &Picture, b: &Picture) -> f32 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let pairs = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    pairs.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()))
}

fn solid(rect: Rect, ink: Ink) -> Paint {
    Plate {
        rect,
        fills: vec![Fill::Solid(ink)],
        ..Plate::default()
    }
    .into()
}

fn ground(ink: Ink) -> Paint {
    solid(Rect::new(0.0, 0.0, SIZE.width, SIZE.height), ink)
}

/// The pixels, from `x0, y0` up to `x1, y1`, that are not `ground`.
fn inked(of: &Picture, ground: f32, within: [usize; 4]) -> Option<[usize; 4]> {
    let mut all: Option<[usize; 4]> = None;
    for y in within[1]..within[3].min(of.height) {
        for x in within[0]..within[2].min(of.width) {
            if (of.rgb[y * of.width + x][1] - ground).abs() > 60.0 {
                let [a, b, c, d] = all.unwrap_or([x, y, x + 1, y + 1]);
                all = Some([a.min(x), b.min(y), c.max(x + 1), d.max(y + 1)]);
            }
        }
    }
    all
}

#[test]
fn both_renderers_set_three_scripts_alike() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    for scale in [1.0, 1.25, 1.5, 1.75, 2.0, 3.0] {
        for text in [
            "Settings, Wi-Fi & Bluetooth: illegible? £12,450.75",
            "مرحبا بالعالم، هذا نص عربي للاختبار",
            "永遠の鷹、議論、驚く「日本語」の文章",
        ] {
            let words = bench.words(text, (10.0, 20.0), scale, BLACK);
            let size = Size { scale, ..SIZE };
            let drawn = bench.draw(size, &[ground(WHITE), words.into()]);
            let all = [0, 0, drawn.width, drawn.height];
            assert!(inked(&drawn, 255.0, all).is_some(), "{text} at {scale}");
        }
    }
}

/// Each layer is drawn from its own letters. Vello has one set of buffers, and layers that
/// shared a submission would all show the last one's.
#[test]
fn every_layer_has_its_own_words() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let places = [(10.0, 4.0), (60.0, 44.0), (30.0, 84.0)];
    let layers = ["First", "The second", "And a third one"];
    let layers: Vec<Paint> = layers
        .iter()
        .zip(places)
        .map(|(text, at)| bench.words(text, at, SIZE.scale, BLACK).into())
        .collect();
    let alone: Vec<Picture> = layers
        .iter()
        .map(|layer| bench.draw(SIZE, &[ground(WHITE), layer.clone()]))
        .collect();
    let mut all = vec![ground(WHITE)];
    all.extend(layers);
    let together = bench.draw(SIZE, &all);
    let expected = Picture {
        width: together.width,
        height: together.height,
        rgb: (0..together.rgb.len())
            .map(|at| {
                std::array::from_fn(|c| alone.iter().fold(255.0f32, |d, p| d.min(p.rgb[at][c])))
            })
            .collect(),
    };
    assert_eq!(apart(&together, &expected), 0.0);
}

/// A plate that lies over words hides them, and one beneath does not.
#[test]
fn words_lie_where_they_are_in_the_order() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let words: Paint = bench
        .words("Beneath", (10.0, 10.0), SIZE.scale, BLACK)
        .into();
    let bare = bench.draw(SIZE, &[ground(WHITE)]);
    let hidden = bench.draw(SIZE, &[words.clone(), ground(WHITE)]);
    assert_eq!(apart(&bare, &hidden), 0.0);
    let seen = bench.draw(SIZE, &[ground(WHITE), words]);
    assert!(apart(&bare, &seen) > 200.0);
}

/// Ink that lets the ground through, and letters' edges, mix with what is there as every
/// other paint does, on light and on dark.
#[test]
fn ink_mixes_with_the_ground() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    // A square that no pixel's edge crosses.
    let square = Arc::new(Icon::read("", "M 0 0 L 24 0 L 24 24 L 0 24 Z", 24.0).unwrap());
    let ink = [1.0, 0.5, 0.0, 0.6];
    for under in [WHITE, BLACK, [0.2, 0.4, 0.8, 1.0]] {
        let content = Content {
            marks: vec![Mark::Icon {
                icon: Arc::clone(&square),
                at: Rect::new(10.0, 10.0, 24.0, 24.0),
                line: 2.0,
                ink,
            }],
            clip: None,
        };
        let drawn = bench.draw(SIZE, &[ground(under), content.into()]);
        let middle = drawn.rgb[44 * drawn.width + 44];
        for c in 0..3 {
            let expected = (under[c] + (ink[c] - under[c]) * ink[3]) * 255.0;
            assert!(
                (middle[c] - expected).abs() <= 1.01,
                "{middle:?} on {under:?}"
            );
        }
        assert_eq!(drawn.rgb[44 * drawn.width + 10], drawn.rgb[0]);
    }
}

/// Words in a group fade with it.
#[test]
fn a_group_fades_its_words() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let words: Paint = bench
        .words("Fading", (10.0, 10.0), SIZE.scale, BLACK)
        .into();
    let bare = bench.draw(SIZE, &[ground(WHITE)]);
    let whole = bench.draw(SIZE, &[ground(WHITE), words.clone()]);
    for opacity in [0.0, 0.25, 0.7] {
        let of = vec![words.clone()];
        let alone = bench.draw(SIZE, &[ground(WHITE), Paint::Group { opacity, of }]);
        let rgb = bare.rgb.iter().zip(&whole.rgb);
        let expected = Picture {
            width: whole.width,
            height: whole.height,
            rgb: rgb
                .map(|(a, b)| std::array::from_fn(|c| a[c] + (b[c] - a[c]) * opacity))
                .collect(),
        };
        assert!(apart(&alone, &expected) < 1.5, "at {opacity}");
    }
    // What follows a group that is not seen has its own words, and not the group's.
    let after: Paint = bench.words("After", (10.0, 60.0), SIZE.scale, BLACK).into();
    let unseen = Paint::Group {
        opacity: 0.0,
        of: vec![words],
    };
    let expected = bench.draw(SIZE, &[ground(WHITE), after.clone()]);
    let drawn = bench.draw(SIZE, &[ground(WHITE), unseen, after]);
    assert_eq!(apart(&drawn, &expected), 0.0);
}

/// Words are cut off where they are told to be, and at the picture's own edge.
#[test]
fn words_are_cut_off() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let mut words = bench.words("A long line of words", (10.0, 10.0), SIZE.scale, BLACK);
    let whole = bench.draw(SIZE, &[ground(WHITE), words.clone().into()]);
    let rect = Rect::new(20.0, 0.0, 40.0, 60.0);
    words.clip = Some(Clip { rect, radius: 0.0 });
    let cut = bench.draw(SIZE, &[ground(WHITE), words.into()]);
    for (at, (a, b)) in cut.rgb.iter().zip(&whole.rgb).enumerate() {
        let within = (40..120).contains(&(at % cut.width)) && at / cut.width < 120;
        assert_eq!(a, if within { b } else { &[255.0; 3] }, "at {at}");
    }
    // Drawn over each edge of the picture, and wholly outside.
    for at in [(-20.0, -8.0), (180.0, 110.0), (-900.0, 10.0), (10.0, 900.0)] {
        let words = bench.words("Beyond", at, SIZE.scale, BLACK);
        bench.draw(SIZE, &[ground(WHITE), words.into()]);
    }
}

/// Nothing of a letter is outside what it is said to cover: the layer's picture is no
/// larger than that.
#[test]
fn a_letter_is_within_its_bounds() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let size = Size {
        width: 400.0,
        height: 300.0,
        scale: 2.0,
    };
    for text in ["fjgÅ(|)Q,", "ﷺ مُحَمَّد", "「鷹」！"] {
        for (embolden, skew) in [(false, None), (true, Some(14.0))] {
            let mut words = bench.words(text, (150.0, 120.0), 2.0, BLACK);
            for mark in &mut words.marks {
                if let Mark::Letters { run, .. } = mark {
                    (run.embolden, run.skew) = (embolden, skew);
                }
            }
            let bounds = words.bounds(2.0);
            let all = solid(Rect::new(0.0, 0.0, 400.0, 300.0), WHITE);
            let drawn = bench.draw(size, &[all, words.into()]);
            let ink = inked(&drawn, 255.0, [0, 0, 800, 600]).unwrap();
            // A pixel of room on every side, so that nothing was cut off there.
            let [left, top, right, foot] = ink.map(|n| n as f32 / 2.0);
            assert!(left > bounds.x && right < bounds.x + bounds.width, "{text}");
            assert!(top > bounds.y && foot < bounds.y + bounds.height, "{text}");
        }
    }
}

/// A font's own box is roomy, and the letters above would fit without this: leaning moves the
/// top of the tallest letter that the font could have.
#[test]
fn a_leaning_letter_has_room() {
    let fonts = Fonts::bundled();
    let style = Style::new(Type::of(Step::Body), &Setting::default());
    let block = fonts.block("l", &style, Room::Within(180.0));
    let wide = |skew| {
        let mut runs = fonts.runs(&block, (0.0, 0.0), 1.0);
        runs[0].skew = skew;
        let up = fonts.face(runs[0].face).unwrap().reach(runs[0].size)[1];
        let mut content = Content::default();
        content.write(&fonts, runs, BLACK);
        (content.bounds(1.0).width, up)
    };
    let ((plain, up), (leaning, _)) = (wide(None), wide(Some(14.0)));
    let moved = up * 14.0f32.to_radians().tan();
    assert!(
        leaning - plain >= 2.0 * moved - 0.01,
        "{plain} {leaning} {up}"
    );
}

/// A face without a weight or a slant is given one: thicker, and leaning to the right.
#[test]
fn a_missing_weight_and_slant_are_made() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let mut drawn = [(false, None), (true, None), (false, Some(14.0))].map(|(embolden, skew)| {
        let mut words = bench.words("l", (50.0, 50.0), 2.0, BLACK);
        for mark in &mut words.marks {
            if let Mark::Letters { run, .. } = mark {
                (run.embolden, run.skew) = (embolden, skew);
            }
        }
        let drawn = bench.draw(SIZE, &[ground(WHITE), words.into()]);
        let ink: f32 = drawn.rgb.iter().map(|p| 255.0 - p[1]).sum();
        let [_, top, _, foot] = inked(&drawn, 255.0, [0, 0, 400, 240]).unwrap();
        let middle = |from: usize, to: usize| {
            let [left, _, right, _] = inked(&drawn, 255.0, [0, from, 400, to]).unwrap();
            (left + right) as f32 / 2.0
        };
        (ink, middle(top, top + 3) - middle(foot - 3, foot))
    });
    let [plain, bold, leaning] = &mut drawn;
    assert!(bold.0 > plain.0 * 1.15, "{} and {}", bold.0, plain.0);
    assert!(plain.1.abs() < 0.6 && leaning.1 > 3.0, "{}", leaning.1);
}

/// How far an icon's own lines reach on its grid. Core's `extent` is further for 293 of
/// them, because it takes in what a curve is pulled towards (`docs/export-needs.md`).
fn reach(icon: &serde_json::Value) -> [f32; 4] {
    let mut all = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
    let mut see = |x: f32, y: f32| {
        all = [all[0].min(x), all[1].min(y), all[2].max(x), all[3].max(y)];
    };
    for part in ["stroke", "fill"] {
        let mut words = icon[part].as_str().unwrap_or("").split(' ');
        let mut from = [0.0; 2];
        while let Some(command) = words.next() {
            let mut point = || [(); 2].map(|()| words.next().unwrap().parse::<f32>().unwrap());
            match command {
                "M" | "L" => {
                    from = point();
                    see(from[0], from[1]);
                }
                "C" => {
                    let [a, b, to] = [point(), point(), point()];
                    for t in (0..=64).map(|t| t as f32 / 64.0) {
                        let u = 1.0 - t;
                        let on = |c: usize| {
                            u * u * u * from[c]
                                + 3.0 * u * t * (u * a[c] + t * b[c])
                                + t * t * t * to[c]
                        };
                        see(on(0), on(1));
                    }
                    from = to;
                }
                _ => {}
            }
        }
    }
    all
}

/// Every icon of core's, whole and with lines as wide at each size.
#[test]
fn icons_are_as_core_draws_them() {
    let Some(file) = std::env::var_os("PRISMATA_ICONS") else {
        println!("icons: nothing here to compare with, so nothing is compared");
        return;
    };
    let Some(mut bench) = Bench::new() else {
        return;
    };
    let all: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    let grid = all["grid"]["size"].as_f64().unwrap() as f32;
    let icons = all["icons"].as_object().unwrap();
    let across = 34;
    let room = 48.0;
    let scale = 1.0;
    let size = Size {
        width: across as f32 * room,
        height: icons.len().div_ceil(across) as f32 * room,
        scale,
    };
    for side in [16.0, 24.0, 32.0] {
        let line = all["grid"]["strokeWidth"].as_f64().unwrap() as f32;
        let mut content = Content::default();
        let mut places = Vec::new();
        for (at, (name, icon)) in icons.iter().enumerate() {
            let part = |of: &str| icon[of].as_str().unwrap_or("");
            let read = Icon::read(part("stroke"), part("fill"), grid);
            let read = read.unwrap_or_else(|| panic!("{name} cannot be read"));
            let (x, y) = ((at % across) as f32 * room, (at / across) as f32 * room);
            let rect = Rect::new(x + 8.0, y + 8.0, side, side);
            content.marks.push(Mark::Icon {
                icon: Arc::new(read),
                at: rect,
                line,
                ink: BLACK,
            });
            places.push((name, icon, x, y, rect));
        }
        let white = solid(Rect::new(0.0, 0.0, size.width, size.height), WHITE);
        let drawn = bench.draw(size, &[white, content.into()]);
        let mut worst = (0.0f32, String::new());
        for (name, icon, x, y, rect) in places {
            let cell = [x, y, x + room, y + room].map(|n| n as usize);
            let ink = inked(&drawn, 255.0, cell);
            let ink = ink.unwrap_or_else(|| panic!("{name} has no ink"));
            let lines = icon["stroke"].as_str().is_some_and(|s| !s.is_empty());
            let areas = icon["fill"].as_str().is_some_and(|s| !s.is_empty());
            let extent = reach(icon);
            for (edge, ink) in ink.into_iter().enumerate() {
                let extent = extent[edge];
                let from = if edge % 2 == 0 { rect.x } else { rect.y };
                let path = from + extent * side / grid;
                let out = if edge < 2 { -1.0 } else { 1.0 };
                let mut far = (ink as f32 - path) * out - if lines { line / 2.0 } else { 0.0 };
                if lines && areas {
                    // Whichever of the two reaches furthest.
                    far = far.max(0.0).min((far + line / 2.0).abs());
                }
                if far.abs() > worst.0 {
                    worst = (far.abs(), format!("{name}, edge {edge}"));
                }
            }
        }
        println!(
            "icons: {} at {side} pt, the furthest {:.2} off: {}",
            icons.len(),
            worst.0,
            worst.1
        );
        assert!(worst.0 < 1.0, "{worst:?} at {side}");
    }
}

/// Letters that are pictures keep their colours. Only a system has such a font.
#[test]
fn emoji_keep_their_colours() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    bench.fonts = Fonts::new();
    let words = bench.words("😀", (50.0, 30.0), 2.0, BLACK);
    let there = words.marks.iter().any(|mark| match mark {
        Mark::Letters { run, .. } => run.glyphs.iter().any(|g| g.id != 0),
        Mark::Icon { .. } => false,
    });
    if !there {
        println!("content: this system has no emoji");
        return;
    }
    // Windows' are painted with gradients, which each renderer steps through in its own way:
    // 4 levels apart, on 27 December 2026.
    let drawn = bench.draw_within(6.0, SIZE, &[ground(WHITE), words.into()]);
    let yellow = drawn.rgb.iter().filter(|p| p[0] > 200.0 && p[2] < 120.0);
    let yellow = yellow.count();
    println!("content: a face of {yellow} yellow pixels");
    if cfg!(target_os = "macos") {
        assert!(yellow > 200, "{yellow}");
    }
}
