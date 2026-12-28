//! Core's values for the five materials and the five overlays, in one palette and
//! mode. Nothing is worked out here that core has worked out: a [`Look`] reads the
//! numbers and hands out plates that are made of them.

use std::fmt;

use prismata_core::fidelity::Tier;
use prismata_core::generated::data::DATA;
use prismata_core::generated::flat::{light, material, overlay};
use prismata_core::js::JsValue;
use prismata_core::json::Json;
use prismata_core::preferences::{Overlay, Preferences};
use prismata_core::presets::parse_shadow;
use prismata_core::resolver::resolve;
use prismata_core::surfaces::{self, Branch, Fallback};
use prismata_scene::surface::{RecipeRef, Resolution};

pub use prismata_scene::surface::Material;

use crate::plate::{Bend, Fill, Glass, Ink, Plate, Rect, Rim, Shadow, Stop};

/// Something of core's that is not there, or is not what it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing(pub String);

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Core gives no `{}` that a material can be made of.",
            self.0
        )
    }
}

impl std::error::Error for Missing {}

type Found<T> = Result<T, Missing>;

fn missing(what: &str) -> Missing {
    Missing(what.to_owned())
}

/// How a glass bends, for plates of one short side.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Row {
    side: f32,
    bend: Bend,
}

/// Everything that a glass plate is made of but its size.
#[derive(Debug, Clone, PartialEq)]
struct Pane {
    fill: Ink,
    sigma: f32,
    saturation: f32,
    rows: Vec<Row>,
    shadows: Vec<Shadow>,
}

/// A light on Plastic, or on what is Plastic's.
#[derive(Debug, Clone, PartialEq)]
struct Lamp {
    at: [f32; 2],
    reach: [f32; 2],
    stops: Vec<Stop>,
}

/// The materials and the overlays of one palette in one mode.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    canvas: Ink,
    text: Ink,
    /// From the lowest up.
    lamps: Vec<Lamp>,
    brightness: f32,
    rim: Rim,
    /// A dialog's, which is lighter in dark.
    dialog_rim: Rim,
    frost: Pane,
    resin: Pane,
    sheen: (f32, Vec<Stop>),
    haze: (Ink, Vec<Shadow>),
    stone: Ink,
    dim: Ink,
    /// The five overlays' accessible paints, in the order of [`OVERLAYS`].
    accessible: [Ink; 5],
    /// What core's fallbacks fill a surface with, and draw its edge in.
    surface: Ink,
    outline: Ink,
    /// The two colours of a contrast theme: what is behind words, and words.
    contrast: Option<[Ink; 2]>,
    /// How much of an overlay is seen in a contrast theme.
    veil: f32,
}

const OVERLAYS: [Overlay; 5] = [
    Overlay::Glimmer,
    Overlay::Reverie,
    Overlay::Oasis,
    Overlay::Aura,
    Overlay::Sky,
];

/// What `resolve()` gives, by name.
struct Resolved(Vec<(String, JsValue)>);

impl Resolved {
    fn text(&self, name: &str) -> Found<&str> {
        let found = self.0.iter().find(|(key, _)| key == name);
        found
            .and_then(|(_, value)| value.as_str())
            .ok_or_else(|| missing(name))
    }

    fn ink(&self, name: &str) -> Found<Ink> {
        ink(self.text(name)?).ok_or_else(|| missing(name))
    }

    fn shadows(&self, name: &str) -> Found<Vec<Shadow>> {
        let layers = parse_shadow(&JsValue::String(self.text(name)?.to_owned()));
        let shadows = layers.iter().map(|layer| {
            let [r, g, b, a] = layer.rgba;
            let of = |channel: f64| single(channel / f64::from(u8::MAX));
            Some(Shadow {
                inner: layer.inset,
                x: single(layer.x),
                y: single(layer.y),
                sigma: single(layer.blur / 2.0),
                spread: single(layer.spread),
                ink: [of(r?), of(g?), of(b?), single(a?)],
            })
        });
        let shadows: Option<Vec<_>> = shadows.collect();
        shadows
            .filter(|s| !s.is_empty())
            .ok_or_else(|| missing(name))
    }
}

/// The renderer counts in single precision.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a colour or a length, for which single precision is plenty"
)]
fn single(value: f64) -> f32 {
    value as f32
}

/// A colour as `resolve()` writes one: `#rrggbb` or `rgba(r, g, b, a)`.
fn ink(text: &str) -> Option<Ink> {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let part = |at: usize| {
            let byte = u8::from_str_radix(hex.get(at..at.saturating_add(2))?, 16).ok()?;
            Some(f32::from(byte) / f32::from(u8::MAX))
        };
        return (hex.len() == 6).then_some([part(0)?, part(2)?, part(4)?, 1.0]);
    }
    let inside = text.strip_suffix(')')?;
    let inside = inside
        .strip_prefix("rgba(") // lint-tokens: allow(how a colour is written, and none itself)
        .or_else(|| inside.strip_prefix("rgb("))?; // lint-tokens: allow(how a colour is written, and none itself)
    let mut parts = inside
        .split(',')
        .map(|part| part.trim().parse::<f32>().ok());
    let mut channel = || Some(parts.next()?? / f32::from(u8::MAX));
    let (r, g, b) = (channel()?, channel()?, channel()?);
    let alpha = parts.next().unwrap_or(Some(1.0))?;
    parts.next().is_none().then_some([r, g, b, alpha])
}

fn data(path: &[&str]) -> Found<&'static Json> {
    let mut at: &'static Json = &DATA;
    for key in path {
        at = at.get(key).ok_or_else(|| missing(&path.join(".")))?;
    }
    Ok(at)
}

fn number(of: &Json, key: &str) -> Found<f32> {
    let found = of.get(key).and_then(Json::as_f64);
    found.map(single).ok_or_else(|| missing(key))
}

fn pair(of: &Json, key: &str) -> Found<[f32; 2]> {
    let both = of.get(key).and_then(Json::as_array);
    match both {
        Some([a, b]) => a
            .as_f64()
            .zip(b.as_f64())
            .map(|(a, b)| [single(a), single(b)])
            .ok_or_else(|| missing(key)),
        _ => Err(missing(key)),
    }
}

/// `[position, alpha]` pairs, each of one colour.
fn stops(of: &Json, [r, g, b, _]: Ink) -> Found<Vec<Stop>> {
    let all = of.get("stops").and_then(Json::as_array);
    let all = all.ok_or_else(|| missing("stops"))?;
    let stops = all.iter().map(|stop| match stop.as_array() {
        Some([at, alpha]) => Some(Stop {
            at: single(at.as_f64()?),
            ink: [r, g, b, single(alpha.as_f64()?)],
        }),
        _ => None,
    });
    let stops: Option<Vec<_>> = stops.collect();
    stops.ok_or_else(|| missing("stops"))
}

fn rows(material: &str) -> Found<Vec<Row>> {
    let table = data(&["material", "bend", material, "table"])?;
    let rows = table.as_array().unwrap_or_default().iter().map(|row| {
        Ok(Row {
            side: number(row, "shortSide")?,
            bend: Bend {
                strength: number(row, "strength")?,
                band: number(row, "band")?,
                falloff: number(row, "falloff")?,
                softness: number(row, "softness")?,
            },
        })
    });
    let rows = rows.collect::<Found<Vec<_>>>()?;
    if rows.is_empty() {
        return Err(missing(&format!("material.bend.{material}.table")));
    }
    Ok(rows)
}

/// The bend of a plate with this short side: core's rows, and between two of them
/// what lies between.
fn bend(rows: &[Row], side: f32) -> Bend {
    let above = rows.iter().position(|row| side <= row.side);
    let (Some(first), Some(last)) = (rows.first(), rows.last()) else {
        return Bend::default();
    };
    let Some(above) = above else { return last.bend };
    let below = above.checked_sub(1).and_then(|at| rows.get(at));
    let (Some(a), Some(b)) = (below, rows.get(above)) else {
        return first.bend;
    };
    let along = (side - a.side) / (b.side - a.side);
    let mix = |from: f32, to: f32| from + (to - from) * along;
    Bend {
        strength: mix(a.bend.strength, b.bend.strength),
        band: mix(a.bend.band, b.bend.band),
        falloff: mix(a.bend.falloff, b.bend.falloff),
        softness: mix(a.bend.softness, b.bend.softness),
    }
}

/// Plastic's three lights. Core lists the topmost first.
fn lamps(resolved: &Resolved) -> Found<Vec<Lamp>> {
    let all = data(&["light", "plastic", "lights"])?;
    let all = all.as_array().ok_or_else(|| missing("light.plastic"))?;
    let lamps = all.iter().rev().map(|lamp| {
        let role = lamp.get("role").and_then(Json::as_str);
        let role = role.ok_or_else(|| missing("light.plastic.role"))?;
        let ink = resolved.ink(&format!("--pr-{role}"))?;
        let [r, g, b, _] = ink;
        Ok(Lamp {
            at: pair(lamp, "at")?,
            reach: pair(lamp, "reach")?,
            // It is its colour in the middle, and nothing where it ends.
            stops: vec![
                Stop { at: 0.0, ink },
                Stop {
                    at: number(lamp, "stop")?,
                    ink: [r, g, b, 0.0],
                },
            ],
        })
    });
    lamps.collect()
}

/// Resin's own light, which comes over what every floating plate has: from the top
/// left, and less of it from the other side.
fn inner_light([r, g, b, a]: Ink) -> [Shadow; RESINS_OWN] {
    use light::resin_inner_light::{BLUR, LIT, SHADE, X, Y};
    [(1.0, LIT), (-1.0, SHADE)].map(|(toward, strength)| Shadow {
        inner: true,
        x: single(X) * toward,
        y: single(Y) * toward,
        sigma: single(BLUR / 2.0),
        spread: 0.0,
        ink: [r, g, b, a * single(strength)],
    })
}

/// How wide the line along a glass plate is. The recipe says it with its colour's name.
fn rim_width() -> Found<f32> {
    let rim = surfaces::recipe("frost").and_then(|recipe| recipe.rim());
    let width = rim.and_then(|rim| rim.split("px").next()?.trim().parse().ok());
    width.ok_or_else(|| missing("frost.rim"))
}

/// How much of an overlay is seen in a contrast theme, which only its recipe says.
fn veil() -> Found<f32> {
    let branch = surfaces::recipe("mirage").and_then(|r| r.fallback(Fallback::ForcedColors));
    let says = branch.and_then(|b| b.layers().get("::before")?.get("opacity")?.parse().ok());
    says.ok_or_else(|| missing("mirage.forcedColors"))
}

/// The record of the Resin that a dialog is on.
const DIALOG: &str = "dialog";
/// How many layers of light Resin has of its own.
const RESINS_OWN: usize = 2;

impl Look {
    /// The look that `preferences` have in light or in dark.
    ///
    /// # Errors
    ///
    /// [`Missing`] names what core does not have. The tests go through every palette
    /// in both modes, so with the core that this is built with there is nothing.
    pub fn new(preferences: &Preferences, dark: bool) -> Result<Self, Missing> {
        let mode = JsValue::String(if dark { "dark" } else { "light" }.to_owned());
        let all = resolve(&preferences.to_js(), &mode).map_err(|_| missing("resolve()"))?;
        let resolved = Resolved(all);
        let percent = |value: f64| single(value / 100.0); // lint-tokens: allow(a percentage is of a hundred)
        let mut resin = resolved.shadows("--pr-shadow-float")?;
        resin.extend(inner_light(resolved.ink("--pr-resin-inner-light")?));
        let [r, g, b] = light::resin_sheen::COLOUR.map(|c| single(c / f64::from(u8::MAX)));
        let sheen = stops(data(&["light", "resinSheen"])?, [r, g, b, 1.0])?;
        let mut accessible = [Ink::default(); 5];
        for (paint, overlay) in accessible.iter_mut().zip(OVERLAYS) {
            // Sky's is its ground, which has the same colour in both.
            if overlay != Overlay::Sky {
                let name = format!("--pr-overlay-{}-accessible", overlay.as_str());
                *paint = resolved.ink(&name)?;
            }
        }
        Ok(Self {
            canvas: resolved.ink("--pr-canvas")?,
            text: resolved.ink("--pr-text")?,
            lamps: lamps(&resolved)?,
            brightness: single(if dark {
                material::glass_brightness::DARK
            } else {
                material::glass_brightness::LIGHT
            }),
            rim: Rim {
                width: rim_width()?,
                ink: resolved.ink("--pr-rim")?,
            },
            dialog_rim: Rim {
                width: rim_width()?,
                ink: resolved.ink("--pr-dialog-rim")?,
            },
            frost: Pane {
                fill: resolved.ink("--pr-frost-fill")?,
                sigma: single(material::FROST_BLUR),
                saturation: percent(material::FROST_SATURATION),
                rows: rows("frost")?,
                shadows: resolved.shadows("--pr-shadow-panel")?,
            },
            resin: Pane {
                fill: resolved.ink("--pr-resin-fill")?,
                sigma: single(material::GLASS_BLUR),
                saturation: percent(material::GLASS_SATURATION),
                rows: rows("resin")?,
                shadows: resin,
            },
            sheen: (single(light::resin_sheen::ANGLE), sheen),
            haze: (
                resolved.ink("--pr-haze-fill")?,
                resolved.shadows("--pr-shadow-content")?,
            ),
            stone: resolved.ink("--pr-stone-fill")?,
            dim: resolved.ink("--pr-overlay-dim")?,
            accessible,
            surface: resolved.ink("--pr-surface")?,
            outline: resolved.ink("--pr-outline")?,
            contrast: None,
            veil: veil()?,
        })
    }

    /// The same for a person whose system has a contrast theme: its colour behind words,
    /// and that of words.
    #[must_use]
    pub fn in_contrast(mut self, canvas: Ink, text: Ink) -> Self {
        self.contrast = Some([canvas, text]);
        self
    }

    /// The colour of text.
    #[must_use]
    pub fn text(&self) -> Ink {
        self.contrast.map_or(self.text, |[_, text]| text)
    }

    /// The surface that `recipe` describes, in the branch of it that `how` picks. `ground`
    /// is the Plastic that it is on, which `lite` paints again under it. Nothing where it is
    /// more than a material, which a component draws.
    #[must_use]
    pub fn wear(
        &self,
        recipe: RecipeRef,
        (rect, radius): (Rect, f32),
        how: Resolution,
        ground: Option<(&Self, Rect)>,
    ) -> Option<Plate> {
        let id = recipe.id();
        let (mut plate, material) = if id == DIALOG {
            (self.dialog(rect, radius), Material::Resin)
        } else {
            let material = Material::ALL.into_iter().find(|m| m.id() == id)?;
            (self.plate(material, rect, radius), material)
        };
        if let Some(branch) = how.fallback_branch(&recipe) {
            self.fall_back(&mut plate, branch);
        } else if how.fidelity() == Tier::Lite && plate.glass.take().is_some() {
            let (fill, sheen) = match material {
                Material::Frost => (self.frost.fill, None),
                _ => (self.resin.fill, Some(self.sheen(rect))),
            };
            if let Some((plastic, whole)) = ground {
                plate.fills = plastic.frozen(whole, rect, fill);
                plate.fills.extend(sheen);
            }
        }
        Some(plate)
    }

    /// One of core's fallbacks: what it says of the surface, and which layers it takes away.
    fn fall_back(&self, plate: &mut Plate, branch: Branch) {
        let says = branch.declarations();
        if says.get("background") == Some("Canvas") {
            let [canvas, text] = self.contrast.unwrap_or([self.surface, self.text]);
            *plate = Plate {
                rect: plate.rect,
                radius: plate.radius,
                fills: vec![Fill::Solid(canvas)],
                rim: Some(Rim {
                    width: self.rim.width,
                    ink: text,
                }),
                clip: plate.clip,
                ..Plate::default()
            };
            return;
        }
        if branch.removes_backdrop() || says.get("background").is_some() {
            plate.glass = None;
        }
        if let Some(fill) = says.get("background").and_then(|token| self.token(token)) {
            plate.fills = vec![Fill::Solid(fill)];
        }
        if let (Some(rim), Some(ink)) = (
            &mut plate.rim,
            says.get("border-color").and_then(|token| self.token(token)),
        ) {
            rim.ink = ink;
        }
        for (layer, says) in branch.layers().iter() {
            let gone = says.get("display") == Some("none");
            match layer {
                // The blur, the grain and the sheen, or all of Haze and of Stone.
                "::before" if gone => plate.grain = 0.0,
                "::before" => {
                    if let Some(fill) = says.get("background").and_then(|t| self.token(t)) {
                        plate.fills = vec![Fill::Solid(fill)];
                    }
                    if says.get("filter") == Some("none") {
                        plate.feather = 0.0;
                    }
                }
                // Resin's own light, which was put on last.
                "::after" if gone => {
                    let own = plate.shadows.len().saturating_sub(RESINS_OWN);
                    plate.shadows.truncate(own);
                }
                _ => {}
            }
        }
    }

    /// A colour that a fallback names.
    fn token(&self, named: &str) -> Option<Ink> {
        match named {
            "var(--pr-surface)" => Some(self.surface),
            "var(--pr-outline)" => Some(self.outline),
            _ => None,
        }
    }

    /// Plastic's ground over `whole` as it is seen at `rect`, under a fill of this colour.
    /// The fill is mixed into each of the ground's own colours, which is the same as laying
    /// it over them.
    fn frozen(&self, whole: Rect, rect: Rect, [r, g, b, much]: Ink) -> Vec<Fill> {
        let mixed = |[x, y, z, alpha]: Ink| {
            let mix = |under: f32, over: f32| under + (over - under) * much;
            [mix(x, r), mix(y, g), mix(z, b), alpha]
        };
        let (width, height) = (rect.width.max(f32::EPSILON), rect.height.max(f32::EPSILON));
        let ground = self.ground().into_iter();
        let ground = ground.map(|fill| match fill {
            Fill::Solid(ink) => Fill::Solid(mixed(ink)),
            Fill::Radial { at, reach, stops } => Fill::Radial {
                at: [
                    (whole.x + at[0] * whole.width - rect.x) / width,
                    (whole.y + at[1] * whole.height - rect.y) / height,
                ],
                reach: [
                    reach[0] * whole.width / width,
                    reach[1] * whole.height / height,
                ],
                stops: stops
                    .into_iter()
                    .map(|stop| Stop {
                        ink: mixed(stop.ink),
                        ..stop
                    })
                    .collect(),
            },
            // Plastic has none.
            other @ Fill::Linear { .. } => other,
        });
        ground.collect()
    }

    /// The overlay that covers `rect` in the branch that `how` picks, and how much of it is
    /// seen.
    #[must_use]
    pub fn cover(&self, overlay: Overlay, rect: Rect, how: Resolution) -> (Plate, f32) {
        let blurs = matches!(overlay, Overlay::Glimmer | Overlay::Reverie);
        match how.fallback() {
            Some(Fallback::ForcedColors) => {
                let [canvas, _] = self.contrast.unwrap_or([self.surface, self.text]);
                let plate = Plate {
                    rect,
                    fills: vec![Fill::Solid(canvas)],
                    ..Plate::default()
                };
                (plate, self.veil)
            }
            Some(Fallback::Opaque | Fallback::ReducedTransparency) => {
                self.accessible_overlay(overlay, rect)
            }
            Some(Fallback::NoBackdropFilter) if blurs => self.accessible_overlay(overlay, rect),
            None if blurs && how.fidelity() == Tier::Lite => self.accessible_overlay(overlay, rect),
            _ => self.overlay(overlay, rect),
        }
    }

    /// A plate of `material`, at rest.
    #[must_use]
    pub fn plate(&self, material: Material, rect: Rect, radius: f32) -> Plate {
        let plate = Plate {
            rect,
            radius: radius.min(rect.short_side() / 2.0),
            ..Plate::default()
        };
        match material {
            Material::Plastic => Plate {
                fills: self.ground(),
                ..plate
            },
            Material::Frost => Plate {
                glass: Some(self.glass(&self.frost, rect)),
                fills: vec![Fill::Solid(self.frost.fill)],
                shadows: self.frost.shadows.clone(),
                rim: Some(self.rim),
                grain: single(material::GRAIN_OPACITY),
                ..plate
            },
            Material::Resin => Plate {
                glass: Some(self.glass(&self.resin, rect)),
                fills: vec![Fill::Solid(self.resin.fill), self.sheen(rect)],
                shadows: self.resin.shadows.clone(),
                rim: Some(self.rim),
                ..plate
            },
            Material::Haze => Plate {
                fills: vec![Fill::Solid(self.haze.0)],
                shadows: self.haze.1.clone(),
                feather: single(material::CONTENT_FEATHER),
                ..plate
            },
            Material::Stone => Plate {
                fills: vec![Fill::Solid(self.stone)],
                feather: single(material::STONE_FEATHER),
                ..plate
            },
        }
    }

    /// The Resin that a dialog is on, over an overlay.
    #[must_use]
    pub fn dialog(&self, rect: Rect, radius: f32) -> Plate {
        Plate {
            rim: Some(self.dialog_rim),
            ..self.plate(Material::Resin, rect, radius)
        }
    }

    /// The overlay that covers `rect`, and how much of it is seen.
    #[must_use]
    pub fn overlay(&self, overlay: Overlay, rect: Rect) -> (Plate, f32) {
        let bare = |fills| Plate {
            rect,
            fills,
            ..Plate::default()
        };
        let faded = |[r, g, b, a]: Ink, by: f64| [r, g, b, a * single(by)];
        match overlay {
            Overlay::Glimmer => {
                let dim = faded(self.dim, overlay::glimmer::DIM);
                let mut plate = bare(vec![Fill::Solid(dim), Fill::Solid(self.resin.fill)]);
                plate.glass = Some(self.glass(&self.resin, rect));
                (plate, single(overlay::glimmer::OPACITY))
            }
            Overlay::Reverie => {
                let mut plate = bare(vec![Fill::Solid(self.frost.fill)]);
                plate.glass = Some(self.glass(&self.frost, rect));
                plate.grain = single(material::GRAIN_OPACITY);
                (plate, single(overlay::reverie::OPACITY))
            }
            Overlay::Oasis => (
                bare(vec![Fill::Solid(self.haze.0)]),
                single(overlay::oasis::OPACITY),
            ),
            Overlay::Aura => (
                bare(vec![Fill::Solid(self.stone)]),
                single(overlay::aura::OPACITY),
            ),
            Overlay::Sky => (bare(self.ground()), single(overlay::sky::OPACITY)),
        }
    }

    /// The overlay for a person who asked for less transparency: it blurs nothing.
    #[must_use]
    pub fn accessible_overlay(&self, overlay: Overlay, rect: Rect) -> (Plate, f32) {
        let fills = match OVERLAYS.iter().position(|o| *o == overlay) {
            Some(at) if overlay != Overlay::Sky => {
                let ink = self.accessible.get(at).copied().unwrap_or_default();
                vec![Fill::Solid(ink)]
            }
            _ => self.ground(),
        };
        let plate = Plate {
            rect,
            fills,
            ..Plate::default()
        };
        let opacity = if overlay == Overlay::Sky {
            single(overlay::accessible::OPACITY)
        } else {
            1.0
        };
        (plate, opacity)
    }

    fn ground(&self) -> Vec<Fill> {
        let lamps = self.lamps.iter().map(|lamp| Fill::Radial {
            at: lamp.at,
            reach: lamp.reach,
            stops: lamp.stops.clone(),
        });
        std::iter::once(Fill::Solid(self.canvas))
            .chain(lamps)
            .collect()
    }

    fn glass(&self, pane: &Pane, rect: Rect) -> Glass {
        Glass {
            sigma: pane.sigma,
            saturation: pane.saturation,
            brightness: self.brightness,
            bend: bend(&pane.rows, rect.short_side()),
        }
    }

    /// The sheen, from corner to corner of this plate as CSS lays a gradient at an
    /// angle: its ends stand where the plate's corners are reached.
    fn sheen(&self, rect: Rect) -> Fill {
        let (sin, cos) = self.sheen.0.to_radians().sin_cos();
        let (width, height) = (rect.width.max(1.0), rect.height.max(1.0));
        let half = (width * sin).abs().midpoint((height * cos).abs());
        let (x, y) = (sin * half / width, -cos * half / height);
        Fill::Linear {
            from: [0.5 - x, 0.5 - y],
            to: [0.5 + x, 0.5 + y],
            stops: self.sheen.1.clone(),
        }
    }
}
