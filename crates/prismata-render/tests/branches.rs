//! The four fallbacks and `lite`: that each is what core's recipe says. The baseline has no
//! board of a single pane in any of them (S-04 §7).
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::print_stdout,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::float_cmp,
    reason = "a test: it may panic, says what it saw, and compares what is the same number"
)]

mod gpu;

use gpu::{Picture, device, read};
use prismata_core::fidelity::Tier;
use prismata_core::js::JsValue;
use prismata_core::preferences::{AtmosphereStyle, Overlay, PaletteChoice, Preferences};
use prismata_core::resolver::resolve;
use prismata_core::surfaces::Fallback;
use prismata_render::compositor::{Compositor, Size};
use prismata_render::look::{Look, Material};
use prismata_render::picture::draw;
use prismata_render::plate::{Fill, Ink, Paint, Plate, Rect as Place};
use prismata_render::wgpu;
use prismata_scene::Scene;
use prismata_scene::geometry::{Rect, RoundedRect};
use prismata_scene::node::{Node, Surface};
use prismata_scene::surface::{Form, LookId, RecipeRef, Resolution};

const PALETTES: [&str; 3] = ["prism", "ember", "tide"];
const WORN: [&str; 6] = ["plastic", "frost", "resin", "haze", "stone", "dialog"];
const AT: Place = Place::new(20.0, 30.0, 120.0, 80.0);
const CANVAS: Ink = [0.0, 0.0, 0.0, 1.0];
const TEXT: Ink = [1.0, 1.0, 0.0, 1.0];

fn asks(palette: &str, reduced: bool) -> Preferences {
    Preferences {
        palette: PaletteChoice::Named(palette.to_owned()),
        reduced,
        ..Preferences::defaults()
    }
}

fn how(fallback: Option<Fallback>, tier: Tier) -> Resolution {
    Resolution::new(fallback, tier, AtmosphereStyle::Aurora)
}

/// A colour of `resolve()`'s, read apart from the renderer.
fn token(preferences: &Preferences, dark: bool, name: &str) -> Ink {
    let mode = JsValue::String(if dark { "dark" } else { "light" }.to_owned());
    let all = resolve(&preferences.to_js(), &mode).unwrap();
    let (_, value) = all.iter().find(|(key, _)| key == name).unwrap();
    let text = value.as_str().unwrap();
    if let Some(hex) = text.strip_prefix('#') {
        let part = |at: usize| f32::from(u8::from_str_radix(&hex[at..at + 2], 16).unwrap());
        return [part(0) / 255.0, part(2) / 255.0, part(4) / 255.0, 1.0];
    }
    let (_, inside) = text.trim_end_matches(')').split_once('(').unwrap();
    let parts: Vec<f32> = inside
        .split(',')
        .map(|p| p.trim().parse().unwrap())
        .collect();
    let alpha = parts.get(3).copied().unwrap_or(1.0);
    [parts[0] / 255.0, parts[1] / 255.0, parts[2] / 255.0, alpha]
}

fn worn(look: &Look, id: &str, how: Resolution) -> Plate {
    let recipe = RecipeRef::new(id).unwrap();
    look.wear(recipe, (AT, 16.0), how, None).unwrap()
}

/// Core may say more of these branches one day than is read here. Then this fails.
#[test]
fn nothing_that_core_says_of_them_is_passed_over() {
    let read = [
        ("", "background"),
        ("", "border-color"),
        ("", "border"),
        ("", "box-shadow"),
        ("", "color"),
        ("", "backdrop-filter"),
        ("", "-webkit-backdrop-filter"),
        ("::before", "display"),
        ("::before", "background"),
        ("::before", "filter"),
        ("::before", "backdrop-filter"),
        ("::before", "-webkit-backdrop-filter"),
        ("::after", "display"),
        ("::after", "backdrop-filter"),
        ("::after", "-webkit-backdrop-filter"),
        // What a scroll bar is, which comes with the components.
        ("", "scrollbar-color"),
    ];
    for id in WORN {
        for fallback in Fallback::ALL {
            let Some(branch) = RecipeRef::new(id).unwrap().recipe().fallback(fallback) else {
                continue;
            };
            let own = branch.declarations();
            let own = own.iter().map(|(name, value)| ("", name, value));
            let layers = branch.layers();
            let layers = layers.iter().filter(|(layer, _)| *layer != "::backdrop");
            let layers = layers.flat_map(|(layer, says)| {
                let all: Vec<_> = says.iter().map(|(n, v)| (layer, n, v)).collect();
                all
            });
            for (layer, name, value) in own.chain(layers) {
                let known = read.contains(&(layer, name));
                assert!(known, "{id}, {fallback:?}: {layer} {name}: {value}");
                let values = [
                    "none",
                    "var(--pr-surface)",
                    "var(--pr-outline)",
                    "Canvas",
                    "CanvasText",
                    "1px solid CanvasText",
                    "CanvasText Canvas",
                ];
                assert!(
                    values.contains(&value),
                    "{id}, {fallback:?}: {name}: {value}"
                );
            }
        }
    }
}

/// Less transparency, no effects, and nothing that can blur: opaque, with the outline that
/// core gives, and with the shadow that says how high it is.
#[test]
fn a_surface_that_is_not_seen_through() {
    for (palette, dark) in PALETTES.iter().flat_map(|p| [(p, false), (p, true)]) {
        for fallback in [
            Fallback::Opaque,
            Fallback::ReducedTransparency,
            Fallback::NoBackdropFilter,
        ] {
            let reduced = fallback != Fallback::NoBackdropFilter;
            let asked = asks(palette, reduced);
            let look = Look::new(&asked, dark).unwrap();
            let named = |name| token(&asked, dark, name);
            let (surface, outline) = (named("--pr-surface"), named("--pr-outline"));
            assert_eq!(surface[3], 1.0);
            let how = how(Some(fallback), Tier::Lite);
            for (id, rim) in [
                ("frost", "--pr-rim"),
                ("resin", "--pr-rim"),
                ("dialog", "--pr-dialog-rim"),
            ] {
                let plate = worn(&look, id, how);
                let usual = worn(&look, id, Resolution::default());
                assert_eq!((plate.glass, plate.grain), (None, 0.0), "{id}");
                assert_eq!(plate.fills, [Fill::Solid(surface)], "{id}");
                // Core leaves a pane its usual edge where it was the system that asked.
                let keeps = fallback == Fallback::ReducedTransparency && id != "dialog";
                let edge = if keeps { named(rim) } else { outline };
                assert_eq!(plate.rim.unwrap().ink, edge, "{id} {fallback:?}");
                let own = if id == "frost" { 0 } else { 2 };
                let shadows = &usual.shadows[..usual.shadows.len() - own];
                assert_eq!(plate.shadows, shadows, "{id}");
                assert!(shadows.iter().any(|s| !s.inner));
            }
            for id in ["haze", "stone"] {
                let plate = worn(&look, id, how);
                let usual = worn(&look, id, Resolution::default());
                if reduced {
                    assert_eq!(plate.fills, [Fill::Solid(surface)], "{id}");
                    assert_eq!(plate.feather, 0.0, "{id}");
                    assert_eq!(plate.shadows, usual.shadows, "{id}");
                } else {
                    assert_eq!(plate, usual, "{id} blurs nothing");
                }
            }
            assert_eq!(
                worn(&look, "plastic", how),
                worn(&look, "plastic", Resolution::default())
            );
        }
    }
}

/// Two colours and a line, and no shadow.
#[test]
fn a_contrast_theme_has_its_own_colours_only() {
    let look = Look::new(&asks("prism", true), true)
        .unwrap()
        .in_contrast(CANVAS, TEXT);
    let how = how(Some(Fallback::ForcedColors), Tier::Full);
    assert_eq!(look.text(), TEXT);
    for id in WORN {
        let plate = worn(&look, id, how);
        assert_eq!(plate.fills, [Fill::Solid(CANVAS)], "{id}");
        assert_eq!(
            plate.rim.map(|r| (r.width, r.ink)),
            Some((1.0, TEXT)),
            "{id}"
        );
        assert_eq!(
            (plate.glass, plate.shadows.len(), plate.feather, plate.grain),
            (None, 0, 0.0, 0.0)
        );
        assert_eq!((plate.rect, plate.radius), (AT, 16.0));
    }
    for overlay in [Overlay::Glimmer, Overlay::Oasis, Overlay::Sky] {
        let (plate, seen) = look.cover(overlay, AT, how);
        assert_eq!((plate.fills, seen), (vec![Fill::Solid(CANVAS)], 0.88));
    }
}

/// An overlay blurs nothing in any of them. Where nothing asked for less transparency, those
/// that never blur stay as they are.
#[test]
fn an_overlay_that_blurs_nothing() {
    let look = Look::new(&asks("prism", false), false).unwrap();
    for overlay in [
        Overlay::Glimmer,
        Overlay::Reverie,
        Overlay::Oasis,
        Overlay::Aura,
        Overlay::Sky,
    ] {
        let blurs = matches!(overlay, Overlay::Glimmer | Overlay::Reverie);
        let (usual, accessible) = (
            look.overlay(overlay, AT),
            look.accessible_overlay(overlay, AT),
        );
        assert_eq!(usual.0.glass.is_some(), blurs);
        assert!(accessible.0.glass.is_none());
        let seen = |fallback, tier| look.cover(overlay, AT, how(fallback, tier));
        assert_eq!(seen(None, Tier::Baseline), usual);
        for fallback in [Fallback::Opaque, Fallback::ReducedTransparency] {
            assert_eq!(seen(Some(fallback), Tier::Lite), accessible);
        }
        let without = if blurs { accessible } else { usual };
        assert_eq!(
            seen(Some(Fallback::NoBackdropFilter), Tier::Baseline),
            without
        );
        assert_eq!(seen(None, Tier::Lite), without);
    }
}

const SIZE: Size = Size {
    width: 260.0,
    height: 180.0,
    scale: 2.0,
};

struct Bench {
    device: wgpu::Device,
    queue: wgpu::Queue,
    compositor: Compositor,
}

impl Bench {
    fn new() -> Option<Self> {
        let Some((device, queue, _)) = device() else {
            println!("branches: no graphics processor here, so nothing is drawn");
            return None;
        };
        let format = wgpu::TextureFormat::Rgba8Unorm;
        Some(Self {
            compositor: Compositor::new(&device, &queue, format),
            device,
            queue,
        })
    }

    fn see(&mut self, looks: &[Look], nodes: Vec<Node>) -> (Picture, Vec<Paint>) {
        let scene = Scene::new(SIZE.width, SIZE.height, nodes);
        let paints = draw(&scene, looks, &|_| None, SIZE.scale).paints;
        self.compositor.empty();
        let drawn = self.compositor.draw(SIZE, &paints).clone();
        (read(&self.device, &self.queue, &drawn), paints)
    }
}

fn apart(a: &Picture, b: &Picture) -> f32 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let pairs = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    pairs.fold(0.0f32, |most, (a, b)| most.max((a - b).abs()))
}

fn mean(a: &Picture, b: &Picture) -> f32 {
    let pairs = a.rgb.iter().flatten().zip(b.rgb.iter().flatten());
    pairs.map(|(a, b)| (a - b).abs()).sum::<f32>() / (a.rgb.len() * 3) as f32
}

fn surface(material: Material, form: Form, tier: Tier, at: [f32; 4], inside: Vec<Node>) -> Surface {
    let [x, y, width, height] = at;
    let shape = RoundedRect::uniform(Rect::new(x, y, width, height), 16.0);
    let recipe = RecipeRef::new(material.id()).unwrap();
    Surface::new(recipe, form, how(None, tier), shape, inside).unwrap()
}

fn ground() -> Node {
    let all = [0.0, 0.0, SIZE.width, SIZE.height];
    let mut plastic = surface(
        Material::Plastic,
        Form::Nested,
        Tier::Baseline,
        all,
        Vec::new(),
    );
    plastic = plastic.in_look(LookId(0));
    plastic.into()
}

/// On bare Plastic a pane that paints the ground again is a pane that is seen through. The
/// other theme's pane shows this window's ground, and not its own.
#[test]
fn lite_paints_the_ground_that_it_is_on() {
    let Some(mut bench) = Bench::new() else {
        return;
    };
    for dark in [false, true] {
        let looks = PALETTES.map(|p| Look::new(&asks(p, false), dark).unwrap());
        for material in [Material::Frost, Material::Resin] {
            for (look, at) in [
                (0, [20.0, 20.0, 90.0, 60.0]),
                (1, [100.5, 70.3, 140.0, 90.0]),
            ] {
                let pane = |form, tier| {
                    let pane = surface(material, form, tier, at, Vec::new());
                    vec![ground(), pane.in_look(LookId(look)).into()]
                };
                let (lite, paints) = bench.see(&looks, pane(Form::Opening, Tier::Lite));
                let [_, Paint::Plate(plate)] = paints.as_slice() else {
                    panic!("{paints:?}");
                };
                assert!(plate.glass.is_none() && plate.fills.len() <= Plate::FILLS);
                let through = bench.see(&looks, pane(Form::Nested, Tier::Baseline)).0;
                // The one is laid on the ground and rounded again, and the other is not. So
                // a pixel may be 2 levels off, as on Windows' imitated graphics, but not many.
                let (far, mean) = (apart(&lite, &through), mean(&lite, &through));
                println!("branches: {material:?} {far} at the most, {mean:.3} on average");
                assert!(
                    far <= 2.0 && mean < 0.3,
                    "{material:?} {dark} {at:?}: {far}, {mean}"
                );
                let without = bench.see(&looks, vec![ground()]).0;
                assert!(apart(&lite, &without) > 10.0);
            }
        }
    }
}

/// The ground is painted once: under Frost, and under Resin that is on Plastic. Resin on
/// Frost, on Haze or on Resin shows what it is on.
#[test]
fn lite_paints_the_ground_once() {
    let looks = [Look::new(&asks("prism", false), false).unwrap()];
    let inner = |form| {
        surface(
            Material::Resin,
            form,
            Tier::Lite,
            [60.0, 50.0, 60.0, 40.0],
            Vec::new(),
        )
    };
    let fills = |outer: Material, form| {
        let opens = if matches!(outer, Material::Haze) {
            Form::Nested
        } else {
            Form::Opening
        };
        let at = [20.0, 20.0, 200.0, 140.0];
        let outer = surface(outer, opens, Tier::Lite, at, vec![inner(form).into()]);
        let scene = Scene::new(SIZE.width, SIZE.height, vec![ground(), outer.into()]);
        let paints = draw(&scene, &looks, &|_| None, SIZE.scale).paints;
        let plates = paints.iter().filter_map(|paint| match paint {
            Paint::Plate(plate) => Some(plate.fills.len()),
            _ => None,
        });
        plates.collect::<Vec<_>>()
    };
    assert_eq!(fills(Material::Frost, Form::Opening), [4, 4, 2]);
    assert_eq!(fills(Material::Haze, Form::Opening), [4, 1, 2]);
    assert_eq!(fills(Material::Resin, Form::Nested), [4, 5, 2]);
}
