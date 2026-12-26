//! A recipe's material moving with it (NM-2, P-43 A, P-44 A): the bend,
//! depth and tint tracks as a shadow per keyframe, and each part's clock.
//!
//! The shadow lists come from the resolved theme, as the web runtime reads
//! them (`--pr-button-default-shadow`, `-hover-`, `-pressed-`, and the
//! elevation levels). The arithmetic is `presets.materialFrames`', through
//! the ported shadow functions, so every platform computes the same frames.

use alloc::string::String;
use alloc::vec::Vec;

use prismata_core::generated::flat::motion::MAX_DURATION;
use prismata_core::generated::motion::Recipe;
use prismata_core::js::{self, JsValue};
use prismata_core::ported::DURATION_PRECISION;
use prismata_core::presets::{ShadowLayer, align_shadows, format_shadow, parse_shadow};

/// The resolved shadow lists a recipe's tracks move between, as CSS text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Shadows {
    /// A control at rest.
    pub rest: String,
    /// A control's convex state (hover).
    pub convex: String,
    /// A control's dipped state (pressed).
    pub dipped: String,
    /// The `content` elevation level.
    pub content: String,
    /// The `panel` elevation level.
    pub panel: String,
    /// The `float` elevation level.
    pub float: String,
}

impl Shadows {
    /// The lists from a resolved theme (`resolver::resolve`'s output), read as
    /// the web runtime reads them: rest is the default button's shadow, or
    /// the float level where there is none.
    #[must_use]
    pub fn from_resolved(tokens: &[(String, JsValue)]) -> Self {
        let get = |key: &str| {
            tokens
                .iter()
                .find(|(k, _)| k == key)
                .and_then(|(_, v)| v.as_str())
                .unwrap_or_default()
                .into()
        };
        let rest: String = get("--pr-button-default-shadow");
        Self {
            rest: if rest.is_empty() {
                get("--pr-shadow-float")
            } else {
                rest
            },
            convex: get("--pr-button-hover-shadow"),
            dipped: get("--pr-button-pressed-shadow"),
            content: get("--pr-shadow-content"),
            panel: get("--pr-shadow-panel"),
            float: get("--pr-shadow-float"),
        }
    }
}

/// One keyframe's material: its shadow and, where the recipe tints, its tint.
#[derive(Debug, Clone, PartialEq)]
pub struct MaterialFrame {
    /// The keyframe's offset, `None` where core spaces it evenly.
    pub offset: Option<f64>,
    /// The shadow, as CSS text on one geometry per slot.
    pub box_shadow: String,
    /// The selected tint, 0 to 1.
    pub tint: Option<f64>,
}

const NAMES: [&str; 7] = [
    "rest", "convex", "dipped", "flat", "content", "panel", "float",
];

/// The recipe's tracks as a shadow (and a tint) at each keyframe; `None` for
/// a recipe with no bend, depth or tint track.
///
/// `own` is the element's own shadow, as CSS text. Where the movement rests (an
/// arrival's end, an exit's start, both for one that returns) the frame is
/// exactly that, so nothing steps when the motion hands the element back.
///
/// `from` is the shading an interrupted movement had reached, where there was
/// one: this movement starts there, and not at its own first frame.
#[must_use]
pub fn frames(
    recipe: &Recipe,
    shadows: &Shadows,
    own: Option<&str>,
    from: Option<&str>,
) -> Option<Vec<MaterialFrame>> {
    let tracks = recipe.tracks?;
    if tracks.bend.is_none() && tracks.depth.is_none() && tracks.tint.is_none() {
        return None;
    }
    let css = |name: &str| match name {
        "rest" => shadows.rest.as_str(),
        "convex" => shadows.convex.as_str(),
        "dipped" => shadows.dipped.as_str(),
        "content" => shadows.content.as_str(),
        "panel" => shadows.panel.as_str(),
        "float" => shadows.float.as_str(),
        _ => "none",
    };
    let parsed: Vec<Vec<ShadowLayer>> = NAMES
        .iter()
        .map(|n| css(n))
        .chain(own)
        .chain(from)
        .map(|css| parse_shadow(&JsValue::String(css.into())))
        .collect();
    let aligned = align_shadows(&parsed);
    let list = |name: &str| {
        NAMES
            .iter()
            .position(|n| *n == name)
            .and_then(|i| aligned.get(i))
    };
    let rest = list("rest").cloned().unwrap_or_default();
    let mine = own.map(|_| aligned.get(NAMES.len()).cloned().unwrap_or_default());
    let present = from.map(|_| aligned.last().cloned().unwrap_or_default());
    let end = recipe.frames.len().saturating_sub(1);
    let flat = |i: usize| tracks.depth.and_then(|d| d.get(i)) == Some(&"flat");
    let (arrives, leaves) = (flat(0) && !flat(end), flat(end) && !flat(0));
    let mut out = Vec::new();
    for (i, frame) in recipe.frames.iter().enumerate() {
        let rests = (i == 0 && !arrives) || (i == end && !leaves);
        let level = tracks.depth.and_then(|d| d.get(i).copied());
        let interrupted = present.as_ref().filter(|_| i == 0);
        let mut layers = interrupted
            .or(mine.as_ref().filter(|_| rests))
            .or_else(|| level.filter(|l| !l.is_empty()).and_then(list))
            .or(mine.as_ref())
            .unwrap_or(&rest)
            .clone();
        if let Some(bend) = tracks.bend.and_then(|b| b.get(i))
            && interrupted.is_none()
            && bend.state != "rest"
            && let Some(target) = list(bend.state)
        {
            for (k, l) in layers.iter_mut().enumerate() {
                for (c, v) in l.rgba.iter_mut().enumerate() {
                    let channel = |list: &[ShadowLayer]| {
                        list.get(k)
                            .and_then(|t| t.rgba.get(c))
                            .copied()
                            .flatten()
                            .unwrap_or(f64::NAN)
                    };
                    *v = Some(
                        v.unwrap_or(f64::NAN) + (channel(target) - channel(&rest)) * bend.amount,
                    );
                }
            }
        }
        out.push(MaterialFrame {
            offset: frame.offset,
            box_shadow: format_shadow(&layers),
            tint: tracks.tint.and_then(|t| t.get(i).copied()),
        });
    }
    Some(out)
}

/// One part's clock, in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartClock {
    /// The part (`width`, `shape`, `ring`, …).
    pub part: &'static str,
    /// When it starts.
    pub delay: f64,
    /// How long it runs.
    pub duration: f64,
}

/// Each part's clock at a motion speed, as `resolve()` times the loading
/// tracks: divided by the speed, capped at the ceiling, rounded to hundredths,
/// and nothing at all under reduced motion, where every part takes its end
/// value at once. Empty for a recipe without parts.
#[must_use]
pub fn part_clocks(recipe: &Recipe, speed: f64, reduce_motion: bool) -> Vec<PartClock> {
    let timed = |v: f64| {
        if reduce_motion {
            0.0
        } else {
            js::round(js::min(MAX_DURATION, v / speed) * DURATION_PRECISION) / DURATION_PRECISION
        }
    };
    recipe
        .parts
        .unwrap_or_default()
        .iter()
        .map(|p| PartClock {
            part: p.part,
            delay: timed(p.delay),
            duration: timed(p.duration),
        })
        .collect()
}
