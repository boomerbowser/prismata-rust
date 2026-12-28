//! The baseline's boards drawn here, against core's pictures of them. The materials
//! and the overlays have the library's own values. What stands on them, a button's
//! pad for one, has the builder's until the components draw it.
//!
//! `PRISMATA_BOARDS` names the file of `tools/boards.mjs`, and `PRISMATA_PICTURES` the
//! folder of core's pictures. `PRISMATA_DRAWN` names one to write ours into.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss,
    reason = "a test: it may panic, and says what it saw"
)]
#![allow(dead_code, reason = "the values' test uses the rest of `common`")]

mod common;
mod gpu;

use std::path::Path;

use common::Board;
use gpu::{Picture, device, read};
use prismata_render::compositor::{Compositor, Made, Size};
use prismata_render::plate::{Paint, Rect};
use prismata_render::wgpu;
use prismata_text::Fonts;

const SCALE: f32 = 2.0;
/// A difference is the mean over cells of this many points.
const CELL: f32 = 4.0;
/// How far in from a plate's edge its rim is.
const OUTER: f32 = 10.0;

/// The mean over all regions, in levels of 255: 0.37 when this was written.
const REACHED_MEAN: f32 = 0.5;
/// The worst region: 1.06.
const REACHED_WORST: f32 = 1.4;
/// The same where words lie beneath: 0.48 and 1.64. Letters that are half a pixel away
/// count here, too.
const UNDER_MEAN: f32 = 0.6;
const UNDER_WORST: f32 = 2.0;

fn read_png(path: &Path) -> Picture {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    let mut buffer = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buffer).unwrap();
    let each = info.color_type.samples();
    Picture {
        width: info.width as usize,
        height: info.height as usize,
        rgb: buffer
            .chunks_exact(each)
            .map(|p| std::array::from_fn(|c| f32::from(p[c])))
            .collect(),
    }
}

fn write_png(path: &Path, picture: &Picture) {
    let file = std::fs::File::create(path).unwrap();
    let mut encoder = png::Encoder::new(file, picture.width as u32, picture.height as u32);
    encoder.set_color(png::ColorType::Rgb);
    let bytes: Vec<u8> = picture.rgb.iter().flatten().map(|v| *v as u8).collect();
    encoder
        .write_header()
        .unwrap()
        .write_image_data(&bytes)
        .unwrap();
}

/// What a board is painted with, and the plates that are the library's.
fn paints(board: &Board, fonts: Option<&Fonts>) -> Vec<Paint> {
    let ours = common::ours(board);
    let shapes = board.shapes.iter().zip(ours);
    let paints = shapes
        .filter(|(shape, _)| !shape.left_out || (fonts.is_some() && shape.words.is_some()))
        .map(|(shape, ours)| match ours {
            _ if shape.left_out => {
                let words = shape.words.as_ref().unwrap();
                let mut content = words.content(fonts.unwrap(), SCALE);
                content.clip = shape.plate.clip;
                content.into()
            }
            Some((plate, opacity)) if opacity < 1.0 => Paint::Group {
                opacity,
                of: vec![plate.into()],
            },
            Some((plate, _)) => {
                // The builder lays Frost's grain on as a plate of its own, which follows.
                let mut plate = plate;
                plate.grain = 0.0;
                plate.clip = shape.plate.clip;
                plate.into()
            }
            None => shape.paint(shape.plate.clone()),
        });
    paints.collect()
}

fn inside(rect: Rect, radius: f32, x: f32, y: f32) -> f32 {
    let (hw, hh) = (rect.width / 2.0, rect.height / 2.0);
    let (cx, cy) = ((x - rect.x - hw).abs(), (y - rect.y - hh).abs());
    let (qx, qy) = (cx - hw + radius, cy - hh + radius);
    radius - qx.max(0.0).hypot(qy.max(0.0)) - qx.max(qy).min(0.0)
}

/// Where a word is seen, or something that is not drawn (`all` false: only that), through
/// each glass that lies over it as well.
fn words(board: &Board, all: bool) -> Vec<Rect> {
    let mut reach: Vec<Rect> = Vec::new();
    for shape in &board.shapes {
        let plate = &shape.plate;
        if shape.left_out && (all || shape.words.is_none()) {
            reach.push(plate.rect);
        } else if let Some(glass) = plate.glass {
            let by = 3.2 * glass.sigma + glass.bend.strength;
            let under = reach.iter().map(|word| word.within(plate.rect));
            let under = under.filter(|w| w.width > 0.0 && w.height > 0.0);
            let through: Vec<Rect> = under.map(|w| w.grown(by).within(plate.rect)).collect();
            reach.extend(through);
        }
    }
    reach
}

/// For each cell: which shape is on top all over it, and whether that is near its edge.
fn regions(board: &Board, under_words: bool) -> Vec<Option<(usize, bool)>> {
    let across = (board.size[0] / CELL) as usize;
    let down = (board.size[1] / CELL) as usize;
    let (words, unseen) = (words(board, true), words(board, false));
    let on_top = |x: f32, y: f32| {
        let any = |of: &[Rect]| of.iter().any(|w| inside(*w, 0.0, x, y) >= 0.0);
        if any(&unseen) || any(&words) != under_words {
            return None;
        }
        let mut top = None;
        for (at, shape) in board.shapes.iter().enumerate() {
            let plate = &shape.plate;
            if plate
                .clip
                .is_some_and(|c| inside(c.rect, c.radius, x, y) < 0.0)
            {
                continue;
            }
            let deep = inside(plate.rect, plate.radius, x, y);
            // Words are left out, with the room they stand in.
            if deep > 0.0 && shape.name != "Grain" {
                top = Some((at, deep < OUTER, shape.left_out));
            }
        }
        top
    };
    let mut all = Vec::new();
    for row in 0..down {
        for column in 0..across {
            let (x, y) = (column as f32 * CELL, row as f32 * CELL);
            let near = CELL * 0.99;
            let first = on_top(x + 0.02, y + 0.02);
            let same = [(near, 0.02), (0.02, near), (near, near), (2.0, 2.0)]
                .iter()
                .all(|(dx, dy)| on_top(x + dx, y + dy).map(|t| t.0) == first.map(|t| t.0));
            all.push(first.filter(|t| same && !t.2).map(|t| (t.0, t.1)));
        }
    }
    all
}

/// The mean over a region's cells of how far the two are apart, in the worst channel.
fn differences(
    board: &Board,
    ours: &Picture,
    theirs: &Picture,
    under_words: bool,
) -> Vec<(String, f32, usize)> {
    assert_eq!(
        (ours.width, ours.height),
        (theirs.width, theirs.height),
        "{}",
        board.name
    );
    let side = (CELL * SCALE) as usize;
    let across = (board.size[0] / CELL) as usize;
    let mut sums: std::collections::BTreeMap<(usize, bool), ([f32; 3], usize)> =
        std::collections::BTreeMap::new();
    for (cell, region) in regions(board, under_words).into_iter().enumerate() {
        let Some(region) = region else { continue };
        let (x, y) = (cell % across * side, cell / across * side);
        let mean = |p: &Picture| {
            let mut sum = [0.0f32; 3];
            for row in 0..side {
                for column in 0..side {
                    let at = p.rgb[(y + row) * p.width + x + column];
                    (0..3).for_each(|c| sum[c] += at[c]);
                }
            }
            sum.map(|s| s / (side * side) as f32)
        };
        let (a, b) = (mean(ours), mean(theirs));
        let entry = sums.entry(region).or_default();
        (0..3).for_each(|c| entry.0[c] += (a[c] - b[c]).abs());
        entry.1 += 1;
    }
    let named = sums.into_iter().filter(|(_, (_, cells))| *cells >= 4);
    named
        .map(|((shape, edge), (sum, cells))| {
            let worst = sum.iter().fold(0.0f32, |w, s| w.max(s / cells as f32));
            let part = if edge { "edge" } else { "inside" };
            (format!("{} {part}", board.shapes[shape].name), worst, cells)
        })
        .collect()
}

/// Says how far the regions are apart, and gives the mean. The worst is then the first.
fn say(which: &str, all: &mut [(String, (String, f32, usize))]) -> f32 {
    let count = |under: f32| all.iter().filter(|(_, d)| d.1 <= under).count();
    let mean = all.iter().map(|(_, d)| d.1).sum::<f32>() / all.len() as f32;
    println!(
        "pictures: {which}{} regions, mean {mean:.2}, {} within 0.5, {} within 1, {} within 1.5",
        all.len(),
        count(0.5),
        count(1.0),
        count(1.5)
    );
    all.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    for (board, (region, by, cells)) in all.iter().take(8) {
        println!("pictures:   {by:.2} {board} / {region} ({cells} cells)");
    }
    mean
}

fn say_words(all: &mut [Ink]) {
    let far = |i: &Ink| i.off[0].abs().max(i.off[1].abs());
    all.sort_by(|a, b| far(b).total_cmp(&far(a)));
    let middle = |of: &dyn Fn(&Ink) -> f32| {
        let mut all: Vec<f32> = all.iter().map(of).collect();
        all.sort_by(f32::total_cmp);
        [all[0], all[all.len() / 2], all[all.len() - 1]]
    };
    println!(
        "pictures: {} words; least, middle and most: right {:.2?} px, down {:.2?} px, ink {:.2?}, crispness {:.2?}",
        all.len(),
        middle(&|i| i.off[0]),
        middle(&|i| i.off[1]),
        middle(&|i| i.much),
        middle(&|i| i.crisp)
    );
    for i in all.iter().take(14) {
        println!(
            "pictures:   right {:.2}, down {:.2}, ink {:.2}, crispness {:.2} {}",
            i.off[0], i.off[1], i.much, i.crisp, i.words
        );
    }
}

/// How a word here is beside the baseline's.
#[derive(Debug)]
struct Ink {
    words: String,
    /// Sketch sets words whose letters have no space of their own between them without the
    /// typeface's kerning, and in two of them that adds up (`docs/export-needs.md`).
    /// Its baselines are on whole points, so a heading's is a pixel lower at 2x.
    unkerned: bool,
    /// How far to the right and down it lies, in pixels.
    off: [f32; 2],
    /// How much ink it has, as a part of theirs.
    much: f32,
    /// The same of the ink's squares: a blurred letter has as much ink and less of this.
    crisp: f32,
}

/// Reads the ink of every word that nothing lies on. `bare` is the board without words.
fn inks(board: &Board, bare: &Picture, ours: &Picture, theirs: &Picture) -> Vec<Ink> {
    let mut all = Vec::new();
    for (at, shape) in board.shapes.iter().enumerate() {
        let Some(words) = &shape.words else { continue };
        let covers = |over: &common::Shape| {
            let part = words.rect.within(over.plate.rect);
            !over.left_out && part.width > 0.0 && part.height > 0.0
        };
        if shape.plate.clip.is_some() || board.shapes[at + 1..].iter().any(covers) {
            continue;
        }
        let rect = words.rect.grown(2.0);
        let sides = [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height];
        let [left, top, right, foot] = sides.map(|s| (s.max(0.0) * SCALE) as usize);
        let read = |p: &Picture| {
            let (mut sum, mut squares, mut x, mut y) = (0.0f64, 0.0, 0.0, 0.0);
            for row in top..foot.min(p.height) {
                for column in left..right.min(p.width) {
                    let cell = row * p.width + column;
                    let far = (0..3).map(|c| (p.rgb[cell][c] - bare.rgb[cell][c]).abs());
                    let ink = f64::from(far.fold(0.0f32, f32::max));
                    // Less than this is the surface under the word and not the word.
                    if ink >= 6.0 {
                        sum += ink;
                        squares += ink * ink;
                        x += ink * column as f64;
                        y += ink * row as f64;
                    }
                }
            }
            [sum, squares, x / sum, y / sum].map(|n| n as f32)
        };
        let (a, b) = (read(ours), read(theirs));
        all.push(Ink {
            words: format!("{} / {:.24}", board.name, words.text),
            unkerned: ["Your edits", "Keep editing"]
                .iter()
                .any(|start| words.text.starts_with(start)),
            off: [a[2] - b[2], a[3] - b[3]],
            much: a[0] / b[0],
            crisp: a[1] / b[1],
        });
    }
    all
}

#[test]
fn the_boards_are_as_the_baseline_draws_them() {
    let (Some(boards), Some(pictures)) = (
        std::env::var_os("PRISMATA_BOARDS"),
        std::env::var_os("PRISMATA_PICTURES"),
    ) else {
        println!("pictures: nothing here to compare with, so nothing is compared");
        return;
    };
    let Some((device, queue, name)) = device() else {
        println!("pictures: no graphics processor here, so nothing is compared");
        return;
    };
    println!("pictures: on {name}");
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut compositor = Compositor::new(&device, &queue, format);
    let fonts = Fonts::bundled();
    let (mut all, mut under, mut words) = (Vec::new(), Vec::new(), Vec::new());
    for board in common::boards(boards.as_ref()) {
        let path = Path::new(&pictures).join(format!("{}.png", board.name));
        if !path.is_file() {
            continue;
        }
        let size = Size {
            width: board.size[0],
            height: board.size[1],
            scale: SCALE,
        };
        let mut draw = |paints: &[Paint]| {
            // The third time everything that can be kept is, as it is in an application.
            compositor.draw(size, paints);
            compositor.draw(size, paints);
            let drawn = compositor.draw(size, paints).clone();
            assert_eq!(compositor.made(), Made::default(), "{}", board.name);
            assert_eq!(compositor.trouble(), None, "{}", board.name);
            read(&device, &queue, &drawn)
        };
        let bare = draw(&paints(&board, None));
        let drawn = draw(&paints(&board, Some(&fonts)));
        if let Some(into) = std::env::var_os("PRISMATA_DRAWN") {
            write_png(
                &Path::new(&into).join(format!("{}.png", board.name)),
                &drawn,
            );
        }
        let theirs = read_png(&path);
        for (under_words, into) in [(false, &mut all), (true, &mut under)] {
            let far = differences(&board, &drawn, &theirs, under_words);
            into.extend(far.into_iter().map(|d| (board.name.clone(), d)));
        }
        words.extend(inks(&board, &bare, &drawn, &theirs));
    }
    let mean = say("", &mut all);
    let mean_under = say("with words beneath: ", &mut under);
    say_words(&mut words);
    assert!(all.len() > 100, "{}", all.len());
    // What was measured on 27 December 2026, with a little room. It is no tolerance:
    // that is Meridian's to rule. It keeps what has been reached.
    assert!(mean < REACHED_MEAN, "{mean}");
    assert!(all[0].1.1 < REACHED_WORST, "{:?}", all[0]);
    assert!(under.len() > 100, "{}", under.len());
    assert!(mean_under < UNDER_MEAN, "{mean_under}");
    assert!(under[0].1.1 < UNDER_WORST, "{:?}", under[0]);
    assert!(words.len() >= 100, "{}", words.len());
    for word in &words {
        let [right, down] = word.off.map(f32::abs);
        let near = right < if word.unkerned { 3.5 } else { 0.7 } && down < 0.2;
        let same = (word.much - 1.0).abs() < 0.02 && (word.crisp - 1.0).abs() < 0.04;
        assert!(near && same, "{word:?}");
    }
}
