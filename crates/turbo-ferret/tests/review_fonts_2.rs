//! Review (2026-12-01) of fonts and rendering: fallback fonts and re-measuring.

use turbo_ferret::font::{
    BackgroundFont, FontBackend, FontDesc, FontMetrics, GlyphImage, GlyphMetrics, GlyphSource, LoadCtx,
};
use turbo_ferret::render::{BitmapId, Quad, Renderer};
use turbo_ferret::widgets::EditField;
use turbo_ferret::*;

/// Same fake fonts as tests/font_fallback.rs: `*.latin` (a to z, 6 wide), `*.greek`
/// (α to ω, 9 wide); every other character is a 3 wide stand-in.
struct Fake {
    chars: &'static str,
    advance: i32,
}
struct FakeBackend;
impl FontBackend for FakeBackend {
    fn open(&self, path: &str, _data: &[u8], _size: u16, _cx: &mut LoadCtx) -> Option<Box<dyn GlyphSource>> {
        if path.ends_with(".latin") {
            Some(Box::new(Fake { chars: "abcdefghijklmnopqrstuvwxyz", advance: 6 }))
        } else if path.ends_with(".greek") {
            Some(Box::new(Fake { chars: "αβγδεζηθικλμνξοπρστυφχψω", advance: 9 }))
        } else {
            None
        }
    }
}
impl GlyphSource for Fake {
    fn metrics(&self) -> FontMetrics {
        FontMetrics { ascent: 8, descent: 2, height: 10 }
    }
    fn glyph_metrics(&mut self, c: char) -> Option<GlyphMetrics> {
        let w = if self.chars.contains(c) { self.advance } else { 3 };
        Some(GlyphMetrics { advance: w, x: 0, y: -w, w, h: w })
    }
    fn has_glyph(&mut self, c: char) -> bool {
        self.chars.contains(c)
    }
    fn rasterize(&mut self, c: char, out: &mut GlyphImage) -> bool {
        let m = self.glyph_metrics(c).unwrap();
        out.size = Size::new(m.w, m.h);
        out.data = vec![255; (m.w * m.h) as usize];
        true
    }
}

const LATIN: TbId = TbId::new("Latin");
const GREEK: TbId = TbId::new("Greek");

fn ui() -> Ui {
    let mut loader = MemLoader::new();
    for f in ["f.latin", "f.greek"] {
        loader.add_owned(f, vec![0]);
    }
    let mut ui = Ui::new(Config::default(), Services::with_loader(loader));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(400, 100));
    ui.fonts_mut().add_backend(Box::new(FakeBackend));
    ui.add_font("Latin", "f.latin");
    ui.add_font("Greek", "f.greek");
    ui.add_font("Shadow", "f.latin");
    ui
}

/// `Ui::add_font_fallback` says text is measured again. It walks the tree with
/// `invoke_font_changed`, which does not enter a widget that has a font of its own:
/// exactly the widgets that use `font` when it is not the default.
#[test]
fn widgets_with_an_explicit_font_are_measured_again() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.create_font_face(latin));
    let root = ui.root();
    let ids = ui.inflate(root, "TBTextField: text: \"abαβγ\"\n").unwrap();
    ui.set_font(ids[0], Some(latin));
    ui.update();
    let before = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    assert!(ui.add_font_fallback(LATIN, GREEK));
    ui.update();
    let after = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    let now_measured = ui.text_width(latin, "abαβγ");
    println!("before {before}, after {after}, text width now {now_measured}");
    assert_eq!(after - before, 3 * (9 - 3), "the text field kept its old size");
}

/// An edit field is told, but `StyleEdit::set_font` returns early for the same
/// font, so its fragments keep the widths measured without the fallback while the
/// glyphs are drawn with it.
#[test]
fn edit_field_text_is_measured_again() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.set_default_font(latin));
    let root = ui.root();
    let ids = ui.inflate(root, "TBEditField: text: \"αβγ\"\n").unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 300, 40));
    ui.update();
    let width = |ui: &Ui| ui.get::<EditField>(ids[0]).unwrap().style_edit().blocks()[0].line_width_max;
    let before = width(&ui);
    assert!(ui.add_font_fallback(LATIN, GREEK));
    ui.update();
    let after = width(&ui);
    println!("line width before {before}, after {after}, text width now {}", ui.text_width(latin, "αβγ"));
    assert_eq!(after, ui.text_width(latin, "αβγ"), "the edit field's line is as wide as before");
}

/// Records the glyph quads of one draw.
#[derive(Default)]
struct Rec {
    quads: Vec<(Option<BitmapId>, Quad)>,
}
impl Renderer for Rec {
    fn create_bitmap(&mut self, _: Size, _: &[u8]) -> Option<BitmapId> {
        Some(BitmapId(0))
    }
    fn update_bitmap(&mut self, _: BitmapId, _: &[u8]) {}
    fn destroy_bitmap(&mut self, _: BitmapId) {}
    fn draw(&mut self, b: Option<BitmapId>, _: Rect, quads: &[Quad]) {
        self.quads.extend(quads.iter().map(|q| (b, *q)));
    }
}

/// The background font (a shadow, the documented recipe for glows) is drawn with
/// its own font's fallbacks, not the font's: behind a character that comes from a
/// fallback it draws its stand-in, and every shadow after it is shifted.
#[test]
fn background_font_uses_the_fonts_fallbacks() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    let shadow = FontDesc::new(TbId::new("Shadow"), 10);
    assert!(ui.create_font_face(latin));
    assert!(ui.create_font_face(shadow));
    let bg = BackgroundFont { desc: shadow, color: Color::BLACK, offset: Point::new(1, 1) };
    assert!(ui.fonts_mut().set_background_font(latin, Some(bg)));
    assert!(ui.add_font_fallback(LATIN, GREEK));

    let mut r = Rec::default();
    {
        let mut p = turbo_ferret::render::Painter::new(&mut r, Size::new(200, 50));
        ui.fonts_mut().draw_text(&mut p, latin, Point::new(0, 0), Color::WHITE, "aαb");
    }
    // Shadow quads come first (3), then the text (3).
    let xs: Vec<(i32, i32)> = r.quads.iter().map(|(_, q)| (q.dst.x, q.dst.w)).collect();
    println!("(x, w) of shadow then text quads: {xs:?}");
    let (shadow_q, text_q) = r.quads.split_at(3);
    // The shadow of 'α' is the 3 wide stand-in, not the 9 wide glyph.
    assert_eq!(shadow_q[1].1.dst.w, text_q[1].1.dst.w, "shadow of the fallback glyph is the stand-in");
    // And the shadow of 'b' is 6 pixels left of where it belongs (offset 1).
    assert_eq!(shadow_q[2].1.dst.x, text_q[2].1.dst.x + 1, "shadow of the next glyph is shifted");
}
