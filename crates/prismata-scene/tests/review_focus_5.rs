//! Review focus 5, its first, scene-level form (plan entry U-5): the product
//! changes its palette, atmosphere and overlay while a dialog is arriving,
//! and the application is then suspended mid-motion.
//!
//! Expected: the dialog arrives on the new values without a jump (the scene
//! names the same paint properties, only their values change); every motion
//! is at its target on resume; nothing asks for a frame at rest.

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
use prismata_core::generated::motion::RECIPES;
use prismata_core::js::JsValue;
use prismata_core::preferences::{AtmosphereStyle, Overlay};
use prismata_core::resolver::resolve;
use prismata_motion::Motion;
use prismata_scene::overlay::{OverlayPaint, chosen, paint};
use prismata_scene::surface::Resolution;

fn theme(palette: &str, atmosphere: f64, overlay: &str) -> Vec<(String, JsValue)> {
    let prefs = JsValue::Object(vec![
        ("palette".into(), JsValue::String(palette.into())),
        ("atmosphere".into(), JsValue::Number(atmosphere)),
        ("overlay".into(), JsValue::String(overlay.into())),
    ]);
    resolve(&prefs, &JsValue::String("dark".into())).unwrap()
}

#[test]
fn a_dialog_arriving_through_a_theme_change_and_a_suspension() {
    let arrival = RECIPES.iter().find(|r| r.id == "dialog-in").unwrap();
    let start = 0.0;
    let motion = Motion::for_recipe(arrival, 0.0, 1.0, start).unwrap();
    let mid = arrival.duration.0 / 1000.0 / 2.0;
    assert!(motion.needs_frame(mid), "the dialog is still arriving");

    // The product changes palette, atmosphere and overlay mid-arrival.
    let before = theme("prism", 100.0, "glimmer");
    let after = theme("ember", 40.0, "reverie");
    let resolution = Resolution::new(None, Tier::Baseline, AtmosphereStyle::Aurora);
    let old_paint = paint(chosen(Overlay::Glimmer, "resin"), &resolution);
    let new_paint = paint(chosen(Overlay::Reverie, "resin"), &resolution);
    assert_ne!(old_paint, new_paint);
    // The same properties exist before and after: the scene's structure does
    // not change, only the values it reads, so nothing jumps.
    let keys = |t: &[(String, JsValue)]| t.iter().map(|(k, _)| k.clone()).collect::<Vec<_>>();
    assert_eq!(keys(&before), keys(&after));
    for p in [old_paint, new_paint] {
        let OverlayPaint::Token(name) = p else {
            panic!("a token")
        };
        assert!(after.iter().any(|(k, _)| *k == name), "{name}");
    }
    assert_eq!(motion.target(), 1.0);

    // Suspended mid-motion, resumed a minute later: at its target, at rest,
    // asking for no frame.
    let resumed = mid + 60.0;
    assert_eq!(motion.position(resumed), motion.target());
    assert!(motion.at_rest(resumed));
    assert!(!motion.needs_frame(resumed));
}
