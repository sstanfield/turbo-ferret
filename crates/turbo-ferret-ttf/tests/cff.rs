//! PostScript (CFF) outlines: real fonts and fonts built here, compared point for
//! point with `ttf-parser` (a dev-dependency only), rasterized against the TrueType
//! build of the same family, and damaged in every way the parser must survive.
//!
//! Fonts (in `tests/fonts`, with their licences): Source Code Pro Regular as `.otf`
//! (plain CFF) and `.ttf`; TF Test CJK, a CID-keyed subset of Noto Sans CJK JP.

use std::rc::Rc;

use turbo_ferret::font::{GlyphImage, GlyphSource};
use turbo_ferret_ttf::{Font, OutlineSink, Raster, TtfFace};

fn font_file(name: &str) -> Vec<u8> {
    let path = format!("{}/tests/fonts/{name}", env!("CARGO_MANIFEST_DIR"));
    std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

// ---------------------------------------------------------------------------
// Recording outlines, ours and the reference's.

#[derive(Clone, Copy, Debug, PartialEq)]
enum Seg {
    M(f32, f32),
    L(f32, f32),
    Q(f32, f32, f32, f32),
    C(f32, f32, f32, f32, f32, f32),
    Z,
}

impl Seg {
    fn coords(&self) -> Vec<f32> {
        match *self {
            Seg::M(a, b) | Seg::L(a, b) => vec![a, b],
            Seg::Q(a, b, c, d) => vec![a, b, c, d],
            Seg::C(a, b, c, d, e, f) => vec![a, b, c, d, e, f],
            Seg::Z => vec![],
        }
    }
    fn kind(&self) -> char {
        match self {
            Seg::M(..) => 'M',
            Seg::L(..) => 'L',
            Seg::Q(..) => 'Q',
            Seg::C(..) => 'C',
            Seg::Z => 'Z',
        }
    }
}

/// Records an outline; takes cubics if `cubics`, else lets the font split them.
#[derive(Default)]
struct Record {
    segs: Vec<Seg>,
    quads_only: bool,
}

impl OutlineSink for Record {
    fn move_to(&mut self, x: f32, y: f32) {
        self.segs.push(Seg::M(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segs.push(Seg::L(x, y));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.segs.push(Seg::Q(cx, cy, x, y));
    }
    fn cubic_to(&mut self, c1x: f32, c1y: f32, c2x: f32, c2y: f32, x: f32, y: f32) -> bool {
        if self.quads_only {
            return false;
        }
        self.segs.push(Seg::C(c1x, c1y, c2x, c2y, x, y));
        true
    }
    fn close(&mut self) {
        self.segs.push(Seg::Z);
    }
}

fn ours(font: &Font, glyph: u16) -> (bool, Vec<Seg>) {
    let mut r = Record::default();
    let ok = font.outline(glyph, &mut r);
    (ok, r.segs)
}

impl ttf_parser::OutlineBuilder for Record {
    fn move_to(&mut self, x: f32, y: f32) {
        self.segs.push(Seg::M(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.segs.push(Seg::L(x, y));
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.segs.push(Seg::Q(x1, y1, x, y));
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.segs.push(Seg::C(x1, y1, x2, y2, x, y));
    }
    fn close(&mut self) {
        self.segs.push(Seg::Z);
    }
}

/// `ttf-parser`'s outline, without the contours that draw nothing (a move right
/// before a close), which this crate does not send.
fn reference(face: &ttf_parser::Face, glyph: u16) -> Option<Vec<Seg>> {
    let mut r = Record::default();
    face.outline_glyph(ttf_parser::GlyphId(glyph), &mut r)?;
    let mut out: Vec<Seg> = vec![];
    for s in r.segs {
        if s == Seg::Z && matches!(out.last(), Some(Seg::M(..))) {
            out.pop();
        } else {
            out.push(s);
        }
    }
    Some(out)
}

/// The two outlines are the same, point for point (within float rounding).
fn assert_same_outline(what: &str, a: &[Seg], b: &[Seg]) {
    let kinds = |s: &[Seg]| s.iter().map(Seg::kind).collect::<String>();
    assert_eq!(kinds(a), kinds(b), "{what}: segments");
    for (i, (x, y)) in a.iter().zip(b).enumerate() {
        for (p, q) in x.coords().iter().zip(y.coords()) {
            assert!((p - q).abs() <= 0.01, "{what}: segment {i}: {x:?} vs {y:?}");
        }
    }
}

/// Every glyph of `data` against `ttf-parser`: same segments, and the same glyphs
/// have an outline. Returns how many glyphs had one.
fn compare_with_reference(what: &str, data: &[u8], index: u32, step: usize) -> usize {
    let face = ttf_parser::Face::parse(data, index).expect("reference parses");
    let font = Font::parse_index(data.to_vec(), index as usize).expect("parses");
    assert!(font.has_cff_outlines(), "{what}");
    assert_eq!(font.num_glyphs(), face.number_of_glyphs(), "{what}");
    let mut drawn = 0;
    for g in (0..font.num_glyphs()).step_by(step) {
        let theirs = reference(&face, g).unwrap_or_default();
        let (ok, mine) = ours(&font, g);
        assert!(ok, "{what}: glyph {g} failed");
        assert_same_outline(&format!("{what}, glyph {g}"), &mine, &theirs);
        drawn += !mine.is_empty() as usize;
    }
    drawn
}

#[test]
fn source_code_pro_outlines_match_the_reference() {
    let drawn = compare_with_reference("Source Code Pro", &font_file("SourceCodePro-Regular.otf"), 0, 1);
    assert!(drawn > 1000, "{drawn} glyphs drawn");
}

#[test]
fn cid_keyed_outlines_match_the_reference() {
    let data = font_file("TFTestCJK.otf");
    let drawn = compare_with_reference("TF Test CJK", &data, 0, 1);
    let font = Font::parse(data).unwrap();
    for c in "中文字符漢字日本語你好世界あいうアイウ한국Ag1".chars() {
        let g = font.glyph_index(c).unwrap_or_else(|| panic!("{c:?} is in the font"));
        assert!(!ours(&font, g).1.is_empty(), "{c:?} has an outline");
    }
    assert!(drawn >= 25, "{drawn} glyphs drawn");
}

/// The CFF fonts of macOS (Hiragino, collections of CID-keyed fonts), every 7th
/// glyph of every face. Skipped where they are not installed.
#[test]
fn system_cff_fonts_match_the_reference() {
    let mut checked = 0;
    for path in ["/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc", "/System/Library/Fonts/ヒラギノ明朝 ProN.ttc"]
    {
        let Ok(data) = std::fs::read(path) else {
            eprintln!("{path} not found: skipped");
            continue;
        };
        for i in 0..Font::collection_len(&data) {
            compare_with_reference(path, &data, i as u32, 7);
            checked += 1;
        }
    }
    eprintln!("{checked} system faces checked");
}

// ---------------------------------------------------------------------------
// Bounds, quadratics for sinks without cubics, and rasterization.

/// A point of a segment list at parameter `t` of segment `i` (from the pen).
fn sample(segs: &[Seg], mut f: impl FnMut(f32, f32)) {
    let mut pen = (0.0, 0.0);
    for s in segs {
        match *s {
            Seg::M(x, y) | Seg::L(x, y) => {
                f(x, y);
                pen = (x, y);
            }
            Seg::Q(cx, cy, x, y) => {
                for k in 0..=64 {
                    let t = k as f32 / 64.0;
                    let u = 1.0 - t;
                    f(u * u * pen.0 + 2.0 * u * t * cx + t * t * x, u * u * pen.1 + 2.0 * u * t * cy + t * t * y);
                }
                pen = (x, y);
            }
            Seg::C(ax, ay, bx, by, x, y) => {
                for k in 0..=256 {
                    let t = k as f32 / 256.0;
                    let u = 1.0 - t;
                    let (w0, w1, w2, w3) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    f(w0 * pen.0 + w1 * ax + w2 * bx + w3 * x, w0 * pen.1 + w1 * ay + w2 * by + w3 * y);
                }
                pen = (x, y);
            }
            Seg::Z => {}
        }
    }
}

#[test]
fn cff_glyph_bounds_are_the_tight_box_of_the_outline() {
    for file in ["SourceCodePro-Regular.otf", "TFTestCJK.otf"] {
        let font = Font::parse(font_file(file)).unwrap();
        let mut boxes = 0;
        for g in 0..font.num_glyphs() {
            let (_, segs) = ours(&font, g);
            let mut b = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
            sample(&segs, |x, y| b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y)));
            match font.glyph_bounds(g) {
                None => assert!(b.2 <= b.0 || b.3 <= b.1, "{file} glyph {g}: no box, but an outline {b:?}"),
                Some(r) => {
                    boxes += 1;
                    // Rounded out to whole units, and at most a unit (plus what the
                    // sampling misses) beyond the curve on every side.
                    let (x0, y0, x1, y1) = (r.x_min as f32, r.y_min as f32, r.x_max as f32, r.y_max as f32);
                    assert!(x0 <= b.0 && y0 <= b.1 && x1 >= b.2 && y1 >= b.3, "{file} glyph {g}: {r:?} vs {b:?}");
                    assert!(b.0 - x0 < 1.1 && b.1 - y0 < 1.1, "{file} glyph {g}: {r:?} vs {b:?}");
                    assert!(x1 - b.2 < 1.1 && y1 - b.3 < 1.1, "{file} glyph {g}: {r:?} vs {b:?}");
                }
            }
        }
        assert!(boxes > 20, "{file}: {boxes} boxes");
    }
}

#[test]
fn sinks_without_cubics_get_close_quadratics() {
    let font = Font::parse(font_file("SourceCodePro-Regular.otf")).unwrap();
    // A ten-thousandth of the em, plus float rounding.
    let tolerance = f32::from(font.units_per_em()) / 10_000.0 * 1.5;
    let mut worst = 0.0f32;
    for c in "@&8gQSaeos%3".chars() {
        let g = font.glyph_index(c).unwrap();
        let (_, cubics) = ours(&font, g);
        let mut r = Record { quads_only: true, ..Default::default() };
        font.outline(g, &mut r);
        assert!(r.segs.iter().all(|s| !matches!(s, Seg::C(..))));
        assert!(
            r.segs.iter().filter(|s| matches!(s, Seg::Q(..))).count()
                >= cubics.iter().filter(|s| matches!(s, Seg::C(..))).count()
        );
        // Every point of the quadratics is near the cubic outline (a fine polyline
        // of it, whose own error is a few thousandths of a unit).
        let mut dense = vec![];
        sample(&cubics, |x, y| dense.push((x, y)));
        sample(&r.segs, |x, y| {
            let d = dense.windows(2).map(|w| segment_distance(w[0], w[1], (x, y))).fold(f32::MAX, f32::min);
            worst = worst.max(d);
        });
    }
    assert!(worst <= tolerance, "quadratics stray {worst} units");
}

fn segment_distance(a: (f32, f32), b: (f32, f32), p: (f32, f32)) -> f32 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 { 0.0 } else { (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0) };
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (qx * qx + qy * qy).sqrt()
}

/// Draw a glyph image on a canvas: `x` from the pen, `y` from the baseline.
fn place(canvas: &mut [u8], cw: i32, ch: i32, x: i32, y: i32, img: &GlyphImage) {
    for row in 0..img.size.h {
        for col in 0..img.size.w {
            let (cx, cy) = (x + col + 8, y + row + ch / 2);
            if cx >= 0 && cy >= 0 && cx < cw && cy < ch {
                canvas[(cy * cw + cx) as usize] = img.data[(row * img.size.w + col) as usize];
            }
        }
    }
}

/// Source Code Pro's `.otf` and `.ttf` are the same design (the TrueType outlines
/// are converted from the CFF ones): the glyphs must rasterize nearly alike.
#[test]
fn cff_glyphs_rasterize_like_the_truetype_build() {
    let otf = Rc::new(Font::parse(font_file("SourceCodePro-Regular.otf")).unwrap());
    let ttf = Rc::new(Font::parse(font_file("SourceCodePro-Regular.ttf")).unwrap());
    assert_eq!(otf.units_per_em(), ttf.units_per_em());
    let mut worst_mean = 0.0f64;
    let mut worst_max = 0u8;
    for size in [11u16, 14, 20, 32, 64] {
        let (mut a, mut b) = (TtfFace::new(otf.clone(), size), TtfFace::new(ttf.clone(), size));
        assert_eq!(a.metrics(), b.metrics(), "face metrics at {size}");
        for c in ('!'..='~').chain("ßéñ€".chars()).chain('\u{2500}'..='\u{2503}') {
            let (ma, mb) = (a.glyph_metrics(c).unwrap(), b.glyph_metrics(c).unwrap());
            assert_eq!(ma.advance, mb.advance, "advance of {c:?} at {size}");
            let (mut ia, mut ib) = (GlyphImage::new(), GlyphImage::new());
            assert_eq!(a.rasterize(c, &mut ia), b.rasterize(c, &mut ib), "{c:?} at {size}");
            let (cw, ch) = (i32::from(size) * 2 + 16, i32::from(size) * 3);
            let (mut ca, mut cb) = (vec![0u8; (cw * ch) as usize], vec![0u8; (cw * ch) as usize]);
            place(&mut ca, cw, ch, ma.x, ma.y, &ia);
            place(&mut cb, cw, ch, mb.x, mb.y, &ib);
            let (mut sum, mut inked, mut max) = (0u64, 0u64, 0u8);
            for (p, q) in ca.iter().zip(&cb) {
                let d = p.abs_diff(*q);
                max = max.max(d);
                sum += u64::from(d);
                inked += (*p > 0 || *q > 0) as u64;
            }
            let mean = sum as f64 / inked.max(1) as f64;
            worst_mean = worst_mean.max(mean);
            worst_max = worst_max.max(max);
            // Total ink (the weight) within 2%.
            let (ink_a, ink_b) =
                (ca.iter().map(|&v| u64::from(v)).sum::<u64>(), cb.iter().map(|&v| u64::from(v)).sum::<u64>());
            let ratio = ink_a as f64 / ink_b.max(1) as f64;
            assert!((0.98..=1.02).contains(&ratio) || ink_b < 2000, "{c:?} at {size}: ink {ink_a} vs {ink_b}");
        }
    }
    eprintln!("CFF vs TrueType build: worst mean {worst_mean:.2}, worst pixel {worst_max}");
    assert!(worst_mean < 6.0, "mean difference {worst_mean}");
    // The two builds put a few points differently (the TrueType one was converted and
    // rounded to whole units), so single edge pixels may differ more.
    assert!(worst_max < 100, "worst pixel {worst_max}");
}

#[test]
fn raster_cubics_are_as_fine_as_quadratics() {
    // A quarter circle as a cubic, and as many small quadratics: same coverage.
    let k = 0.552_284_8 * 40.0;
    let mut a = Raster::new(48, 48);
    a.move_to(4.0, 44.0);
    a.line_to(4.0, 4.0);
    a.cubic_to(4.0 + k, 4.0, 44.0, 44.0 - k, 44.0, 44.0);
    a.close();
    let mut b = Raster::new(48, 48);
    b.move_to(4.0, 44.0);
    b.line_to(4.0, 4.0);
    let mut prev = (4.0f32, 4.0f32);
    let n = 400;
    for i in 1..=n {
        let t = i as f32 / n as f32;
        let u = 1.0 - t;
        let p = (
            u * u * u * 4.0 + 3.0 * u * u * t * (4.0 + k) + 3.0 * u * t * t * 44.0 + t * t * t * 44.0,
            u * u * u * 4.0 + 3.0 * u * u * t * 4.0 + 3.0 * u * t * t * (44.0 - k) + t * t * t * 44.0,
        );
        b.line_to(p.0, p.1);
        prev = p;
    }
    let _ = prev;
    b.close();
    let (ca, cb) = (a.to_coverage(), b.to_coverage());
    let max = ca.iter().zip(&cb).map(|(p, q)| p.abs_diff(*q)).max().unwrap();
    // Within the flattening tolerance (0.02 pixels, so 5 of 255 at an edge).
    assert!(max <= 6, "cubic vs fine polyline: {max}");
    assert!(ca.contains(&255) && ca.iter().any(|&v| v > 0 && v < 255));
}

// ---------------------------------------------------------------------------
// Fonts built here: a charstring assembler and a minimal OpenType/CFF writer.

/// Assemble a Type 2 charstring: numbers, operator names, `hex:..` raw bytes,
/// `f:1.5` 16.16 fixed numbers.
fn cs(src: &str) -> Vec<u8> {
    let mut out = vec![];
    for tok in src.split_whitespace() {
        if let Ok(v) = tok.parse::<i32>() {
            match v {
                -107..=107 => out.push((v + 139) as u8),
                108..=1131 => out.extend([((v - 108) / 256 + 247) as u8, ((v - 108) % 256) as u8]),
                -1131..=-108 => out.extend([((-v - 108) / 256 + 251) as u8, ((-v - 108) % 256) as u8]),
                _ => {
                    out.push(28);
                    out.extend((v as i16).to_be_bytes());
                }
            }
        } else if let Some(f) = tok.strip_prefix("f:") {
            out.push(255);
            out.extend(((f.parse::<f64>().unwrap() * 65536.0) as i32).to_be_bytes());
        } else if let Some(hex) = tok.strip_prefix("hex:") {
            for i in (0..hex.len()).step_by(2) {
                out.push(u8::from_str_radix(&hex[i..i + 2], 16).unwrap());
            }
        } else {
            let op: &[u8] = match tok {
                "hstem" => &[1],
                "vstem" => &[3],
                "vmoveto" => &[4],
                "rlineto" => &[5],
                "hlineto" => &[6],
                "vlineto" => &[7],
                "rrcurveto" => &[8],
                "callsubr" => &[10],
                "return" => &[11],
                "endchar" => &[14],
                "hstemhm" => &[18],
                "hintmask" => &[19],
                "cntrmask" => &[20],
                "rmoveto" => &[21],
                "hmoveto" => &[22],
                "vstemhm" => &[23],
                "rcurveline" => &[24],
                "rlinecurve" => &[25],
                "vvcurveto" => &[26],
                "hhcurveto" => &[27],
                "callgsubr" => &[29],
                "vhcurveto" => &[30],
                "hvcurveto" => &[31],
                "hflex" => &[12, 34],
                "flex" => &[12, 35],
                "hflex1" => &[12, 36],
                "flex1" => &[12, 37],
                _ => panic!("unknown operator {tok}"),
            };
            out.extend_from_slice(op);
        }
    }
    out
}

fn push16(v: &mut Vec<u8>, x: u16) {
    v.extend_from_slice(&x.to_be_bytes());
}
fn push32(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_be_bytes());
}

/// An INDEX with 4-byte offsets.
fn index(items: &[Vec<u8>]) -> Vec<u8> {
    let mut out = vec![];
    push16(&mut out, items.len() as u16);
    if items.is_empty() {
        return out;
    }
    out.push(4);
    let mut off = 1u32;
    push32(&mut out, off);
    for it in items {
        off += it.len() as u32;
        push32(&mut out, off);
    }
    for it in items {
        out.extend_from_slice(it);
    }
    out
}

/// A DICT operand in its 5-byte form (so sizes do not depend on values).
fn int5(v: usize) -> Vec<u8> {
    let mut out = vec![29];
    out.extend((v as i32).to_be_bytes());
    out
}

#[derive(Clone, Default)]
struct Cid {
    /// 0 or 3.
    fd_select_format: u8,
    /// Each Font DICT's local subroutines.
    fd_subrs: Vec<Vec<Vec<u8>>>,
    /// Each glyph's Font DICT.
    fd_of: Vec<u8>,
}

#[derive(Clone, Default)]
struct CffSpec {
    glyphs: Vec<Vec<u8>>,
    global_subrs: Vec<Vec<u8>>,
    local_subrs: Vec<Vec<u8>>,
    cid: Option<Cid>,
}

fn build_cff(spec: &CffSpec) -> Vec<u8> {
    let header = vec![1u8, 0, 4, 4];
    let names = index(&[b"T".to_vec()]);
    let strings = index(&[]);
    let gsubrs = index(&spec.global_subrs);
    let charstrings = index(&spec.glyphs);
    let private_dict = |subrs: &[Vec<u8>]| -> Vec<u8> {
        if subrs.is_empty() {
            return vec![];
        }
        // Subrs right after this DICT (6 bytes).
        let mut d = int5(6);
        d.push(19);
        d
    };
    // The Top DICT, with placeholders first to learn its size.
    let top = |cs_at: usize, private: (usize, usize), fd_array: usize, fd_select: usize| -> Vec<u8> {
        let mut d = vec![];
        if spec.cid.is_some() {
            d.extend(int5(391));
            d.extend(int5(392));
            d.extend(int5(0));
            d.extend([12, 30]);
        }
        d.extend(int5(cs_at));
        d.push(17);
        if spec.cid.is_some() {
            // CID fonts must have a charset (`ttf-parser` insists; this crate does
            // not read it). It is the first thing after the CharStrings.
            d.extend(int5(cs_at + charstrings.len()));
            d.push(15);
            d.extend(int5(fd_array));
            d.extend([12, 36]);
            d.extend(int5(fd_select));
            d.extend([12, 37]);
        } else {
            d.extend(int5(private.0));
            d.extend(int5(private.1));
            d.push(18);
        }
        d
    };
    let top_len = index(&[top(0, (0, 0), 0, 0)]).len();
    let cs_at = header.len() + names.len() + top_len + strings.len() + gsubrs.len();
    let mut tail = charstrings.clone();
    let mut private = (0, 0);
    let (mut fd_array_at, mut fd_select_at) = (0, 0);
    match &spec.cid {
        None => {
            let p = private_dict(&spec.local_subrs);
            private = (p.len(), cs_at + tail.len());
            tail.extend(&p);
            if !spec.local_subrs.is_empty() {
                tail.extend(index(&spec.local_subrs));
            }
        }
        Some(cid) => {
            // Charset format 0: a CID per glyph after .notdef.
            tail.push(0);
            for g in 1..spec.glyphs.len() {
                push16(&mut tail, g as u16);
            }
            // FDArray: one Font DICT per FD (Private size and offset, 11 bytes).
            fd_array_at = cs_at + tail.len();
            let fd_dict_len = 11;
            let fd_array_len = index(&vec![vec![0; fd_dict_len]; cid.fd_subrs.len()]).len();
            let mut at = fd_array_at + fd_array_len;
            let mut dicts = vec![];
            let mut privates = vec![];
            for subrs in &cid.fd_subrs {
                let p = private_dict(subrs);
                let mut d = int5(p.len());
                d.extend(int5(at));
                d.push(18);
                dicts.push(d);
                let mut block = p;
                if !subrs.is_empty() {
                    block.extend(index(subrs));
                }
                at += block.len();
                privates.extend(block);
            }
            tail.extend(index(&dicts));
            tail.extend(privates);
            fd_select_at = cs_at + tail.len();
            if cid.fd_select_format == 0 {
                tail.push(0);
                tail.extend(&cid.fd_of);
            } else {
                let mut ranges = vec![];
                for (g, &fd) in cid.fd_of.iter().enumerate() {
                    if g == 0 || cid.fd_of[g - 1] != fd {
                        ranges.push((g as u16, fd));
                    }
                }
                tail.push(3);
                push16(&mut tail, ranges.len() as u16);
                for (first, fd) in ranges {
                    push16(&mut tail, first);
                    tail.push(fd);
                }
                push16(&mut tail, cid.fd_of.len() as u16);
            }
        }
    }
    let mut out = header;
    out.extend(names);
    out.extend(index(&[top(cs_at, private, fd_array_at, fd_select_at)]));
    out.extend(strings);
    out.extend(gsubrs);
    assert_eq!(out.len(), cs_at);
    out.extend(tail);
    out
}

/// An OpenType font (`OTTO`) around a CFF table, 1000 units per em, every glyph
/// 600 units wide, `A` mapped to glyph 1 and on.
fn build_otf_with(cff: Vec<u8>, num_glyphs: u16, cff_tag: &[u8; 4]) -> Vec<u8> {
    build_otf_tables(cff, num_glyphs, cff_tag, 1000, vec![])
}

/// As `build_otf_with`, with another number of units per em and more tables.
fn build_otf_tables(
    cff: Vec<u8>,
    num_glyphs: u16,
    cff_tag: &[u8; 4],
    upem: u16,
    extra: Vec<([u8; 4], Vec<u8>)>,
) -> Vec<u8> {
    let mut head = vec![0u8; 54];
    head[18..20].copy_from_slice(&upem.to_be_bytes());
    let mut maxp = vec![0u8; 6];
    maxp[0..4].copy_from_slice(&0x0000_5000u32.to_be_bytes());
    maxp[4..6].copy_from_slice(&num_glyphs.to_be_bytes());
    let mut hhea = vec![0u8; 36];
    hhea[0..4].copy_from_slice(&0x0001_0000u32.to_be_bytes());
    hhea[4..6].copy_from_slice(&800i16.to_be_bytes());
    hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes());
    hhea[34..36].copy_from_slice(&num_glyphs.to_be_bytes());
    let mut hmtx = vec![];
    for _ in 0..num_glyphs {
        push16(&mut hmtx, 600);
        push16(&mut hmtx, 0);
    }
    let mut tables: Vec<([u8; 4], Vec<u8>)> =
        vec![(*cff_tag, cff), (*b"head", head), (*b"hhea", hhea), (*b"hmtx", hmtx), (*b"maxp", maxp)];
    tables.extend(extra);
    tables.sort_by(|a, b| a.0.cmp(&b.0));
    let mut out = vec![];
    out.extend_from_slice(b"OTTO");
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

fn build_otf(spec: &CffSpec) -> Vec<u8> {
    build_otf_with(build_cff(spec), spec.glyphs.len() as u16, b"CFF ")
}

/// A font whose glyph 1 is `code` (glyph 0 is an empty .notdef).
fn one_glyph(code: &str) -> CffSpec {
    CffSpec { glyphs: vec![cs("endchar"), cs(code)], ..Default::default() }
}

/// Our outline of glyph 1, checked against `ttf-parser`'s.
fn checked_outline(spec: &CffSpec, glyph: u16) -> Vec<Seg> {
    let data = build_otf(spec);
    let face = ttf_parser::Face::parse(&data, 0).expect("reference parses");
    let font = Font::parse(data.clone()).expect("parses");
    let (ok, mine) = ours(&font, glyph);
    let theirs = reference(&face, glyph);
    assert_eq!(ok, theirs.is_some(), "both draw it, or neither: {mine:?} vs {theirs:?}");
    assert_same_outline("built font", &mine, &theirs.unwrap_or_default());
    mine
}

#[test]
fn every_path_operator_draws_like_the_reference() {
    let codes = [
        // Moves and lines.
        "10 20 rmoveto 100 0 rlineto 0 100 rlineto -100 0 rlineto endchar",
        "50 hmoveto 100 200 -100 hlineto 30 vmoveto 40 50 60 vlineto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 rlineto endchar",
        // Curves of every form, with and without the optional deltas.
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 100 110 120 rrcurveto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 hhcurveto 5 10 20 30 40 hhcurveto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 vvcurveto 5 10 20 30 40 vvcurveto endchar",
        "0 0 rmoveto 10 20 30 40 hvcurveto 50 60 70 80 hvcurveto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 hvcurveto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 100 110 120 13 vhcurveto endchar",
        "0 0 rmoveto 10 20 30 40 5 vhcurveto endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 100 110 120 7 8 rcurveline endchar",
        "0 0 rmoveto 7 8 9 10 11 12 10 20 30 40 50 60 rlinecurve endchar",
        // Flex in its four forms.
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 100 110 120 50 flex endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 hflex endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 hflex1 endchar",
        "0 0 rmoveto 10 20 30 40 50 60 70 80 90 100 110 flex1 endchar",
        "0 0 rmoveto 10 200 30 400 50 60 70 80 90 100 110 flex1 endchar",
        // Several contours: each move closes the one before.
        "0 0 rmoveto 100 hlineto 100 vlineto 200 0 rmoveto 50 hlineto 50 vlineto endchar",
        // 16.16 fixed operands.
        "f:0.5 f:10.25 rmoveto f:100.75 0 rlineto 0 f:-3.5 rlineto endchar",
    ];
    for code in codes {
        let segs = checked_outline(&one_glyph(code), 1);
        assert!(segs.len() > 2, "{code}: {segs:?}");
        assert_eq!(segs.last(), Some(&Seg::Z), "{code}: closed");
    }
}

#[test]
fn lenient_where_the_reference_is_strict() {
    // A charstring without endchar, or with more after it: `ttf-parser` refuses
    // the glyph, this crate draws what is there (and closes it).
    let square = vec![Seg::M(0.0, 0.0), Seg::L(100.0, 0.0), Seg::L(100.0, 100.0), Seg::Z];
    for code in ["0 0 rmoveto 100 hlineto 100 vlineto", "0 0 rmoveto 100 hlineto 100 vlineto endchar 5 5 rlineto"] {
        let font = Font::parse(build_otf(&one_glyph(code))).unwrap();
        assert_eq!(ours(&font, 1), (true, square.clone()), "{code}");
    }
    // A contour that draws nothing is not sent.
    let font =
        Font::parse(build_otf(&one_glyph("5 5 rmoveto 0 0 rmoveto 100 hlineto 100 vlineto 7 7 rmoveto endchar")))
            .unwrap();
    assert_eq!(ours(&font, 1).1, vec![Seg::M(5.0, 5.0), Seg::L(105.0, 5.0), Seg::L(105.0, 105.0), Seg::Z]);
}

#[test]
fn widths_and_hints_are_skipped() {
    // The same square with a width, stems of every kind and masks of two bytes
    // (11 stems), the first with implicit vstems.
    let square = "100 0 rlineto 0 100 rlineto -100 0 rlineto endchar";
    let plain = checked_outline(&one_glyph(&format!("0 0 rmoveto {square}")), 1);
    let variants = [
        format!("333 0 0 rmoveto {square}"),
        format!("333 0 hmoveto 0 vmoveto {square}"),
        format!("333 0 vmoveto {square}"),
        format!("333 1 2 hstem 3 4 vstem 0 0 rmoveto {square}"),
        format!("1 2 3 4 hstemhm 5 6 7 8 9 10 11 12 13 14 15 16 17 18 hintmask hex:ffe0 0 0 rmoveto {square}"),
        format!("333 1 2 3 4 5 6 hstemhm 7 8 9 10 11 12 13 14 15 16 vstemhm hintmask hex:ffe0 0 0 rmoveto {square}"),
        format!(
            "1 2 3 4 hstemhm 5 6 7 8 9 10 11 12 13 14 15 16 17 18 cntrmask hex:0000 0 0 rmoveto hintmask hex:ff00 {square}"
        ),
    ];
    for code in variants {
        assert_eq!(checked_outline(&one_glyph(&code), 1), plain, "{code}");
    }
    // A glyph that is only a width.
    let font = Font::parse(build_otf(&one_glyph("333 endchar"))).unwrap();
    assert_eq!(ours(&font, 1), (true, vec![]));
    assert_eq!(font.glyph_bounds(1), None);
    // seac (endchar with four more arguments) draws nothing and fails nothing.
    let font = Font::parse(build_otf(&one_glyph("0 0 rmoveto 10 hlineto 10 vlineto 0 1 2 65 97 endchar"))).unwrap();
    assert!(ours(&font, 1).0);
}

#[test]
fn subroutines_with_each_bias() {
    // A subroutine at bias + n is called with n. The count decides the bias.
    for (count, bias) in [(5usize, 107i32), (1239, 107), (1240, 1131), (33899, 1131), (33900, 32768)] {
        let filler = vec![cs("return"); count];
        for (n, at) in [(-bias, 0usize), (count as i32 - 1 - bias, count - 1), (7 - bias, 7)] {
            if at >= count {
                continue;
            }
            let mut subrs = filler.clone();
            subrs[at] = cs("100 hlineto 100 vlineto return");
            let code = format!("0 0 rmoveto {n} callgsubr -100 hlineto endchar");
            let global = CffSpec { global_subrs: subrs.clone(), ..one_glyph(&code) };
            let segs = checked_outline(&global, 1);
            assert_eq!(segs.len(), 5, "global, {count} subrs, number {n}: {segs:?}");
            if count < 40000 {
                let local = CffSpec { local_subrs: subrs, ..one_glyph(&code.replace("callgsubr", "callsubr")) };
                assert_eq!(checked_outline(&local, 1), segs, "local, {count} subrs, number {n}");
            }
        }
    }
}

#[test]
fn subroutines_share_the_stack_and_may_end_the_glyph() {
    let spec = CffSpec {
        // Subr 0 (number -107) pushes arguments for the caller's operator; subr 1
        // (-106) draws and ends the glyph.
        local_subrs: vec![cs("100 0 return"), cs("0 100 rlineto endchar")],
        ..one_glyph("0 0 rmoveto -107 callsubr rlineto -106 callsubr")
    };
    let segs = checked_outline(&spec, 1);
    assert_eq!(segs, vec![Seg::M(0.0, 0.0), Seg::L(100.0, 0.0), Seg::L(100.0, 100.0), Seg::Z]);
}

#[test]
fn cid_keyed_fonts_pick_each_glyphs_local_subroutines() {
    // Three Font DICTs whose subroutine -107 draws lines of different lengths.
    let fd_subrs = vec![
        vec![cs("100 hlineto return")],
        vec![cs("200 hlineto return")],
        vec![cs("300 hlineto return"), cs("return")],
    ];
    let glyph = cs("0 0 rmoveto -107 callsubr 50 vlineto endchar");
    for fd_select_format in [0u8, 3] {
        let fd_of = vec![0, 2, 2, 1, 0, 1];
        let spec = CffSpec {
            glyphs: vec![glyph.clone(); fd_of.len()],
            cid: Some(Cid { fd_select_format, fd_subrs: fd_subrs.clone(), fd_of: fd_of.clone() }),
            ..Default::default()
        };
        for (g, fd) in fd_of.iter().enumerate() {
            let segs = checked_outline(&spec, g as u16);
            let len = 100.0 * (*fd as f32 + 1.0);
            assert_eq!(segs[1], Seg::L(len, 0.0), "format {fd_select_format}, glyph {g}");
        }
    }
}

#[test]
fn cff2_and_other_outlines_are_refused() {
    let spec = one_glyph("0 0 rmoveto 10 hlineto 10 vlineto endchar");
    assert!(Font::parse(build_otf(&spec)).is_some());
    // Only a CFF2 table.
    assert!(Font::parse(build_otf_with(build_cff(&spec), 2, b"CFF2")).is_none());
    // A CFF table of another major version.
    let mut cff = build_cff(&spec);
    cff[0] = 2;
    assert!(Font::parse(build_otf_with(cff, 2, b"CFF ")).is_none());
}

// ---------------------------------------------------------------------------
// Damaged fonts.

/// Outline, box and pixels of every glyph, at a couple of sizes. Must not panic.
fn exercise(data: Vec<u8>) {
    let Some(font) = Font::parse(data) else {
        return;
    };
    let font = Rc::new(font);
    for g in 0..font.num_glyphs().min(64) {
        let mut r = Record::default();
        font.outline(g, &mut r);
        let mut q = Record { quads_only: true, ..Default::default() };
        font.outline(g, &mut q);
        let _ = font.glyph_bounds(g);
        let _ = font.advance_width(g);
    }
    for size in [12u16, 300] {
        let mut face = TtfFace::new(font.clone(), size);
        let mut img = GlyphImage::new();
        for c in "Ag1中あ한\u{0}".chars() {
            let _ = face.glyph_metrics(c);
            face.rasterize(c, &mut img);
        }
    }
}

#[test]
fn hostile_charstrings_end_cleanly() {
    let started = std::time::Instant::now();
    let cases: Vec<CffSpec> = vec![
        // A subroutine that calls itself.
        CffSpec { local_subrs: vec![cs("-107 callsubr")], ..one_glyph("0 0 rmoveto -107 callsubr endchar") },
        CffSpec { global_subrs: vec![cs("-107 callgsubr")], ..one_glyph("0 0 rmoveto -107 callgsubr endchar") },
        // Two that call each other, then a wide tree: each calls the next twenty times.
        CffSpec {
            local_subrs: vec![cs("-106 callsubr"), cs("-107 callsubr")],
            ..one_glyph("0 0 rmoveto -107 callsubr endchar")
        },
        CffSpec {
            local_subrs: (0..11)
                .map(|i| {
                    cs(&format!("{} {}", vec![format!("{} callsubr", i - 106); 20].join(" "), "1 1 rlineto return"))
                })
                .collect(),
            ..one_glyph("0 0 rmoveto -107 callsubr endchar")
        },
        // Subroutine numbers out of range, huge, and with no subroutines at all.
        CffSpec { local_subrs: vec![cs("return")], ..one_glyph("0 0 rmoveto 5000 callsubr endchar") },
        one_glyph("0 0 rmoveto -107 callsubr endchar"),
        one_glyph("0 0 rmoveto f:32767 callgsubr endchar"),
        one_glyph("0 0 rmoveto f:-32768 callgsubr endchar"),
        // Too many arguments, too few, drawing before moving, unknown operators.
        one_glyph(&format!("0 0 rmoveto {} rlineto endchar", vec!["1"; 50].join(" "))),
        one_glyph("0 0 rmoveto 1 rrcurveto endchar"),
        one_glyph("0 0 rmoveto rmoveto hlineto vlineto flex hflex endchar"),
        one_glyph("10 10 rlineto endchar"),
        one_glyph("0 0 rmoveto hex:0002 hex:0c00 hex:0c17 endchar"),
        // A mask that runs past the end; an operand cut off.
        one_glyph("1 2 hstemhm 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 hintmask"),
        CffSpec { glyphs: vec![cs("endchar"), vec![28, 1]], ..Default::default() },
        CffSpec { glyphs: vec![cs("endchar"), vec![255, 1, 2]], ..Default::default() },
    ];
    for spec in cases {
        let data = build_otf(&spec);
        let font = Font::parse(data.clone()).expect("the font itself is sound");
        let mut r = Record::default();
        let _ = font.outline(1, &mut r);
        // Every contour that was begun is closed.
        let moves = r.segs.iter().filter(|s| matches!(s, Seg::M(..))).count();
        let closes = r.segs.iter().filter(|s| **s == Seg::Z).count();
        assert_eq!(moves, closes, "{:?}", r.segs);
        exercise(data);
    }
    assert!(started.elapsed().as_secs() < 20, "hostile charstrings took {:?}", started.elapsed());
}

#[test]
fn damaged_cff_structures_are_refused() {
    let spec = CffSpec {
        local_subrs: vec![cs("return")],
        global_subrs: vec![cs("return")],
        ..one_glyph("0 0 rmoveto 10 hlineto 10 vlineto endchar")
    };
    let cff = build_cff(&spec);
    let at = 4; // the Name INDEX
    // Offset sizes of 0 and 5.
    for off_size in [0u8, 5, 255] {
        let mut bad = cff.clone();
        bad[at + 2] = off_size;
        assert!(Font::parse(build_otf_with(bad, 2, b"CFF ")).is_none(), "offSize {off_size}");
    }
    // A count far beyond the data, in every INDEX of the header.
    for count in [2u16, 1000, 65535] {
        let mut bad = cff.clone();
        bad[at..at + 2].copy_from_slice(&count.to_be_bytes());
        assert!(Font::parse(build_otf_with(bad, 2, b"CFF ")).is_none(), "count {count}");
    }
    // Every truncation of the table, and the table cut out of the file.
    for len in 0..cff.len() {
        let font = Font::parse(build_otf_with(cff[..len].to_vec(), 2, b"CFF "));
        if let Some(font) = font {
            let _ = ours(&font, 1);
        }
    }
    // Every byte of the table set to a few values.
    for i in 0..cff.len() {
        for v in [0u8, 1, 4, 0x7f, 0xff] {
            let mut bad = cff.clone();
            bad[i] = v;
            exercise(build_otf_with(bad, 2, b"CFF "));
        }
    }
}

/// Random damage to the real fonts: `FONT_FUZZ_ITER` mutations each (default 300).
#[test]
fn damaged_cff_fonts_do_not_panic() {
    let iterations: usize = std::env::var("FONT_FUZZ_ITER").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    let mut seed = 0x2545_f491_4f6c_dd1du64;
    let mut rand = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for file in ["SourceCodePro-Regular.otf", "TFTestCJK.otf"] {
        let data = font_file(file);
        // Where the CFF table is, to aim most of the damage at it.
        let font = ttf_parser::RawFace::parse(&data, 0).unwrap();
        let table = font.table(ttf_parser::Tag::from_bytes(b"CFF ")).unwrap();
        let start = table.as_ptr() as usize - data.as_ptr() as usize;
        let (cff_start, cff_len) = (start, table.len());
        for _ in 0..iterations {
            let mut bad = data.clone();
            let n = 1 + rand() % 8;
            for _ in 0..n {
                let i = if rand() % 4 == 0 {
                    rand() as usize % bad.len()
                } else {
                    cff_start + rand() as usize % cff_len.min(4096)
                };
                bad[i] = rand() as u8;
            }
            if rand() % 8 == 0 {
                bad.truncate(rand() as usize % bad.len());
            }
            exercise(bad);
        }
    }
}

// ---------------------------------------------------------------------------
// From the review of 2026-12-01.

#[test]
fn dotsection_is_ignored() {
    // Deprecated, "to be ignored" (TN #5177); fonts converted from Type 1 have it.
    let with = one_glyph("0 0 rmoveto 100 hlineto hex:0c00 100 vlineto -100 hlineto endchar");
    let without = one_glyph("0 0 rmoveto 100 hlineto 100 vlineto -100 hlineto endchar");
    let (a, b) = (Font::parse(build_otf(&with)).unwrap(), Font::parse(build_otf(&without)).unwrap());
    assert_eq!(ours(&a, 1), ours(&b, 1));
}

#[test]
fn quadratics_keep_their_tolerance_for_strongly_bent_cubics() {
    // At 1000 units per em the quadratics stay within 0.1 units of the cubic.
    let spec = one_glyph("0 0 rmoveto 0 3000 1000 -6000 0 3000 rrcurveto endchar");
    let font = Font::parse(build_otf(&spec)).unwrap();
    let (_, cubics) = ours(&font, 1);
    let mut r = Record { quads_only: true, ..Default::default() };
    font.outline(1, &mut r);
    let mut dense = vec![];
    sample(&cubics, |x, y| dense.push((x, y)));
    let mut worst = 0.0f32;
    sample(&r.segs, |x, y| {
        let d = dense.windows(2).map(|w| segment_distance(w[0], w[1], (x, y))).fold(f32::MAX, f32::min);
        worst = worst.max(d);
    });
    assert!(worst <= 0.1 * 1.5, "quadratics stray {worst} units");
}

#[test]
fn colr_glyphs_with_wild_coordinates_are_refused() {
    // Moves that add up to about 2^21 units, at 16 units per em and 16384 ppem:
    // the box's top is beyond what an i32 pixel holds.
    let mut code = String::new();
    for _ in 0..64 {
        code.push_str("0 32767 rmoveto ");
    }
    code.push_str("0 63 rmoveto 1 0 rlineto 0 f:1.5 rlineto -1 0 rlineto endchar");
    let cff = build_cff(&CffSpec { glyphs: vec![cs("endchar"), cs(&code), cs("endchar")], ..Default::default() });
    let mut colr = vec![];
    for v in [0u16, 1] {
        push16(&mut colr, v);
    }
    push32(&mut colr, 14);
    push32(&mut colr, 20);
    push16(&mut colr, 1);
    for v in [2u16, 0, 1, 1, 0] {
        push16(&mut colr, v);
    }
    let mut cpal = vec![];
    for v in [0u16, 1, 1, 1] {
        push16(&mut cpal, v);
    }
    push32(&mut cpal, 14);
    push16(&mut cpal, 0);
    cpal.extend([0, 0, 255, 255]);
    let data = build_otf_tables(cff, 3, b"CFF ", 16, vec![(*b"COLR", colr), (*b"CPAL", cpal)]);
    let font = Font::parse(data).unwrap();
    assert!(font.has_color_glyphs());
    if let Some(g) = font.color_glyph(2, 16384) {
        assert!(g.top > i32::MIN / 2 && g.top < i32::MAX / 2, "top {}", g.top);
    }
}
