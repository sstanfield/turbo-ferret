//! What fonts say about themselves: `OS/2`, `post` and `name`, against the values
//! fontTools reads from the test fonts; the choice among name records, Mac Roman,
//! short and damaged tables.

use turbo_ferret_ttf::{Font, Os2, Post, name_id};

fn font_file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fonts/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn os2(
    version: u16,
    avg: i16,
    weight: u16,
    width: u16,
    fs: u16,
    strike: (i16, i16),
    typo: (i16, i16, i16),
    win: (u16, u16),
    heights: Option<(i16, i16)>,
) -> Os2 {
    Os2 {
        version,
        x_avg_char_width: avg,
        weight_class: weight,
        width_class: width,
        fs_selection: fs,
        strikeout_size: strike.0,
        strikeout_position: strike.1,
        typo_ascender: Some(typo.0),
        typo_descender: Some(typo.1),
        typo_line_gap: Some(typo.2),
        win_ascent: Some(win.0),
        win_descent: Some(win.1),
        x_height: heights.map(|h| h.0),
        cap_height: heights.map(|h| h.1),
    }
}

#[test]
fn tables_read_as_fonttools_reads_them() {
    // (file, OS/2, post, macStyle, family, subfamily), from fontTools 4.69.
    let cases = [
        (
            "DejaVuSansMono.ttf",
            os2(1, 1233, 400, 5, 64, (102, 530), (1556, -492, 410), (1901, 483), None),
            (0.0, -130, 90, true),
            0,
            "DejaVu Sans Mono",
            "Book",
        ),
        (
            "DejaVuSansMono-Bold.ttf",
            os2(1, 1233, 700, 5, 32, (102, 530), (1556, -492, 410), (1901, 483), None),
            (0.0, -130, 90, true),
            1,
            "DejaVu Sans Mono",
            "Bold",
        ),
        (
            "SourceCodePro-Regular.otf",
            os2(3, 600, 400, 5, 64, (50, 291), (750, -250, 0), (984, 273), Some((486, 660))),
            (0.0, -50, 50, true),
            0,
            "Source Code Pro",
            "Regular",
        ),
        (
            "TFTestCJK.otf",
            os2(3, 979, 400, 5, 64, (50, 325), (880, -120, 0), (1160, 288), Some((543, 733))),
            (0.0, -125, 50, false),
            0,
            "TF Test CJK",
            "Regular",
        ),
        (
            "TFTestEmojiCOLR.ttf",
            os2(4, 512, 400, 5, 128, (25, 132), (448, -64, 46), (477, 91), Some((0, 0))),
            (0.0, -37, 25, true),
            0,
            "TF Test Emoji COLR",
            "Regular",
        ),
    ];
    for (file, o, (angle, pos, thick, fixed), mac, family, style) in cases {
        let font = Font::parse(font_file(file)).unwrap();
        assert_eq!(font.os2(), Some(o), "{file}");
        let post =
            Post { italic_angle: angle, underline_position: pos, underline_thickness: thick, is_fixed_pitch: fixed };
        assert_eq!(font.post(), Some(post), "{file}");
        assert_eq!(font.mac_style(), mac, "{file}");
        assert_eq!(font.family_name().as_deref(), Some(family), "{file}");
        assert_eq!(font.subfamily_name().as_deref(), Some(style), "{file}");
    }
    let bold = Font::parse(font_file("DejaVuSansMono-Bold.ttf")).unwrap().os2().unwrap();
    assert!(bold.is_bold() && !bold.is_italic() && !bold.is_regular() && !bold.use_typo_metrics());
    let regular = Font::parse(font_file("DejaVuSansMono.ttf")).unwrap().os2().unwrap();
    assert!(regular.is_regular() && !regular.is_bold());
    let colr = Font::parse(font_file("TFTestEmojiCOLR.ttf")).unwrap().os2().unwrap();
    assert!(colr.use_typo_metrics());
}

/// Menlo (macOS): a collection of the four classic styles. Skipped elsewhere.
#[test]
fn menlo_names_its_faces() {
    let Ok(data) = std::fs::read("/System/Library/Fonts/Menlo.ttc") else {
        eprintln!("Menlo.ttc not found: skipped");
        return;
    };
    let styles: Vec<(String, String, bool, bool)> = (0..Font::collection_len(&data))
        .map(|i| {
            let f = Font::parse_index(data.clone(), i).unwrap();
            let o = f.os2().unwrap();
            (f.family_name().unwrap(), f.subfamily_name().unwrap(), o.is_bold(), o.is_italic())
        })
        .collect();
    let mut seen: Vec<&str> = styles.iter().map(|s| s.1.as_str()).collect();
    seen.sort();
    assert_eq!(seen, ["Bold", "Bold Italic", "Italic", "Regular"]);
    for (family, style, bold, italic) in &styles {
        assert_eq!(family, "Menlo");
        assert_eq!(*bold, style.contains("Bold"), "{style}");
        assert_eq!(*italic, style.contains("Italic"), "{style}");
    }
}

/// Replace (or add) a table of a single font file: the new data goes at the end
/// and the directory entry points there.
fn with_table(mut data: Vec<u8>, tag: &[u8; 4], table: &[u8]) -> Vec<u8> {
    let n = u16::from_be_bytes([data[4], data[5]]) as usize;
    let rec = (0..n).map(|i| 12 + 16 * i).find(|&r| &data[r..r + 4] == tag).expect("the table is there");
    while data.len() % 4 != 0 {
        data.push(0);
    }
    let at = data.len() as u32;
    data[rec + 8..rec + 12].copy_from_slice(&at.to_be_bytes());
    data[rec + 12..rec + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    data.extend_from_slice(table);
    data
}

/// A name table of (platform, encoding, language, name id, bytes).
fn name_table(records: &[(u16, u16, u16, u16, Vec<u8>)]) -> Vec<u8> {
    let mut t = vec![0, 0];
    t.extend((records.len() as u16).to_be_bytes());
    t.extend((6 + 12 * records.len() as u16).to_be_bytes());
    let mut strings: Vec<u8> = vec![];
    for (p, e, l, id, bytes) in records {
        for v in [*p, *e, *l, *id, bytes.len() as u16, strings.len() as u16] {
            t.extend(v.to_be_bytes());
        }
        strings.extend(bytes);
    }
    t.extend(strings);
    t
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(|u| u.to_be_bytes()).collect()
}

#[test]
fn the_best_name_record_is_used() {
    let base = font_file("DejaVuSansMono.ttf");
    let font = |records: &[(u16, u16, u16, u16, Vec<u8>)]| {
        Font::parse(with_table(base.clone(), b"name", &name_table(records))).unwrap()
    };
    // Windows Unicode in American English beats the rest, whatever the order.
    let f = font(&[
        (1, 0, 0, 1, b"Mac".to_vec()),
        (0, 3, 0, 1, utf16("Unicode")),
        (3, 1, 0x40C, 1, utf16("Windows French")),
        (3, 1, 0x409, 1, utf16("Windows English")),
        (3, 1, 0x407, 1, utf16("Windows German")),
    ]);
    assert_eq!(f.name(name_id::FAMILY).as_deref(), Some("Windows English"));
    // Then other Windows Unicode, the Unicode platform, Mac Roman English, other Mac.
    let f = font(&[(1, 0, 3, 1, b"Mac Dutch".to_vec()), (1, 0, 0, 1, b"Mac".to_vec()), (0, 4, 0, 1, utf16("Uni"))]);
    assert_eq!(f.name(1).as_deref(), Some("Uni"));
    let f = font(&[(1, 0, 3, 1, b"Mac Dutch".to_vec()), (1, 0, 0, 1, b"Mac".to_vec())]);
    assert_eq!(f.name(1).as_deref(), Some("Mac"));
    // English before other languages on any platform (Al Tarikh: its Windows names
    // are Arabic, its Mac Roman ones English); British English before the rest.
    let f = font(&[(3, 1, 0x401, 1, utf16("Arabic")), (1, 0, 0, 1, b"Al Tarikh".to_vec())]);
    assert_eq!(f.name(1).as_deref(), Some("Al Tarikh"));
    let f = font(&[(3, 1, 0x401, 1, utf16("Arabic")), (0, 3, 0, 1, utf16("Uni"))]);
    assert_eq!(f.name(1).as_deref(), Some("Uni"));
    let f = font(&[(0, 3, 0, 1, utf16("Uni")), (3, 1, 0x809, 1, utf16("British"))]);
    assert_eq!(f.name(1).as_deref(), Some("British"));
    let f = font(&[(1, 0, 3, 1, b"Mac Dutch".to_vec()), (3, 1, 0x413, 1, utf16("Windows Dutch"))]);
    assert_eq!(f.name(1).as_deref(), Some("Windows Dutch"));
    // Other encodings (Shift JIS, a Windows symbol font) are not read.
    let f = font(&[(1, 1, 11, 1, b"\x83\x65".to_vec()), (3, 0, 0x409, 2, utf16("Sym"))]);
    assert_eq!((f.name(1), f.name(2)), (None, None));
    // Typographic names win for the family and style.
    let f = font(&[
        (3, 1, 0x409, 1, utf16("Foo Semibold")),
        (3, 1, 0x409, 2, utf16("Regular")),
        (3, 1, 0x409, 16, utf16("Foo")),
        (3, 1, 0x409, 17, utf16("Semibold")),
    ]);
    assert_eq!((f.family_name().unwrap(), f.subfamily_name().unwrap()), ("Foo".into(), "Semibold".into()));
    assert_eq!(f.name(name_id::FAMILY).as_deref(), Some("Foo Semibold"));
    // Characters outside the BMP (surrogate pairs), a lone surrogate, an odd length.
    let mut odd = utf16("A\u{1F600}");
    odd.extend([0xD8, 0x00, 0x00, 0x42, 0x00]);
    let f = font(&[(3, 10, 0x409, 4, odd)]);
    assert_eq!(f.name(name_id::FULL_NAME).as_deref(), Some("A\u{1F600}\u{FFFD}B"));
}

#[test]
fn mac_roman_names_are_decoded() {
    let base = font_file("DejaVuSansMono.ttf");
    let bytes: Vec<u8> = (0x20..=0x7e).chain(0x80..=0xff).collect();
    let f = Font::parse(with_table(base, b"name", &name_table(&[(1, 0, 0, 1, bytes)]))).unwrap();
    // What Python's mac_roman codec makes of 0x80 to 0xFF.
    let high = "\u{00C4}\u{00C5}\u{00C7}\u{00C9}\u{00D1}\u{00D6}\u{00DC}\u{00E1}\u{00E0}\u{00E2}\u{00E4}\u{00E3}\u{00E5}\u{00E7}\u{00E9}\u{00E8}\u{00EA}\u{00EB}\u{00ED}\u{00EC}\u{00EE}\u{00EF}\u{00F1}\u{00F3}\u{00F2}\u{00F4}\u{00F6}\u{00F5}\u{00FA}\u{00F9}\u{00FB}\u{00FC}\u{2020}\u{00B0}\u{00A2}\u{00A3}\u{00A7}\u{2022}\u{00B6}\u{00DF}\u{00AE}\u{00A9}\u{2122}\u{00B4}\u{00A8}\u{2260}\u{00C6}\u{00D8}\u{221E}\u{00B1}\u{2264}\u{2265}\u{00A5}\u{00B5}\u{2202}\u{2211}\u{220F}\u{03C0}\u{222B}\u{00AA}\u{00BA}\u{03A9}\u{00E6}\u{00F8}\u{00BF}\u{00A1}\u{00AC}\u{221A}\u{0192}\u{2248}\u{2206}\u{00AB}\u{00BB}\u{2026}\u{00A0}\u{00C0}\u{00C3}\u{00D5}\u{0152}\u{0153}\u{2013}\u{2014}\u{201C}\u{201D}\u{2018}\u{2019}\u{00F7}\u{25CA}\u{00FF}\u{0178}\u{2044}\u{20AC}\u{2039}\u{203A}\u{FB01}\u{FB02}\u{2021}\u{00B7}\u{201A}\u{201E}\u{2030}\u{00C2}\u{00CA}\u{00C1}\u{00CB}\u{00C8}\u{00CD}\u{00CE}\u{00CF}\u{00CC}\u{00D3}\u{00D4}\u{F8FF}\u{00D2}\u{00DA}\u{00DB}\u{00D9}\u{0131}\u{02C6}\u{02DC}\u{00AF}\u{02D8}\u{02D9}\u{02DA}\u{00B8}\u{02DD}\u{02DB}\u{02C7}";
    let ascii: String = (0x20u8..=0x7e).map(char::from).collect();
    assert_eq!(f.name(1).unwrap(), format!("{ascii}{high}"));
}

#[test]
fn short_and_damaged_tables() {
    let base = font_file("DejaVuSansMono.ttf");
    let original = Font::parse(base.clone()).unwrap().os2().unwrap();
    let os2_at = |d: &[u8]| -> (usize, usize) {
        let n = u16::from_be_bytes([d[4], d[5]]) as usize;
        let r = (0..n).map(|i| 12 + 16 * i).find(|&r| &d[r..r + 4] == b"OS/2").unwrap();
        let o = u32::from_be_bytes(d[r + 8..r + 12].try_into().unwrap()) as usize;
        let l = u32::from_be_bytes(d[r + 12..r + 16].try_into().unwrap()) as usize;
        (o, l)
    };
    let (o, l) = os2_at(&base);
    let table = base[o..o + l].to_vec();
    // Apple's version 0: 68 bytes, no typographic or Windows metrics.
    let short = Font::parse(with_table(base.clone(), b"OS/2", &table[..68])).unwrap().os2().unwrap();
    assert_eq!(short.weight_class, original.weight_class);
    assert_eq!((short.typo_ascender, short.win_ascent, short.x_height), (None, None, None));
    // Shorter than that, or a short post: nothing.
    assert_eq!(Font::parse(with_table(base.clone(), b"OS/2", &table[..60])).unwrap().os2(), None);
    assert_eq!(Font::parse(with_table(base.clone(), b"post", &[0; 12])).unwrap().post(), None);
    // A version 2 claim in a table too short for its fields.
    let mut v2 = table.clone();
    v2[0..2].copy_from_slice(&2u16.to_be_bytes());
    let o2 = Font::parse(with_table(base.clone(), b"OS/2", &v2)).unwrap().os2().unwrap();
    assert_eq!((o2.version, o2.x_height), (2, None));
    // Name records that point outside the table, huge counts, a truncated header.
    let mut bad = name_table(&[(3, 1, 0x409, 1, utf16("Fine")), (3, 1, 0x409, 2, utf16("Gone"))]);
    let rec2 = 6 + 12;
    bad[rec2 + 10..rec2 + 12].copy_from_slice(&0xfff0u16.to_be_bytes());
    let f = Font::parse(with_table(base.clone(), b"name", &bad)).unwrap();
    assert_eq!((f.name(1).as_deref(), f.name(2)), (Some("Fine"), None));
    let mut huge = name_table(&[(3, 1, 0x409, 1, utf16("X"))]);
    huge[2..4].copy_from_slice(&0xffffu16.to_be_bytes());
    let f = Font::parse(with_table(base.clone(), b"name", &huge)).unwrap();
    let _ = f.name(1);
    for len in 0..8 {
        let f = Font::parse(with_table(base.clone(), b"name", &huge[..len])).unwrap();
        assert_eq!(f.name(1), None);
    }
    // Random damage.
    let mut seed = 0x1234_5678_9abc_def1u64;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let named =
        with_table(base, b"name", &name_table(&[(3, 1, 0x409, 1, utf16("Some family")), (1, 0, 0, 2, vec![0xA5; 9])]));
    for _ in 0..2000 {
        let mut d = named.clone();
        for _ in 0..1 + rand() % 4 {
            // Mostly into the tables at the end and the directory.
            let i = if rand() % 2 == 0 { d.len() - 1 - rand() as usize % 200 } else { rand() as usize % 400 };
            d[i] = rand() as u8;
        }
        if let Some(f) = Font::parse(d) {
            let _ = (f.os2(), f.post(), f.mac_style(), f.family_name(), f.subfamily_name());
            for id in 0..20 {
                let _ = f.name(id);
            }
        }
    }
}

/// Windows language ids from 0x8000 name the table's language tags: not English
/// whatever their low bits (review of 2026-12-04).
#[test]
fn language_tag_ids_are_not_english() {
    let base = font_file("DejaVuSansMono.ttf");
    let font = |records: &[(u16, u16, u16, u16, Vec<u8>)]| {
        Font::parse(with_table(base.clone(), b"name", &name_table(records))).unwrap()
    };
    let f = font(&[(3, 1, 0x8009, 1, utf16("Tagged")), (1, 0, 0, 1, b"Mac English".to_vec())]);
    assert_eq!(f.name(1).as_deref(), Some("Mac English"));
}
