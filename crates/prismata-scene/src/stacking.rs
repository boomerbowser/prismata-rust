//! Which material may sit on which: `surfaces.json` `stacking` (core 4.0).
//!
//! Each rule names a pair as `[material, the material it sits on]`. The
//! scene enforces "Resin never contains Resin" structurally
//! ([`SceneError::ResinInResin`](crate::node::SceneError::ResinInResin)); a
//! test holds that rule and this data to the same answer, so a core release
//! that changes either is noticed (`export-needs.md` X-16).

use prismata_core::generated::stacking::SURFACES;
use prismata_core::json::Json;

/// What the stacking rules say of one material on another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Listed under `allowed`.
    Allowed,
    /// Listed under `conditional`, with the condition core names (for
    /// example `frostAsFrame`: only where the Frost is a frame).
    Conditional(&'static str),
    /// Listed under `never`.
    Never,
    /// Not listed at all.
    Unlisted,
}

fn pair_is(pair: &Json, material: &str, on: &str) -> bool {
    match pair.as_array() {
        Some([a, b]) => a.as_str() == Some(material) && b.as_str() == Some(on),
        _ => false,
    }
}

/// The rules' verdict on `material` sitting on `on` (`Haze`, `Frost`, …).
#[must_use]
pub fn verdict(material: &str, on: &str) -> Verdict {
    let Some(stacking) = SURFACES.get("stacking") else {
        return Verdict::Unlisted;
    };
    let listed = |key: &str| {
        stacking
            .get(key)
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .any(|pair| pair_is(pair, material, on))
    };
    if listed("never") {
        return Verdict::Never;
    }
    if listed("allowed") {
        return Verdict::Allowed;
    }
    for rule in stacking
        .get("conditional")
        .and_then(Json::as_array)
        .unwrap_or_default()
    {
        if rule.get("pair").is_some_and(|p| pair_is(p, material, on)) {
            let condition = rule
                .get("where")
                .or_else(|| rule.get("andWhere"))
                .and_then(Json::as_str)
                .unwrap_or("");
            return Verdict::Conditional(condition);
        }
    }
    Verdict::Unlisted
}

/// The material a framed Haze or Stone takes when nothing it may sit on is
/// beneath it: Resin if it is interactive, Frost if it is static
/// (`stacking.framing`).
#[must_use]
pub fn frame_for(interactive: bool) -> Option<&'static str> {
    SURFACES
        .get("stacking")
        .and_then(|s| s.get("framing"))
        .and_then(|f| f.get(if interactive { "interactive" } else { "static" }))
        .and_then(Json::as_str)
}
