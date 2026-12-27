//! Core's values, as the library puts them together, against what the baseline's own
//! builder asks Sketch for. `PRISMATA_BOARDS` names the file that
//! `tools/boards.mjs` writes; without it there is nothing to compare with.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    reason = "a test: it may panic, and says what it saw"
)]
#![allow(dead_code, reason = "the pictures' test uses the rest of `common`")]

mod common;

use prismata_core::generated::flat::PALETTES;
use prismata_core::preferences::{PaletteChoice, Preferences};
use prismata_render::look::{Look, Material};
use prismata_render::plate::Rect;

/// Every palette has every material and overlay, in light and in dark.
#[test]
fn every_palette_has_a_look() {
    let rect = Rect::new(0.0, 0.0, 200.0, 100.0);
    let mut seen = Vec::new();
    for name in PALETTES.iter().map(|p| p.key) {
        for dark in [false, true] {
            let preferences = Preferences {
                palette: PaletteChoice::Named(name.to_owned()),
                ..Preferences::defaults()
            };
            let look = Look::new(&preferences, dark).unwrap_or_else(|e| panic!("{name}: {e}"));
            for material in Material::ALL {
                assert_ne!(look.plate(material, rect, 20.0).fills, []);
            }
            assert!(!seen.contains(&look), "{name} looks like another");
            seen.push(look);
        }
    }
    assert!(seen.len() >= 16, "{}", seen.len());
}

#[test]
fn the_materials_are_what_the_baseline_asks_for() {
    let Some(path) = std::env::var_os("PRISMATA_BOARDS") else {
        println!("values: no boards here, so nothing is compared");
        return;
    };
    let (mut compared, mut wrong) = (0, Vec::new());
    for board in common::boards(path.as_ref()) {
        for (shape, ours) in board.shapes.iter().zip(common::ours(&board)) {
            let Some((ours, opacity)) = ours else {
                continue;
            };
            compared += 1;
            let mut differs = common::differs(&ours, &shape.plate);
            if (opacity - shape.opacity).abs() > 0.001 {
                differs.push(format!("opacity: {opacity} and not {}", shape.opacity));
            }
            if !differs.is_empty() {
                let told = format!("{} / {}: {}", board.name, shape.name, differs.join("; "));
                wrong.push(told);
            }
        }
    }
    println!("values: {compared} plates compared, {} differ", wrong.len());
    assert!(compared > 100, "{compared}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
