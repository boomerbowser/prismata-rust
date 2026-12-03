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

/// `resolve(value, mode)`: every custom property, in core's order.
///
/// # Errors
/// A palette object that passes `isPaletteEntry` but lacks a role `resolve()`
/// reads throws in core; the port returns that error.
#[allow(
    clippy::too_many_lines,
    reason = "one row per resolved property, in core's order, to read beside prismata.js"
)]
pub fn resolve(value: &JsValue, mode: &JsValue) -> Result<Vec<(String, JsValue)>, JsError> {
    let s = normalize(value);
    let dark = mode.as_str() == Some("dark");
    let mode_name = if dark { "dark" } else { "light" };
    let pick = |light: f64, dark_value: f64| if dark { dark_value } else { light };

    // The palette's roles, as written: an authored palette's text, or a
    // palette object's own values.
    let roles: Vec<(String, JsValue)> = match &s.palette {
        PaletteChoice::Named(name) => {
            let palette = flat::PALETTES
                .iter()
                .find(|p| p.key == name)
                .ok_or_else(|| JsError::type_error("unknown palette"))?;
            let text = if dark {
                palette.dark_text
            } else {
                palette.light_text
            };
            text.iter()
                .map(|(k, v)| ((*k).to_owned(), JsValue::String((*v).to_owned())))
                .collect()
        }
        PaletteChoice::Entry(entry) => match entry.get("modes").get(mode_name) {
            JsValue::Object(pairs) => pairs.clone(),
            _ => Vec::new(),
        },
    };
    let p = |role: &str| {
        roles
            .iter()
            .rev()
            .find(|(k, _)| k == role)
            .map_or(JsValue::Undefined, |(_, v)| v.clone())
    };
    let harbor = matches!(&s.palette, PaletteChoice::Named(name) if name == "harbor");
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
    for (key, value) in &roles {
        t.set(format!("--pr-{}", camel_to_kebab(key)), value.clone());
    }

    // The shadow ink: the base mixed towards the companion, alpha untouched.
    let base = if dark {
        k::SHADOW_BASE_DARK
    } else {
        k::SHADOW_BASE_LIGHT
    };
    let amount = pick(k::SHADOW_TINT_LIGHT, k::SHADOW_TINT_DARK);
    let companion = rgb(&p("companion"))?;
    let mut tinted = [0.0f64; 3];
    for ((out, b), c) in tinted.iter_mut().zip(base).zip(companion) {
        *out = js::round(b + (c - b) * amount);
    }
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
    let surface = p("surface");
    let reduced_or = |raw: &JsValue, alpha: f64| -> Result<JsValue, JsError> {
        Ok(if s.reduced {
            raw.clone()
        } else {
            JsValue::String(rgba(raw, alpha)?)
        })
    };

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
    t.text("--pr-reading", px(flat::typography::READING_SIZE));
    t.text("--pr-leading", n(flat::typography::scale::body::LEADING));
    t.set("--pr-foundation-muted", p("text"));
    let mica = if dark {
        flat::material::mica_inactive::DARK
    } else {
        flat::material::mica_inactive::LIGHT
    };
    // Core writes these two colours in lower case.
    t.text("--pr-mica-inactive", mica.hex().to_lowercase());
    t.text(
        "--pr-atmosphere-one",
        rgba(
            &p("decorative"),
            s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_ONE.0, k::ATMOSPHERE_ONE.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-two",
        rgba(
            &p("companion"),
            s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_TWO.0, k::ATMOSPHERE_TWO.1),
        )?,
    );
    t.text(
        "--pr-atmosphere-glow",
        rgba(
            &p("glow"),
            s.atmosphere / k::PERCENT * pick(k::ATMOSPHERE_GLOW.0, k::ATMOSPHERE_GLOW.1),
        )?,
    );
    t.set(
        "--pr-acrylic-fill",
        reduced_or(&surface, js::min(k::ACRYLIC_CAP, tint + k::ACRYLIC_LIFT))?,
    );
    t.set(
        "--pr-glass-fill",
        reduced_or(&surface, flat::material::GLASS_OPACITY)?,
    );
    t.set(
        "--pr-content-fill",
        reduced_or(&surface, flat::material::CONTENT_OPACITY)?,
    );
    let own = if p("contentOwnSurface").truthy() {
        p("contentOwnSurface")
    } else {
        p("primarySoft")
    };
    t.set("--pr-content-own-base", own.clone());
    t.set(
        "--pr-content-own-fill",
        reduced_or(&own, flat::material::CONTENT_OPACITY)?,
    );
    t.text(
        "--pr-content-feather",
        if s.reduced {
            "0px".to_owned()
        } else {
            px(flat::material::CONTENT_FEATHER)
        },
    );
    t.text("--pr-haze-inset", px(flat::component::haze::INSET));
    t.text(
        "--pr-action-disabled-opacity",
        n(flat::component::action::DISABLED_OPACITY),
    );
    t.text(
        "--pr-choice-box-size",
        px(flat::component::choice::BOX_SIZE),
    );
    t.text(
        "--pr-choice-box-radius",
        px(flat::component::choice::BOX_RADIUS),
    );
    t.text(
        "--pr-switch-track-width",
        px(flat::component::switch::TRACK_WIDTH),
    );
    t.text(
        "--pr-switch-track-height",
        px(flat::component::switch::TRACK_HEIGHT),
    );
    t.text("--pr-chart-stroke", px(flat::component::chart::STROKE));
    t.text("--pr-chart-hairline", px(flat::component::chart::HAIRLINE));
    t.text(
        "--pr-chart-point-min",
        px(flat::component::chart::POINT_MIN),
    );
    t.text(
        "--pr-chart-point-max",
        px(flat::component::chart::POINT_MAX),
    );
    t.text(
        "--pr-chart-bar-radius",
        px(flat::component::chart::BAR_RADIUS),
    );
    t.text("--pr-chart-cell-gap", px(flat::component::chart::CELL_GAP));
    t.text(
        "--pr-chart-ring-thickness",
        n(flat::component::chart::RING_THICKNESS),
    );
    t.text(
        "--pr-chart-fill-opacity",
        n(flat::component::chart::FILL_OPACITY),
    );
    t.text(
        "--pr-chart-link-opacity",
        n(flat::component::chart::LINK_OPACITY),
    );
    t.text(
        "--pr-chart-gauge-sweep",
        format!("{}deg", n(flat::component::chart::GAUGE_SWEEP)),
    );
    t.text(
        "--pr-progress-ring-stroke",
        px(flat::component::progress::RING_STROKE),
    );
    t.set(
        "--pr-content-muted",
        if harbor { p("text") } else { p("muted") },
    );
    t.set(
        "--pr-content-own-text",
        if harbor {
            p("text")
        } else {
            p("onPrimarySoft")
        },
    );
    t.text(
        "--pr-stone-feather",
        if s.reduced {
            "0px".to_owned()
        } else {
            px(flat::material::STONE_FEATHER)
        },
    );
    t.text(
        "--pr-scrollbar-width",
        px(flat::component::scrollbar::WIDTH),
    );
    t.text(
        "--pr-scrollbar-thumb-min",
        px(flat::component::scrollbar::THUMB_MIN_LENGTH),
    );
    t.text(
        "--pr-scrollbar-inset",
        px(flat::component::scrollbar::INSET),
    );
    t.text(
        "--pr-scroll-fade",
        px(flat::component::scroll_area::FADE_DEPTH),
    );
    t.text(
        "--pr-overlay-arrow-size",
        px(flat::component::overlay_arrow::SIZE),
    );
    t.text(
        "--pr-overlay-arrow-radius",
        px(flat::component::overlay_arrow::RADIUS),
    );
    t.text(
        "--pr-overlay-max-width",
        px(flat::component::overlay::MAX_WIDTH),
    );
    t.text(
        "--pr-overlay-tooltip-max-width",
        px(flat::component::overlay::TOOLTIP_MAX_WIDTH),
    );
    t.text(
        "--pr-control-edge",
        rgba(&p("outline"), k::CONTROL_EDGE_ALPHA)?,
    );
    t.text(
        "--pr-control-color",
        format!(
            "color-mix(in srgb,var(--pr-decorative) {}%,transparent)",
            n(pick(8.4, 7.0))
        ),
    );
    t.text(
        "--pr-control-light",
        format!(
            "color-mix(in srgb,var(--pr-glow) {}%,transparent)",
            n(pick(12.6, 9.8))
        ),
    );
    t.set("--pr-focus-core", p("primary"));
    t.text("--pr-focus-core-width", "2px");
    t.text("--pr-focus-core-offset", "3px");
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
    let mut ring: Vec<String> = [
        (6.0, 1.0, 1),
        (16.0, 3.0, 2),
        (30.0, 6.0, 3),
        (54.0, 11.0, 4),
    ]
    .iter()
    .map(|(blur, spread, i)| {
        format!(
            "0 0 {}px {}px var(--pr-focus-feather-{i})",
            n(*blur),
            n(*spread)
        )
    })
    .collect();
    ring.push("0 8px 18px var(--pr-focus-feather-2)".to_owned());
    ring.push("0 22px 40px var(--pr-focus-shadow)".to_owned());
    t.text("--pr-focus-ring", ring.join(","));
    for (key, size) in flat::spacing::ENTRIES {
        t.text(format!("--pr-spacing-{key}"), px(size));
    }
    let compact = s.density == crate::preferences::Density::Compact;
    for (step, v) in flat::typography::scale::ENTRIES {
        let lead = js::round(v.leading * (if compact { 0.92 } else { 1.0 }) * 1000.0) / 1000.0;
        t.text(
            format!("--pr-text-{step}-size"),
            px(js::round(flat::typography::READING_SIZE * v.ratio * 100.0) / 100.0),
        );
        t.text(format!("--pr-text-{step}-leading"), n(lead));
        t.text(format!("--pr-text-{step}-tracking"), v.tracking);
    }
    for (key, size) in flat::component::layout::ENTRIES {
        t.text(format!("--pr-layout-{}", layout_key(key)), px(size));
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
    let mirage = JsValue::String(flat::material::MIRAGE_COLOR.hex());
    let mirage_alpha = if s.reduced {
        flat::material::MIRAGE_FALLBACK_OPACITY
    } else {
        flat::material::MIRAGE_OPACITY
    };
    t.text("--pr-mirage-fill", rgba(&mirage, mirage_alpha)?);
    t.text(
        "--pr-mirage-blur",
        if s.reduced {
            "0px".to_owned()
        } else {
            px(flat::material::MIRAGE_BLUR)
        },
    );
    t.text(
        "--pr-mirage-saturation",
        format!(
            "{}%",
            n(if s.reduced {
                100.0
            } else {
                flat::material::MIRAGE_SATURATION
            })
        ),
    );
    t.text(
        "--pr-mirage-brightness",
        format!(
            "{}%",
            n(if s.reduced {
                100.0
            } else {
                flat::material::MIRAGE_BRIGHTNESS
            })
        ),
    );
    t.text(
        "--pr-mirage-fallback-fill",
        rgba(&mirage, flat::material::MIRAGE_FALLBACK_OPACITY)?,
    );
    t.set(
        "--pr-label-fill",
        reduced_or(
            &surface,
            pick(flat::material::LABEL_VEIL, flat::material::LABEL_VEIL_DARK),
        )?,
    );
    t.text(
        "--pr-acrylic-blur",
        if s.reduced {
            "0px".to_owned()
        } else {
            px(flat::material::ACRYLIC_BLUR)
        },
    );
    t.text(
        "--pr-glass-blur",
        if s.reduced {
            "0px".to_owned()
        } else {
            px(flat::material::GLASS_BLUR)
        },
    );
    t.text(
        "--pr-acrylic-saturation",
        format!("{}%", n(flat::material::ACRYLIC_SATURATION)),
    );
    t.text(
        "--pr-glass-saturation",
        format!("{}%", n(flat::material::GLASS_SATURATION)),
    );
    t.text("--pr-grain-opacity", n(flat::material::GRAIN_OPACITY));
    t.text(
        "--pr-edge",
        rgba(&p("outline"), pick(k::EDGE_ALPHA.0, k::EDGE_ALPHA.1))?,
    );
    t.text("--pr-rim", highlight);
    t.text("--pr-shadow-contact", contact.clone());
    t.text("--pr-shadow-cast", shadow.clone());
    let layer =
        |(y, blur): (f64, f64), colour: &str| format!("0 {} {} {colour}", px(y * e), px(blur * e));
    let [c1, c2] = k::SHADOW_CONTENT;
    let [p1, p2] = k::SHADOW_PANEL;
    let [f1, f2] = k::SHADOW_FLOAT;
    t.text(
        "--pr-shadow-content",
        format!("{}, {}", layer(c1, &contact), layer(c2, &shadow)),
    );
    t.text(
        "--pr-shadow-panel",
        format!(
            "{}{highlight}, {}, {}",
            k::SHADOW_PANEL_RIM,
            layer(p1, &contact),
            layer(p2, &shadow)
        ),
    );
    t.text(
        "--pr-shadow-float",
        format!(
            "{}{highlight}, {}{highlight}, {}, {}",
            k::SHADOW_FLOAT_RIMS.0,
            k::SHADOW_FLOAT_RIMS.1,
            layer(f1, &contact),
            layer(f2, &shadow)
        ),
    );
    t.text("--pr-press", ms(flat::motion::PRESS));
    t.text("--pr-state", ms(flat::motion::STATE));
    t.text("--pr-spatial", ms(flat::motion::SPATIAL));
    t.text("--pr-exit", ms(flat::motion::EXIT));
    t.text(
        "--pr-motion-enabled",
        if s.reduce_motion { "0" } else { "1" },
    );
    t.text("--pr-travel-panel", px(flat::motion::distance::PANEL));
    t.text("--pr-travel-floating", px(flat::motion::distance::FLOATING));
    t.text("--pr-travel-content", px(flat::motion::distance::CONTENT));
    t.text("--pr-travel-exit", px(flat::motion::distance::EXIT));
    t.text("--pr-ease-enter", flat::motion::easing::ENTER);
    t.text("--pr-ease-settle", flat::motion::easing::SETTLE);
    t.text("--pr-ease-exit", flat::motion::easing::EXIT);
    let status: Vec<(&str, &str, &str)> = if dark {
        flat::status::dark::ENTRIES
            .iter()
            .map(|(name, e)| (*name, e.ink, e.surface))
            .collect()
    } else {
        flat::status::light::ENTRIES
            .iter()
            .map(|(name, e)| (*name, e.ink, e.surface))
            .collect()
    };
    for (name, ink, surface) in status {
        t.text(format!("--pr-{name}-ink"), ink);
        t.text(format!("--pr-{name}-surface"), surface);
    }
    t.text("--pr-material", ms(flat::motion::MATERIAL));
    t.text("--pr-liquid", ms(flat::motion::LIQUID));
    t.text("--pr-flow", ms(flat::motion::FLOW));
    t.text("--pr-departure", ms(flat::motion::DEPARTURE));
    t.text("--pr-travel-depth", px(flat::motion::distance::DEPTH));
    t.text("--pr-travel-feather", px(flat::motion::distance::FEATHER));
    t.text("--pr-motion-max-travel", px(flat::motion::MAX_TRAVEL));
    t.text("--pr-motion-speed", n(s.motion_speed));
    t.text(
        "--pr-motion-max-duration",
        format!("{}ms", n(flat::motion::MAX_DURATION)),
    );
    // Named material exports, keeping the legacy names for existing adopters.
    let aliases = [
        ("plastic-inactive", "mica-inactive"),
        ("plastic-fill", "canvas"),
        ("frost-fill", "acrylic-fill"),
        ("frost-blur", "acrylic-blur"),
        ("frost-saturation", "acrylic-saturation"),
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
    Ok(t.0)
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
