//! The overlays (U-5): the choice, and the paint under each resolution.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::fidelity::Tier;
use prismata_core::preferences::{AtmosphereStyle, Overlay};
use prismata_core::surfaces::Fallback;
use prismata_scene::overlay::{OverlayPaint, chosen, paint};
use prismata_scene::surface::Resolution;

fn token(name: &str) -> OverlayPaint {
    OverlayPaint::Token(name.into())
}

#[test]
fn a_frost_panel_never_sits_on_reverie() {
    assert_eq!(chosen(Overlay::Reverie, "frost"), Overlay::Glimmer);
    assert_eq!(chosen(Overlay::Reverie, "resin"), Overlay::Reverie);
    assert_eq!(chosen(Overlay::Sky, "frost"), Overlay::Sky);
}

#[test]
fn each_resolution_takes_the_paint_core_describes() {
    let at = |fallback, tier| Resolution::new(fallback, tier, AtmosphereStyle::Aurora);
    let base = at(None, Tier::Baseline);
    for o in Overlay::ALL {
        assert_eq!(
            paint(o, &base),
            token(&format!("--pr-overlay-{}", o.as_str()))
        );
        for f in [Fallback::Opaque, Fallback::ReducedTransparency] {
            assert_eq!(
                paint(o, &at(Some(f), Tier::Baseline)),
                token(&format!("--pr-overlay-{}-accessible", o.as_str()))
            );
        }
        assert_eq!(
            paint(o, &at(Some(Fallback::ForcedColors), Tier::Baseline)),
            OverlayPaint::ForcedColors
        );
    }
    for tier_or_fallback in [
        at(None, Tier::Lite),
        at(Some(Fallback::NoBackdropFilter), Tier::Baseline),
    ] {
        assert_eq!(
            paint(Overlay::Glimmer, &tier_or_fallback),
            token("--pr-overlay-glimmer-accessible")
        );
        assert_eq!(
            paint(Overlay::Reverie, &tier_or_fallback),
            token("--pr-overlay-reverie-accessible")
        );
        assert_eq!(
            paint(Overlay::Oasis, &tier_or_fallback),
            token("--pr-overlay-oasis")
        );
        assert_eq!(
            paint(Overlay::Sky, &tier_or_fallback),
            token("--pr-overlay-sky")
        );
    }
}

/// Every overlay paint the scene names is one `resolve()` writes.
#[test]
fn every_overlay_paint_is_a_resolved_token() {
    use prismata_core::js::JsValue;
    let tokens =
        prismata_core::resolver::resolve(&JsValue::Undefined, &JsValue::String("light".into()))
            .unwrap();
    for o in Overlay::ALL {
        for suffix in ["", "-accessible"] {
            let name = format!("--pr-overlay-{}{suffix}", o.as_str());
            assert!(tokens.iter().any(|(k, _)| *k == name), "{name}");
        }
    }
}
