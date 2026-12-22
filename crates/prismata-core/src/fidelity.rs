//! Port of `resolveFidelity` in `core/assets/core/fidelity.js`: the material
//! fidelity a scope renders at, from what the product asked for, its device
//! rules, and the device's signals.
//!
//! The rest of `fidelity.js` drives the DOM (applying a tier, the SVG lens,
//! freezing Plastic for `lite`); `prismata-render` does that natively. The
//! signals here are core's browser vocabulary. Native ones (adapter type,
//! device class, power saving, thermal state) wait on `export-needs.md` X-12.
//!
//! A rule may name a value as a regular expression written `"/source/flags"`.
//! It is compiled by `regex-automata`, which accepts the syntax core's rules
//! use (alternation, anchors, classes, case folding) but not JavaScript's
//! look-arounds or back-references: such a pattern fails here as a
//! `SyntaxError` where a browser would accept it (S-06 finding, X-12).

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use regex_automata::meta::Regex;
use regex_automata::util::syntax;

use crate::js::{self, JsError, JsValue};

/// A material fidelity tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tier {
    /// The approved appearance; the default.
    Baseline,
    /// Rim dispersion on the glass bend and a specular, for capable GPUs.
    Full,
    /// No live backdrop filters: Frost and Resin from a frozen Plastic.
    Lite,
}

impl Tier {
    /// Core's name for it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Baseline => "baseline",
            Self::Full => "full",
            Self::Lite => "lite",
        }
    }

    /// Parses core's name for it.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "baseline" => Some(Self::Baseline),
            "full" => Some(Self::Full),
            "lite" => Some(Self::Lite),
            _ => None,
        }
    }

    fn parse(value: &JsValue) -> Option<Self> {
        Self::from_name(value.as_str()?)
    }
}

/// A resolved tier and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The tier.
    pub tier: Tier,
    /// Why, as core words it ("requested", "rule 0 (slow phones)", …).
    pub reason: String,
}

impl Resolution {
    fn new(tier: Tier, reason: impl Into<String>) -> Self {
        Self {
            tier,
            reason: reason.into(),
        }
    }

    /// The object core returns.
    #[must_use]
    pub fn to_js(&self) -> JsValue {
        JsValue::Object(vec![
            ("tier".into(), JsValue::String(self.tier.name().into())),
            ("reason".into(), JsValue::String(self.reason.clone())),
        ])
    }
}

/// Renderers that draw on the CPU (`SOFTWARE_RENDERERS`), matched without case.
const SOFTWARE_RENDERERS: [&str; 5] = [
    "swiftshader",
    "llvmpipe",
    "softpipe",
    "microsoft basic render",
    "software",
];

/// JavaScript's line terminators, which `.` in `^\/(.*)\/([a-z]*)$` stops at.
fn is_line_terminator(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `toPattern(value)` for a string: `"/source/flags"` as a pattern, if it is one.
fn as_pattern(text: &str) -> Option<(&str, &str)> {
    let rest = text.strip_prefix('/')?;
    let slash = rest.rfind('/')?;
    let (source, flags) = (rest.get(..slash)?, rest.get(slash.saturating_add(1)..)?);
    let shaped =
        flags.bytes().all(|b| b.is_ascii_lowercase()) && !source.contains(is_line_terminator);
    shaped.then_some((source, flags))
}

/// `new RegExp(source, flags)`, or the `SyntaxError` JavaScript would throw
/// (or that this engine throws for syntax it does not share with JavaScript).
fn compile(source: &str, flags: &str) -> Result<Regex, JsError> {
    let mut seen = String::new();
    for flag in flags.chars() {
        if !"dgimsuvy".contains(flag) || seen.contains(flag) {
            return Err(JsError::syntax_error(format!(
                "Invalid flags supplied to RegExp constructor '{flags}'"
            )));
        }
        seen.push(flag);
    }
    if seen.contains('u') && seen.contains('v') {
        return Err(JsError::syntax_error(format!(
            "Invalid flags supplied to RegExp constructor '{flags}'"
        )));
    }
    let config = syntax::Config::new()
        .case_insensitive(seen.contains('i'))
        .multi_line(seen.contains('m'))
        .dot_matches_new_line(seen.contains('s'));
    Regex::builder().syntax(config).build(source).map_err(|e| {
        JsError::syntax_error(format!(
            "Invalid regular expression: /{source}/{flags}: {e}"
        ))
    })
}

/// `matchesValue(expected, actual)`.
#[allow(
    clippy::float_cmp,
    reason = "`pattern === actual` is exact equality, as JavaScript compares numbers"
)]
fn matches_value(expected: &JsValue, actual: &JsValue) -> Result<bool, JsError> {
    match expected {
        JsValue::Array(options) => {
            for option in options {
                if matches_value(option, actual)? {
                    return Ok(true);
                }
            }
            Ok(false)
        }
        JsValue::String(text) => {
            if let Some((source, flags)) = as_pattern(text) {
                let regex = compile(source, flags)?;
                return Ok(actual.as_str().is_some_and(|a| regex.is_match(a)));
            }
            Ok(actual
                .as_str()
                .is_some_and(|a| a.to_lowercase() == text.to_lowercase()))
        }
        // `pattern === actual`: strict equality; objects are never equal.
        JsValue::Number(a) => Ok(matches!(actual, JsValue::Number(b) if a == b)),
        JsValue::Bool(a) => Ok(matches!(actual, JsValue::Bool(b) if a == b)),
        JsValue::Null => Ok(matches!(actual, JsValue::Null)),
        JsValue::Undefined => Ok(matches!(actual, JsValue::Undefined)),
        JsValue::Object(_) => Ok(false),
    }
}

/// The entries `Object.entries(when)` yields: an object's own pairs, an
/// array's or a string's indices (which no rule key matches), or none.
fn entries(when: &JsValue) -> Vec<(String, JsValue)> {
    match when {
        JsValue::Object(pairs) => pairs.clone(),
        JsValue::Array(items) => items
            .iter()
            .enumerate()
            .map(|(i, v)| (format!("{i}"), v.clone()))
            .collect(),
        JsValue::String(text) => text
            .chars()
            .enumerate()
            .map(|(i, c)| (format!("{i}"), JsValue::String(c.into())))
            .collect(),
        _ => Vec::new(),
    }
}

/// `ruleMatches(rule, signals)`: every key of `when` must match; an unknown
/// key never does, and a signal the device does not report never matches.
fn rule_matches(rule: &JsValue, signals: &JsValue) -> Result<bool, JsError> {
    let when = if rule.truthy() {
        rule.get("when")
    } else {
        rule
    };
    let empty = JsValue::Undefined;
    let s = if signals.truthy() { signals } else { &empty };
    for (key, expected) in entries(if when.truthy() { when } else { &empty }) {
        let ok = match key.as_str() {
            "platform" | "model" | "gpu" | "mobile" => matches_value(&expected, s.get(&key))?,
            "brand" => match s.get("brands") {
                brands if !brands.truthy() => false,
                JsValue::Array(brands) => {
                    let mut any = false;
                    for brand in brands {
                        if matches_value(&expected, brand)? {
                            any = true;
                            break;
                        }
                    }
                    any
                }
                _ => {
                    return Err(JsError::type_error(
                        "(s.brands || []).some is not a function",
                    ));
                }
            },
            "maxDeviceMemory" => js::less_or_equal(s.get("deviceMemory"), &expected),
            "minDeviceMemory" => js::greater_or_equal(s.get("deviceMemory"), &expected),
            "maxCores" => js::less_or_equal(s.get("cores"), &expected),
            "minCores" => js::greater_or_equal(s.get("cores"), &expected),
            _ => false,
        };
        if !ok {
            return Ok(false);
        }
    }
    Ok(true)
}

/// `resolveFidelity(options)`: `{ requested, rules, signals, effects }`.
///
/// # Errors
/// What core throws: a `SyntaxError` for a rule's invalid pattern, a
/// `TypeError` for `brands` that is not an array, each only when reached.
pub fn resolve_fidelity(options: &JsValue) -> Result<Resolution, JsError> {
    let empty = JsValue::Undefined;
    let o = if options.truthy() { options } else { &empty };
    let requested = o
        .get("requested")
        .as_str()
        .filter(|r| matches!(*r, "baseline" | "full" | "lite" | "auto"))
        .unwrap_or("baseline");
    let signals = if o.get("signals").truthy() {
        o.get("signals")
    } else {
        &empty
    };
    if requested == "baseline" {
        return Ok(Resolution::new(Tier::Baseline, "requested"));
    }
    if signals.get("reducedTransparency").is_true()
        || signals.get("forcedColors").is_true()
        || o.get("effects").as_str() == Some("opaque")
    {
        return Ok(Resolution::new(Tier::Baseline, "accessibility setting"));
    }
    if let JsValue::Array(rules) = o.get("rules") {
        for (i, rule) in rules.iter().enumerate() {
            let Some(tier) = rule
                .truthy()
                .then(|| Tier::parse(rule.get("tier")))
                .flatten()
            else {
                continue;
            };
            if rule_matches(rule, signals)? {
                let name = rule.get("name");
                let suffix = if name.truthy() {
                    format!(" ({})", js::to_js_string(name))
                } else {
                    String::new()
                };
                return Ok(Resolution::new(tier, format!("rule {i}{suffix}")));
            }
        }
    }
    match requested {
        "full" => return Ok(Resolution::new(Tier::Full, "requested")),
        "lite" => return Ok(Resolution::new(Tier::Lite, "requested")),
        _ => {}
    }
    if let Some(gpu) = signals.get("gpu").as_str() {
        let gpu = gpu.to_lowercase();
        if SOFTWARE_RENDERERS.iter().any(|r| gpu.contains(r)) {
            return Ok(Resolution::new(Tier::Lite, "software renderer"));
        }
    }
    if signals.get("saveData").is_true() {
        return Ok(Resolution::new(Tier::Lite, "data saver"));
    }
    let two = JsValue::Number(crate::ported::LITE_MAX_DEVICE_MEMORY);
    if matches!(signals.get("deviceMemory"), JsValue::Number(_))
        && js::less_or_equal(signals.get("deviceMemory"), &two)
    {
        return Ok(Resolution::new(Tier::Lite, "device memory"));
    }
    let four = JsValue::Number(crate::ported::LITE_MAX_MOBILE_CORES);
    if signals.get("mobile").is_true()
        && matches!(signals.get("cores"), JsValue::Number(_))
        && js::less_or_equal(signals.get("cores"), &four)
    {
        return Ok(Resolution::new(Tier::Lite, "low-core mobile"));
    }
    Ok(Resolution::new(Tier::Full, "auto"))
}
