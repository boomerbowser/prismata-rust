//! Vello (0.12): the compute-shader renderer. Draws into a wgpu storage
//! texture the caller owns.

use std::sync::Arc;

use prismata_scene::geometry::{Affine, RoundedRect};
use prismata_scene::node::{Image, Sampling, Shape, TextRun};
use prismata_scene::paint::Paint;
use s05_scene::{Built, Canvas, Fonts, affine, path, rgba, rounded, walk};
use vello::kurbo;
use vello::peniko::{self, Blob, Fill};

/// Turns a scene paint into a Vello brush, with `opacity` folded in.
fn brush(paint: &Paint, opacity: f32) -> peniko::Brush {
    match paint {
        Paint::Solid(c) => {
            let [r, g, b, a] = rgba(*c);
            peniko::Brush::Solid(peniko::Color::new([r, g, b, a * opacity]))
        }
        Paint::Linear(l) => {
            let stops: Vec<peniko::ColorStop> = l
                .stops()
                .iter()
                .map(|s| {
                    let [r, g, b, a] = rgba(s.color());
                    peniko::ColorStop::from((
                        s.offset(),
                        peniko::Color::new([r, g, b, a * opacity]),
                    ))
                })
                .collect();
            peniko::Brush::Gradient(
                peniko::Gradient::new_linear(
                    (f64::from(l.start().x()), f64::from(l.start().y())),
                    (f64::from(l.end().x()), f64::from(l.end().y())),
                )
                .with_stops(stops.as_slice()),
            )
        }
    }
}

struct Encoder<'a> {
    scene: &'a mut vello::Scene,
    fonts: &'a [peniko::FontData],
    coords: &'a [Vec<i16>],
    images: &'a [peniko::ImageData],
}

impl Canvas for Encoder<'_> {
    fn push(&mut self, transform: Affine, clip: Option<RoundedRect>, opacity: f32) {
        use kurbo::Shape as _;
        let clip = clip.map_or_else(
            || kurbo::Rect::new(-1e6, -1e6, 1e6, 1e6).to_path(0.1),
            |c| rounded(c).to_path(0.1),
        );
        self.scene.push_layer(
            Fill::NonZero,
            peniko::BlendMode::default(),
            opacity,
            affine(transform),
            &clip,
        );
    }

    fn pop(&mut self) {
        self.scene.pop_layer();
    }

    fn shape(&mut self, transform: Affine, shape: &Shape) {
        let p = path(shape.outline());
        let t = affine(transform);
        if let Some(fill) = shape.fill() {
            self.scene
                .fill(Fill::NonZero, t, &brush(fill, 1.0), None, &p);
        }
        if let Some(stroke) = shape.stroke() {
            self.scene.stroke(
                &kurbo::Stroke::new(f64::from(stroke.width())),
                t,
                &brush(stroke.paint(), 1.0),
                None,
                &p,
            );
        }
    }

    fn text(&mut self, transform: Affine, run: &TextRun) {
        let Some(font) = self.fonts.get(run.font().0 as usize) else {
            return;
        };
        let origin = run.origin();
        self.scene
            .draw_glyphs(font)
            .transform(affine(transform).pre_translate(kurbo::Vec2::new(
                f64::from(origin.x()),
                f64::from(origin.y()),
            )))
            .font_size(run.size())
            .hint(false)
            .normalized_coords(
                self.coords
                    .get(run.font().0 as usize)
                    .map_or(&[][..], Vec::as_slice),
            )
            .brush(&brush(run.paint(), 1.0))
            .draw(
                Fill::NonZero,
                run.glyphs().iter().map(|g| vello::Glyph {
                    id: g.id(),
                    x: g.offset().x(),
                    y: g.offset().y(),
                }),
            );
    }

    fn image(&mut self, transform: Affine, image: &Image) {
        let Some(data) = self.images.get(image.image().0 as usize) else {
            return;
        };
        let dest = image.dest();
        let quality = match image.sampling() {
            Sampling::Linear => peniko::ImageQuality::Medium,
            Sampling::Nearest => peniko::ImageQuality::Low,
        };
        let brush = peniko::ImageBrush::new(data.clone())
            .with_quality(quality)
            .with_alpha(image.opacity());
        let t = affine(transform)
            * kurbo::Affine::translate((f64::from(dest.x()), f64::from(dest.y())))
            * kurbo::Affine::scale_non_uniform(
                f64::from(dest.width()) / f64::from(data.width),
                f64::from(dest.height()) / f64::from(data.height),
            );
        self.scene.draw_image(&brush, t);
    }
}

/// Vello's resources for a scene: fonts and images in its own types.
pub struct Assets {
    fonts: Vec<peniko::FontData>,
    coords: Vec<Vec<i16>>,
    images: Vec<peniko::ImageData>,
}

impl Assets {
    /// Wraps the scene's fonts and images.
    #[must_use]
    pub fn new(fonts: &Fonts, built: &Built) -> Self {
        Self {
            fonts: fonts
                .faces
                .iter()
                .map(|f| peniko::FontData::new(Blob::new(Arc::new(f.bytes.to_vec())), f.index))
                .collect(),
            coords: fonts.faces.iter().map(|f| f.coords.clone()).collect(),
            images: built
                .images
                .iter()
                .map(|i| peniko::ImageData {
                    data: Blob::new(Arc::new(i.data.clone())),
                    format: peniko::ImageFormat::Rgba8,
                    alpha_type: peniko::ImageAlphaType::AlphaPremultiplied,
                    width: i.width,
                    height: i.height,
                })
                .collect(),
        }
    }
}

/// Encodes the scene (CPU work).
pub fn encode(built: &Built, assets: &Assets, scene: &mut vello::Scene) {
    scene.reset();
    let mut encoder = Encoder {
        scene,
        fonts: &assets.fonts,
        coords: &assets.coords,
        images: &assets.images,
    };
    walk(&built.nodes, Affine::IDENTITY, &mut encoder);
}

/// The renderer on `device`, or why there is none.
///
/// # Errors
/// When Vello cannot create its pipelines (for instance, no compute shaders).
pub fn renderer(device: &wgpu::Device) -> Result<vello::Renderer, String> {
    vello::Renderer::new(
        device,
        vello::RendererOptions {
            use_cpu: false,
            antialiasing_support: vello::AaSupport::area_only(),
            num_init_threads: std::num::NonZeroUsize::new(1),
            pipeline_cache: None,
        },
    )
    .map_err(|e| e.to_string())
}

/// Renders an encoded scene into `view` (a storage texture).
///
/// # Errors
/// When Vello reports one.
pub fn render(
    renderer: &mut vello::Renderer,
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    scene: &vello::Scene,
    view: &wgpu::TextureView,
    width: u32,
    height: u32,
) -> Result<(), String> {
    renderer
        .render_to_texture(
            device,
            queue,
            scene,
            view,
            &vello::RenderParams {
                base_color: peniko::Color::TRANSPARENT,
                width,
                height,
                antialiasing_method: vello::AaConfig::Area,
            },
        )
        .map_err(|e| e.to_string())
}
