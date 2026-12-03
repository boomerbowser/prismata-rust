//! Size probe: Skia's raster backend drawing a path and a glyph run (no GPU).
use skia_safe as sk;
fn main() {
    let bytes = std::fs::read(std::env::args().nth(1).unwrap_or_default()).unwrap_or_default();
    let Some(mut surface) = sk::surfaces::raster_n32_premul((256, 256)) else {
        return;
    };
    let canvas = surface.canvas();
    let mut paint = sk::Paint::default();
    paint.set_anti_alias(true);
    canvas.draw_circle((64.0, 64.0), 40.0, &paint);
    if let Some(typeface) = sk::FontMgr::new().new_from_data(sk::Data::new_copy(&bytes), 0) {
        let font = sk::Font::from_typeface(typeface, 16.0);
        canvas.draw_glyphs_at(
            &[36],
            [sk::Point::new(0.0, 0.0)].as_slice(),
            (8.0, 200.0),
            &font,
            &paint,
        );
    }
    println!("{}", surface.width());
}
