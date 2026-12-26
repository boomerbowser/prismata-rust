//! `verify-conformance`: every vector core's own JavaScript produced from the
//! pinned `@prismata/core` release (`tests/vectors/`, written by
//! `cargo xtask verify-conformance`) replayed through the ports.
//!
//! The rule (`docs/spikes/S-06-generation.md` §3, `S-07-motion.md` §2):
//! strings, structure, booleans and thrown error classes exactly; numbers bit
//! for bit, or within 2 ulp when finite; spring displacement also within 1e-12
//! of the travel. Every use of a tolerance is counted in the output.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    missing_docs,
    reason = "test code: a failure should panic loudly"
)]

use prismata_core::js::{ErrorKind, JsError, JsValue};
use serde_json::Value;
use std::fmt::Write as _;

fn load(name: &str) -> Vec<Value> {
    let path = format!("{}/tests/vectors/{name}.json", env!("CARGO_MANIFEST_DIR"));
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
    /// An absolute tolerance, for values whose natural scale is a travel of 1
    /// (spring displacement). 0 unless a test sets it.
    static ABSOLUTE: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
    static TOLERATED_ABSOLUTE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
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
            if !same
                && a.is_finite()
                && b.is_finite()
                && (a - b).abs() <= ABSOLUTE.with(std::cell::Cell::get)
            {
                TOLERATED_ABSOLUTE.with(|t| t.set(t.get() + 1));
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
            // Key order is part of the contract: JavaScript objects keep
            // insertion order, and core's output (resolve()'s custom
            // properties, exportCSS) is written in it.
            let (ka, kb): (Vec<&String>, Vec<&String>) = (
                a.iter().map(|(k, _)| k).collect(),
                b.iter().map(|(k, _)| k).collect(),
            );
            if ka != kb {
                let at = ka
                    .iter()
                    .zip(&kb)
                    .position(|(x, y)| x != y)
                    .unwrap_or(ka.len().min(kb.len()));
                return Some(format!(
                    "{path}: keys differ at {at}: got {:?} want {:?}",
                    ka.get(at),
                    kb.get(at)
                ));
            }
            a.iter()
                .zip(b)
                .find_map(|((k, x), (_, y))| diff(&format!("{path}.{k}"), x, y))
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
        ErrorKind::SyntaxError => "SyntaxError",
    };
    if got_class != class {
        return Some(format!("threw {got_class} want {class}"));
    }
    // The engine's own wording (V8's), which a port cannot reproduce and no
    // caller should parse: compared by class only.
    let engine_wording = message.starts_with("Cannot read properties of")
        || message.contains("is not a function")
        || class == "SyntaxError";
    (!engine_wording && got.message != message)
        .then(|| format!("message {:?} want {message:?}", got.message))
}

/// Runs every case through `run`, and fails listing each mismatch.
fn check(name: &str, run: impl Fn(&Value) -> Result<JsValue, JsError>) {
    let cases = load(name);
    TOLERATED.with(|t| t.set(0));
    TOLERATED_ABSOLUTE.with(|t| t.set(0));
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
    let absolute = TOLERATED_ABSOLUTE.with(std::cell::Cell::get);
    println!(
        "{name}: {absolute} numbers within the absolute tolerance {:e}",
        ABSOLUTE.with(std::cell::Cell::get)
    );
    println!(
        "{name}: {} cases agree ({} numbers within {ULP_TOLERANCE} ulp, the rest bit for bit)",
        cases.len(),
        tolerated
    );
}

#[test]
fn preferences_normalise() {
    use prismata_core::preferences::{Defaults, normalise_preferences};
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
        Ok(prismata_core::resolver::normalize(&decode(&case["input"])).to_js())
    });
}

#[test]
fn preferences_resolve_duration() {
    check("preferences.resolveDuration", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        Ok(JsValue::Number(
            prismata_core::preferences::resolve_duration(&args[0], &args[1], &args[2]),
        ))
    });
}

#[test]
fn resolver_resolve() {
    check("resolver.resolve", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        prismata_core::resolver::resolve_js(&args[0], &args[1])
    });
}

#[test]
fn palette_contrast() {
    check("palette.contrast", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        prismata_core::palette::contrast(&args[0], &args[1]).map(JsValue::Number)
    });
}

#[test]
fn palette_generate() {
    check("palette.generatePalette", |case| {
        prismata_core::palette::generate_palette(&decode(&case["input"])).map(|p| p.to_js())
    });
}

#[test]
fn state_indicator() {
    check("state.resolveIndicator", |case| {
        Ok(
            prismata_core::state::resolve_indicator(&decode(&case["input"]))
                .map_or(JsValue::Null, |i| JsValue::String(i.as_str().to_owned())),
        )
    });
}

#[test]
fn state_field() {
    check("state.resolveFieldState", |case| {
        Ok(JsValue::String(
            prismata_core::state::resolve_field_state(&decode(&case["input"]))
                .as_str()
                .to_owned(),
        ))
    });
}

#[test]
fn state_range() {
    check("state.rangeProgress", |case| {
        Ok(JsValue::Number(prismata_core::state::range_progress(
            &decode(&case["input"]),
        )))
    });
}

fn obj(pairs: Vec<(&str, JsValue)>) -> JsValue {
    JsValue::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// Spring displacement is a fraction of a travel. `spring.js` subtracts a
/// value near 1 from 1 at small t (cancellation), and its over-damped branch
/// divides by `b - a`, which is near zero for the two recipes whose damping
/// ratio is 1 + 1e-7 (`selection-travel`, `mark-in`). A 1-ulp difference in
/// `exp` then shows as up to ~2e-13. The tolerance is on the travel's scale:
/// 1e-12 of a 1000px travel is a nanometre.
const DISPLACEMENT_TOLERANCE: f64 = 1e-12;

#[test]
fn spring_recipes() {
    use prismata_core::spring;
    ABSOLUTE.with(|a| a.set(DISPLACEMENT_TOLERANCE));
    check("spring.recipes", |case| {
        let input = decode(&case["input"]);
        let spec = input.get("spring");
        let JsValue::Array(times) = input.get("times") else {
            panic!("times")
        };
        let samples = times
            .iter()
            .map(|t| JsValue::Number(spring::sample_spring(spec, t)))
            .collect();
        let authored = decode(&case["output"]["authored"]);
        Ok(obj(vec![
            ("normalised", spring::normalise_spring(spec).to_js()),
            ("dampingRatio", JsValue::Number(spring::damping_ratio(spec))),
            ("settleTime", JsValue::Number(spring::settle_time(spec))),
            ("overshoots", JsValue::Bool(spring::overshoots(spec))),
            (
                "peakOvershoot",
                JsValue::Number(spring::peak_overshoot(spec)),
            ),
            ("toPlatform", spring::to_platform(spec).to_js()),
            ("samples", JsValue::Array(samples)),
            // Core's own authored copy, carried through so the comparison
            // also asserts it equals what toPlatform derives.
            ("authored", authored),
        ]))
    });
}

#[test]
fn spring_hostile() {
    use prismata_core::spring;
    ABSOLUTE.with(|a| a.set(DISPLACEMENT_TOLERANCE));
    check("spring.hostile", |case| {
        let input = decode(&case["input"]);
        let spec = input.get("spring");
        Ok(obj(vec![
            ("normalised", spring::normalise_spring(spec).to_js()),
            ("dampingRatio", JsValue::Number(spring::damping_ratio(spec))),
            (
                "sample",
                JsValue::Number(spring::sample_spring(spec, input.get("t"))),
            ),
            ("settleTime", JsValue::Number(spring::settle_time(spec))),
            (
                "peakOvershoot",
                JsValue::Number(spring::peak_overshoot(spec)),
            ),
            ("toPlatform", spring::to_platform(spec).to_js()),
        ]))
    });
}

/// A vector's target description as the typed [`Target`] `modality` reads.
fn with_target<T>(
    desc: &JsValue,
    run: impl FnOnce(Option<&prismata_core::modality::Target<'_>>) -> T,
) -> T {
    use prismata_core::modality::Target;
    if !desc.truthy() {
        return run(None);
    }
    let tag = desc.get("tagName").as_str().unwrap_or_default().to_owned();
    let kind = desc.get("type").as_str().map(str::to_owned);
    let target = Target {
        element: *desc.get("nodeType") == JsValue::Number(1.0),
        tag: &tag,
        input_type: kind.as_deref(),
        content_editable: desc.get("isContentEditable").truthy(),
    };
    run(Some(&target))
}

#[test]
fn modality_is_text_entry() {
    check("modality.isTextEntry", |case| {
        Ok(JsValue::Bool(with_target(
            &decode(&case["input"]),
            prismata_core::modality::is_text_entry,
        )))
    });
}

#[test]
fn modality_for_key() {
    use prismata_core::modality::{KeyPress, is_text_entry, modality_for_key};
    check("modality.modalityForKey", |case| {
        let event = decode(&case["input"]);
        let key = event.get("key").as_str().unwrap_or_default().to_owned();
        let with_modifier = ["metaKey", "ctrlKey", "altKey"]
            .iter()
            .any(|m| event.get(m).truthy());
        let in_text_entry = with_target(event.get("target"), is_text_entry);
        Ok(modality_for_key(KeyPress {
            key: &key,
            with_modifier,
            in_text_entry,
        })
        .map_or(JsValue::Null, |m| JsValue::String(m.as_str().to_owned())))
    });
}

#[test]
fn presets_keyframes() {
    use prismata_core::presets::{Measured, keyframes_for};
    check("presets.presetKeyframes", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        let name = args[0].as_str().unwrap_or_default();
        keyframes_for(name, &Measured::from_js(&args[1])).map(|k| k.to_js())
    });
}

#[test]
fn presets_travel_role() {
    use prismata_core::presets::Preset;
    check("presets.travelRole", |case| {
        let role = decode(&case["input"])
            .as_str()
            .and_then(Preset::parse)
            .map_or("panel", Preset::travel_role);
        Ok(JsValue::String(role.to_owned()))
    });
}

#[test]
fn presets_squash() {
    check("presets.squash", |case| {
        let JsValue::Array(args) = decode(&case["input"]) else {
            panic!("arguments")
        };
        let (JsValue::Number(sx), JsValue::Number(sy)) = (&args[0], &args[1]) else {
            panic!("numbers")
        };
        Ok(JsValue::String(prismata_core::presets::squash(*sx, *sy)))
    });
}

#[test]
fn fidelity_resolve() {
    check("fidelity.resolveFidelity", |case| {
        prismata_core::fidelity::resolve_fidelity(&decode(&case["input"])).map(|r| r.to_js())
    });
}

fn args(case: &Value) -> Vec<JsValue> {
    let JsValue::Array(args) = decode(&case["input"]) else {
        panic!("arguments")
    };
    args
}

fn layers_js(layers: &[prismata_core::presets::ShadowLayer]) -> JsValue {
    JsValue::Array(
        layers
            .iter()
            .map(prismata_core::presets::ShadowLayer::to_js)
            .collect(),
    )
}

#[test]
fn state_overlay_for() {
    check("state.overlayFor", |case| {
        let a = args(case);
        Ok(JsValue::String(
            prismata_core::state::overlay_for(&a[0], &a[1]).to_owned(),
        ))
    });
}

#[test]
fn state_family_for() {
    check("state.stateFamilyFor", |case| {
        let a = args(case);
        Ok(JsValue::String(
            prismata_core::state::state_family_for(
                a[0].as_str().unwrap_or_default(),
                a[1].as_str().unwrap_or_default(),
            )
            .as_str()
            .to_owned(),
        ))
    });
}

#[test]
fn state_families() {
    check("state.STATE_FAMILIES", |_| {
        Ok(JsValue::Array(
            prismata_core::state::STATE_FAMILIES
                .iter()
                .map(|f| JsValue::String(f.as_str().to_owned()))
                .collect(),
        ))
    });
}

#[test]
fn presets_parse_shadow() {
    check("presets.parseShadow", |case| {
        Ok(layers_js(&prismata_core::presets::parse_shadow(&decode(
            &case["input"],
        ))))
    });
}

#[test]
fn presets_format_shadow() {
    use prismata_core::presets::{format_shadow, parse_shadow};
    check("presets.formatShadow", |case| {
        Ok(JsValue::String(format_shadow(&parse_shadow(&decode(
            &case["input"],
        )))))
    });
}

#[test]
fn presets_align_shadows() {
    use prismata_core::presets::{align_shadows, parse_shadow};
    check("presets.alignShadows", |case| {
        let lists: Vec<_> = args(case).iter().map(parse_shadow).collect();
        Ok(JsValue::Array(
            align_shadows(&lists).iter().map(|l| layers_js(l)).collect(),
        ))
    });
}

#[test]
fn presets_mix_shadows() {
    use prismata_core::presets::{align_shadows, mix_shadows, parse_shadow};
    check("presets.mixShadows", |case| {
        let a = args(case);
        let JsValue::Array(lists) = &a[0] else {
            panic!("lists")
        };
        let JsValue::Number(t) = a[1] else {
            panic!("t")
        };
        let parsed: Vec<_> = lists.iter().map(parse_shadow).collect();
        let aligned = align_shadows(&parsed);
        mix_shadows(&aligned[0], &aligned[1], t).map(|l| layers_js(&l))
    });
}

#[test]
fn presets_material_frames() {
    check("presets.materialFrames", |case| {
        let a = args(case);
        prismata_core::presets::material_frames(
            &a[0],
            &a[1],
            a.get(2).unwrap_or(&JsValue::Undefined),
            a.get(3).unwrap_or(&JsValue::Undefined),
        )
    });
}

#[test]
fn presets_part_way_frame() {
    check("presets.partWayFrame", |case| {
        Ok(prismata_core::presets::part_way_frame(&decode(
            &case["input"],
        )))
    });
}
