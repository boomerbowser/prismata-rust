//! F-10's done-when: text stands where it stood, in three scripts at five
//! scale factors.
//!
//! Each case is kept twice in `golden/`: as the place of every glyph, which
//! says what moved, and as a picture, which shows that the faces, their weights
//! and those places make the words. To keep new ones after a change that was
//! meant: `PRISMATA_BLESS=1 cargo test -p prismata-text --test golden`, and look
//! at every picture.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a test may fail loudly"
)]

mod common;

use std::fmt::Write as _;
use std::path::PathBuf;

use prismata_text::{Fonts, Room, Run, Setting, Step, Style, Type};

const SCALES: [f64; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];
/// How wide the text is, and the room around it, in points.
const WIDE: f64 = 280.0;
const AROUND: f64 = 8.0;

struct Script {
    name: &'static str,
    right_to_left: bool,
    language: &'static str,
    heading: &'static str,
    label: &'static str,
    body: &'static str,
    caption: &'static str,
}

const SCRIPTS: [Script; 3] = [
    Script {
        name: "latin",
        right_to_left: false,
        language: "en",
        heading: "Handgloves",
        label: "Save changes",
        body: "Settings, Wi-Fi & Bluetooth: illegible? It was the 14th — £12,450.75 (net).",
        caption: "Updated 0123456789 seconds ago",
    },
    Script {
        name: "arabic",
        right_to_left: true,
        language: "ar",
        heading: "الإعدادات",
        label: "حفظ التغييرات",
        body: "مرحبا بالعالم، هذا نص عربي للاختبار (Wi-Fi) تم حفظ التغييرات بنجاح.",
        caption: "الإعدادات والخصوصية — ١٢٣ 0123",
    },
    Script {
        name: "japanese",
        right_to_left: false,
        language: "ja",
        heading: "設定とプライバシー",
        label: "変更を保存",
        body: "永遠の鷹、議論、驚く「日本語」の文章、（テスト）！変更を保存しました。",
        caption: "設定：Prismata 0123",
    },
];

/// Everything of a script, one under the other, and how tall it is in points.
fn set(fonts: &Fonts, script: &Script, scale: f64) -> (Vec<Run>, f64) {
    let setting = Setting {
        right_to_left: script.right_to_left,
        language: Some(script.language),
        ..Setting::default()
    };
    let mut runs = Vec::new();
    let mut down = AROUND;
    for (step, words) in [
        (Step::Heading, script.heading),
        (Step::Label, script.label),
        (Step::Body, script.body),
        (Step::Caption, script.caption),
    ] {
        let style = Style::new(Type::of(step), &setting);
        let block = fonts.block(words, &style, Room::Within(WIDE));
        runs.extend(fonts.runs(&block, (AROUND, down), scale));
        down += block.height();
    }
    (runs, down + AROUND)
}

fn golden(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("golden")
        .join(name)
}

fn blessed() -> bool {
    std::env::var_os("PRISMATA_BLESS").is_some()
}

/// A run to a line: the face and its place on the font's scales, the size, and
/// each glyph with where it stands.
fn written(fonts: &Fonts, runs: &[Run]) -> String {
    let mut out = String::new();
    for run in runs {
        let face = fonts.face(run.face).unwrap();
        write!(out, "face {} {:?}", run.face.0, face.coords()).unwrap();
        write!(out, " size {} |", run.size).unwrap();
        for g in &run.glyphs {
            write!(out, " {} {:.2} {:.2}", g.id, g.x, g.y).unwrap();
        }
        out.push('\n');
    }
    out
}

/// Whether two writings say the same, to a fiftieth of a pixel.
fn agree(a: &str, b: &str) -> Result<(), String> {
    let (one, other): (Vec<_>, Vec<_>) = (
        a.split_whitespace().collect(),
        b.split_whitespace().collect(),
    );
    if one.len() != other.len() {
        return Err(format!("{} words, not {}", other.len(), one.len()));
    }
    for (a, b) in one.iter().zip(&other) {
        let near = match (a.parse::<f64>(), b.parse::<f64>()) {
            (Ok(a), Ok(b)) => (a - b).abs() <= 0.021,
            _ => a == b,
        };
        if !near {
            return Err(format!("{b}, not {a}"));
        }
    }
    Ok(())
}

/// Black on white, one byte to a pixel.
struct Picture {
    width: u32,
    height: u32,
    ink: Vec<u8>,
}

fn drawn(fonts: &Fonts, runs: &[Run], tall: f64, scale: f64) -> Picture {
    use vello_cpu::{Glyph, Pixmap, RenderContext, Resources, color::palette::css, kurbo};
    let wide = ((WIDE + 2.0 * AROUND) * scale).ceil() as u16;
    let tall = (tall * scale).ceil() as u16;
    let mut context = RenderContext::new(wide, tall);
    let mut resources = Resources::new();
    context.set_paint(css::WHITE);
    context.fill_rect(&kurbo::Rect::new(0.0, 0.0, wide.into(), tall.into()));
    context.set_paint(css::BLACK);
    for run in runs {
        let face = fonts.face(run.face).unwrap();
        let _ = context
            .glyph_run(&mut resources, face.data())
            .font_size(run.size)
            .hint(false)
            .normalized_coords(face.coords())
            .fill_glyphs(run.glyphs.iter().map(|g| Glyph {
                id: g.id,
                x: g.x,
                y: g.y,
            }));
    }
    context.flush();
    let mut target = Pixmap::new(wide, tall);
    context.render(&mut target, &mut resources);
    Picture {
        width: wide.into(),
        height: tall.into(),
        ink: target.data().iter().map(|p| p.g).collect(),
    }
}

impl Picture {
    fn keep(&self, path: &PathBuf) {
        let file = std::fs::File::create(path).unwrap();
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_compression(png::Compression::High);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&self.ink).unwrap();
    }

    fn read(path: &PathBuf) -> Self {
        let file = std::io::BufReader::new(std::fs::File::open(path).unwrap());
        let mut reader = png::Decoder::new(file).read_info().unwrap();
        let mut ink = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut ink).unwrap();
        ink.truncate(info.buffer_size());
        Self {
            width: info.width,
            height: info.height,
            ink,
        }
    }

    /// How far the two are apart where they are furthest, in levels of 255.
    fn apart(&self, other: &Self) -> u8 {
        assert_eq!((self.width, self.height), (other.width, other.height));
        let pairs = self.ink.iter().zip(&other.ink);
        pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
    }
}

#[test]
fn text_stands_where_it_stood_in_three_scripts_at_five_scales() {
    let mut wrong = Vec::new();
    for script in &SCRIPTS {
        for scale in SCALES {
            // From new, so that the faces have the same numbers in each.
            let fonts = common::fonts();
            let name = format!("{}-{}", script.name, (scale * 100.0) as u32);
            let (runs, tall) = set(&fonts, script, scale);
            for g in runs.iter().flat_map(|r| &r.glyphs) {
                assert_ne!(g.id, 0, "{name}: a letter no face has");
            }
            let writing = written(&fonts, &runs);
            let picture = drawn(&fonts, &runs, tall, scale);
            let (places, png) = (
                golden(&format!("{name}.txt")),
                golden(&format!("{name}.png")),
            );
            if blessed() {
                std::fs::write(&places, &writing).unwrap();
                picture.keep(&png);
                continue;
            }
            if let Err(e) = agree(&std::fs::read_to_string(&places).unwrap(), &writing) {
                wrong.push(format!("{name}: {e}"));
            }
            // Another processor rounds an edge pixel a level or two apart.
            let apart = Picture::read(&png).apart(&picture);
            if apart > 3 {
                wrong.push(format!("{name}: {apart} levels apart"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_golden_set_sees_a_weight_a_place_and_a_missing_letter() {
    if blessed() {
        return;
    }
    let fonts = common::fonts();
    let (mut runs, tall) = set(&fonts, &SCRIPTS[0], 1.25);
    let kept = std::fs::read_to_string(golden("latin-125.txt")).unwrap();
    let picture = Picture::read(&golden("latin-125.png"));
    assert_eq!(agree(&kept, &written(&fonts, &runs)), Ok(()));

    let before = runs.clone();
    runs[0].glyphs[3].x += 0.05;
    assert!(agree(&kept, &written(&fonts, &runs)).is_err(), "a place");
    runs.clone_from(&before);
    runs[0].face = runs[2].face;
    assert!(agree(&kept, &written(&fonts, &runs)).is_err(), "a weight");
    assert!(drawn(&fonts, &runs, tall, 1.25).apart(&picture) > 100);
    runs.clone_from(&before);
    runs[0].glyphs.pop();
    assert!(agree(&kept, &written(&fonts, &runs)).is_err(), "a letter");
}
