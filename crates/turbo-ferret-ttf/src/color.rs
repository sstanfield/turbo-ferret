//! Color glyphs: bitmaps in `sbix` (Apple) and `CBDT`/`CBLC` (Google), and layers
//! of outlines in `COLR` version 0 with colors from `CPAL`.
//!
//! The formats are described in Microsoft's OpenType specification and Apple's
//! TrueType Reference Manual; the code is written for this crate from them. Only
//! PNG images are used (`sbix` may also hold JPEG and TIFF, which are skipped).
//! COLR version 1 (gradients and transforms) is not supported, but the version 0
//! records a version 1 table carries are used.
//!
//! Every read is bounds checked; a damaged table gives `None` for the glyph.

use alloc::vec;
use alloc::vec::Vec;

use turbo_ferret::math::{ceil, floor};

use crate::font::{BoundsSink, Font, Table, u8_at, u16_at, u32_at};
use crate::raster::Raster;

/// The largest side of a color glyph rendered from layers, in pixels.
const MAX_LAYERED_SIDE: i32 = 2048;

/// Most layers drawn for one `COLR` glyph (real fonts use a few dozen).
const MAX_LAYERS: u16 = 256;

/// Most pixel steps (layers times the box's area) one `COLR` glyph may take: each
/// layer is rasterized and composited over the whole box.
const MAX_LAYERED_WORK: u64 = 32 << 20;

/// Most `CBLC` index subtable records looked at for one glyph, over all strikes.
const MAX_CBLC_RECORDS: usize = 1 << 16;

/// Most strikes looked at in an `sbix` or `CBLC` table (real fonts have about ten).
const MAX_STRIKES: usize = 1024;

/// A color glyph as an image: premultiplied RGBA8, row by row, and where it goes.
/// Bitmap glyphs come at the size of the strike they were drawn for (`ppem`); the
/// caller scales them to the size it needs, by its pixels per em over `ppem`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ColorGlyph {
    pub width: u32,
    pub height: u32,
    /// `width * height * 4` bytes: premultiplied red, green, blue, alpha.
    pub rgba: Vec<u8>,
    /// From the pen position to the image's left edge, in pixels at `ppem`.
    pub left: i32,
    /// From the baseline up to the image's top edge, in pixels at `ppem`.
    pub top: i32,
    /// The pixels per em the image was made for: the strike's, for a bitmap; the
    /// size asked for, for layers of outlines.
    pub ppem: u16,
}

/// A color glyph's PNG image as stored in the font, before decoding (for hosts that
/// decode PNG themselves). The placement is as in [`ColorGlyph`]; the size is read
/// from the PNG header.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct PngGlyph<'a> {
    pub png: &'a [u8],
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub ppem: u16,
}

/// The color tables of a font, located when it is parsed.
#[derive(Clone, Debug, Default)]
pub(crate) struct ColorTables {
    pub(crate) sbix: Option<Table>,
    /// `CBLC` and `CBDT`, which only make sense together.
    pub(crate) cb: Option<(Table, Table)>,
    /// `COLR` (with version 0 records) and `CPAL`.
    pub(crate) colr: Option<(Table, Table)>,
}

impl ColorTables {
    /// Find the color tables with `find` and keep those whose header makes sense.
    pub(crate) fn locate(d: &[u8], find: impl Fn(&[u8; 4]) -> Option<Table>) -> ColorTables {
        let sbix = find(b"sbix").filter(|t| {
            let s = table(d, *t);
            u16_at(s, 0) == Some(1) && u32_at(s, 4).is_some_and(|n| n > 0)
        });
        let cb = find(b"CBLC").zip(find(b"CBDT")).filter(|(cblc, _)| {
            let s = table(d, *cblc);
            u16_at(s, 0) == Some(3) && u32_at(s, 4).is_some_and(|n| n > 0)
        });
        let colr = find(b"COLR").zip(find(b"CPAL")).filter(|(colr, cpal)| {
            let (c, p) = (table(d, *colr), table(d, *cpal));
            u16_at(c, 0).is_some_and(|v| v <= 1)
                && u16_at(c, 2).is_some_and(|n| n > 0)
                && u16_at(p, 4).is_some_and(|n| n > 0)
        });
        ColorTables { sbix, cb, colr }
    }

    pub(crate) fn any(&self) -> bool {
        self.sbix.is_some() || self.cb.is_some() || self.colr.is_some()
    }
}

/// The bytes of a table (empty if it does not fit the file, which `find` has
/// checked already).
fn table(d: &[u8], t: Table) -> &[u8] {
    d.get(t.offset..t.offset.saturating_add(t.len)).unwrap_or(&[])
}

/// The width and height in a PNG header, if `png` starts like a PNG.
fn png_size(png: &[u8]) -> Option<(u32, u32)> {
    if png.get(..8)? != b"\x89PNG\r\n\x1a\n" || png.get(12..16)? != b"IHDR" {
        return None;
    }
    let (w, h) = (u32_at(png, 16)?, u32_at(png, 20)?);
    (w > 0 && h > 0).then_some((w, h))
}

/// Order of preference among strikes for `want` pixels per em: the smallest at least
/// as large, else the largest. Returns a sort key (smaller is better).
fn strike_rank(ppem: u16, want: u16) -> (u8, u16) {
    if ppem >= want { (0, ppem - want) } else { (1, want - ppem) }
}

impl Font {
    /// True if the font has color glyphs (`sbix`, `CBDT`/`CBLC`, or `COLR` with
    /// `CPAL`). Not every glyph need have one.
    pub fn has_color_glyphs(&self) -> bool {
        self.color_tables().any()
    }

    /// The color image of `glyph` for `ppem` pixels per em, if it has one: from the
    /// bitmap strike closest to `ppem` (preferring one at least as large), or the
    /// layers of a `COLR` glyph rendered at `ppem`, with layers in the text color
    /// drawn black (see [`color_glyph_with_foreground`](Self::color_glyph_with_foreground)).
    /// Bitmaps need the `png` feature (on by default); without it, see
    /// [`color_glyph_png`](Self::color_glyph_png).
    pub fn color_glyph(&self, glyph: u16, ppem: u16) -> Option<ColorGlyph> {
        self.color_glyph_with_foreground(glyph, ppem, [0, 0, 0, 255])
    }

    /// As [`color_glyph`](Self::color_glyph), with the color (straight RGBA) that
    /// `COLR` layers meant to be in the text color are drawn in.
    pub fn color_glyph_with_foreground(&self, glyph: u16, ppem: u16, foreground: [u8; 4]) -> Option<ColorGlyph> {
        if ppem == 0 || glyph >= self.num_glyphs() {
            return None;
        }
        #[cfg(feature = "png")]
        if let Some(p) = self.color_glyph_png(glyph, ppem) {
            if let Some(g) = decode_png(&p) {
                return Some(g);
            }
        }
        self.colr_glyph(glyph, ppem, foreground)
    }

    /// The PNG image of a bitmap color glyph (`sbix` or `CBDT`) as stored, from the
    /// strike closest to `ppem` (preferring one at least as large). `None` for a glyph
    /// without one, or one in another image format.
    pub fn color_glyph_png(&self, glyph: u16, ppem: u16) -> Option<PngGlyph<'_>> {
        let t = self.color_tables();
        if glyph >= self.num_glyphs() {
            return None;
        }
        if let Some(sbix) = t.sbix {
            if let Some(p) = self.sbix_glyph(sbix, glyph, ppem) {
                return Some(p);
            }
        }
        let (cblc, cbdt) = t.cb?;
        self.cbdt_glyph(cblc, cbdt, glyph, ppem)
    }

    /// `sbix`: strikes of images, one per glyph and strike.
    fn sbix_glyph(&self, t: Table, glyph: u16, want: u16) -> Option<PngGlyph<'_>> {
        let s = table(self.data(), t);
        let count = u32_at(s, 4)? as usize;
        // Bound the count by the table: each strike has a 4-byte offset.
        if count > s.len() / 4 {
            return None;
        }
        // The strikes that have an image for the glyph, best first.
        let mut best: Option<((u8, u16), PngGlyph)> = None;
        for i in 0..count.min(MAX_STRIKES) {
            let strike = u32_at(s, 8 + i * 4)? as usize;
            let Some(ppem) = u16_at(s, strike).filter(|&p| p > 0) else { continue };
            let rank = strike_rank(ppem, want);
            if best.as_ref().is_some_and(|(r, _)| *r <= rank) {
                continue;
            }
            if let Some(p) = sbix_image(s, strike, glyph, ppem, self.num_glyphs(), 0) {
                best = Some((rank, p));
            }
        }
        best.map(|(_, p)| p)
    }

    /// `CBLC` (where) and `CBDT` (the images).
    fn cbdt_glyph(&self, cblc: Table, cbdt: Table, glyph: u16, want: u16) -> Option<PngGlyph<'_>> {
        let (l, d) = (table(self.data(), cblc), table(self.data(), cbdt));
        let count = u32_at(l, 4)? as usize;
        if count > l.len() / 48 {
            return None;
        }
        let mut best: Option<((u8, u16), PngGlyph)> = None;
        let mut records = MAX_CBLC_RECORDS;
        for i in 0..count.min(MAX_STRIKES) {
            let size = 8 + i * 48;
            let (first, last) = (u16_at(l, size + 40)?, u16_at(l, size + 42)?);
            let ppem = u16::from(u8_at(l, size + 45)?);
            if glyph < first || glyph > last || ppem == 0 || u8_at(l, size + 46)? != 32 {
                continue; // not this strike's glyph, or not a color strike
            }
            let rank = strike_rank(ppem, want);
            if best.as_ref().is_some_and(|(r, _)| *r <= rank) {
                continue;
            }
            if let Some(p) = cbdt_image(l, d, size, glyph, ppem, &mut records) {
                best = Some((rank, p));
            }
        }
        best.map(|(_, p)| p)
    }

    /// `COLR` version 0: the glyph's layers, each an outline in a palette color,
    /// drawn bottom to top at `ppem`.
    fn colr_glyph(&self, glyph: u16, ppem: u16, foreground: [u8; 4]) -> Option<ColorGlyph> {
        let (colr, cpal) = self.color_tables().colr?;
        let (c, p) = (table(self.data(), colr), table(self.data(), cpal));
        let bases = u16_at(c, 2)? as usize;
        let base_at = u32_at(c, 4)? as usize;
        let layers_at = u32_at(c, 8)? as usize;
        let num_layers = u16_at(c, 12)?;
        // The base glyph record: sorted by glyph id.
        let (mut lo, mut hi) = (0usize, bases);
        let rec = loop {
            if lo >= hi {
                return None;
            }
            let mid = (lo + hi) / 2;
            let rec = base_at.checked_add(mid * 6)?;
            let g = u16_at(c, rec)?;
            if g == glyph {
                break rec;
            } else if g < glyph {
                lo = mid + 1;
            } else {
                hi = mid;
            }
        };
        let first = u16_at(c, rec + 2)?;
        let count = u16_at(c, rec + 4)?;
        if count == 0 || count > MAX_LAYERS || u32::from(first) + u32::from(count) > u32::from(num_layers) {
            return None;
        }
        let layer = |i: u16| -> Option<(u16, u16)> {
            let at = layers_at.checked_add((usize::from(first) + usize::from(i)) * 4)?;
            Some((u16_at(c, at)?, u16_at(c, at + 2)?))
        };

        // The pixel box around every layer.
        let scale = f32::from(ppem) / f32::from(self.units_per_em());
        let mut bounds = BoundsSink::default();
        for i in 0..count {
            self.outline(layer(i)?.0, &mut bounds);
        }
        let (x_min, y_min, x_max, y_max) = bounds.get()?;
        // Edges far outside any sensible image (from wild coordinates) would
        // saturate in the casts below.
        let sane = |v: f32| v.is_finite() && v.abs() < 1e9;
        if ![x_min, y_min, x_max, y_max].iter().all(|&v| sane(v * scale)) {
            return None;
        }
        let x0 = floor(x_min * scale) as i32;
        let y0 = floor(-y_max * scale) as i32;
        let (w, h) =
            ((ceil(x_max * scale) as i32).saturating_sub(x0), (ceil(-y_min * scale) as i32).saturating_sub(y0));
        if w <= 0 || h <= 0 || w > MAX_LAYERED_SIDE || h > MAX_LAYERED_SIDE {
            return None;
        }
        if u64::from(count) * w as u64 * h as u64 > MAX_LAYERED_WORK {
            return None;
        }

        // Palette 0.
        let entries = u16_at(p, 2)?;
        let records_at = u32_at(p, 8)? as usize;
        let palette_first = u16_at(p, 12)?;
        let mut out = vec![0u8; w as usize * h as usize * 4];
        let mut raster = Raster::new(w as usize, h as usize);
        let mut coverage = Vec::new();
        for i in 0..count {
            let (g, index) = layer(i)?;
            let [r, gr, b, a] = if index == 0xFFFF {
                foreground
            } else {
                if index >= entries {
                    return None;
                }
                let at = records_at.checked_add((usize::from(palette_first) + usize::from(index)) * 4)?;
                // Stored blue, green, red, alpha.
                let [b, g, r, a] = u32_at(p, at)?.to_be_bytes();
                [r, g, b, a]
            };
            raster.reset(w as usize, h as usize);
            let mut sink = crate::raster::PixelSink::new(&mut raster, scale, x0 as f32, y0 as f32);
            self.outline(g, &mut sink);
            raster.coverage(&mut coverage);
            // Source over destination, premultiplied.
            for (px, &cov) in out.chunks_exact_mut(4).zip(&coverage) {
                let alpha = u32::from(cov) * u32::from(a); // up to 255 * 255
                if alpha == 0 {
                    continue;
                }
                let src = [r, gr, b].map(|v| (u32::from(v) * alpha + 32512) / 65025);
                let sa = (alpha + 127) / 255;
                let keep = 255 - sa;
                for k in 0..3 {
                    px[k] = (src[k] + (u32::from(px[k]) * keep + 127) / 255).min(255) as u8;
                }
                px[3] = (sa + (u32::from(px[3]) * keep + 127) / 255).min(255) as u8;
            }
        }
        Some(ColorGlyph { width: w as u32, height: h as u32, rgba: out, left: x0, top: -y0, ppem })
    }
}

/// The image of `glyph` in the `sbix` strike at `strike` (offsets in the table `s`).
/// A `dupe` refers to another glyph's image in the same strike, once.
fn sbix_image(s: &[u8], strike: usize, glyph: u16, ppem: u16, num_glyphs: u16, depth: u8) -> Option<PngGlyph<'_>> {
    let g = usize::from(glyph);
    if glyph >= num_glyphs {
        return None;
    }
    let offsets = strike.checked_add(4)?;
    let start = strike.checked_add(u32_at(s, offsets + g * 4)? as usize)?;
    let end = strike.checked_add(u32_at(s, offsets + g * 4 + 4)? as usize)?;
    if end <= start.checked_add(8)? || end > s.len() {
        return None; // no image (or a damaged one)
    }
    let (x, y) = (u16_at(s, start)? as i16, u16_at(s, start + 2)? as i16);
    let data = &s[start + 8..end];
    match &s[start + 4..start + 8] {
        b"png " => {
            let (width, height) = png_size(data)?;
            let top = i32::from(y).checked_add(i32::try_from(height).ok()?)?;
            Some(PngGlyph { png: data, width, height, left: i32::from(x), top, ppem })
        }
        b"dupe" if depth == 0 => sbix_image(s, strike, u16_at(data, 0)?, ppem, num_glyphs, 1),
        _ => None, // jpg, tiff, pdf, mask: not supported
    }
}

/// The image of `glyph` in the `CBLC` strike whose BitmapSize record is at `size`.
/// `records` is what is left of the budget for index subtable records.
fn cbdt_image<'a>(
    l: &[u8],
    d: &'a [u8],
    size: usize,
    glyph: u16,
    ppem: u16,
    records: &mut usize,
) -> Option<PngGlyph<'a>> {
    let array = u32_at(l, size)? as usize;
    let subtables = u32_at(l, size + 8)? as usize;
    if subtables > l.len() / 8 {
        return None;
    }
    // The index subtable that covers the glyph.
    let mut found = None;
    for i in 0..subtables {
        *records = records.checked_sub(1)?;
        let rec = array.checked_add(i * 8)?;
        let (first, last) = (u16_at(l, rec)?, u16_at(l, rec + 2)?);
        if first <= glyph && glyph <= last {
            found = Some((first, array.checked_add(u32_at(l, rec + 4)? as usize)?));
            break;
        }
    }
    let (first, sub) = found?;
    let index_format = u16_at(l, sub)?;
    let image_format = u16_at(l, sub + 2)?;
    let image_data = u32_at(l, sub + 4)? as usize;
    let k = usize::from(glyph - first);
    // Where the glyph's data is in CBDT, and the metrics of formats 2 and 5.
    let mut big_metrics: Option<usize> = None;
    let (start, end) = match index_format {
        1 => (u32_at(l, sub + 8 + k * 4)? as usize, u32_at(l, sub + 12 + k * 4)? as usize),
        3 => (usize::from(u16_at(l, sub + 8 + k * 2)?), usize::from(u16_at(l, sub + 10 + k * 2)?)),
        2 => {
            let image_size = u32_at(l, sub + 8)? as usize;
            big_metrics = Some(sub + 12);
            (k.checked_mul(image_size)?, (k + 1).checked_mul(image_size)?)
        }
        4 => {
            // Sparse: (glyph, offset) pairs, sorted, and one more for the end.
            let n = u32_at(l, sub + 8)? as usize;
            if n > l.len() / 4 {
                return None;
            }
            let pair =
                |i: usize| -> Option<(u16, u16)> { Some((u16_at(l, sub + 12 + i * 4)?, u16_at(l, sub + 14 + i * 4)?)) };
            let (mut lo, mut hi) = (0usize, n);
            loop {
                if lo >= hi {
                    return None;
                }
                let mid = (lo + hi) / 2;
                let (g, offset) = pair(mid)?;
                if g == glyph {
                    break (usize::from(offset), usize::from(pair(mid + 1)?.1));
                } else if g < glyph {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            }
        }
        5 => {
            let image_size = u32_at(l, sub + 8)? as usize;
            big_metrics = Some(sub + 12);
            let n = u32_at(l, sub + 20)? as usize;
            if n > l.len() / 2 {
                return None;
            }
            let (mut lo, mut hi) = (0usize, n);
            let i = loop {
                if lo >= hi {
                    return None;
                }
                let mid = (lo + hi) / 2;
                let g = u16_at(l, sub + 24 + mid * 2)?;
                if g == glyph {
                    break mid;
                } else if g < glyph {
                    lo = mid + 1;
                } else {
                    hi = mid;
                }
            };
            (i.checked_mul(image_size)?, (i + 1).checked_mul(image_size)?)
        }
        _ => return None,
    };
    let (start, end) = (image_data.checked_add(start)?, image_data.checked_add(end)?);
    if end <= start || end > d.len() {
        return None;
    }
    let g = &d[start..end];
    // Bearings from the small or big metrics (height, width, bearing x, bearing y, ...).
    let (bx, by, rest) = match image_format {
        17 => (u8_at(g, 2)? as i8, u8_at(g, 3)? as i8, 5),
        18 => (u8_at(g, 2)? as i8, u8_at(g, 3)? as i8, 8),
        19 => {
            let m = big_metrics?;
            (u8_at(l, m + 2)? as i8, u8_at(l, m + 3)? as i8, 0)
        }
        _ => return None,
    };
    let len = u32_at(g, rest)? as usize;
    let png = g.get(rest + 4..(rest + 4).checked_add(len)?)?;
    let (width, height) = png_size(png)?;
    Some(PngGlyph { png, width, height, left: i32::from(bx), top: i32::from(by), ppem })
}

/// Decode a bitmap glyph's PNG and premultiply it.
#[cfg(feature = "png")]
fn decode_png(p: &PngGlyph) -> Option<ColorGlyph> {
    use turbo_ferret::image::{Limits, png};
    // Glyph images are small; this keeps a damaged header from asking for much.
    let limits = Limits { max_width: 4096, max_height: 4096, max_bytes: 16 << 20 };
    let img = png::decode(p.png, &limits).ok()?;
    let (w, h) = (u32::try_from(img.size.w).ok()?, u32::try_from(img.size.h).ok()?);
    let mut rgba = img.rgba;
    for px in rgba.chunks_exact_mut(4) {
        let a = u16::from(px[3]);
        for v in &mut px[..3] {
            *v = ((u16::from(*v) * a + 127) / 255) as u8;
        }
    }
    // The placement is for the size in the header, which is the decoded size.
    Some(ColorGlyph { width: w, height: h, rgba, left: p.left, top: p.top, ppem: p.ppem })
}

/// Scale a premultiplied RGBA image to `dw` x `dh` by area averaging: each output
/// pixel is the mean of the source area it covers (also when enlarging, where that
/// area is a fraction of a pixel).
pub(crate) fn resize_rgba(src: &[u8], sw: usize, sh: usize, dw: usize, dh: usize) -> Vec<u8> {
    let mut out = vec![0u8; dw * dh * 4];
    if sw == 0 || sh == 0 || dw == 0 || dh == 0 || src.len() < sw * sh * 4 {
        return out;
    }
    // The source spans (start, weights) each output column or row covers.
    let spans = |s: usize, d: usize| -> Vec<(usize, Vec<f32>)> {
        let ratio = s as f32 / d as f32;
        (0..d)
            .map(|i| {
                let (a, b) = (i as f32 * ratio, ((i + 1) as f32 * ratio).min(s as f32));
                let first = floor(a) as usize;
                let mut weights = Vec::new();
                let mut x = first;
                while (x as f32) < b && x < s {
                    let lo = a.max(x as f32);
                    let hi = b.min(x as f32 + 1.0);
                    weights.push((hi - lo).max(0.0));
                    x += 1;
                }
                let total: f32 = weights.iter().sum();
                if total > 0.0 {
                    for w in &mut weights {
                        *w /= total;
                    }
                }
                (first.min(s - 1), weights)
            })
            .collect()
    };
    let (cols, rows) = (spans(sw, dw), spans(sh, dh));
    // Columns first, into a float buffer of sh rows of dw pixels.
    let mut mid = vec![0f32; dw * sh * 4];
    for y in 0..sh {
        for (x, (first, weights)) in cols.iter().enumerate() {
            let mut acc = [0f32; 4];
            for (k, w) in weights.iter().enumerate() {
                let at = (y * sw + first + k) * 4;
                for c in 0..4 {
                    acc[c] += f32::from(src[at + c]) * w;
                }
            }
            mid[(y * dw + x) * 4..(y * dw + x) * 4 + 4].copy_from_slice(&acc);
        }
    }
    for (y, (first, weights)) in rows.iter().enumerate() {
        for x in 0..dw {
            let mut acc = [0f32; 4];
            for (k, w) in weights.iter().enumerate() {
                let at = ((first + k) * dw + x) * 4;
                for c in 0..4 {
                    acc[c] += mid[at + c] * w;
                }
            }
            for c in 0..4 {
                out[(y * dw + x) * 4 + c] = (acc[c] + 0.5).clamp(0.0, 255.0) as u8;
            }
        }
    }
    // Keep it premultiplied: no channel above alpha.
    for px in out.chunks_exact_mut(4) {
        let a = px[3];
        for v in &mut px[..3] {
            *v = (*v).min(a);
        }
    }
    out
}
