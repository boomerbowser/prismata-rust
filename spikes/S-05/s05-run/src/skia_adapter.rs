//! Skia (`skia-safe` 0.158) on its CPU raster backend. Its GPU backends
//! need Skia's own GPU context sharing textures with wgpu's, which takes
//! `unsafe` native-handle interop on every backend; the library's crates
//! forbid `unsafe` (design 09 §2), so the safe route is raster and upload,
//! and that is what is measured.

use prismata_scene::geometry::{Affine, RoundedRect};
use prismata_scene::node::{Image, Sampling, Shape, TextRun};
use prismata_scene::paint::Paint;
use s05_scene::{Built, Canvas, Fonts, Rgba, rgba};
use skia_safe as sk;

fn matrix(t: Affine) -> sk::Matrix {
    let [a, b, c, d, e, f] = t.coefficients();
    sk::Matrix::new_all(a, c, e, b, d, f, 0.0, 0.0, 1.0)
}

fn rrect(r: RoundedRect) -> sk::RRect {
    let rect = r.rect();
    let [tl, tr, br, bl] = r.used_radii();
    sk::RRect::new_rect_radii(
        sk::Rect::from_xywh(rect.x(), rect.y(), rect.width(), rect.height()),
        &[
            sk::Vector::new(tl, tl),
            sk::Vector::new(tr, tr),
            sk::Vector::new(br, br),
            sk::Vector::new(bl, bl),
        ],
    )
}

fn color(c: [f32; 4]) -> sk::Color4f {
    sk::Color4f::new(c[0], c[1], c[2], c[3])
}

#[allow(
    deprecated,
    reason = "the gradient_shader API is what 0.158 documents for a linear gradient; the new module is a rename"
)]
fn sk_paint(paint: &Paint) -> sk::Paint {
    let mut p = sk::Paint::default();
    p.set_anti_alias(true);
    match paint {
        Paint::Solid(c) => {
            p.set_color4f(color(rgba(*c)), None);
        }
        Paint::Linear(l) => {
            let colors: Vec<sk::Color> = l
                .stops()
                .iter()
                .map(|s| color(rgba(s.color())).to_color())
                .collect();
            let offsets: Vec<f32> = l.stops().iter().map(|s| s.offset()).collect();
            p.set_shader(sk::gradient_shader::linear(
                (
                    sk::Point::new(l.start().x(), l.start().y()),
                    sk::Point::new(l.end().x(), l.end().y()),
                ),
                sk::gradient_shader::GradientShaderColors::Colors(&colors),
                Some(offsets.as_slice()),
                sk::TileMode::Clamp,
                None,
                None,
            ));
        }
    }
    p
}

fn sk_path(outline: &prismata_scene::node::Outline) -> sk::Path {
    use prismata_scene::node::{Outline, PathEl};
    match outline {
        Outline::Rect(r) => sk::Path::rrect(rrect(*r), None),
        Outline::Path(els) => {
            let mut b = sk::PathBuilder::new();
            for el in els {
                match *el {
                    PathEl::MoveTo(p) => {
                        b.move_to((p.x(), p.y()));
                    }
                    PathEl::LineTo(p) => {
                        b.line_to((p.x(), p.y()));
                    }
                    PathEl::QuadTo(a, p) => {
                        b.quad_to((a.x(), a.y()), (p.x(), p.y()));
                    }
                    PathEl::CubicTo(a, c, p) => {
                        b.cubic_to((a.x(), a.y()), (c.x(), c.y()), (p.x(), p.y()));
                    }
                    PathEl::Close => {
                        b.close();
                    }
                }
            }
            b.detach()
        }
    }
}

/// Typefaces and images in Skia's types.
pub struct Assets {
    typefaces: Vec<Option<sk::Typeface>>,
    images: Vec<Option<sk::Image>>,
}

impl Assets {
    /// Loads the scene's faces through Skia's font manager (on macOS that is
    /// Core Text's scaler; elsewhere FreeType) and its images.
    #[must_use]
    pub fn new(fonts: &Fonts, built: &Built) -> Self {
        let manager = sk::FontMgr::new();
        Self {
            typefaces: fonts
                .faces
                .iter()
                .map(|f| {
                    let typeface = manager.new_from_data(sk::Data::new_copy(&f.bytes), f.index)?;
                    if f.variations.is_empty() {
                        return Some(typeface);
                    }
                    let coordinates: Vec<sk::font_arguments::variation_position::Coordinate> = f
                        .variations
                        .iter()
                        .map(
                            |(tag, value)| sk::font_arguments::variation_position::Coordinate {
                                axis: sk::FourByteTag::from_chars(
                                    char::from(tag[0]),
                                    char::from(tag[1]),
                                    char::from(tag[2]),
                                    char::from(tag[3]),
                                ),
                                value: *value,
                            },
                        )
                        .collect();
                    let arguments = sk::FontArguments::new().set_variation_design_position(
                        sk::font_arguments::VariationPosition {
                            coordinates: &coordinates,
                        },
                    );
                    typeface.clone_with_arguments(&arguments)
                })
                .collect(),
            images: built
                .images
                .iter()
                .map(|i| {
                    let info = sk::ImageInfo::new(
                        (
                            i32::try_from(i.width).unwrap_or(0),
                            i32::try_from(i.height).unwrap_or(0),
                        ),
                        sk::ColorType::RGBA8888,
                        sk::AlphaType::Premul,
                        None,
                    );
                    sk::images::raster_from_data(
                        &info,
                        sk::Data::new_copy(&i.data),
                        (i.width * 4) as usize,
                    )
                })
                .collect(),
        }
    }
}

struct SkiaCanvas<'a> {
    canvas: &'a sk::Canvas,
    assets: &'a Assets,
    /// The save count to restore to for each open group.
    stack: Vec<usize>,
}

impl Canvas for SkiaCanvas<'_> {
    fn push(&mut self, transform: Affine, clip: Option<RoundedRect>, opacity: f32) {
        self.stack.push(self.canvas.save());
        self.canvas.set_matrix(&matrix(transform).into());
        if let Some(c) = clip {
            self.canvas.clip_rrect(rrect(c), None, true);
        }
        if opacity < 1.0 {
            self.canvas.save_layer_alpha_f(None, opacity);
        }
    }

    fn pop(&mut self) {
        // Restores the layer, if any, and the clip's save.
        if let Some(count) = self.stack.pop() {
            self.canvas.restore_to_count(count);
        }
    }

    fn shape(&mut self, transform: Affine, shape: &Shape) {
        self.canvas.save();
        self.canvas.set_matrix(&matrix(transform).into());
        let path = sk_path(shape.outline());
        if let Some(fill) = shape.fill() {
            self.canvas.draw_path(&path, &sk_paint(fill));
        }
        if let Some(stroke) = shape.stroke() {
            let mut p = sk_paint(stroke.paint());
            p.set_style(sk::paint::Style::Stroke);
            p.set_stroke_width(stroke.width());
            self.canvas.draw_path(&path, &p);
        }
        self.canvas.restore();
    }

    fn text(&mut self, transform: Affine, run: &TextRun) {
        let Some(Some(typeface)) = self.assets.typefaces.get(run.font().0 as usize) else {
            return;
        };
        let mut font = sk::Font::from_typeface(typeface.clone(), run.size());
        font.set_edging(sk::font::Edging::AntiAlias);
        font.set_hinting(sk::FontHinting::None);
        font.set_subpixel(true);
        font.set_linear_metrics(true);
        let ids: Vec<sk::GlyphId> = run
            .glyphs()
            .iter()
            .map(|g| u16::try_from(g.id()).unwrap_or(0))
            .collect();
        let positions: Vec<sk::Point> = run
            .glyphs()
            .iter()
            .map(|g| sk::Point::new(g.offset().x(), g.offset().y()))
            .collect();
        self.canvas.save();
        self.canvas.set_matrix(&matrix(transform).into());
        let origin = run.origin();
        self.canvas.draw_glyphs_at(
            &ids,
            positions.as_slice(),
            sk::Point::new(origin.x(), origin.y()),
            &font,
            &sk_paint(run.paint()),
        );
        self.canvas.restore();
    }

    fn image(&mut self, transform: Affine, image: &Image) {
        let Some(Some(sk_image)) = self.assets.images.get(image.image().0 as usize) else {
            return;
        };
        let dest = image.dest();
        let sampling = match image.sampling() {
            Sampling::Linear => {
                sk::SamplingOptions::new(sk::FilterMode::Linear, sk::MipmapMode::None)
            }
            Sampling::Nearest => {
                sk::SamplingOptions::new(sk::FilterMode::Nearest, sk::MipmapMode::None)
            }
        };
        let mut p = sk::Paint::default();
        p.set_alpha_f(image.opacity());
        self.canvas.save();
        self.canvas.set_matrix(&matrix(transform).into());
        self.canvas.draw_image_rect_with_sampling_options(
            sk_image,
            None,
            sk::Rect::from_xywh(dest.x(), dest.y(), dest.width(), dest.height()),
            sampling,
            &p,
        );
        self.canvas.restore();
    }
}

/// A raster surface the size of the scene.
#[must_use]
pub fn surface(width: u32, height: u32) -> Option<sk::Surface> {
    let info = sk::ImageInfo::new(
        (i32::try_from(width).ok()?, i32::try_from(height).ok()?),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Premul,
        None,
    );
    // `S05_SKIA_TEXT=neutral` turns off Skia's text contrast and gamma
    // adjustment (contrast 0, gamma 1), to test whether it is what makes
    // dark-on-light text lighter than the reference.
    let props = std::env::var("S05_SKIA_TEXT")
        .is_ok_and(|v| v == "neutral")
        .then(|| {
            sk::SurfaceProps::new_with_text_properties(
                sk::SurfacePropsFlags::default(),
                sk::PixelGeometry::Unknown,
                0.0,
                1.0,
            )
        });
    sk::surfaces::raster(&info, None, props.as_ref())
}

/// Draws the scene onto `surface`.
pub fn draw(built: &Built, assets: &Assets, surface: &mut sk::Surface) {
    let canvas = surface.canvas();
    canvas.clear(sk::Color::TRANSPARENT);
    let mut adapter = SkiaCanvas {
        canvas,
        assets,
        stack: Vec::new(),
    };
    s05_scene::walk(&built.nodes, Affine::IDENTITY, &mut adapter);
}

/// Reads the surface's pixels.
#[must_use]
pub fn pixels(surface: &mut sk::Surface) -> Rgba {
    let width = u32::try_from(surface.width()).unwrap_or(0);
    let height = u32::try_from(surface.height()).unwrap_or(0);
    let info = sk::ImageInfo::new(
        (surface.width(), surface.height()),
        sk::ColorType::RGBA8888,
        sk::AlphaType::Premul,
        None,
    );
    let mut data = vec![0_u8; (width * height * 4) as usize];
    let _ = surface.read_pixels(&info, &mut data, (width * 4) as usize, (0, 0));
    Rgba {
        width,
        height,
        data,
    }
}
