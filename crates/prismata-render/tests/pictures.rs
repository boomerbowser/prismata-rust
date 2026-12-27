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
use prismata_render::compositor::{Compositor, Size};
use prismata_render::plate::{Paint, Rect};
use prismata_render::wgpu;

const SCALE: f32 = 2.0;
/// A difference is the mean over cells of this many points.
const CELL: f32 = 4.0;
/// How far in from a plate's edge its rim is.
const OUTER: f32 = 10.0;

/// The mean over all regions, in levels of 255: 0.37 when this was written.
const REACHED_MEAN: f32 = 0.5;
/// The worst region: 1.06.
const REACHED_WORST: f32 = 1.4;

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
fn paints(board: &Board) -> Vec<Paint> {
    let ours = common::ours(board);
    let shapes = board.shapes.iter().zip(ours);
    let paints = shapes
        .filter(|(shape, _)| !shape.left_out)
        .map(|(shape, ours)| match ours {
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

/// Where a word that is not drawn would be seen, through each glass that lies over it.
/// Words wait for the renderer's text (F-06, its second slice).
fn unseen_words(board: &Board) -> Vec<Rect> {
    let mut reach: Vec<Rect> = Vec::new();
    for shape in &board.shapes {
        let plate = &shape.plate;
        if shape.left_out {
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
fn regions(board: &Board) -> Vec<Option<(usize, bool)>> {
    let across = (board.size[0] / CELL) as usize;
    let down = (board.size[1] / CELL) as usize;
    let words = unseen_words(board);
    let on_top = |x: f32, y: f32| {
        if words.iter().any(|w| inside(*w, 0.0, x, y) >= 0.0) {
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
fn differences(board: &Board, ours: &Picture, theirs: &Picture) -> Vec<(String, f32, usize)> {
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
    for (cell, region) in regions(board).into_iter().enumerate() {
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
    let mut all = Vec::new();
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
        let drawn = read(&device, &queue, compositor.draw(size, &paints(&board)));
        if let Some(into) = std::env::var_os("PRISMATA_DRAWN") {
            write_png(
                &Path::new(&into).join(format!("{}.png", board.name)),
                &drawn,
            );
        }
        let differences = differences(&board, &drawn, &read_png(&path));
        let worst = differences
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap();
        println!(
            "pictures: {} | {} regions, worst {:.2} in {}",
            board.name,
            differences.len(),
            worst.1,
            worst.0
        );
        all.extend(differences.into_iter().map(|d| (board.name.clone(), d)));
    }
    let count = |under: f32| all.iter().filter(|(_, d)| d.1 <= under).count();
    let mean = all.iter().map(|(_, d)| d.1).sum::<f32>() / all.len() as f32;
    println!(
        "pictures: {} regions, mean {mean:.2}, {} within 0.5, {} within 1, {} within 1.5",
        all.len(),
        count(0.5),
        count(1.0),
        count(1.5)
    );
    all.sort_by(|a, b| b.1.1.total_cmp(&a.1.1));
    for (board, (region, by, cells)) in all.iter().take(12) {
        println!("pictures:   {by:.2} {board} / {region} ({cells} cells)");
    }
    assert!(all.len() > 100, "{}", all.len());
    // What was measured on 27 December 2026, with a little room. It is no tolerance:
    // that is Meridian's to rule. It keeps what has been reached.
    assert!(mean < REACHED_MEAN, "{mean}");
    assert!(all[0].1.1 < REACHED_WORST, "{:?}", all[0]);
}
