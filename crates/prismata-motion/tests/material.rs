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

use prismata_core::generated::motion::{KeyframeValue, NATIVE, RECIPES, Recipe};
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
        .collect::<Vec<_>>();
    // Core gives a native recipe as numeric frames only; the function reads their offsets.
    let keyframes = if keyframes.is_empty() {
        recipe
            .frames
            .iter()
            .map(|f| {
                obj(vec![(
                    "offset",
                    f.offset.map_or(JsValue::Undefined, JsValue::Number),
                )])
            })
            .collect()
    } else {
        keyframes
    };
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
                JsValue::Array(
                    d.iter()
                        .map(|v| {
                            if v.is_empty() {
                                JsValue::Null
                            } else {
                                JsValue::String((*v).into())
                            }
                        })
                        .collect(),
                ),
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
        let (panel, dipped) = (shadows.panel.as_str(), shadows.dipped.as_str());
        let given = [
            (None, None),
            (Some(panel), None),
            (Some("none"), None),
            (Some(panel), Some(dipped)),
            (None, Some("none")),
        ];
        let css = |v: Option<&str>| v.map_or(JsValue::Undefined, |v| JsValue::String(v.into()));
        for (recipe, (own, from)) in RECIPES
            .iter()
            .chain(&NATIVE)
            .flat_map(|r| given.map(|g| (r, g)))
        {
            let want = material_frames(&as_js(recipe), &js_shadows, &css(own), &css(from)).unwrap();
            let got = frames(recipe, &shadows, own, from);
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
fn a_toast_comes_to_rest_on_its_own_shading() {
    let tokens = resolve(&obj(vec![]), &JsValue::String("light".into())).unwrap();
    let shadows = Shadows::from_resolved(&tokens);
    let own = shadows.convex.as_str();
    let recipe = RECIPES.iter().find(|r| r.id == "toast-in").unwrap();
    let with = frames(recipe, &shadows, Some(own), None).unwrap();
    // Geometry is shared by every frame, so the last one is compared by its paint.
    let paint = |css: &str| -> Vec<_> {
        prismata_core::presets::parse_shadow(&JsValue::String(css.into()))
            .into_iter()
            .map(|l| l.rgba)
            .filter(|c| c[3] != Some(0.0))
            .collect()
    };
    assert_eq!(paint(&with.last().unwrap().box_shadow), paint(own));
    assert_ne!(paint(&with[0].box_shadow), paint(own));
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

/// Recipes core ships whose edge stays still while they move (core 5.0.1). Each is a gap in core, not a
/// licence: Meridian ruled on 22 December 2026 that every animation keeps the material bending. A recipe
/// leaves this list when core gives it a bend or a depth, and none may join it.
const STILL: &[&str] = &[
    "selection-travel",
    "switch-on",
    "switch-off",
    "check",
    "slider-step",
    "icon-turn",
    "field-focus",
    "field-invalid",
    "field-valid",
    "hint-in",
    "page-out",
    "view-push-out",
    "frost-unfold",
    "plastic-settle",
    "check-off",
];

/// By its tracks, or by a `shape` part, which is how the loading recipes settle into the held dip.
fn moves_the_material(recipe: &Recipe) -> bool {
    let shaped = recipe
        .parts
        .is_some_and(|p| p.iter().any(|p| p.part == "shape"));
    shaped
        || recipe.tracks.is_some_and(|t| {
            t.bend.is_some_and(|b| b.iter().any(|b| b.amount > 0.0))
                || t.depth.is_some_and(|d| d.windows(2).any(|w| w[0] != w[1]))
        })
}

#[test]
fn no_new_recipe_moves_with_a_still_edge() {
    let still: Vec<&str> = RECIPES
        .iter()
        .filter(|r| r.continuous.is_none() && !moves_the_material(r))
        .map(|r| r.id)
        .collect();
    assert_eq!(
        still, STILL,
        "the neumorphic edge must move with the material"
    );
}

#[test]
fn a_button_opens_room_for_its_ring_and_closes_it() {
    let slot = |id: &str| -> Vec<&str> {
        let recipe = RECIPES.iter().find(|r| r.id == id).unwrap();
        assert!(
            recipe.parts.unwrap().iter().any(|p| p.part == "width"),
            "{id}"
        );
        recipe
            .keyframes
            .iter()
            .flat_map(|k| k.declarations)
            .filter(|(name, _)| *name == "--pr-loading-slot")
            .filter_map(|(_, v)| match v {
                KeyframeValue::Text(t) => Some(*t),
                KeyframeValue::Number(_) => None,
            })
            .collect()
    };
    assert_eq!(slot("loading-in"), ["0px", "32px"]);
    assert_eq!(slot("loading-out"), ["32px", "0px"]);
}

#[test]
fn an_interrupted_movement_starts_from_the_shading_it_had_reached() {
    let tokens = resolve(
        &obj(vec![("palette", JsValue::String("prism".into()))]),
        &JsValue::String("light".into()),
    )
    .unwrap();
    let shadows = Shadows::from_resolved(&tokens);
    let press = RECIPES.iter().find(|r| r.id == "press").unwrap();
    let own = Some(shadows.rest.as_str());
    let fresh = frames(press, &shadows, own, None).unwrap();
    let again = frames(press, &shadows, own, Some(&shadows.dipped)).unwrap();
    assert_ne!(fresh[0].box_shadow, again[0].box_shadow);
    assert_eq!(fresh[1..], again[1..], "only the start moves");
}

#[test]
fn every_native_recipe_moves_its_material_and_plays_on_its_spring() {
    for recipe in NATIVE {
        assert!(moves_the_material(recipe), "{}", recipe.id);
        let motion = prismata_motion::Motion::for_recipe(recipe, 0.0, 1.0, 0.0).unwrap();
        assert!(
            motion.at_rest(recipe.duration.0 / 1000.0 + 0.002),
            "{}",
            recipe.id
        );
        assert!(recipe.part_way_frame.is_some(), "{}", recipe.id);
    }
}
