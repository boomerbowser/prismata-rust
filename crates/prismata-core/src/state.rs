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

/// The overlays, in core's order (`OVERLAYS`).
pub const OVERLAYS: [&str; 5] = ["glimmer", "reverie", "oasis", "aura", "sky"];

/// `overlayFor(overlay, panel)`: the overlay a dialog arrives over. An unknown
/// choice is Glimmer; a Frost panel never sits on Reverie (R-21), so it takes
/// Glimmer too.
#[must_use]
pub fn overlay_for(overlay: &JsValue, panel: &JsValue) -> &'static str {
    let choice = overlay
        .as_str()
        .and_then(|o| OVERLAYS.iter().find(|v| **v == o).copied())
        .unwrap_or("glimmer");
    if choice == "reverie" && matches!(panel.as_str(), Some("frost" | "acrylic")) {
        return "glimmer";
    }
    choice
}

/// The ten state families (R-28, P-40 A): how a state bends the material.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StateFamily {
    /// `rest`
    Rest,
    /// `convex`
    Convex,
    /// `dipped`
    Dipped,
    /// `held`
    Held,
    /// `quiet`
    Quiet,
    /// `signal`
    Signal,
    /// `focus`
    Focus,
    /// `lift`
    Lift,
    /// `content`
    Content,
    /// `raised`
    Raised,
}

impl StateFamily {
    /// Core's name for it.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Rest => "rest",
            Self::Convex => "convex",
            Self::Dipped => "dipped",
            Self::Held => "held",
            Self::Quiet => "quiet",
            Self::Signal => "signal",
            Self::Focus => "focus",
            Self::Lift => "lift",
            Self::Content => "content",
            Self::Raised => "raised",
        }
    }
}

/// `STATE_FAMILIES`, in core's order.
pub const STATE_FAMILIES: [StateFamily; 10] = [
    StateFamily::Rest,
    StateFamily::Convex,
    StateFamily::Dipped,
    StateFamily::Held,
    StateFamily::Quiet,
    StateFamily::Signal,
    StateFamily::Focus,
    StateFamily::Lift,
    StateFamily::Content,
    StateFamily::Raised,
];

/// `NAME_LISTS`: the family a state name takes by default, in core's order.
const NAME_LISTS: [(StateFamily, &str); 9] = [
    (
        StateFamily::Rest,
        "default plain labelled at-rest idle unchecked unselected off closed collapsed field-idle loaded read toggled-off mounted visible shown persistent interactive",
    ),
    (
        StateFamily::Convex,
        "hover hover-preview hover-row highlighted drag-over drop-target on-target",
    ),
    (
        StateFamily::Dipped,
        "pressed active toggled checked checked-item on selected selected-row current start-selected in-range selection-active captions-on playing pinned editing field-focused open expanded menu-open settings-open selection-toolbar-open indeterminate partial",
    ),
    (
        StateFamily::Held,
        "loading busy submitting saving uploading validating updating applying pending requesting reconnecting resolving buffering searching filtering adding accepting selecting",
    ),
    (
        StateFamily::Quiet,
        "disabled disabled-item read-only unavailable out-of-month expired denied locked muted skipped dismissed removed inactive out-of-stock cancelled ended paused hidden unmounted exited off-target zero empty-selection",
    ),
    (
        StateFamily::Signal,
        "error invalid failed rejected rejecting invalid-target danger success succeeded attention warning info positive negative unauthorised not-found duplicate at-limit required complete applied saved copied shipped low backorder in-stock up down flat neutral unread recommended live dirty today",
    ),
    (StateFamily::Focus, "focus focus-visible focused focusable"),
    (StateFamily::Lift, "dragging"),
    (
        StateFamily::Content,
        "narrow wrapped vertical at-start scrolling at-end scrolled condensed reflowing all-visible overflowing visited external upcoming empty inline extended filled at-min at-max revealed removable touch-keyboard-open sorted filtered image initials icon count dot overflow selection single-slide block with-copy incoming own grouped overlaid dismissible stacked determinate no-results truncated clamped underlined struck-through attributed entered ltr rtl light dark system full reduced forced-colors played server client picture-in-picture full-screen zoomed focus-mode transitioning changing pushing popping opening closing entering leaving exiting listening resizing repositioned triggered",
    ),
];

/// `OVERRIDE_ROWS`: `[state, family, components]` where a component's meaning
/// differs from the name.
const OVERRIDE_ROWS: [(&str, StateFamily, &str); 25] = [
    (
        "dragging",
        StateFamily::Dipped,
        "slider range-slider angle-slider knob color-area color-slider color-wheel image-compare resizable",
    ),
    ("dragging", StateFamily::Content, "drawer"),
    (
        "open",
        StateFamily::Rest,
        "drawer command-palette popconfirm dialog menu context-menu popover hover-card lightbox cart-drawer submenu gallery search-block",
    ),
    ("checked-item", StateFamily::Content, "menu"),
    (
        "expanded",
        StateFamily::Content,
        "app-shell nav-rail truncate review spoiler collapse",
    ),
    ("pending", StateFamily::Content, "animate-on-scroll"),
    ("saved", StateFamily::Dipped, "wishlist-button"),
    ("applied", StateFamily::Content, "filter-panel"),
    (
        "hidden",
        StateFamily::Content,
        "action-bar helper-text loader loading-overlay tour banner tooltip scrim",
    ),
    ("current", StateFamily::Content, "breadcrumbs"),
    ("complete", StateFamily::Raised, "stepper"),
    ("pinned", StateFamily::Rest, "affix"),
    (
        "read-only",
        StateFamily::Content,
        "text-input textarea rating rich-text-surface",
    ),
    (
        "filtering",
        StateFamily::Content,
        "combobox transfer mentions",
    ),
    ("partial", StateFamily::Content, "rating pin-input cascader"),
    (
        "complete",
        StateFamily::Content,
        "pin-input date-range-picker cascader",
    ),
    ("selected", StateFamily::Content, "file-input"),
    ("accepting", StateFamily::Convex, "dropzone"),
    (
        "selection-active",
        StateFamily::Content,
        "rich-text-surface",
    ),
    (
        "selection-toolbar-open",
        StateFamily::Content,
        "rich-text-surface",
    ),
    ("selecting", StateFamily::Dipped, "upload"),
    ("dismissed", StateFamily::Content, "notification banner"),
    (
        "indeterminate",
        StateFamily::Held,
        "progress ring-progress semi-circle-progress",
    ),
    ("active", StateFamily::Rest, "tour"),
    ("unmounted", StateFamily::Content, "portal"),
];

/// `stateFamilyFor(componentId, stateName)`: a component's own ruling first,
/// then the state's name; a name the record does not know changes only
/// content or layout, so it is `content`.
#[must_use]
pub fn state_family_for(component: &str, state: &str) -> StateFamily {
    // `COMPONENT_STATE_OVERRIDES[id][name]`: later rows overwrite earlier ones.
    if let Some((_, family, _)) = OVERRIDE_ROWS
        .iter()
        .rev()
        .find(|(name, _, ids)| *name == state && ids.split(' ').any(|id| id == component))
    {
        return *family;
    }
    // `STATE_NAME_DEFAULTS[name]`: a name in two lists takes the later one.
    NAME_LISTS
        .iter()
        .rev()
        .find(|(_, names)| names.split(' ').any(|n| n == state))
        .map_or(StateFamily::Content, |(family, _)| *family)
}
