//! Core's surface recipes (`tokens/surface-recipes.json`, CONTRACT §2), read
//! through typed views over the generated tree.
//!
//! Every value is CSS text as core writes it: a token reference
//! (`var(--pr-resin-fill)`), a literal (`999px`) or an expression. A renderer
//! resolves the references against [`crate::resolver::resolve`]'s output. A
//! structured model of the values (and core's button variants and per-state
//! declarations, `export-needs.md` X-14) waits on core; this module neither
//! parses nor retypes them.

use crate::generated::surfaces::SURFACE_RECIPES;
use crate::json::Json;

/// CSS declarations: property and value, in core's order.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Declarations(&'static [(&'static str, Json)]);

impl Declarations {
    fn of(value: Option<&'static Json>) -> Self {
        Self(value.and_then(Json::as_object).unwrap_or_default())
    }

    /// Each property and its value. A value that is not text (core writes
    /// none today) is left out rather than invented.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, &'static str)> {
        self.0
            .iter()
            .filter_map(|(k, v)| v.as_str().map(|v| (*k, v)))
    }

    /// The value of `property`.
    #[must_use]
    pub fn get(&self, property: &str) -> Option<&'static str> {
        self.iter().find(|(k, _)| *k == property).map(|(_, v)| v)
    }

    /// How many declarations there are.
    #[must_use]
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Whether there are none.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Painted layers by pseudo-element (`::before`, `::after`, …), each with its
/// declarations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layers(&'static [(&'static str, Json)]);

impl Layers {
    fn of(value: Option<&'static Json>) -> Self {
        Self(value.and_then(Json::as_object).unwrap_or_default())
    }

    /// Each layer and its declarations, in core's order.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Declarations)> {
        self.0
            .iter()
            .map(|(name, decl)| (*name, Declarations(decl.as_object().unwrap_or_default())))
    }

    /// The layer `name`.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Declarations> {
        self.iter().find(|(k, _)| *k == name).map(|(_, d)| d)
    }
}

/// A fallback or variant branch: what it changes, on the surface and on its
/// layers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Branch(&'static Json);

impl Branch {
    /// The surface's own declarations the branch sets.
    #[must_use]
    pub fn declarations(&self) -> Declarations {
        Declarations::of(self.0.get("declarations"))
    }

    /// The layers the branch changes.
    #[must_use]
    pub fn layers(&self) -> Layers {
        Layers::of(self.0.get("layers"))
    }

    /// The branches nested in this one under a further condition, in core's
    /// order (`variants.fidelity.full` carries two: forced colours and
    /// reduced transparency).
    pub fn conditions(&self) -> impl Iterator<Item = (&'static str, Branch)> {
        self.0
            .get("conditions")
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .map(|(k, v)| (*k, Branch(v)))
    }

    /// Whether the branch turns the backdrop sample off
    /// (`backdrop-filter: none`), on the surface itself or on a layer: since
    /// 4.0 Resin samples its backdrop on `::before` and `::after`, and its
    /// opaque fallback turns it off there.
    #[must_use]
    pub fn removes_backdrop(&self) -> bool {
        self.declarations().get("backdrop-filter") == Some("none")
            || self
                .layers()
                .iter()
                .any(|(_, d)| d.get("backdrop-filter") == Some("none"))
    }
}

/// The four fallbacks every platform honours (CONTRACT §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fallback {
    /// The product's `effects: opaque`.
    Opaque,
    /// The person asked the system for less transparency.
    ReducedTransparency,
    /// A forced-colour (contrast) theme.
    ForcedColors,
    /// No backdrop sampling is available.
    NoBackdropFilter,
}

impl Fallback {
    /// Every fallback, in core's order.
    pub const ALL: [Fallback; 4] = [
        Self::Opaque,
        Self::ReducedTransparency,
        Self::ForcedColors,
        Self::NoBackdropFilter,
    ];

    /// Core's key for it.
    #[must_use]
    pub fn key(self) -> &'static str {
        match self {
            Self::Opaque => "opaque",
            Self::ReducedTransparency => "reducedTransparency",
            Self::ForcedColors => "forcedColors",
            Self::NoBackdropFilter => "noBackdropFilter",
        }
    }
}

/// A recipe's haze: the feathered paint layer behind its content.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Haze(&'static Json);

impl Haze {
    fn text(self, field: &str) -> Option<&'static str> {
        self.0.get(field).and_then(Json::as_str)
    }
    /// The layer it is painted on.
    #[must_use]
    pub fn layer(&self) -> Option<&'static str> {
        self.text("layer")
    }
    /// Its inset.
    #[must_use]
    pub fn inset(&self) -> Option<&'static str> {
        self.text("inset")
    }
    /// Its fill.
    #[must_use]
    pub fn fill(&self) -> Option<&'static str> {
        self.text("fill")
    }
    /// Its feather.
    #[must_use]
    pub fn feather(&self) -> Option<&'static str> {
        self.text("feather")
    }
    /// Its corner radius.
    #[must_use]
    pub fn radius(&self) -> Option<&'static str> {
        self.text("radius")
    }
}

/// One surface recipe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceRecipe(&'static Json);

impl SurfaceRecipe {
    fn text(self, field: &str) -> Option<&'static str> {
        self.0.get(field).and_then(Json::as_str)
    }

    /// Its id (`plastic`, `resin`, `dialog`, …).
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.text("id").unwrap_or_default()
    }
    /// Its name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.text("name").unwrap_or_default()
    }
    /// The materials it is made of (`Resin`, `Haze`, …).
    pub fn materials(&self) -> impl Iterator<Item = &'static str> {
        self.0
            .get("materials")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
    }
    /// Whether it is a class, an element or something else, as core says.
    #[must_use]
    pub fn kind(&self) -> &'static str {
        self.text("kind").unwrap_or_default()
    }
    /// The selector the web paints it with.
    #[must_use]
    pub fn selector(&self) -> Option<&'static str> {
        self.text("selector")
    }
    /// The element's own background.
    #[must_use]
    pub fn fill(&self) -> Option<&'static str> {
        self.text("fill")
    }
    /// The backdrop blur.
    #[must_use]
    pub fn blur(&self) -> Option<&'static str> {
        self.text("blur")
    }
    /// The backdrop saturation.
    #[must_use]
    pub fn saturation(&self) -> Option<&'static str> {
        self.text("saturation")
    }
    /// The border: the optical rim.
    #[must_use]
    pub fn rim(&self) -> Option<&'static str> {
        self.text("rim")
    }
    /// The elevation.
    #[must_use]
    pub fn shadow(&self) -> Option<&'static str> {
        self.text("shadow")
    }
    /// The corner radius.
    #[must_use]
    pub fn radius(&self) -> Option<&'static str> {
        self.text("radius")
    }
    /// The inset.
    #[must_use]
    pub fn padding(&self) -> Option<&'static str> {
        self.text("padding")
    }
    /// The feather of a feathered (Haze or Stone) surface.
    #[must_use]
    pub fn feather(&self) -> Option<&'static str> {
        self.text("feather")
    }
    /// The haze layer, if the recipe has one.
    #[must_use]
    pub fn haze(&self) -> Option<Haze> {
        self.0.get("haze").filter(|h| !h.is_null()).map(Haze)
    }
    /// Declarations beyond the named fields.
    #[must_use]
    pub fn extras(&self) -> Declarations {
        Declarations::of(self.0.get("extras"))
    }
    /// The painted layers.
    #[must_use]
    pub fn layers(&self) -> Layers {
        Layers::of(self.0.get("layers"))
    }
    /// What `fallback` changes, or `None` where it changes nothing.
    #[must_use]
    pub fn fallback(&self, fallback: Fallback) -> Option<Branch> {
        self.0
            .get("fallbacks")
            .and_then(|f| f.get(fallback.key()))
            .filter(|b| !b.is_null())
            .map(Branch)
    }
    /// What an atmosphere style (`horizon`, …) or a fidelity tier (`lite`,
    /// `full`) changes, or `None` where it changes nothing.
    #[must_use]
    pub fn variant(&self, axis: Axis, name: &str) -> Option<Branch> {
        self.0
            .get("variants")
            .and_then(|v| v.get(axis.key()))
            .and_then(|a| a.get(name))
            .filter(|b| !b.is_null())
            .map(Branch)
    }
    /// The branches applied under a condition (`@supports …`), in core's order.
    pub fn conditions(&self) -> impl Iterator<Item = (&'static str, Branch)> {
        self.0
            .get("conditions")
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .map(|(k, v)| (*k, Branch(v)))
    }
    /// The custom properties the recipe reads.
    pub fn tokens(&self) -> impl Iterator<Item = &'static str> {
        self.0
            .get("tokens")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
    }
    /// Further selectors painted alongside, each as a partial recipe.
    pub fn also(&self) -> impl Iterator<Item = (&'static str, SurfaceRecipe)> {
        self.0
            .get("also")
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .map(|(k, v)| (*k, SurfaceRecipe(v)))
    }
    /// One recipe per element, for a recipe the web paints differently by
    /// element (the checkbox and the radio).
    pub fn alternatives(&self) -> impl Iterator<Item = (&'static str, SurfaceRecipe)> {
        self.0
            .get("alternatives")
            .and_then(Json::as_object)
            .unwrap_or_default()
            .iter()
            .map(|(k, v)| (*k, SurfaceRecipe(v)))
    }
    /// Core's note on the recipe, if it has one.
    #[must_use]
    pub fn note(&self) -> Option<&'static str> {
        self.text("note")
    }
}

/// A variant axis (CONTRACT §2, "Variants").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// An atmosphere style.
    Atmosphere,
    /// A fidelity tier.
    Fidelity,
}

impl Axis {
    fn key(self) -> &'static str {
        match self {
            Self::Atmosphere => "atmosphere",
            Self::Fidelity => "fidelity",
        }
    }
}

/// Every surface recipe, in core's order.
pub fn recipes() -> impl Iterator<Item = SurfaceRecipe> {
    SURFACE_RECIPES
        .get("surfaces")
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .map(SurfaceRecipe)
}

/// The recipe `id`.
#[must_use]
pub fn recipe(id: &str) -> Option<SurfaceRecipe> {
    recipes().find(|r| r.id() == id)
}

/// Core's cascade layers, in order.
pub fn layer_order() -> impl Iterator<Item = &'static str> {
    SURFACE_RECIPES
        .get("layerOrder")
        .and_then(Json::as_array)
        .unwrap_or_default()
        .iter()
        .filter_map(Json::as_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::AtmosphereStyle;

    #[test]
    fn the_file_has_core_s_twenty_five_surfaces_each_named_once() {
        let ids: alloc::vec::Vec<&str> = recipes().map(|r| r.id()).collect();
        assert_eq!(ids.len(), 25);
        for (i, id) in ids.iter().enumerate() {
            assert!(
                !id.is_empty() && !ids.iter().skip(i + 1).any(|other| other == id),
                "{id}"
            );
        }
    }

    #[test]
    fn the_six_materials_have_recipes() {
        for id in ["plastic", "frost", "resin", "haze", "stone", "mirage"] {
            let recipe = recipe(id);
            assert!(recipe.is_some(), "{id}");
        }
        assert_eq!(
            recipe("plastic").and_then(|r| r.fill()),
            Some("var(--pr-canvas)")
        );
    }

    #[test]
    fn every_branch_names_only_contract_axes() {
        for r in recipes() {
            let fallbacks =
                r.0.get("fallbacks")
                    .and_then(Json::as_object)
                    .unwrap_or_default();
            assert!(
                fallbacks
                    .iter()
                    .all(|(k, _)| Fallback::ALL.iter().any(|f| f.key() == *k)),
                "{}",
                r.id()
            );
            for (axis, allowed) in [
                (
                    Axis::Atmosphere,
                    &["horizon", "spotlight", "mesh", "still", "aurora"][..],
                ),
                (Axis::Fidelity, &["lite", "full", "baseline"][..]),
            ] {
                let names =
                    r.0.get("variants")
                        .and_then(|v| v.get(axis.key()))
                        .and_then(Json::as_object)
                        .unwrap_or_default();
                for (name, _) in names {
                    assert!(allowed.contains(name), "{}: {name}", r.id());
                    if axis == Axis::Atmosphere {
                        assert!(AtmosphereStyle::parse(name).is_some(), "{name}");
                    }
                }
            }
        }
    }

    #[test]
    fn forced_colours_paint_with_system_colours() {
        let plastic = recipe("plastic").and_then(|r| r.fallback(Fallback::ForcedColors));
        let declarations = plastic.map(|b| b.declarations());
        assert_eq!(
            declarations.and_then(|d| d.get("background")),
            Some("Canvas")
        );
        assert_eq!(
            declarations.and_then(|d| d.get("color")),
            Some("CanvasText")
        );
    }

    #[test]
    fn resin_carries_its_rim_layers_and_a_lite_variant() {
        let resin = recipe("resin").map(|r| {
            (
                r.layers().get("::after").is_some(),
                r.variant(Axis::Fidelity, "lite").is_some(),
            )
        });
        assert_eq!(resin, Some((true, true)));
        let choice = recipe("choice").map(|r| r.alternatives().count());
        assert_eq!(choice, Some(2));
    }

    #[test]
    #[allow(
        clippy::unwrap_used,
        reason = "a test that unwraps fails, loudly, which is what it is for"
    )]
    fn full_fidelity_nests_its_two_conditions_and_lite_drops_the_sample() {
        let resin = recipe("resin").unwrap();
        let full = resin.variant(Axis::Fidelity, "full").unwrap();
        let keys: alloc::vec::Vec<&str> = full.conditions().map(|(k, _)| k).collect();
        assert_eq!(
            keys,
            [
                "@media (forced-colors:active)",
                "@media (prefers-reduced-transparency:reduce)"
            ]
        );
        assert!(!full.removes_backdrop());
        assert!(
            resin
                .variant(Axis::Fidelity, "lite")
                .unwrap()
                .removes_backdrop()
        );
        // `noBackdropFilter` changes the fill; it has nothing to turn off.
        assert!(
            !resin
                .fallback(Fallback::NoBackdropFilter)
                .unwrap()
                .removes_backdrop()
        );
        assert!(resin.fallback(Fallback::Opaque).unwrap().removes_backdrop());
    }
}
