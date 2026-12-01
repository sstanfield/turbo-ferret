//! Any file must parse to `None` or to a font whose every glyph can be outlined,
//! measured and rasterized without a panic or a hang.
#![no_main]

use std::rc::Rc;

use libfuzzer_sys::fuzz_target;
use turbo_ferret::font::{GlyphImage, GlyphSource};
use turbo_ferret_ttf::{Font, OutlineSink, TtfFace};

/// Counts what it is sent; takes cubics or not, as asked.
struct Count(usize, bool);

impl OutlineSink for Count {
    fn move_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn line_to(&mut self, _: f32, _: f32) {
        self.0 += 1;
    }
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {
        self.0 += 1;
    }
    fn cubic_to(&mut self, _: f32, _: f32, _: f32, _: f32, _: f32, _: f32) -> bool {
        self.0 += 1;
        self.1
    }
    fn close(&mut self) {}
}

fuzz_target!(|data: &[u8]| {
    let n = Font::collection_len(data);
    assert!(n <= data.len() / 4);
    for index in 0..n.min(3) {
        let Some(font) = Font::parse_index(data.to_vec(), index) else { continue };
        let _ = (font.os2(), font.post(), font.mac_style(), font.family_name(), font.subfamily_name());
        for g in 0..font.num_glyphs().min(32) {
            font.outline(g, &mut Count(0, true));
            font.outline(g, &mut Count(0, false));
            let _ = font.glyph_bounds(g);
            let _ = font.advance_width(g);
            for ppem in [1, 40] {
                if let Some(c) = font.color_glyph(g, ppem) {
                    assert_eq!(c.rgba.len(), c.width as usize * c.height as usize * 4);
                }
            }
        }
        let font = Rc::new(font);
        for size in [9u16, 40] {
            let mut face = TtfFace::new(font.clone(), size);
            let mut img = GlyphImage::new();
            for c in ['A', 'g', '\u{0}', '中', '\u{1F600}'] {
                if let Some(m) = face.glyph_metrics(c) {
                    if face.rasterize(c, &mut img) {
                        assert_eq!(img.data.len(), img.byte_len());
                        assert_eq!((img.size.w, img.size.h), (m.w, m.h));
                    }
                }
            }
        }
    }
});
