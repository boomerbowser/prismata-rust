//! How far a render is from the baseline's picture, by what is on top at each pixel.
use crate::scene::Board;
use std::collections::BTreeMap;

#[derive(Default)]
struct Row {
    n: f64,
    sum: f64,
    signed: [f64; 3],
    all: Vec<f32>,
    cells: Vec<f32>,
}
#[derive(Default)]
pub struct Table(BTreeMap<String, Row>);

fn sdf(x: f32, y: f32, r: [f32; 4], radius: f32) -> f32 {
    let (hw, hh) = (r[2] / 2.0, r[3] / 2.0);
    let (qx, qy) = (
        (x - r[0] - hw).abs() - (hw - radius),
        (y - r[1] - hh).abs() - (hh - radius),
    );
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius
}
impl Table {
    pub fn add(
        &mut self,
        b: &Board,
        w: usize,
        h: usize,
        scale: f32,
        a: &[[f32; 3]],
        r: &[[f32; 3]],
    ) {
        let mode = if b.name.ends_with("dark") {
            "dark "
        } else {
            "light"
        };
        let kind = if b.name.starts_with("comb") {
            "combinations"
        } else if b.name.contains("accessible") {
            "accessible"
        } else if b.name.starts_with("button") {
            "button"
        } else {
            "overlay"
        };
        // a 4pt cell, in whole pixels
        let k = (4.0 * scale).round() as usize;
        let mut names: Vec<Option<String>> = Vec::with_capacity(w * h);
        for py in 0..h {
            for px in 0..w {
                let (x, y) = ((px as f32 + 0.5) / scale, (py as f32 + 0.5) / scale);
                names.push(class(b, x, y).map(|c| format!("{kind:12} {mode} {c}")));
            }
        }
        for (i, name) in names.iter().enumerate() {
            let Some(name) = name else { continue };
            let row = self.0.entry(name.clone()).or_default();
            let d: [f32; 3] = std::array::from_fn(|c| a[i][c].round() - r[i][c]);
            row.n += 1.0;
            let m = (d[0].abs() + d[1].abs() + d[2].abs()) / 3.0;
            row.sum += f64::from(m);
            row.all.push(m);
            for c in 0..3 {
                row.signed[c] += f64::from(d[c]);
            }
        }
        // the gate's measure: 4pt cells, averaged first, the worst channel
        for cy in 0..h / k {
            for cx in 0..w / k {
                let first = &names[cy * k * w + cx * k];
                let Some(name) = first else { continue };
                let mut d = [0f32; 3];
                let mut whole = true;
                for y in 0..k {
                    for x in 0..k {
                        let i = (cy * k + y) * w + cx * k + x;
                        whole &= names[i] == *first;
                        for c in 0..3 {
                            d[c] += a[i][c].round() - r[i][c];
                        }
                    }
                }
                if whole {
                    self.0.entry(name.clone()).or_default().cells.push(
                        d.iter()
                            .fold(0f32, |m, v| m.max((v / (k * k) as f32).abs())),
                    );
                }
            }
        }
    }
    pub fn print(&mut self) {
        println!(
            "{:78} {:>6} {:>6} {:>6} {:>6}  signed r g b",
            "region", "mean", "p99", "cell", "worst"
        );
        for (k, r) in &mut self.0 {
            if r.n < 400.0 {
                continue;
            }
            r.all.sort_by(f32::total_cmp);
            let cell = r.cells.iter().sum::<f32>() / r.cells.len().max(1) as f32;
            println!(
                "{k:78} {:6.2} {:6.1} {:6.2} {:6.2}  {:5.2} {:5.2} {:5.2}",
                r.sum / r.n,
                r.all[(r.all.len() as f64 * 0.99) as usize],
                cell,
                r.cells.iter().fold(0f32, |a, b| a.max(*b)),
                r.signed[0] / r.n,
                r.signed[1] / r.n,
                r.signed[2] / r.n
            );
        }
    }
}
/// The top surface at a point and what it lies on; `None` under words and outside a cell.
fn class(b: &Board, x: f32, y: f32) -> Option<String> {
    let mut found: Vec<(&str, f32)> = vec![];
    for op in b.ops.iter().rev() {
        if let Some((c, r)) = op.clip
            && sdf(x, y, c, r) > -3.0
        {
            continue;
        }
        if op.text.is_some() {
            if found.is_empty()
                && x > op.rect[0] - 2.0
                && x < op.rect[0] + op.rect[2] + 2.0
                && y > op.rect[1] - 2.0
                && y < op.rect[1] + op.rect[3] + 2.0
            {
                return None;
            }
            continue;
        }
        if matches!(
            op.name.as_str(),
            "v" | "h"
                | "Grain"
                | "Light"
                | "Pad"
                | "Edge"
                | "Canvas"
                | "disc"
                | "Resting face lift"
                | "Danger rim"
                | "Bulge"
                | "Face"
        ) || op.name.starts_with("Focus")
        {
            continue;
        }
        let d = sdf(x, y, op.rect, op.radius);
        if d < 0.0 {
            found.push((&op.name, d));
        }
        if found.len() == 2 {
            break;
        }
    }
    let (top, d) = *found.first()?;
    let under = found.get(1).map_or("content", |f| f.0);
    let where_ = if matches!(top, "Plastic" | "Page") && under == "content" && d < -10.0 {
        ""
    } else if d > -2.0 {
        "| rim 2pt"
    } else if d > -10.0 {
        "| outer 10pt"
    } else {
        "| inside"
    };
    Some(format!("{top} on {under} {where_}"))
}
pub fn write_png(path: &std::path::Path, w: u32, h: u32, rgb: Vec<u8>) {
    let mut e = png::Encoder::new(
        std::io::BufWriter::new(std::fs::File::create(path).unwrap()),
        w,
        h,
    );
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&rgb).unwrap();
}
