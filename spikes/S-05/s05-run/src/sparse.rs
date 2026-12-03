//! Vello CPU and Vello GPU (0.4): the sparse-strip renderers. They share
//! `vello_common` and the same drawing API, so one adapter, written once as
//! a macro, drives both: the GPU one on any wgpu backend with render
//! pipelines, the CPU one as the software path (02 §9).

use std::sync::Arc;

use prismata_scene::geometry::{Affine, RoundedRect};
use prismata_scene::node::{Image, Sampling, Shape, TextRun};
use prismata_scene::paint::Paint;
use s05_scene::{Built, Canvas, Fonts, affine, path, rgba, rounded};
use vello_cpu::kurbo;
use vello_cpu::peniko::{self, Blob};
use vello_cpu::{PixelMetadata, Pixmap};

/// Turns a scene paint into a sparse renderer's paint.
fn paint(paint: &Paint) -> vello_cpu::PaintType {
    match paint {
        Paint::Solid(c) => {
            let [r, g, b, a] = rgba(*c);
            peniko::Color::new([r, g, b, a]).into()
        }
        Paint::Linear(l) => {
            let stops: Vec<peniko::ColorStop> = l
                .stops()
                .iter()
                .map(|s| {
                    let [r, g, b, a] = rgba(s.color());
                    peniko::ColorStop::from((s.offset(), peniko::Color::new([r, g, b, a])))
                })
                .collect();
            peniko::Gradient::new_linear(
                (f64::from(l.start().x()), f64::from(l.start().y())),
                (f64::from(l.end().x()), f64::from(l.end().y())),
            )
            .with_stops(stops.as_slice())
            .into()
        }
    }
}

/// Fonts and images in the sparse renderers' types.
pub struct Assets {
    fonts: Vec<peniko::FontData>,
    coords: Vec<Vec<i16>>,
    images: Vec<Arc<Pixmap>>,
    /// Vello GPU samples images from wgpu textures the caller owns (bound
    /// at render time as `TextureId(index)`); Vello CPU takes pixmaps.
    external: bool,
}

impl Assets {
    /// Wraps the scene's fonts and images.
    #[must_use]
    pub fn new(fonts: &Fonts, built: &Built, external: bool) -> Self {
        Self {
            external,
            fonts: fonts
                .faces
                .iter()
                .map(|f| peniko::FontData::new(Blob::new(Arc::new(f.bytes.to_vec())), f.index))
                .collect(),
            coords: fonts.faces.iter().map(|f| f.coords.clone()).collect(),
            images: built
                .images
                .iter()
                .map(|i| {
                    Arc::new(Pixmap::from_parts(
                        i.data.clone(),
                        u16::try_from(i.width).unwrap_or(u16::MAX),
                        u16::try_from(i.height).unwrap_or(u16::MAX),
                        PixelMetadata {
                            may_have_transparency: false,
                            alpha_type: peniko::ImageAlphaType::AlphaPremultiplied,
                        },
                    ))
                })
                .collect(),
        }
    }
}

macro_rules! sparse_canvas {
    ($name:ident, $ctx:ty, $res:ty) => {
        /// The adapter for one sparse renderer.
        pub struct $name<'a> {
            /// The renderer's context or scene.
            pub ctx: &'a mut $ctx,
            /// Its resources (glyph caches).
            pub res: &'a mut $res,
            /// Fonts and images.
            pub assets: &'a Assets,
        }

        impl Canvas for $name<'_> {
            fn push(&mut self, transform: Affine, clip: Option<RoundedRect>, opacity: f32) {
                use kurbo::Shape as _;
                self.ctx.set_transform(affine(transform));
                let clip = clip.map(|c| rounded(c).to_path(0.1));
                self.ctx.push_layer(
                    clip.as_ref(),
                    None,
                    (opacity < 1.0).then_some(opacity),
                    None,
                    None,
                );
            }

            fn pop(&mut self) {
                self.ctx.pop_layer();
            }

            fn shape(&mut self, transform: Affine, shape: &Shape) {
                let p = path(shape.outline());
                self.ctx.set_transform(affine(transform));
                self.ctx.reset_paint_transform();
                if let Some(fill) = shape.fill() {
                    self.ctx.set_paint(paint(fill));
                    self.ctx.fill_path(&p);
                }
                if let Some(stroke) = shape.stroke() {
                    self.ctx.set_paint(paint(stroke.paint()));
                    self.ctx
                        .set_stroke(kurbo::Stroke::new(f64::from(stroke.width())));
                    self.ctx.stroke_path(&p);
                }
            }

            fn text(&mut self, transform: Affine, run: &TextRun) {
                let Some(font) = self.assets.fonts.get(run.font().0 as usize) else {
                    return;
                };
                let origin = run.origin();
                self.ctx
                    .set_transform(affine(transform).pre_translate(kurbo::Vec2::new(
                        f64::from(origin.x()),
                        f64::from(origin.y()),
                    )));
                self.ctx.reset_paint_transform();
                self.ctx.set_paint(paint(run.paint()));
                let _ = self
                    .ctx
                    .glyph_run(self.res, font)
                    .font_size(run.size())
                    .hint(false)
                    .normalized_coords(
                        self.assets
                            .coords
                            .get(run.font().0 as usize)
                            .map_or(&[][..], Vec::as_slice),
                    )
                    .fill_glyphs(run.glyphs().iter().map(|g| vello_cpu::Glyph {
                        id: g.id(),
                        x: g.offset().x(),
                        y: g.offset().y(),
                    }));
            }

            fn image(&mut self, transform: Affine, image: &Image) {
                let Some(pixmap) = self.assets.images.get(image.image().0 as usize) else {
                    return;
                };
                let dest = image.dest();
                let quality = match image.sampling() {
                    Sampling::Linear => peniko::ImageQuality::Medium,
                    Sampling::Nearest => peniko::ImageQuality::Low,
                };
                let source = if self.assets.external {
                    vello_cpu::ImageSource::external_texture(
                        vello_gpu::TextureId(u64::from(image.image().0)),
                        vello_cpu::TextureRegion::Full,
                        false,
                    )
                } else {
                    vello_cpu::ImageSource::Pixmap(Arc::clone(pixmap))
                };
                let brush = vello_cpu::Image {
                    image: source,
                    sampler: peniko::ImageSampler {
                        quality,
                        alpha: image.opacity(),
                        ..peniko::ImageSampler::default()
                    },
                };
                self.ctx.set_transform(affine(transform));
                self.ctx.set_paint_transform(
                    kurbo::Affine::translate((f64::from(dest.x()), f64::from(dest.y())))
                        * kurbo::Affine::scale_non_uniform(
                            f64::from(dest.width()) / f64::from(pixmap.width()),
                            f64::from(dest.height()) / f64::from(pixmap.height()),
                        ),
                );
                self.ctx.set_paint(brush);
                self.ctx.fill_rect(&kurbo::Rect::new(
                    f64::from(dest.x()),
                    f64::from(dest.y()),
                    f64::from(dest.right()),
                    f64::from(dest.bottom()),
                ));
                self.ctx.reset_paint_transform();
            }
        }
    };
}

sparse_canvas!(CpuCanvas, vello_cpu::RenderContext, vello_cpu::Resources);
sparse_canvas!(GpuCanvas, vello_gpu::Scene, vello_gpu::Resources);
