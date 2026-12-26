//! S-05's shared half: fonts, shaping, the scenes every candidate draws, the
//! exact-coverage reference for glyphs and the comparison. Throwaway (spike
//! rule): nothing here is carried into the library.
//!
//! Everything is built in physical pixels. Text is shaped once, at the
//! physical size, by Parley (the library's text stack, `prismata-text`), and
//! the same glyph runs go to every candidate, so a difference in the output
//! is the rasteriser's and not the shaper's.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::{
    FontContext, FontFamily, FontWeight, LayoutContext, PositionedLayoutItem, StyleProperty,
};
use prismata_scene::geometry::{Affine, Point, Rect, RoundedRect};
use prismata_scene::node::{
    FontId, Glyph, Group, Image, ImageId, Node, Outline, PathEl, Sampling, Shape, TextRun,
};
use prismata_scene::paint::{Color, LinearGradient, Paint, Stop, Stroke};
use skrifa::MetadataProvider;
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};

/// One face instance: a font file's bytes, its index in a collection and,
/// for a variable font, the point in its design space. Core's Manrope is
/// variable (weights 200 to 800, default 200), so a `FontId` here names an
/// instance, not a file: `TextRun` has nowhere else to carry the coordinates.
#[derive(Clone)]
pub struct Face {
    /// The file.
    pub bytes: Arc<Vec<u8>>,
    /// The face's index in the file (0 unless it is a collection).
    pub index: u32,
    /// Normalised coordinates (F2Dot14), one per axis; empty for a static face.
    pub coords: Vec<i16>,
    /// The same point in user units (`wght` 400 and so on), for renderers
    /// that take those.
    pub variations: Vec<([u8; 4], f32)>,
}

/// The faces a scene's runs name, by `FontId`.
#[derive(Clone, Default)]
pub struct Fonts {
    /// By `FontId.0`.
    pub faces: Vec<Face>,
}

impl Fonts {
    /// The face a run names.
    #[must_use]
    pub fn face(&self, id: FontId) -> Option<&Face> {
        self.faces.get(id.0 as usize)
    }
}

/// The three scripts the criterion names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Script {
    /// Manrope, core's family.
    Latin,
    /// Noto Sans Arabic.
    Arabic,
    /// Noto Sans CJK (its first face, Japanese).
    Cjk,
}

impl Script {
    /// All three.
    pub const ALL: [Script; 3] = [Script::Latin, Script::Arabic, Script::Cjk];

    /// Its name in file names and tables.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Script::Latin => "latin",
            Script::Arabic => "arabic",
            Script::Cjk => "cjk",
        }
    }

    fn family(self) -> &'static str {
        match self {
            Script::Latin => "Manrope",
            Script::Arabic => "Noto Sans Arabic",
            Script::Cjk => "Noto Sans CJK JP",
        }
    }

    /// The sample: interface text, with the shapes that show blur (thin
    /// stems, bowls, joins, dense strokes).
    #[must_use]
    pub fn sample(self) -> &'static str {
        match self {
            Script::Latin => "Handgloves 0123456789 — Settings, Wi-Fi & Bluetooth: illegible?",
            Script::Arabic => "الإعدادات والخصوصية — تم حفظ التغييرات بنجاح ١٢٣",
            Script::Cjk => "設定とプライバシー：変更を保存しました。永遠の鷹、議論、驚く",
        }
    }
}

/// The scale factors the criterion names.
pub const SCALES: [f32; 5] = [1.0, 1.25, 1.5, 1.75, 2.0];

/// The text sizes the glyph sheets use, in logical pixels: core's small
/// label size and its reading size.
pub const TEXT_SIZES: [f32; 2] = [12.0, 16.0];

/// Shapes text with Parley, from font files only (no system fonts, so every
/// machine shapes alike).
pub struct Shaper {
    fonts: FontContext,
    layout: LayoutContext<()>,
    /// Parley's (blob id, index, coordinates) to the `FontId` the scene uses.
    ids: HashMap<(u64, u32, Vec<i16>), FontId>,
    /// The faces, by `FontId`.
    pub table: Fonts,
}

impl Shaper {
    /// Loads `manrope.ttf`, `NotoSansArabic-Regular.ttf` and
    /// `NotoSansCJK-Regular.ttc` from `dir`.
    ///
    /// # Errors
    /// When a file cannot be read.
    pub fn load(dir: &Path) -> std::io::Result<Self> {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        for (file, family) in [
            // Manrope's name table calls its default instance "Manrope
            // ExtraLight"; core's @font-face calls the family Manrope.
            ("manrope.ttf", Some("Manrope")),
            // A phone's own Arabic face may stand in for the pinned one, under
            // another name; the family asked for is always this.
            ("NotoSansArabic-Regular.ttf", Some("Noto Sans Arabic")),
            ("NotoSansCJK-Regular.ttc", None),
        ] {
            let bytes = std::fs::read(dir.join(file))?;
            collection.register_fonts(
                Blob::new(Arc::new(bytes)),
                family.map(|family_name| FontInfoOverride {
                    family_name: Some(family_name),
                    ..FontInfoOverride::default()
                }),
            );
        }
        Ok(Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
            ids: HashMap::new(),
            table: Fonts::default(),
        })
    }

    fn font_id(&mut self, font: &parley::FontData, coords: Vec<i16>) -> FontId {
        let key = (font.data.id(), font.index, coords.clone());
        if let Some(id) = self.ids.get(&key) {
            return *id;
        }
        let id = FontId(u32::try_from(self.table.faces.len()).unwrap_or(u32::MAX));
        let bytes = font.data.data().to_vec();
        let variations = skrifa::FontRef::from_index(&bytes, font.index)
            .map(|f| {
                f.axes()
                    .iter()
                    .zip(&coords)
                    .map(|(axis, n)| {
                        let n = f32::from(*n) / 16384.0;
                        let user = if n >= 0.0 {
                            axis.default_value() + n * (axis.max_value() - axis.default_value())
                        } else {
                            axis.default_value() + n * (axis.default_value() - axis.min_value())
                        };
                        (axis.tag().to_be_bytes(), user)
                    })
                    .collect()
            })
            .unwrap_or_default();
        self.table.faces.push(Face {
            bytes: Arc::new(bytes),
            index: font.index,
            coords,
            variations,
        });
        self.ids.insert(key, id);
        id
    }

    /// Shapes `text` in `script` at `size` logical pixels and `scale`, on one
    /// line whose top-left is `(x, y)` in physical pixels. The baseline is
    /// put on a whole pixel, as a renderer does; glyphs keep their fractional
    /// horizontal positions (no hinting, subpixel positioning).
    pub fn line(
        &mut self,
        script: Script,
        text: &str,
        weight: f32,
        size: f32,
        scale: f32,
        x: f32,
        y: f32,
        paint: &Paint,
    ) -> Vec<TextRun> {
        let mut builder = self
            .layout
            .ranged_builder(&mut self.fonts, text, scale, true);
        builder.push_default(StyleProperty::FontFamily(FontFamily::Source(
            script.family().into(),
        )));
        builder.push_default(StyleProperty::FontSize(size));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
        let mut layout: parley::Layout<()> = builder.build(text);
        layout.break_all_lines(None);
        let mut runs = Vec::new();
        let mut shaped = Vec::new();
        for line in layout.lines() {
            for item in line.items() {
                if let PositionedLayoutItem::GlyphRun(run) = item {
                    let baseline = (y + run.baseline()).round();
                    let glyphs: Vec<Glyph> = run
                        .positioned_glyphs()
                        .map(|g| Glyph::new(g.id, Point::new(g.x, g.y - run.baseline())))
                        .collect();
                    shaped.push((
                        run.run().font().clone(),
                        run.run().font_size(),
                        run.run()
                            .normalized_coords()
                            .iter()
                            .map(|c| c.to_bits())
                            .collect::<Vec<i16>>(),
                        baseline,
                        glyphs,
                    ));
                }
            }
        }
        for (font, font_size, coords, baseline, glyphs) in shaped {
            let id = self.font_id(&font, coords);
            let width = glyphs.last().map_or(0.0, |g| g.offset().x() + font_size);
            runs.push(TextRun::new(
                id,
                font_size,
                Point::new(x, baseline),
                Rect::new(x, baseline - font_size, width, font_size * 1.4),
                paint.clone(),
                glyphs,
                text.to_owned(),
            ));
        }
        runs
    }
}

/// An RGBA image, 8 bits a channel, premultiplied.
#[derive(Clone)]
pub struct Rgba {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Rows top to bottom.
    pub data: Vec<u8>,
}

impl Rgba {
    /// Writes it as a PNG (un-premultiplied, which for opaque images is the
    /// same bytes).
    ///
    /// # Errors
    /// When the file cannot be written.
    pub fn write_png(&self, path: &Path) -> std::io::Result<()> {
        let file = std::io::BufWriter::new(std::fs::File::create(path)?);
        let mut encoder = png::Encoder::new(file, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(std::io::Error::other)?;
        writer
            .write_image_data(&self.data)
            .map_err(std::io::Error::other)
    }

    /// Reads an 8-bit RGBA PNG.
    ///
    /// # Errors
    /// When the file cannot be read or is not 8-bit RGBA.
    pub fn read_png(path: &Path) -> std::io::Result<Self> {
        let decoder = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path)?));
        let mut reader = decoder.read_info().map_err(std::io::Error::other)?;
        let mut data = vec![0; reader.output_buffer_size().unwrap_or(0)];
        let info = reader
            .next_frame(&mut data)
            .map_err(std::io::Error::other)?;
        data.truncate(info.buffer_size());
        Ok(Self {
            width: info.width,
            height: info.height,
            data,
        })
    }

    /// The red channel of pixel `(x, y)`.
    #[must_use]
    pub fn red(&self, x: u32, y: u32) -> u8 {
        let i = ((y * self.width + x) * 4) as usize;
        self.data.get(i).copied().unwrap_or(0)
    }
}

/// A scene: nodes in physical pixels, the images they name and the faces
/// their runs name.
pub struct Built {
    /// Width in physical pixels.
    pub width: u32,
    /// Height in physical pixels.
    pub height: u32,
    /// The root nodes, drawn in order.
    pub nodes: Vec<Node>,
    /// By `ImageId.0`.
    pub images: Vec<Rgba>,
}

fn solid(r: f32, g: f32, b: f32, a: f32) -> Paint {
    Paint::Solid(Color::new(r, g, b, a))
}

fn rect_node(rect: Rect, radius: f32, paint: Paint, stroke: Option<Stroke>) -> Node {
    Shape::new(
        Outline::Rect(RoundedRect::uniform(rect, radius)),
        Some(paint),
        stroke,
    )
    .into()
}

/// A glyph sheet: black text on white, each line one script at one size, at
/// `scale`. This is what glyph quality is measured on.
pub fn glyph_sheet(shaper: &mut Shaper, script: Script, scale: f32) -> Built {
    let width = (980.0 * scale).ceil();
    let line_height = 30.0 * scale;
    let lines = TEXT_SIZES.len() * 2;
    let height = (line_height * lines as f32 + 10.0 * scale).ceil();
    let black = solid(0.0, 0.0, 0.0, 1.0);
    let mut nodes = vec![rect_node(
        Rect::new(0.0, 0.0, width, height),
        0.0,
        solid(1.0, 1.0, 1.0, 1.0),
        None,
    )];
    let mut y = 4.0 * scale;
    for size in TEXT_SIZES {
        // The same line twice, the second shifted by a third of a pixel, so
        // the result does not hang on one subpixel phase.
        for shift in [0.0, 1.0 / 3.0] {
            for run in shaper.line(
                script,
                script.sample(),
                400.0,
                size,
                scale,
                8.0 * scale + shift,
                y,
                &black,
            ) {
                nodes.push(run.into());
            }
            y += line_height;
        }
    }
    Built {
        width: width as u32,
        height: height as u32,
        nodes,
        images: Vec::new(),
    }
}

/// A photograph-like test image: smooth gradients and a fine checker, so
/// both filtering and blending show.
#[must_use]
pub fn test_image(size: u32) -> Rgba {
    let mut data = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let u = x as f32 / size as f32;
            let v = y as f32 / size as f32;
            let checker = if (x / 8 + y / 8) % 2 == 0 { 1.0 } else { 0.85 };
            let r = (255.0 * u * checker) as u8;
            let g = (255.0 * v * checker) as u8;
            let b = (255.0 * (1.0 - u * v) * checker) as u8;
            data.extend_from_slice(&[r, g, b, 255]);
        }
    }
    Rgba {
        width: size,
        height: size,
        data,
    }
}

/// An icon-like path: a gear-ish ring of cubic curves and a check mark,
/// `24 × 24` logical pixels at `(x, y)`, scaled.
fn icon(x: f32, y: f32, s: f32) -> Vec<PathEl> {
    let p = |px: f32, py: f32| Point::new((x + px) * s, (y + py) * s);
    let mut els = Vec::new();
    // A circle from four cubic quarter-arcs (κ = 0.5523 of the radius).
    let (cx, cy, r) = (12.0, 12.0, 9.0);
    let k = r * 0.552_284_8;
    els.push(PathEl::MoveTo(p(cx + r, cy)));
    els.push(PathEl::CubicTo(
        p(cx + r, cy + k),
        p(cx + k, cy + r),
        p(cx, cy + r),
    ));
    els.push(PathEl::CubicTo(
        p(cx - k, cy + r),
        p(cx - r, cy + k),
        p(cx - r, cy),
    ));
    els.push(PathEl::CubicTo(
        p(cx - r, cy - k),
        p(cx - k, cy - r),
        p(cx, cy - r),
    ));
    els.push(PathEl::CubicTo(
        p(cx + k, cy - r),
        p(cx + r, cy - k),
        p(cx + r, cy),
    ));
    els.push(PathEl::Close);
    // A hole, wound the other way.
    let r = 6.5;
    let k = r * 0.552_284_8;
    els.push(PathEl::MoveTo(p(cx + r, cy)));
    els.push(PathEl::CubicTo(
        p(cx + r, cy - k),
        p(cx + k, cy - r),
        p(cx, cy - r),
    ));
    els.push(PathEl::CubicTo(
        p(cx - k, cy - r),
        p(cx - r, cy - k),
        p(cx - r, cy),
    ));
    els.push(PathEl::CubicTo(
        p(cx - r, cy + k),
        p(cx - k, cy + r),
        p(cx, cy + r),
    ));
    els.push(PathEl::CubicTo(
        p(cx + k, cy + r),
        p(cx + r, cy + k),
        p(cx + r, cy),
    ));
    els.push(PathEl::Close);
    // A check mark through it.
    els.push(PathEl::MoveTo(p(7.0, 12.5)));
    els.push(PathEl::LineTo(p(10.5, 16.0)));
    els.push(PathEl::QuadTo(p(14.0, 9.0), p(18.0, 7.5)));
    els.push(PathEl::LineTo(p(18.5, 9.0)));
    els.push(PathEl::QuadTo(p(14.5, 11.0), p(10.5, 18.5)));
    els.push(PathEl::LineTo(p(6.0, 14.0)));
    els.push(PathEl::Close);
    els
}

/// The reference scene for frame time: a dense application screen, 1280 ×
/// 800 logical pixels at `scale`. Forty cards in a clipped, scrolled list
/// (rounded rectangles, a hairline stroke, a gradient bar, an icon, a title
/// and two lines of body text), a sidebar in three scripts, images drawn
/// scaled with both filters, and a translucent overlay group.
pub fn reference_scene(shaper: &mut Shaper, scale: f32) -> Built {
    let s = scale;
    let width = (1280.0 * s).round();
    let height = (800.0 * s).round();
    let ink = solid(0.11, 0.12, 0.14, 1.0);
    let quiet = solid(0.36, 0.38, 0.42, 1.0);
    let mut nodes = vec![rect_node(
        Rect::new(0.0, 0.0, width, height),
        0.0,
        solid(0.95, 0.95, 0.96, 1.0),
        None,
    )];

    // Sidebar: navigation in three scripts.
    let mut sidebar = vec![rect_node(
        Rect::new(0.0, 0.0, 260.0 * s, height),
        0.0,
        solid(0.98, 0.98, 0.99, 1.0),
        Some(Stroke::new(1.0 * s, solid(0.0, 0.0, 0.0, 0.08))),
    )];
    let items = [
        (Script::Latin, "Inbox"),
        (Script::Latin, "Drafts and templates"),
        (Script::Arabic, "الإعدادات"),
        (Script::Arabic, "الخصوصية والأمان"),
        (Script::Cjk, "設定"),
        (Script::Cjk, "通知とサウンド"),
        (Script::Latin, "Accessibility"),
        (Script::Latin, "Archive"),
    ];
    for (i, (script, label)) in items.iter().enumerate() {
        let y = 24.0 + 44.0 * i as f32;
        sidebar.push(Shape::new(Outline::Path(icon(16.0, y, s)), Some(quiet.clone()), None).into());
        for run in shaper.line(*script, label, 400.0, 15.0, s, 52.0 * s, y * s, &ink) {
            sidebar.push(run.into());
        }
    }
    nodes.extend(sidebar);

    // The list: forty cards in a clipped region, scrolled by 37.5 logical
    // pixels so cards are cut at the clip.
    let mut cards = Vec::new();
    for i in 0..40 {
        let column = (i % 2) as f32;
        let row = (i / 2) as f32;
        let x = 284.0 + column * 488.0;
        let y = 24.0 + row * 132.0 - 37.5;
        let card = Rect::new(x * s, y * s, 464.0 * s, 116.0 * s);
        cards.push(rect_node(
            card,
            14.0 * s,
            solid(1.0, 1.0, 1.0, 1.0),
            Some(Stroke::new(1.0 * s, solid(0.0, 0.0, 0.0, 0.1))),
        ));
        let bar = Rect::new((x + 16.0) * s, (y + 96.0) * s, 432.0 * s, 6.0 * s);
        cards.push(rect_node(
            bar,
            3.0 * s,
            Paint::Linear(LinearGradient::new(
                Point::new(bar.x(), 0.0),
                Point::new(bar.right(), 0.0),
                vec![
                    Stop::new(0.0, Color::new(0.33, 0.42, 0.95, 1.0)),
                    Stop::new(0.6, Color::new(0.62, 0.35, 0.9, 1.0)),
                    Stop::new(1.0, Color::new(0.95, 0.45, 0.55, 1.0)),
                ],
            )),
            None,
        ));
        cards.push(
            Shape::new(
                Outline::Path(icon(x + 16.0, y + 16.0, s)),
                Some(ink.clone()),
                None,
            )
            .into(),
        );
        let title = format!("Project {i}: quarterly review");
        for run in shaper.line(
            Script::Latin,
            &title,
            650.0,
            16.0,
            s,
            (x + 52.0) * s,
            (y + 16.0) * s,
            &ink,
        ) {
            cards.push(run.into());
        }
        for (k, body) in [
            "Notes from the last meeting, with the figures attached.",
            "Shared with five people · edited 3 minutes ago",
        ]
        .iter()
        .enumerate()
        {
            for run in shaper.line(
                Script::Latin,
                body,
                400.0,
                13.0,
                s,
                (x + 52.0) * s,
                (y + 44.0 + 22.0 * k as f32) * s,
                &quiet,
            ) {
                cards.push(run.into());
            }
        }
    }
    nodes.push(
        Group::new(
            Affine::IDENTITY,
            Some(RoundedRect::uniform(
                Rect::new(272.0 * s, 0.0, width - 272.0 * s, height - 120.0 * s),
                0.0,
            )),
            1.0,
            cards,
        )
        .into(),
    );

    // Images: one 256 × 256 image drawn at three sizes and both filters.
    let image = ImageId(0);
    let mut footer = vec![rect_node(
        Rect::new(272.0 * s, height - 112.0 * s, width - 280.0 * s, 104.0 * s),
        16.0 * s,
        solid(1.0, 1.0, 1.0, 1.0),
        None,
    )];
    for (k, (side, sampling)) in [
        (88.0, Sampling::Linear),
        (64.0, Sampling::Linear),
        (88.0, Sampling::Nearest),
        (40.0, Sampling::Linear),
    ]
    .iter()
    .enumerate()
    {
        let x = 288.0 + 110.0 * k as f32;
        footer.push(
            Image::new(
                image,
                Rect::new(x * s, height - 104.0 * s, side * s, side * s),
                *sampling,
                1.0,
            )
            .into(),
        );
    }
    nodes.extend(footer);

    // A translucent overlay group: a toast with text, at 90% opacity.
    let toast = Rect::new(width - 420.0 * s, height - 200.0 * s, 380.0 * s, 64.0 * s);
    let mut overlay = vec![rect_node(toast, 999.0, solid(0.12, 0.13, 0.16, 1.0), None)];
    for run in shaper.line(
        Script::Latin,
        "Saved. Your changes are synced.",
        650.0,
        15.0,
        s,
        toast.x() + 24.0 * s,
        toast.y() + 22.0 * s,
        &solid(1.0, 1.0, 1.0, 1.0),
    ) {
        overlay.push(run.into());
    }
    nodes.push(Group::new(Affine::IDENTITY, None, 0.9, overlay).into());

    Built {
        width: width as u32,
        height: height as u32,
        nodes,
        images: vec![test_image(256)],
    }
}

/// What a candidate's adapter implements. `walk` calls it in paint order
/// with every transform already composed to the viewport.
pub trait Canvas {
    /// Opens a group: its clip (a rounded rectangle under `transform`) and
    /// its opacity apply to everything until `pop`.
    fn push(&mut self, transform: Affine, clip: Option<RoundedRect>, opacity: f32);
    /// Closes the innermost group.
    fn pop(&mut self);
    /// Fills and strokes a shape.
    fn shape(&mut self, transform: Affine, shape: &Shape);
    /// Draws a run of glyphs.
    fn text(&mut self, transform: Affine, run: &TextRun);
    /// Draws an image into its destination rectangle.
    fn image(&mut self, transform: Affine, image: &Image);
}

/// Walks `nodes` in paint order. Groups with neither a clip nor an opacity
/// below one open no layer.
pub fn walk(nodes: &[Node], transform: Affine, canvas: &mut impl Canvas) {
    for node in nodes {
        match node {
            Node::Group(group) => {
                let inner = transform.then_after(group.transform());
                let layer = group.clip().is_some() || group.opacity() < 1.0;
                if layer {
                    canvas.push(inner, group.clip(), group.opacity());
                }
                walk(group.children(), inner, canvas);
                if layer {
                    canvas.pop();
                }
            }
            // Materials are the compositor's; the content on them is drawn.
            Node::Surface(surface) => walk(surface.children(), transform, canvas),
            Node::Shape(shape) => canvas.shape(transform, shape),
            Node::Text(run) => canvas.text(transform, run),
            Node::Image(image) => canvas.image(transform, image),
            Node::External(_) | Node::Hit(_) => {}
        }
    }
}

/// A scene transform as kurbo's.
#[must_use]
pub fn affine(t: Affine) -> kurbo::Affine {
    kurbo::Affine::new(t.coefficients().map(f64::from))
}

/// A rounded rectangle as kurbo's, with the radii CSS would use.
#[must_use]
pub fn rounded(r: RoundedRect) -> kurbo::RoundedRect {
    let rect = r.rect();
    let [tl, tr, br, bl] = r.used_radii().map(f64::from);
    kurbo::RoundedRect::from_rect(
        kurbo::Rect::new(
            f64::from(rect.x()),
            f64::from(rect.y()),
            f64::from(rect.right()),
            f64::from(rect.bottom()),
        ),
        kurbo::RoundedRectRadii::new(tl, tr, br, bl),
    )
}

/// An outline as a kurbo path.
#[must_use]
pub fn path(outline: &Outline) -> kurbo::BezPath {
    use kurbo::Shape as _;
    match outline {
        Outline::Rect(r) => rounded(*r).to_path(0.01),
        Outline::Path(els) => {
            let pt = |p: Point| kurbo::Point::new(f64::from(p.x()), f64::from(p.y()));
            let mut path = kurbo::BezPath::new();
            for el in els {
                match *el {
                    PathEl::MoveTo(p) => path.move_to(pt(p)),
                    PathEl::LineTo(p) => path.line_to(pt(p)),
                    PathEl::QuadTo(a, b) => path.quad_to(pt(a), pt(b)),
                    PathEl::CubicTo(a, b, c) => path.curve_to(pt(a), pt(b), pt(c)),
                    PathEl::Close => path.close_path(),
                }
            }
            path
        }
    }
}

/// A colour as straight-alpha floats.
#[must_use]
pub fn rgba(c: Color) -> [f32; 4] {
    c.channels()
}

// ---------------------------------------------------------------------------
// The exact-coverage reference.

/// Samples per pixel along each axis for the reference: 16 × 16 = 256, so
/// its coverage is within 1/256 of the exact area, finer than one 8-bit step.
pub const SUPERSAMPLE: u32 = 16;

struct Pen {
    path: kurbo::BezPath,
    x: f64,
    y: f64,
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path
            .move_to((self.x + f64::from(x), self.y - f64::from(y)));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path
            .line_to((self.x + f64::from(x), self.y - f64::from(y)));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to(
            (self.x + f64::from(cx0), self.y - f64::from(cy0)),
            (self.x + f64::from(x), self.y - f64::from(y)),
        );
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.path.curve_to(
            (self.x + f64::from(cx0), self.y - f64::from(cy0)),
            (self.x + f64::from(cx1), self.y - f64::from(cy1)),
            (self.x + f64::from(x), self.y - f64::from(y)),
        );
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// A glyph's unhinted outline at its place, in pixels, y down.
#[must_use]
pub fn glyph_path(face: &Face, size: f32, origin: Point, glyph: Glyph) -> Option<kurbo::BezPath> {
    let font = skrifa::FontRef::from_index(&face.bytes, face.index).ok()?;
    let outline = font
        .outline_glyphs()
        .get(skrifa::GlyphId::new(glyph.id()))?;
    let mut pen = Pen {
        path: kurbo::BezPath::new(),
        x: f64::from(origin.x() + glyph.offset().x()),
        y: f64::from(origin.y() + glyph.offset().y()),
    };
    let coords: Vec<skrifa::instance::NormalizedCoord> = face
        .coords
        .iter()
        .map(|c| skrifa::instance::NormalizedCoord::from_bits(*c))
        .collect();
    outline
        .draw(
            DrawSettings::unhinted(Size::new(size), LocationRef::new(&coords)),
            &mut pen,
        )
        .ok()?;
    Some(pen.path)
}

/// Coverage of `path` (non-zero) per pixel of a `width × height` grid, by
/// 256 point samples a pixel. Independent of every candidate: it shares only
/// the font's outline with them.
#[must_use]
pub fn coverage(path: &kurbo::BezPath, width: u32, height: u32) -> HashMap<(u32, u32), f32> {
    use kurbo::Shape as _;
    // Flatten to segments, finely (a hundredth of a pixel).
    let mut segments: Vec<(kurbo::Point, kurbo::Point)> = Vec::new();
    let mut start = kurbo::Point::ZERO;
    let mut last = kurbo::Point::ZERO;
    kurbo::flatten(path.iter(), flatten_tolerance(), |el| match el {
        kurbo::PathEl::MoveTo(p) => {
            if last != start {
                segments.push((last, start));
            }
            start = p;
            last = p;
        }
        kurbo::PathEl::LineTo(p) => {
            segments.push((last, p));
            last = p;
        }
        kurbo::PathEl::ClosePath => {
            if last != start {
                segments.push((last, start));
            }
            last = start;
        }
        _ => {}
    });
    if last != start {
        segments.push((last, start));
    }
    let bounds = path.bounding_box();
    let n = f64::from(SUPERSAMPLE);
    let y0 = (bounds.y0 * n).floor().max(0.0) as i64;
    let y1 = (bounds.y1 * n).ceil().min(f64::from(height) * n) as i64;
    let mut counts: HashMap<(u32, u32), u32> = HashMap::new();
    let mut crossings: Vec<(f64, i32)> = Vec::new();
    for sy in y0..y1 {
        let y = (sy as f64 + 0.5) / n;
        crossings.clear();
        for (a, b) in &segments {
            let (lo, hi, dir) = if a.y < b.y { (a, b, 1) } else { (b, a, -1) };
            if y >= lo.y && y < hi.y {
                let t = (y - lo.y) / (hi.y - lo.y);
                crossings.push((lo.x + t * (hi.x - lo.x), dir));
            }
        }
        crossings.sort_by(|p, q| p.0.total_cmp(&q.0));
        let mut winding = 0;
        for pair in crossings.windows(2) {
            winding += pair[0].1;
            if winding != 0 {
                // Samples at (sx + 0.5) / n inside [pair0.x, pair1.x).
                let first = ((pair[0].0 * n) - 0.5).ceil().max(0.0) as i64;
                let last = ((pair[1].0 * n) - 0.5).ceil().min(f64::from(width) * n) as i64;
                for sx in first..last {
                    let key = (
                        (sx / i64::from(SUPERSAMPLE)) as u32,
                        (sy / i64::from(SUPERSAMPLE)) as u32,
                    );
                    *counts.entry(key).or_insert(0) += 1;
                }
            }
        }
    }
    let total = (SUPERSAMPLE * SUPERSAMPLE) as f32;
    counts
        .into_iter()
        .map(|(k, c)| (k, c as f32 / total))
        .collect()
}

/// A calibration sheet: black rectangles and discs at fractional positions
/// on white, no text, so the reference can be checked against renderers on
/// shapes whose coverage no one disputes.
#[must_use]
pub fn calibration() -> Built {
    let mut nodes = vec![rect_node(
        Rect::new(0.0, 0.0, 256.0, 96.0),
        0.0,
        solid(1.0, 1.0, 1.0, 1.0),
        None,
    )];
    for i in 0..8 {
        let f = i as f32 / 8.0;
        nodes.push(rect_node(
            Rect::new(4.0 + 30.0 * i as f32 + f, 4.0 + f, 20.0 + f, 1.0 + f),
            0.0,
            solid(0.0, 0.0, 0.0, 1.0),
            None,
        ));
        nodes.push(rect_node(
            Rect::new(4.0 + 30.0 * i as f32 + f, 20.0 + f / 3.0, 24.0, 24.0),
            999.0,
            solid(0.0, 0.0, 0.0, 1.0),
            None,
        ));
        nodes.push(rect_node(
            Rect::new(4.0 + 30.0 * i as f32 + f, 60.0, 1.0 + f, 30.0),
            0.0,
            solid(0.0, 0.0, 0.0, 1.0),
            None,
        ));
    }
    Built {
        width: 256,
        height: 96,
        nodes,
        images: Vec::new(),
    }
}

/// The reference image of a sheet: white, with each glyph (and each black
/// shape after the first, the background) laid over it in black,
/// source-over, in encoded sRGB (as browsers composite).
#[must_use]
pub fn reference(built: &Built, fonts: &Fonts) -> Rgba {
    let mut value = vec![1.0_f32; (built.width * built.height) as usize];
    for node in built.nodes.iter().skip(1) {
        if let Node::Shape(shape) = node {
            for ((x, y), c) in coverage(&path(shape.outline()), built.width, built.height) {
                if let Some(v) = value.get_mut((y * built.width + x) as usize) {
                    *v *= 1.0 - c;
                }
            }
            continue;
        }
        let Node::Text(run) = node else { continue };
        let Some(face) = fonts.face(run.font()) else {
            continue;
        };
        for glyph in run.glyphs() {
            let Some(path) = glyph_path(face, run.size(), run.origin(), *glyph) else {
                continue;
            };
            for ((x, y), c) in coverage(&path, built.width, built.height) {
                if let Some(v) = value.get_mut((y * built.width + x) as usize) {
                    *v *= 1.0 - c;
                }
            }
        }
    }
    let mut data = Vec::with_capacity(value.len() * 4);
    for v in value {
        let g = (v * 255.0).round() as u8;
        data.extend_from_slice(&[g, g, g, 255]);
    }
    Rgba {
        width: built.width,
        height: built.height,
        data,
    }
}

/// How a glyph sheet compares with the reference, over the pixels either
/// one inks.
#[derive(Debug, Clone, Copy, Default)]
pub struct Agreement {
    /// Mean absolute difference, in 8-bit levels.
    pub mean: f64,
    /// The 99th percentile of the absolute difference, in levels.
    pub p99: u8,
    /// The share of inked pixels that differ by more than 32 levels.
    pub far: f64,
    /// Total ink (darkness) over the reference's: above 1 is bolder.
    pub ink: f64,
    /// Partly covered pixels over the reference's: above 1 is softer edges,
    /// which is what blur looks like.
    pub soft: f64,
}

/// Compares `out` with `reference` on the red channel.
#[must_use]
pub fn compare(out: &Rgba, reference: &Rgba) -> Agreement {
    let mut diffs = Vec::new();
    let (mut ink_out, mut ink_ref) = (0.0_f64, 0.0_f64);
    let (mut soft_out, mut soft_ref) = (0_u64, 0_u64);
    for y in 0..reference.height.min(out.height) {
        for x in 0..reference.width.min(out.width) {
            let a = out.red(x, y);
            let b = reference.red(x, y);
            if a == 255 && b == 255 {
                continue;
            }
            diffs.push(a.abs_diff(b));
            ink_out += f64::from(255 - a);
            ink_ref += f64::from(255 - b);
            soft_out += u64::from((1..=254).contains(&a));
            soft_ref += u64::from((1..=254).contains(&b));
        }
    }
    if diffs.is_empty() {
        return Agreement::default();
    }
    let n = diffs.len() as f64;
    let mean = diffs.iter().map(|d| f64::from(*d)).sum::<f64>() / n;
    let far = diffs.iter().filter(|d| **d > 32).count() as f64 / n;
    diffs.sort_unstable();
    let p99 = diffs[((n * 0.99) as usize).min(diffs.len() - 1)];
    Agreement {
        mean,
        p99,
        far,
        ink: ink_out / ink_ref.max(1.0),
        soft: soft_out as f64 / (soft_ref.max(1)) as f64,
    }
}

/// A magnified crop of up to three images side by side, nearest-neighbour,
/// for the findings' figures.
#[must_use]
pub fn crop_strip(images: &[&Rgba], x: u32, y: u32, w: u32, h: u32, zoom: u32) -> Rgba {
    let gap = 4;
    let width = images.len() as u32 * (w * zoom + gap);
    let height = h * zoom;
    let mut data = vec![255_u8; (width * height * 4) as usize];
    for (k, image) in images.iter().enumerate() {
        for oy in 0..height {
            for ox in 0..w * zoom {
                let sx = x + ox / zoom;
                let sy = y + oy / zoom;
                if sx >= image.width || sy >= image.height {
                    continue;
                }
                let si = ((sy * image.width + sx) * 4) as usize;
                let dx = k as u32 * (w * zoom + gap) + ox;
                let di = ((oy * width + dx) * 4) as usize;
                if let (Some(src), Some(dst)) =
                    (image.data.get(si..si + 4), data.get_mut(di..di + 4))
                {
                    dst.copy_from_slice(src);
                }
            }
        }
    }
    Rgba {
        width,
        height,
        data,
    }
}

/// The reference's flattening tolerance: a hundredth of a pixel, or
/// `$S05_REF_TOL` (used once, to show how much of a candidate's difference
/// its own flattening tolerance explains).
fn flatten_tolerance() -> f64 {
    std::env::var("S05_REF_TOL")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.01)
}
