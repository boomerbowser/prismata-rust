// lint-tokens: ported-constants
//! Port of `core/assets/core/presets.js`: each material preset's keyframes,
//! computed from the travel and depth a caller measures.
//!
//! Exempt from `lint-tokens` as a whole, and that is the finding: a preset's
//! geometry (the 700px perspective, Resin's overshoot offsets and skews, the
//! Mirage wash's ellipses and origins) exists only in this JavaScript. Core is
//! asked to publish the presets as data (`export-needs.md` X-9), after which
//! this module is generated. Output follows `presets.js` character for
//! character, because the conformance vectors compare its strings.

use alloc::borrow::ToOwned;
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::js::{self, JsError, JsValue};
use crate::math;

/// A material preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// Plastic rising.
    Plastic,
    /// Frost coming toward the viewer.
    Frost,
    /// Resin flowing in.
    Resin,
    /// Haze: paint only, no movement of its own.
    Haze,
    /// Stone: paint only.
    Stone,
    /// An overlay arriving (4.0's name; `mirage` stays as its alias).
    Overlay,
    /// An overlay leaving.
    OverlayOut,
    /// Mirage washing across the scene.
    Mirage,
    /// Mirage leaving.
    MirageOut,
    /// The shared dismissal.
    Dismiss,
}

/// Every preset, in core's order.
pub const PRESETS: [Preset; 10] = [
    Preset::Plastic,
    Preset::Frost,
    Preset::Resin,
    Preset::Haze,
    Preset::Stone,
    Preset::Overlay,
    Preset::OverlayOut,
    Preset::Mirage,
    Preset::MirageOut,
    Preset::Dismiss,
];

impl Preset {
    /// Core's name for it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Plastic => "plastic",
            Self::Frost => "frost",
            Self::Resin => "resin",
            Self::Haze => "haze",
            Self::Stone => "stone",
            Self::Overlay => "overlay",
            Self::OverlayOut => "overlay-out",
            Self::Mirage => "mirage",
            Self::MirageOut => "mirage-out",
            Self::Dismiss => "dismiss",
        }
    }

    /// The preset core names `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        PRESETS.into_iter().find(|p| p.name() == name)
    }

    /// `DURATION_ROLE`: the duration token the preset resolves against.
    #[must_use]
    pub fn duration_role(self) -> &'static str {
        match self {
            Self::Plastic | Self::Frost | Self::Haze | Self::Stone => "material",
            Self::Resin => "liquid",
            Self::Overlay | Self::Mirage => "flow",
            Self::OverlayOut | Self::MirageOut | Self::Dismiss => "departure",
        }
    }

    /// `EXITING`: whether it reads as leaving, and so takes the exit easing.
    #[must_use]
    pub fn exits(self) -> bool {
        matches!(self, Self::Dismiss | Self::OverlayOut | Self::MirageOut)
    }

    /// `travelRole(name)`: the travel token it moves by, `travel-<role>`.
    #[must_use]
    pub fn travel_role(self) -> &'static str {
        match self {
            Self::Resin => "floating",
            Self::Dismiss => "exit",
            _ => "panel",
        }
    }
}

/// Where a Mirage wash begins, by the direction it flows from (`ORIGINS`).
fn origin(from: &str) -> &'static str {
    match from {
        "right" => "100% 35%",
        "top" => "65% 0%",
        "bottom" => "35% 100%",
        _ => "0% 65%",
    }
}

/// What the caller measured, for [`keyframes`].
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The resolved travel, px; negative or non-finite reads as 0.
    pub travel: f64,
    /// The resolved depth, px; negative or non-finite reads as 0.
    pub depth: f64,
    /// A dismissal that fades rather than falls (an anchored surface).
    pub anchored: bool,
    /// The direction a Mirage wash flows from: left, right, top or bottom.
    pub from: String,
    /// Whether the host can register a custom property for a softer wash.
    pub soft_flow: bool,
}

impl Measured {
    /// `presetKeyframes`'s reading of an untrusted `measured` argument.
    #[must_use]
    pub fn from_js(measured: &JsValue) -> Self {
        // `measured && measured.x`: the field when `measured` is truthy,
        // otherwise `measured` itself.
        let field = |name: &str| {
            if measured.truthy() {
                measured.get(name).clone()
            } else {
                measured.clone()
            }
        };
        let distance = |name: &str| {
            let n = js::to_number(&field(name));
            js::max(0.0, if n.is_nan() || n == 0.0 { 0.0 } else { n })
        };
        let from = field("from");
        Self {
            travel: distance("travel"),
            depth: distance("depth"),
            anchored: field("anchored").truthy(),
            from: if from.truthy() {
                js::to_js_string(&from)
            } else {
                "left".to_owned()
            },
            soft_flow: field("softFlow").truthy(),
        }
    }
}

/// A keyframe value: CSS text, or a number (an opacity, an offset).
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// CSS text.
    Text(String),
    /// A number.
    Number(f64),
}

/// One keyframe: its properties in core's order.
pub type Keyframe = Vec<(&'static str, Value)>;

/// What [`keyframes`] returns.
#[derive(Debug, Clone, PartialEq)]
pub struct PresetKeyframes {
    /// `enter` or `exit`.
    pub easing: &'static str,
    /// The duration token's role.
    pub duration: &'static str,
    /// The keyframes.
    pub keyframes: Vec<Keyframe>,
}

impl PresetKeyframes {
    /// The object core returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        let frames = self
            .keyframes
            .iter()
            .map(|frame| {
                JsValue::Object(
                    frame
                        .iter()
                        .map(|(k, v)| {
                            let value = match v {
                                Value::Text(t) => JsValue::String(t.clone()),
                                Value::Number(n) => JsValue::Number(*n),
                            };
                            ((*k).to_owned(), value)
                        })
                        .collect(),
                )
            })
            .collect();
        JsValue::Object(vec![
            ("easing".to_owned(), JsValue::String(self.easing.to_owned())),
            (
                "duration".to_owned(),
                JsValue::String(self.duration.to_owned()),
            ),
            ("keyframes".to_owned(), JsValue::Array(frames)),
        ])
    }
}

/// `squash(sx, sy)`: a volume-conserving scale, both axes divided by the
/// square root of the area, written to four places.
#[must_use]
pub fn squash(sx: f64, sy: f64) -> String {
    let k = math::sqrt(sx * sy);
    format!(
        "scale({},{})",
        js::to_fixed(sx / k, 4),
        js::to_fixed(sy / k, 4)
    )
}

fn px(value: f64) -> String {
    js::number_to_string(value)
}

fn text(t: impl Into<String>) -> Value {
    Value::Text(t.into())
}

/// `presetKeyframes(name, measured)`.
///
/// # Errors
/// `RangeError` for a name that is not a preset, as core throws.
pub fn keyframes_for(name: &str, measured: &Measured) -> Result<PresetKeyframes, JsError> {
    let preset = Preset::parse(name)
        .ok_or_else(|| JsError::range_error(format!("Unknown Prismata preset: {name}")))?;
    Ok(keyframes(preset, measured))
}

/// The keyframes of `preset` for what was measured.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "one arm per preset, kept beside presets.js to read against it"
)]
pub fn keyframes(preset: Preset, measured: &Measured) -> PresetKeyframes {
    let travel = js::max(
        0.0,
        if measured.travel.is_nan() {
            0.0
        } else {
            measured.travel
        },
    );
    let depth = js::max(
        0.0,
        if measured.depth.is_nan() {
            0.0
        } else {
            measured.depth
        },
    );
    let mut result = PresetKeyframes {
        easing: if preset.exits() { "exit" } else { "enter" },
        duration: preset.duration_role(),
        keyframes: Vec::new(),
    };
    let opacity = |n: f64| ("opacity", Value::Number(n));
    result.keyframes = match preset {
        Preset::Overlay | Preset::OverlayOut | Preset::Mirage | Preset::MirageOut => {
            let entering = matches!(preset, Preset::Overlay | Preset::Mirage);
            if measured.soft_flow {
                let start = vec![opacity(0.0), ("--pr-flow-reach", text("0%"))];
                let end = vec![opacity(1.0), ("--pr-flow-reach", text("100%"))];
                if entering {
                    vec![start, end]
                } else {
                    vec![end, start]
                }
            } else {
                let at = origin(&measured.from);
                let start = vec![
                    opacity(0.0),
                    ("clipPath", text(format!("ellipse(0% 35% at {at})"))),
                ];
                let middle = vec![
                    opacity(0.8),
                    ("clipPath", text(format!("ellipse(70% 95% at {at})"))),
                    ("offset", Value::Number(0.58)),
                ];
                let end = vec![
                    opacity(1.0),
                    ("clipPath", text(format!("ellipse(150% 150% at {at})"))),
                ];
                if entering {
                    vec![start, middle, end]
                } else {
                    vec![end, start]
                }
            }
        }
        Preset::Plastic => vec![
            vec![
                ("transform", text(format!("translateY({}px)", px(travel)))),
                opacity(0.0),
            ],
            vec![("transform", text("translateY(0)")), opacity(1.0)],
        ],
        Preset::Frost => vec![
            vec![
                ("transform", text("perspective(700px) translateZ(0)")),
                opacity(0.5),
            ],
            vec![
                (
                    "transform",
                    text(format!("perspective(700px) translateZ({}px)", px(depth))),
                ),
                opacity(1.0),
                ("offset", Value::Number(0.66)),
            ],
            vec![
                ("transform", text("perspective(700px) translateZ(0)")),
                opacity(1.0),
            ],
        ],
        Preset::Resin => vec![
            vec![
                (
                    "transform",
                    text(format!(
                        "translateY({}px) {} skewX(-3deg)",
                        px(travel),
                        squash(0.90, 1.10)
                    )),
                ),
                opacity(0.0),
            ],
            vec![
                (
                    "transform",
                    text(format!(
                        "translateY(-6px) {} skewX(1.5deg)",
                        squash(1.045, 0.965)
                    )),
                ),
                opacity(1.0),
                ("offset", Value::Number(0.58)),
            ],
            vec![
                (
                    "transform",
                    text(format!(
                        "translateY(2px) {} skewX(-.4deg)",
                        squash(0.99, 1.015)
                    )),
                ),
                opacity(1.0),
                ("offset", Value::Number(0.82)),
            ],
            vec![
                ("transform", text("translateY(0) scale(1,1) skewX(0deg)")),
                opacity(1.0),
            ],
        ],
        Preset::Dismiss => {
            if measured.anchored {
                vec![vec![opacity(1.0)], vec![opacity(0.0)]]
            } else {
                vec![
                    vec![("transform", text("translateY(0)")), opacity(1.0)],
                    vec![
                        ("transform", text(format!("translateY({}px)", px(travel)))),
                        opacity(0.0),
                    ],
                ]
            }
        }
        // Haze and Stone move their feathered paint, which the caller adds;
        // they have no component movement, so no keyframes is correct.
        Preset::Haze | Preset::Stone => Vec::new(),
    };
    result
}

// ---------------------------------------------------------------- NM-2

/// A colour channel as `presets.js` holds it: a number, or `undefined` where
/// the CSS it was read from had too few.
pub type Channel = Option<f64>;

fn channel_value(c: Channel) -> f64 {
    c.unwrap_or(f64::NAN)
}

fn channel_js(c: Channel) -> JsValue {
    c.map_or(JsValue::Undefined, JsValue::Number)
}

/// One layer of a box-shadow list, as `parseShadow` reads it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShadowLayer {
    /// An inset layer.
    pub inset: bool,
    /// Horizontal offset, px.
    pub x: f64,
    /// Vertical offset, px.
    pub y: f64,
    /// Blur, px.
    pub blur: f64,
    /// Spread, px.
    pub spread: f64,
    /// Red, green and blue 0 to 255, and alpha 0 to 1.
    pub rgba: [Channel; 4],
}

impl ShadowLayer {
    /// The object core returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        JsValue::Object(vec![
            ("inset".to_owned(), JsValue::Bool(self.inset)),
            ("x".to_owned(), JsValue::Number(self.x)),
            ("y".to_owned(), JsValue::Number(self.y)),
            ("blur".to_owned(), JsValue::Number(self.blur)),
            ("spread".to_owned(), JsValue::Number(self.spread)),
            (
                "rgba".to_owned(),
                JsValue::Array(self.rgba.iter().map(|c| channel_js(*c)).collect()),
            ),
        ])
    }
}

/// `colour(text)`: a `#` colour of three to eight digits, or the numbers of
/// an `rgb()` or `rgba()`.
fn colour(text: &str) -> [Channel; 4] {
    if let Some(hex) = text.strip_prefix('#') {
        let digits: Vec<char> = if text.len() <= 5 {
            hex.chars().flat_map(|c| [c, c]).collect()
        } else {
            hex.chars().collect()
        };
        let n: Vec<f64> = digits
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| js::parse_int_hex(&pair.iter().collect::<String>()))
            .collect();
        let at = |i: usize| n.get(i).copied();
        return [
            at(0),
            at(1),
            at(2),
            if n.len() > 3 {
                at(3).map(|a| a / 255.0)
            } else {
                Some(1.0)
            },
        ];
    }
    let start = text.find('(').map_or(0, |i| i.saturating_add(1));
    let end = text.len().saturating_sub(1).max(start);
    let n: Vec<f64> = text
        .get(start..end)
        .unwrap_or_default()
        .split(|c: char| js::is_js_space(c) || c == ',' || c == '/')
        .filter(|t| !t.is_empty())
        .map(js::string_to_number)
        .collect();
    let at = |i: usize| n.get(i).copied();
    [
        at(0),
        at(1),
        at(2),
        if n.len() > 3 { at(3) } else { Some(1.0) },
    ]
}

/// The first match of `/rgba?\([^)]*\)|#[0-9a-fA-F]{3,8}/` in `text`.
fn first_colour(text: &str) -> Option<&str> {
    for (at, _) in text.char_indices() {
        let rest = text.get(at..).unwrap_or_default();
        let open = if rest.starts_with("rgba(") {
            Some(5)
        } else if rest.starts_with("rgb(") {
            Some(4)
        } else {
            None
        };
        if let Some(open) = open
            && let Some(close) = rest.get(open..).and_then(|r| r.find(')'))
        {
            return rest.get(..open.saturating_add(close).saturating_add(1));
        }
        if let Some(hex) = rest.strip_prefix('#') {
            let digits = hex
                .chars()
                .take(8)
                .take_while(char::is_ascii_hexdigit)
                .count();
            if digits >= 3 {
                return rest.get(..digits.saturating_add(1));
            }
        }
    }
    None
}

/// `/\binset\b/.test(text)`.
fn has_word_inset(text: &str) -> bool {
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    text.match_indices("inset").any(|(at, _)| {
        let before = text.get(..at).and_then(|s| s.chars().last());
        let after = text
            .get(at.saturating_add(5)..)
            .and_then(|s| s.chars().next());
        !word(before) && !word(after)
    })
}

/// `parseShadow(css)`: a box-shadow list, split at the commas outside
/// parentheses, each layer read as its lengths, its colour and `inset`.
#[must_use]
pub fn parse_shadow(css: &JsValue) -> Vec<ShadowLayer> {
    if !css.truthy() || css.as_str() == Some("none") {
        return Vec::new();
    }
    let text = js::to_js_string(css);
    let mut layers = Vec::new();
    let mut depth: i64 = 0;
    let mut current = String::new();
    for ch in text.chars() {
        if ch == '(' {
            depth = depth.saturating_add(1);
        }
        if ch == ')' {
            depth = depth.saturating_sub(1);
        }
        if ch == ',' && depth == 0 {
            layers.push(core::mem::take(&mut current));
        } else {
            current.push(ch);
        }
    }
    if !js::trim(&current).is_empty() {
        layers.push(current);
    }
    layers
        .iter()
        .map(|layer| {
            let found = first_colour(layer);
            let rest = layer.replacen(found.unwrap_or(""), " ", 1);
            let lengths: Vec<f64> = rest
                .split(js::is_js_space)
                .filter(|t| !t.is_empty() && *t != "inset")
                .map(js::parse_float)
                .collect();
            let length = |i: usize| match lengths.get(i) {
                Some(v) if *v != 0.0 && !v.is_nan() => *v,
                _ => 0.0,
            };
            ShadowLayer {
                inset: has_word_inset(&rest),
                x: length(0),
                y: length(1),
                blur: length(2),
                spread: length(3),
                rgba: found.map_or([Some(0.0), Some(0.0), Some(0.0), Some(1.0)], colour),
            }
        })
        .collect()
}

/// `num(n)`: `Number(n.toFixed(4))`.
fn num4(value: f64) -> f64 {
    js::string_to_number(&js::to_fixed(value, 4))
}

/// `formatLayer(l)`.
#[must_use]
pub fn format_layer(l: &ShadowLayer) -> String {
    let c: Vec<String> = l
        .rgba
        .iter()
        .enumerate()
        .map(|(i, v)| {
            let v = channel_value(*v);
            js::number_to_string(if i < 3 {
                js::round(js::min(255.0, js::max(0.0, v)))
            } else {
                num4(js::min(1.0, js::max(0.0, v)))
            })
        })
        .collect();
    let spread = if l.spread != 0.0 && !l.spread.is_nan() {
        format!(" {}px", js::number_to_string(num4(l.spread)))
    } else {
        String::new()
    };
    format!(
        "{}{}px {}px {}px{spread} rgba({}, {}, {}, {})",
        if l.inset { "inset " } else { "" },
        js::number_to_string(num4(l.x)),
        js::number_to_string(num4(l.y)),
        js::number_to_string(num4(l.blur)),
        c.first().map_or("", String::as_str),
        c.get(1).map_or("", String::as_str),
        c.get(2).map_or("", String::as_str),
        c.get(3).map_or("", String::as_str),
    )
}

/// `formatShadow(layers)`: `none` for an empty list.
#[must_use]
pub fn format_shadow(layers: &[ShadowLayer]) -> String {
    if layers.is_empty() {
        "none".to_owned()
    } else {
        layers
            .iter()
            .map(format_layer)
            .collect::<Vec<_>>()
            .join(", ")
    }
}

fn shadow_geometry(l: &ShadowLayer) -> String {
    [
        js::number_to_string(f64::from(u8::from(l.inset))),
        js::number_to_string(num4(l.x)),
        js::number_to_string(num4(l.y)),
        js::number_to_string(num4(l.blur)),
        js::number_to_string(num4(l.spread)),
    ]
    .join("|")
}

fn shadow_ids(list: &[ShadowLayer]) -> Vec<String> {
    let mut seen: Vec<(String, usize)> = Vec::new();
    list.iter()
        .map(|l| {
            let g = shadow_geometry(l);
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
}

/// `alignShadows(lists)`: every list on one list of slots, a slot being a
/// geometry; a list with no layer for a slot takes a transparent twin of
/// another list's, so each list keeps its own order.
#[must_use]
pub fn align_shadows(lists: &[Vec<ShadowLayer>]) -> Vec<Vec<ShadowLayer>> {
    let mut slots: Vec<(String, ShadowLayer)> = Vec::new();
    for list in lists {
        let mut at: Option<usize> = None;
        for (l, id) in list.iter().zip(shadow_ids(list)) {
            let next = at.map_or(0, |a| a.saturating_add(1));
            let i = if let Some(i) = slots.iter().position(|(x, _)| *x == id) {
                i
            } else {
                let [r, g, b, _] = l.rgba;
                slots.insert(
                    next.min(slots.len()),
                    (
                        id,
                        ShadowLayer {
                            rgba: [r, g, b, Some(0.0)],
                            ..*l
                        },
                    ),
                );
                next
            };
            at = Some(at.map_or(i, |a| a.max(i)));
        }
    }
    lists
        .iter()
        .map(|list| {
            let by_id: Vec<(String, ShadowLayer)> = shadow_ids(list)
                .into_iter()
                .zip(list.iter().copied())
                .collect();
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

/// `mixShadows(a, b, t)`: two aligned lists mixed, 0 the first, 1 the second.
///
/// # Errors
/// A `b` shorter than `a` throws in core, as here.
pub fn mix_shadows(
    a: &[ShadowLayer],
    b: &[ShadowLayer],
    t: f64,
) -> Result<Vec<ShadowLayer>, JsError> {
    a.iter()
        .enumerate()
        .map(|(i, l)| {
            let other = b.get(i).ok_or_else(|| {
                JsError::type_error("Cannot read properties of undefined (reading 'rgba')")
            })?;
            let mut rgba = l.rgba;
            for (v, w) in rgba.iter_mut().zip(other.rgba) {
                let from = channel_value(*v);
                *v = Some(from + (channel_value(w) - from) * t);
            }
            Ok(ShadowLayer { rgba, ..*l })
        })
        .collect()
}

/// The resolved lists `materialFrames` reads, in its order: a control's
/// states, then the elevation levels (`flat` has no shadow).
const FRAME_LISTS: [&str; 7] = [
    "rest", "convex", "dipped", "flat", "content", "panel", "float",
];

/// `materialFrames(recipe, shadows, own, from)`: a recipe's tracks as a box-shadow (and
/// a tint) at each keyframe, from the resolved lists (NM-2, P-44 A). `null`
/// for a recipe with no bend, depth or tint track.
///
/// `own` is the element's own shading. Where the movement rests (an arrival's
/// end, an exit's start, both for one that returns) the frame is that, and
/// not the level's token, which does not match every surface.
///
/// `from` is the shading an interrupted movement had reached: the next one
/// starts there, and not at its own first frame.
///
/// # Errors
/// As core: a `shadows` that is not an object, or keyframes that are not a
/// list, throw.
#[allow(
    clippy::too_many_lines,
    reason = "one pass over the keyframes, kept in one piece to read beside presets.js"
)]
pub fn material_frames(
    recipe: &JsValue,
    shadows: &JsValue,
    own: &JsValue,
    from: &JsValue,
) -> Result<JsValue, JsError> {
    let tracks = if recipe.truthy() {
        recipe.get("tracks")
    } else {
        recipe
    };
    if !tracks.truthy()
        || (!tracks.get("bend").truthy()
            && !tracks.get("depth").truthy()
            && !tracks.get("tint").truthy())
    {
        return Ok(JsValue::Null);
    }
    let mut parsed = Vec::new();
    for name in FRAME_LISTS {
        if name == "flat" {
            parsed.push(Vec::new());
            continue;
        }
        if matches!(shadows, JsValue::Undefined | JsValue::Null) {
            return Err(JsError::type_error(format!(
                "Cannot read properties of {} (reading '{name}')",
                js::to_js_string(shadows)
            )));
        }
        parsed.push(parse_shadow(shadows.get(name)));
    }
    let given = !matches!(own, JsValue::Undefined | JsValue::Null);
    if given {
        parsed.push(if own.truthy() {
            parse_shadow(own)
        } else {
            Vec::new()
        });
    }
    let interrupts = !matches!(from, JsValue::Undefined | JsValue::Null);
    if interrupts {
        parsed.push(if from.truthy() {
            parse_shadow(from)
        } else {
            Vec::new()
        });
    }
    let aligned = align_shadows(&parsed);
    let list = |name: &str| {
        FRAME_LISTS
            .iter()
            .position(|n| *n == name)
            .and_then(|i| aligned.get(i))
    };
    let rest = list("rest").cloned().unwrap_or_default();
    let mine = given.then(|| aligned.get(FRAME_LISTS.len()).cloned().unwrap_or_default());
    let present = interrupts.then(|| aligned.last().cloned().unwrap_or_default());
    let JsValue::Array(frames) = recipe.get("keyframes") else {
        return Err(JsError::type_error(if given {
            "Cannot read properties of undefined (reading 'length')"
        } else {
            "Cannot read properties of undefined (reading 'map')"
        }));
    };
    let index = |track: &JsValue, i: usize| -> JsValue {
        // `track[i]`: an item of a list, a character of a string.
        match track {
            JsValue::Array(items) => items.get(i).cloned().unwrap_or(JsValue::Undefined),
            JsValue::String(text) => text
                .chars()
                .nth(i)
                .map_or(JsValue::Undefined, |c| JsValue::String(c.into())),
            _ => JsValue::Undefined,
        }
    };
    let depth = tracks.get("depth");
    let bend_track = tracks.get("bend");
    let tint = tracks.get("tint");
    let end = frames.len().saturating_sub(1);
    let flat = |i: usize| depth.truthy() && index(depth, i).as_str() == Some("flat");
    let (arrives, leaves) = (flat(0) && !flat(end), flat(end) && !flat(0));
    let mut out = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        // An arrival rests at its end, an exit at its start, the others at both.
        let rests = (i == 0 && !arrives) || (i == end && !leaves);
        let level = if depth.truthy() {
            index(depth, i)
        } else {
            depth.clone()
        };
        let mut layers = match (&mine, level.as_str().and_then(list)) {
            _ if i == 0 && interrupts => present.clone().unwrap_or_default(),
            (Some(own), _) if rests => own.clone(),
            (_, Some(found)) if level.truthy() => found.clone(),
            (Some(own), _) => own.clone(),
            _ => rest.clone(),
        };
        let bend = if bend_track.truthy() {
            index(bend_track, i)
        } else {
            bend_track.clone()
        };
        if bend.truthy()
            && !(i == 0 && interrupts)
            && bend.get("state").as_str() != Some("rest")
            && let Some(target) = bend.get("state").as_str().and_then(list)
        {
            let amount = js::to_number(bend.get("amount"));
            for (k, l) in layers.iter_mut().enumerate() {
                for (c, v) in l.rgba.iter_mut().enumerate() {
                    let to = target.get(k).and_then(|t| t.rgba.get(c)).copied().flatten();
                    let from = rest.get(k).and_then(|t| t.rgba.get(c)).copied().flatten();
                    *v = Some(
                        channel_value(*v) + (channel_value(to) - channel_value(from)) * amount,
                    );
                }
            }
        }
        if matches!(frame, JsValue::Undefined | JsValue::Null) {
            return Err(JsError::type_error(format!(
                "Cannot read properties of {} (reading 'offset')",
                js::to_js_string(frame)
            )));
        }
        let mut entry = vec![
            ("offset".to_owned(), frame.get("offset").clone()),
            (
                "boxShadow".to_owned(),
                JsValue::String(format_shadow(&layers)),
            ),
        ];
        if tint.truthy() {
            entry.push(("tint".to_owned(), index(tint, i)));
        }
        out.push(JsValue::Object(entry));
    }
    Ok(JsValue::Array(out))
}

/// `partWayFrame(recipe)`: the frame half-way through a movement, as the
/// record draws it (R-36, 18A), or `null`.
#[must_use]
pub fn part_way_frame(recipe: &JsValue) -> JsValue {
    let found = if recipe.truthy() {
        recipe.get("partWay").clone()
    } else {
        recipe.clone()
    };
    if found.truthy() { found } else { JsValue::Null }
}
