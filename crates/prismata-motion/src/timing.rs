// lint-tokens: ported-constants
//! The timing rules T-1 to T-5 (R-45), as checks: a port of core's
//! `tools/motion-rules.cjs` at 4.0.0.
//!
//! The bounds are the published ones (`motion.timingRules` in the flat token
//! file), so this library checks its recipes against the numbers core checks
//! its own against. `cargo xtask verify-timing` fails on any finding, and on a
//! planted violation of each rule that it does not find (design 03 §1).
//!
//! Exempt from `lint-tokens` as a whole, as the other ports are: the
//! comparison tolerances (0.5ms, 1e-4) and the percentages in the messages
//! are `motion-rules.cjs`' own, not values core publishes as data.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use prismata_core::generated::data::DATA;
use prismata_core::generated::motion::{KeyframeValue, Recipe};
use prismata_core::json::Json;

/// The bounds of the five rules, as `motion.timingRules` publishes them.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// T-2: the shortest stretch between two keyframes, ms.
    pub floor_ms: f64,
    /// T-3: the least squash a touch or a passive swell reaches.
    pub floor: f64,
    /// T-3: the least squash a press reaches.
    pub press_floor: f64,
    /// T-3: the deepest squash allowed.
    pub ceiling: f64,
    /// T-3: recipes core 3.2.2 already squashed past the ceiling, kept at
    /// that depth and no deeper.
    pub deeper_in_322: Vec<(String, f64)>,
    /// T-4: a departure's least share of its arrival.
    pub from: f64,
    /// T-4: a departure's greatest share of its arrival.
    pub to: f64,
    /// Each rule's title, for the findings.
    pub titles: [String; 5],
}

/// Why the published rules could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RulesError(pub String);

fn number(node: Option<&Json>, at: &str) -> Result<f64, RulesError> {
    match node {
        Some(Json::Number(v)) if v.is_finite() => Ok(*v),
        other => Err(RulesError(format!(
            "motion.timingRules {at} is not a number: {other:?}"
        ))),
    }
}

impl Rules {
    /// The rules core publishes. A bound that is not a number is an error,
    /// because it would pass every comparison silently.
    ///
    /// # Errors
    /// When `motion.timingRules` lacks a bound or holds one that is not a
    /// finite number.
    pub fn published() -> Result<Self, RulesError> {
        let rules = DATA
            .get("motion")
            .and_then(|m| m.get("timingRules"))
            .ok_or_else(|| RulesError("prismata.json has no motion.timingRules".into()))?;
        let rule = |id: &str| rules.get(id);
        let title = |id: &str| {
            rule(id)
                .and_then(|r| r.get("title"))
                .and_then(Json::as_str)
                .unwrap_or(id)
                .into()
        };
        let t3 = rule("T-3");
        let deeper_in_322 = t3
            .and_then(|r| r.get("deeperIn322"))
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .filter(|(k, _)| !k.starts_with('$'))
            .map(|(k, v)| Ok(((*k).into(), number(Some(v), "T-3.deeperIn322")?)))
            .collect::<Result<Vec<_>, RulesError>>()?;
        Ok(Self {
            floor_ms: number(rule("T-2").and_then(|r| r.get("floorMs")), "T-2.floorMs")?,
            floor: number(t3.and_then(|r| r.get("floor")), "T-3.floor")?,
            press_floor: number(t3.and_then(|r| r.get("pressFloor")), "T-3.pressFloor")?,
            ceiling: number(t3.and_then(|r| r.get("ceiling")), "T-3.ceiling")?,
            deeper_in_322,
            from: number(rule("T-4").and_then(|r| r.get("from")), "T-4.from")?,
            to: number(rule("T-4").and_then(|r| r.get("to")), "T-4.to")?,
            titles: ["T-1", "T-2", "T-3", "T-4", "T-5"].map(title),
        })
    }
}

/// What the rules read of a recipe. [`Timed::of`] takes it from a generated
/// recipe; a check that plants a violation edits a copy.
#[derive(Debug, Clone, PartialEq)]
pub struct Timed {
    /// The recipe's id.
    pub id: String,
    /// Its authored duration, ms.
    pub duration: f64,
    /// Each keyframe's offset, `None` where core leaves it to be spaced evenly.
    pub offsets: Vec<Option<f64>>,
    /// Each keyframe's `transform`, where it has one.
    pub transforms: Vec<String>,
    /// Its timing intention (`touch`, `passive`, `arrival`, `departure`, `held`).
    pub timing: String,
    /// For a departure, the arrival it undoes.
    pub arrival: Option<String>,
    /// The earliest delay of its parts, for a recipe that moves its parts on
    /// their own clocks.
    pub first_part_delay: Option<f64>,
    /// A continuous indicator, which has no start, peak or arrival.
    pub continuous: bool,
}

impl Timed {
    /// What the rules read of a generated recipe.
    #[must_use]
    pub fn of(recipe: &Recipe) -> Self {
        Self {
            id: recipe.id.into(),
            duration: recipe.duration.0,
            offsets: recipe.keyframes.iter().map(|k| k.offset).collect(),
            transforms: recipe
                .keyframes
                .iter()
                .filter_map(|k| {
                    k.declarations.iter().find_map(|(p, v)| match (p, v) {
                        (&"transform", KeyframeValue::Text(t)) => Some((*t).into()),
                        _ => None,
                    })
                })
                .collect(),
            timing: recipe.timing.name().into(),
            arrival: recipe.arrival.map(Into::into),
            first_part_delay: recipe
                .parts
                .map(|parts| parts.iter().map(|p| p.delay).fold(f64::INFINITY, f64::min)),
            continuous: recipe.continuous.is_some(),
        }
    }
}

/// `deepest(recipe)`: the largest distance of a `scale()`'s sides from 1.
#[must_use]
pub fn deepest(transforms: &[String]) -> f64 {
    let mut d = 0.0f64;
    for transform in transforms {
        let mut rest = transform.as_str();
        while let Some(at) = rest.find("scale(") {
            rest = rest.get(at.saturating_add(6)..).unwrap_or_default();
            let Some(close) = rest.find(')') else { break };
            let inside = rest.get(..close).unwrap_or_default();
            // Core's pattern takes one or two sides of digits and points.
            let texts: Vec<&str> = inside.split(',').map(str::trim).collect();
            let plain =
                |t: &&str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit() || c == '.');
            if texts.is_empty() || texts.len() > 2 || !texts.iter().all(plain) {
                continue;
            }
            let sides: Vec<f64> = texts
                .iter()
                .map(|s| s.parse::<f64>().unwrap_or(f64::NAN))
                .collect();
            if let Some(x) = sides.first().copied().filter(|v| v.is_finite()) {
                let y = sides.get(1).copied().filter(|v| v.is_finite()).unwrap_or(x);
                d = d.max((x - 1.0).abs()).max((y - 1.0).abs());
            }
        }
    }
    d
}

/// One broken rule.
#[derive(Debug, Clone, PartialEq)]
pub struct Finding {
    /// `T-1` to `T-5`.
    pub rule: &'static str,
    /// The recipe, or the class for T-5.
    pub id: String,
    /// What was found, as core words it.
    pub message: String,
}

fn median(mut list: Vec<f64>) -> f64 {
    list.sort_by(f64::total_cmp);
    let n = list.len();
    if n == 0 {
        return f64::NAN;
    }
    let mid = n / 2;
    if n % 2 == 1 {
        list.get(mid).copied().unwrap_or(f64::NAN)
    } else {
        let a = list.get(mid.saturating_sub(1)).copied().unwrap_or(f64::NAN);
        let b = list.get(mid).copied().unwrap_or(f64::NAN);
        f64::midpoint(a, b)
    }
}

/// `checkTimingRules(recipes, rules)`: every broken rule, in core's order.
#[must_use]
#[allow(
    clippy::too_many_lines,
    reason = "one pass per rule, in core's order, to read beside motion-rules.cjs"
)]
pub fn check(recipes: &[Timed], rules: &Rules) -> Vec<Finding> {
    let mut found = Vec::new();
    let title = |i: usize| rules.titles.get(i).map_or("", String::as_str);
    let mut fail = |rule: &'static str, index: usize, id: &str, message: String| {
        found.push(Finding {
            rule,
            id: id.into(),
            message: format!("{id}: {message} ({rule}, {})", title(index)),
        });
    };
    for r in recipes.iter().filter(|r| !r.continuous) {
        // T-1: nothing waits; a staged part may start later so long as the
        // movement itself starts at once.
        let starts = r.first_part_delay.unwrap_or(0.0);
        if starts != 0.0 {
            fail(
                "T-1",
                0,
                &r.id,
                format!("starts {starts}ms after the touch"),
            );
        }
        // T-2: no stretch between two keyframes is shorter than the floor.
        let last = r.offsets.len().saturating_sub(1);
        #[allow(
            clippy::cast_precision_loss,
            reason = "a recipe has a handful of keyframes"
        )]
        let offsets: Vec<f64> = r
            .offsets
            .iter()
            .enumerate()
            .map(|(i, o)| o.unwrap_or(i as f64 / last as f64))
            .collect();
        for (i, pair) in offsets.windows(2).enumerate() {
            if let [a, b] = pair {
                let span = (b - a) * r.duration;
                if span < rules.floor_ms - 0.5 {
                    fail(
                        "T-2",
                        1,
                        &r.id,
                        format!(
                            "keyframes {i} to {} are {:.0}ms apart, under {}ms",
                            i.saturating_add(1),
                            span,
                            rules.floor_ms
                        ),
                    );
                }
            }
        }
        // T-3: a squash answering a touch or swelling under a pointer reaches
        // the floor (a press, the press floor), and none passes the ceiling.
        let d = deepest(&r.transforms);
        if d > 0.0 && matches!(r.timing.as_str(), "touch" | "passive") {
            let floor = if r.id == "press" {
                rules.press_floor
            } else {
                rules.floor
            };
            if d < floor - 1e-4 {
                fail(
                    "T-3",
                    2,
                    &r.id,
                    format!("squashes {:.1}%, under {:.0}%", d * 100.0, floor * 100.0),
                );
            }
        }
        let allowed = rules
            .deeper_in_322
            .iter()
            .find(|(id, _)| *id == r.id)
            .map_or(rules.ceiling, |(_, v)| *v);
        if d > allowed + 1e-4 {
            fail(
                "T-3",
                2,
                &r.id,
                format!("squashes {:.1}%, past {:.1}%", d * 100.0, allowed * 100.0),
            );
        }
        // T-4: a departure lasts between two thirds of its arrival and its
        // full length.
        if r.timing == "departure" {
            match r
                .arrival
                .as_ref()
                .and_then(|a| recipes.iter().find(|x| x.id == *a))
            {
                None => fail(
                    "T-4",
                    3,
                    &r.id,
                    format!("names no arrival it undoes ({:?})", r.arrival),
                ),
                Some(a) => {
                    let ratio = r.duration / a.duration;
                    if ratio < rules.from - 1e-4 || ratio > rules.to + 1e-4 {
                        fail(
                            "T-4",
                            3,
                            &r.id,
                            format!("lasts {:.1}% of {}", ratio * 100.0, a.id),
                        );
                    }
                }
            }
        }
    }
    // T-5: length follows intention, class against class.
    let of = |class: &str| {
        median(
            recipes
                .iter()
                .filter(|r| r.timing == class && !r.continuous)
                .map(|r| r.duration)
                .collect(),
        )
    };
    let (touch, arrival, held) = (of("touch"), of("arrival"), of("held"));
    if touch.partial_cmp(&arrival) != Some(core::cmp::Ordering::Less) {
        fail(
            "T-5",
            4,
            "touch",
            format!(
                "the median touch ({touch}ms) is not answered sooner than the median arrival ({arrival}ms)"
            ),
        );
    }
    if arrival.partial_cmp(&held) != Some(core::cmp::Ordering::Less) {
        fail(
            "T-5",
            4,
            "arrival",
            format!(
                "the median arrival ({arrival}ms) is not shorter than the median composition ({held}ms)"
            ),
        );
    }
    found
}

/// Every generated recipe, as the rules read it.
#[must_use]
pub fn recipes() -> Vec<Timed> {
    prismata_core::generated::motion::RECIPES
        .iter()
        .map(|r| Timed::of(r))
        .collect()
}
