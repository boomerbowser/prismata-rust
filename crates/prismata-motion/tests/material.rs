//! The material tracks (U-5): the typed frames equal `presets.materialFrames`
//! for every recipe, in four themes, and the parts keep their own clocks.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::generated::motion::{KeyframeValue, RECIPES, Recipe};
use prismata_core::js::JsValue;
use prismata_core::presets::material_frames;
use prismata_core::resolver::resolve;
use prismata_motion::material::{Shadows, frames, part_clocks};

fn obj(pairs: Vec<(&str, JsValue)>) -> JsValue {
    JsValue::Object(pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect())
}

/// The recipe as `presets.js` reads it: its keyframes' offsets and its tracks.
fn as_js(recipe: &Recipe) -> JsValue {
    let keyframes = recipe
        .keyframes
        .iter()
        .map(|k| {
            let mut pairs = Vec::new();
            if let Some(o) = k.offset {
                pairs.push(("offset", JsValue::Number(o)));
            }
            for (p, v) in k.declarations {
                pairs.push((
                    p,
                    match v {
                        KeyframeValue::Text(t) => JsValue::String((*t).into()),
                        KeyframeValue::Number(n) => JsValue::Number(*n),
                    },
                ));
            }
            obj(pairs)
        })
        .collect();
    let tracks = recipe.tracks.map_or(JsValue::Undefined, |t| {
        let mut pairs = Vec::new();
        if let Some(b) = t.bend {
            pairs.push((
                "bend",
                JsValue::Array(
                    b.iter()
                        .map(|s| {
                            obj(vec![
                                ("state", JsValue::String(s.state.into())),
                                ("amount", JsValue::Number(s.amount)),
                            ])
                        })
                        .collect(),
                ),
            ));
        }
        if let Some(tint) = t.tint {
            pairs.push((
                "tint",
                JsValue::Array(tint.iter().map(|v| JsValue::Number(*v)).collect()),
            ));
        }
        if let Some(d) = t.depth {
            pairs.push((
                "depth",
                JsValue::Array(d.iter().map(|v| JsValue::String((*v).into())).collect()),
            ));
        }
        if let Some(g) = t.groove {
            pairs.push(("groove", JsValue::String(g.into())));
        }
        obj(pairs)
    });
    obj(vec![
        ("tracks", tracks),
        ("keyframes", JsValue::Array(keyframes)),
    ])
}

#[test]
fn typed_frames_equal_presets_material_frames() {
    let themes = [
        ("prism", "light", 125.0),
        ("prism", "dark", 125.0),
        ("graphite", "dark", 60.0),
        ("fog", "light", 150.0),
    ];
    let mut compared = 0;
    for (palette, mode, elevation) in themes {
        let prefs = obj(vec![
            ("palette", JsValue::String(palette.into())),
            ("elevation", JsValue::Number(elevation)),
        ]);
        let tokens = resolve(&prefs, &JsValue::String(mode.into())).unwrap();
        let shadows = Shadows::from_resolved(&tokens);
        let js_shadows = obj(vec![
            ("rest", JsValue::String(shadows.rest.clone())),
            ("convex", JsValue::String(shadows.convex.clone())),
            ("dipped", JsValue::String(shadows.dipped.clone())),
            ("content", JsValue::String(shadows.content.clone())),
            ("panel", JsValue::String(shadows.panel.clone())),
            ("float", JsValue::String(shadows.float.clone())),
        ]);
        for recipe in RECIPES {
            let want = material_frames(&as_js(recipe), &js_shadows).unwrap();
            let got = frames(recipe, &shadows);
            match (got, want) {
                (None, JsValue::Null) => {}
                (Some(got), JsValue::Array(want)) => {
                    assert_eq!(got.len(), want.len(), "{}", recipe.id);
                    for (g, w) in got.iter().zip(&want) {
                        assert_eq!(
                            Some(g.box_shadow.as_str()),
                            w.get("boxShadow").as_str(),
                            "{} {palette} {mode}",
                            recipe.id
                        );
                        assert_eq!(
                            g.offset,
                            match w.get("offset") {
                                JsValue::Number(n) => Some(*n),
                                _ => None,
                            }
                        );
                        assert_eq!(
                            g.tint,
                            match w.get("tint") {
                                JsValue::Number(n) => Some(*n),
                                _ => None,
                            }
                        );
                    }
                    compared += 1;
                }
                (got, want) => panic!("{}: {got:?} against {want:?}", recipe.id),
            }
        }
    }
    assert!(compared > 100, "{compared}");
}

#[test]
fn parts_keep_their_own_clocks() {
    let recipe = RECIPES.iter().find(|r| r.id == "loading-in").unwrap();
    let clocks = part_clocks(recipe, 1.0, false);
    assert_eq!(clocks.len(), recipe.parts.unwrap().len());
    for (c, p) in clocks.iter().zip(recipe.parts.unwrap()) {
        assert_eq!((c.part, c.delay, c.duration), (p.part, p.delay, p.duration));
    }
    let slow = part_clocks(recipe, 0.5, false);
    assert!(
        slow.iter()
            .zip(&clocks)
            .all(|(s, c)| s.duration >= c.duration)
    );
    assert!(
        part_clocks(recipe, 1.0, true)
            .iter()
            .all(|c| c.delay == 0.0 && c.duration == 0.0)
    );
}

#[test]
fn every_part_way_frame_lies_between_its_keyframes() {
    for recipe in RECIPES {
        if let Some(p) = recipe.part_way {
            let [a, b] = p.between;
            assert!(a < b && b < recipe.keyframes.len(), "{}", recipe.id);
            assert!((0.0..=1.0).contains(&p.t), "{}", recipe.id);
        }
    }
}
