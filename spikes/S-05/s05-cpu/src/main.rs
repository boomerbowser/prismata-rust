//! Size probe: Vello CPU drawing a path and a glyph run (no GPU).
use std::sync::Arc;
use vello_cpu::kurbo::{Circle, Shape};
use vello_cpu::peniko::{Blob, Color, FontData};
fn main() {
    let font = FontData::new(
        Blob::new(Arc::new(
            std::fs::read(std::env::args().nth(1).unwrap_or_default()).unwrap_or_default(),
        )),
        0,
    );
    let mut resources = vello_cpu::Resources::new();
    let mut ctx = vello_cpu::RenderContext::new(256, 256);
    ctx.set_paint(Color::BLACK);
    ctx.fill_path(&Circle::new((64.0, 64.0), 40.0).to_path(0.1));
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
