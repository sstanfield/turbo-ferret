//! TrueType and OpenType fonts for Turbo Ferret: a parser, an anti-aliased
//! rasterizer and a [`FontBackend`] that puts them behind the font manager.
//!
//! Turbo Ferret is a Rust port of Turbo Badger by Emil Segerås
//! (<https://github.com/fruxo/turbobadger>). It is not the original software, and it
//! is not endorsed by its author.
//!
//! # Using it
//!
//! ```ignore
//! ui.fonts_mut().add_backend(Box::new(turbo_ferret_ttf::TtfBackend::new()));
//! ui.add_font("DejaVu", "DejaVuSans.ttf");
//! ui.create_font_face(FontDesc::new(tbid!("DejaVu"), 14));
//! ```
//!
//! Glyphs are rasterized on first use into the core's glyph cache, like any other
//! font. An app that must not carry this crate can rasterize its fonts ahead of time
//! with the `turbo-ferret-fontgen` tool and ship the bitmaps.
//!
//! # What is supported
//!
//! - TrueType outlines (`glyf`): simple and composite glyphs.
//! - PostScript outlines (`.otf` with a `CFF ` table, Type 2 charstrings), CID-keyed
//!   fonts included. Their curves are cubic: [`OutlineSink::cubic_to`] receives them,
//!   or the font sends them as quadratics to a sink that declines. `CFF2` (variable
//!   PostScript outlines) is refused.
//! - Character maps of formats 4 and 12 (and 0 and 6) in a Unicode encoding.
//! - Any font of a `.ttc` collection ([`Font::collection_len`],
//!   [`Font::parse_index`]). [`TtfBackend`] opens the first of a file it loads;
//!   another, parsed by the application, is given to it with
//!   [`TtfBackend::add_font`].
//! - Bytes shared, not copied ([`Font::parse_shared`], [`SharedBytes`]): the faces
//!   of one collection over one buffer, or a font over a mapping of its file that the
//!   application made (this crate has no `unsafe` and maps nothing itself). A font
//!   given with [`TtfBackend::add_font`] is opened at every size without loading
//!   its file again.
//! - Color glyphs: bitmaps in `sbix` and `CBDT`/`CBLC` (PNG, with the `png`
//!   feature, on by default) and layers in `COLR` version 0 with `CPAL`
//!   ([`Font::color_glyph`]). The backend draws them in place of the outline.
//! - What the font says about itself: [`Font::os2`] (weight, style bits,
//!   typographic metrics), [`Font::post`] (underline, fixed pitch),
//!   [`Font::name`], [`Font::family_name`] and [`Font::subfamily_name`].
//! - No hinting, no kerning, no shaping, no variable-font axes, no `COLR` version 1.
//!   Turbo Badger's TrueType backends did not kern or shape either, and its
//!   stb_truetype backend did not hint.
//!
//! # Size
//!
//! `FontDesc::size` is the em size in pixels, as in CSS and FreeType (and TB's
//! FreeType backend). TB's stb_truetype backend instead scaled the ascent plus
//! descent to 1.3 times the size.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod cff;
mod color;
mod font;
mod info;
mod raster;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;
use core::cell::RefCell;

use turbo_ferret::font::{FontBackend, FontMetrics, GlyphFormat, GlyphImage, GlyphMetrics, GlyphSource, LoadCtx};
use turbo_ferret::geom::Size;
use turbo_ferret::math::{ceil, floor, round_i32};

pub use color::{ColorGlyph, PngGlyph};
use font::BoundsSink;
pub use font::{Bounds, Font, OutlineSink, SharedBytes};
pub use info::{Os2, Post, name_id};
use raster::PixelSink;
pub use raster::Raster;

/// The largest glyph bitmap that is rasterized, in pixels per side.
const MAX_GLYPH_SIDE: i32 = 2048;

/// The TrueType [`FontBackend`]. Accepts files that start with a TrueType header,
/// whatever their name. A file opened at several sizes is parsed once.
/// TB: tb_font_renderer_stb.cpp register_stb_font_renderer
#[derive(Default)]
pub struct TtfBackend {
    /// Fonts opened so far, by path.
    fonts: RefCell<Vec<(String, Rc<Font>)>>,
    /// Fonts the application gave ([`TtfBackend::add_font`]), by path: opened
    /// without loading their files.
    added: RefCell<Vec<(String, Rc<Font>)>>,
}

impl TtfBackend {
    pub fn new() -> TtfBackend {
        TtfBackend::default()
    }

    /// Use `font` for `path` (the path the font is added to the `Ui` with): it is
    /// opened from here at every size, its file never loaded. The font may be any
    /// face of a collection, and over bytes shared with the application
    /// ([`Font::parse_shared`]), so the UI holds no copy of its own. Replaces what
    /// the backend had for `path`; faces opened already keep theirs.
    pub fn add_font(&self, path: &str, font: Font) {
        if let Ok(mut added) = self.added.try_borrow_mut() {
            added.retain(|(p, _)| p != path);
            added.push((String::from(path), Rc::new(font)));
        }
        // A copy opened from the file earlier is not kept for nothing.
        if let Ok(mut fonts) = self.fonts.try_borrow_mut() {
            fonts.retain(|(p, _)| p != path);
        }
    }
}

impl FontBackend for TtfBackend {
    // TB: tb_font_renderer_stb.cpp STBFontRenderer::Create
    fn open(&self, path: &str, data: &[u8], size: u16, _cx: &mut LoadCtx) -> Option<Box<dyn GlyphSource>> {
        let mut fonts = self.fonts.try_borrow_mut().ok()?;
        // The same file again (another size): share the parsed font.
        let known = fonts.iter().position(|(p, f)| p == path && f.data() == data);
        let font = match known {
            Some(i) => fonts[i].1.clone(),
            None => {
                let font = Rc::new(Font::parse(data.to_vec())?);
                fonts.retain(|(p, _)| p != path);
                fonts.push((String::from(path), font.clone()));
                font
            }
        };
        Some(Box::new(TtfFace::new(font, size)))
    }

    fn open_known(&self, path: &str, size: u16) -> Option<Box<dyn GlyphSource>> {
        let added = self.added.try_borrow().ok()?;
        let font = added.iter().find(|(p, _)| p == path)?.1.clone();
        Some(Box::new(TtfFace::new(font, size)))
    }
}

/// A font at one pixel size. A glyph with a color image (see
/// [`Font::color_glyph`]) is drawn from it, scaled to the size, instead of from its
/// outline; layers meant for the text color are black. TB: STBFontRenderer
pub struct TtfFace {
    font: Rc<Font>,
    /// The em size in pixels.
    size: u16,
    /// Pixels per font unit.
    scale: f32,
    metrics: FontMetrics,
    /// Glyph index and metrics of the characters asked for so far.
    glyphs: BTreeMap<char, (u16, GlyphMetrics)>,
    /// The color images (premultiplied RGBA8, at the size in the metrics) of the
    /// characters asked for so far that have one.
    color: BTreeMap<char, Vec<u8>>,
    raster: Raster,
}

impl TtfFace {
    /// `size` is the em size in pixels.
    pub fn new(font: Rc<Font>, size: u16) -> TtfFace {
        let scale = f32::from(size) / f32::from(font.units_per_em());
        let (asc, desc, gap) = (f32::from(font.ascent()), f32::from(font.descent()), f32::from(font.line_gap()));
        let ascent = round_i32(asc * scale);
        let descent = round_i32(-desc * scale);
        // TB: STBFontRenderer::GetMetrics
        let height = round_i32((asc - desc + gap) * scale).max(ascent.saturating_add(descent));
        TtfFace {
            font,
            size,
            scale,
            metrics: FontMetrics { ascent, descent, height },
            glyphs: BTreeMap::new(),
            color: BTreeMap::new(),
            raster: Raster::default(),
        }
    }

    pub fn font(&self) -> &Font {
        &self.font
    }

    /// True if the font has a glyph of its own for `c` (otherwise its "missing
    /// glyph" is drawn).
    pub fn has_glyph(&self, c: char) -> bool {
        self.font.glyph_index(c).is_some()
    }

    /// The glyph and metrics for `c`. A character the font lacks gets glyph 0, the
    /// font's "missing glyph" (usually a box), as in TB.
    fn lookup(&mut self, c: char) -> (u16, GlyphMetrics) {
        if let Some(g) = self.glyphs.get(&c) {
            return *g;
        }
        let glyph = self.font.glyph_index(c).unwrap_or(0);
        let mut m = GlyphMetrics {
            advance: round_i32(f32::from(self.font.advance_width(glyph)) * self.scale),
            ..Default::default()
        };
        if self.font.has_color_glyphs() {
            if let Some((rgba, x, y, w, h)) = self.color_image(glyph) {
                (m.x, m.y, m.w, m.h) = (x, y, w, h);
                self.color.insert(c, rgba);
                self.glyphs.insert(c, (glyph, m));
                return (glyph, m);
            }
        }
        // The box of the outline itself. The one in the glyph's header is wrong in
        // some fonts (composites with turned parts), which cut such glyphs.
        let mut bounds = BoundsSink::default();
        self.font.outline(glyph, &mut bounds);
        if let Some((x_min, y_min, x_max, y_max)) = bounds.get() {
            // The pixel box around the scaled outline; y flips (font units go up).
            // TB: stbtt_GetCodepointBitmapBox
            let s = self.scale;
            let x0 = floor(x_min * s) as i32;
            let y0 = floor(-y_max * s) as i32;
            let x1 = ceil(x_max * s) as i32;
            let y1 = ceil(-y_min * s) as i32;
            let (w, h) = (x1.saturating_sub(x0), y1.saturating_sub(y0));
            if w > 0 && h > 0 && w <= MAX_GLYPH_SIDE && h <= MAX_GLYPH_SIDE {
                m.x = x0;
                m.y = y0;
                m.w = x1 - x0;
                m.h = y1 - y0;
            }
        }
        self.glyphs.insert(c, (glyph, m));
        (glyph, m)
    }
}

impl TtfFace {
    /// The glyph's color image scaled to this size: the pixels, and the box (x and y
    /// from the pen and the baseline, width and height). The image's edges are
    /// scaled and rounded, and the pixels resampled to fit.
    fn color_image(&self, glyph: u16) -> Option<(Vec<u8>, i32, i32, i32, i32)> {
        let g = self.font.color_glyph(glyph, self.size)?;
        let s = f32::from(self.size) / f32::from(g.ppem);
        let (left, top) = (g.left as f32, g.top as f32);
        let x0 = round_i32(left * s);
        let x1 = round_i32((left + g.width as f32) * s);
        let y0 = round_i32(-top * s);
        let y1 = round_i32((g.height as f32 - top) * s);
        let (w, h) = (x1.saturating_sub(x0).max(1), y1.saturating_sub(y0).max(1));
        if w > MAX_GLYPH_SIDE || h > MAX_GLYPH_SIDE {
            return None;
        }
        let rgba = if (w as u32, h as u32) == (g.width, g.height) {
            g.rgba
        } else {
            color::resize_rgba(&g.rgba, g.width as usize, g.height as usize, w as usize, h as usize)
        };
        Some((rgba, x0, y0, w, h))
    }
}

impl GlyphSource for TtfFace {
    fn metrics(&self) -> FontMetrics {
        self.metrics
    }

    // TB: STBFontRenderer::GetGlyphMetrics
    fn glyph_metrics(&mut self, c: char) -> Option<GlyphMetrics> {
        Some(self.lookup(c).1)
    }

    /// Characters the font lacks draw its missing glyph, which does not count; nor
    /// does a glyph of a font without outlines that has no color image to draw (a
    /// bitmap font built without the `png` feature).
    fn has_glyph(&mut self, c: char) -> bool {
        TtfFace::has_glyph(self, c) && (self.font.has_outlines() || self.lookup(c).1.w > 0)
    }

    // TB: STBFontRenderer::RenderGlyph
    fn rasterize(&mut self, c: char, out: &mut GlyphImage) -> bool {
        let (glyph, m) = self.lookup(c);
        if m.w <= 0 || m.h <= 0 {
            return false;
        }
        if let Some(rgba) = self.color.get(&c) {
            out.size = Size::new(m.w, m.h);
            out.format = GlyphFormat::Rgba;
            out.color = true;
            out.data.clear();
            out.data.extend_from_slice(rgba);
            return true;
        }
        self.raster.reset(m.w as usize, m.h as usize);
        let mut sink = PixelSink::new(&mut self.raster, self.scale, m.x as f32, m.y as f32);
        self.font.outline(glyph, &mut sink);
        out.size = Size::new(m.w, m.h);
        out.format = GlyphFormat::Alpha;
        out.color = false;
        self.raster.coverage(&mut out.data);
        true
    }
}
