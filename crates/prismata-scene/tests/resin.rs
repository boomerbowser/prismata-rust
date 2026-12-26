//! "Resin never contains Resin" (CONTRACT §2, design 02 §3), refused when a
//! scene is built (F-05's second "done when"). The rule is about strata: no
//! Resin plane may open inside the stratum another Resin plane opened. A
//! Resin control drawn nested inside one is allowed, as the stylesheet allows
//! it with its backdrop filter dropped.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::fidelity::Tier;
use prismata_core::preferences::AtmosphereStyle;
use prismata_core::surfaces::{Fallback, recipes};
use prismata_scene::Scene;
use prismata_scene::debug::{ParseError, ParseErrorKind};
use prismata_scene::geometry::{Affine, Rect, RoundedRect};
use prismata_scene::node::{Group, Node, SceneError, Surface};
use prismata_scene::surface::{Form, RecipeRef, Resolution};

fn shape() -> RoundedRect {
    RoundedRect::uniform(Rect::new(0.0, 0.0, 200.0, 48.0), 999.0)
}

fn recipe(id: &str) -> RecipeRef {
    RecipeRef::new(id).unwrap()
}

fn button() -> RecipeRef {
    recipe("control").also("button").unwrap()
}

fn surface(r: RecipeRef, form: Form, children: Vec<Node>) -> Result<Surface, SceneError> {
    Surface::new(r, form, Resolution::default(), shape(), children)
}

fn node(r: RecipeRef, form: Form, children: Vec<Node>) -> Node {
    surface(r, form, children).unwrap().into()
}

/// Every resolution a surface can be built under.
fn resolutions() -> Vec<Resolution> {
    let mut all = Vec::new();
    for fallback in [None].into_iter().chain(Fallback::ALL.map(Some)) {
        for fidelity in [Tier::Baseline, Tier::Lite, Tier::Full] {
            all.push(Resolution::new(
                fallback,
                fidelity,
                AtmosphereStyle::Horizon,
            ));
        }
    }
    all
}

fn refused(outer: &str, inner: &str) -> Result<Surface, SceneError> {
    let outer = RecipeRef::new(outer).unwrap();
    let inner = RecipeRef::new(inner).unwrap();
    Err(SceneError::ResinInResin {
        outer: outer.id(),
        inner: inner.id(),
    })
}

#[test]
fn a_resin_plane_opening_inside_a_resin_plane_is_refused() {
    let inner = node(recipe("resin"), Form::Opening, vec![]);
    assert_eq!(
        surface(recipe("dock"), Form::Opening, vec![inner]),
        refused("dock", "resin")
    );
}

#[test]
fn a_button_coat_that_samples_inside_a_dock_is_refused_and_nested_it_is_not() {
    let sampling = node(button(), Form::Opening, vec![]);
    assert_eq!(
        surface(recipe("dock"), Form::Opening, vec![sampling]),
        refused("dock", "control")
    );
    let nested = node(button(), Form::Nested, vec![]);
    assert!(surface(recipe("dock"), Form::Opening, vec![nested]).is_ok());
}

#[test]
fn neither_a_haze_well_nor_a_group_nor_a_nested_surface_hides_the_inner_plane() {
    let inner = || node(recipe("resin"), Form::Opening, vec![]);
    let through_haze = node(recipe("haze"), Form::Nested, vec![inner()]);
    let through_group = Node::from(Group::new(Affine::IDENTITY, None, 1.0, vec![inner()]));
    let through_nested_resin = node(recipe("resin-panel"), Form::Nested, vec![inner()]);
    for wrapper in [through_haze, through_group, through_nested_resin] {
        assert_eq!(
            surface(recipe("resin"), Form::Opening, vec![wrapper]),
            refused("resin", "resin")
        );
    }
}

#[test]
fn an_overlay_that_opens_its_own_stratum_may_hold_a_resin_plane() {
    // A menu (Frost) opened from a toolbar opens the stratum above it
    // (design 02 §3), and a Resin control on the menu is in that stratum.
    let control = node(button(), Form::Opening, vec![]);
    let menu = node(recipe("frost"), Form::Opening, vec![control]);
    assert!(surface(recipe("resin"), Form::Opening, vec![menu]).is_ok());
    // But not a Resin plane directly on another Resin plane's stratum
    // beside that overlay.
    let control = node(button(), Form::Opening, vec![]);
    let menu = node(recipe("frost"), Form::Opening, vec![control]);
    let stray = node(recipe("compact"), Form::Opening, vec![]);
    assert_eq!(
        surface(recipe("resin"), Form::Opening, vec![menu, stray]),
        refused("resin", "compact")
    );
}

#[test]
fn the_verdict_never_depends_on_the_branch_in_force() {
    for resolution in resolutions() {
        let inner = Surface::new(recipe("resin"), Form::Opening, resolution, shape(), vec![])
            .unwrap()
            .into();
        let verdict = Surface::new(
            recipe("dock"),
            Form::Opening,
            resolution,
            shape(),
            vec![inner],
        );
        assert_eq!(verdict, refused("dock", "resin"), "{resolution:?}");

        let nested = Surface::new(button(), Form::Nested, resolution, shape(), vec![])
            .unwrap()
            .into();
        let verdict = Surface::new(
            recipe("dock"),
            Form::Opening,
            resolution,
            shape(),
            vec![nested],
        );
        assert!(verdict.is_ok(), "{resolution:?}");
    }
}

#[test]
fn a_surface_that_samples_nothing_cannot_open_a_stratum() {
    for id in ["haze", "stone", "plastic", "control", "none"] {
        assert_eq!(
            surface(recipe(id), Form::Opening, vec![]),
            Err(SceneError::NothingToSample {
                id: recipe(id).id()
            }),
            "{id}"
        );
        assert!(surface(recipe(id), Form::Nested, vec![]).is_ok(), "{id}");
    }
}

#[test]
fn text_cannot_make_what_code_cannot() {
    let text = "prismata-scene 1\n\
                viewport 400 300\n\
                surface \"dock\" opening fallback none fidelity baseline atmosphere aurora shape 0 0 400 64 999 999 999 999\n\
                \x20 surface \"compact\" opening fallback opaque fidelity lite atmosphere aurora shape 8 8 40 40 999 999 999 999\n";
    assert_eq!(
        Scene::parse(text),
        Err(ParseError {
            line: 3,
            kind: ParseErrorKind::Scene(SceneError::ResinInResin {
                outer: "dock",
                inner: "compact"
            })
        })
    );
    let nested = text.replacen("compact\" opening", "compact\" nested", 1);
    assert!(Scene::parse(&nested).is_ok());
}

/// The Resin planes, derived from core's data: records made of Resin whose
/// recipe samples a backdrop. Core's stylesheet drops a control's backdrop
/// filter inside `.pr-resin`, `.pr-glass`, `.pr-resin-haze`, a dock and a
/// group; `field` and `table` also sample Resin but are not on that
/// list (recorded in `export-needs.md`, X-16). This pins the derived set, so
/// a core release that changes it is noticed. Core 4.0.0 added `dialog`: its
/// record became Resin that samples its backdrop. Core 5.9 took `status` out:
/// a status badge is framed in Frost.
#[test]
fn the_resin_planes_are_those_core_s_data_describes() {
    let planes: Vec<&str> = recipes()
        .map(|r| RecipeRef::new(r.id()).unwrap())
        .filter(RecipeRef::is_resin_plane)
        .map(|r| r.id())
        .collect();
    assert_eq!(
        planes,
        [
            "resin",
            "resin-panel",
            "field",
            "compact",
            "dialog",
            "table",
            "dock",
            "group"
        ]
    );
}

/// The scene's structural rule and core's stacking data agree: Resin may not
/// sit on Resin, and Haze and Stone never sit on Plastic (U-5, X-16).
#[test]
fn the_resin_rule_agrees_with_core_s_stacking_rules() {
    use prismata_scene::stacking::{Verdict, frame_for, verdict};
    assert!(
        matches!(
            verdict("Resin", "Resin"),
            Verdict::Never | Verdict::Unlisted
        ),
        "core's stacking rules allow Resin on Resin, which the scene refuses"
    );
    assert_eq!(verdict("Resin", "Plastic"), Verdict::Allowed);
    assert_eq!(verdict("Haze", "Plastic"), Verdict::Never);
    assert_eq!(verdict("Stone", "Plastic"), Verdict::Never);
    assert_eq!(
        verdict("Stone", "Frost"),
        Verdict::Conditional("frostAsFrame")
    );
    assert_eq!(frame_for(true), Some("Resin"));
    assert_eq!(frame_for(false), Some("Frost"));
}
