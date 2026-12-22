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
