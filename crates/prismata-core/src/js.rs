//! The JavaScript semantics core's functions depend on, made explicit.
//!
//! Core's functions accept *untrusted* values: a preferences object read back
//! from storage, options a product passes in. What they do with a string where a
//! number belongs, or with `null`, is part of their observable behaviour, so a
//! port that is to agree with them on every input has to reproduce JavaScript's
//! coercions. This module is that reproduction, and nothing else. S-06's finding
//! is whether the library should keep it (see docs/spikes/S-06-generation.md).

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

/// A JavaScript value, as far as core's inputs and outputs need one.
/// Objects keep their keys in insertion order, as JavaScript's do.
#[derive(Debug, Clone, PartialEq)]
pub enum JsValue {
    /// `undefined`
    Undefined,
    /// `null`
    Null,
    /// A boolean.
    Bool(bool),
    /// A number (an IEEE 754 double).
    Number(f64),
    /// A string.
    String(String),
    /// An array.
    Array(Vec<JsValue>),
    /// A plain object.
    Object(Vec<(String, JsValue)>),
}

static UNDEFINED: JsValue = JsValue::Undefined;

impl JsValue {
    /// `value[key]` for a key that is not an index: an object's own property, or
    /// `undefined`. Inherited properties (`constructor`, `toString`) are not
    /// modelled; no core function reads one.
    #[must_use]
    pub fn get(&self, key: &str) -> &JsValue {
        match self {
            JsValue::Object(entries) => entries
                .iter()
                .rev()
                .find(|(k, _)| k == key)
                .map_or(&UNDEFINED, |(_, v)| v),
            _ => &UNDEFINED,
        }
    }

    /// `!!value`
    #[must_use]
    pub fn truthy(&self) -> bool {
        match self {
            JsValue::Undefined | JsValue::Null => false,
            JsValue::Bool(b) => *b,
            JsValue::Number(n) => !(n.is_nan() || *n == 0.0),
            JsValue::String(s) => !s.is_empty(),
            JsValue::Array(_) | JsValue::Object(_) => true,
        }
    }

    /// `typeof value === 'object' && value !== null`, which arrays also satisfy.
    #[must_use]
    pub fn is_object(&self) -> bool {
        matches!(self, JsValue::Array(_) | JsValue::Object(_))
    }

    /// The string, if this is one.
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            JsValue::String(s) => Some(s),
            _ => None,
        }
    }

    /// `value === true`
    #[must_use]
    pub fn is_true(&self) -> bool {
        matches!(self, JsValue::Bool(true))
    }
}

/// Which kind of error a JavaScript function threw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// `TypeError`
    TypeError,
    /// `RangeError`
    RangeError,
    /// `SyntaxError`
    SyntaxError,
}

/// An error core's JavaScript would have thrown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsError {
    /// The error's class.
    pub kind: ErrorKind,
    /// The message core wrote.
    pub message: String,
}

impl JsError {
    /// A `TypeError`.
    #[must_use]
    pub fn type_error(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::TypeError,
            message: message.into(),
        }
    }

    /// A `SyntaxError`.
    #[must_use]
    pub fn syntax_error(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::SyntaxError,
            message: message.into(),
        }
    }

    /// A `RangeError`.
    #[must_use]
    pub fn range_error(message: impl Into<String>) -> Self {
        Self {
            kind: ErrorKind::RangeError,
            message: message.into(),
        }
    }
}

/// `Math.max(a, b)`: NaN if either is NaN, and +0 over -0.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "exact equality is the case being handled: +0 and -0 compare equal"
)]
pub fn max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Math.min(a, b)`: NaN if either is NaN, and -0 over +0.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "exact equality is the case being handled: +0 and -0 compare equal"
)]
pub fn min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `Math.round(x)`: the nearest integer, halves towards +∞, and -0 kept for
/// inputs in [-0.5, -0]. Rust's `f64::round` rounds halves away from zero, which
/// differs for negative halves.
#[must_use]
#[allow(
    clippy::float_cmp,
    reason = "an integer test: trunc(x) is exact, so equality is exact"
)]
pub fn round(x: f64) -> f64 {
    if !x.is_finite() || crate::math::trunc(x) == x {
        return x;
    }
    let floor = crate::math::floor(x);
    // Exact: the fractional part of a double is itself representable.
    let rounded = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    if rounded == 0.0 && x.is_sign_negative() {
        -0.0
    } else {
        rounded
    }
}

/// JavaScript's white space and line terminators, which `trim` and
/// `Number(string)` strip.
#[must_use]
pub fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}' | '\u{A}' | '\u{B}' | '\u{C}' | '\u{D}' | ' ' | '\u{A0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200A}'
                | '\u{2028}'
                | '\u{2029}'
                | '\u{202F}'
                | '\u{205F}'
                | '\u{3000}'
                | '\u{FEFF}'
    )
}

/// `String.prototype.trim`.
#[must_use]
pub fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `Number(value)`.
#[must_use]
pub fn to_number(value: &JsValue) -> f64 {
    match value {
        // A plain object's ToPrimitive is "[object Object]", which is not a number.
        JsValue::Undefined | JsValue::Object(_) => f64::NAN,
        JsValue::Null => 0.0,
        JsValue::Bool(b) => f64::from(u8::from(*b)),
        JsValue::Number(n) => *n,
        JsValue::String(s) => string_to_number(s),
        // ToPrimitive: an array becomes its joined string.
        JsValue::Array(_) => string_to_number(&to_js_string(value)),
    }
}

/// `Number(string)`: white space trimmed, empty is 0, decimal with an optional
/// exponent, `Infinity` with a sign, or `0x`, `0o`, `0b` without one.
#[must_use]
pub fn string_to_number(s: &str) -> f64 {
    let s = trim(s);
    if s.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [
        ("0x", 16),
        ("0X", 16),
        ("0o", 8),
        ("0O", 8),
        ("0b", 2),
        ("0B", 2),
    ] {
        if let Some(digits) = s.strip_prefix(prefix) {
            if digits.is_empty() {
                return f64::NAN;
            }
            let mut value = 0.0f64;
            for c in digits.chars() {
                let Some(d) = c.to_digit(radix) else {
                    return f64::NAN;
                };
                value = value * f64::from(radix) + f64::from(d);
            }
            return value;
        }
    }
    let (sign, body) = match s.as_bytes().first() {
        Some(b'+') => (1.0, s.get(1..).unwrap_or_default()),
        Some(b'-') => (-1.0, s.get(1..).unwrap_or_default()),
        _ => (1.0, s),
    };
    if body == "Infinity" {
        return sign * f64::INFINITY;
    }
    if !is_decimal_literal(body) {
        return f64::NAN;
    }
    body.parse::<f64>().map_or(f64::NAN, |v| sign * v)
}

/// `StrUnsignedDecimalLiteral`: digits, an optional fraction, at least one
/// digit in all, and an optional exponent. Rust's parser accepts more
/// (`inf`, `nan`), so the grammar is checked first.
fn is_decimal_literal(s: &str) -> bool {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut digits = 0usize;
    while bytes.get(i).is_some_and(u8::is_ascii_digit) {
        i = i.saturating_add(1);
        digits = digits.saturating_add(1);
    }
    if bytes.get(i) == Some(&b'.') {
        i = i.saturating_add(1);
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
            digits = digits.saturating_add(1);
        }
    }
    if digits == 0 {
        return false;
    }
    if matches!(bytes.get(i), Some(b'e' | b'E')) {
        i = i.saturating_add(1);
        if matches!(bytes.get(i), Some(b'+' | b'-')) {
            i = i.saturating_add(1);
        }
        let start = i;
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i = i.saturating_add(1);
        }
        if i == start {
            return false;
        }
    }
    i == bytes.len()
}

/// `String(value)`, as a template literal writes it.
#[must_use]
pub fn to_js_string(value: &JsValue) -> String {
    match value {
        JsValue::Undefined => "undefined".to_string(),
        JsValue::Null => "null".to_string(),
        JsValue::Bool(b) => b.to_string(),
        JsValue::Number(n) => number_to_string(*n),
        JsValue::String(s) => s.clone(),
        JsValue::Array(items) => items
            .iter()
            .map(|v| {
                if matches!(v, JsValue::Undefined | JsValue::Null) {
                    String::new()
                } else {
                    to_js_string(v)
                }
            })
            .collect::<Vec<_>>()
            .join(","),
        JsValue::Object(_) => "[object Object]".to_string(),
    }
}

/// `Number.prototype.toString()` (ECMA-262 `Number::toString`, radix 10).
///
/// The digits are the shortest that round-trip, which Rust's `{:e}` also
/// produces; only the layout differs (JavaScript switches to exponent form
/// below 1e-6 and at 1e21 and above).
#[must_use]
pub fn number_to_string(x: f64) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    if x == 0.0 {
        return "0".to_string();
    }
    if x.is_infinite() {
        return if x > 0.0 {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        };
    }
    if x < 0.0 {
        return format!("-{}", number_to_string(-x));
    }
    let exp_form = format!("{x:e}");
    let (mantissa, exponent) = exp_form.split_once('e').unwrap_or((&exp_form, "0"));
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let k = i64::try_from(digits.len()).unwrap_or(i64::MAX);
    // n is the position of the decimal point: value = 0.d1d2… × 10^n.
    let n = exponent.parse::<i64>().unwrap_or(0).saturating_add(1);
    if k <= n && n <= 21 {
        let zeros = usize::try_from(n.saturating_sub(k)).unwrap_or(0);
        format!("{digits}{}", "0".repeat(zeros))
    } else if 0 < n && n <= 21 {
        let point = usize::try_from(n).unwrap_or(0);
        let (whole, fraction) = digits.split_at(point.min(digits.len()));
        format!("{whole}.{fraction}")
    } else if -6 < n && n <= 0 {
        let zeros = usize::try_from(n.saturating_neg()).unwrap_or(0);
        format!("0.{}{digits}", "0".repeat(zeros))
    } else {
        let e = n.saturating_sub(1);
        let sign = if e < 0 { '-' } else { '+' };
        let (first, rest) = digits.split_at(1.min(digits.len()));
        if rest.is_empty() {
            format!("{first}e{sign}{}", e.unsigned_abs())
        } else {
            format!("{first}.{rest}e{sign}{}", e.unsigned_abs())
        }
    }
}

/// `Number.prototype.toFixed(digits)`.
///
/// ECMA-262 chooses the integer n nearest to x × 10^digits and, on an exact
/// tie, the **larger** n. Rust's `{:.N}` breaks exact ties to even, so the two
/// differ on values such as 0.0625 to three places. This reads the exact
/// decimal expansion (a double has at most 1074 fractional digits) and rounds
/// up when the first dropped digit is 5 or more, which is the specification's
/// rule exactly.
#[must_use]
pub fn to_fixed(x: f64, places: usize) -> String {
    if x.is_nan() {
        return "NaN".to_string();
    }
    let exponent_form = 1e21; // lint-tokens: allow(ECMA-262 Number.prototype.toFixed, step 7)
    if x.abs() >= exponent_form {
        return number_to_string(x);
    }
    if x < 0.0 {
        return format!("-{}", to_fixed(-x, places));
    }
    let exact = format!("{x:.1100}");
    let (whole, fraction) = exact.split_once('.').unwrap_or((&exact, ""));
    let kept = fraction.get(..places).unwrap_or(fraction);
    let next = fraction.as_bytes().get(places).copied().unwrap_or(b'0');
    let mut digits: Vec<u8> = whole.bytes().chain(kept.bytes()).collect();
    if next >= b'5' {
        // Add one in the last kept place, carrying.
        let mut i = digits.len();
        loop {
            if i == 0 {
                digits.insert(0, b'1');
                break;
            }
            i = i.saturating_sub(1);
            match digits.get_mut(i) {
                Some(d) if *d == b'9' => *d = b'0',
                Some(d) => {
                    *d = d.saturating_add(1);
                    break;
                }
                None => break,
            }
        }
    }
    let split = digits.len().saturating_sub(places);
    let (int_part, frac_part) = digits.split_at(split);
    let int_part = core::str::from_utf8(int_part).unwrap_or("0");
    let frac_part = core::str::from_utf8(frac_part).unwrap_or("");
    if places == 0 {
        int_part.to_string()
    } else {
        format!("{int_part}.{frac_part}")
    }
}

/// `parseInt(text, 16)`: leading white space, an optional sign, an optional
/// `0x`, then as many hexadecimal digits as there are; NaN if there are none.
#[must_use]
pub fn parse_int_hex(text: &str) -> f64 {
    let s = text.trim_start_matches(is_js_space);
    let (sign, s) = match s.as_bytes().first() {
        Some(b'-') => (-1.0, s.get(1..).unwrap_or_default()),
        Some(b'+') => (1.0, s.get(1..).unwrap_or_default()),
        _ => (1.0, s),
    };
    let s = s
        .strip_prefix("0x")
        .or_else(|| s.strip_prefix("0X"))
        .unwrap_or(s);
    let mut value = 0.0f64;
    let mut any = false;
    for c in s.chars() {
        let Some(d) = c.to_digit(16) else { break };
        value = value * 16.0 + f64::from(d); // lint-tokens: allow(the radix of parseInt(text, 16))
        any = true;
    }
    if any { sign * value } else { f64::NAN }
}

/// `String.prototype.slice(start, end)` over UTF-16 code units, for the ASCII
/// strings core slices (hex colours). Non-ASCII text is sliced by `char`,
/// which is where this stops matching JavaScript.
#[must_use]
pub fn slice(text: &str, start: usize, end: usize) -> String {
    text.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

/// `ToPrimitive(value)` for the values core compares: an array or an object
/// becomes its string.
fn to_primitive(value: &JsValue) -> JsValue {
    match value {
        JsValue::Array(_) | JsValue::Object(_) => JsValue::String(to_js_string(value)),
        other => other.clone(),
    }
}

/// `a <= b` (ECMA-262's abstract relational comparison): two strings compare
/// by code point, anything else as numbers, and a NaN on either side (as
/// `undefined` becomes) is never less, equal or greater. `null` reads as 0.
#[must_use]
pub fn less_or_equal(a: &JsValue, b: &JsValue) -> bool {
    match (to_primitive(a), to_primitive(b)) {
        (JsValue::String(x), JsValue::String(y)) => x <= y,
        (x, y) => {
            let (nx, ny) = (to_number(&x), to_number(&y));
            !nx.is_nan() && !ny.is_nan() && nx <= ny
        }
    }
}

/// `a >= b`, as [`less_or_equal`] with the operands exchanged.
#[must_use]
pub fn greater_or_equal(a: &JsValue, b: &JsValue) -> bool {
    less_or_equal(b, a)
}

/// `parseFloat(text)`: the longest prefix, after leading white space, that is
/// a decimal literal (sign, digits, a point, digits, an exponent) or
/// `Infinity`; NaN if there is none.
#[must_use]
pub fn parse_float(text: &str) -> f64 {
    let s = text.trim_start_matches(is_js_space);
    let bytes = s.as_bytes();
    let mut end = 0usize;
    if matches!(bytes.first(), Some(b'+' | b'-')) {
        end = 1;
    }
    let rest = s.get(end..).unwrap_or_default();
    if rest.starts_with("Infinity") {
        return if s.starts_with('-') {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let digits_from = |from: usize| {
        bytes
            .get(from..)
            .map_or(0, |b| b.iter().take_while(|c| c.is_ascii_digit()).count())
    };
    let int_digits = digits_from(end);
    end = end.saturating_add(int_digits);
    let mut frac_digits = 0;
    if bytes.get(end) == Some(&b'.') {
        frac_digits = digits_from(end.saturating_add(1));
        if int_digits > 0 || frac_digits > 0 {
            end = end.saturating_add(1).saturating_add(frac_digits);
        }
    }
    if int_digits == 0 && frac_digits == 0 {
        return f64::NAN;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let mut at = end.saturating_add(1);
        if matches!(bytes.get(at), Some(b'+' | b'-')) {
            at = at.saturating_add(1);
        }
        let exp_digits = digits_from(at);
        if exp_digits > 0 {
            end = at.saturating_add(exp_digits);
        }
    }
    s.get(..end).map_or(f64::NAN, string_to_number)
}
