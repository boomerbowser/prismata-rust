//! The two Vello renderers behind one trait: `vello_gpu`, and `vello_cpu` for where there
//! are no real graphics (S-05). They have the same calls and one macro writes for both.

use vello_gpu::kurbo::{Affine, BezPath, Cap, Diagonal2, Join, RoundedRect, Shape as _, Stroke};
use vello_gpu::peniko::Color;
use wgpu::{Device, Queue, Texture, TextureFormat, TextureUsages};

use super::{Content, Mark, lean, moved, placed, thicker};
use crate::plate::Rect;

/// Whole pixels of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Area {
    pub(crate) x: u32,
    pub(crate) y: u32,
    pub(crate) width: u16,
    pub(crate) height: u16,
}

/// A picture, and what it lacks.
pub(crate) type Drawn = (Option<Texture>, Option<String>);

/// What draws words and icons.
pub(crate) trait ContentRasterizer: Send {
    /// Draws the part of `content` that is in `area` on a picture as large as that, with
    /// its colours multiplied by their alpha. The work is handed to the queue at once.
    /// Beside it is what could not be drawn, in words.
    fn draw(&mut self, content: &Content, area: Area, scale: f32) -> Drawn;
    /// Lets go of what it keeps between pictures.
    fn empty(&mut self);
}

/// How finely a curve that is thickened or cut off is followed, in pixels.
const FINE: f64 = 0.1; // lint-tokens: allow(a tenth of a pixel, not a size of the design)

fn colour(ink: [f32; 4]) -> Color {
    Color::new(ink)
}

fn cut(rect: Rect, radius: f32, scale: f32) -> BezPath {
    let [x, y, right, foot] =
        [rect.x, rect.y, rect.x + rect.width, rect.y + rect.height].map(|n| f64::from(n * scale));
    RoundedRect::new(x, y, right, foot, f64::from(radius * scale)).to_path(FINE)
}

/// Writes `$content` on `$on`. Gives how many letters could not be drawn: all those that
/// are `$pictures`, where it takes none.
macro_rules! write_on {
    ($on:expr, $resources:expr, $content:expr, $area:expr, $scale:expr, $pictures:expr) => {{
        let (on, content, scale): (_, &Content, f32) = ($on, $content, $scale);
        let from = Affine::translate((-f64::from($area.x), -f64::from($area.y)));
        let mut missing = 0usize;
        on.set_transform(from);
        if let Some(clip) = content.clip {
            on.push_clip_path(&cut(clip.rect, clip.radius, scale));
        }
        for mark in &content.marks {
            match mark {
                Mark::Letters { face, run, .. } if !$pictures && face.has_pictures() => {
                    missing = missing.saturating_add(run.glyphs.len());
                }
                Mark::Letters { face, run, ink } => {
                    on.set_paint(colour(*ink));
                    let by = f64::from(thicker(run));
                    let bold = glifo::FontEmbolden::new(Diagonal2::new(by, by));
                    // Down is more here, so the foot is what leans to the left.
                    let leans = Affine::skew(-f64::from(lean(run)), 0.0);
                    let glyphs = run.glyphs.iter().map(|g| glifo::Glyph {
                        id: g.id,
                        x: g.x,
                        y: g.y,
                    });
                    let drawn = on
                        .glyph_run($resources, face.data())
                        .font_size(run.size)
                        .font_embolden(bold)
                        .glyph_transform(leans)
                        .hint(false)
                        .normalized_coords(face.coords())
                        .fill_glyphs(glyphs);
                    missing = missing.saturating_add(drawn.err().map_or(0, |e| e.skipped_count));
                }
                Mark::Icon {
                    icon,
                    at,
                    line,
                    ink,
                } => {
                    on.set_paint(colour(*ink));
                    let placed = placed(icon, *at, scale);
                    // The path is placed first, so that its lines are as wide at every size.
                    if !icon.areas.is_empty() {
                        on.fill_path(&moved(&icon.areas, placed));
                    }
                    if !icon.lines.is_empty() {
                        let line = Stroke::new(f64::from(line * scale));
                        on.set_stroke(line.with_caps(Cap::Round).with_join(Join::Round));
                        on.stroke_path(&moved(&icon.lines, placed));
                    }
                }
            }
        }
        if content.clip.is_some() {
            on.pop_clip();
        }
        missing
    }};
}

fn said(texture: Texture, missing: usize) -> Drawn {
    let lacks = (missing > 0).then(|| format!("{missing} letters could not be drawn"));
    (Some(texture), lacks)
}

fn texture(device: &Device, area: Area, format: TextureFormat, usage: TextureUsages) -> Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("prismata content"),
        size: wgpu::Extent3d {
            width: area.width.into(),
            height: area.height.into(),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: TextureUsages::TEXTURE_BINDING | usage,
        view_formats: &[],
    })
}

/// On the graphics processor.
pub(crate) struct Graphics {
    device: Device,
    queue: Queue,
    format: TextureFormat,
    renderer: vello_gpu::Renderer,
    resources: vello_gpu::Resources,
}

impl Graphics {
    pub(crate) fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        let config = vello_gpu::RenderTargetConfig {
            format,
            width: 1,
            height: 1,
        };
        let (renderer, resources) = vello_gpu::Renderer::new(device, queue, &config);
        Self {
            device: device.clone(),
            queue: queue.clone(),
            format,
            renderer,
            resources,
        }
    }
}

impl ContentRasterizer for Graphics {
    fn draw(&mut self, content: &Content, area: Area, scale: f32) -> Drawn {
        let mut scene = vello_gpu::Scene::new(area.width, area.height);
        // It has no way for a letter that is a picture but an unfinished one, and without
        // that it panics (0.5.0).
        let missing = write_on!(&mut scene, &mut self.resources, content, area, scale, false);
        let on = TextureUsages::RENDER_ATTACHMENT;
        let drawn = texture(&self.device, area, self.format, on);
        let view = drawn.create_view(&wgpu::TextureViewDescriptor::default());
        let target = vello_gpu::RenderTarget {
            view: &view,
            depth_view: None,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let done = self.renderer.render(
            &scene,
            &mut self.resources,
            &mut encoder,
            target,
            &vello_gpu::TextureBindings::new(),
            vello_gpu::RenderOptions::default(),
        );
        // Handed over before the next is written: Vello keeps one set of buffers, and two
        // pictures in one submission would both be drawn from the second's.
        self.queue.submit([encoder.finish()]);
        if let Err(why) = done {
            return (None, Some(why.to_string()));
        }
        said(drawn, missing)
    }

    fn empty(&mut self) {
        self.renderer.reset_and_shrink(&mut self.resources);
    }
}

/// The part of `content` that is in `area`, with its colours multiplied by their alpha,
/// and how many letters it lacks.
#[cfg(feature = "software")]
pub(crate) fn rasterize(
    resources: &mut vello_cpu::Resources,
    content: &Content,
    area: Area,
    scale: f32,
) -> (vello_cpu::Pixmap, usize) {
    let mut canvas = vello_cpu::RenderContext::new(area.width, area.height);
    let missing = write_on!(&mut canvas, &mut *resources, content, area, scale, true);
    let mut pixels = vello_cpu::Pixmap::new(area.width, area.height);
    canvas.flush();
    canvas.render(&mut pixels, resources);
    (pixels, missing)
}

/// On the processor, and then handed to the graphics.
#[cfg(feature = "software")]
pub(crate) struct Software {
    device: Device,
    queue: Queue,
    resources: vello_cpu::Resources,
}

#[cfg(feature = "software")]
impl Software {
    pub(crate) fn new(device: &Device, queue: &Queue) -> Self {
        Self {
            device: device.clone(),
            queue: queue.clone(),
            resources: vello_cpu::Resources::new(),
        }
    }
}

#[cfg(feature = "software")]
impl ContentRasterizer for Software {
    fn draw(&mut self, content: &Content, area: Area, scale: f32) -> Drawn {
        let (pixels, missing) = rasterize(&mut self.resources, content, area, scale);
        let format = TextureFormat::Rgba8Unorm;
        let drawn = texture(&self.device, area, format, TextureUsages::COPY_DST);
        self.queue.write_texture(
            drawn.as_image_copy(),
            pixels.data_as_u8_slice(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(u32::from(area.width).saturating_mul(4)),
                rows_per_image: None,
            },
            drawn.size(),
        );
        said(drawn, missing)
    }

    fn empty(&mut self) {
        self.resources = vello_cpu::Resources::new();
    }
}
