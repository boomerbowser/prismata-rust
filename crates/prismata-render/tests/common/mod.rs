//! The baseline's boards, as `tools/boards.mjs` writes them: what the builder that
//! draws them in Sketch asks for, shape by shape.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "lengths and colours"
)]

use prismata_core::generated::flat::PALETTES;
use prismata_core::preferences::{Overlay, PaletteChoice, Preferences};
use prismata_render::content::Content;
use prismata_render::look::{Look, Material};
use prismata_render::plate::{Bend, Clip, Fill, Glass, Ink, Paint, Plate, Rect, Rim, Shadow, Stop};
use prismata_text::{Block, Fonts, Room, Setting, Step, Style, Type, Weight, Wrap};
use serde_json::Value;

/// Words of a board, as its builder sets them.
pub(crate) struct Words {
    pub(crate) text: String,
    pub(crate) rect: Rect,
    /// The size, the line and the space between letters, in points; then the weight.
    pub(crate) set: [f32; 4],
    pub(crate) centred: bool,
    pub(crate) ink: Ink,
}

/// One shape of a board.
pub(crate) struct Shape {
    pub(crate) name: String,
    pub(crate) plate: Plate,
    pub(crate) opacity: f32,
    /// It is words, or the loader's arc, which waits for that component.
    pub(crate) left_out: bool,
    pub(crate) words: Option<Words>,
}

pub(crate) struct Board {
    pub(crate) name: String,
    pub(crate) size: [f32; 2],
    pub(crate) shapes: Vec<Shape>,
}

fn number(v: &Value) -> f32 {
    v.as_f64().unwrap_or(0.0) as f32
}

fn four(v: &Value) -> [f32; 4] {
    std::array::from_fn(|i| number(&v[i]))
}

fn rect(v: &Value) -> Rect {
    let [x, y, width, height] = four(v);
    Rect::new(x, y, width, height)
}

fn clip(v: &Value) -> Clip {
    Clip {
        rect: rect(&v["rect"]),
        radius: number(&v["radius"]),
    }
}

fn stops(v: &Value) -> Vec<Stop> {
    let all = v["stops"].as_array().expect("stops");
    let all = all.iter().map(|s| Stop {
        at: number(&s["at"]),
        ink: four(&s["colour"]),
    });
    all.collect()
}

fn shape(v: &Value) -> Shape {
    let rect = rect(&v["rect"]);
    let mut out = Shape {
        name: v["name"].as_str().unwrap_or("text").to_owned(),
        plate: Plate {
            rect,
            ..Plate::default()
        },
        opacity: 1.0,
        left_out: v["op"] == "text",
        words: None,
    };
    if out.left_out {
        let text = v["text"].as_str().expect("words").to_owned();
        out.words = (!text.is_empty()).then(|| Words {
            text,
            rect,
            set: ["size", "line", "kerning", "weight"].map(|part| number(&v[part])),
            centred: v["align"] == "center",
            ink: four(&v["colour"]),
        });
        if !v["clip"].is_null() {
            out.plate.clip = Some(clip(&v["clip"]));
        }
        return out;
    }
    out.opacity = number(&v["opacity"]);
    let plate = &mut out.plate;
    plate.radius = number(&v["radius"]);
    plate.feather = number(&v["feather"]);
    for fill in v["fills"].as_array().expect("fills") {
        let [fx, fy] = [number(&fill["from"][0]), number(&fill["from"][1])];
        let [tx, ty] = [number(&fill["to"][0]), number(&fill["to"][1])];
        match fill["kind"].as_str().expect("a kind") {
            "solid" => plate.fills.push(Fill::Solid(four(&fill["colour"]))),
            "grain" => plate.grain = out.opacity,
            "linear" => plate.fills.push(Fill::Linear {
                from: [fx, fy],
                to: [tx, ty],
                stops: stops(fill),
            }),
            "radial" => {
                let across = tx - fx;
                let down = number(&fill["aspect"]) * across * rect.width / rect.height;
                plate.fills.push(Fill::Radial {
                    at: [fx, fy],
                    reach: [across, down],
                    stops: stops(fill),
                });
            }
            other => panic!("a fill that is {other}"),
        }
    }
    if plate.grain > 0.0 {
        out.opacity = 1.0;
    }
    for s in v["shadows"].as_array().expect("shadows") {
        plate.shadows.push(Shadow {
            inner: s["inner"] == true,
            x: number(&s["x"]),
            y: number(&s["y"]),
            sigma: number(&s["sigma"]),
            spread: number(&s["spread"]),
            ink: four(&s["colour"]),
        });
    }
    if !v["border"].is_null() {
        plate.rim = Some(Rim {
            width: number(&v["border"]["width"]),
            ink: four(&v["border"]["colour"]),
        });
    }
    let glass = &v["glass"];
    if !glass.is_null() {
        let [strength, band, falloff, softness] = four(&glass["bend"]);
        plate.glass = Some(Glass {
            sigma: number(&glass["sigma"]),
            saturation: number(&glass["saturation"]),
            brightness: number(&glass["brightness"]),
            bend: Bend {
                strength,
                band,
                falloff,
                softness,
            },
        });
    }
    if !v["clip"].is_null() {
        plate.clip = Some(clip(&v["clip"]));
    }
    out
}

/// The boards of a file.
pub(crate) fn boards(path: &std::path::Path) -> Vec<Board> {
    let text = std::fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let all: Value = serde_json::from_slice(&text).expect("the boards are JSON");
    let all = all.as_array().expect("a list of boards").iter();
    all.map(|b| Board {
        name: b["name"].as_str().expect("a name").to_owned(),
        size: [number(&b["size"][0]), number(&b["size"][1])],
        shapes: b["ops"]
            .as_array()
            .expect("shapes")
            .iter()
            .map(shape)
            .collect(),
    })
    .collect()
}

impl Words {
    /// The library's own style for them. Every one of them has to have one.
    pub(crate) fn style(&self) -> Style {
        let [size, line, kerning, weight] = self.set;
        let near = |a: f32, b: f32| (a - b).abs() < 0.01;
        // Told by what the library makes of each step, so that a step which is not the
        // baseline's has no words of it.
        let made = |step| Style::new(Type::of(step), &Setting::default());
        let step = [
            (Step::Heading, -0.6),
            (Step::Body, 0.0),
            (Step::Label, 0.0),
            (Step::Caption, 0.0),
        ]
        .into_iter()
        .find(|(step, tracking)| {
            let made = made(*step);
            let same = near(made.size() as f32, size) && near(made.line() as f32, line);
            same && near(*tracking, kerning)
        });
        let weights = [
            Weight::Body,
            Weight::Subheading,
            Weight::Heading,
            Weight::Label,
        ];
        let heavy = weights.into_iter().find(|w| near(w.value() as f32, weight));
        let (Some(step), Some(heavy)) = (step, heavy) else {
            panic!("no step of the library is {:?}: {}", self.set, self.text);
        };
        let kind = Type {
            weight: Some(heavy),
            wrap: if self.lines() == 1 {
                Wrap::Never
            } else {
                Wrap::Fill
            },
            ..Type::of(step.0)
        };
        let style = Style::new(kind, &Setting::default());
        assert!(
            near(style.size() as f32, size),
            "{} and not {size}",
            style.size()
        );
        style
    }

    /// How many lines the baseline gives them room for.
    pub(crate) fn lines(&self) -> usize {
        (self.rect.height / self.set[1]).round() as usize
    }

    pub(crate) fn block(&self, fonts: &Fonts) -> Block {
        fonts.block(
            &self.text,
            &self.style(),
            Room::Within(self.rect.width.into()),
        )
    }

    /// As the library draws them.
    pub(crate) fn content(&self, fonts: &Fonts, scale: f32) -> Content {
        let block = self.block(fonts);
        let spare = f64::from(self.rect.width) - block.width();
        let across = if self.centred { spare / 2.0 } else { 0.0 };
        let at = (f64::from(self.rect.x) + across, f64::from(self.rect.y));
        let mut content = Content::default();
        content.write(fonts, fonts.runs(&block, at, scale.into()), self.ink);
        content
    }
}

impl Shape {
    /// As it is painted.
    pub(crate) fn paint(&self, plate: Plate) -> Paint {
        if self.opacity < 1.0 {
            return Paint::Group {
                opacity: self.opacity,
                of: vec![plate.into()],
            };
        }
        plate.into()
    }
}

/// How far two plates are apart, in words, where they are apart at all. An eighth-bit
/// step of a colour is as near as the builder's own files are.
#[allow(clippy::too_many_lines, reason = "one step for each part of a plate")]
pub(crate) fn differs(ours: &Plate, theirs: &Plate) -> Vec<String> {
    let mut all = Vec::new();
    let mut say = |what: &str, a: String, b: String| all.push(format!("{what}: {a} and not {b}"));
    let near = |a: f32, b: f32, by: f32| (a - b).abs() <= by;
    let inks = |a: Ink, b: Ink| a.iter().zip(b).all(|(a, b)| near(*a, b, 0.0021));
    if !near(ours.radius, theirs.radius, 0.01) {
        say("radius", ours.radius.to_string(), theirs.radius.to_string());
    }
    if !near(ours.feather, theirs.feather, 0.001) {
        say(
            "feather",
            ours.feather.to_string(),
            theirs.feather.to_string(),
        );
    }
    if ours.fills.len() == theirs.fills.len() {
        for (a, b) in ours.fills.iter().zip(&theirs.fills) {
            let line = |f: &Fill| match f {
                Fill::Solid(_) => [0.0; 4],
                Fill::Linear { from, to, .. } => [from[0], from[1], to[0], to[1]],
                Fill::Radial { at, reach, .. } => [at[0], at[1], reach[0], reach[1]],
            };
            let colours = |f: &Fill| match f {
                Fill::Solid(ink) => vec![(0.0, *ink)],
                Fill::Linear { stops, .. } | Fill::Radial { stops, .. } => {
                    stops.iter().map(|s| (s.at, s.ink)).collect()
                }
            };
            let same = line(a).iter().zip(line(b)).all(|(a, b)| near(*a, b, 0.001));
            // The builder ends a light with nothing twice.
            let both = colours(a).into_iter().zip(colours(b));
            let same = same
                && both
                    .into_iter()
                    .all(|(a, b)| near(a.0, b.0, 0.001) && inks(a.1, b.1));
            if !same {
                say("fill", format!("{a:?}"), format!("{b:?}"));
            }
        }
    } else {
        say(
            "fills",
            ours.fills.len().to_string(),
            theirs.fills.len().to_string(),
        );
    }
    let sorted = |p: &Plate| {
        // Inner and outer ones do not lie on each other, so only each kind's own
        // order counts.
        let (inner, outer): (Vec<_>, Vec<_>) = p.shadows.iter().copied().partition(|s| s.inner);
        [outer, inner].concat()
    };
    let (a, b) = (sorted(ours), sorted(theirs));
    let same = a.len() == b.len()
        && a.iter().zip(&b).all(|(a, b)| {
            a.inner == b.inner
                && near(a.x, b.x, 0.001)
                && near(a.y, b.y, 0.001)
                && near(a.sigma, b.sigma, 0.001)
                && near(a.spread, b.spread, 0.001)
                && inks(a.ink, b.ink)
        });
    if !same {
        say("shadows", format!("{a:#?}"), format!("{b:#?}"));
    }
    let same = match (ours.rim, theirs.rim) {
        (Some(a), Some(b)) => near(a.width, b.width, 0.001) && inks(a.ink, b.ink),
        (a, b) => a.is_none() && b.is_none(),
    };
    if !same {
        say(
            "rim",
            format!("{:?}", ours.rim),
            format!("{:?}", theirs.rim),
        );
    }
    let same = match (ours.glass, theirs.glass) {
        (Some(a), Some(b)) => {
            let parts = |g: Glass| {
                let b = g.bend;
                [
                    g.sigma,
                    g.saturation,
                    g.brightness,
                    b.strength,
                    b.band,
                    b.falloff,
                    b.softness,
                ]
            };
            parts(a)
                .iter()
                .zip(parts(b))
                .all(|(a, b)| near(*a, b, 0.001))
        }
        (a, b) => a.is_none() && b.is_none(),
    };
    if !same {
        say(
            "glass",
            format!("{:?}", ours.glass),
            format!("{:?}", theirs.glass),
        );
    }
    all
}

/// The library's own plate for each shape that is one of its materials or overlays,
/// and how much of it is seen. Nothing for a shape that is a part of a control.
pub(crate) fn ours(board: &Board) -> Vec<Option<(Plate, f32)>> {
    let materials = [
        ("Plastic", Material::Plastic),
        ("Frost", Material::Frost),
        ("Resin", Material::Resin),
        ("Haze", Material::Haze),
        ("Stone", Material::Stone),
    ];
    let overlays = [
        ("Glimmer", Overlay::Glimmer),
        ("Reverie", Overlay::Reverie),
        ("Oasis", Overlay::Oasis),
        ("Aura", Overlay::Aura),
        ("Sky", Overlay::Sky),
    ];
    let dark = board.name.contains("dark");
    let look = |palette: &str| {
        let preferences = Preferences {
            palette: PaletteChoice::Named(palette.to_owned()),
            ..Preferences::defaults()
        };
        Look::new(&preferences, dark).expect("core has all of it")
    };
    let accessible = board.name.contains("accessible");
    // One board has a ground for each palette, which is known by its canvas.
    let looks: Vec<Look> = PALETTES.iter().map(|p| look(p.key)).collect();
    let mut now = look(PALETTES[0].key);
    // What comes after an overlay is the dialog's.
    let mut over = false;
    let mut all = Vec::new();
    for shape in &board.shapes {
        let (rect, radius) = (shape.plate.rect, shape.plate.radius);
        let material = materials.iter().find(|m| m.0 == shape.name).map(|m| m.1);
        let overlay = overlays.iter().find(|o| shape.name.starts_with(o.0));
        if board.name.contains("palettes") && material == Some(Material::Plastic) {
            let canvas = |plate: &Plate| match plate.fills.first() {
                Some(Fill::Solid(ink)) => ink.map(|part| (part * 255.0).round() as u8),
                _ => [0; 4],
            };
            let is = |l: &&Look| {
                canvas(&l.plate(Material::Plastic, rect, radius)) == canvas(&shape.plate)
            };
            now = looks
                .iter()
                .find(is)
                .expect("a palette with its canvas")
                .clone();
        }
        over |= overlay.is_some();
        all.push(match (material, overlay) {
            // On a board without glass the materials are the fallback's, which are not
            // drawn yet.
            (Some(m), _) if accessible && m != Material::Plastic => None,
            (Some(Material::Resin), _) if over => Some((now.dialog(rect, radius), 1.0)),
            (Some(m), _) => Some((now.plate(m, rect, radius), 1.0)),
            (None, Some((_, o))) if accessible => Some(now.accessible_overlay(*o, rect)),
            (None, Some((_, o))) => Some(now.overlay(*o, rect)),
            (None, None) => None,
        });
    }
    all
}
