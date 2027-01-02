//! `verify-materials`: every material draws its recipe's layers and all four
//! fallbacks through Prismata's own path on each backend in reach; and each
//! reviewed native mapping passes design 02 §11.3's automatic checks.
#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::float_cmp,
    clippy::print_stdout,
    clippy::too_many_lines,
    clippy::similar_names,
    reason = "a test: it may panic, says what it saw, and compares exact numbers"
)]

use prismata_core::assets::REGISTERS;
use prismata_core::fidelity::Tier;
use prismata_core::generated::flat::PALETTES;
use prismata_core::js::JsValue;
use prismata_core::palette::{FLOOR_NON_TEXT, FLOOR_TEXT, contrast};
use prismata_core::preferences::{AtmosphereStyle, PaletteChoice, Preferences};
use prismata_core::resolver::resolve;
use prismata_core::surfaces::{Fallback, SurfaceRecipe};
use prismata_render::compositor::Size;
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Fill, Ink, Paint, Plate, Rect};
use prismata_render::software::Software;
use prismata_scene::surface::RecipeRef;

mod gpu;

use gpu::{Picture, device, read};

const WORN: [&str; 6] = ["plastic", "frost", "resin", "haze", "stone", "dialog"];
const CANVAS: Ink = [0.0, 0.0, 0.0, 1.0];
const TEXT: Ink = [1.0, 1.0, 0.0, 1.0];
const SIZE: Size = Size {
    width: 160.0,
    height: 120.0,
    scale: 1.0,
};
const PANE: Rect = Rect::new(20.0, 20.0, 120.0, 80.0);
const RADIUS: f32 = 16.0;

fn preferences(palette: &str) -> Preferences {
    Preferences {
        palette: PaletteChoice::Named(palette.to_owned()),
        ..Preferences::defaults()
    }
}

#[derive(Debug, Clone, Copy)]
struct Rgba {
    r: f64,
    g: f64,
    b: f64,
    a: f64,
}

fn parse_colour(text: &str) -> Rgba {
    let text = text.trim();
    if let Some(hex) = text.strip_prefix('#') {
        let byte =
            |at: usize| f64::from(u8::from_str_radix(&hex[at..at + 2], 16).expect("a hex colour"));
        return Rgba {
            r: byte(0),
            g: byte(2),
            b: byte(4),
            a: 1.0,
        };
    }
    let inside = text
        .strip_prefix("rgba(")
        .or_else(|| text.strip_prefix("rgb("))
        .expect("a colour core wrote")
        .trim_end_matches(')');
    let parts: Vec<f64> = inside
        .split(',')
        .map(|part| part.trim().parse().expect("a number"))
        .collect();
    Rgba {
        r: parts[0],
        g: parts[1],
        b: parts[2],
        a: parts.get(3).copied().unwrap_or(1.0),
    }
}

fn token_ink(colour: Rgba) -> Ink {
    [
        (colour.r / 255.0) as f32,
        (colour.g / 255.0) as f32,
        (colour.b / 255.0) as f32,
        colour.a as f32,
    ]
}

fn token(prefs: &Preferences, dark: bool, name: &str) -> String {
    let mode = JsValue::String(if dark { "dark" } else { "light" }.to_owned());
    let all = resolve(&prefs.to_js(), &mode).expect("core resolves");
    let (_, value) = all
        .iter()
        .find(|(key, _)| key == name)
        .unwrap_or_else(|| panic!("no token {name}"));
    value.as_str().expect("a string token").to_owned()
}

fn over(colour: Rgba, backdrop: [u8; 3]) -> String {
    let mix = |channel: f64, under: u8| {
        let v = channel * colour.a + f64::from(under) * (1.0 - colour.a);
        u8::try_from(v.round() as i64).expect("a channel")
    };
    format!(
        "#{:02X}{:02X}{:02X}",
        mix(colour.r, backdrop[0]),
        mix(colour.g, backdrop[1]),
        mix(colour.b, backdrop[2])
    )
}

fn contrast_over(fg: &str, fill: &Rgba, backdrop: [u8; 3]) -> f64 {
    let bg = over(*fill, backdrop);
    contrast(&JsValue::String(fg.to_owned()), &JsValue::String(bg)).expect("two hex colours")
}

fn same_ink(a: Ink, b: Ink) -> bool {
    (0..4).all(|i| (a[i] - b[i]).abs() < 1.0e-6)
}

fn fills_are(fills: &[Fill], expected: Ink) -> bool {
    match fills {
        [Fill::Solid(ink)] => same_ink(*ink, expected),
        _ => false,
    }
}

fn material_of(id: &str) -> Option<Material> {
    Material::ALL.into_iter().find(|m| m.id() == id)
}

fn base_plate(look: &Look, id: &str) -> Plate {
    match material_of(id) {
        Some(material) => look.plate(material, PANE, RADIUS),
        None => look.dialog(PANE, RADIUS),
    }
}

/// The fields a recipe gives its material through Prismata's own path.
fn check_layers(id: &str, recipe: SurfaceRecipe, plate: &Plate, look: &Look) -> Result<(), String> {
    let expected = base_plate(look, id);
    if *plate != expected {
        return Err(format!(
            "{id}: wear does not equal the material's own plate"
        ));
    }
    if recipe.blur().is_some() != plate.glass.is_some() {
        return Err(format!("{id}: blur and glass differ"));
    }
    let rim_declared = recipe.rim().is_some_and(|rim| rim.contains("var(--pr-"));
    if plate.rim.is_some() != rim_declared {
        return Err(format!(
            "{id}: rim declared={rim_declared}, plate={:?}",
            plate.rim
        ));
    }
    let layer_shadow = recipe
        .layers()
        .iter()
        .any(|(_, says)| says.get("box-shadow").is_some_and(|s| s != "none"));
    let shadow_declared = recipe.shadow().is_some_and(|s| s != "none") || layer_shadow;
    if plate.shadows.is_empty() == shadow_declared {
        return Err(format!(
            "{id}: shadow declared={shadow_declared}, plate has {}",
            plate.shadows.len()
        ));
    }
    // A dialog is the Resin plate its overlay carries; its Haze sits on the
    // overlay's content, not on this plate.
    if id != "dialog" && (plate.feather > 0.0) != recipe.feather().is_some() {
        return Err(format!(
            "{id}: feather={} recipe={:?}",
            plate.feather,
            recipe.feather()
        ));
    }
    let grain_declared = recipe.layers().iter().any(|(_, says)| {
        says.get("background-image")
            .is_some_and(|image| image.contains("grain"))
    });
    if (plate.grain > 0.0) != grain_declared {
        return Err(format!(
            "{id}: grain={} declared={grain_declared}",
            plate.grain
        ));
    }
    if plate.fills.is_empty() {
        return Err(format!("{id}: no fills"));
    }
    let resin = id == "resin" || id == "dialog";
    if resin {
        let own = &plate.shadows[plate.shadows.len().saturating_sub(2)..];
        if own.len() != 2 || own.iter().any(|shadow| !shadow.inner) {
            return Err(format!("{id}: Resin's inner light is missing"));
        }
        if plate.fills.len() < 2 {
            return Err(format!("{id}: Resin's sheen is missing"));
        }
    }
    Ok(())
}

/// `plate` is what core's branch for `fallback` says the surface is.
fn branch_is_honoured(
    id: &str,
    recipe: SurfaceRecipe,
    look: &Look,
    plate: &Plate,
    fallback: Fallback,
    palette: &str,
    dark: bool,
) -> Result<(), String> {
    let Some(branch) = recipe.fallback(fallback) else {
        if *plate != base_plate(look, id) {
            return Err(format!(
                "{id} {fallback:?}: a null branch changed the plate"
            ));
        }
        return Ok(());
    };
    let says = branch.declarations();
    if says.get("background") == Some("Canvas") {
        let width = look
            .wear(
                RecipeRef::new("frost").expect("frost"),
                (PANE, RADIUS),
                prismata_scene::surface::Resolution::default(),
                None,
            )
            .and_then(|p| p.rim.map(|r| r.width))
            .expect("a rim width");
        let rim = plate
            .rim
            .ok_or_else(|| format!("{id} {fallback:?}: no rim"))?;
        if !fills_are(&plate.fills, CANVAS)
            || !same_ink(rim.ink, TEXT)
            || rim.width != width
            || plate.glass.is_some()
            || !plate.shadows.is_empty()
            || plate.feather != 0.0
            || plate.grain != 0.0
        {
            return Err(format!(
                "{id} {fallback:?}: the contrast branch is not drawn"
            ));
        }
        return Ok(());
    }
    if (branch.removes_backdrop() || says.get("background").is_some()) && plate.glass.is_some() {
        return Err(format!("{id} {fallback:?}: glass kept"));
    }
    let prefs = preferences(palette);
    let value_of = |name: &str| -> Result<&'static str, String> {
        match name {
            "var(--pr-surface)" => Ok("--pr-surface"),
            "var(--pr-outline)" => Ok("--pr-outline"),
            other => Err(format!("{id} {fallback:?}: unknown token {other}")),
        }
    };
    if let Some(background) = says.get("background") {
        let name = value_of(background)?;
        let ink = token_ink(parse_colour(&token(&prefs, dark, name)));
        if !fills_are(&plate.fills, ink) {
            return Err(format!("{id} {fallback:?}: fill is not {background}"));
        }
    }
    if let Some(border) = says.get("border-color") {
        let name = value_of(border)?;
        let ink = token_ink(parse_colour(&token(&prefs, dark, name)));
        let rim = plate
            .rim
            .ok_or_else(|| format!("{id} {fallback:?}: no rim"))?;
        if !same_ink(rim.ink, ink) {
            return Err(format!("{id} {fallback:?}: rim is not {border}"));
        }
    } else {
        let base = base_plate(look, id);
        if plate.rim != base.rim {
            return Err(format!(
                "{id} {fallback:?}: rim changed without a declaration"
            ));
        }
    }
    for (layer, layer_says) in branch.layers().iter() {
        if layer == "::backdrop" {
            continue;
        }
        if layer_says.get("display") == Some("none") {
            match layer {
                "::before" => {
                    if plate.grain != 0.0 {
                        return Err(format!("{id} {fallback:?}: ::before hidden but grain kept"));
                    }
                }
                "::after" => {
                    let base = base_plate(look, id);
                    let own = if id == "resin" || id == "dialog" {
                        2
                    } else {
                        0
                    };
                    let kept = base.shadows.len().saturating_sub(own);
                    if plate.shadows != base.shadows[..kept] {
                        return Err(format!("{id} {fallback:?}: ::after hidden but light kept"));
                    }
                }
                other => return Err(format!("{id} {fallback:?}: unknown hidden layer {other}")),
            }
        }
        if let Some(background) = layer_says.get("background") {
            let name = value_of(background)?;
            let ink = token_ink(parse_colour(&token(&prefs, dark, name)));
            if !fills_are(&plate.fills, ink) {
                return Err(format!("{id} {fallback:?}: layer fill is not {background}"));
            }
        }
        if layer_says.get("filter") == Some("none") && plate.feather != 0.0 {
            return Err(format!("{id} {fallback:?}: filter none but feather kept"));
        }
    }
    Ok(())
}

/// The branch core declares for `fallback` is the plate `wear` returns.
fn check_fallback(
    id: &str,
    recipe: SurfaceRecipe,
    look: &Look,
    fallback: Fallback,
    palette: &str,
    dark: bool,
) -> Result<(), String> {
    let how = prismata_scene::surface::Resolution::new(
        Some(fallback),
        Tier::Baseline,
        AtmosphereStyle::Aurora,
    );
    let recipe_ref = RecipeRef::new(id).expect("a recipe");
    let plate = look
        .wear(recipe_ref, (PANE, RADIUS), how, None)
        .expect("a material plate");
    branch_is_honoured(id, recipe, look, &plate, fallback, palette, dark)
}

fn draw_software(look: &Look, plate: &Plate) -> Vec<u8> {
    let all = Rect::new(0.0, 0.0, SIZE.width, SIZE.height);
    let ground = Paint::Plate(look.plate(Material::Plastic, all, 0.0));
    let mut software = Software::default();
    let bytes = software
        .draw(SIZE, &[ground, Paint::Plate(plate.clone())])
        .to_vec();
    assert_eq!(software.trouble(), None);
    bytes
}

/// The capture review's measure: the mean over 4 pt cells, more than 10 pt
/// inside the pane, of the difference in the worst channel, in levels of 255.
fn order_measure(a: &[u8], b: &[u8], width: usize) -> f64 {
    let left = (PANE.x + 10.0) as usize;
    let top = (PANE.y + 10.0) as usize;
    let right = (PANE.x + PANE.width - 10.0) as usize;
    let foot = (PANE.y + PANE.height - 10.0) as usize;
    let mut total = 0.0;
    let mut cells = 0;
    let mut y = top;
    while y + 4 <= foot {
        let mut x = left;
        while x + 4 <= right {
            let mut worst = 0.0f64;
            for channel in 0..3 {
                let mut sum_a = 0.0;
                let mut sum_b = 0.0;
                for py in y..y + 4 {
                    for px in x..x + 4 {
                        let at = (py * width + px) * 4 + channel;
                        sum_a += f64::from(a[at]);
                        sum_b += f64::from(b[at]);
                    }
                }
                worst = worst.max(((sum_a - sum_b) / 16.0).abs());
            }
            total += worst;
            cells += 1;
            x += 4;
        }
        y += 4;
    }
    total / f64::from(cells)
}

/// Automatic check of design 02 §11.3 for one reviewed mapping: foreground
/// clarity over black and white, order among Plastic, Frost and Resin, and
/// fallbacks honoured.
fn check_native_mapping(file: &str, material: &str) -> Result<(), String> {
    for palette in PALETTES.iter().map(|p| p.key) {
        let prefs = preferences(palette);
        for dark in [false, true] {
            // Foreground clarity: text clears the text floor and the outline
            // the non-text floor over black and white, measured in Haze's fill.
            let haze = parse_colour(&token(&prefs, dark, "--pr-haze-fill"));
            let text = token(&prefs, dark, "--pr-text");
            let outline = token(&prefs, dark, "--pr-outline");
            for (name, backdrop) in [("black", [0u8; 3]), ("white", [255u8; 3])] {
                let text_ratio = contrast_over(&text, &haze, backdrop);
                let outline_ratio = contrast_over(&outline, &haze, backdrop);
                if text_ratio < FLOOR_TEXT || outline_ratio < FLOOR_NON_TEXT {
                    return Err(format!(
                        "{file} {material} {palette} {dark} over {name}: text {text_ratio:.2}, outline {outline_ratio:.2}"
                    ));
                }
            }
            // Order: the capture review's measure keeps Plastic, Frost and
            // Resin visibly distinct from one another.
            let look = Look::new(&prefs, dark).expect("a look");
            let image = |id: &str| draw_software(&look, &base_plate(&look, id));
            let plastic = image("plastic");
            let frost = image("frost");
            let resin = image("resin");
            let width = SIZE.width as usize;
            for (a, b, pair) in [
                (&plastic, &frost, "plastic/frost"),
                (&plastic, &resin, "plastic/resin"),
                (&frost, &resin, "frost/resin"),
            ] {
                let measure = order_measure(a, b, width);
                if measure <= 1.0 {
                    return Err(format!(
                        "{file} {material} {palette} {dark}: {pair} too near: {measure:.2}"
                    ));
                }
            }
            // Fallbacks honoured: the mapping's recipe shows core's branch.
            let recipe_ref = RecipeRef::new(material).expect("a recipe");
            let recipe = recipe_ref.recipe();
            let look = Look::new(&prefs, dark)
                .expect("a look")
                .in_contrast(CANVAS, TEXT);
            for fallback in [
                Fallback::ReducedTransparency,
                Fallback::ForcedColors,
                Fallback::Opaque,
            ] {
                check_fallback(material, recipe, &look, fallback, palette, dark)
                    .map_err(|why| format!("{file}: {why}"))?;
            }
        }
    }
    Ok(())
}

fn check_native_registers() -> Result<usize, String> {
    let mut reviewed = 0;
    for (file, text) in REGISTERS {
        let json: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("{file}: {e}"))?;
        let materials = json
            .get("materials")
            .and_then(serde_json::Value::as_object)
            .ok_or_else(|| format!("{file}: no materials"))?;
        for name in ["plastic", "frost", "resin", "haze", "stone"] {
            if !materials.contains_key(name) {
                return Err(format!("{file}: no material {name}"));
            }
        }
        for (name, record) in materials {
            let technique = record
                .get("technique")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| format!("{file}: {name} has no technique"))?;
            if technique == "native" || technique == "native-adjusted" {
                let reviewed_for = record
                    .get("reviewedFor")
                    .and_then(serde_json::Value::as_str)
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| format!("{file}: {name} has no reviewed version"))?;
                let _ = reviewed_for;
                check_native_mapping(file, name)?;
                reviewed += 1;
            }
        }
    }
    if reviewed == 0 {
        return Err("no reviewed native mapping in core's registers".to_owned());
    }
    Ok(reviewed)
}

/// Every material, every recipe layer and all four fallbacks, through
/// Prismata's own path on the software renderer, over every palette and mode.
fn check_prismata_path() -> Result<usize, String> {
    let mut checked = 0;
    for palette in PALETTES.iter().map(|p| p.key) {
        let prefs = preferences(palette);
        for dark in [false, true] {
            let look = Look::new(&prefs, dark)
                .map_err(|e| format!("{palette} {dark}: {e}"))?
                .in_contrast(CANVAS, TEXT);
            for id in WORN {
                let recipe_ref = RecipeRef::new(id).expect("a recipe");
                let recipe = recipe_ref.recipe();
                let base = look
                    .wear(
                        recipe_ref,
                        (PANE, RADIUS),
                        prismata_scene::surface::Resolution::default(),
                        None,
                    )
                    .ok_or_else(|| format!("{palette} {dark} {id}: no plate"))?;
                check_layers(id, recipe, &base, &look)?;
                let base_image = draw_software(&look, &base);
                if base_image.len() != (SIZE.width * SIZE.height * 4.0) as usize {
                    return Err(format!("{palette} {dark} {id}: a short picture"));
                }
                for fallback in Fallback::ALL {
                    check_fallback(id, recipe, &look, fallback, palette, dark)?;
                    let how = prismata_scene::surface::Resolution::new(
                        Some(fallback),
                        Tier::Baseline,
                        AtmosphereStyle::Aurora,
                    );
                    let plate = look
                        .wear(recipe_ref, (PANE, RADIUS), how, None)
                        .expect("a plate");
                    let image = draw_software(&look, &plate);
                    if recipe.fallback(fallback).is_some() && image == base_image {
                        return Err(format!(
                            "{palette} {dark} {id} {fallback:?}: fallback drew the base picture"
                        ));
                    }
                    checked += 1;
                }
            }
        }
    }
    Ok(checked)
}

fn picture_diff(a: &Picture, b: &Picture) -> f32 {
    assert_eq!((a.width, a.height), (b.width, b.height));
    let mut far = 0.0f32;
    for (a, b) in a.rgb.iter().zip(&b.rgb) {
        for channel in 0..3 {
            far = far.max((a[channel] - b[channel]).abs());
        }
    }
    far
}

fn check_gpu() -> Result<usize, String> {
    let Some((device, queue, _name)) = device() else {
        println!("materials: no graphics processor here, so nothing is drawn on it");
        return Ok(0);
    };
    let format = prismata_render::wgpu::TextureFormat::Rgba8Unorm;
    let mut compositor = prismata_render::compositor::Compositor::new(&device, &queue, format);
    let mut checked = 0;
    for palette in ["prism", "ember"] {
        for dark in [false, true] {
            let look = Look::new(&preferences(palette), dark)
                .map_err(|e| format!("{palette}: {e}"))?
                .in_contrast(CANVAS, TEXT);
            let ground_recipe = RecipeRef::new("plastic").expect("plastic");
            let ground_shape = prismata_scene::geometry::RoundedRect::uniform(
                prismata_scene::geometry::Rect::new(0.0, 0.0, SIZE.width, SIZE.height),
                0.0,
            );
            let ground_node: prismata_scene::node::Node = prismata_scene::node::Surface::new(
                ground_recipe,
                prismata_scene::surface::Form::Nested,
                prismata_scene::surface::Resolution::default(),
                ground_shape,
                Vec::new(),
            )
            .expect("ground")
            .in_look(prismata_scene::surface::LookId(0))
            .into();
            for id in WORN {
                let recipe_ref = RecipeRef::new(id).expect("a recipe");
                let recipe = recipe_ref.recipe();
                let shape = prismata_scene::geometry::RoundedRect::uniform(
                    prismata_scene::geometry::Rect::new(PANE.x, PANE.y, PANE.width, PANE.height),
                    RADIUS,
                );
                let mut base: Option<Picture> = None;
                for fallback in [None]
                    .into_iter()
                    .chain(Fallback::ALL.into_iter().map(Some))
                {
                    let resolution = prismata_scene::surface::Resolution::new(
                        fallback,
                        Tier::Baseline,
                        AtmosphereStyle::Aurora,
                    );
                    let pane = prismata_scene::node::Surface::new(
                        recipe_ref,
                        prismata_scene::surface::Form::Nested,
                        resolution,
                        shape,
                        Vec::new(),
                    )
                    .map_err(|e| format!("{id} {fallback:?}: {e}"))?
                    .in_look(prismata_scene::surface::LookId(0));
                    let scene = prismata_scene::Scene::new(
                        SIZE.width,
                        SIZE.height,
                        vec![ground_node.clone(), pane.into()],
                    );
                    let paints = prismata_render::picture::draw(
                        &scene,
                        std::slice::from_ref(&look),
                        &|_| None,
                        SIZE.scale,
                    )
                    .paints;
                    compositor.empty();
                    let drawn = compositor.draw(SIZE, &paints).clone();
                    let picture = read(&device, &queue, &drawn);
                    if picture.width != SIZE.width as usize
                        || picture.height != SIZE.height as usize
                    {
                        return Err(format!("{palette} {dark} {id} {fallback:?}: no picture"));
                    }
                    match (fallback, &base) {
                        (None, _) => base = Some(picture),
                        (Some(which), Some(base)) => {
                            if recipe.fallback(which).is_some()
                                && picture_diff(base, &picture) <= 0.5
                            {
                                return Err(format!(
                                    "{palette} {dark} {id} {which:?}: fallback drew the base picture"
                                ));
                            }
                        }
                        (Some(_), None) => return Err("no base picture".to_owned()),
                    }
                    checked += 1;
                }
            }
        }
    }
    Ok(checked)
}

#[test]
fn verify_materials() {
    let prismata =
        check_prismata_path().expect("the Prismata path draws every recipe and fallback");
    let native = check_native_registers().expect("every reviewed native mapping passes");
    let gpu = check_gpu().expect("the graphics processor draws every material and fallback");
    // Planted: a plate that is not its recipe's layers, and a fallback that
    // does nothing, are both found.
    let look = Look::new(&preferences("prism"), false)
        .expect("a look")
        .in_contrast(CANVAS, TEXT);
    let recipe_ref = RecipeRef::new("frost").expect("frost");
    let recipe = recipe_ref.recipe();
    let wrong = look.plate(Material::Haze, PANE, RADIUS);
    assert!(
        check_layers("frost", recipe, &wrong, &look).is_err(),
        "a planted plate without its layers was not found"
    );
    let base = base_plate(&look, "frost");
    assert!(
        branch_is_honoured(
            "frost",
            recipe,
            &look,
            &base,
            Fallback::Opaque,
            "prism",
            false
        )
        .is_err(),
        "a planted fallback that did nothing was not found"
    );
    println!(
        "verify-materials: {prismata} recipe fallbacks through Prismata's own path, {native} reviewed native mappings pass, {gpu} graphics-processor pictures"
    );
}
