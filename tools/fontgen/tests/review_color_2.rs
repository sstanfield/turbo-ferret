//! Review (2026-12-01): color glyphs (deviation 62) are refused, tiny strip sizes,
//! CFF fonts.

use std::rc::Rc;
use turbo_ferret::font::{GlyphFormat, GlyphImage, GlyphSource};
use turbo_ferret_fontgen::{Error, Options, StripStyle, generate, generate_strip};
use turbo_ferret_ttf::{Font, TtfFace};

fn font(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/../../crates/turbo-ferret-ttf/tests/fonts/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

#[test]
fn color_glyphs_are_refused() {
    for name in ["TFTestEmojiCOLR.ttf", "TFTestEmojiCBDT.ttf"] {
        let data = font(name);
        let c = '\u{1F600}';
        let mut face = TtfFace::new(Rc::new(Font::parse(data.clone()).unwrap()), 32);
        let mut img = GlyphImage::new();
        assert!(face.rasterize(c, &mut img));
        assert_eq!(img.format, GlyphFormat::Rgba);
        // Copying RGBA rows as coverage gave garbage silhouettes; now an error.
        let opts = Options { stem: "e".into(), sizes: vec![32], chars: vec![c] };
        assert_eq!(generate(&data, &opts).err(), Some(Error::ColorGlyph(c)), "{name}");
        let strip = generate_strip(&data, &opts, &StripStyle::SHADOW);
        assert_eq!(strip.err(), Some(Error::ColorGlyph(c)), "{name}");
    }
}

/// Tiny sizes in the strip format: `(baseline as usize).min(height) - 1` with a
/// baseline of 0.
#[test]
fn strip_at_tiny_sizes() {
    let data = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../resources/DejaVuSans.ttf")).unwrap();
    for size in 1..=3u16 {
        let r = std::panic::catch_unwind(|| {
            turbo_ferret_fontgen::generate_strip(
                &data,
                &Options { stem: "t".into(), sizes: vec![size], chars: "Ag".chars().collect() },
                &turbo_ferret_fontgen::StripStyle::SHADOW,
            )
            .map(|o| o.strips.len())
        });
        println!("size {size}: {:?}", r.as_ref().map_err(|_| "panicked"));
        assert!(r.is_ok(), "size {size} panicked");
    }
}

/// CFF fonts are read (deviation 61), and the error text no longer says otherwise.
#[test]
fn cff_fonts_are_accepted() {
    let data = font("SourceCodePro-Regular.otf");
    let out = generate(&data, &Options { stem: "s".into(), sizes: vec![14], chars: "AB".chars().collect() });
    println!("otf: {:?}", out.as_ref().map(|o| o.bitmaps.len()));
    println!("NotAFont says: {}", turbo_ferret_fontgen::Error::NotAFont);
    assert!(out.is_ok());
    assert!(!turbo_ferret_fontgen::Error::NotAFont.to_string().contains("not supported"));
}
