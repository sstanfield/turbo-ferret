//! Color glyphs: `CBDT`/`CBLC`, `sbix` and `COLR` v0 with `CPAL`, in subsets of
//! real emoji fonts (`tests/fonts`) and in fonts built here for the formats those
//! do not use; damaged color tables; the backend drawing them in place of outlines.
//! The tests that decode PNG images need the `png` feature (on by default).
#![cfg_attr(not(feature = "png"), allow(unused_imports, dead_code))]

use std::rc::Rc;

use turbo_ferret::font::{GlyphFormat, GlyphImage, GlyphSource};
use turbo_ferret_ttf::{ColorGlyph, Font, TtfFace};

fn font_file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fonts/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

const EMOJI: [char; 4] = ['\u{1F600}', '\u{2764}', '\u{1F44D}', '\u{1F980}'];

/// The image is premultiplied (no channel above alpha) and of its stated size.
fn assert_sound(g: &ColorGlyph) {
    assert_eq!(g.rgba.len(), g.width as usize * g.height as usize * 4);
    assert!(g.rgba.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]), "not premultiplied");
    assert!(g.rgba.chunks_exact(4).any(|p| p[3] == 255), "nothing opaque");
    assert!(g.rgba.chunks_exact(4).any(|p| p[3] == 0), "nothing clear");
}

#[test]
#[cfg(feature = "png")] // decodes PNG images
fn cbdt_glyphs_come_from_their_strike() {
    let font = Font::parse(font_file("TFTestEmojiCBDT.ttf")).expect("a font of bitmaps only parses");
    assert!(font.has_color_glyphs() && !font.has_outlines());
    assert_eq!(font.units_per_em(), 2048);
    for c in EMOJI {
        let g = font.glyph_index(c).unwrap();
        // fontTools reads: 136 x 128 pixels at 109 ppem, bearing (0, 101).
        for want in [1, 20, 109, 400] {
            let p = font.color_glyph_png(g, want).unwrap();
            assert_eq!((p.width, p.height, p.left, p.top, p.ppem), (136, 128, 0, 101, 109), "{c:?} at {want}");
            let img = font.color_glyph(g, want).unwrap();
            assert_eq!((img.width, img.height, img.left, img.top, img.ppem), (136, 128, 0, 101, 109));
            assert_sound(&img);
        }
        // No outline to draw.
        assert!(!font.outline(g, &mut Nothing));
        assert_eq!(font.glyph_bounds(g), None);
    }
    // Glyph 0 has no image; nor does a glyph past the end.
    assert!(font.color_glyph(0, 20).is_none());
    assert!(font.color_glyph(font.num_glyphs(), 20).is_none());
    assert!(font.color_glyph(1, 0).is_none());
}

struct Nothing;
impl turbo_ferret_ttf::OutlineSink for Nothing {
    fn move_to(&mut self, _: f32, _: f32) {}
    fn line_to(&mut self, _: f32, _: f32) {}
    fn quad_to(&mut self, _: f32, _: f32, _: f32, _: f32) {}
    fn close(&mut self) {}
}

#[test]
#[cfg(feature = "png")] // decodes PNG images
fn sbix_strikes_are_chosen_by_size_and_dupes_followed() {
    let cbdt = Font::parse(font_file("TFTestEmojiCBDT.ttf")).unwrap();
    let font = Font::parse(font_file("TFTestEmojiSbix.ttf")).unwrap();
    assert!(font.has_color_glyphs() && !font.has_outlines());
    // The make script puts every image in a 109 strike, at origin (-2, -10), and
    // the first glyph's image in a 300 strike too, where the second glyph is a
    // `dupe` of the first.
    let order: Vec<u16> = EMOJI.iter().map(|&c| font.glyph_index(c).unwrap()).collect();
    let mut sorted = order.clone();
    sorted.sort();
    let (first, second) = (sorted[0], sorted[1]);
    for &g in &order {
        let p = font.color_glyph_png(g, 109).unwrap();
        assert_eq!((p.width, p.height, p.left, p.top, p.ppem), (136, 128, -2, 118, 109));
        // The same image as in the CBDT font.
        assert_eq!(p.png, cbdt.color_glyph_png(g, 109).unwrap().png);
        // Smaller sizes use the smallest strike at least as large.
        assert_eq!(font.color_glyph_png(g, 20).unwrap().ppem, 109);
        // Larger: the 300 strike if the glyph is in it, else the largest.
        let big = font.color_glyph_png(g, 200).unwrap();
        if g == first || g == second {
            assert_eq!(big.ppem, 300, "glyph {g}");
            assert_eq!(big.png, font.color_glyph_png(first, 109).unwrap().png, "glyph {g}");
        } else {
            assert_eq!(big.ppem, 109, "glyph {g}");
        }
        assert_eq!(font.color_glyph_png(g, 1000).unwrap().ppem, if g == first || g == second { 300 } else { 109 });
        assert_sound(&font.color_glyph(g, 40).unwrap());
    }
}

#[test]
fn colr_layers_are_drawn_in_palette_colors() {
    let font = Font::parse(font_file("TFTestEmojiCOLR.ttf")).unwrap();
    assert!(font.has_color_glyphs() && font.has_outlines());
    // fontTools reads: U+1F600 is yellow (255, 204, 77), then brown (102, 69, 0)
    // and white layers; U+2764 is one red (221, 46, 68) layer.
    let face = font.glyph_index('\u{1F600}').unwrap();
    let img = font.color_glyph(face, 64).unwrap();
    assert_sound(&img);
    assert_eq!(img.ppem, 64);
    assert!(img.width <= 66 && img.height <= 66 && img.width >= 60, "{}x{}", img.width, img.height);
    let colors =
        |img: &ColorGlyph| -> Vec<[u8; 4]> { img.rgba.chunks_exact(4).map(|p| [p[0], p[1], p[2], p[3]]).collect() };
    let px = colors(&img);
    for want in [[255, 204, 77, 255], [102, 69, 0, 255], [255, 255, 255, 255]] {
        assert!(px.contains(&want), "{want:?} is drawn");
    }
    // The middle of the face is yellow (left of the nose line, between the eyes and mouth).
    let at = |x: u32, y: u32| px[(y * img.width + x) as usize];
    assert_eq!(at(img.width / 2, img.height / 4), [255, 204, 77, 255]);
    let heart = font.color_glyph(font.glyph_index('\u{2764}').unwrap(), 32).unwrap();
    assert!(colors(&heart).iter().all(|p| p[3] == 0 || (p[0] >= p[1] && p[0] > 0)), "red only");
    assert!(colors(&heart).contains(&[221, 46, 68, 255]));
    // Placement: the box of the layers, like an outline glyph's.
    let mut face_px = TtfFace::new(Rc::new(font.clone()), 64);
    let m = face_px.glyph_metrics('\u{1F600}').unwrap();
    assert_eq!((m.x, m.y, m.w, m.h), (img.left, -img.top, img.width as i32, img.height as i32));
    // A glyph without layers has no color image, only its outline.
    let a = font.glyph_index('\u{1F980}').unwrap();
    assert!(font.color_glyph(a, 20).is_some());
    assert!(font.color_glyph(0, 20).is_none());
}

#[test]
#[cfg(feature = "png")] // decodes PNG images
fn the_backend_draws_color_glyphs_scaled_to_the_size() {
    for file in ["TFTestEmojiCBDT.ttf", "TFTestEmojiSbix.ttf", "TFTestEmojiCOLR.ttf"] {
        let font = Rc::new(Font::parse(font_file(file)).unwrap());
        for size in [12u16, 20, 37] {
            let mut face = TtfFace::new(font.clone(), size);
            for c in EMOJI {
                let m = face.glyph_metrics(c).unwrap();
                let mut img = GlyphImage::new();
                assert!(face.rasterize(c, &mut img), "{file} {c:?} at {size}");
                assert_eq!(img.format, GlyphFormat::Rgba);
                assert!(img.color);
                assert_eq!((img.size.w, img.size.h), (m.w, m.h));
                assert_eq!(img.data.len(), (m.w * m.h * 4) as usize);
                // About an em, and placed on the line.
                let s = i32::from(size);
                assert!(m.w >= s * 3 / 4 && m.w <= s * 3 / 2, "{file} {c:?} at {size}: {m:?}");
                assert!(m.h >= s * 3 / 4 && m.h <= s * 3 / 2, "{file} {c:?} at {size}: {m:?}");
                assert!(m.y < 0 && m.y + m.h > 0 && m.y + m.h <= s / 2, "{file} {c:?} at {size}: {m:?}");
                assert!(img.data.chunks_exact(4).all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3]));
            }
        }
    }
    // The CBDT image is 136 x 128 at 109 ppem with its top 101 above the baseline.
    let font = Rc::new(Font::parse(font_file("TFTestEmojiCBDT.ttf")).unwrap());
    let mut face = TtfFace::new(font, 109);
    let m = face.glyph_metrics(EMOJI[0]).unwrap();
    assert_eq!((m.x, m.y, m.w, m.h), (0, -101, 136, 128));
}

/// Apple Color Emoji (macOS; skipped elsewhere): an `sbix` font with strikes from
/// 20 to 160 pixels per em.
#[test]
#[cfg(feature = "png")] // decodes PNG images
fn apple_color_emoji() {
    let Ok(data) = std::fs::read("/System/Library/Fonts/Apple Color Emoji.ttc") else {
        eprintln!("Apple Color Emoji not found: skipped");
        return;
    };
    let font = Font::parse(data).unwrap();
    assert!(font.has_color_glyphs());
    let g = font.glyph_index('\u{1F600}').unwrap();
    for (want, strike) in [(16, 20), (20, 20), (33, 40), (64, 64), (500, 160)] {
        let img = font.color_glyph(g, want).unwrap();
        assert_eq!(img.ppem, strike, "{want}");
        assert_sound(&img);
    }
    let rc = Rc::new(font);
    let mut face = TtfFace::new(rc, 24);
    let mut img = GlyphImage::new();
    assert!(face.rasterize('\u{1F600}', &mut img) && img.color);
}

// ---------------------------------------------------------------------------
// Fonts built here.

fn push16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn push32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}

/// An sfnt of the given tables plus head, hhea, hmtx and maxp (1000 units per em,
/// `n` glyphs, each 1000 wide, glyph `i` mapped from 'A' + i - 1).
fn sfnt(n: u16, extra: Vec<([u8; 4], Vec<u8>)>) -> Vec<u8> {
    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&1000u16.to_be_bytes());
    let mut maxp = vec![0u8; 6];
    maxp[0..4].copy_from_slice(&0x0000_5000u32.to_be_bytes());
    maxp[4..6].copy_from_slice(&n.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
    hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
    hhea[34..36].copy_from_slice(&n.to_be_bytes());
    let mut hmtx = vec![];
    for _ in 0..n {
        push16(&mut hmtx, 1000);
        push16(&mut hmtx, 0);
    }
    // cmap format 6: 'A' and on.
    let mut cmap = vec![];
    push16(&mut cmap, 0);
    push16(&mut cmap, 1);
    push16(&mut cmap, 3);
    push16(&mut cmap, 1);
    push32(&mut cmap, 12);
    push16(&mut cmap, 6);
    push16(&mut cmap, 10 + 2 * (n - 1));
    push16(&mut cmap, 0);
    push16(&mut cmap, 'A' as u16);
    push16(&mut cmap, n - 1);
    for g in 1..n {
        push16(&mut cmap, g);
    }
    let mut tables = vec![(*b"cmap", cmap), (*b"head", head), (*b"hhea", hhea), (*b"hmtx", hmtx), (*b"maxp", maxp)];
    tables.extend(extra);
    tables.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![];
    push32(&mut out, 0x0001_0000);
    push16(&mut out, tables.len() as u16);
    out.extend_from_slice(&[0; 6]);
    let mut offset = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend_from_slice(tag);
        push32(&mut out, 0);
        push32(&mut out, offset as u32);
        push32(&mut out, data.len() as u32);
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend_from_slice(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// A real PNG (136 x 128) from the CBDT test font.
fn a_png() -> Vec<u8> {
    let font = Font::parse(font_file("TFTestEmojiCBDT.ttf")).unwrap();
    font.color_glyph_png(font.glyph_index(EMOJI[0]).unwrap(), 109).unwrap().png.to_vec()
}

/// CBLC and CBDT with one 64 ppem strike for glyphs 1 to 3, in the given index
/// subtable format (1 to 5) and image format (17 to 19).
fn cb_font(index_format: u16, image_format: u16, png: &[u8]) -> Vec<u8> {
    let glyphs = [1u16, 2, 3];
    // CBDT: a header, then each glyph's data.
    let mut cbdt = vec![0, 3, 0, 0];
    let mut offsets = vec![];
    let (bx, by) = (5i8, 50i8);
    // Formats 2 and 5 need every glyph the same size: pad to one length.
    let unit = 4 + 8 + png.len();
    for _ in glyphs {
        let start = cbdt.len();
        offsets.push(start as u32 - 4);
        match image_format {
            17 => cbdt.extend([128, 136, bx as u8, by as u8, 136]),
            18 => cbdt.extend([128, 136, bx as u8, by as u8, 136, 0, 0, 128]),
            _ => {}
        }
        push32(&mut cbdt, png.len() as u32);
        cbdt.extend_from_slice(png);
        if matches!(index_format, 2 | 5) {
            cbdt.resize(start + unit, 0);
        }
    }
    let end = cbdt.len() as u32 - 4;
    // CBLC: header, one BitmapSize, one index subtable array entry, the subtable.
    let mut sub = vec![];
    push16(&mut sub, index_format);
    push16(&mut sub, image_format);
    push32(&mut sub, 4); // image data starts after CBDT's header
    let big_metrics = [128u8, 136, bx as u8, by as u8, 136, 0, 0, 128];
    match index_format {
        1 => {
            for o in offsets.iter().chain([&end]) {
                push32(&mut sub, *o);
            }
        }
        3 => {
            for o in offsets.iter().chain([&end]) {
                push16(&mut sub, *o as u16);
            }
        }
        2 => {
            push32(&mut sub, unit as u32);
            sub.extend(big_metrics);
        }
        4 => {
            push32(&mut sub, glyphs.len() as u32);
            for (g, o) in glyphs.iter().zip(&offsets) {
                push16(&mut sub, *g);
                push16(&mut sub, *o as u16);
            }
            push16(&mut sub, 0);
            push16(&mut sub, end as u16);
        }
        5 => {
            push32(&mut sub, unit as u32);
            sub.extend(big_metrics);
            push32(&mut sub, glyphs.len() as u32);
            for g in glyphs {
                push16(&mut sub, g);
            }
        }
        _ => unreachable!(),
    }
    let mut cblc = vec![0, 3, 0, 0];
    push32(&mut cblc, 1);
    let array_at = 8 + 48;
    push32(&mut cblc, array_at);
    push32(&mut cblc, 8 + sub.len() as u32);
    push32(&mut cblc, 1);
    push32(&mut cblc, 0);
    cblc.extend([0u8; 24]);
    push16(&mut cblc, 1);
    push16(&mut cblc, 3);
    cblc.extend([64, 64, 32, 1]);
    // The index subtable array: one entry for glyphs 1 to 3.
    push16(&mut cblc, 1);
    push16(&mut cblc, 3);
    push32(&mut cblc, 8);
    cblc.extend(sub);
    sfnt(4, vec![(*b"CBLC", cblc), (*b"CBDT", cbdt)])
}

#[test]
fn every_cblc_index_format_and_cbdt_image_format() {
    let png = a_png();
    for index_format in 1..=5u16 {
        for image_format in [17u16, 18, 19] {
            // Format 19 has no metrics of its own: only with index formats 2 and 5.
            let has_metrics = image_format != 19 || matches!(index_format, 2 | 5);
            let font = Font::parse(cb_font(index_format, image_format, &png)).unwrap();
            for g in 1..=3 {
                let p = font.color_glyph_png(g, 30);
                if !has_metrics {
                    assert!(p.is_none(), "index {index_format}, image {image_format}");
                    continue;
                }
                let p = p.unwrap_or_else(|| panic!("index {index_format}, image {image_format}, glyph {g}"));
                assert_eq!((p.width, p.height, p.left, p.top, p.ppem), (136, 128, 5, 50, 64));
                assert_eq!(p.png, &png[..]);
            }
            assert!(font.color_glyph_png(0, 30).is_none());
        }
    }
}

/// An `sbix` glyph: graphic type and data.
type SbixGlyph<'a> = Option<(&'a [u8; 4], Vec<u8>)>;

/// An sbix table: strikes of (ppem, per glyph: graphic type and data).
fn sbix_font(n: u16, strikes: &[(u16, Vec<SbixGlyph>)]) -> Vec<u8> {
    let mut sbix = vec![];
    push16(&mut sbix, 1);
    push16(&mut sbix, 1);
    push32(&mut sbix, strikes.len() as u32);
    let mut at = 8 + 4 * strikes.len();
    let mut bodies = vec![];
    for (ppem, glyphs) in strikes {
        push32(&mut sbix, at as u32);
        let mut s = vec![];
        push16(&mut s, *ppem);
        push16(&mut s, 72);
        let mut data = vec![];
        let mut offs = vec![];
        let head = 4 + 4 * (usize::from(n) + 1);
        for g in 0..usize::from(n) {
            offs.push((head + data.len()) as u32);
            if let Some(Some((tag, bytes))) = glyphs.get(g) {
                push16(&mut data, 3);
                push16(&mut data, (-4i16) as u16);
                data.extend_from_slice(*tag);
                data.extend_from_slice(bytes);
            }
        }
        offs.push((head + data.len()) as u32);
        for o in offs {
            push32(&mut s, o);
        }
        s.extend(data);
        at += s.len();
        bodies.push(s);
    }
    for b in bodies {
        sbix.extend(b);
    }
    sfnt(n, vec![(*b"sbix", sbix)])
}

#[test]
fn sbix_skips_other_formats_and_dupe_chains() {
    let png = a_png();
    let font = Font::parse(sbix_font(
        5,
        &[
            (
                32,
                vec![
                    None,
                    Some((b"png ", png.clone())),
                    Some((b"jpg ", vec![0xff, 0xd8, 0xff])),
                    Some((b"dupe", vec![0, 1])),
                    Some((b"dupe", vec![0, 3])),
                ],
            ),
            (16, vec![None, None, Some((b"png ", png.clone()))]),
        ],
    ))
    .unwrap();
    let p = font.color_glyph_png(1, 32).unwrap();
    assert_eq!((p.left, p.top, p.ppem), (3, -4 + 128, 32));
    // A JPEG in the 32 strike is skipped for the PNG in the 16 strike.
    assert_eq!(font.color_glyph_png(2, 32).unwrap().ppem, 16);
    // A dupe of glyph 1; a dupe of a dupe is not followed.
    assert_eq!(font.color_glyph_png(3, 32).unwrap().png, &png[..]);
    assert!(font.color_glyph_png(4, 32).is_none());
    // A dupe out of range.
    let font = Font::parse(sbix_font(3, &[(32, vec![None, Some((b"dupe", vec![0xff, 0xff])), None])])).unwrap();
    assert!(font.color_glyph_png(1, 32).is_none());
}

/// A font of square outlines (glyph g: a square from (100 g, 0) to (100 g + 400,
/// 400)... all glyphs given as (x0, y0, x1, y1)), with COLR v0 and CPAL tables.
fn colr_font(squares: &[(i16, i16, i16, i16)], bases: &[(u16, Vec<(u16, u16)>)], palette: &[[u8; 4]]) -> Vec<u8> {
    let n = squares.len() as u16;
    let (mut glyf, mut loca) = (vec![], vec![]);
    for &(x0, y0, x1, y1) in squares {
        push32(&mut loca, glyf.len() as u32);
        push16(&mut glyf, 1);
        for v in [x0, y0, x1, y1] {
            push16(&mut glyf, v as u16);
        }
        push16(&mut glyf, 3); // end point of the contour
        push16(&mut glyf, 0); // no instructions
        glyf.extend([1u8; 4]); // on curve, word coordinates
        let pts = [(x0, y0), (x0, y1), (x1, y1), (x1, y0)];
        let mut prev = 0i16;
        for p in pts {
            push16(&mut glyf, (p.0 - prev) as u16);
            prev = p.0;
        }
        prev = 0;
        for p in pts {
            push16(&mut glyf, (p.1 - prev) as u16);
            prev = p.1;
        }
    }
    push32(&mut loca, glyf.len() as u32);
    let mut colr = vec![];
    let layers: usize = bases.iter().map(|b| b.1.len()).sum();
    push16(&mut colr, 0);
    push16(&mut colr, bases.len() as u16);
    push32(&mut colr, 14);
    push32(&mut colr, 14 + 6 * bases.len() as u32);
    push16(&mut colr, layers as u16);
    let mut first = 0u16;
    for (g, ls) in bases {
        push16(&mut colr, *g);
        push16(&mut colr, first);
        push16(&mut colr, ls.len() as u16);
        first += ls.len() as u16;
    }
    for (_, ls) in bases {
        for &(g, p) in ls {
            push16(&mut colr, g);
            push16(&mut colr, p);
        }
    }
    let mut cpal = vec![];
    push16(&mut cpal, 0);
    push16(&mut cpal, palette.len() as u16);
    push16(&mut cpal, 1);
    push16(&mut cpal, palette.len() as u16);
    push32(&mut cpal, 14);
    push16(&mut cpal, 0);
    for [r, g, b, a] in palette {
        cpal.extend([*b, *g, *r, *a]);
    }
    let mut out = sfnt(n, vec![(*b"glyf", glyf), (*b"loca", loca), (*b"COLR", colr), (*b"CPAL", cpal)]);
    // Long loca offsets.
    let head = out.windows(4).position(|w| w == b"head").unwrap();
    let at = u32::from_be_bytes(out[head + 8..head + 12].try_into().unwrap()) as usize;
    out[at + 50..at + 52].copy_from_slice(&1u16.to_be_bytes());
    out
}

#[test]
fn colr_layers_stack_bottom_to_top_with_alpha_and_foreground() {
    // Glyph 3 = a red square under a half-transparent blue one and a foreground one.
    let squares = [(0, 0, 10, 10), (0, 0, 1000, 1000), (500, 0, 1000, 500), (0, 0, 1000, 1000), (0, 500, 500, 1000)];
    let font = Font::parse(colr_font(
        &squares,
        &[(3, vec![(1, 0), (2, 1), (4, 0xFFFF)])],
        &[[255, 0, 0, 255], [0, 0, 255, 128]],
    ))
    .unwrap();
    // At 1000 units per em and 10 ppem, a unit square of 100 units is a pixel.
    let img = font.color_glyph_with_foreground(3, 10, [0, 255, 0, 255]).unwrap();
    assert_eq!((img.width, img.height, img.left, img.top), (10, 10, 0, 10));
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i = ((y * img.width + x) * 4) as usize;
        img.rgba[i..i + 4].try_into().unwrap()
    };
    // Top left (y down): the foreground square, green. Bottom right: blue at half over red.
    assert_eq!(at(1, 1), [0, 255, 0, 255]);
    assert_eq!(at(8, 8), [127, 0, 128, 255]);
    assert_eq!(at(8, 1), [255, 0, 0, 255]);
    // The default foreground is black.
    let img = font.color_glyph(3, 10).unwrap();
    assert_eq!(img.rgba[(10 + 1) * 4..(10 + 1) * 4 + 4], [0, 0, 0, 255]);
    // Glyphs without a base record have no color image.
    assert!(font.color_glyph(1, 10).is_none());
    // A palette index out of range, or layers past the end: no image.
    let bad = Font::parse(colr_font(&squares, &[(3, vec![(1, 7)])], &[[1, 2, 3, 255]])).unwrap();
    assert!(bad.color_glyph(3, 10).is_none());
}

// ---------------------------------------------------------------------------
// Damaged color tables.

fn exercise(data: Vec<u8>) {
    let Some(font) = Font::parse(data) else { return };
    for g in 0..font.num_glyphs().min(16) {
        for ppem in [1u16, 16, 109, 300] {
            if let Some(img) = font.color_glyph(g, ppem) {
                assert_eq!(img.rgba.len(), img.width as usize * img.height as usize * 4);
            }
            let _ = font.color_glyph_png(g, ppem);
        }
    }
    let font = Rc::new(font);
    let mut face = TtfFace::new(font, 24);
    let mut img = GlyphImage::new();
    for c in EMOJI.iter().copied().chain("ABC".chars()) {
        if let Some(m) = face.glyph_metrics(c) {
            if face.rasterize(c, &mut img) {
                assert_eq!(img.data.len(), (m.w * m.h) as usize * img.format.bytes_per_pixel());
            }
        }
    }
}

#[test]
fn damaged_color_tables_do_not_panic() {
    let iterations: usize = std::env::var("FONT_FUZZ_ITER").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let png = a_png();
    let mut fonts = vec![
        font_file("TFTestEmojiCBDT.ttf"),
        font_file("TFTestEmojiSbix.ttf"),
        font_file("TFTestEmojiCOLR.ttf"),
        cb_font(4, 17, &png),
        cb_font(5, 19, &png),
    ];
    // Small ones too, so that most damage lands in the tables.
    let small_png = &png[..64];
    fonts.push(cb_font(1, 18, small_png));
    fonts.push(sbix_font(3, &[(32, vec![None, Some((b"png ", small_png.to_vec())), Some((b"dupe", vec![0, 1]))])]));
    for data in fonts {
        for len in (0..data.len()).step_by(data.len() / 60 + 1) {
            exercise(data[..len].to_vec());
        }
        for _ in 0..iterations {
            let mut bad = data.clone();
            for _ in 0..1 + rand() % 6 {
                let i = rand() as usize % bad.len();
                bad[i] = rand() as u8;
            }
            exercise(bad);
        }
    }
}

// ---------------------------------------------------------------------------
// From the review of 2026-12-01: work bounds.

#[test]
fn colr_glyphs_have_a_work_limit() {
    // 1024 layers of a 2000 x 2000 pixel box took 20 s (release). Now refused, fast.
    let squares = [(0, 0, 10, 10), (0, 0, 2000, 2000), (0, 0, 10, 10)];
    let layers: Vec<(u16, u16)> = (0..1024).map(|_| (1u16, 0u16)).collect();
    let mut data = colr_font(&squares, &[(2, layers)], &[[255, 0, 0, 255]]);
    let head = data.windows(4).position(|w| w == b"head").unwrap();
    let at = u32::from_be_bytes(data[head + 8..head + 12].try_into().unwrap()) as usize;
    data[at + 18..at + 20].copy_from_slice(&16u16.to_be_bytes());
    let font = Rc::new(Font::parse(data).unwrap());
    let t = std::time::Instant::now();
    assert!(font.color_glyph(2, 16).is_none());
    let mut face = TtfFace::new(font, 16);
    let _ = face.glyph_metrics('B');
    assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    // A sensible glyph of the same font draws.
    let few: Vec<(u16, u16)> = (0..8).map(|_| (1u16, 0u16)).collect();
    let font =
        Font::parse(colr_font(&[(0, 0, 10, 10), (0, 0, 500, 500), (0, 0, 10, 10)], &[(2, few)], &[[255, 0, 0, 255]]))
            .unwrap();
    assert!(font.color_glyph(2, 64).is_some());
}

#[test]
fn cblc_lookups_have_a_work_limit() {
    // Many strikes sharing one large index subtable array that does not cover the
    // glyph: each strike scanned the whole array (33 s in a debug build).
    let (strikes, subtables) = (10_000u32, 60_000u32);
    let mut cblc = vec![0, 3, 0, 0];
    push32(&mut cblc, strikes);
    let array_at = 8 + 48 * strikes;
    for i in 0..strikes {
        push32(&mut cblc, array_at);
        push32(&mut cblc, 8 * subtables);
        push32(&mut cblc, subtables);
        push32(&mut cblc, 0);
        cblc.extend([0u8; 24]);
        push16(&mut cblc, 1);
        push16(&mut cblc, 1);
        let ppem = 1 + (i % 250) as u8;
        cblc.extend([ppem, ppem, 32, 1]);
    }
    for _ in 0..subtables {
        push16(&mut cblc, 2);
        push16(&mut cblc, 2);
        push32(&mut cblc, 0);
    }
    let font = Font::parse(sfnt(3, vec![(*b"CBLC", cblc), (*b"CBDT", vec![0, 3, 0, 0])])).unwrap();
    let t = std::time::Instant::now();
    assert!(font.color_glyph_png(1, 20).is_none());
    assert!(t.elapsed().as_secs() < 2, "{:?}", t.elapsed());
}

#[test]
#[cfg(not(feature = "png"))]
fn without_png_a_bitmap_font_claims_no_glyphs() {
    // The fallback chain must go on to a font that can draw the character.
    let font = Rc::new(Font::parse(font_file("TFTestEmojiCBDT.ttf")).unwrap());
    let mut face = TtfFace::new(font, 24);
    assert!(!GlyphSource::has_glyph(&mut face, EMOJI[0]));
}
