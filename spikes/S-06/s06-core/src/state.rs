//! Port of `core/assets/core/state.js`.

use crate::js::{self, JsValue};
use crate::ported::PERCENT;

/// Which mark a control shows. `state.js` `INDICATOR_ORDER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Indicator {
    /// Busy outranks everything.
    Busy,
    /// The current page or step.
    Current,
    /// Pressed, selected or checked.
    Selection,
}

impl Indicator {
    /// The name core uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Indicator::Busy => "busy",
            Indicator::Current => "current",
            Indicator::Selection => "selection",
        }
    }
}

/// A field's presented state. `state.js` `resolveFieldState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldState {
    /// Invalid, even while focused.
    Invalid,
    /// Required.
    Required,
    /// Focused.
    Focused,
    /// None of the above.
    Idle,
}

impl FieldState {
    /// The name core uses.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            FieldState::Invalid => "invalid",
            FieldState::Required => "required",
            FieldState::Focused => "focused",
            FieldState::Idle => "idle",
        }
    }
}

static EMPTY: JsValue = JsValue::Undefined;

fn or_empty(value: &JsValue) -> &JsValue {
    if value.truthy() { value } else { &EMPTY }
}

/// `resolveIndicator(flags)`. Note `current`: anything but `undefined`, `null`,
/// `false` and the string `"false"` counts, so `0` and `""` are current.
#[must_use]
pub fn resolve_indicator(flags: &JsValue) -> Option<Indicator> {
    let f = or_empty(flags);
    if f.get("busy").is_true() {
        return Some(Indicator::Busy);
    }
    let current = f.get("current");
    let not_current = matches!(
        current,
        JsValue::Undefined | JsValue::Null | JsValue::Bool(false)
    ) || current.as_str() == Some("false");
    if !not_current {
        return Some(Indicator::Current);
    }
    if f.get("pressed").is_true() || f.get("selected").is_true() || f.get("checked").is_true() {
        return Some(Indicator::Selection);
    }
    None
}

/// `resolveFieldState(flags)`.
#[must_use]
pub fn resolve_field_state(flags: &JsValue) -> FieldState {
    let f = or_empty(flags);
    if f.get("invalid").is_true() {
        FieldState::Invalid
    } else if f.get("required").is_true() {
        FieldState::Required
    } else if f.get("focused").is_true() {
        FieldState::Focused
    } else {
        FieldState::Idle
    }
}

/// `rangeProgress(range)`: the fill, 0 to 100.
#[must_use]
pub fn range_progress(range: &JsValue) -> f64 {
    let r = or_empty(range);
    let min = js::to_number(r.get("min"));
    let max = js::to_number(r.get("max"));
    let value = js::to_number(r.get("value"));
    if !min.is_finite() || !max.is_finite() || !value.is_finite() || max <= min {
        return 0.0;
    }
    let ratio = ((value - min) / (max - min)) * PERCENT;
    js::max(0.0, js::min(PERCENT, ratio))
}
