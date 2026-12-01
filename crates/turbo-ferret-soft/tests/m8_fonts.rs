//! M8: golden image of TrueType text: widgets of the default skin in a TrueType
//! font, and a heading with a blurred copy of itself behind it as a glow.
//! Bless with `BLESS=1 cargo test -p turbo-ferret-soft`.

mod common;

use common::assert_golden;
use turbo_ferret::font::BackgroundFont;
use turbo_ferret::geom::{Color, Point, Rect, Size};
use turbo_ferret::*;
use turbo_ferret_soft::SoftRenderer;
use turbo_ferret_ttf::TtfBackend;

const BG: Color = Color::rgb(40, 44, 52);

const SRC: &str = r#"
TBLayout: axis: y, distribution: gravity, position: left
	TBTextField: id: heading, text: "TrueType: Ágætis byrjun"
		font: size: 28
	TBTextField: text: "The quick brown fox jumps over the lazy dog. 0123456789"
	TBLayout
		TBButton: text: "Button"
		TBCheckBox: value: 1
		TBTextField: text: "Résumé (100%) — “quotes” & more"
	TBEditField: text: "An edit field", gravity: left right
	TBTextField: text: "Small print at nine pixels: illegible? Not quite."
		font: size: 9
"#;

#[test]
fn truetype_text_golden() {
    let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(440, 190);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(res)));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.fonts_mut().add_backend(Box::new(TtfBackend::new()));
    ui.add_font("DejaVu", "DejaVuSans.ttf");
    // The same file under a second name, for the blurred copy.
    ui.add_font("DejaVuGlow", "DejaVuSans.ttf");
    let (vera, glow) = (tbid!("DejaVu"), tbid!("DejaVuGlow"));
    for s in [9, 28] {
        assert!(ui.create_font_face(FontDesc::new(vera, s)));
    }
    assert!(ui.create_font_face(FontDesc::new(glow, 28)));
    assert!(ui.set_default_font(FontDesc::new(vera, 14)));
    assert!(ui.fonts_mut().set_blur_radius(FontDesc::new(glow, 28), 3));
    let background =
        BackgroundFont { desc: FontDesc::new(glow, 28), color: Color::rgb(0, 150, 255), offset: Point::new(0, 0) };
    assert!(ui.fonts_mut().set_background_font(FontDesc::new(vera, 28), Some(background)));

    ui.set_viewport(size);
    let root = ui.root();
    let ids = ui.inflate(root, SRC).unwrap();
    ui.set_rect(ids[0], Rect::new(10, 8, 420, 174));
    ui.update();

    // Measuring uses the TrueType advances.
    let face = ui.fonts().face(FontDesc::new(vera, 14));
    assert!(!face.is_box_font());
    assert_eq!((face.ascent(), face.descent(), face.height()), (13, 3, 16));
    assert_eq!(ui.text_width(FontDesc::new(vera, 14), "Button"), 47);

    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("truetype_text", &r);
}

/// Out of the box: a `Ui` with the default skin and no font loaded shows its text in
/// the built-in font.
#[test]
fn built_in_font_golden() {
    let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(360, 120);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(res)));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.set_viewport(size);
    let root = ui.root();
    let src = "TBLayout: axis: y, position: left\n\
        \tTBTextField: text: \"No font was loaded: this is the built-in one.\"\n\
        \tTBLayout\n\
        \t\tTBButton: text: \"Button\"\n\
        \t\tTBCheckBox: value: 1\n\
        \t\tTBTextField: text: \"Café, naïve, 100 % — ¿qué?\"\n\
        \tTBEditField: text: \"An edit field\", gravity: left right\n";
    let ids = ui.inflate(root, src).unwrap();
    ui.set_rect(ids[0], Rect::new(10, 8, 340, 104));
    ui.update();
    assert_eq!(ui.default_font(), FontDesc::new(turbo_ferret::font::DEFAULT_FONT, 14));

    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("built_in_font", &r);
}

/// The demo's color fonts: strips in Turbo Badger's format with a look baked in,
/// drawn as they are whatever the text color.
#[test]
fn color_strip_fonts_golden() {
    let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(430, 230);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(res)));
    ui.services_mut().log = None;
    ui.set_viewport(size);
    let root = ui.root();
    let mut y = 6;
    for (name, file, px, text) in [
        ("Glow", "demo_fonts/glow.tb.txt", 42u16, "Glow: Ferret 42"),
        ("Sunset", "demo_fonts/sunset.tb.txt", 30, "Sunset: Jumping quickly, 30"),
        ("Candy", "demo_fonts/candy.tb.txt", 48, "Candy: Ägg & jam"),
    ] {
        let id = ui.add_font(name, file);
        let fd = FontDesc::new(id, px);
        assert!(ui.create_font_face(fd));
        let t = ui.add(root, turbo_ferret::widgets::TextField::new(text));
        ui.set_font(t, Some(fd));
        let h = ui.fonts().face(fd).height();
        ui.set_rect(t, Rect::new(8, y, 420, h));
        y += h + 4;
    }
    ui.update();
    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("color_strip_fonts", &r);
}

/// PostScript (CFF) outlines: Source Code Pro from its `.otf` and, below each line,
/// from its `.ttf` (the same design with TrueType outlines), and a CID-keyed CJK
/// font. The test fonts live in `crates/turbo-ferret-ttf/tests/fonts`.
#[test]
fn cff_text_golden() {
    let root_dir = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(400, 150);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(root_dir)));
    ui.services_mut().log = None;
    ui.fonts_mut().add_backend(Box::new(TtfBackend::new()));
    let fonts = "crates/turbo-ferret-ttf/tests/fonts";
    ui.add_font("Otf", &format!("{fonts}/SourceCodePro-Regular.otf"));
    ui.add_font("Ttf", &format!("{fonts}/SourceCodePro-Regular.ttf"));
    ui.add_font("Cjk", &format!("{fonts}/TFTestCJK.otf"));
    let (otf, ttf, cjk) = (tbid!("Otf"), tbid!("Ttf"), tbid!("Cjk"));
    for (id, s) in [(otf, 13), (ttf, 13), (otf, 24), (ttf, 24), (cjk, 22)] {
        assert!(ui.create_font_face(FontDesc::new(id, s)), "{id:?} at {s}");
    }
    // The same advances from both builds.
    let line = "fn main() { let x = 0x1F; } // ß€@&";
    assert_eq!(ui.text_width(FontDesc::new(otf, 13), line), ui.text_width(FontDesc::new(ttf, 13), line));

    let src = format!(
        "TBLayout: axis: y, distribution: gravity, position: left, spacing: 2\n\
         \tTBTextField: text: \"{line}\"\n\t\tfont: name: Otf, size: 13\n\
         \tTBTextField: text: \"{line}\"\n\t\tfont: name: Ttf, size: 13\n\
         \tTBTextField: text: \"Sphinx of black quartz\"\n\t\tfont: name: Otf, size: 24\n\
         \tTBTextField: text: \"Sphinx of black quartz\"\n\t\tfont: name: Ttf, size: 24\n\
         \tTBTextField: text: \"日本語 中文 あいう アイウ 한국…\"\n\t\tfont: name: Cjk, size: 22\n"
    );
    ui.set_viewport(size);
    let root = ui.root();
    let ids = ui.inflate(root, &src).unwrap();
    ui.set_rect(ids[0], Rect::new(8, 6, 384, 138));
    ui.update();

    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("cff_text", &r);
}

/// Color glyphs: emoji from a CBDT, an sbix and a COLR font (the test fonts of
/// `crates/turbo-ferret-ttf/tests/fonts`), at two sizes, over the background.
#[test]
fn color_glyphs_golden() {
    let root_dir = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(300, 130);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(root_dir)));
    ui.services_mut().log = None;
    ui.fonts_mut().add_backend(Box::new(TtfBackend::new()));
    let fonts = "crates/turbo-ferret-ttf/tests/fonts";
    let mut src = String::from("TBLayout: axis: y, distribution: gravity, position: left, spacing: 4\n");
    for name in ["CBDT", "Sbix", "COLR"] {
        ui.add_font(name, &format!("{fonts}/TFTestEmoji{name}.ttf"));
        src.push_str("\tTBLayout: spacing: 12\n");
        for s in [16, 32] {
            assert!(ui.create_font_face(FontDesc::new(TbId::new(name), s)), "{name} at {s}");
            src.push_str(&format!(
                "\t\tTBTextField: text: \"\u{1F600}\u{2764}\u{1F44D}\u{1F980}\"\n\t\t\tfont: name: {name}, size: {s}\n"
            ));
        }
    }
    ui.set_viewport(size);
    let root = ui.root();
    let ids = ui.inflate(root, &src).unwrap();
    ui.set_rect(ids[0], Rect::new(8, 6, 284, 118));
    ui.update();

    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("color_glyphs", &r);
}

/// Fallback fonts: DejaVu Sans, with a CJK font (CFF outlines) and an emoji font
/// (CBDT bitmaps) for the characters it lacks, in widgets of the default skin. The
/// heart (U+2764) is DejaVu Sans's own, white: the font comes first.
#[test]
fn fallback_fonts_golden() {
    let root_dir = format!("{}/../..", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(360, 120);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(root_dir)));
    ui.services_mut().log = None;
    ui.load_skin("resources/default_skin/skin.tb.txt", None).unwrap();
    ui.fonts_mut().add_backend(Box::new(TtfBackend::new()));
    let fonts = "crates/turbo-ferret-ttf/tests/fonts";
    let text = ui.add_font("Text", "resources/DejaVuSans.ttf");
    let cjk = ui.add_font("Cjk", &format!("{fonts}/TFTestCJK.otf"));
    let emoji = ui.add_font("Emoji", &format!("{fonts}/TFTestEmojiCBDT.ttf"));
    assert!(ui.set_default_font(FontDesc::new(text, 14)));
    assert!(ui.create_font_face(FontDesc::new(text, 24)));
    assert!(ui.add_font_fallback(text, cjk));
    assert!(ui.add_font_fallback(text, emoji));
    for s in [14, 24] {
        assert!(ui.fonts().has_face(FontDesc::new(cjk, s)) && ui.fonts().has_face(FontDesc::new(emoji, s)));
    }
    // The line height stays DejaVu Sans's.
    assert_eq!(ui.font_height(FontDesc::new(text, 14)), 16);

    let src = "TBLayout: axis: y, distribution: gravity, position: left\n\
               \tTBTextField: text: \"Fallback: 日本語 and \u{1F600}\u{2764}\"\n\t\tfont: size: 24\n\
               \tTBButton: text: \"OK \u{1F44D} 中文\"\n\
               \tTBEditField: text: \"Edit: 世界 \u{1F980} crab\", gravity: left right\n";
    ui.set_viewport(size);
    let root = ui.root();
    let ids = ui.inflate(root, src).unwrap();
    ui.set_rect(ids[0], Rect::new(8, 6, 344, 108));
    ui.update();

    let mut r = SoftRenderer::new(size);
    r.clear(BG);
    ui.paint(&mut r);
    assert_golden("fallback_fonts", &r);
}
