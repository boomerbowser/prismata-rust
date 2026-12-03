//! Size probe: the pair S-05 chooses, Vello GPU and Vello CPU in one
//! binary (they share vello_common, so neither the sum nor the larger of
//! their probes is the answer). The first argument picks the path at run
//! time, so neither is optimised away.
use std::sync::Arc;
use vello_cpu::kurbo::Shape as _;
fn main() {
    if std::env::args().nth(1).as_deref() == Some("gpu") {
        gpu();
    } else {
        cpu();
    }
}
fn gpu() {
    let font = vello_gpu::peniko::FontData::new(
        vello_gpu::peniko::Blob::new(Arc::new(
            std::fs::read(std::env::args().nth(2).unwrap_or_default()).unwrap_or_default(),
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
    scene.set_paint(vello_gpu::peniko::Color::BLACK);
    scene.set_transform(vello_gpu::kurbo::Affine::IDENTITY);
    scene.fill_path(&vello_gpu::kurbo::Circle::new((64.0, 64.0), 40.0).to_path(0.1));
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
fn cpu() {
    let font = vello_cpu::peniko::FontData::new(
        vello_cpu::peniko::Blob::new(Arc::new(
            std::fs::read(std::env::args().nth(2).unwrap_or_default()).unwrap_or_default(),
        )),
        0,
    );
    let mut resources = vello_cpu::Resources::new();
    let mut ctx = vello_cpu::RenderContext::new(256, 256);
    ctx.set_paint(vello_cpu::peniko::Color::BLACK);
    ctx.fill_path(&vello_cpu::kurbo::Circle::new((64.0, 64.0), 40.0).to_path(0.1));
    let _ = ctx
        .glyph_run(&mut resources, &font)
        .font_size(16.0)
        .fill_glyphs(
            [vello_cpu::Glyph {
                id: 36,
                x: 8.0,
                y: 200.0,
            }]
            .into_iter(),
        );
    let mut pixmap = vello_cpu::Pixmap::new(256, 256);
    ctx.flush();
    ctx.render(&mut pixmap, &mut resources);
    println!(
        "{}",
        pixmap
            .data_as_u8_slice()
            .iter()
            .map(|b| u64::from(*b))
            .sum::<u64>()
    );
}
