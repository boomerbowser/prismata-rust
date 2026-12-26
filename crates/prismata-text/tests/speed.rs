//! How long text takes. Run by itself, in release:
//! `cargo test --release -p prismata-text --test speed -- --ignored --nocapture`

#![allow(clippy::cast_precision_loss, reason = "a report for a person")]

mod common;

use std::time::Instant;

use common::{Dice, fonts, style};
use prismata_text::{Fonts, Room, Step};

#[test]
#[ignore = "a measurement, not a check"]
fn how_long_text_takes() {
    let start = Instant::now();
    let system = Fonts::new();
    let words = system.block("Settings", &style(Step::Body), Room::Widest);
    println!("system fonts and a first word: {:?}", start.elapsed());
    assert!(words.width() > 0.0);

    let fonts = fonts();
    let mut dice = Dice(9);
    let texts: Vec<String> = (0..1000).map(|_| dice.words(6)).collect();
    for round in ["first", "again"] {
        let start = Instant::now();
        for text in &texts {
            let style = style(Step::Body);
            for room in [Room::Widest, Room::Narrowest, Room::Within(180.0)] {
                assert!(fonts.block(text, &style, room).height() > 0.0);
            }
        }
        let each = start.elapsed().as_secs_f64() * 1e6 / texts.len() as f64;
        println!("a text in three rooms, {round}: {each:.1} us");
    }
}
