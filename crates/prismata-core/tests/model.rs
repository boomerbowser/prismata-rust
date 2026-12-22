//! The component model and the states as code (plan entry U-6).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    missing_docs,
    reason = "tests fail loudly"
)]

use prismata_core::generated::motion::RECIPES;
use prismata_core::model::{
    Availability, Part, component, components, pattern, recorded_families, resolved, state_recipe,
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
            assert_eq!(
                c.availability(system),
                Some(Availability::Prismata),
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
