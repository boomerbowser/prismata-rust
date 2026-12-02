//! `verify-conformance` in miniature: every vector core's JavaScript produced
//! (`spikes/S-06/vectors/out`) replayed through the Rust ports.
//!
//! Comparison rule (recorded in docs/spikes/S-06-generation.md):
//! - numbers compare bit for bit (so `-0` differs from `0`, and every NaN is
//!   one NaN, as JavaScript has only one), except that two finite numbers
//!   within [`ULP_TOLERANCE`] of each other are reported as "within tolerance"
//!   rather than failing. S-06 found that V8's own transcendental functions are
//!   not portable bit for bit (its `pow` matches this Mac's libm), so a vector
//!   cannot promise more for a raw transcendental result. Quantised outputs
//!   (hex colours, ratios rounded to two places, resolved strings) have no
//!   tolerance at all;
//! - strings compare exactly, objects by key regardless of order;
//! - a throw compares by error class, and by message too unless the message is
//!   the engine's own wording for a property read on `undefined`, which a port
//!   cannot reproduce and no caller should parse.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    missing_docs,
    reason = "test code: a failure should panic loudly"
)]

use s06_core::js::{ErrorKind, JsError, JsValue};
use serde_json::Value;
use std::fmt::Write as _;

fn load(name: &str) -> Vec<Value> {
    let path = format!("{}/../vectors/out/{name}.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let doc: Value = serde_json::from_str(&text).unwrap();
    doc["cases"].as_array().unwrap().clone()
}

fn decode(v: &Value) -> JsValue {
    match v {
        Value::Null => JsValue::Null,
        Value::Bool(b) => JsValue::Bool(*b),
        Value::Number(n) => JsValue::Number(n.as_f64().unwrap()),
        Value::String(s) => JsValue::String(s.clone()),
        Value::Array(items) => JsValue::Array(items.iter().map(decode).collect()),
        Value::Object(map) => {
            if map.get("$undefined") == Some(&Value::Bool(true)) && map.len() == 1 {
                return JsValue::Undefined;
            }
            if let (Some(Value::String(tag)), 1) = (map.get("$f64"), map.len()) {
                return JsValue::Number(match tag.as_str() {
                    "NaN" => f64::NAN,
                    "Infinity" => f64::INFINITY,
                    "-Infinity" => f64::NEG_INFINITY,
                    "-0" => -0.0,
                    other => panic!("unknown $f64 tag {other}"),
                });
            }
            JsValue::Object(map.iter().map(|(k, v)| (k.clone(), decode(v))).collect())
        }
    }
}

/// The most a finite number may differ by, in units in the last place.
const ULP_TOLERANCE: u64 = 2;

thread_local! {
    static TOLERATED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The first difference between two values, as a path and a description.
fn diff(path: &str, got: &JsValue, want: &JsValue) -> Option<String> {
    match (got, want) {
        (JsValue::Number(a), JsValue::Number(b)) => {
            let same = a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan());
            if !same && a.is_finite() && b.is_finite() && ulps(*a, *b) <= ULP_TOLERANCE {
                TOLERATED.with(|t| t.set(t.get() + 1));
                return None;
            }
            (!same).then(|| format!("{path}: got {a:?} want {b:?} ({} ulp)", ulps(*a, *b)))
        }
        (JsValue::Array(a), JsValue::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!("{path}: length {} want {}", a.len(), b.len()));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| diff(&format!("{path}[{i}]"), x, y))
        }
        (JsValue::Object(a), JsValue::Object(b)) => {
            for (k, y) in b {
                let Some((_, x)) = a.iter().find(|(key, _)| key == k) else {
                    return Some(format!("{path}.{k}: missing"));
                };
                if let Some(d) = diff(&format!("{path}.{k}"), x, y) {
                    return Some(d);
                }
            }
            a.iter()
                .find(|(k, _)| !b.iter().any(|(key, _)| key == k))
                .map(|(k, _)| format!("{path}.{k}: unexpected"))
        }
        _ => (got != want).then(|| format!("{path}: got {got:?} want {want:?}")),
    }
}

fn ulps(a: f64, b: f64) -> u64 {
    let key = |x: f64| {
        let bits = x.to_bits().cast_signed();
        if bits < 0 { i64::MIN - bits } else { bits }
    };
    key(a).abs_diff(key(b))
}

fn error_matches(got: &JsError, want: &Value) -> Option<String> {
    let class = want["$throws"].as_str().unwrap();
    let message = want["message"].as_str().unwrap();
    let got_class = match got.kind {
        ErrorKind::TypeError => "TypeError",
        ErrorKind::RangeError => "RangeError",
    };
    if got_class != class {
        return Some(format!("threw {got_class} want {class}"));
    }
    let engine_wording = message.starts_with("Cannot read properties of");
    (!engine_wording && got.message != message)
        .then(|| format!("message {:?} want {message:?}", got.message))
}

/// Runs every case through `run`, and fails listing each mismatch.
fn check(name: &str, run: impl Fn(&Value) -> Result<JsValue, JsError>) {
    let cases = load(name);
    TOLERATED.with(|t| t.set(0));
    let mut failures = String::new();
    let mut failed = 0usize;
    for (i, case) in cases.iter().enumerate() {
        let want = &case["output"];
        let problem = match (run(case), want.get("$throws").is_some()) {
            (Ok(got), false) => diff("", &got, &decode(want)),
            (Ok(got), true) => Some(format!("returned {got:?}, want a throw {want}")),
            (Err(e), true) => error_matches(&e, want),
            (Err(e), false) => Some(format!("threw {e:?}")),
        };
        if let Some(problem) = problem {
            failed += 1;
            if failed <= 8 {
                let _ = writeln!(
                    failures,
                    "  case {i}: {problem}\n    input {}",
                    case["input"]
                );
            }
        }
    }
    assert!(
        failed == 0,
        "{name}: {failed} of {} cases differ\n{failures}",
        cases.len()
    );
    let tolerated = TOLERATED.with(std::cell::Cell::get);
    println!(
        "{name}: {} cases agree ({} numbers within {ULP_TOLERANCE} ulp, the rest bit for bit) [{}]",
        cases.len(),
        tolerated,
        s06_core::math::BACKEND
    );
}

#[test]
fn preferences_normalise() {
    use s06_core::preferences::{Defaults, normalise_preferences};
    check("preferences.normalise", |case| {
        let defaults = if case["defaults"] == "named" {
            Defaults::Named
        } else {
            Defaults::Bare
        };
        Ok(normalise_preferences(&decode(&case["input"]), defaults).to_js())
    });
}

#[test]
fn resolver_normalize() {
    check("resolver.normalize", |case| {
        Ok(s06_core::resolver::normalize(&decode(&case["input"])).to_js())
    });
}

#[test]
fn preferences_resolve_duration() {
    check("preferences.resolveDuration", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        Ok(JsValue::Number(s06_core::preferences::resolve_duration(
            &args[0], &args[1], &args[2],
        )))
    });
}

#[test]
fn resolver_composites() {
    check("resolver.composites", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        let tokens = s06_core::resolver::composites(&args[0], &args[1])?;
        Ok(JsValue::Object(
            tokens
                .into_iter()
                .map(|(k, v)| (k.to_owned(), JsValue::String(v)))
                .collect(),
        ))
    });
}

#[test]
fn palette_contrast() {
    check("palette.contrast", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        s06_core::palette::contrast(&args[0], &args[1]).map(JsValue::Number)
    });
}

#[test]
fn palette_generate() {
    check("palette.generatePalette", |case| {
        s06_core::palette::generate_palette(&decode(&case["input"])).map(|p| p.to_js())
    });
}

#[test]
fn state_indicator() {
    check("state.resolveIndicator", |case| {
        Ok(s06_core::state::resolve_indicator(&decode(&case["input"]))
            .map_or(JsValue::Null, |i| JsValue::String(i.as_str().to_owned())))
    });
}

#[test]
fn state_field() {
    check("state.resolveFieldState", |case| {
        Ok(JsValue::String(
            s06_core::state::resolve_field_state(&decode(&case["input"]))
                .as_str()
                .to_owned(),
        ))
    });
}

#[test]
fn state_range() {
    check("state.rangeProgress", |case| {
        Ok(JsValue::Number(s06_core::state::range_progress(&decode(
            &case["input"],
        ))))
    });
}
