//! How long a picture takes while something on it moves (design 02 §8), at the size and in
//! the scenes of S-04 §5. It is run by hand, in release mode, and asserts nothing:
//!
//! ```text
//! cargo test --release -p prismata-render --test time -- --ignored --nocapture
//! ```
#![allow(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    reason = "a measurement: it may panic, and says what it saw"
)]
#![allow(dead_code, reason = "it reads no picture back")]

mod gpu;

use std::time::{Duration, Instant};

use gpu::device;
use prismata_core::preferences::{Overlay, Preferences};
use prismata_render::compositor::{Compositor, Size};
use prismata_render::content::Content;
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Paint, Rect};
use prismata_render::wgpu;
use prismata_text::{Fonts, Room, Setting, Step, Style, Type};

const SIZE: Size = Size {
    width: 1512.0,
    height: 982.0,
    scale: 2.0,
};

struct Stage {
    look: Look,
    fonts: Fonts,
}

impl Stage {
    fn plate(&self, material: Material, at: [f32; 4], radius: f32) -> Paint {
        let [x, y, width, height] = at;
        let rect = Rect::new(x, y, width, height);
        self.look.plate(material, rect, radius).into()
    }

    fn words(&self, text: &str, x: f32, y: f32) -> Paint {
        let style = Style::new(Type::of(Step::Body), &Setting::default());
        let block = self.fonts.block(text, &style, Room::Within(400.0));
        let runs = self
            .fonts
            .runs(&block, (x.into(), y.into()), SIZE.scale.into());
        let mut content = Content::default();
        content.write(&self.fonts, runs, self.look.text());
        content.into()
    }

    fn ground(&self) -> Paint {
        self.plate(Material::Plastic, [0.0, 0.0, SIZE.width, SIZE.height], 0.0)
    }

    /// Nine Resin cards that scroll by `by` under a Frost bar.
    fn list(&self, by: f32) -> Vec<Paint> {
        let mut all = vec![self.ground()];
        for n in 0..9u16 {
            let y = f32::from(n) * 116.0 + 90.0 - by;
            all.push(self.plate(Material::Resin, [300.0, y, 900.0, 96.0], 24.0));
            all.push(self.words("Revenue grew across every region.", 330.0, y + 30.0));
        }
        all.push(self.plate(Material::Frost, [24.0, 16.0, 1464.0, 64.0], 32.0));
        all.push(self.words("Reports", 60.0, 36.0));
        all
    }

    /// An application with a side bar, a panel and two cards. One card moves.
    fn page(&self, by: f32) -> Vec<Paint> {
        vec![
            self.ground(),
            self.plate(Material::Frost, [24.0, 24.0, 280.0, 934.0], 28.0),
            self.words("Overview", 60.0, 60.0),
            self.plate(Material::Frost, [328.0, 24.0, 1160.0, 934.0], 28.0),
            self.plate(Material::Haze, [360.0, 60.0, 540.0, 400.0], 20.0),
            self.words("Quarterly report", 390.0, 90.0),
            self.plate(Material::Haze, [360.0, 500.0 - by, 540.0, 300.0], 20.0),
            self.words("Notes from each team", 390.0, 530.0 - by),
        ]
    }

    /// A dialog over Glimmer, in which a word changes.
    fn dialog(&self, by: f32) -> Vec<Paint> {
        let mut all = self.page(0.0);
        let whole = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
        let (glimmer, opacity) = self.look.overlay(Overlay::Glimmer, whole);
        all.push(Paint::Group {
            opacity,
            of: vec![glimmer.into()],
        });
        let at = Rect::new(506.0, 380.0, 500.0, 220.0);
        all.push(self.look.dialog(at, 28.0).into());
        all.push(self.words(&format!("{by} of the pages are sent"), 540.0, 420.0));
        all
    }
}

/// What it is, and what is painted once it has moved this far.
type Scene<'a> = (&'a str, &'a dyn Fn(f32) -> Vec<Paint>);

#[test]
#[ignore = "a measurement"]
fn how_long_a_picture_takes() {
    let Some((device, queue, name)) = device() else {
        println!("time: no graphics processor here");
        return;
    };
    println!("time: on {name}");
    let stage = Stage {
        look: Look::new(&Preferences::defaults(), false).unwrap(),
        fonts: Fonts::bundled(),
    };
    let scenes: [Scene<'_>; 3] = [
        ("nine Resin cards scroll under a Frost bar", &|by| {
            stage.list(by)
        }),
        ("a Haze card moves in an application", &|by| stage.page(by)),
        ("a word changes in a dialog over Glimmer", &|by| {
            stage.dialog(by)
        }),
    ];
    for (what, scene) in scenes {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let mut compositor = Compositor::new(&device, &queue, format);
        let mut took: Vec<Duration> = Vec::new();
        for frame in 0..130u16 {
            // Whole pixels and parts of them, as a scroll that slows down has.
            let paints = scene(f32::from(frame) * 0.7);
            let from = Instant::now();
            compositor.draw(SIZE, &paints);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            if frame >= 10 {
                took.push(from.elapsed());
            }
        }
        took.sort();
        let at = |part: usize| took[took.len() * part / 100].as_secs_f64() * 1000.0;
        println!(
            "time: {:5.2} ms, slowest twentieth {:5.2}: {what}",
            at(50),
            at(95)
        );
    }
}
