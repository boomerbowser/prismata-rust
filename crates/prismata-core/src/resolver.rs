//! Port of the arithmetic in `core/assets/prismata.js`: its normaliser, and the
//! part of `resolve()` that computes rather than copies (the elevation-scaled
//! shadows, the `rgba` composites and the scaled durations).

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::generated::flat;
use crate::js::{self, JsError, JsValue};
use crate::ported as k;
use crate::preferences::{
    Density, Font, Mode, PaletteChoice, Preferences, RANGED, clamp, is_palette_entry, set_ranged,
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

/// One mode of the palette `resolve()` reads roles from: an authored palette's
/// typed roles, or a palette object's own strings.
enum Roles<'a> {
    Authored(&'a flat::Roles),
    Entry(&'a JsValue),
}

impl Roles<'_> {
    /// `p[role]` as `rgb()` sees it.
    fn get(&self, role: &str) -> JsValue {
        match self {
            Roles::Entry(table) => table.get(role).clone(),
            Roles::Authored(r) => {
                let c = match role {
                    "surface" => r.surface,
                    "outline" => r.outline,
                    "primary" => r.primary,
                    "decorative" => r.decorative,
                    "companion" => r.companion,
                    "glow" => r.glow,
                    _ => return JsValue::Undefined,
                };
                // `resolve()` passes a role through as core wrote it, and a
                // typed `Color` has lost that text. Authored roles are mixed
                // case (196 upper, 176 lower); the only one this subset passes
                // through is `surface`, lower-case in all twelve mode tables.
                // F-03 must keep the authored text or compare colours without
                // case (S-06 finding).
                JsValue::String(c.hex().to_lowercase())
            }
        }
    }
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
        "rgba({}, {}, {}, {})", // lint-tokens: allow(CSS rgba() serialisation, as prismata.js writes it)
        js::number_to_string(r),
        js::number_to_string(g),
        js::number_to_string(b),
        js::number_to_string(fixed)
    ))
}

/// The keys [`composites`] returns, in core's order.
pub const COMPOSITE_KEYS: [&str; 27] = [
    "--pr-shadow-contact",
    "--pr-shadow-cast",
    "--pr-shadow-content",
    "--pr-shadow-panel",
    "--pr-shadow-float",
    "--pr-atmosphere-one",
    "--pr-atmosphere-two",
    "--pr-atmosphere-glow",
    "--pr-acrylic-fill",
    "--pr-glass-fill",
    "--pr-content-fill",
    "--pr-focus-feather-1",
    "--pr-focus-feather-2",
    "--pr-focus-feather-3",
    "--pr-focus-feather-4",
    "--pr-focus-shadow",
    "--pr-edge",
    "--pr-rim",
    "--pr-control-edge",
    "--pr-press",
    "--pr-state",
    "--pr-spatial",
    "--pr-exit",
    "--pr-material",
    "--pr-liquid",
    "--pr-flow",
    "--pr-departure",
];

/// The computed subset of `resolve(value, mode)`.
///
/// # Errors
/// A palette object that passes `isPaletteEntry` but lacks a role `resolve()`
/// reads throws in core (`hex` is `undefined`); the port returns that error.
#[allow(
    clippy::too_many_lines,
    reason = "one row per resolved token, in core's order"
)]
pub fn composites(value: &JsValue, mode: &JsValue) -> Result<Vec<(&'static str, String)>, JsError> {
    let s = normalize(value);
    let dark = mode.as_str() == Some("dark");
    let pick = |pair: (f64, f64)| if dark { pair.1 } else { pair.0 };
    let pick_str = |pair: (&'static str, &'static str)| if dark { pair.1 } else { pair.0 };

    let entry_modes;
    let p = match &s.palette {
        PaletteChoice::Named(name) => {
            let palette = flat::PALETTES
                .iter()
                .find(|p| p.key == name)
                .ok_or_else(|| JsError::type_error("unknown palette"))?;
            Roles::Authored(if dark {
                &palette.modes.dark
            } else {
                &palette.modes.light
            })
        }
        PaletteChoice::Entry(entry) => {
            entry_modes = entry
                .get("modes")
                .get(if dark { "dark" } else { "light" })
                .clone();
            Roles::Entry(&entry_modes)
        }
    };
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
        format!("{}{}", js::number_to_string(value), k::MS)
    };

    // The shadow ink: the base mixed towards the companion, alpha untouched.
    let base = if dark {
        k::SHADOW_BASE_DARK
    } else {
        k::SHADOW_BASE_LIGHT
    };
    let amount = pick((k::SHADOW_TINT_LIGHT, k::SHADOW_TINT_DARK));
    let companion = rgb(&p.get("companion"))?;
    let mut tinted = [0.0f64; 3];
    for ((out, b), t) in tinted.iter_mut().zip(base).zip(companion) {
        *out = js::round(b + (t - b) * amount);
    }
    let [tr, tg, tb] = tinted.map(js::number_to_string);
    let ink = |alpha: &str| format!("rgba({tr}, {tg}, {tb}, {alpha})"); // lint-tokens: allow(CSS rgba() serialisation)
    let shadow = ink(pick_str(k::SHADOW_CAST_ALPHA));
    let contact = ink(pick_str(k::SHADOW_CONTACT_ALPHA));
    let highlight = pick_str(k::HIGHLIGHT);
    let px = |coefficient: f64| format!("{}{}", js::number_to_string(coefficient * e), k::PX);
    let layer = |(y, blur): (f64, f64), colour: &str| format!("0 {} {} {colour}", px(y), px(blur));
    let [c1, c2] = k::SHADOW_CONTENT;
    let [p1, p2] = k::SHADOW_PANEL;
    let [f1, f2] = k::SHADOW_FLOAT;

    let surface = p.get("surface");
    let fill_or = |alpha: f64| -> Result<String, JsError> {
        if s.reduced {
            Ok(js::to_js_string(&surface))
        } else {
            rgba(&surface, alpha)
        }
    };
    let feathers = pick_pair(k::FOCUS_FEATHERS, dark);
    let primary = p.get("primary");
    let decorative = p.get("decorative");
    let outline = p.get("outline");

    Ok(Vec::from([
        ("--pr-shadow-contact", contact.clone()),
        ("--pr-shadow-cast", shadow.clone()),
        (
            "--pr-shadow-content",
            format!("{}, {}", layer(c1, &contact), layer(c2, &shadow)),
        ),
        (
            "--pr-shadow-panel",
            format!(
                "{}{highlight}, {}, {}",
                k::SHADOW_PANEL_RIM,
                layer(p1, &contact),
                layer(p2, &shadow)
            ),
        ),
        (
            "--pr-shadow-float",
            format!(
                "{}{highlight}, {}{highlight}, {}, {}",
                k::SHADOW_FLOAT_RIMS.0,
                k::SHADOW_FLOAT_RIMS.1,
                layer(f1, &contact),
                layer(f2, &shadow)
            ),
        ),
        (
            "--pr-atmosphere-one",
            rgba(
                &decorative,
                s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_ONE),
            )?,
        ),
        (
            "--pr-atmosphere-two",
            rgba(
                &p.get("companion"),
                s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_TWO),
            )?,
        ),
        (
            "--pr-atmosphere-glow",
            rgba(
                &p.get("glow"),
                s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_GLOW),
            )?,
        ),
        (
            "--pr-acrylic-fill",
            fill_or(js::min(k::ACRYLIC_CAP, tint + k::ACRYLIC_LIFT))?,
        ),
        ("--pr-glass-fill", fill_or(flat::material::GLASS_OPACITY)?),
        (
            "--pr-content-fill",
            fill_or(flat::material::CONTENT_OPACITY)?,
        ),
        (
            "--pr-focus-feather-1",
            rgba(&primary, feathers[0] / k::PERCENT)?,
        ),
        (
            "--pr-focus-feather-2",
            rgba(&primary, feathers[1] / k::PERCENT)?,
        ),
        (
            "--pr-focus-feather-3",
            rgba(&primary, feathers[2] / k::PERCENT)?,
        ),
        (
            "--pr-focus-feather-4",
            rgba(&primary, feathers[3] / k::PERCENT)?,
        ),
        (
            "--pr-focus-shadow",
            rgba(&decorative, k::FOCUS_SHADOW_ALPHA)?,
        ),
        ("--pr-edge", rgba(&outline, pick(k::EDGE_ALPHA))?),
        ("--pr-rim", highlight.to_owned()),
        ("--pr-control-edge", rgba(&outline, k::CONTROL_EDGE_ALPHA)?),
        ("--pr-press", ms(flat::motion::PRESS)),
        ("--pr-state", ms(flat::motion::STATE)),
        ("--pr-spatial", ms(flat::motion::SPATIAL)),
        ("--pr-exit", ms(flat::motion::EXIT)),
        ("--pr-material", ms(flat::motion::MATERIAL)),
        ("--pr-liquid", ms(flat::motion::LIQUID)),
        ("--pr-flow", ms(flat::motion::FLOW)),
        ("--pr-departure", ms(flat::motion::DEPARTURE)),
    ]))
}

fn pick_pair(pair: ([f64; 4], [f64; 4]), dark: bool) -> [f64; 4] {
    if dark { pair.1 } else { pair.0 }
}
