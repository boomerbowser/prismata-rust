//! The component model and the states as code (plan entry U-6).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::generated::motion::RECIPES;
use prismata_core::generated::motion::Transform;
use prismata_core::model::{
    Availability, Below, GrowthAxis, GrowthSide, KeyboardPattern, Part, SizingKind, component,
    components, composite_rule, geometry, pattern, recorded_families, resolved, state_recipe,
};
use prismata_core::presets::Preset;
use prismata_core::state::{StateFamily, state_family_for};
use prismata_core::surfaces;

fn walk(part: Part, visit: &mut dyn FnMut(Part)) {
    visit(part);
    for inner in part.parts() {
        walk(inner, visit);
    }
}

#[test]
fn every_state_of_every_entry_resolves_to_one_family() {
    let mut entries = 0;
    let mut states = 0;
    for c in components() {
        entries += 1;
        assert!(c.role().is_some(), "{}: role", c.id());
        assert!(c.direction().is_some(), "{}: layout", c.id());
        let recorded: Vec<_> = recorded_families(c.id()).collect();
        assert_eq!(recorded.len(), c.states().count(), "{}", c.id());
        for s in c.states() {
            states += 1;
            let family = s
                .family()
                .unwrap_or_else(|| panic!("{} {}", c.id(), s.name()));
            // The model, states.json and state.js give the same family.
            assert!(
                recorded.contains(&(s.name(), Some(family))),
                "{} {}: states.json",
                c.id(),
                s.name()
            );
            assert_eq!(
                state_family_for(c.id(), s.name()),
                family,
                "{} {}: state.js",
                c.id(),
                s.name()
            );
        }
    }
    assert_eq!((entries, states), (284, 1012));
}

#[test]
fn ids_are_unique_and_every_reference_exists() {
    let ids: Vec<_> = components().map(|c| c.id()).collect();
    for (i, id) in ids.iter().enumerate() {
        assert!(!ids.iter().skip(i + 1).any(|o| o == id), "{id} twice");
    }
    for c in components() {
        for m in c.motion() {
            // A motion id is a recipe, or a material preset of `presets.js`
            // (the dialog's `overlay`, `overlay-out` and `dismiss`; X-9).
            assert!(
                RECIPES.iter().any(|r| r.id == m) || Preset::parse(m).is_some(),
                "{}: motion {m}",
                c.id()
            );
        }
        for u in c.uses() {
            assert!(component(u).is_some(), "{}: uses {u}", c.id());
        }
        for system in ["windows", "linux", "macos", "ios", "android", "tv", "web"] {
            // Ruled for the web in core 5.5; everything else is everywhere.
            let ruled_out = system == "web" && ["terminal", "border-beam"].contains(&c.id());
            assert_eq!(
                c.availability(system),
                Some(if ruled_out {
                    Availability::NotApplicable
                } else {
                    Availability::Prismata
                }),
                "{}",
                c.id()
            );
        }
        for part in c.parts() {
            walk(part, &mut |p| {
                assert!(!p.name().is_empty(), "{}", c.id());
                if let Some(s) = p.surface() {
                    assert!(surfaces::recipe(s).is_some(), "{}: surface {s}", c.id());
                }
                if let Some(o) = p.component() {
                    assert!(component(o).is_some(), "{}: component {o}", c.id());
                }
                assert!(
                    p.kind().is_some() || p.pattern().is_some(),
                    "{}: {} has neither a kind nor a pattern",
                    c.id(),
                    p.name()
                );
            });
        }
    }
}

#[test]
fn the_button_reads_as_core_describes_it() {
    let button = component("button").unwrap();
    assert_eq!(
        button.state("pressed").unwrap().family(),
        Some(StateFamily::Dipped)
    );
    let instance = button.parts().next().unwrap();
    assert!(instance.draws("Label", "default"));
    assert!(!instance.draws("Icon", "default"));
    let shared = pattern("button").unwrap();
    assert_eq!(shared.default_variant(), Some("neutral"));
    assert_eq!(
        shared.variants().collect::<Vec<_>>(),
        ["neutral", "primary", "secondary", "quiet", "danger"]
    );
    assert!(shared.hides("quiet", "Pad") && !shared.hides("primary", "Pad"));
}

#[test]
fn the_recipes_and_resolved_layers_are_there() {
    for name in ["control", "skeleton", "progressBar"] {
        assert!(state_recipe(name).is_some(), "{name}");
    }
    for p in prismata_core::generated::flat::PALETTES {
        for mode in ["light", "dark"] {
            for state in ["default", "hover", "pressed", "loading"] {
                let layer = resolved(p.key, mode).and_then(|r| r.get(state));
                assert!(layer.is_some(), "{} {mode} {state}", p.key);
            }
        }
    }
}

#[test]
fn every_component_says_how_it_takes_its_size() {
    for c in components() {
        let s = c.sizing().unwrap_or_else(|| panic!("{}: sizing", c.id()));
        assert!(s.kind().is_some(), "{}: kind", c.id());
        // A name core writes has a number behind it.
        assert_eq!(s.min_name().is_some(), s.min().is_some(), "{}: min", c.id());
        assert_eq!(s.max_name().is_some(), s.max().is_some(), "{}: max", c.id());
    }
    let field = component("text-input").and_then(|c| c.sizing()).unwrap();
    assert_eq!(field.kind(), Some(SizingKind::Fill));
    // A field holds its minimum; a rule is for what gives way below it.
    assert!(field.min().is_some_and(|m| m.comfortable > m.compact) && field.below().is_none());
    let reflows = |c: &prismata_core::model::Component| {
        c.sizing().and_then(|s| s.below()) == Some(Below::Reflow)
    };
    assert_eq!(components().filter(reflows).count(), 39);
}

#[test]
fn every_growth_names_a_state_a_pattern_and_recipes_that_exist() {
    let mut count = 0;
    for c in components() {
        for g in c.grows() {
            count += 1;
            let at = format!("{} {}", c.id(), g.state());
            assert!(c.state(g.state()).is_some(), "{at}: state");
            assert!(("A"..="H").contains(&g.pattern()), "{at}: pattern");
            assert!(g.axis().is_some(), "{at}: axis");
            for recipe in g.enter().into_iter().chain(g.exit()) {
                assert!(RECIPES.iter().any(|r| r.id == recipe), "{at}: {recipe}");
            }
            for path in g.size().into_iter().chain(g.gap()) {
                assert!(geometry(path).is_some(), "{at}: {path}");
            }
            // What makes the component larger says where the room opens.
            if g.axis() != Some(GrowthAxis::None) {
                assert!(g.side().is_some() && g.enter().is_some(), "{at}: room");
            }
        }
    }
    assert_eq!(count, 86);
    let loading = component("button").unwrap().grows().next().unwrap();
    assert_eq!(
        (
            loading.state(),
            loading.axis(),
            loading.side(),
            loading.enter(),
            loading.exit()
        ),
        (
            "loading",
            Some(GrowthAxis::Width),
            Some(GrowthSide::Leading),
            Some("loading-in"),
            Some("loading-out")
        )
    );
}

#[test]
fn every_geometry_path_of_the_model_has_a_value() {
    let mut paths = 0;
    for c in components() {
        for p in c.parts() {
            walk(p, &mut |p| {
                for (name, path) in p.geometry() {
                    paths += 1;
                    assert!(geometry(path).is_some(), "{} {name}: {path}", c.id());
                }
            });
        }
    }
    assert!(paths > 0);
}

#[test]
fn the_numeric_frames_are_the_keyframes() {
    for r in RECIPES {
        assert_eq!(r.frames.len(), r.keyframes.len(), "{}", r.id);
        for (n, k) in r.frames.iter().zip(r.keyframes) {
            assert_eq!(n.offset, k.offset, "{}", r.id);
            let css = k.declarations.iter().any(|(p, _)| *p == "transform");
            assert_eq!(!n.transform.is_empty(), css, "{}", r.id);
            for t in n.transform {
                assert!(!matches!(t, Transform::Stretch(x) if *x <= 0.0), "{}", r.id);
            }
        }
    }
}

#[test]
fn composite_components_say_how_they_answer_the_keyboard() {
    let mut count = 0;
    for c in components() {
        if let Some(k) = c.keyboard() {
            count += 1;
            assert!(k.pattern().is_some(), "{}: pattern", c.id());
            assert!(!k.says().is_empty(), "{}: says", c.id());
        }
    }
    assert_eq!(count, 14);
    let segmented = component("segmented-control").and_then(|c| c.keyboard());
    assert_eq!(
        segmented.and_then(|k| k.pattern()),
        Some(KeyboardPattern::RadioGroup)
    );
    for rule in ["disabledItems", "floating"] {
        assert!(
            composite_rule(rule).is_some_and(|r| !r.is_empty()),
            "{rule}"
        );
    }
}

#[test]
fn the_room_keeps_a_television_s_edge_and_target() {
    use prismata_core::generated::flat::room;
    // The grid is drawn at half the size it is shown at.
    assert_eq!(room::grid::WIDTH * room::FACTOR, room::shown::WIDTH);
    assert_eq!(room::grid::HEIGHT * room::FACTOR, room::shown::HEIGHT);
    // S-03: tvOS keeps 80 by 60 of the shown points, and core's inset is no less.
    assert!(room::safe::X * room::FACTOR >= 80.0 && room::safe::Y * room::FACTOR >= 60.0);
}
