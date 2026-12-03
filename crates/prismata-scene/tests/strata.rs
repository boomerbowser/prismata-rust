//! The strata a scene composites in (design 02 §3), and its hit test.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::fidelity::Tier;
use prismata_core::preferences::AtmosphereStyle;
use prismata_core::surfaces::Fallback;
use prismata_scene::Scene;
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{Group, HitId, HitRegion, Node, Outline, Shape, Surface};
use prismata_scene::paint::{Color, Paint};
use prismata_scene::scene::Stratum;
use prismata_scene::surface::{Form, RecipeRef, Resolution};

fn ground() -> Node {
    Shape::new(
        Outline::Rect(RoundedRect::uniform(
            Rect::new(0.0, 0.0, 1000.0, 800.0),
            0.0,
        )),
        Some(Paint::Solid(Color::new(0.9, 0.9, 0.9, 1.0))),
        None,
    )
    .into()
}

fn label(x: f32, y: f32) -> Node {
    Shape::new(
        Outline::Rect(RoundedRect::uniform(Rect::new(x, y, 40.0, 10.0), 0.0)),
        Some(Paint::Solid(Color::new(0.0, 0.0, 0.0, 1.0))),
        None,
    )
    .into()
}

fn surface(
    id: &str,
    part: Option<&str>,
    at: Rect,
    resolution: Resolution,
    children: Vec<Node>,
) -> Node {
    let mut recipe = RecipeRef::new(id).unwrap();
    if let Some(part) = part {
        recipe = recipe.also(part).unwrap();
    }
    Surface::new(
        recipe,
        Form::Opening,
        resolution,
        RoundedRect::uniform(at, 12.0),
        children,
    )
    .unwrap()
    .into()
}

fn panel(x: f32, children: Vec<Node>) -> Node {
    surface(
        "frost",
        None,
        Rect::new(x, 0.0, 300.0, 600.0),
        Resolution::default(),
        children,
    )
}

fn button(x: f32, y: f32) -> Node {
    surface(
        "control",
        Some("button"),
        Rect::new(x, y, 120.0, 44.0),
        Resolution::default(),
        vec![label(x + 10.0, y + 17.0)],
    )
}

/// Each stratum's items, written as the kind of node and whether it samples.
fn shape_of(strata: &[Stratum<'_>]) -> Vec<Vec<String>> {
    strata
        .iter()
        .map(|s| {
            s.items
                .iter()
                .map(|i| {
                    let kind = match i.node {
                        Node::Surface(s) => s.recipe().id(),
                        _ => "content",
                    };
                    format!("{kind}{}", if i.samples { "*" } else { "" })
                })
                .collect()
        })
        .collect()
}

#[test]
fn plastic_then_frost_then_resin_is_three_strata() {
    let scene = Scene::new(
        1000.0,
        800.0,
        vec![
            ground(),
            panel(
                20.0,
                vec![label(40.0, 40.0), button(40.0, 100.0), label(40.0, 300.0)],
            ),
        ],
    );
    assert_eq!(
        shape_of(&scene.strata(0.0)),
        [
            vec!["content"],
            vec!["frost*", "content"],
            // The label after the button is painted above it, so it is in
            // the button's stratum.
            vec!["control*", "content", "content"],
        ]
    );
}

#[test]
fn panels_side_by_side_share_a_stratum_until_their_reach_meets() {
    // 20..320 and 330..630: ten pixels apart.
    let scene = Scene::new(
        1000.0,
        800.0,
        vec![ground(), panel(20.0, vec![]), panel(330.0, vec![])],
    );
    assert_eq!(
        shape_of(&scene.strata(4.0)),
        [vec!["content"], vec!["frost*", "frost*"]]
    );
    // Grown by 6 each, the two come within reach and the second must see the first.
    assert_eq!(
        shape_of(&scene.strata(6.0)),
        [vec!["content"], vec!["frost*"], vec!["frost*"]]
    );
}

#[test]
fn a_surface_that_samples_nothing_under_its_branch_opens_nothing() {
    for fallback in Fallback::ALL {
        let opaque = Resolution::new(Some(fallback), Tier::Baseline, AtmosphereStyle::Aurora);
        let scene = Scene::new(
            1000.0,
            800.0,
            vec![
                ground(),
                surface(
                    "frost",
                    None,
                    Rect::new(0.0, 0.0, 100.0, 100.0),
                    opaque,
                    vec![],
                ),
            ],
        );
        assert_eq!(
            shape_of(&scene.strata(0.0)),
            [vec!["content", "frost"]],
            "{fallback:?}"
        );
    }
}

#[test]
fn a_sampling_surface_never_sits_in_the_ground_stratum() {
    let scene = Scene::new(1000.0, 800.0, vec![panel(0.0, vec![])]);
    assert_eq!(shape_of(&scene.strata(0.0)), [vec![], vec!["frost*"]]);
}

#[test]
fn transforms_and_clips_decide_what_overlaps() {
    // A label moved far right, then a panel on the left: they do not meet.
    let moved = Group::new(
        Affine::translate(900.0, 0.0),
        None,
        1.0,
        vec![label(0.0, 0.0)],
    );
    // A label clipped away entirely paints nothing.
    let clipped = Group::new(
        Affine::IDENTITY,
        Some(RoundedRect::uniform(
            Rect::new(600.0, 600.0, 10.0, 10.0),
            0.0,
        )),
        1.0,
        vec![label(0.0, 0.0)],
    );
    let scene = Scene::new(
        1000.0,
        800.0,
        vec![
            panel(0.0, vec![]),
            moved.into(),
            clipped.into(),
            panel(100.0, vec![]),
        ],
    );
    assert_eq!(
        shape_of(&scene.strata(0.0)),
        [vec![], vec!["frost*", "content", "content"], vec!["frost*"]],
        "the second panel overlaps the first, not the labels"
    );
}

#[test]
fn the_topmost_hit_region_answers_within_its_shape_and_clips() {
    let pill = RoundedRect::uniform(Rect::new(0.0, 0.0, 120.0, 40.0), 999.0);
    let scene = Scene::new(
        1000.0,
        800.0,
        vec![
            HitRegion::new(
                HitId(1),
                RoundedRect::uniform(Rect::new(0.0, 0.0, 1000.0, 800.0), 0.0),
            )
            .into(),
            Group::new(
                Affine::translate(100.0, 100.0),
                Some(RoundedRect::uniform(Rect::new(0.0, 0.0, 60.0, 40.0), 0.0)),
                1.0,
                vec![HitRegion::new(HitId(2), pill).into()],
            )
            .into(),
        ],
    );
    assert_eq!(scene.hit_test(Point::new(130.0, 120.0)), Some(HitId(2)));
    // Outside the clip, the region beneath answers.
    assert_eq!(scene.hit_test(Point::new(190.0, 120.0)), Some(HitId(1)));
    // In the pill's cut-away corner, too.
    assert_eq!(scene.hit_test(Point::new(101.0, 101.0)), Some(HitId(1)));
    assert_eq!(scene.hit_test(Point::new(1001.0, 10.0)), None);
    // A flattened transform never answers.
    let flat = Scene::new(
        10.0,
        10.0,
        vec![
            Group::new(
                Affine::scale(0.0, 1.0),
                None,
                1.0,
                vec![HitRegion::new(HitId(3), pill).into()],
            )
            .into(),
        ],
    );
    assert_eq!(flat.hit_test(Point::new(0.0, 5.0)), None);
}

#[test]
fn nested_groups_compose_outer_first_for_items_and_hits() {
    let square = RoundedRect::uniform(Rect::new(10.0, 10.0, 5.0, 5.0), 0.0);
    let outer_clip = RoundedRect::uniform(Rect::new(0.0, 0.0, 500.0, 500.0), 0.0);
    let inner_clip = RoundedRect::uniform(Rect::new(0.0, 0.0, 50.0, 50.0), 0.0);
    let inner = Group::new(
        Affine::scale(2.0, 2.0),
        Some(inner_clip),
        0.5,
        vec![
            Shape::new(
                Outline::Rect(square),
                Some(Paint::Solid(Color::new(0.0, 0.0, 0.0, 1.0))),
                None,
            )
            .into(),
            HitRegion::new(HitId(9), square).into(),
        ],
    );
    let outer = Group::new(
        Affine::translate(100.0, 50.0),
        Some(outer_clip),
        0.5,
        vec![inner.into()],
    );
    let scene = Scene::new(1000.0, 800.0, vec![outer.into()]);

    let items = scene.items();
    assert_eq!(
        items.len(),
        1,
        "groups and hit regions are not painted items"
    );
    let item = &items[0];
    let composed = Affine::translate(100.0, 50.0).then_after(Affine::scale(2.0, 2.0));
    assert_eq!(item.transform, composed);
    assert_eq!(
        item.transform.apply(Point::new(10.0, 10.0)),
        Point::new(120.0, 70.0)
    );
    assert_eq!(item.opacity, 0.25);
    assert_eq!(item.clips.len(), 2);
    assert_eq!(
        (item.clips[0].shape, item.clips[0].transform),
        (outer_clip, Affine::translate(100.0, 50.0))
    );
    assert_eq!(
        (item.clips[1].shape, item.clips[1].transform),
        (inner_clip, composed)
    );

    // The square covers 120..130 × 70..80 on screen.
    assert_eq!(scene.hit_test(Point::new(125.0, 75.0)), Some(HitId(9)));
    assert_eq!(scene.hit_test(Point::new(112.0, 62.0)), None);
    assert_eq!(scene.hit_test(Point::new(131.0, 75.0)), None);
}
