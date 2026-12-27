//! Material surfaces: a recipe by reference, the form it is drawn in, and the
//! branch of it that applies.
//!
//! A surface node never copies or interprets a recipe's values. They stay
//! core's CSS text (`prismata_core::surfaces`), and the renderer resolves them
//! (F-06; a structured model waits on core, `export-needs.md` X-14).

use prismata_core::fidelity::Tier;
use prismata_core::preferences::AtmosphereStyle;
use prismata_core::surfaces::{self, Axis, Branch, Fallback, SurfaceRecipe};

/// The five materials (CONTRACT §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Material {
    /// The ground of a window.
    Plastic,
    /// Panels, menus and popovers.
    Frost,
    /// Controls and docks.
    Resin,
    /// What is read, on glass.
    Haze,
    /// What backs a label, on glass.
    Stone,
}

impl Material {
    /// All of them.
    pub const ALL: [Self; 5] = [
        Self::Plastic,
        Self::Frost,
        Self::Resin,
        Self::Haze,
        Self::Stone,
    ];

    /// The id of core's record for it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Plastic => "plastic",
            Self::Frost => "frost",
            Self::Resin => "resin",
            Self::Haze => "haze",
            Self::Stone => "stone",
        }
    }
}

/// Which of the themes that go with a scene something is drawn with: its place among
/// them. The first is the whole window's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LookId(pub u32);

/// Which part of a record a surface wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The record's own selector.
    Base,
    /// A further selector painted alongside (`also`, keyed by selector), such
    /// as `.pr-frost.bar` or the `button` a control coats.
    Also(&'static str),
    /// One of a record's per-element recipes (`alternatives`), such as the
    /// checkbox's.
    Alternative(&'static str),
}

/// A surface recipe by reference: a record of `surface-recipes.json` and the
/// part of it worn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecipeRef {
    record: SurfaceRecipe,
    part: Part,
    recipe: SurfaceRecipe,
}

impl RecipeRef {
    /// The record `id` (`frost`, `resin`, `dialog`, …), or `None` if core has
    /// no such record.
    #[must_use]
    pub fn new(id: &str) -> Option<Self> {
        let record = surfaces::recipe(id)?;
        Some(Self {
            record,
            part: Part::Base,
            recipe: record,
        })
    }

    /// The record's `also` part keyed `selector`.
    #[must_use]
    pub fn also(self, selector: &str) -> Option<Self> {
        let (key, recipe) = self.record.also().find(|(k, _)| *k == selector)?;
        Some(Self {
            part: Part::Also(key),
            recipe,
            ..self
        })
    }

    /// The record's alternative keyed `name`.
    #[must_use]
    pub fn alternative(self, name: &str) -> Option<Self> {
        let (key, recipe) = self.record.alternatives().find(|(k, _)| *k == name)?;
        Some(Self {
            part: Part::Alternative(key),
            recipe,
            ..self
        })
    }

    /// The record's id.
    #[must_use]
    pub fn id(&self) -> &'static str {
        self.record.id()
    }
    /// The part worn.
    #[must_use]
    pub fn part(&self) -> Part {
        self.part
    }
    /// The recipe of the part worn: the record itself, or its partial recipe.
    #[must_use]
    pub fn recipe(&self) -> SurfaceRecipe {
        self.recipe
    }
    /// The record, whatever the part.
    #[must_use]
    pub fn record(&self) -> SurfaceRecipe {
        self.record
    }

    /// Whether the record is made of `material` (`Resin`, `Frost`, …). A part
    /// lists no materials of its own; it is made of its record's.
    #[must_use]
    pub fn is_made_of(&self, material: &str) -> bool {
        self.recipe
            .materials()
            .chain(self.record.materials())
            .any(|m| m == material)
    }

    /// Whether the recipe samples what is beneath it: it names a backdrop
    /// blur. Only such a recipe can open a stratum.
    #[must_use]
    pub fn diffuses(&self) -> bool {
        self.recipe.blur().is_some()
    }

    /// Whether it is a Resin plane: Resin that samples its backdrop. Resin
    /// never contains Resin (CONTRACT §2), so no Resin plane may open inside
    /// the stratum another opened.
    #[must_use]
    pub fn is_resin_plane(&self) -> bool {
        self.diffuses() && self.is_made_of("Resin")
    }
}

/// The form a surface is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    /// It samples what is beneath it, and so opens a stratum (design 02 §3).
    ///
    /// "Stratum" means two things in this crate. The Resin rule
    /// ([`Surface::new`](crate::node::Surface::new)) reads it from the tree:
    /// an opening surface's stratum holds its descendants up to the next
    /// opening surface. [`Scene::strata`](crate::Scene::strata) reads it from
    /// geometry and paint order: an opening surface that comes within reach
    /// of nothing earlier may share the current stratum. The
    /// first is what the contract forbids; the second is what the renderer
    /// composites.
    Opening,
    /// It sits inside a stratum already opened and samples nothing, as the
    /// stylesheet drops the inner `backdrop-filter` of a control inside a
    /// Resin plane. Its fill, rim, layers and shadow are drawn as authored.
    Nested,
}

/// What the person's settings and the renderer select a fallback from
/// (design 02 §2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "four independent platform signals, each a yes or a no"
)]
pub struct Conditions {
    /// The platform reports a contrast theme.
    pub forced_colors: bool,
    /// The product's `effects` setting is `opaque`.
    pub opaque: bool,
    /// The platform reports a request for less transparency.
    pub reduced_transparency: bool,
    /// The renderer cannot sample a backdrop (the software path, an
    /// unreadable island edge, a GPU the fidelity rules exclude).
    pub no_backdrop: bool,
}

impl Conditions {
    /// The fallback that applies, in design 02 §2's order: forced colours,
    /// then opaque, then reduced transparency, then no backdrop sampling.
    #[must_use]
    pub fn fallback(self) -> Option<Fallback> {
        [
            (self.forced_colors, Fallback::ForcedColors),
            (self.opaque, Fallback::Opaque),
            (self.reduced_transparency, Fallback::ReducedTransparency),
            (self.no_backdrop, Fallback::NoBackdropFilter),
        ]
        .into_iter()
        .find_map(|(on, fallback)| on.then_some(fallback))
    }
}

/// The branch of a recipe that applies: the fallback, the fidelity tier and
/// the atmosphere style it was resolved under.
///
/// Accessibility settings outrank every tier (design 02 §2, and `fidelity.js`
/// line 113): under forced colours, reduced transparency or the opaque
/// effects setting the tier is `baseline`, whatever was asked for, so a
/// resolution that pairs one of those fallbacks with `lite` or `full` cannot
/// be made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolution {
    fallback: Option<Fallback>,
    fidelity: Tier,
    atmosphere: AtmosphereStyle,
}

impl Default for Resolution {
    fn default() -> Self {
        Self {
            fallback: None,
            fidelity: Tier::Baseline,
            atmosphere: AtmosphereStyle::Aurora,
        }
    }
}

impl Resolution {
    /// The resolution under `fallback`, at `fidelity` (lowered to `baseline`
    /// under an accessibility fallback) and `atmosphere`.
    #[must_use]
    pub fn new(fallback: Option<Fallback>, fidelity: Tier, atmosphere: AtmosphereStyle) -> Self {
        let accessibility = matches!(
            fallback,
            Some(Fallback::ForcedColors | Fallback::Opaque | Fallback::ReducedTransparency)
        );
        Self {
            fallback,
            fidelity: if accessibility {
                Tier::Baseline
            } else {
                fidelity
            },
            atmosphere,
        }
    }

    /// The resolution for `conditions`, at `fidelity` and `atmosphere`.
    #[must_use]
    pub fn for_conditions(
        conditions: Conditions,
        fidelity: Tier,
        atmosphere: AtmosphereStyle,
    ) -> Self {
        Self::new(conditions.fallback(), fidelity, atmosphere)
    }

    /// The fallback in force, if any.
    #[must_use]
    pub fn fallback(&self) -> Option<Fallback> {
        self.fallback
    }
    /// The fidelity tier.
    #[must_use]
    pub fn fidelity(&self) -> Tier {
        self.fidelity
    }
    /// Plastic's atmosphere style.
    #[must_use]
    pub fn atmosphere(&self) -> AtmosphereStyle {
        self.atmosphere
    }

    /// The fallback branch of `recipe` in force, or `None` where there is
    /// none or it changes nothing.
    #[must_use]
    pub fn fallback_branch(&self, recipe: &RecipeRef) -> Option<Branch> {
        recipe.recipe().fallback(self.fallback?)
    }
    /// The fidelity variant of `recipe` in force, or `None` where it changes
    /// nothing (always, at `baseline`).
    #[must_use]
    pub fn fidelity_branch(&self, recipe: &RecipeRef) -> Option<Branch> {
        recipe
            .recipe()
            .variant(Axis::Fidelity, self.fidelity.name())
    }
    /// The atmosphere variant of `recipe` in force, or `None` where it
    /// changes nothing.
    #[must_use]
    pub fn atmosphere_branch(&self, recipe: &RecipeRef) -> Option<Branch> {
        recipe
            .recipe()
            .variant(Axis::Atmosphere, self.atmosphere.as_str())
    }

    /// Whether `recipe`, drawn in `form`, samples its backdrop under this
    /// resolution: it opens a stratum and no branch in force turns the sample
    /// off (`lite`, and every fallback but `noBackdropFilter`, which changes
    /// the fill because the sample is already gone).
    #[must_use]
    pub fn samples(&self, recipe: &RecipeRef, form: Form) -> bool {
        form == Form::Opening
            && recipe.diffuses()
            && self.fallback != Some(Fallback::NoBackdropFilter)
            && ![
                self.fallback_branch(recipe),
                self.fidelity_branch(recipe),
                self.atmosphere_branch(recipe),
            ]
            .into_iter()
            .flatten()
            .any(|b| b.removes_backdrop())
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    reason = "a test that unwraps fails, loudly, which is what it is for"
)]
mod tests {
    use super::*;

    #[test]
    fn fallbacks_are_chosen_in_design_order() {
        let all = Conditions {
            forced_colors: true,
            opaque: true,
            reduced_transparency: true,
            no_backdrop: true,
        };
        assert_eq!(all.fallback(), Some(Fallback::ForcedColors));
        let c = Conditions {
            forced_colors: false,
            ..all
        };
        assert_eq!(c.fallback(), Some(Fallback::Opaque));
        assert_eq!(Conditions::default().fallback(), None);
    }

    #[test]
    fn parts_are_found_by_their_keys_and_keep_the_record_s_materials() {
        let button = RecipeRef::new("control").unwrap().also("button").unwrap();
        assert_eq!(button.part(), Part::Also("button"));
        assert!(button.is_resin_plane(), "a button coat samples Resin");
        assert!(!RecipeRef::new("control").unwrap().diffuses());
        let checkbox = RecipeRef::new("choice").unwrap();
        let first = checkbox.record().alternatives().next().unwrap().0;
        assert_eq!(
            checkbox.alternative(first).unwrap().part(),
            Part::Alternative(first)
        );
        assert!(RecipeRef::new("frost").unwrap().also(".pr-nope").is_none());
        assert!(RecipeRef::new("nope").is_none());
    }

    #[test]
    fn the_sample_follows_the_branch_in_force() {
        let frost = RecipeRef::new("frost").unwrap();
        let base = Resolution::default();
        assert!(base.samples(&frost, Form::Opening));
        assert!(!base.samples(&frost, Form::Nested));
        let lite = Resolution::new(None, Tier::Lite, AtmosphereStyle::Aurora);
        assert!(!lite.samples(&frost, Form::Opening));
        for fallback in Fallback::ALL {
            let r = Resolution::new(Some(fallback), Tier::Baseline, AtmosphereStyle::Aurora);
            assert!(!r.samples(&frost, Form::Opening), "{fallback:?}");
        }
        let haze = RecipeRef::new("haze").unwrap();
        assert!(!base.samples(&haze, Form::Opening));
    }

    #[test]
    fn accessibility_settings_resolve_every_tier_to_baseline() {
        for tier in [Tier::Baseline, Tier::Lite, Tier::Full] {
            for fallback in [
                Fallback::ForcedColors,
                Fallback::Opaque,
                Fallback::ReducedTransparency,
            ] {
                let r = Resolution::new(Some(fallback), tier, AtmosphereStyle::Mesh);
                assert_eq!(r.fidelity(), Tier::Baseline, "{fallback:?} {tier:?}");
            }
            // Losing the backdrop is not an accessibility setting.
            let r = Resolution::new(
                Some(Fallback::NoBackdropFilter),
                tier,
                AtmosphereStyle::Mesh,
            );
            assert_eq!(r.fidelity(), tier);
            assert_eq!(
                Resolution::new(None, tier, AtmosphereStyle::Mesh).fidelity(),
                tier
            );
        }
        let all = Conditions {
            reduced_transparency: true,
            ..Conditions::default()
        };
        let r = Resolution::for_conditions(all, Tier::Full, AtmosphereStyle::Aurora);
        assert_eq!(
            (r.fallback(), r.fidelity()),
            (Some(Fallback::ReducedTransparency), Tier::Baseline)
        );
    }
}
