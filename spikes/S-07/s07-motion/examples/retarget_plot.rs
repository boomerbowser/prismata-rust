//! S-07 evidence: position and velocity through ten retargets, for an
//! under-damped recipe (`drawer-in`) and the near-critical `selection-travel`.
//! Writes an SVG to docs/spikes/figures/S-07-retarget.svg.
#![allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::indexing_slicing,
    missing_docs,
    reason = "evidence tool"
)]

use s07_motion::motion::Motion;
use s07_motion::spring::Spring;
use std::fmt::Write as _;

fn main() {
    let cases = [
        (
            "drawer-in",
            Spring {
                stiffness: 119.06,
                damping: 18.5495,
                mass: 1.0,
            },
            1.0,
        ),
        (
            "selection-travel",
            Spring {
                stiffness: 773.7214,
                damping: 55.6317,
                mass: 1.0,
            },
            0.46,
        ),
    ];
    let targets = [0.3, 1.2, -0.1, 0.8, 0.0, 1.0, 0.5, 1.4, 0.2, 1.0];
    let (w, h, pad) = (900.0, 250.0, 40.0);
    let mut svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w} {}\" font-family=\"system-ui, sans-serif\" font-size=\"12\">\n<rect width=\"100%\" height=\"100%\" fill=\"white\"/>\n",
        h * 4.0
    );
    for (row, (name, spring, settle)) in cases.iter().enumerate() {
        let span = settle * 1.6;
        let retarget_at: Vec<f64> = (1..=10).map(|i| settle * f64::from(i) / 11.0).collect();
        let mut motion = Motion::new(*spring, 0.0, 1.0, 0.0);
        let mut points = Vec::new();
        let mut next = 0;
        for k in 0..=2000 {
            let t = span * f64::from(k) / 2000.0;
            while next < retarget_at.len() && t >= retarget_at[next] {
                motion.retarget(retarget_at[next], targets[next]);
                next += 1;
            }
            points.push((t, motion.position(t), motion.velocity(t)));
        }
        for (panel, (label, pick)) in [("position", 1usize), ("velocity", 2usize)]
            .iter()
            .enumerate()
        {
            let top = (row * 2 + panel) as f64 * h;
            let values: Vec<f64> = points
                .iter()
                .map(|p| if *pick == 1 { p.1 } else { p.2 })
                .collect();
            let (lo, hi) = values
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
            let x = |t: f64| pad + (w - 2.0 * pad) * t / span;
            let y = |v: f64| top + pad + (h - 2.0 * pad) * (1.0 - (v - lo) / (hi - lo));
            let _ = writeln!(
                svg,
                "<text x=\"{pad}\" y=\"{}\">{name}: {label} (retargeted at the ten grey lines)</text>",
                top + 20.0
            );
            for t in &retarget_at {
                let _ = writeln!(
                    svg,
                    "<line x1=\"{0}\" x2=\"{0}\" y1=\"{1}\" y2=\"{2}\" stroke=\"#bbb\" stroke-dasharray=\"3 3\"/>",
                    x(*t),
                    top + pad,
                    top + h - pad
                );
            }
            let path: Vec<String> = points
                .iter()
                .zip(&values)
                .map(|(p, v)| format!("{:.2},{:.2}", x(p.0), y(*v)))
                .collect();
            let _ = writeln!(
                svg,
                "<polyline fill=\"none\" stroke=\"#5b2bd6\" stroke-width=\"1.5\" points=\"{}\"/>",
                path.join(" ")
            );
        }
    }
    svg.push_str("</svg>\n");
    let out = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../docs/spikes/figures/S-07-retarget.svg"
    );
    std::fs::create_dir_all(std::path::Path::new(out).parent().unwrap()).unwrap();
    std::fs::write(out, svg).unwrap();
    println!("wrote {out}");
}
