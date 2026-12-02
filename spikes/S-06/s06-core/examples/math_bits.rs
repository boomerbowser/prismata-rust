//! S-06 measurement: each maths function, bit for bit, against V8's.
//!
//! `cargo run --example math_bits` (libm) and
//! `cargo run --example math_bits --features std-math` (the platform's).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::arithmetic_side_effects,
    missing_docs,
    reason = "measurement tool, not library code"
)]

use s06_core::math;
use std::collections::BTreeMap;

fn from_hex(s: &str) -> f64 {
    f64::from_bits(u64::from_str_radix(s, 16).unwrap())
}

fn ulps(a: f64, b: f64) -> u64 {
    let key = |x: f64| {
        let bits = x.to_bits().cast_signed();
        if bits < 0 { i64::MIN - bits } else { bits }
    };
    key(a).abs_diff(key(b))
}

fn main() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../vectors/out/math.bits.json");
    let doc: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut stats: BTreeMap<String, (usize, usize, u64)> = BTreeMap::new();
    for case in doc["cases"].as_array().unwrap() {
        let f = case["fn"].as_str().unwrap();
        let args: Vec<f64> = case["args"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| from_hex(a.as_str().unwrap()))
            .collect();
        let want = from_hex(case["out"].as_str().unwrap());
        let got = match f {
            "cbrt" => math::cbrt(args[0]),
            "pow" => math::pow(args[0], args[1]),
            "exp" => math::exp(args[0]),
            "sin" => math::sin(args[0]),
            "cos" => math::cos(args[0]),
            "atan2" => math::atan2(args[0], args[1]),
            "hypot" => math::hypot(args[0], args[1]),
            other => panic!("{other}"),
        };
        let key = if f == "pow" {
            format!("pow(x, {})", args[1])
        } else {
            f.to_owned()
        };
        let e = stats.entry(key).or_insert((0, 0, 0));
        e.0 += 1;
        if got.to_bits() != want.to_bits() {
            e.1 += 1;
            e.2 = e.2.max(ulps(got, want));
        }
    }
    println!("backend: {}", math::BACKEND);
    println!(
        "{:<28} {:>6} {:>9} {:>8}",
        "function", "cases", "differ", "max ulp"
    );
    for (f, (n, d, u)) in stats {
        println!("{f:<28} {n:>6} {d:>9} {u:>8}");
    }
}
