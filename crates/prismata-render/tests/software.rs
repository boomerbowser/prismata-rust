//! Pictures without a graphics processor, beside the same pictures with one.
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

use std::time::Instant;

use gpu::{device, read};
use prismata_core::preferences::{PaletteChoice, Preferences};
use prismata_render::compositor::{Compositor, Letters, Size};
use prismata_render::content::Content;
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Clip, Fill, Paint, Plate, Rect};
use prismata_render::software::Software;
use prismata_render::wgpu;
use prismata_text::{Fonts, Room, Setting, Step, Style, Type};

const SIZE: Size = Size {
    width: 260.0,
    height: 180.0,
    scale: 2.0,
};

fn look(palette: &str, dark: bool) -> Look {
    let preferences = Preferences {
        palette: PaletteChoice::Named(palette.to_owned()),
        ..Preferences::defaults()
    };
    Look::new(&preferences, dark).unwrap()
}

/// One that shows what is behind it as it is.
fn clear(look: &Look, material: Material, rect: Rect, radius: f32) -> Plate {
    Plate {
        glass: None,
        ..look.plate(material, rect, radius)
    }
}

fn words(fonts: &Fonts, look: &Look, text: &str, at: (f64, f64), scale: f32) -> Content {
    let style = Style::new(Type::of(Step::Body), &Setting::default());
    let block = fonts.block(text, &style, Room::Widest);
    let mut content = Content::default();
    content.write(fonts, fonts.runs(&block, at, scale.into()), look.text());
    content
}

/// Everything there is on one picture: each material in each way it can be cut off, faded,
/// round and beside a pixel's edge.
fn everything(fonts: &Fonts, look: &Look, size: Size, by: f32) -> Vec<Paint> {
    let all = Rect::new(0.0, 0.0, size.width, size.height);
    let mut paints: Vec<Paint> = vec![look.plate(Material::Plastic, all, 0.0).into()];
    // Longer than its corners are felt, so its shadow is drawn from a shorter one's.
    let long = Rect::new(8.0 + by, 6.0, 244.0, 168.0);
    paints.push(clear(look, Material::Haze, long, 4.0).into());
    let frost = clear(
        look,
        Material::Frost,
        Rect::new(12.0 + by, 14.0, 110.0, 90.3),
        24.0,
    );
    let haze = clear(
        look,
        Material::Haze,
        Rect::new(24.0, 30.0 + by, 80.0, 50.0),
        14.0,
    );
    let mut resin = clear(
        look,
        Material::Resin,
        Rect::new(130.0, 20.0 + by, 110.0, 44.0),
        22.0,
    );
    // Core's own light within an edge has no spread. The shader knows of one.
    for shadow in resin.shadows.iter_mut().filter(|s| s.inner) {
        shadow.spread = 2.0;
    }
    paints.extend([frost.into(), haze.into(), resin.clone().into()]);
    paints.push(words(fonts, look, "Tea for two", (40.0, 44.0), size.scale).into());
    resin.rect = Rect::new(140.0, 84.0, 100.0, 70.0);
    resin.clip = Some(Clip {
        rect: Rect::new(150.0, 70.0, 80.0, 70.0),
        radius: 18.0,
    });
    let stone = clear(
        look,
        Material::Stone,
        Rect::new(20.0, 120.0, 90.0, 40.0),
        0.0,
    );
    let mut faded = words(fonts, look, "Faded", (30.0, 128.0), size.scale);
    faded.clip = resin.clip.map(|_| Clip {
        rect: Rect::new(28.0, 124.0, 40.0, 40.0),
        radius: 8.0,
    });
    paints.push(resin.into());
    paints.push(Paint::Group {
        opacity: 0.6,
        of: vec![stone.into(), faded.into()],
    });
    paints
}

/// The furthest that two pictures are apart, and how far on average.
fn apart(software: &[u8], graphics: &gpu::Picture) -> (f32, f32) {
    let ours = software.as_chunks::<4>().0;
    assert_eq!(ours.len(), graphics.width * graphics.height);
    let pairs = ours.iter().zip(&graphics.rgb);
    let all = pairs.flat_map(|(a, b)| (0..3).map(move |c| (f32::from(a[c]) - b[c]).abs()));
    let (most, sum) = all.fold((0.0f32, 0.0), |(m, s), far| (m.max(far), s + far));
    (most, sum / (ours.len() * 3) as f32)
}

/// How far the two may be apart on average, in levels of 255. It was 0.21 on a Mac on
/// 28 December 2026. Windows is tested on graphics that are imitated, which round in a way of
/// their own: 0.36 there, and less than half a level is rounding.
const MEAN: f32 = if cfg!(windows) { 0.5 } else { 0.3 };

/// The arithmetic is the shader's. The graphics round after each thing that is laid, and
/// this rounds once.
#[test]
fn it_is_the_picture_that_the_graphics_draw() {
    let Some((device, queue, name)) = device() else {
        println!("software: no graphics processor here to compare with");
        return;
    };
    println!("software: beside {name}");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    // Vello's two renderers are compared in tests/content.rs, and not here.
    let mut compositor = Compositor::new(&device, &queue, format).with_letters(Letters::Software);
    let fonts = Fonts::bundled();
    for (palette, dark) in [("prism", false), ("prism", true), ("ember", false)] {
        let look = look(palette, dark);
        for scale in [1.0, 1.5, 2.0] {
            let size = Size { scale, ..SIZE };
            for by in [0.0, 0.37] {
                let paints = everything(&fonts, &look, size, by);
                compositor.empty();
                let theirs = compositor.draw(size, &paints).clone();
                let theirs = read(&device, &queue, &theirs);
                let mut software = Software::default();
                let first = apart(software.draw(size, &paints), &theirs);
                // Without its ground every pixel is another, and the shadows are kept.
                software.draw(size, &paints[1..]);
                let kept = apart(software.draw(size, &paints), &theirs);
                println!("software: {palette} {dark} at {scale} by {by}: {first:?}, {kept:?}");
                assert_eq!(software.trouble(), None);
                for far in [first, kept] {
                    assert!(far.0 <= 3.0 && far.1 < MEAN, "{far:?}");
                }
            }
        }
    }
}

/// Whether two pictures are the same, but for how a kept shadow is rounded.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| a.abs_diff(*b) <= 1)
}

/// Only what changed is drawn again, and then the picture is what it is drawn whole.
#[test]
fn only_what_changed_is_drawn_again() {
    let fonts = Fonts::bundled();
    let look = look("prism", false);
    let mut software = Software::default();
    let whole = |paints: &[Paint]| Software::default().draw(SIZE, paints).to_vec();
    let mut paints = everything(&fonts, &look, SIZE, 0.0);
    assert!(same(software.draw(SIZE, &paints), &whole(&paints)));
    let part = software.changed().unwrap();
    assert_eq!(
        (part.left, part.top, part.right, part.foot),
        (0, 0, 520, 360)
    );
    assert_eq!(software.words(), 2);
    for _ in 0..3 {
        software.draw(SIZE, &paints);
        assert_eq!((software.changed(), software.words()), (None, 0));
    }
    // One thing at a time, from the lowest up: what it is, where it is, and that it is.
    for at in 1..paints.len() {
        let was = paints[at].clone();
        match &mut paints[at] {
            Paint::Plate(plate) => plate.rect.x += 70.5,
            Paint::Content(content) => content.marks.clear(),
            Paint::Group { opacity, .. } => *opacity = 0.9,
        }
        for _ in 0..2 {
            assert!(same(software.draw(SIZE, &paints), &whole(&paints)), "{at}");
        }
        let gone = paints.remove(at);
        assert!(
            same(software.draw(SIZE, &paints), &whole(&paints)),
            "{at} is gone"
        );
        let part = software.changed();
        let bare = matches!(&gone, Paint::Content(c) if c.marks.is_empty());
        assert_eq!(part.is_none(), bare, "{at}");
        assert!(part.is_none_or(|p| (p.right - p.left) * (p.foot - p.top) < 520 * 360));
        paints.insert(at, was);
        software.draw(SIZE, &paints);
    }
    let larger = Size {
        width: 300.0,
        ..SIZE
    };
    let expected = Software::default().draw(larger, &paints).to_vec();
    assert!(same(software.draw(larger, &paints), &expected));
}

/// It is asked for nothing that can end an application.
#[test]
fn no_plate_is_too_odd() {
    let look = look("prism", false);
    let mut software = Software::default();
    for rect in [
        Rect::new(-50.0, -50.0, 80.0, 80.0),
        Rect::new(1.0e6, 0.0, 10.0, 10.0),
        Rect::new(10.0, 10.0, 0.0, 40.0),
        Rect::new(10.0, 10.0, 0.4, 0.4),
        Rect::new(-1.0e5, -1.0e5, 3.0e5, 3.0e5),
        Rect::new(f32::NAN, 0.0, 10.0, 10.0),
    ] {
        for material in Material::ALL {
            let mut plate = clear(&look, material, rect, 999.0);
            software.draw(SIZE, &[plate.clone().into()]);
            plate.fills = vec![Fill::Linear {
                from: [0.0; 2],
                to: [0.0; 2],
                stops: Vec::new(),
            }];
            software.draw(SIZE, &[plate.into()]);
        }
    }
    let none = Size { width: 0.0, ..SIZE };
    software.draw(none, &[]);
}

/// How long a picture takes at the size of a window. It is run by hand, in release mode.
#[test]
#[ignore = "a measurement"]
fn how_long_a_picture_takes() {
    let size = Size {
        width: 1512.0,
        height: 982.0,
        scale: 2.0,
    };
    let look = look("prism", false);
    let scene = |by: f32| {
        let all = Rect::new(0.0, 0.0, size.width, size.height);
        let mut paints: Vec<Paint> = vec![look.plate(Material::Plastic, all, 0.0).into()];
        paints.extend((0..9u16).map(|n| {
            let card = Rect::new(300.0, f32::from(n) * 116.0 + 90.0 - by, 900.0, 96.0);
            clear(&look, Material::Resin, card, 24.0).into()
        }));
        let bar = Rect::new(24.0, 16.0, 1464.0, 64.0);
        paints.push(clear(&look, Material::Frost, bar, 32.0).into());
        paints
    };
    let mut software = Software::default();
    let mut time = |what: &str, paints: Vec<Paint>| {
        let from = Instant::now();
        software.draw(size, &paints);
        println!(
            "software: {:6.1} ms: {what}",
            from.elapsed().as_secs_f64() * 1000.0
        );
    };
    time("the first picture", scene(0.0));
    for by in [3.0, 6.0, 9.0] {
        time("nine cards scroll", scene(by));
    }
    let mut paints = scene(9.0);
    paints[5] = clear(
        &look,
        Material::Resin,
        Rect::new(300.0, 545.0, 900.0, 96.0),
        28.0,
    )
    .into();
    time("one card changes", paints);
}
