//! Words: shaped by Parley, drawn by `vello_cpu` (S-05's pair), one picture a line of text.
use crate::scene::Op;
use parley::fontique::{Blob, Collection, CollectionOptions, FontInfoOverride, SourceCache};
use parley::{
    FontContext, FontFamily, FontWeight, LayoutContext, LineHeight, PositionedLayoutItem,
    StyleProperty,
};
use std::sync::Arc;
use vello_cpu::peniko::{Color, FontData};

pub struct Words {
    fonts: FontContext,
    layout: LayoutContext<()>,
}
impl Words {
    pub fn new(ttf: Vec<u8>) -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        collection.register_fonts(
            Blob::new(Arc::new(ttf)),
            Some(FontInfoOverride {
                family_name: Some("Manrope"),
                ..Default::default()
            }),
        );
        Self {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
        }
    }
    pub fn none() -> Self {
        Self {
            fonts: FontContext {
                collection: Collection::new(CollectionOptions {
                    shared: false,
                    system_fonts: false,
                }),
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
        }
    }
    /// Premultiplied RGBA at `scale` pixels a point, the size of the op's box.
    pub fn draw(&mut self, op: &Op, scale: f32) -> (u32, u32, Vec<u8>) {
        let t = op.text.as_ref().unwrap();
        let (w, h) = (
            (op.rect[2] * scale).ceil() as u16,
            (op.rect[3] * scale).ceil() as u16,
        );
        let mut b = self
            .layout
            .ranged_builder(&mut self.fonts, &t.text, scale, false);
        b.push_default(StyleProperty::FontFamily(FontFamily::Source(
            "Manrope".into(),
        )));
        b.push_default(StyleProperty::FontSize(t.size));
        b.push_default(StyleProperty::LetterSpacing(t.kerning));
        b.push_default(StyleProperty::LineHeight(LineHeight::Absolute(t.line)));
        b.push_default(StyleProperty::FontWeight(FontWeight::new(t.weight)));
        let mut layout: parley::Layout<()> = b.build(&t.text);
        layout.break_all_lines(Some(f32::from(w) + 1.0));
        let shift = if t.centre {
            (f32::from(w) - layout.width()) / 2.0
        } else {
            0.0
        };
        let mut res = vello_cpu::Resources::new();
        let mut ctx = vello_cpu::RenderContext::new(w.max(1), h.max(1));
        ctx.set_paint(Color::new(t.colour));
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let r = run.run();
                let font: FontData = r.font().clone();
                let glyphs: Vec<_> = run
                    .positioned_glyphs()
                    .map(|g| vello_cpu::Glyph {
                        id: g.id,
                        x: g.x + shift,
                        y: g.y,
                    })
                    .collect();
                let coords: Vec<i16> = r.normalized_coords().iter().map(|c| c.to_bits()).collect();
                let _ = ctx
                    .glyph_run(&mut res, &font)
                    .font_size(r.font_size())
                    .hint(false)
                    .normalized_coords(&coords)
                    .fill_glyphs(glyphs.into_iter());
            }
        }
        let mut map = vello_cpu::Pixmap::new(w.max(1), h.max(1));
        ctx.flush();
        ctx.render(&mut map, &mut res);
        (
            u32::from(w.max(1)),
            u32::from(h.max(1)),
            map.data_as_u8_slice().to_vec(),
        )
    }
}
