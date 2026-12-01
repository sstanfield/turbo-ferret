//! Fallback fonts: characters a font lacks are measured and drawn with the fonts
//! added as its fallbacks, in order (`FontManager::add_fallback`,
//! `Ui::add_font_fallback`).

use turbo_ferret::font::{
    FontBackend, FontDesc, FontManager, FontMetrics, GlyphImage, GlyphMetrics, GlyphSource, LoadCtx,
};
use turbo_ferret::services::NoImages;
use turbo_ferret::*;

/// A test font: the characters of `chars`, each `advance` wide (times the size
/// over 10), a square of that width standing on the baseline, `ascent` above it.
/// It answers every other character with a stand-in (like a TrueType font's
/// missing glyph) that `has_glyph` does not count.
struct Fake {
    chars: &'static str,
    advance: i32,
    ascent: i32,
    size: i32,
}

/// Opens `*.latin` (a to z, 6 wide), `*.greek` (α to ω, 9 wide, a taller ascent)
/// and `*.both` (a to z and α to ω, 4 wide).
struct FakeBackend;

impl FontBackend for FakeBackend {
    fn open(&self, path: &str, _data: &[u8], size: u16, _cx: &mut LoadCtx) -> Option<Box<dyn GlyphSource>> {
        let size = i32::from(size);
        let f = if path.ends_with(".latin") {
            Fake { chars: "abcdefghijklmnopqrstuvwxyz", advance: 6, ascent: 8, size }
        } else if path.ends_with(".greek") {
            Fake { chars: "αβγδεζηθικλμνξοπρστυφχψω", advance: 9, ascent: 12, size }
        } else if path.ends_with(".both") {
            Fake {
                chars: "abcdefghijklmnopqrstuvwxyzαβγδεζηθικλμνξοπρστυφχψω", advance: 4, ascent: 7, size
            }
        } else {
            return None;
        };
        Some(Box::new(f))
    }
}

impl GlyphSource for Fake {
    fn metrics(&self) -> FontMetrics {
        FontMetrics { ascent: self.ascent * self.size / 10, descent: 2, height: (self.ascent + 2) * self.size / 10 }
    }
    fn glyph_metrics(&mut self, c: char) -> Option<GlyphMetrics> {
        // Missing characters get a 3 wide stand-in.
        let w = if self.chars.contains(c) { self.advance * self.size / 10 } else { 3 };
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
const BOTH: TbId = TbId::new("Both");

fn ui() -> Ui {
    let mut loader = MemLoader::new();
    for f in ["f.latin", "f.greek", "f.both"] {
        loader.add_owned(f, vec![0]);
    }
    let mut ui = Ui::new(Config::default(), Services::with_loader(loader));
    ui.services_mut().log = None;
    ui.fonts_mut().add_backend(Box::new(FakeBackend));
    ui.add_font("Latin", "f.latin");
    ui.add_font("Greek", "f.greek");
    ui.add_font("Both", "f.both");
    ui
}

#[test]
fn missing_characters_are_measured_with_the_fallback() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.create_font_face(latin));
    // Without a fallback, Greek letters are the 3 wide stand-in.
    assert_eq!(ui.text_width(latin, "abαβ"), 6 + 6 + 3 + 3);
    assert!(ui.add_font_fallback(LATIN, GREEK));
    assert_eq!(ui.fonts().fallbacks(LATIN), &[GREEK]);
    // The fallback's face was created at the size the font had, and draws the
    // Greek letters with its own metrics.
    assert!(ui.fonts().has_face(FontDesc::new(GREEK, 10)));
    assert_eq!(ui.text_width(latin, "abαβ"), 6 + 6 + 9 + 9);
    assert_eq!(ui.fonts().glyph_metrics(latin, 'α').unwrap().advance, 9);
    // A character no font has: the font's own stand-in.
    assert_eq!(ui.text_width(latin, "a中"), 6 + 3);
    // The line stays the font's.
    let face = ui.fonts().face(latin);
    assert_eq!((face.ascent(), face.height()), (8, 10));
    assert_eq!(ui.font_height(latin), 10);
    // The face alone does not know its fallbacks.
    assert_eq!(face.string_width("abαβ"), 18);
}

#[test]
fn fallbacks_are_tried_in_order_and_added_once() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.create_font_face(latin));
    assert!(ui.add_font_fallback(LATIN, BOTH));
    assert!(ui.add_font_fallback(LATIN, GREEK));
    assert!(!ui.add_font_fallback(LATIN, GREEK), "already there");
    assert!(!ui.add_font_fallback(LATIN, LATIN), "itself");
    assert!(!ui.add_font_fallback(LATIN, TbId::NONE), "the box font");
    assert_eq!(ui.fonts().fallbacks(LATIN), &[BOTH, GREEK]);
    // "Both" comes first and has Greek too: 4 wide. Latin letters stay the font's.
    assert_eq!(ui.text_width(latin, "aα"), 6 + 4);
    // Fallbacks of a fallback are not followed.
    assert!(ui.add_font_fallback(BOTH, GREEK));
    let greek_only = FontDesc::new(GREEK, 10);
    assert_eq!(ui.text_width(greek_only, "αa"), 9 + 3);
    ui.fonts_mut().clear_fallbacks(LATIN);
    assert_eq!(ui.fonts().fallbacks(LATIN), &[] as &[TbId]);
    assert_eq!(ui.text_width(latin, "aα"), 6 + 3);
}

#[test]
fn faces_of_fallbacks_follow_the_sizes_of_the_font() {
    let mut ui = ui();
    // A fallback added before the font has faces, then faces at two sizes.
    assert!(ui.add_font_fallback(LATIN, GREEK));
    for size in [10, 20] {
        assert!(ui.create_font_face(FontDesc::new(LATIN, size)));
        assert!(ui.fonts().has_face(FontDesc::new(GREEK, size)), "{size}");
    }
    // Scaled to the same size: twice as wide at 20.
    assert_eq!(ui.text_width(FontDesc::new(LATIN, 20), "α"), 18);
    // A fallback that cannot be loaded is skipped.
    ui.add_font("Gone", "missing.greek");
    assert!(ui.add_font_fallback(LATIN, TbId::new("Gone")));
    assert_eq!(ui.fonts().fallbacks(LATIN), &[GREEK, TbId::new("Gone")]);
    assert_eq!(ui.text_width(FontDesc::new(LATIN, 10), "aαω"), 6 + 9 + 9);
}

/// Glyph cache entries of the font: (advance, width, y) of each character.
fn cached(fm: &FontManager, desc: FontDesc, text: &str) -> Vec<(i32, i32, i32)> {
    text.chars()
        .map(|c| {
            let g = fm.glyph_cache().glyph(desc, c).unwrap_or_else(|| panic!("{c:?} cached"));
            (g.metrics.advance, g.metrics.w, g.metrics.y)
        })
        .collect()
}

#[test]
fn glyphs_come_from_the_fallback_and_are_rendered_again_when_it_changes() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.create_font_face(latin));
    // Rendered before there is a fallback: the stand-in.
    assert!(ui.fonts_mut().render_glyphs(latin, "aα"));
    assert_eq!(cached(ui.fonts(), latin, "aα"), [(6, 6, -6), (3, 3, -3)]);
    // With the fallback, rendered again from it (its own box, on the same baseline).
    assert!(ui.add_font_fallback(LATIN, GREEK));
    assert!(ui.fonts().glyph_cache().glyph(latin, 'α').is_none(), "forgotten");
    assert!(ui.fonts_mut().render_glyphs(latin, "aα"));
    assert_eq!(cached(ui.fonts(), latin, "aα"), [(6, 6, -6), (9, 9, -9)]);
    // A fallback whose font is registered only later: when its face is created,
    // the glyphs rendered without it are forgotten.
    let latin20 = FontDesc::new(LATIN, 20);
    let mut fm = FontManager::new();
    fm.add_backend(Box::new(FakeBackend));
    fm.add_font("Latin", "f.latin");
    let mut loader = MemLoader::new();
    loader.add_owned("f.latin", vec![0]);
    loader.add_owned("f.greek", vec![0]);
    let mut images = NoImages;
    let mut cx = LoadCtx::new(&mut loader, &mut images);
    assert!(fm.create_face(latin20, &mut cx));
    assert!(fm.add_fallback(LATIN, GREEK, &mut cx));
    assert!(!fm.has_face(FontDesc::new(GREEK, 20)), "not registered yet");
    fm.render_glyphs(latin20, "α");
    assert_eq!(cached(&fm, latin20, "α"), [(3, 3, -3)]);
    fm.add_font("Greek", "f.greek");
    assert!(fm.create_face(FontDesc::new(GREEK, 20), &mut cx));
    assert!(fm.glyph_cache().glyph(latin20, 'α').is_none(), "forgotten");
    fm.render_glyphs(latin20, "α");
    assert_eq!(cached(&fm, latin20, "α"), [(18, 18, -18)]);
    // A new face of the font brings its fallback's face along.
    let latin30 = FontDesc::new(LATIN, 30);
    assert!(fm.create_face(latin30, &mut cx));
    assert!(fm.has_face(FontDesc::new(GREEK, 30)));
    fm.render_glyphs(latin30, "α");
    assert_eq!(cached(&fm, latin30, "α"), [(27, 27, -27)]);
}

#[test]
fn text_is_measured_again_when_a_fallback_is_added() {
    let mut ui = ui();
    let latin = FontDesc::new(LATIN, 10);
    assert!(ui.set_default_font(latin));
    ui.set_viewport(Size::new(400, 100));
    let root = ui.root();
    let ids = ui.inflate(root, "TBTextField: text: \"abαβγ\"\n").unwrap();
    ui.update();
    let before = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    assert!(ui.add_font_fallback(LATIN, GREEK));
    ui.update();
    let after = ui.preferred_size(ids[0], SizeConstraints::NONE).pref.w;
    assert_eq!(after - before, 3 * (9 - 3));
}

#[test]
#[cfg(feature = "default-font")]
fn bitmap_fonts_do_not_count_their_question_mark() {
    // The built-in font draws `?` for characters it lacks: those go to a fallback.
    let mut ui = ui();
    let default = ui.fonts().default_desc();
    assert!(!ui.fonts().face(default).is_box_font());
    let q = ui.text_width(default, "?");
    assert_eq!(ui.text_width(default, "α"), q, "a stand-in");
    assert!(ui.add_font_fallback(default.id, GREEK));
    assert!(ui.fonts().has_face(FontDesc::new(GREEK, default.size)));
    let alpha = ui.fonts().glyph_metrics(default, 'α').unwrap().advance;
    assert_eq!(alpha, 9 * i32::from(default.size) / 10);
    // Letters it has stay its own; a space too.
    assert_eq!(ui.fonts().glyph_metrics(default, 'a'), ui.fonts().face(default).glyph_metrics('a'));
    assert_eq!(ui.fonts().glyph_metrics(default, ' '), ui.fonts().face(default).glyph_metrics(' '));
}
