//! `verify-appearance`: renders against the Sketch baseline's pictures (plan
//! entry U-7; design 09 §5.1; `docs/evidence-plan.md` §4).
//!
//! The conformance pictures live in core's repository. They are fetched at
//! the pinned tag into `target/baseline/`, checked against core's own hashes,
//! and never copied into this repository. Two comparisons read a picture:
//! `level` (glass, overlays and fills) and `depth` (does the top read lighter
//! than the bottom, as `read-depth.mjs` asks). The tolerances are data, in
//! `docs/conformance/native-tolerances.json`, `proposed` until Meridian rules.
//!
//! Then the boards are drawn by `prismata-render` and compared with them. What is on
//! a board comes from the builder that draws it in Sketch, run by `tools/boards.mjs`.
//! Where there is no graphics processor the gate says that it compared no render.

use crate::{Result, core, root, stamp};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

const REPOSITORY: &str = "https://raw.githubusercontent.com/boomerbowser/prismata";
const RECORD: &str = "baseline/record";
const BUILDER: &str = "baseline/PrismataBaseline.sketchplugin/Contents/Sketch";

/// A picture, eight bits a channel, over nothing (alpha is dropped: every
/// conformance board is opaque).
struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<[u8; 3]>,
}

/// A rectangle in points; pictures are exported at `scale` pixels a point.
#[derive(Clone, Copy)]
struct Region {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The proposed or ruled tolerances.
struct Tolerances {
    status: String,
    depth_light: f64,
    depth_dark: f64,
    level: f64,
    cell: f64,
}

fn number(value: &Value, pointer: &str) -> Result<f64> {
    value
        .pointer(pointer)
        .and_then(Value::as_f64)
        .filter(|v| v.is_finite() && *v >= 0.0)
        .ok_or_else(|| format!("native-tolerances.json: {pointer} is not a number"))
}

fn tolerances() -> Result<Tolerances> {
    let path = root()
        .join("docs")
        .join("conformance")
        .join("native-tolerances.json");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let status = v
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    // A ruled value names its ruling; nothing else may claim to be ruled.
    let ruling = v.get("ruling").and_then(Value::as_str).unwrap_or_default();
    match (status.as_str(), ruling.is_empty()) {
        ("proposed", true) | ("ruled", false) => {}
        _ => {
            return Err(format!(
                "native-tolerances.json: status {status:?} with ruling {ruling:?}; a value is proposed with no ruling, or ruled with one"
            ));
        }
    }
    Ok(Tolerances {
        status,
        depth_light: number(&v, "/depth/light")?,
        depth_dark: number(&v, "/depth/dark")?,
        level: number(&v, "/level/max")?,
        cell: number(&v, "/level/cell")?,
    })
}

/// Fails unless `bytes` hash to `expected`.
fn check_hash(name: &str, bytes: &[u8], expected: &str) -> Result<()> {
    let actual = stamp::sha256_of(bytes);
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{name}: SHA-256 {actual}, expected {expected}"))
    }
}

/// The file `name` of the record, fetched if it is not cached with the right
/// bytes.
fn record_file(dir: &Path, tag: &str, name: &str, expected: &str) -> Result<Vec<u8>> {
    file_of(RECORD, dir, tag, name, expected)
}

/// The same of any folder of core's repository.
fn file_of(folder: &str, dir: &Path, tag: &str, name: &str, expected: &str) -> Result<Vec<u8>> {
    let path = dir.join(name);
    if let Ok(bytes) = std::fs::read(&path)
        && check_hash(name, &bytes, expected).is_ok()
    {
        return Ok(bytes);
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    core::download(&format!("{REPOSITORY}/{tag}/{folder}/{name}"), &path)?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    check_hash(name, &bytes, expected)?;
    Ok(bytes)
}

/// Every conformance picture's name, scale and bytes, each checked against
/// the pinned manifest.
fn pictures() -> Result<Vec<(String, f64, Vec<u8>)>> {
    let tag = core::member("baseline", "tag")?;
    let pin = core::member("baseline", "manifest")?;
    let dir: PathBuf = root().join("target").join("baseline").join(&pin);
    let manifest = record_file(&dir, &tag, "reference-hashes.json", &pin)?;
    let manifest: Value = serde_json::from_slice(&manifest).map_err(|e| e.to_string())?;
    let listed = manifest
        .get("pictures")
        .and_then(Value::as_object)
        .ok_or("reference-hashes.json has no pictures")?;
    let mut out = Vec::new();
    for (name, about) in listed {
        let sha = about
            .get("sha256")
            .and_then(Value::as_str)
            .ok_or_else(|| format!("{name}: no sha256"))?;
        let scale = about
            .get("scale")
            .and_then(Value::as_f64)
            .ok_or_else(|| format!("{name}: no scale"))?;
        let bytes = record_file(&dir, &tag, &format!("reference/{name}"), sha)?;
        out.push((name.clone(), scale, bytes));
    }
    Ok(out)
}

fn decode(name: &str, bytes: &[u8]) -> Result<Picture> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| format!("{name}: {e}"))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| format!("{name}: too large"))?;
    let mut buffer = vec![0; size];
    let info = reader
        .next_frame(&mut buffer)
        .map_err(|e| format!("{name}: {e}"))?;
    let samples = info.color_type.samples();
    if samples < 3 {
        return Err(format!("{name}: not a colour picture"));
    }
    let rgb = buffer
        .chunks_exact(samples)
        .filter_map(|p| p.first_chunk::<3>().copied())
        .collect();
    Ok(Picture {
        width: usize::try_from(info.width).map_err(|e| e.to_string())?,
        height: usize::try_from(info.height).map_err(|e| e.to_string())?,
        rgb,
    })
}

#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a picture's coordinates: finite, not negative and small"
)]
fn pixel(points: f64, scale: f64) -> usize {
    (points * scale).round().max(0.0) as usize
}

impl Picture {
    /// The mean of `read` over the pixels of `region`; an error if it holds
    /// none or leaves the picture.
    fn mean(&self, region: Region, scale: f64, read: impl Fn([u8; 3]) -> f64) -> Result<f64> {
        let (x0, x1) = (
            pixel(region.x, scale),
            pixel(region.x + region.width, scale),
        );
        let (y0, y1) = (
            pixel(region.y, scale),
            pixel(region.y + region.height, scale),
        );
        if x0 >= x1 || y0 >= y1 || x1 > self.width || y1 > self.height {
            return Err(format!(
                "a region of {x0}..{x1} by {y0}..{y1} pixels is empty or outside a picture of {} by {}",
                self.width, self.height
            ));
        }
        let mut sum = 0.0;
        let mut count = 0.0;
        for row in self.rgb.chunks_exact(self.width).take(y1).skip(y0) {
            for p in row.iter().take(x1).skip(x0) {
                sum += read(*p);
                count += 1.0;
            }
        }
        Ok(sum / count)
    }
}

/// How far two pictures are apart in `region`: the mean absolute difference
/// of their cells' averages, in the worst channel, in levels of 255.
fn level(a: &Picture, b: &Picture, region: Region, scale: f64, cell: f64) -> Result<f64> {
    if (a.width, a.height) != (b.width, b.height) {
        return Err(format!(
            "{} by {} pixels against {} by {}",
            a.width, a.height, b.width, b.height
        ));
    }
    if cell <= 0.0 || region.width < cell || region.height < cell {
        return Err("a region smaller than one cell".to_owned());
    }
    let mut worst = 0.0f64;
    for channel in 0..3usize {
        let read = |p: [u8; 3]| f64::from(p.get(channel).copied().unwrap_or(0));
        let (mut sum, mut count) = (0.0, 0.0);
        let mut y = region.y;
        while y + cell <= region.y + region.height {
            let mut x = region.x;
            while x + cell <= region.x + region.width {
                let at = Region {
                    x,
                    y,
                    width: cell,
                    height: cell,
                };
                sum += (a.mean(at, scale, read)? - b.mean(at, scale, read)?).abs();
                count += 1.0;
                x += cell;
            }
            y += cell;
        }
        worst = worst.max(sum / count);
    }
    Ok(worst)
}

/// CIE L* of a region's mean luminance, as `read-depth.mjs` computes it.
fn lightness(picture: &Picture, region: Region, scale: f64) -> Result<f64> {
    let linear = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    let y = picture.mean(region, scale, |[r, g, b]| {
        0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
    })?;
    Ok(if y > 216.0 / 24389.0 {
        116.0 * y.cbrt() - 16.0
    } else {
        24389.0 / 27.0 * y
    })
}

/// How much lighter `top` reads than `bottom`, in L*.
fn depth(picture: &Picture, top: Region, bottom: Region, scale: f64) -> Result<f64> {
    Ok(lightness(picture, top, scale)? - lightness(picture, bottom, scale)?)
}

/// Whether a depth reading matches the baseline's: no further from it than
/// the noise floor. Readings of opposite sign that are both past the floor are
/// further apart than it, so the signs of any real reading agree too.
fn depth_matches(ours: f64, baseline: f64, tolerance: f64) -> bool {
    (ours - baseline).abs() <= tolerance
}

/// `picture` with every channel of the rows `rows` moved by `by` levels.
fn shifted(picture: &Picture, rows: std::ops::Range<usize>, by: i16) -> Picture {
    let width = picture.width;
    Picture {
        width,
        height: picture.height,
        rgb: picture
            .rgb
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i.checked_div(width).is_some_and(|row| rows.contains(&row)) {
                    p.map(|v| {
                        u8::try_from(i16::from(v).saturating_add(by).clamp(0, 255)).unwrap_or(v)
                    })
                } else {
                    *p
                }
            })
            .collect(),
    }
}

/// The checks the gate makes of itself on every run: a picture equals itself,
/// and each planted fault is found.
fn planted(name: &str, scale: f64, bytes: &[u8], sha: &str, t: &Tolerances) -> Result<Vec<String>> {
    let mut missed = Vec::new();
    let mut damaged = bytes.to_vec();
    if let Some(last) = damaged.last_mut() {
        *last ^= 1;
    }
    if check_hash(name, &damaged, sha).is_ok() {
        missed.push("a picture with one bit changed passed its hash".to_owned());
    }
    let picture = decode(name, bytes)?;
    #[allow(clippy::cast_precision_loss, reason = "a picture's size in pixels")]
    let (width, height) = (picture.width as f64 / scale, picture.height as f64 / scale);
    let all = Region {
        x: 0.0,
        y: 0.0,
        width,
        height,
    };
    if level(&picture, &picture, all, scale, t.cell)? > 0.0 {
        missed.push("a picture differs from itself".to_owned());
    }
    // The least whole step past the tolerance, everywhere.
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a tolerance of a few levels"
    )]
    let step = (t.level.floor() as i16).saturating_add(1);
    let brighter = shifted(&picture, 0..picture.height, step);
    if level(&picture, &brighter, all, scale, t.cell)? <= t.level {
        missed.push(format!("a picture {step} level(s) brighter passed"));
    }
    // The upper half darkened: what should read as raised reads as sunk.
    let half = |y| Region {
        x: 0.0,
        y,
        width,
        height: height / 2.0,
    };
    let sunk = shifted(&picture, 0..picture.height / 2, -40);
    let (a, b) = (
        depth(&picture, half(0.0), half(height / 2.0), scale)?,
        depth(&sunk, half(0.0), half(height / 2.0), scale)?,
    );
    if depth_matches(b, a, t.depth_light.max(t.depth_dark)) {
        missed.push(format!("a sunk half ({b:.1} against {a:.1} L*) passed"));
    }
    Ok(missed)
}

/// Draws the boards and compares them. Gives how many regions were compared, which is
/// none where there is nothing to draw with.
fn drawn() -> Result<usize> {
    let tag = core::member("baseline", "tag")?;
    let pin = core::member("baseline", "manifest")?;
    let dir: PathBuf = root().join("target").join("baseline").join(&pin);
    file_of(
        BUILDER,
        &dir,
        &tag,
        "build.js",
        &core::member("baseline", "builder")?,
    )?;
    record_file(&dir, &tag, "seed.json", &core::member("baseline", "seed")?)?;
    let recipes = core::fetch()?.join("tokens").join("surface-recipes.json");
    let icons = core::fetch()?.join("tokens").join("icon-geometry.json");
    let boards = dir.join("boards.json");
    let mut node = Command::new("node");
    node.arg(root().join("tools").join("boards.mjs"))
        .arg(dir.join("build.js"))
        .arg(dir.join("seed.json"))
        .arg(recipes)
        .arg(&boards);
    crate::run(node, "node tools/boards.mjs")?;
    let mut test = crate::cargo();
    test.args([
        "test",
        "--locked",
        "--package",
        "prismata-render",
        "--tests",
    ])
    .args(["--", "--nocapture"])
    .env("PRISMATA_BOARDS", &boards)
    .env("PRISMATA_PICTURES", dir.join("reference"))
    .env("PRISMATA_ICONS", icons);
    let ran = test.output().map_err(|e| format!("cargo test: {e}"))?;
    let said = String::from_utf8_lossy(&ran.stdout);
    let told = |line: &&str| {
        ["pictures: ", "values: ", "icons: "]
            .iter()
            .any(|kind| line.contains(kind))
    };
    let told: Vec<&str> = said.lines().filter(told).collect();
    println!("{}", told.join("\n"));
    if !ran.status.success() {
        let why = String::from_utf8_lossy(&ran.stderr);
        return Err(format!(
            "the boards are not as the baseline draws them:\n{said}\n{why}"
        ));
    }
    if !told
        .iter()
        .any(|line| line.contains("plates compared, 0 differ"))
    {
        return Err("no value was compared with the baseline's".to_owned());
    }
    let regions = told.iter().find_map(|line| {
        let (_, after) = line.split_once("pictures: ")?;
        after.split_once(" regions, mean")?.0.parse().ok()
    });
    Ok(regions.unwrap_or(0))
}

/// The gate.
pub(crate) fn verify() -> Result<()> {
    let tolerances = tolerances()?;
    let pictures = pictures()?;
    for (name, _, bytes) in &pictures {
        decode(name, bytes)?;
    }
    let (name, scale, bytes) = pictures
        .iter()
        .min_by_key(|(_, _, bytes)| bytes.len())
        .ok_or("the baseline has no conformance picture")?;
    let missed = planted(name, *scale, bytes, &stamp::sha256_of(bytes), &tolerances)?;
    let drawn = drawn();
    let regions = drawn.as_ref().copied().unwrap_or(0);
    stamp::write(
        "verify-appearance",
        missed.is_empty() && drawn.is_ok(),
        "E2",
        &[("pictures", pictures.len()), ("regions_compared", regions)],
    )?;
    drawn?;
    if missed.is_empty() {
        println!(
            "verify-appearance: {} conformance pictures match core's hashes, and every planted fault is found (tolerances: {}). {}",
            pictures.len(),
            tolerances.status,
            if regions == 0 {
                "NO RENDER WAS COMPARED: there is no graphics processor here".to_owned()
            } else {
                format!("{regions} regions of the boards were drawn and compared")
            }
        );
        Ok(())
    } else {
        Err(missed.join("; "))
    }
}
