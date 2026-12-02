//! S-07 measurement: what evaluating the springs of fifty moving surfaces
//! costs the CPU per frame, at each tier's channel count (design 03 §4).
//! The engine's share only: no layout, paint or GPU. `cargo run --release
//! --example engine_cost`.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    missing_docs,
    reason = "measurement tool"
)]

use s07_motion::motion::Motion;
use s07_motion::spring::Spring;
use std::hint::black_box;
use std::time::Instant;

fn main() {
    let springs = [
        Spring {
            stiffness: 1518.4741,
            damping: 51.4372,
            mass: 1.0,
        }, // press
        Spring {
            stiffness: 119.06,
            damping: 18.5495,
            mass: 1.0,
        }, // drawer-in
        Spring {
            stiffness: 773.7214,
            damping: 55.6317,
            mass: 1.0,
        }, // selection-travel (over-damped by 7e-8)
    ];
    // Channels per surface by tier: still 0 (state only), essential 2
    // (transform, opacity), standard 4 (+ paint, layout), expressive 5 (+ optical uniforms).
    for (tier, channels) in [("essential", 2usize), ("standard", 4), ("expressive", 5)] {
        let motions: Vec<Motion> = (0..50 * channels)
            .map(|i| Motion::new(springs[i % 3], 0.0, 1.0, 0.0))
            .collect();
        let frames = 20_000u32;
        let started = Instant::now();
        let mut sum = 0.0;
        for f in 0..frames {
            let t = f64::from(f % 120) / 120.0;
            for m in &motions {
                sum += m.position(black_box(t)) + m.velocity(t);
                sum += f64::from(u8::from(m.needs_frame(t)));
            }
        }
        black_box(sum);
        let per_frame = started.elapsed().as_nanos() as f64 / f64::from(frames);
        println!(
            "{tier:<11} 50 surfaces x {channels} channels: {:>7.1} µs a frame ({:.2}% of a 120 Hz frame)",
            per_frame / 1000.0,
            per_frame / 8_333_333.0 * 100.0
        );
    }
}
