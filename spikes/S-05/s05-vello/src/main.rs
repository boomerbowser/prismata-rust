//! Size probe: wgpu plus Vello drawing a path and a glyph run.
use std::sync::Arc;
use vello::kurbo::{Affine, Circle};
use vello::peniko::{Blob, Color, Fill, FontData};
fn main() {
    let font = FontData::new(
        Blob::new(Arc::new(
            std::fs::read(std::env::args().nth(1).unwrap_or_default()).unwrap_or_default(),
        )),
        0,
    );
    let Some((device, queue, texture)) = s05_base::device(wgpu::TextureUsages::STORAGE_BINDING)
    else {
        return;
    };
    let mut scene = vello::Scene::new();
    scene.fill(
        Fill::NonZero,
        Affine::IDENTITY,
        Color::BLACK,
        None,
        &Circle::new((64.0, 64.0), 40.0),
    );
    scene
        .draw_glyphs(&font)
        .font_size(16.0)
        .brush(Color::BLACK)
        .draw(
            Fill::NonZero,
            [vello::Glyph {
                id: 36,
                x: 8.0,
                y: 200.0,
            }]
            .into_iter(),
        );
    let Ok(mut renderer) = vello::Renderer::new(&device, vello::RendererOptions::default()) else {
        return;
    };
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let _ = renderer.render_to_texture(
        &device,
        &queue,
        &scene,
        &view,
        &vello::RenderParams {
            base_color: Color::WHITE,
            width: 256,
            height: 256,
            antialiasing_method: vello::AaConfig::Area,
        },
    );
}
