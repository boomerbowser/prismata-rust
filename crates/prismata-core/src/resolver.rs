// lint-tokens: ported-constants
//! Port of `core/assets/prismata.js`: `normalize`, and `resolve(value, mode)`,
//! which turns preferences and a mode into the ~200 custom properties a
//! surface renders from, every one of them, in core's order.
//!
//! Exempt from `lint-tokens` as a whole: `resolve()` is a template whose
//! shapes and many of whose numbers (the focus ring's layers, the control
//! sheen's mix, the type scale's density factor, the thumbs' alphas) exist
//! only in this JavaScript (`export-needs.md` X-2). Values core publishes as
//! data are read from the generated module, never retyped. A typed theme for
//! the renderer is built over this when the renderer needs it.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use crate::generated::data::DATA;
use crate::generated::flat;
use crate::js::{self, JsError, JsValue};
use crate::json::Json;
use crate::math;
use crate::ported as k;
use crate::preferences::{
    Density, Font, Mode, Overlay, PaletteChoice, Preferences, RANGED, clamp, is_palette_entry,
    set_ranged,
};

/// `prismata.js` `normalize(value)`: a ranged value counts only if it is
/// already a finite number (no `Number()` coercion, unlike `preferences.js`).
#[must_use]
pub fn normalize(value: &JsValue) -> Preferences {
    let empty = JsValue::Undefined;
    let source = if value.truthy() && value.is_object() {
        value
    } else {
        &empty
    };
    let mut state = Preferences::defaults();
    for (key, range) in RANGED {
        if let JsValue::Number(n) = source.get(key)
            && n.is_finite()
        {
            set_ranged(&mut state, key, clamp(*n, range));
        }
    }
    let palette = source.get("palette");
    if let Some(name) = palette
        .as_str()
        .filter(|name| flat::PALETTES.iter().any(|p| p.key == *name))
    {
        state.palette = PaletteChoice::Named(name.to_owned());
    } else if is_palette_entry(palette) {
        state.palette = PaletteChoice::Entry(palette.clone());
    }
    if let Some(mode) = source.get("mode").as_str().and_then(Mode::parse) {
        state.mode = mode;
    }
    if let Some(overlay) = source.get("overlay").as_str().and_then(Overlay::parse) {
        state.overlay = overlay;
    }
    if let Some(density) = source.get("density").as_str().and_then(Density::parse) {
        state.density = density;
    }
    if let Some(font) = source.get("font").as_str().and_then(Font::parse) {
        state.font = font;
    }
    if let JsValue::Bool(b) = source.get("reduced") {
        state.reduced = *b;
    }
    if let JsValue::Bool(b) = source.get("reduceMotion") {
        state.reduce_motion = *b;
    }
    state
}

/// The ordered map `resolve()` builds: a key assigned twice keeps its first
/// place, as a JavaScript object does.
#[derive(Debug, Default)]
struct Tokens(Vec<(String, JsValue)>);

impl Tokens {
    fn set(&mut self, key: impl Into<String>, value: JsValue) {
        let key = key.into();
        if let Some(slot) = self.0.iter_mut().find(|(k, _)| *k == key) {
            slot.1 = value;
        } else {
            self.0.push((key, value));
        }
    }
    fn text(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.set(key, JsValue::String(value.into()));
    }
    fn get(&self, key: &str) -> JsValue {
        self.0
            .iter()
            .find(|(k, _)| k == key)
            .map_or(JsValue::Undefined, |(_, v)| v.clone())
    }
}

/// `camelToKebab`: `surfaceAlt` to `surface-alt`, `chartSeries1` to
/// `chart-series-1`.
fn camel_to_kebab(key: &str) -> String {
    let mut out = String::new();
    for c in key.chars() {
        if c.is_ascii_uppercase() {
            out.push('-');
            out.push(c.to_ascii_lowercase());
        } else {
            if c.is_ascii_digit() && out.chars().last().is_some_and(|p| p.is_ascii_lowercase()) {
                out.push('-');
            }
            out.push(c);
        }
    }
    out
}

/// The layout keys' transform: `containerMax` to `container-max`.
fn layout_key(key: &str) -> String {
    let mut out = String::new();
    let mut previous: Option<char> = None;
    for c in key.chars() {
        if c.is_ascii_uppercase()
            && previous.is_some_and(|p| p.is_ascii_lowercase() || p.is_ascii_digit())
        {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
        previous = Some(c);
    }
    out
}

/// `rgb(hex)`: `parseInt(hex.slice(i, i + 2), 16)` for i = 1, 3, 5.
fn rgb(hex: &JsValue) -> Result<[f64; 3], JsError> {
    match hex {
        JsValue::String(s) => {
            Ok([1usize, 3, 5].map(|i| js::parse_int_hex(&js::slice(s, i, i.saturating_add(2)))))
        }
        JsValue::Undefined | JsValue::Null => Err(JsError::type_error(
            "Cannot read properties of undefined (reading 'slice')",
        )),
        _ => Err(JsError::type_error("hex.slice is not a function")),
    }
}

/// `rgba(hex, alpha)`: `rgba(r, g, b, Number(alpha.toFixed(3)))`.
fn rgba(hex: &JsValue, alpha: f64) -> Result<String, JsError> {
    let [r, g, b] = rgb(hex)?;
    let fixed = js::string_to_number(&js::to_fixed(alpha, k::ALPHA_PLACES));
    Ok(format!(
        "rgba({}, {}, {}, {})",
        js::number_to_string(r),
        js::number_to_string(g),
        js::number_to_string(b),
        js::number_to_string(fixed)
    ))
}

fn n(value: f64) -> String {
    js::number_to_string(value)
}

fn px(value: f64) -> String {
    format!("{}px", n(value))
}

// ---------------------------------------------------------------- reading `data`

/// `data.a.b.c` over `prismata.json`; a missing member is `null`, which every
/// place below treats as JavaScript treats `undefined`.
fn data(path: &[&str]) -> Json {
    let mut node = DATA;
    for key in path {
        node = node.get(key).copied().unwrap_or(Json::Null);
    }
    node
}

fn member(node: Json, key: &str) -> Json {
    node.get(key).copied().unwrap_or(Json::Null)
}

/// `Number(v)` for what `prismata.json` holds: a number, else `NaN`.
fn num_of(node: Json) -> f64 {
    match node {
        Json::Number(v) => v,
        _ => f64::NAN,
    }
}

/// `String(v)` for a value read from `prismata.json`.
fn text_of(node: Json) -> String {
    match node {
        Json::Number(v) => n(v),
        Json::Text(t) => t.to_owned(),
        Json::Bool(b) => if b { "true" } else { "false" }.to_owned(),
        Json::Null => "undefined".to_owned(),
        Json::Array(_) | Json::Object(_) => js::to_js_string(&to_js(node)),
    }
}

/// A static JSON value as a [`JsValue`].
fn to_js(node: Json) -> JsValue {
    match node {
        Json::Null => JsValue::Null,
        Json::Bool(b) => JsValue::Bool(b),
        Json::Number(v) => JsValue::Number(v),
        Json::Text(t) => JsValue::String(t.to_owned()),
        Json::Array(items) => JsValue::Array(items.iter().map(|i| to_js(*i)).collect()),
        Json::Object(pairs) => JsValue::Object(
            pairs
                .iter()
                .map(|(k, v)| ((*k).to_owned(), to_js(*v)))
                .collect(),
        ),
    }
}

/// `forMode(v)`: a `{light, dark}` pair's member for the mode, else `v`.
fn for_mode(node: Json, mode: &str) -> Json {
    match node {
        Json::Object(pairs) if pairs.iter().any(|(k, _)| *k == "light" || *k == "dark") => {
            member(node, mode)
        }
        other => other,
    }
}

// ---------------------------------------------------------------- colour arithmetic

/// `fmt(n)`: `Number(n.toFixed(4))`.
fn fmt(value: f64) -> f64 {
    js::string_to_number(&js::to_fixed(value, 4))
}

/// `rgbaOf(c, alpha)`.
fn rgba_of(c: [f64; 3], alpha: f64) -> String {
    format!(
        "rgba({}, {}, {}, {})",
        n(c[0]),
        n(c[1]),
        n(c[2]),
        n(fmt(alpha))
    )
}

/// `parseColour(css)`: a hex, or the numbers of an `rgb()` or `rgba()`.
fn parse_colour(css: &JsValue) -> Result<([f64; 3], f64), JsError> {
    let text = css
        .as_str()
        .ok_or_else(|| JsError::type_error("Cannot read properties of undefined (reading '0')"))?;
    if text.starts_with('#') {
        return Ok((rgb(css)?, 1.0));
    }
    let start = text.find('(').map_or(0, |i| i.saturating_add(1));
    let end = text.len().saturating_sub(1);
    let inner = text.get(start..end).unwrap_or_default();
    let parts: Vec<f64> = inner.split(',').map(js::string_to_number).collect();
    let at = |i: usize| parts.get(i).copied().unwrap_or(f64::NAN);
    Ok((
        [at(0), at(1), at(2)],
        if parts.len() > 3 { at(3) } else { 1.0 },
    ))
}

/// `mixRgb(base, target, amount)`, rounded per channel.
fn mix_rgb(base: [f64; 3], target: [f64; 3], amount: f64) -> [f64; 3] {
    let mut out = [0.0; 3];
    for ((o, b), t) in out.iter_mut().zip(base).zip(target) {
        *o = js::round(b + (t - b) * amount);
    }
    out
}

fn linear(v: f64) -> f64 {
    let v = v / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        math::pow((v + 0.055) / 1.055, 2.4)
    }
}

fn encode(v: f64) -> f64 {
    let e = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * math::pow(v, 1.0 / 2.4) - 0.055
    };
    js::max(0.0, js::min(255.0, js::round(e * 255.0)))
}

/// `drainRgb(c, k)`: `OKLab` lightness kept, a and b times `k` (R-52, R-54).
#[allow(
    clippy::many_single_char_names,
    reason = "named as prismata.js names them, to read beside it"
)]
fn drain_rgb(c: [f64; 3], k: f64) -> [f64; 3] {
    if k >= 1.0 {
        return c;
    }
    let [r, g, b] = c.map(linear);
    let l = math::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = math::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let q = math::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    let ll = 0.210_454_255_3 * l + 0.793_617_785 * m - 0.004_072_046_8 * q;
    let aa = (1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * q) * k;
    let bb = (0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * q) * k;
    let l3 = math::pow(ll + 0.396_337_777_4 * aa + 0.215_803_757_3 * bb, 3.0);
    let m3 = math::pow(ll - 0.105_561_345_8 * aa - 0.063_854_172_8 * bb, 3.0);
    let s3 = math::pow(ll - 0.089_484_177_5 * aa - 1.291_485_548 * bb, 3.0);
    [
        encode(4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3),
        encode(-1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3),
        encode(-0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701 * s3),
    ]
}

/// `chromaOf(hex)`: OKLCH chroma.
#[allow(
    clippy::many_single_char_names,
    reason = "named as prismata.js names them, to read beside it"
)]
fn chroma_of(hex: &JsValue) -> Result<f64, JsError> {
    let [r, g, b] = rgb(hex)?.map(linear);
    let l = math::cbrt(0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b);
    let m = math::cbrt(0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b);
    let q = math::cbrt(0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b);
    Ok(math::hypot(
        1.977_998_495_1 * l - 2.428_592_205 * m + 0.450_593_709_9 * q,
        0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766 * q,
    ))
}

/// `hexOf(c)`: `#RRGGBB`, upper case.
fn hex_of(c: [f64; 3]) -> String {
    let mut out = String::from("#");
    for v in c {
        let byte = if v.is_finite() && (0.0..=255.0).contains(&v) {
            // `encode` clamps and rounds, so the cast is exact.
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=255 and whole"
            )]
            let b = v as u8;
            b
        } else {
            0
        };
        let _ = write!(out, "{byte:02X}");
    }
    out
}

/// `straightStops(stops)`: eight straight mixes a segment, as Sketch draws a
/// gradient.
fn straight_stops(stops: &[([f64; 3], f64, f64)]) -> String {
    let mut out = Vec::new();
    for (i, (c, a, at)) in stops.iter().enumerate() {
        let Some((nc, na, nat)) = stops.get(i.saturating_add(1)) else {
            out.push(format!("{} {}%", rgba_of(*c, *a), n(fmt(at * 100.0))));
            continue;
        };
        for k in 0..8u8 {
            let t = f64::from(k) / 8.0;
            let mut mixed = [0.0; 3];
            for ((m, v), w) in mixed.iter_mut().zip(c).zip(nc) {
                *m = js::round(v + (w - v) * t);
            }
            let alpha = a + (na - a) * t;
            out.push(format!(
                "{} {}%",
                rgba_of(mixed, alpha),
                n(fmt((at + (nat - at) * t) * 100.0))
            ));
        }
    }
    out.join(", ")
}

/// `px` inside `stateTokens`: `'0'` for zero, else `fmt(n)px`.
fn state_px(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        format!("{}px", n(fmt(value)))
    }
}

/// One shadow layer, resolved to a colour.
#[derive(Debug, Clone, Copy)]
struct Layer {
    inner: bool,
    x: f64,
    y: f64,
    blur: f64,
    rgb: [f64; 3],
    alpha: f64,
}

/// `INNER_BLUR`: Sketch draws a blur radius R as a Gaussian of sigma 0.435R
/// where CSS draws sigma R/2 (B-7, Stage 7).
const INNER_BLUR: f64 = 2.0 * 0.435;

fn layer_css(l: &Layer, rimmed: bool) -> String {
    let blur = if l.inner {
        js::string_to_number(&js::to_fixed(l.blur * INNER_BLUR, 4))
    } else {
        l.blur
    };
    format!(
        "{}{} {} {}{} {}",
        if l.inner { "inset " } else { "" },
        state_px(l.x),
        state_px(l.y),
        state_px(blur),
        if rimmed && l.inner { " -1px" } else { "" },
        rgba_of(l.rgb, l.alpha)
    )
}

/// `sketchOrder`: Sketch paints last-on-top, CSS first-on-top.
fn sketch_order(list: &[Layer], rimmed: bool) -> String {
    list.iter()
        .rev()
        .map(|l| layer_css(l, rimmed))
        .collect::<Vec<_>>()
        .join(", ")
}

fn geometry(l: &Layer) -> String {
    format!(
        "{}|{}|{}|{}",
        u8::from(l.inner),
        n(fmt(l.x)),
        n(fmt(l.y)),
        n(fmt(l.blur))
    )
}

/// `align(lists)`: every list on one list of slots, a missing layer a
/// transparent twin, so two lists animate layer by layer.
fn align(lists: &[Vec<Layer>]) -> Vec<Vec<Layer>> {
    let ids = |list: &[Layer]| -> Vec<String> {
        let mut seen: Vec<(String, usize)> = Vec::new();
        list.iter()
            .map(|l| {
                let g = geometry(l);
                let count = if let Some(slot) = seen.iter_mut().find(|(k, _)| *k == g) {
                    slot.1 = slot.1.saturating_add(1);
                    slot.1
                } else {
                    seen.push((g.clone(), 1));
                    1
                };
                format!("{g}#{count}")
            })
            .collect()
    };
    let mut slots: Vec<(String, Layer)> = Vec::new();
    for list in lists {
        let mut at: isize = -1;
        for (l, id) in list.iter().zip(ids(list)) {
            let i = if let Some(i) = slots.iter().position(|(x, _)| *x == id) {
                isize::try_from(i).unwrap_or(isize::MAX)
            } else {
                let place = usize::try_from(at.saturating_add(1)).unwrap_or(0);
                slots.insert(place.min(slots.len()), (id, Layer { alpha: 0.0, ..*l }));
                at.saturating_add(1)
            };
            at = at.max(i);
        }
    }
    lists
        .iter()
        .map(|list| {
            let by_id: Vec<(String, Layer)> =
                ids(list).into_iter().zip(list.iter().copied()).collect();
            slots
                .iter()
                .map(|(id, twin)| {
                    by_id
                        .iter()
                        .rev()
                        .find(|(k, _)| k == id)
                        .map_or(*twin, |(_, l)| *l)
                })
                .collect()
        })
        .collect()
}

/// `resolve(value, mode)`: every custom property, in core's order.
///
/// # Errors
/// A palette object that passes `isPaletteEntry` but lacks a role `resolve()`
/// reads throws in core; the port returns that error.
#[allow(
    clippy::too_many_lines,
    clippy::many_single_char_names,
    clippy::similar_names,
    reason = "one row per resolved property, in core's order, named as prismata.js names them, to read beside it"
)]
pub fn resolve(value: &JsValue, mode: &JsValue) -> Result<Vec<(String, JsValue)>, JsError> {
    let s = normalize(value);
    let dark = mode.as_str() == Some("dark");
    let mode_name = if dark { "dark" } else { "light" };
    let pick = |light: f64, dark_value: f64| if dark { dark_value } else { light };

    // p0: the palette's roles for the mode, as written.
    let p0_roles: Vec<(String, JsValue)> = match &s.palette {
        PaletteChoice::Named(name) => match to_js(data(&["palettes", name, "modes", mode_name])) {
            JsValue::Object(pairs) => pairs,
            _ => return Err(JsError::type_error("unknown palette")),
        },
        PaletteChoice::Entry(entry) => match entry.get("modes").get(mode_name) {
            JsValue::Object(pairs) => pairs.clone(),
            _ => Vec::new(),
        },
    };
    let lookup = |roles: &[(String, JsValue)], role: &str| {
        roles
            .iter()
            .rev()
            .find(|(k, _)| k == role)
            .map_or(JsValue::Undefined, |(_, v)| v.clone())
    };
    let p0 = |role: &str| lookup(&p0_roles, role);

    // The atmosphere's level (R-52): the light roles keep max(t, floor) of
    // their chroma below 100.
    let level = s.atmosphere;
    let core_level = level * num_of(data(&["atmosphere", "coreFactor"]));
    let floor = num_of(data(&["atmosphere", "floor"]));
    let keep = if level < 100.0 {
        js::max(level / k::PERCENT, floor)
    } else {
        1.0
    };
    let mut p_roles = p0_roles.clone();
    if keep < 1.0 {
        for role in ["decorative", "companion", "glow"] {
            let value = p0(role);
            if value.truthy() {
                let drained = JsValue::String(hex_of(drain_rgb(rgb(&value)?, keep)));
                if let Some(slot) = p_roles.iter_mut().rev().find(|(k, _)| k == role) {
                    slot.1 = drained;
                }
            }
        }
    }
    let p = |role: &str| lookup(&p_roles, role);
    let shade = |c: [f64; 3]| if keep < 1.0 { drain_rgb(c, keep) } else { c };
    let e = s.elevation / k::PERCENT;
    let tint = s.translucency / k::PERCENT;
    let ms = |duration: f64| -> String {
        let value = if s.reduce_motion {
            0.0
        } else {
            js::round(
                js::min(flat::motion::MAX_DURATION, duration / s.motion_speed)
                    * k::DURATION_PRECISION,
            ) / k::DURATION_PRECISION
        };
        format!("{}{}", n(value), k::MS)
    };

    let mut t = Tokens::default();
    for (key, value) in &p_roles {
        t.set(format!("--pr-{}", camel_to_kebab(key)), value.clone());
    }

    // The shadow ink: the base mixed towards the companion, then drained as a
    // whole; the alpha untouched.
    let base = if dark {
        k::SHADOW_BASE_DARK
    } else {
        k::SHADOW_BASE_LIGHT
    };
    let mix_into = |base: [f64; 3], tint: [f64; 3], amount: f64| mix_rgb(base, tint, amount);
    let amount = pick(k::SHADOW_TINT_LIGHT, k::SHADOW_TINT_DARK);
    let tinted = shade(mix_into(base, rgb(&p0("companion"))?, amount));
    let [tr, tg, tb] = tinted.map(n);
    let ink = |alpha: &str| format!("rgba({tr}, {tg}, {tb}, {alpha})");
    let shadow = ink(if dark {
        k::SHADOW_CAST_ALPHA.1
    } else {
        k::SHADOW_CAST_ALPHA.0
    });
    let contact = ink(if dark {
        k::SHADOW_CONTACT_ALPHA.1
    } else {
        k::SHADOW_CONTACT_ALPHA.0
    });
    let highlight = if dark { k::HIGHLIGHT.1 } else { k::HIGHLIGHT.0 };

    // `layerInk`: an elevation layer's ink as CSS.
    let layer_ink = |ink_node: Json| -> Result<String, JsError> {
        let role = member(ink_node, "role");
        let alpha = member(ink_node, "alpha");
        let strength = member(ink_node, "strength");
        let has = |v: Json| !v.is_null();
        match role.as_str() {
            Some("contact") => Ok(if has(alpha) {
                ink(&text_of(alpha))
            } else if has(strength) {
                ink(&n(fmt_places(pick(0.15, 0.50) * num_of(strength))))
            } else {
                contact.clone()
            }),
            Some("cast") => Ok(if has(alpha) {
                ink(&text_of(alpha))
            } else if has(strength) {
                ink(&n(fmt_places(pick(0.18, 0.55) * num_of(strength))))
            } else {
                shadow.clone()
            }),
            Some("highlight") => Ok(if has(alpha) {
                format!("rgba(255, 255, 255, {})", text_of(alpha))
            } else {
                highlight.to_owned()
            }),
            _ => {
                let role = role.as_str().unwrap_or("undefined");
                let own = rgb(&p0(role))?;
                let toward = member(ink_node, "toward");
                let c = match toward.as_str() {
                    Some(direction) => shade(mix_into(
                        own,
                        if direction == "black" {
                            [0.0; 3]
                        } else {
                            [255.0; 3]
                        },
                        num_of(member(ink_node, "amount")),
                    )),
                    None => shade(own),
                };
                Ok(format!(
                    "rgba({}, {}, {}, {})",
                    n(c[0]),
                    n(c[1]),
                    n(c[2]),
                    text_of(alpha)
                ))
            }
        }
    };
    // `resting(level)`: the resting shadow, the outer layers scaled by the
    // elevation setting.
    let resting = |level: &str| -> Result<String, JsError> {
        let mut out = Vec::new();
        for l in data(&["elevation", level, mode_name])
            .as_array()
            .unwrap_or(&[])
        {
            let x = match member(*l, "x") {
                Json::Number(v) if v != 0.0 => v,
                _ => 0.0,
            };
            let y = num_of(member(*l, "y"));
            let blur = num_of(member(*l, "blur"));
            let colour = layer_ink(member(*l, "ink"))?;
            out.push(if member(*l, "inner") == Json::Bool(true) {
                format!("inset {} {} {} {colour}", px0(x), px0(y), px0(blur))
            } else {
                format!(
                    "{} {} {} {colour}",
                    px0(fmt(x * e)),
                    px0(fmt(y * e)),
                    px0(fmt(blur * e))
                )
            });
        }
        Ok(out.join(", "))
    };

    let surface = p("surface");
    let reduced_or = |raw: &JsValue, alpha: f64| -> Result<JsValue, JsError> {
        Ok(if s.reduced {
            raw.clone()
        } else {
            JsValue::String(rgba(raw, alpha)?)
        })
    };
    let dpx = |path: &[&str]| format!("{}px", text_of(data(path)));
    let dtext = |path: &[&str]| text_of(data(path));

    t.text(
        "--pr-font",
        if s.font == crate::preferences::Font::Manrope {
            "Manrope, system-ui, sans-serif"
        } else {
            "system-ui, sans-serif"
        },
    );
    t.text("--pr-radius", px(s.radius));
    t.text(
        "--pr-space",
        if s.density == crate::preferences::Density::Compact {
            "14px"
        } else {
            "20px"
        },
    );
    t.text("--pr-reading", dpx(&["typography", "readingSize"]));
    t.text(
        "--pr-leading",
        dtext(&["typography", "scale", "body", "leading"]),
    );
    t.set("--pr-foundation-muted", p("text"));
    t.text(
        "--pr-plastic-inactive",
        dtext(&["material", "plasticInactive", mode_name]),
    );
    t.text(
        "--pr-atmosphere-one",
        rgba(
            &p0("decorative"),
            core_level / k::PERCENT * pick(k::ATMOSPHERE_ONE.0, k::ATMOSPHERE_ONE.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-two",
        rgba(
            &p0("companion"),
            core_level / k::PERCENT * pick(k::ATMOSPHERE_TWO.0, k::ATMOSPHERE_TWO.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-glow",
        rgba(
            &p0("glow"),
            core_level / k::PERCENT * pick(k::ATMOSPHERE_GLOW.0, k::ATMOSPHERE_GLOW.1),
        )?,
    );
    // The spacing floors for the density (R-41, R-46), small controls' values,
    // and the field rim (R-50).
    let density = s.density.as_str();
    for (key, v) in data(&["floors", density]).as_object().unwrap_or(&[]) {
        if let Json::Number(v) = v {
            t.text(format!("--pr-floor-{}", camel_to_kebab(key)), px(*v));
        }
    }
    for (key, v) in data(&["floors", density, "small"])
        .as_object()
        .unwrap_or(&[])
    {
        t.text(
            format!("--pr-floor-small-{}", camel_to_kebab(key)),
            format!("{}px", text_of(*v)),
        );
    }
    t.text("--pr-field-rim", dpx(&["floors", "fieldRim", density]));
    // How far apart things are by what they are to each other (RS-1).
    for (key, v) in data(&["steps", density]).as_object().unwrap_or(&[]) {
        match v.as_object() {
            Some(ends) => {
                for (end, v) in ends {
                    t.text(format!("--pr-step-{key}-{end}"), px(num_of(*v)));
                }
            }
            None => t.text(format!("--pr-step-{key}"), px(num_of(*v))),
        }
    }
    t.text("--pr-target-min", px(num_of(data(&["target", "min"]))));
    // The sizing contract (CONTRACT §10): each minimum and maximum for the
    // density. The bubble's maximum is a share of its thread.
    for side in ["min", "max"] {
        for (key, v) in data(&["sizing", side]).as_object().unwrap_or(&[]) {
            let v = match v {
                Json::Object(_) => num_of(data(&["sizing", side, key, density])),
                v => num_of(*v),
            };
            t.text(
                format!("--pr-sizing-{side}-{}", camel_to_kebab(key)),
                if *key == "bubble" {
                    format!("{}%", n(v * k::PERCENT))
                } else {
                    px(v)
                },
            );
        }
    }
    t.text("--pr-atmosphere-level", n(level / k::PERCENT));
    t.text("--pr-atmosphere-hue", n(js::max(level / k::PERCENT, floor)));
    t.set("--pr-decorative-base", p0("decorative"));
    t.set("--pr-companion-base", p0("companion"));
    t.set("--pr-glow-base", p0("glow"));
    let core_factor = num_of(data(&["atmosphere", "coreFactor"]));
    t.text(
        "--pr-atmosphere-one-base",
        rgba(
            &p0("decorative"),
            core_factor * pick(k::ATMOSPHERE_ONE.0, k::ATMOSPHERE_ONE.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-two-base",
        rgba(
            &p0("companion"),
            core_factor * pick(k::ATMOSPHERE_TWO.0, k::ATMOSPHERE_TWO.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-glow-base",
        rgba(
            &p0("glow"),
            core_factor * pick(k::ATMOSPHERE_GLOW.0, k::ATMOSPHERE_GLOW.1),
        )?,
    );
    let frost_alpha = js::min(k::FROST_CAP, tint + k::FROST_LIFT);
    t.set("--pr-frost-fill", reduced_or(&surface, frost_alpha)?);
    let glass_opacity = num_of(data(&["material", "glassOpacity"]));
    let content_opacity = num_of(data(&["material", "contentOpacity"]));
    t.set("--pr-glass-fill", reduced_or(&surface, glass_opacity)?);
    t.set("--pr-content-fill", reduced_or(&surface, content_opacity)?);
    let own = if p("contentOwnSurface").truthy() {
        p("contentOwnSurface")
    } else {
        p("primarySoft")
    };
    t.set("--pr-content-own-base", own.clone());
    t.set("--pr-content-own-fill", reduced_or(&own, content_opacity)?);
    t.text(
        "--pr-content-feather",
        if s.reduced {
            "0px".to_owned()
        } else {
            dpx(&["material", "contentFeather"])
        },
    );
    t.text("--pr-haze-inset", dpx(&["component", "haze", "inset"]));
    t.text(
        "--pr-action-disabled-opacity",
        dtext(&["component", "action", "disabledOpacity"]),
    );
    t.text(
        "--pr-choice-box-size",
        dpx(&["component", "choice", "boxSize"]),
    );
    t.text(
        "--pr-choice-box-radius",
        dpx(&["component", "choice", "boxRadius"]),
    );
    t.text(
        "--pr-switch-track-width",
        dpx(&["component", "switch", "trackWidth"]),
    );
    t.text(
        "--pr-switch-track-height",
        dpx(&["component", "switch", "trackHeight"]),
    );
    for (key, field) in [
        ("stroke", "stroke"),
        ("hairline", "hairline"),
        ("point-min", "pointMin"),
        ("point-max", "pointMax"),
        ("bar-radius", "barRadius"),
        ("cell-gap", "cellGap"),
    ] {
        t.text(
            format!("--pr-chart-{key}"),
            dpx(&["component", "chart", field]),
        );
    }
    for (key, field) in [
        ("ring-thickness", "ringThickness"),
        ("fill-opacity", "fillOpacity"),
        ("link-opacity", "linkOpacity"),
    ] {
        t.text(
            format!("--pr-chart-{key}"),
            dtext(&["component", "chart", field]),
        );
    }
    t.text(
        "--pr-chart-gauge-sweep",
        format!("{}deg", dtext(&["component", "chart", "gaugeSweep"])),
    );
    t.text(
        "--pr-progress-ring-stroke",
        dpx(&["component", "progress", "ringStroke"]),
    );
    t.text("--pr-icon-scale", dtext(&["component", "icon", "scale"]));
    t.text(
        "--pr-symbol-well-size",
        px(k::SYMBOL_WELL_BASE + num_of(data(&["component", "icon", "well"]))),
    );
    t.text("--pr-icon-field", dpx(&["component", "icon", "field"]));
    t.set("--pr-content-muted", p("muted"));
    t.set("--pr-content-own-text", p("onPrimarySoft"));
    t.text(
        "--pr-stone-feather",
        if s.reduced {
            "0px".to_owned()
        } else {
            dpx(&["material", "stoneFeather"])
        },
    );
    t.text(
        "--pr-scrollbar-width",
        dpx(&["component", "scrollbar", "width"]),
    );
    t.text(
        "--pr-scrollbar-thumb-min",
        dpx(&["component", "scrollbar", "thumbMinLength"]),
    );
    t.text(
        "--pr-scrollbar-inset",
        dpx(&["component", "scrollbar", "inset"]),
    );
    t.text(
        "--pr-scroll-fade",
        dpx(&["component", "scrollArea", "fadeDepth"]),
    );
    t.text(
        "--pr-scroll-area-inset",
        dpx(&["component", "scrollArea", "inset"]),
    );
    t.text(
        "--pr-overlay-arrow-size",
        dpx(&["component", "overlayArrow", "size"]),
    );
    t.text(
        "--pr-overlay-arrow-radius",
        dpx(&["component", "overlayArrow", "radius"]),
    );
    t.text(
        "--pr-overlay-max-width",
        dpx(&["component", "overlay", "maxWidth"]),
    );
    t.text(
        "--pr-overlay-tooltip-max-width",
        dpx(&["component", "overlay", "tooltipMaxWidth"]),
    );
    t.text(
        "--pr-control-edge",
        rgba(&p("outline"), k::CONTROL_EDGE_ALPHA)?,
    );
    t.text(
        "--pr-control-color",
        format!(
            "color-mix(in srgb,var(--pr-decorative) {}%,transparent)",
            n(pick(k::CONTROL_COLOR_MIX.0, k::CONTROL_COLOR_MIX.1))
        ),
    );
    t.text(
        "--pr-control-light",
        format!(
            "color-mix(in srgb,var(--pr-glow) {}%,transparent)",
            n(pick(k::CONTROL_LIGHT_MIX.0, k::CONTROL_LIGHT_MIX.1))
        ),
    );
    t.set("--pr-focus-core", p("primary"));
    t.text("--pr-focus-core-width", k::FOCUS_CORE_WIDTH);
    t.text("--pr-focus-core-offset", k::FOCUS_CORE_OFFSET);
    let feathers = if dark {
        k::FOCUS_FEATHERS.1
    } else {
        k::FOCUS_FEATHERS.0
    };
    for (i, pct) in feathers.iter().enumerate() {
        t.text(
            format!("--pr-focus-feather-{}", i.saturating_add(1)),
            rgba(&p("primary"), pct / k::PERCENT)?,
        );
    }
    t.text(
        "--pr-focus-shadow",
        rgba(&p("decorative"), k::FOCUS_SHADOW_ALPHA)?,
    );
    let mut ring: Vec<String> = k::FOCUS_RING_HALO
        .iter()
        .map(|(blur, spread, i)| {
            format!(
                "0 0 {}px {}px var(--pr-focus-feather-{})",
                n(*blur),
                n(*spread),
                n(*i)
            )
        })
        .collect();
    ring.extend(k::FOCUS_RING_LIFT.iter().map(|l| (*l).to_owned()));
    t.text("--pr-focus-ring", ring.join(","));
    for (key, v) in data(&["spacing"]).as_object().unwrap_or(&[]) {
        t.text(format!("--pr-spacing-{key}"), format!("{}px", text_of(*v)));
    }
    let reading = num_of(data(&["typography", "readingSize"]));
    let compact = s.density == crate::preferences::Density::Compact;
    for (step, v) in data(&["typography", "scale"]).as_object().unwrap_or(&[]) {
        let lead = js::round(
            num_of(member(*v, "leading")) * if compact { k::COMPACT_LEADING } else { 1.0 } * 1000.0,
        ) / 1000.0;
        t.text(
            format!("--pr-text-{step}-size"),
            px(js::round(reading * num_of(member(*v, "ratio")) * 100.0) / 100.0),
        );
        t.text(format!("--pr-text-{step}-leading"), n(lead));
        t.text(
            format!("--pr-text-{step}-tracking"),
            text_of(member(*v, "tracking")),
        );
    }
    for (key, v) in data(&["component", "layout"]).as_object().unwrap_or(&[]) {
        t.text(
            format!("--pr-layout-{}", layout_key(key)),
            format!("{}px", text_of(*v)),
        );
    }
    t.set(
        "--pr-scrollbar-frost-thumb",
        if s.reduced {
            p("text")
        } else {
            JsValue::String(rgba(&p("text"), 0.55)?)
        },
    );
    t.set(
        "--pr-scrollbar-resin-thumb",
        if s.reduced {
            p("primary")
        } else {
            JsValue::String(rgba(&p("primary"), 0.80)?)
        },
    );
    t.set(
        "--pr-scrollbar-track",
        if s.reduced {
            p("surfaceAlt")
        } else {
            JsValue::String(rgba(&p("outline"), 0.12)?)
        },
    );
    t.set(
        "--pr-scroll-area-thumb",
        if s.reduced {
            p("muted")
        } else {
            JsValue::String(rgba(&p("muted"), 0.60)?)
        },
    );
    t.set(
        "--pr-scroll-area-track",
        if s.reduced {
            p("surfaceAlt")
        } else {
            JsValue::String(rgba(&p("muted"), 0.16)?)
        },
    );
    let mirage = to_js(data(&["material", "mirageColor"]));
    let mirage_opacity = num_of(data(&["material", "mirageOpacity"]));
    t.text("--pr-overlay-dim", rgba(&mirage, mirage_opacity)?);
    t.text("--pr-mirage-fill", rgba(&mirage, mirage_opacity)?);
    let stone_alpha = num_of(data(&[
        "material",
        if dark { "labelVeilDark" } else { "labelVeil" },
    ]));
    t.set("--pr-label-fill", reduced_or(&surface, stone_alpha)?);
    t.text(
        "--pr-frost-blur",
        if s.reduced {
            "0px".to_owned()
        } else {
            dpx(&["material", "frostBlur"])
        },
    );
    t.text(
        "--pr-glass-blur",
        if s.reduced {
            "0px".to_owned()
        } else {
            dpx(&["material", "glassBlur"])
        },
    );
    t.text(
        "--pr-frost-saturation",
        format!("{}%", dtext(&["material", "frostSaturation"])),
    );
    t.text(
        "--pr-glass-saturation",
        format!("{}%", dtext(&["material", "glassSaturation"])),
    );
    t.text("--pr-grain-opacity", dtext(&["material", "grainOpacity"]));
    t.text(
        "--pr-frost-distortion",
        dtext(&["material", "frostDistortion"]),
    );
    t.text("--pr-frost-depth", dtext(&["material", "frostDepth"]));
    t.text(
        "--pr-resin-distortion",
        dtext(&["material", "resinDistortion"]),
    );
    t.text("--pr-resin-depth", dtext(&["material", "resinDepth"]));
    t.text(
        "--pr-glass-brightness",
        if s.reduced {
            "1".to_owned()
        } else {
            dtext(&["material", "glassBrightness", mode_name])
        },
    );
    t.text(
        "--pr-edge",
        rgba(&p("outline"), pick(k::EDGE_ALPHA.0, k::EDGE_ALPHA.1))?,
    );
    t.text("--pr-rim", highlight);
    t.text(
        "--pr-dialog-rim",
        if dark { k::DIALOG_RIM_DARK } else { highlight },
    );
    t.text("--pr-shadow-contact", contact.clone());
    t.text("--pr-shadow-cast", shadow.clone());
    for level in ["content", "panel", "float", "raised", "dipped"] {
        t.text(format!("--pr-shadow-{level}"), resting(level)?);
    }
    let dms = |key: &str| ms(num_of(data(&["motion", key])));
    t.text("--pr-press", dms("press"));
    t.text("--pr-state", dms("state"));
    t.text("--pr-spatial", dms("spatial"));
    t.text("--pr-exit", dms("exit"));
    t.text(
        "--pr-motion-enabled",
        if s.reduce_motion { "0" } else { "1" },
    );
    for key in ["panel", "floating", "content", "exit"] {
        t.text(
            format!("--pr-travel-{key}"),
            dpx(&["motion", "distance", key]),
        );
    }
    for key in ["enter", "settle", "exit"] {
        t.text(
            format!("--pr-ease-{key}"),
            dtext(&["motion", "easing", key]),
        );
    }
    for (name, pair) in data(&["status", mode_name]).as_object().unwrap_or(&[]) {
        t.text(format!("--pr-{name}-ink"), text_of(member(*pair, "ink")));
        t.text(
            format!("--pr-{name}-surface"),
            text_of(member(*pair, "surface")),
        );
    }
    for name in ["material", "liquid", "flow", "departure"] {
        t.text(format!("--pr-{name}"), dms(name));
    }
    for name in ["depth", "feather"] {
        t.text(
            format!("--pr-travel-{name}"),
            dpx(&["motion", "distance", name]),
        );
    }
    t.text("--pr-motion-max-travel", dpx(&["motion", "maxTravel"]));
    t.text("--pr-motion-speed", n(s.motion_speed));
    t.text(
        "--pr-motion-max-duration",
        format!("{}ms", dtext(&["motion", "maxDuration"])),
    );
    // Named material exports, keeping the legacy names for existing adopters.
    let aliases = [
        ("plastic-fill", "canvas"),
        ("resin-fill", "glass-fill"),
        ("resin-blur", "glass-blur"),
        ("resin-saturation", "glass-saturation"),
        ("haze-fill", "content-fill"),
        ("haze-feather", "content-feather"),
        ("haze-own-fill", "content-own-fill"),
        ("stone-fill", "label-fill"),
    ];
    for (name, legacy) in aliases {
        let value = t.get(&format!("--pr-{legacy}"));
        t.set(format!("--pr-{name}"), value);
    }

    // The five overlays (R-20), and each one's accessible, opaque form.
    let canvas = rgb(&p("canvas"))?;
    let accessible_opacity = text_of(data(&["overlay", "accessible", "opacity"]));
    let own_overlay = |steps: &[([f64; 3], f64)]| -> String {
        let mut c = canvas;
        for (colour, a) in steps {
            for (v, w) in c.iter_mut().zip(colour) {
                *v = *v * (1.0 - a) + w * a;
            }
        }
        let r = c.map(js::round);
        format!(
            "rgba({}, {}, {}, {accessible_opacity})",
            n(r[0]),
            n(r[1]),
            n(r[2])
        )
    };
    let surf_rgb = rgb(&surface)?;
    let mirage_rgb = rgb(&mirage)?;
    let resin_fill = rgba(&surface, glass_opacity)?;
    let glimmer_dim = num_of(data(&["overlay", "glimmer", "dim"]));
    let half_mirage = rgba(&mirage, mirage_opacity * glimmer_dim)?;
    let frost_fill = rgba(&surface, frost_alpha)?;
    let oasis_fill = rgba(
        &surface,
        content_opacity * num_of(data(&["overlay", "oasis", "opacity"])),
    )?;
    let stone_fill = rgba(&surface, stone_alpha)?;
    let sky_paint = format!(
        "var(--pr-atmosphere-image) {}",
        js::to_js_string(&p("canvas"))
    );
    let overlays = [
        (
            "glimmer",
            format!("linear-gradient({resin_fill}, {resin_fill}), {half_mirage}"),
            own_overlay(&[
                (mirage_rgb, mirage_opacity * glimmer_dim),
                (surf_rgb, glass_opacity),
            ]),
        ),
        (
            "reverie",
            frost_fill,
            own_overlay(&[(surf_rgb, frost_alpha)]),
        ),
        (
            "oasis",
            oasis_fill,
            own_overlay(&[(surf_rgb, content_opacity)]),
        ),
        ("aura", stone_fill, own_overlay(&[(surf_rgb, stone_alpha)])),
        ("sky", sky_paint.clone(), sky_paint),
    ];
    for (name, paint, accessible) in overlays {
        t.text(
            format!("--pr-overlay-{name}"),
            if s.reduced { accessible.clone() } else { paint },
        );
        t.text(format!("--pr-overlay-{name}-accessible"), accessible);
    }
    t.text(
        "--pr-overlay-grain",
        if s.reduced { "none" } else { "initial" },
    );

    state_tokens(&s, mode_name, &mut t, e, &layer_ink, &p0)?;
    Ok(t.0)
}

/// `fmt` for an alpha `prismata.js` rounds to four places with `Number(x.toFixed(4))`.
fn fmt_places(value: f64) -> f64 {
    fmt(value)
}

/// `px` inside `resolve`: `'0'` for zero, else the number and `px`.
fn px0(value: f64) -> String {
    if value == 0.0 {
        "0".to_owned()
    } else {
        px(value)
    }
}

/// `stateTokens(s, mode, p, tokens, e, layerInk)`: the states of a control,
/// resolved from the record's neutral recipes (Stage 3).
#[allow(
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::type_complexity,
    reason = "one row per resolved property, in core's order, named as prismata.js names them, to read beside it"
)]
fn state_tokens(
    s: &crate::preferences::Preferences,
    mode: &str,
    t: &mut Tokens,
    e: f64,
    layer_ink: &dyn Fn(Json) -> Result<String, JsError>,
    p0: &dyn Fn(&str) -> JsValue,
) -> Result<(), JsError> {
    let dark = mode == "dark";
    let ctl = data(&["control"]);
    let ruled = data(&["control", "darkProposals", "ruled"]);
    let e_default = num_of(data(&["default", "elevation"])) / k::PERCENT;
    let token = |t: &Tokens, role: &str| t.get(&format!("--pr-{role}"));
    let role_rgb = |t: &Tokens, role: &str| -> Result<[f64; 3], JsError> {
        Ok(parse_colour(&token(t, role))?.0)
    };
    // `inkOf`: a role, optionally moved toward black, white or another role.
    let ink_of = |t: &Tokens, ink: Json| -> Result<[f64; 3], JsError> {
        let base = role_rgb(t, member(ink, "role").as_str().unwrap_or("undefined"))?;
        let toward = member(ink, "toward");
        let Some(direction) = toward.as_str() else {
            return Ok(base);
        };
        let target = match direction {
            "black" => [0.0; 3],
            "white" => [255.0; 3],
            role => role_rgb(t, role)?,
        };
        Ok(mix_rgb(base, target, num_of(member(ink, "amount"))))
    };
    let fm = |v: Json| for_mode(v, mode);
    let scale_of = |v: Json| if v.is_null() { 1.0 } else { num_of(fm(v)) };

    // R-44 1A (P-41 A): neutral palettes draw dark hover and pressed boosted.
    let q9 = member(ruled, "q9");
    let neutral = dark
        && match &s.palette {
            PaletteChoice::Named(name) => member(q9, "palettes")
                .as_array()
                .unwrap_or(&[])
                .iter()
                .any(|v| v.as_str() == Some(name.as_str())),
            PaletteChoice::Entry(entry) => {
                chroma_of(entry.get("modes").get("light").get("primary"))?
                    <= num_of(data(&[
                        "control",
                        "darkProposals",
                        "q9",
                        "neutralRule",
                        "chromaMax",
                    ]))
            }
        };
    let boost_states = member(q9, "buttonStates");
    let boost_by = num_of(member(q9, "boost"));
    let boost = |layers: Vec<Layer>, state: &str| -> Vec<Layer> {
        let applies = neutral
            && (state == "face"
                || boost_states
                    .as_array()
                    .unwrap_or(&[])
                    .iter()
                    .any(|v| v.as_str() == Some(state)));
        if applies {
            layers
                .into_iter()
                .map(|l| Layer {
                    alpha: js::min(1.0, l.alpha * boost_by),
                    ..l
                })
                .collect()
        } else {
            layers
        }
    };
    // `layersOf(spec)`: a state's shadows, as the record's stateElevation().
    let layers_of = |t: &Tokens, spec: Json| -> Result<Vec<Layer>, JsError> {
        let base_name = member(spec, "base").as_str().unwrap_or("undefined");
        let mut base = Vec::new();
        for l in data(&["elevation", base_name, mode])
            .as_array()
            .unwrap_or(&[])
        {
            let (rgb, alpha) = parse_colour(&JsValue::String(layer_ink(member(*l, "ink"))?))?;
            base.push(Layer {
                inner: member(*l, "inner") == Json::Bool(true),
                x: match member(*l, "x") {
                    Json::Number(v) if v != 0.0 => v,
                    _ => 0.0,
                },
                y: num_of(member(*l, "y")),
                blur: num_of(member(*l, "blur")),
                rgb,
                alpha,
            });
        }
        let mut list = Vec::new();
        for inner in [false, true] {
            let rule = member(spec, if inner { "inner" } else { "outer" });
            let keep = member(rule, "keep");
            let or_one = |v: Json| match v {
                Json::Number(x) if x != 0.0 && !x.is_nan() => x,
                _ => 1.0,
            };
            for (i, l) in base.iter().filter(|l| l.inner == inner).enumerate() {
                // `keep.includes(i)`: same-value comparison of numbers.
                let index = f64::from(u32::try_from(i).unwrap_or(u32::MAX));
                if let Some(keep) = keep.as_array()
                    && !keep.iter().any(|v| num_of(*v).to_bits() == index.to_bits())
                {
                    continue;
                }
                let alpha = js::min(1.0, l.alpha * scale_of(member(rule, "alphaScale")));
                list.push(if inner {
                    Layer { alpha, ..*l }
                } else {
                    Layer {
                        inner,
                        x: l.x * e,
                        y: l.y * e * or_one(member(rule, "yScale")),
                        blur: l.blur * e * or_one(member(rule, "blurScale")),
                        rgb: l.rgb,
                        alpha,
                    }
                });
            }
        }
        for l in fm(member(spec, "add")).as_array().unwrap_or(&[]) {
            let inner = member(*l, "inner") == Json::Bool(true);
            let k_scale = if inner { 1.0 } else { e / e_default };
            list.push(Layer {
                inner,
                x: num_of(member(*l, "x")) * k_scale,
                y: num_of(member(*l, "y")) * k_scale,
                blur: num_of(member(*l, "blur")) * k_scale,
                rgb: ink_of(t, *l)?,
                alpha: num_of(fm(member(*l, "alpha"))),
            });
        }
        Ok(list)
    };

    let states = member(ctl, "states");
    let state_names = ["default", "hover", "pressed", "loading"];
    let mut lists = Vec::new();
    for st in state_names {
        let spec = if st == "default" {
            Json::Object(&[("base", Json::Text("float"))])
        } else {
            member(member(states, st), "elevation")
        };
        lists.push(boost(layers_of(t, spec)?, st));
    }
    let aligned = align(&lists);
    for (st, list) in state_names.iter().zip(&aligned) {
        let state = member(states, st);
        t.text(format!("--pr-button-{st}-shadow"), sketch_order(list, true));
        t.text(format!("--pr-button-{st}-glass"), sketch_order(list, false));
        let translate = match member(state, "translateY") {
            Json::Number(v) if v != 0.0 && !v.is_nan() => v,
            _ => 0.0,
        };
        t.text(
            format!("--pr-button-{st}-offset"),
            format!("{}px", n(fmt(translate))),
        );
        let light = member(state, "lightOpacity");
        t.text(
            format!("--pr-button-{st}-light-opacity"),
            if light.is_null() {
                "1".to_owned()
            } else {
                text_of(light)
            },
        );
    }
    t.text(
        "--pr-button-pressed-pad-squeeze",
        format!(
            "{}px",
            text_of(member(member(states, "pressed"), "padSqueeze"))
        ),
    );
    // Hover's convex shell, and the bulge across the pad.
    let hover = member(states, "hover");
    let convex_node = member(hover, "convex");
    let convex = fm(convex_node);
    let stop_of = |t: &Tokens, st: Json, at: f64| -> Result<([f64; 3], f64, f64), JsError> {
        Ok((ink_of(t, st)?, num_of(fm(member(st, "alpha"))), at))
    };
    let convex_stops = [
        stop_of(t, member(convex, "from"), 0.0)?,
        stop_of(t, member(convex, "to"), 1.0)?,
    ];
    t.text(
        "--pr-button-hover-convex",
        format!(
            "linear-gradient({}deg, {})",
            text_of(member(convex_node, "angle")),
            straight_stops(&convex_stops)
        ),
    );
    let face_node = member(hover, "face");
    let face = member(face_node, mode);
    let mut face_stops = Vec::new();
    for st in member(face, "stops").as_array().unwrap_or(&[]) {
        face_stops.push(stop_of(t, *st, num_of(member(*st, "at")))?);
    }
    t.text(
        "--pr-button-hover-face",
        format!(
            "linear-gradient({}deg, {})",
            text_of(member(face_node, "angle")),
            straight_stops(&face_stops)
        ),
    );
    let mut face_inner = Vec::new();
    for l in member(face, "inner").as_array().unwrap_or(&[]) {
        face_inner.push(Layer {
            inner: true,
            x: num_of(member(*l, "x")),
            y: num_of(member(*l, "y")),
            blur: num_of(member(*l, "blur")),
            rgb: ink_of(t, *l)?,
            alpha: num_of(member(*l, "alpha")),
        });
    }
    t.text(
        "--pr-button-hover-face-shadow",
        sketch_order(&boost(face_inner, "face"), false),
    );
    // R-44 2A, 3A and 4A.
    let lift = member(member(ruled, "q10"), "lift");
    let lift_rgb = member(lift, "rgb").as_array().unwrap_or(&[]);
    let channel = |i: usize| lift_rgb.get(i).map_or(f64::NAN, |v| num_of(*v));
    t.text(
        "--pr-quiet-dark-wash",
        if dark {
            rgba_of(
                [channel(0), channel(1), channel(2)],
                num_of(member(lift, "alpha")),
            )
        } else {
            "transparent".to_owned()
        },
    );
    let danger_rim = if dark {
        token(
            t,
            member(member(ruled, "q14"), "rim")
                .as_str()
                .unwrap_or("undefined"),
        )
    } else {
        JsValue::String("initial".to_owned())
    };
    t.set("--pr-button-danger-hover-rim", danger_rim);
    let lit = if dark {
        ink_of(t, member(member(ruled, "q11"), "lit"))?
    } else {
        [255.0; 3]
    };
    t.text(
        "--pr-resin-inner-light",
        format!("rgb({}, {}, {})", n(lit[0]), n(lit[1]), n(lit[2])),
    );
    let top_light = data(&["elevation", "float", mode])
        .as_array()
        .unwrap_or(&[])
        .iter()
        .find(|l| member(**l, "inner") == Json::Bool(true))
        .copied()
        .unwrap_or(Json::Null);
    let (top_rgb, top_alpha) =
        parse_colour(&JsValue::String(layer_ink(member(top_light, "ink"))?))?;
    t.text("--pr-shell-rim-light", rgba_of(top_rgb, top_alpha));
    t.text(
        "--pr-state-quiet-opacity",
        text_of(member(member(states, "disabled"), "opacity")),
    );
    let selected = member(ctl, "selectedTint");
    t.text(
        "--pr-selected-tint",
        rgba_of(
            role_rgb(t, member(selected, "role").as_str().unwrap_or("undefined"))?,
            num_of(member(member(selected, "alpha"), mode)),
        ),
    );
    // The skeleton: its bone (R-44 5A) and the band across the group (R-8).
    let skeleton = member(ctl, "skeleton");
    let bone = member(member(skeleton, "bone"), mode);
    let bone_value = if member(bone, "toward").is_null() {
        token(t, member(bone, "role").as_str().unwrap_or("undefined"))
    } else {
        let c = ink_of(t, bone)?;
        JsValue::String(format!("rgb({}, {}, {})", n(c[0]), n(c[1]), n(c[2])))
    };
    t.set("--pr-skeleton-bone", bone_value);
    let glint = member(skeleton, "glint");
    let mut glint_stops = Vec::new();
    for st in member(member(glint, mode), "stops")
        .as_array()
        .unwrap_or(&[])
    {
        let item = |i: usize| {
            st.as_array()
                .and_then(|a| a.get(i))
                .copied()
                .unwrap_or(Json::Null)
        };
        glint_stops.push((
            role_rgb(t, item(1).as_str().unwrap_or("undefined"))?,
            num_of(item(2)),
            num_of(item(0)),
        ));
    }
    t.text(
        "--pr-skeleton-glint",
        format!("linear-gradient(90deg, {})", straight_stops(&glint_stops)),
    );
    let width = num_of(member(glint, "width"));
    t.text(
        "--pr-skeleton-glint-width",
        format!("{}%", n(fmt(width * 100.0))),
    );
    t.text("--pr-skeleton-band", n(width));
    // The loading ring (R-6, R-12).
    let loading = member(states, "loading");
    let progress = member(loading, "progress");
    let arc = member(progress, "arc").as_array().unwrap_or(&[]);
    let comet = |t: &Tokens,
                 colour_of: &dyn Fn(&Tokens, &str) -> Result<[f64; 3], JsError>|
     -> Result<String, JsError> {
        let mut parts = Vec::new();
        for st in arc {
            let item = |i: usize| {
                st.as_array()
                    .and_then(|a| a.get(i))
                    .copied()
                    .unwrap_or(Json::Null)
            };
            parts.push(format!(
                "{} {}%",
                rgba_of(
                    colour_of(t, item(1).as_str().unwrap_or("undefined"))?,
                    num_of(item(2))
                ),
                n(fmt(num_of(item(0)) * 100.0))
            ));
        }
        Ok(format!("conic-gradient(from 90deg, {})", parts.join(", ")))
    };
    let arc_ink = comet(t, &|t, role| role_rgb(t, role))?;
    t.text("--pr-loading-ring-arc-ink", arc_ink);
    let (track_rgb, track_alpha) = parse_colour(&token(
        t,
        member(member(progress, "track"), "role")
            .as_str()
            .unwrap_or("undefined"),
    ))?;
    t.text(
        "--pr-loading-ring-track-ink",
        rgba_of(track_rgb, track_alpha),
    );
    let ink_track_alpha = num_of(member(progress, "inkTrackAlpha"));
    for (variant, ink) in member(progress, "inkOn").as_object().unwrap_or(&[]) {
        let role = ink.as_str().unwrap_or("undefined");
        let fixed = role_rgb(t, role)?;
        let arc_ink = comet(t, &|_, _| Ok(fixed))?;
        t.text(format!("--pr-loading-ring-{variant}-arc-ink"), arc_ink);
        t.text(
            format!("--pr-loading-ring-{variant}-track-ink"),
            rgba_of(fixed, ink_track_alpha),
        );
    }
    let tinted = t.get("--pr-loading-ring-primary-track-ink");
    t.set("--pr-loading-ring-tinted-track", tinted);
    let size = num_of(member(progress, "size"));
    let gap = num_of(member(progress, "gap"));
    t.text("--pr-loading-ring-size", px(size));
    t.text(
        "--pr-loading-ring-stroke",
        format!("{}px", text_of(member(progress, "stroke"))),
    );
    t.text("--pr-loading-ring-gap", px(gap));
    t.text("--pr-loading-ring-slot", px(size + gap));
    let first_frame = member(progress, "frames")
        .as_array()
        .and_then(|f| f.first())
        .copied()
        .unwrap_or(Json::Null);
    t.text(
        "--pr-loading-ring-still-rotation",
        format!("{}deg", text_of(first_frame)),
    );
    let max_duration = num_of(data(&["motion", "maxDuration"]));
    let timed = |v: f64| -> String {
        let value = if s.reduce_motion {
            0.0
        } else {
            js::round(js::min(max_duration, v / s.motion_speed) * 100.0) / 100.0
        };
        format!("{}ms", n(value))
    };
    for way in ["enter", "exit"] {
        for tr in member(member(member(loading, "transitions"), way), "tracks")
            .as_array()
            .unwrap_or(&[])
        {
            let part = text_of(member(*tr, "part"));
            t.text(
                format!("--pr-loading-{way}-{part}-delay"),
                timed(num_of(member(*tr, "delay"))),
            );
            let own = member(*tr, "ms");
            let length = if own.is_null() {
                num_of(data(&[
                    "motion",
                    member(*tr, "duration").as_str().unwrap_or("undefined"),
                ]))
            } else {
                num_of(own)
            };
            t.text(format!("--pr-loading-{way}-{part}-duration"), timed(length));
        }
    }
    let still = data(&["component", "progressBar", "stillSegment"]);
    let still_width = num_of(member(still, "width"));
    t.text(
        "--pr-progress-still-width",
        format!("{}%", n(fmt(still_width * 100.0))),
    );
    t.text(
        "--pr-progress-still-left",
        format!(
            "{}%",
            n(fmt(
                (num_of(member(still, "centre")) - still_width / 2.0) * 100.0
            ))
        ),
    );
    let _ = p0;
    Ok(())
}

/// `resolve()` for one mode, as the object core returns.
///
/// # Errors
/// As [`resolve`].
pub fn resolve_js(value: &JsValue, mode: &JsValue) -> Result<JsValue, JsError> {
    resolve(value, mode).map(JsValue::Object)
}

#[cfg(test)]
mod tests {
    use super::{camel_to_kebab, layout_key};

    #[test]
    fn keys_are_kebab_cased_as_core_does() {
        assert_eq!(camel_to_kebab("surfaceAlt"), "surface-alt");
        assert_eq!(camel_to_kebab("chartSeries1"), "chart-series-1");
        assert_eq!(camel_to_kebab("chartOnHeat5"), "chart-on-heat-5");
        assert_eq!(layout_key("containerMax"), "container-max");
        assert_eq!(layout_key("minCellWidth"), "min-cell-width");
    }
}
