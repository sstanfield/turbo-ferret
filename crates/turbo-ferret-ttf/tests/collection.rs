//! Fonts in a `.ttc` collection: `Font::collection_len` and `Font::parse_index`, on
//! a collection built here from DejaVu Sans Mono Regular and Bold (`tests/fonts`).

use turbo_ferret_ttf::{Font, OutlineSink};

fn font_file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fonts/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn u32_at(d: &[u8], o: usize) -> u32 {
    u32::from_be_bytes(d[o..o + 4].try_into().unwrap())
}

/// A `ttcf` collection (version 1) of single-font files. Each font's bytes are
/// copied whole, and the table offsets of its directory moved by where it lands:
/// in a collection they count from the start of the file.
fn build_ttc(fonts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"ttcf");
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&(fonts.len() as u32).to_be_bytes());
    let header = 12 + 4 * fonts.len();
    let mut at = header.next_multiple_of(4);
    let mut starts = Vec::new();
    for f in fonts {
        starts.push(at);
        at = (at + f.len()).next_multiple_of(4);
    }
    for s in &starts {
        out.extend_from_slice(&(*s as u32).to_be_bytes());
    }
    for (f, &start) in fonts.iter().zip(&starts) {
        out.resize(start, 0);
        let mut copy = f.to_vec();
        let num_tables = u16::from_be_bytes([f[4], f[5]]) as usize;
        for i in 0..num_tables {
            let rec = 12 + 16 * i;
            let offset = u32_at(f, rec + 8) + start as u32;
            copy[rec + 8..rec + 12].copy_from_slice(&offset.to_be_bytes());
        }
        out.extend_from_slice(&copy);
    }
    out
}

/// Records an outline as text, to compare two outlines exactly.
#[derive(Default)]
struct Record(Vec<String>);

impl OutlineSink for Record {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("M{x},{y}"));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.push(format!("L{x},{y}"));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.push(format!("Q{cx},{cy},{x},{y}"));
    }
    fn close(&mut self) {
        self.0.push("Z".into());
    }
}

fn outline(font: &Font, glyph: u16) -> Vec<String> {
    let mut r = Record::default();
    font.outline(glyph, &mut r);
    r.0
}

/// Every glyph of `a` and `b` reads the same: metrics, character map, advances,
/// boxes and outlines.
fn assert_same_font(a: &Font, b: &Font) {
    assert_eq!(a.num_glyphs(), b.num_glyphs());
    assert_eq!(a.units_per_em(), b.units_per_em());
    assert_eq!((a.ascent(), a.descent(), a.line_gap()), (b.ascent(), b.descent(), b.line_gap()));
    for c in (' '..='~').chain('\u{a0}'..='\u{17f}').chain("─│┼█▒€…".chars()) {
        assert_eq!(a.glyph_index(c), b.glyph_index(c), "glyph of {c:?}");
    }
    for g in 0..a.num_glyphs() {
        assert_eq!(a.advance_width(g), b.advance_width(g), "advance of glyph {g}");
        assert_eq!(a.glyph_bounds(g), b.glyph_bounds(g), "box of glyph {g}");
        assert_eq!(outline(a, g), outline(b, g), "outline of glyph {g}");
    }
}

#[test]
fn a_collection_holds_each_font_unchanged() {
    let regular = font_file("DejaVuSansMono.ttf");
    let bold = font_file("DejaVuSansMono-Bold.ttf");
    let ttc = build_ttc(&[&regular, &bold]);

    assert_eq!(Font::collection_len(&regular), 1);
    assert_eq!(Font::collection_len(&ttc), 2);

    let alone = [Font::parse(regular.clone()).unwrap(), Font::parse(bold.clone()).unwrap()];
    for (i, alone) in alone.iter().enumerate() {
        let inside = Font::parse_index(ttc.clone(), i).unwrap_or_else(|| panic!("font {i} of the collection"));
        assert_same_font(&inside, alone);
        // The whole file is kept, not just the font.
        assert_eq!(inside.data(), &ttc[..]);
    }
    // `parse` is font 0, and the two fonts really differ.
    assert_same_font(&Font::parse(ttc.clone()).unwrap(), &alone[0]);
    let a = alone[0].glyph_index('a').unwrap();
    assert_ne!(outline(&alone[0], a), outline(&alone[1], a));

    // No third font, and a single font has only index 0.
    assert!(Font::parse_index(ttc.clone(), 2).is_none());
    assert!(Font::parse_index(ttc, usize::MAX).is_none());
    assert!(Font::parse_index(regular.clone(), 1).is_none());
    assert!(Font::parse_index(regular, 0).is_some());
}

/// Bytes owned elsewhere, as a mapping of the file would be: anything that is a
/// byte slice.
struct Mapped(Vec<u8>);

impl AsRef<[u8]> for Mapped {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

/// Deviation 77 (T-6, T-7 in patter's tf-updates.md): the faces of a collection over
/// one buffer, not a copy each, and a face given to the backend opened at every size
/// without its file.
#[test]
fn faces_share_their_bytes_and_open_without_a_file() {
    use std::sync::Arc;
    use turbo_ferret::font::{FontDesc, FontManager, LoadCtx};
    use turbo_ferret::services::NoImages;
    use turbo_ferret_ttf::{SharedBytes, TtfBackend};

    let regular = font_file("DejaVuSansMono.ttf");
    let bold = font_file("DejaVuSansMono-Bold.ttf");
    let ttc = build_ttc(&[&regular, &bold]);
    let bytes: SharedBytes = Arc::new(Mapped(ttc.clone()));
    let faces = [Font::parse_shared(bytes.clone(), 0).unwrap(), Font::parse_shared(bytes.clone(), 1).unwrap()];
    assert_eq!(Arc::strong_count(&bytes), 3, "one buffer for both faces");
    assert_same_font(&faces[0], &Font::parse(regular).unwrap());
    assert_same_font(&faces[1], &Font::parse(bold).unwrap());
    assert!(std::ptr::eq(faces[0].data(), faces[1].data()));
    assert_eq!(faces[1].data(), &ttc[..]);
    let again = Font::parse_shared(faces[1].shared_data(), 1).unwrap();
    assert!(std::ptr::eq(again.data(), faces[1].data()));
    drop(again);

    // The bold face of the collection, given to the backend under a path nothing
    // can load: opened at two sizes from the one font.
    let backend = TtfBackend::new();
    let [regular_face, bold_face] = faces;
    drop(regular_face);
    backend.add_font("ui:bold", bold_face);
    let mut fonts = FontManager::new();
    fonts.add_backend(Box::new(backend));
    let id = fonts.add_font("UiBold", "ui:bold");
    let mut loader = turbo_ferret::MemLoader::new();
    let mut images = NoImages;
    let mut cx = LoadCtx::new(&mut loader, &mut images);
    assert!(fonts.create_face(FontDesc::new(id, 14), &mut cx));
    assert!(fonts.create_face(FontDesc::new(id, 28), &mut cx));
    assert!(!fonts.face(FontDesc::new(id, 14)).is_box_font());
    let (w14, w28) =
        (fonts.face(FontDesc::new(id, 14)).string_width("abc"), fonts.face(FontDesc::new(id, 28)).string_width("abc"));
    assert!(w14 > 0 && (w28 - 2 * w14).abs() <= 3, "{w14} {w28}");
    // Still the one buffer (the regular face is gone: the bold one, held by the
    // manager's faces, and ours).
    assert_eq!(Arc::strong_count(&bytes), 2);
    // A path not given to the backend still needs its file.
    let other = fonts.add_font("Other", "ui:other");
    assert!(!fonts.create_face(FontDesc::new(other, 14), &mut cx));
}

#[test]
fn damaged_collection_headers_are_refused_without_panicking() {
    let regular = font_file("DejaVuSansMono.ttf");
    let bold = font_file("DejaVuSansMono-Bold.ttf");
    let ttc = build_ttc(&[&regular, &bold]);

    assert_eq!(Font::collection_len(b""), 0);
    assert_eq!(Font::collection_len(b"not a font at all"), 0);
    assert_eq!(Font::collection_len(b"ttcf"), 0);

    // Every cut through the header and the first table directory.
    for len in 0..400 {
        let cut = ttc[..len].to_vec();
        let n = Font::collection_len(&cut);
        assert!(n == 0 || n == 2, "{len} bytes: {n} fonts");
        assert_eq!(n == 2, len >= 20, "{len} bytes: the offset table fits from 20 bytes on");
        for i in 0..3 {
            assert!(Font::parse_index(cut.clone(), i).is_none(), "{len} bytes, font {i}");
        }
    }

    // A count far larger than the file, or one whose offsets overflow.
    for count in [3u32, 1 << 20, u32::MAX / 4, u32::MAX] {
        let mut bad = ttc.clone();
        bad[8..12].copy_from_slice(&count.to_be_bytes());
        let n = Font::collection_len(&bad);
        assert!(n * 4 + 12 <= bad.len(), "count {count}: {n} fonts claimed");
        for i in [0, 2, 1 << 19] {
            let _ = Font::parse_index(bad.clone(), i);
        }
    }

    // An unknown version.
    let mut bad = ttc.clone();
    bad[4..6].copy_from_slice(&3u16.to_be_bytes());
    assert_eq!(Font::collection_len(&bad), 0);
    assert!(Font::parse_index(bad, 0).is_none());

    // Version 2 (with DSIG fields after the offsets) reads like version 1.
    let mut v2 = ttc.clone();
    v2[4..6].copy_from_slice(&2u16.to_be_bytes());
    assert_eq!(Font::collection_len(&v2), 2);
    assert!(Font::parse_index(v2, 1).is_some());

    // A font offset at or past the end of the file, or into the middle of nowhere.
    for offset in [ttc.len() as u32, ttc.len() as u32 + 100, u32::MAX, 5] {
        let mut bad = ttc.clone();
        bad[16..20].copy_from_slice(&offset.to_be_bytes());
        assert!(Font::parse_index(bad.clone(), 1).is_none(), "offset {offset}");
        assert!(Font::parse_index(bad, 0).is_some(), "font 0 is still fine");
    }
}

/// Menlo (macOS) is a collection of Regular, Bold, Italic and Bold Italic. Skipped
/// where it is not installed.
#[test]
fn menlo_has_four_faces() {
    let Ok(data) = std::fs::read("/System/Library/Fonts/Menlo.ttc") else {
        eprintln!("Menlo.ttc not found: skipped");
        return;
    };
    assert_eq!(Font::collection_len(&data), 4);
    let fonts: Vec<Font> = (0..4).map(|i| Font::parse_index(data.clone(), i).expect("face")).collect();
    let a: Vec<Vec<String>> = fonts.iter().map(|f| outline(f, f.glyph_index('a').unwrap())).collect();
    for i in 0..4 {
        for j in i + 1..4 {
            assert_ne!(a[i], a[j], "faces {i} and {j} draw 'a' alike");
        }
    }
}
