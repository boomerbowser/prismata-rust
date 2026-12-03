//! Size probe: wgpu plus Vello GPU drawing a path and a glyph run.
use std::sync::Arc;
use vello_gpu::kurbo::{Affine, Circle, Shape};
use vello_gpu::peniko::{Blob, Color, FontData};
fn main() {
    let font = FontData::new(
        Blob::new(Arc::new(
            std::fs::read(std::env::args().nth(1).unwrap_or_default()).unwrap_or_default(),
        )),
        0,
    );
    let Some((device, queue, texture)) = s05_base::device(wgpu::TextureUsages::RENDER_ATTACHMENT)
    else {
        return;
    };
    let (mut renderer, mut resources) = vello_gpu::Renderer::new(
        &device,
        &queue,
        &vello_gpu::RenderTargetConfig {
            format: wgpu::TextureFormat::Rgba8Unorm,
            width: 256,
            height: 256,
        },
    );
    let mut scene = vello_gpu::Scene::new(256, 256);
    scene.set_paint(Color::BLACK);
    scene.set_transform(Affine::IDENTITY);
    scene.fill_path(&Circle::new((64.0, 64.0), 40.0).to_path(0.1));
    let _ = scene
        .glyph_run(&mut resources, &font)
        .font_size(16.0)
        .fill_glyphs(
            [glifo::Glyph {
                id: 36,
                x: 8.0,
                y: 200.0,
            }]
            .into_iter(),
        );
    let depth = renderer.create_depth_texture_view(&vello_gpu::RenderSize {
        width: 256,
        height: 256,
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let _ = renderer.render(
        &scene,
        &mut resources,
        &mut encoder,
        vello_gpu::RenderTarget {
            view: &view,
            depth_view: Some(&depth),
        },
        &vello_gpu::TextureBindings::new(),
        vello_gpu::RenderOptions::default(),
    );
    queue.submit([encoder.finish()]);
}
