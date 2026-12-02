// lint-tokens: ported-constants
//! Port of `core/assets/core/palette.js` (`generatePalette`, `checkPalette`,
//! `actionRoles`, `contrast`).
//!
//! The whole file is exempt from `lint-tokens`, and that is itself the finding:
//! the generator is an algorithm whose design decisions are numbers (the
//! lightness each role is searched from, the chroma caps, the floors), and
//! none of them is in any JSON core publishes. Run the lint with this file's
//! marker removed to count them. Statement order and operand order follow the
//! JavaScript exactly, because floating-point addition is not associative and
//! the vectors compare bit for bit.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::f64::consts::PI;

use crate::js::{self, JsError, JsValue};
use crate::math;

type Result<T> = core::result::Result<T, JsError>;

/// `FLOOR.text`
pub const FLOOR_TEXT: f64 = 4.5;
/// `FLOOR.nonText`
pub const FLOOR_NON_TEXT: f64 = 3.0;
/// `READING`: generated text aims above the floor.
pub const READING: f64 = 7.0;
const WHITE: &str = "#FFFFFF";
const BLACK: &str = "#000000";

// ---------------------------------------------------------------- colour arithmetic

fn clamp01(v: f64) -> f64 {
    js::min(1.0, js::max(0.0, v))
}

fn to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        math::pow((v + 0.055) / 1.055, 2.4)
    }
}

fn from_linear(v: f64) -> f64 {
    if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * math::pow(v, 1.0 / 2.4) - 0.055
    }
}

/// `parseHex(hex)`: `String(hex).trim()` against `/^#?([0-9a-f]{3}|[0-9a-f]{6})$/i`.
fn parse_hex_value(hex: &JsValue) -> Result<[f64; 3]> {
    parse_hex_text(&js::to_js_string(hex))
}

fn parse_hex_text(text: &str) -> Result<[f64; 3]> {
    let body = js::trim(text);
    let body = body.strip_prefix('#').unwrap_or(body);
    let valid = (body.len() == 3 || body.len() == 6) && body.bytes().all(|b| b.is_ascii_hexdigit());
    if !valid {
        return Err(JsError::type_error(format!("Not a hex colour: {text}")));
    }
    let full: String = if body.len() == 3 {
        body.chars().flat_map(|c| [c, c]).collect()
    } else {
        body.to_owned()
    };
    let channel = |i: usize| {
        full.get(i..i.saturating_add(2))
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .map_or(f64::NAN, |v| f64::from(v) / 255.0)
    };
    Ok([channel(0), channel(2), channel(4)])
}

/// `Math.round(clamp01(v) * 255).toString(16).padStart(2, '0')`.
fn hex_channel(v: f64) -> String {
    let n = js::round(clamp01(v) * 255.0);
    if n.is_nan() {
        return "NaN".to_owned();
    }
    // n is an integer in 0..=255 here: clamp01 bounds it and round made it whole.
    #[allow(
        clippy::float_cmp,
        reason = "n is a whole number from round(); equality with a byte is exact"
    )]
    let byte = (0u8..=255).find(|b| f64::from(*b) == n).unwrap_or(0);
    format!("{byte:02x}")
}

fn to_hex(rgb: [f64; 3]) -> String {
    format!(
        "#{}{}{}",
        hex_channel(rgb[0]),
        hex_channel(rgb[1]),
        hex_channel(rgb[2])
    )
    .to_uppercase()
}

#[allow(
    clippy::many_single_char_names,
    reason = "the names are palette.js's, kept so the two read side by side"
)]
fn rgb_to_oklch(rgb: [f64; 3]) -> [f64; 3] {
    let [r, g, b] = rgb.map(to_linear);
    let l = math::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = math::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let s = math::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    let big_l = 0.210_454_255_3 * l + 0.793_617_785_0 * m - 0.004_072_046_8 * s;
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let bb = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    [
        big_l,
        math::hypot(a, bb),
        ((math::atan2(bb, a) * 180.0) / PI + 360.0) % 360.0,
    ]
}

#[allow(
    clippy::many_single_char_names,
    reason = "the names are palette.js's, kept so the two read side by side"
)]
fn oklch_to_linear(l: f64, c: f64, h: f64) -> [f64; 3] {
    let a = c * math::cos((h * PI) / 180.0);
    let b = c * math::sin((h * PI) / 180.0);
    let l3 = math::pow(l + 0.396_337_777_4 * a + 0.215_803_757_3 * b, 3.0);
    let m3 = math::pow(l - 0.105_561_345_8 * a - 0.063_854_172_8 * b, 3.0);
    let s3 = math::pow(l - 0.089_484_177_5 * a - 1.291_485_548_0 * b, 3.0);
    [
        4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3,
        -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3,
        -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3,
    ]
}

/// `oklch(L, C, H)`: the colour as sRGB hex, chroma reduced until it fits.
fn oklch(l: f64, c: f64, h: f64) -> String {
    let mut lo = 0.0f64;
    let mut hi = js::max(0.0, c);
    let mut rgb = oklch_to_linear(l, hi, h);
    let in_gamut = |v: &[f64; 3]| v.iter().all(|x| *x >= -1e-4 && *x <= 1.0 + 1e-4);
    if !in_gamut(&rgb) {
        for _ in 0..24 {
            #[allow(
                clippy::manual_midpoint,
                reason = "must equal palette.js's (lo + hi) / 2 bit for bit"
            )]
            let mid = (lo + hi) / 2.0;
            let t = oklch_to_linear(l, mid, h);
            // core also stores `t` here; the store is dead, since `rgb` is
            // recomputed from `lo` after the loop.
            if in_gamut(&t) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        rgb = oklch_to_linear(l, lo, h);
    }
    to_hex(rgb.map(|v| from_linear(clamp01(v))))
}

fn luminance(hex: &str) -> Result<f64> {
    let [r, g, b] = parse_hex_text(hex)?.map(to_linear);
    Ok(0.2126 * r + 0.7152 * g + 0.0722 * b)
}

fn contrast_text(a: &str, b: &str) -> Result<f64> {
    let (mut x, mut y) = (luminance(a)?, luminance(b)?);
    // `[x, y].sort((p, q) => q - p)`: V8 swaps only when the comparator is
    // negative, so a NaN leaves the order as written.
    if x < y {
        core::mem::swap(&mut x, &mut y);
    }
    Ok((x + 0.05) / (y + 0.05))
}

/// `contrast(a, b)`: the WCAG contrast ratio of two hex colours.
///
/// # Errors
/// `TypeError` when either is not a hex colour.
pub fn contrast(a: &JsValue, b: &JsValue) -> Result<f64> {
    contrast_text(&js::to_js_string(a), &js::to_js_string(b))
}

/// `over(fill, alpha, backdrop)`: a translucent fill composited in sRGB.
fn over(fill: &str, alpha: f64, backdrop: &str) -> Result<String> {
    let f = parse_hex_text(fill)?;
    let b = parse_hex_text(backdrop)?;
    let mut mixed = [0.0f64; 3];
    for ((out, fv), bv) in mixed.iter_mut().zip(f).zip(b) {
        *out = fv * alpha + bv * (1.0 - alpha);
    }
    Ok(to_hex(mixed))
}

/// `tone(H, C, from, against, ratio, dir)`.
fn tone(h: f64, c: f64, from: f64, against: &[&str], ratio: f64, dir: f64) -> Result<String> {
    let passes = |l: f64| -> Result<bool> {
        for x in against {
            if contrast_text(&oklch(l, c, h), x)? < ratio {
                return Ok(false);
            }
        }
        Ok(true)
    };
    if passes(from)? {
        return Ok(oklch(from, c, h));
    }
    let mut l = from;
    while (0.0..=1.0).contains(&l) {
        if passes(l)? {
            return Ok(oklch(l, c, h));
        }
        l += dir * 0.005;
    }
    Ok(if dir < 0.0 { BLACK } else { WHITE }.to_owned())
}

/// The first of `candidates` with the greatest contrast against `against`:
/// `[...].sort((a, b) => contrast(b, x) - contrast(a, x))[0]`, which V8's
/// stable sort resolves to the earliest of equals.
fn best_ink(candidates: &[String], against: &str) -> Result<String> {
    let mut best: Option<(f64, &String)> = None;
    for candidate in candidates {
        let ratio = contrast_text(candidate, against)?;
        if best.is_none_or(|(r, _)| ratio > r) {
            best = Some((ratio, candidate));
        }
    }
    Ok(best.map_or_else(String::new, |(_, c)| c.clone()))
}

// ---------------------------------------------------------------- roles

#[derive(Debug, Clone)]
struct Pair {
    fill: String,
    on_fill: String,
    soft: String,
    on_soft: String,
}

fn action_pair(hex: &str, dark: bool, surfaces: &[&str], max_chroma: f64) -> Result<Pair> {
    let [l0, c0, h] = rgb_to_oklch(parse_hex_text(hex)?);
    let c = js::min(js::max(c0, 0.04), max_chroma);
    if !dark {
        let fill = tone(h, c, js::min(l0, 0.62), &[WHITE], FLOOR_TEXT + 0.1, -1.0)?;
        let [lf, _, _] = rgb_to_oklch(parse_hex_text(&fill)?);
        if l0 - lf > 0.2 {
            let ink = oklch(0.2, js::min(c * 0.5, 0.06), h);
            let light_fill = tone(h, c, js::max(l0, 0.7), &[&ink], FLOOR_TEXT + 0.1, 1.0)?;
            let soft = oklch(0.93, js::min(c * 0.35, 0.07), h);
            let on_soft = tone(
                h,
                js::min(c * 0.7, 0.14),
                0.34,
                &[&soft],
                FLOOR_TEXT + 0.3,
                -1.0,
            )?;
            return Ok(Pair {
                fill: light_fill,
                on_fill: ink,
                soft,
                on_soft,
            });
        }
        let soft = oklch(0.92, js::min(c * 0.35, 0.08), h);
        let on_soft = tone(
            h,
            js::min(c * 0.7, 0.14),
            0.34,
            &[&soft],
            FLOOR_TEXT + 0.3,
            -1.0,
        )?;
        return Ok(Pair {
            fill,
            on_fill: WHITE.to_owned(),
            soft,
            on_soft,
        });
    }
    let ink = oklch(0.17, js::min(c * 0.4, 0.05), h);
    let mut against = vec![ink.as_str()];
    against.extend_from_slice(surfaces);
    let fill = tone(h, c, js::max(l0, 0.72), &against, FLOOR_TEXT + 0.1, 1.0)?;
    let soft = oklch(0.32, js::min(c * 0.45, 0.1), h);
    let on_soft = tone(
        h,
        js::min(c * 0.5, 0.1),
        0.88,
        &[&soft],
        FLOOR_TEXT + 0.3,
        1.0,
    )?;
    Ok(Pair {
        fill,
        on_fill: ink,
        soft,
        on_soft,
    })
}

struct Ground<'a> {
    canvas: &'a str,
    surface: &'a str,
    surface_alt: &'a str,
    text: &'a str,
}

fn action_roles(
    hex: &str,
    dark: bool,
    ground: &Ground<'_>,
    rank_below: Option<&str>,
) -> Result<Pair> {
    let grounds = [ground.canvas, ground.surface, ground.surface_alt];
    let max_chroma = match rank_below {
        Some(below) => rgb_to_oklch(parse_hex_text(below)?)[1],
        None => f64::INFINITY,
    };
    let mut pair = action_pair(hex, dark, &grounds, max_chroma)?;
    let mut reads = true;
    for g in grounds {
        if contrast_text(&pair.fill, g)? < FLOOR_NON_TEXT {
            reads = false;
            break;
        }
    }
    if !reads {
        let [_, c, h] = rgb_to_oklch(parse_hex_text(&pair.fill)?);
        pair.fill = tone(
            h,
            c,
            if dark { 0.75 } else { 0.55 },
            &grounds,
            FLOOR_NON_TEXT + 0.1,
            if dark { 1.0 } else { -1.0 },
        )?;
        let candidates = [
            ground.text.to_owned(),
            if dark { WHITE } else { BLACK }.to_owned(),
            if dark {
                oklch(0.17, 0.03, h)
            } else {
                WHITE.to_owned()
            },
        ];
        pair.on_fill = best_ink(&candidates, &pair.fill)?;
    }
    Ok(pair)
}

fn generate_mode(
    dark: bool,
    seed: &str,
    companion: &str,
    glow: &str,
    tint: f64,
) -> Result<Vec<(String, String)>> {
    let [_, c0, h] = rgb_to_oklch(parse_hex_text(seed)?);
    let achromatic = c0 < 0.02;
    let k = if achromatic { 0.0 } else { clamp01(tint) };
    let n = if achromatic { 0.0 } else { 1.0 };
    let canvas = if dark {
        oklch(0.17, (0.035 * k + 0.008) * n, h)
    } else {
        oklch(0.975, (0.03 * k + 0.004) * n, h)
    };
    let surface = if dark {
        oklch(0.215, (0.04 * k + 0.01) * n, h)
    } else if k < 0.05 {
        WHITE.to_owned()
    } else {
        oklch(0.995, 0.012 * k, h)
    };
    let surface_alt = if dark {
        oklch(0.265, (0.045 * k + 0.012) * n, h)
    } else {
        oklch(0.955, (0.04 * k + 0.008) * n, h)
    };
    let grounds = [canvas.as_str(), surface.as_str(), surface_alt.as_str()];
    let text = if dark {
        tone(h, 0.02 * n, 0.95, &grounds, READING, 1.0)?
    } else {
        tone(h, 0.06 * n, 0.2, &grounds, READING, -1.0)?
    };
    let muted = if dark {
        tone(h, 0.06 * n, 0.82, &grounds, FLOOR_TEXT + 0.2, 1.0)?
    } else {
        tone(h, 0.1 * n, 0.4, &grounds, FLOOR_TEXT + 0.2, -1.0)?
    };
    let outline = if dark {
        tone(h, 0.1 * n, 0.62, &grounds, FLOOR_NON_TEXT + 0.1, 1.0)?
    } else {
        tone(h, 0.11 * n, 0.55, &grounds, FLOOR_NON_TEXT + 0.1, -1.0)?
    };
    let ground = Ground {
        canvas: &canvas,
        surface: &surface,
        surface_alt: &surface_alt,
        text: &text,
    };
    let primary = action_roles(seed, dark, &ground, None)?;
    let secondary = action_roles(companion, dark, &ground, Some(&primary.fill))?;

    let mut roles: Vec<(String, String)> = vec![
        ("canvas".into(), canvas.clone()),
        ("surface".into(), surface.clone()),
        ("surfaceAlt".into(), surface_alt.clone()),
        ("text".into(), text.clone()),
        ("muted".into(), muted),
        ("primary".into(), primary.fill),
        ("onPrimary".into(), primary.on_fill),
        ("primarySoft".into(), primary.soft),
        ("onPrimarySoft".into(), primary.on_soft),
        ("secondary".into(), secondary.fill),
        ("onSecondary".into(), secondary.on_fill),
        ("secondarySoft".into(), secondary.soft),
        ("onSecondarySoft".into(), secondary.on_soft),
        ("outline".into(), outline.clone()),
        ("decorative".into(), seed.to_uppercase()),
        ("companion".into(), companion.to_uppercase()),
        ("glow".into(), glow.to_uppercase()),
    ];
    for i in 0u8..6 {
        let hh = (h + 30.0 + f64::from(i) * 60.0) % 360.0;
        let series = if dark {
            tone(hh, 0.14, 0.72, &grounds, FLOOR_NON_TEXT + 0.1, 1.0)?
        } else {
            tone(hh, 0.15, 0.55, &grounds, FLOOR_NON_TEXT + 0.1, -1.0)?
        };
        roles.push((format!("chartSeries{}", i.saturating_add(1)), series));
    }
    for i in 0u8..5 {
        let fi = f64::from(i);
        let l = if dark {
            0.3 + fi * 0.1
        } else {
            0.95 - fi * 0.075
        };
        let heat = oklch(l, js::min(0.03 + fi * 0.03, js::max(c0, 0.06)), h);
        let inks = [
            text.clone(),
            if dark {
                oklch(0.15, 0.02, h)
            } else {
                WHITE.to_owned()
            },
            BLACK.to_owned(),
            WHITE.to_owned(),
        ];
        let on = best_ink(&inks, &heat)?;
        let step = i.saturating_add(1);
        roles.push((format!("chartHeat{step}"), heat));
        roles.push((format!("chartOnHeat{step}"), on));
    }
    roles.push(("chartAxis".into(), outline));
    let [tr, tg, tb] = parse_hex_text(&text)?.map(|v| js::number_to_string(js::round(v * 255.0)));
    roles.push(("chartGrid".into(), format!("rgba({tr}, {tg}, {tb}, 0.12)")));
    Ok(roles)
}

// ---------------------------------------------------------------- checks

/// One contrast check `checkPalette` reports.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// `light` or `dark`.
    pub mode: &'static str,
    /// What is checked against what.
    pub role: String,
    /// The foreground.
    pub fg: String,
    /// The background.
    pub bg: String,
    /// The floor it must clear.
    pub floor: f64,
    /// The ratio, to two places.
    pub ratio: f64,
    /// Whether it clears.
    pub pass: bool,
}

fn role<'a>(roles: &'a [(String, String)], name: &str) -> Option<&'a str> {
    roles
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn check_palette(modes: &[(&'static str, &[(String, String)]); 2]) -> Result<Vec<Check>> {
    let mut out = Vec::new();
    for (mode, p) in modes {
        let r = |name: &str| role(p, name).unwrap_or_default().to_owned();
        let mut pair = |name: String, fg: String, bg: String, floor: f64| -> Result<()> {
            let ratio = js::round(contrast_text(&fg, &bg)? * 100.0) / 100.0;
            out.push(Check {
                mode,
                role: name,
                fg,
                bg,
                floor,
                ratio,
                pass: ratio >= floor,
            });
            Ok(())
        };
        for g in ["canvas", "surface", "surfaceAlt"] {
            pair(format!("text on {g}"), r("text"), r(g), FLOOR_TEXT)?;
            pair(format!("muted on {g}"), r("muted"), r(g), FLOOR_TEXT)?;
            pair(
                format!("outline on {g}"),
                r("outline"),
                r(g),
                FLOOR_NON_TEXT,
            )?;
            pair(
                format!("primary on {g}"),
                r("primary"),
                r(g),
                FLOOR_NON_TEXT,
            )?;
        }
        for backdrop in [BLACK, WHITE] {
            pair(
                format!("text on Haze over {backdrop}"),
                r("text"),
                over(&r("surface"), 0.79, backdrop)?,
                FLOOR_TEXT,
            )?;
        }
        pair(
            "onPrimary on primary".to_owned(),
            r("onPrimary"),
            r("primary"),
            FLOOR_TEXT,
        )?;
        pair(
            "onPrimarySoft on primarySoft".to_owned(),
            r("onPrimarySoft"),
            r("primarySoft"),
            FLOOR_TEXT,
        )?;
        if !r("secondary").is_empty() {
            pair(
                "onSecondary on secondary".to_owned(),
                r("onSecondary"),
                r("secondary"),
                FLOOR_TEXT,
            )?;
            pair(
                "onSecondarySoft on secondarySoft".to_owned(),
                r("onSecondarySoft"),
                r("secondarySoft"),
                FLOOR_TEXT,
            )?;
            pair(
                "secondary on surface".to_owned(),
                r("secondary"),
                r("surface"),
                FLOOR_NON_TEXT,
            )?;
        }
        for i in 1..=6 {
            let name = format!("chartSeries{i}");
            if !r(&name).is_empty() {
                pair(
                    format!("{name} on surface"),
                    r(&name),
                    r("surface"),
                    FLOOR_NON_TEXT,
                )?;
            }
        }
        for i in 1..=5 {
            let heat = format!("chartHeat{i}");
            if !r(&heat).is_empty() {
                pair(
                    format!("chartOnHeat{i} on {heat}"),
                    r(&format!("chartOnHeat{i}")),
                    r(&heat),
                    FLOOR_TEXT,
                )?;
            }
        }
    }
    Ok(out)
}

// ---------------------------------------------------------------- the generator

/// A palette `generate_palette` produced, in the shape of `prismata.json`'s
/// `palettes` entries plus `checks`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeneratedPalette {
    /// `options.name`, or "Custom". Kept as the value given, which core does
    /// not require to be a string.
    pub name: JsValue,
    /// `options.description`, or "Generated from <seed>."
    pub description: JsValue,
    /// The brand colour, normalised.
    pub seed: String,
    /// The companion colour.
    pub companion: String,
    /// The glow colour.
    pub glow: String,
    /// The light mode's roles, in core's order.
    pub light: Vec<(String, String)>,
    /// The dark mode's roles.
    pub dark: Vec<(String, String)>,
    /// Every contrast check.
    pub checks: Vec<Check>,
}

impl GeneratedPalette {
    /// The object core returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        let table = |roles: &[(String, String)]| {
            JsValue::Object(
                roles
                    .iter()
                    .map(|(k, v)| (k.clone(), JsValue::String(v.clone())))
                    .collect(),
            )
        };
        let checks = self
            .checks
            .iter()
            .map(|c| {
                JsValue::Object(vec![
                    ("mode".into(), JsValue::String(c.mode.to_owned())),
                    ("role".into(), JsValue::String(c.role.clone())),
                    ("fg".into(), JsValue::String(c.fg.clone())),
                    ("bg".into(), JsValue::String(c.bg.clone())),
                    ("floor".into(), JsValue::Number(c.floor)),
                    ("ratio".into(), JsValue::Number(c.ratio)),
                    ("pass".into(), JsValue::Bool(c.pass)),
                ])
            })
            .collect();
        JsValue::Object(vec![
            ("name".into(), self.name.clone()),
            ("description".into(), self.description.clone()),
            ("generated".into(), JsValue::Bool(true)),
            ("seed".into(), JsValue::String(self.seed.clone())),
            ("companion".into(), JsValue::String(self.companion.clone())),
            ("glow".into(), JsValue::String(self.glow.clone())),
            (
                "modes".into(),
                JsValue::Object(vec![
                    ("light".into(), table(&self.light)),
                    ("dark".into(), table(&self.dark)),
                ]),
            ),
            ("checks".into(), JsValue::Array(checks)),
        ])
    }
}

/// `generatePalette(options)`.
///
/// # Errors
/// `TypeError` with no seed or a colour that is not hex; `RangeError` naming
/// every floor the palette fails.
pub fn generate_palette(options: &JsValue) -> Result<GeneratedPalette> {
    let empty = JsValue::Undefined;
    let o = if options.truthy() { options } else { &empty };
    if !o.get("seed").truthy() {
        return Err(JsError::type_error("generatePalette needs a seed colour"));
    }
    let seed = to_hex(parse_hex_value(o.get("seed"))?);
    let [l0, c0, h] = rgb_to_oklch(parse_hex_text(&seed)?);
    let companion = if o.get("companion").truthy() {
        to_hex(parse_hex_value(o.get("companion"))?)
    } else {
        oklch(js::max(l0, 0.55), js::max(c0, 0.12), (h + 75.0) % 360.0)
    };
    let glow = if o.get("glow").truthy() {
        to_hex(parse_hex_value(o.get("glow"))?)
    } else {
        oklch(0.78, js::min(js::max(c0, 0.1), 0.14), (h + 260.0) % 360.0)
    };
    let tint = match o.get("tint") {
        JsValue::Undefined => 0.35,
        other => js::to_number(other),
    };
    let name = if o.get("name").truthy() {
        o.get("name").clone()
    } else {
        JsValue::String("Custom".to_owned())
    };
    let description = if o.get("description").truthy() {
        o.get("description").clone()
    } else {
        JsValue::String(format!("Generated from {seed}."))
    };
    let light = generate_mode(false, &seed, &companion, &glow, tint)?;
    let dark = generate_mode(true, &seed, &companion, &glow, tint)?;
    let checks = check_palette(&[("light", &light), ("dark", &dark)])?;
    let failed: Vec<&Check> = checks.iter().filter(|c| !c.pass).collect();
    if !failed.is_empty() {
        let list: Vec<String> = failed
            .iter()
            .map(|c| {
                format!(
                    "{} {} {}:1 < {}:1",
                    c.mode,
                    c.role,
                    js::number_to_string(c.ratio),
                    js::number_to_string(c.floor)
                )
            })
            .collect();
        return Err(JsError::range_error(format!(
            "Palette from {seed} fails {} floor(s): {}",
            failed.len(),
            list.join("; ")
        )));
    }
    Ok(GeneratedPalette {
        name,
        description,
        seed,
        companion,
        glow,
        light,
        dark,
        checks,
    })
}
