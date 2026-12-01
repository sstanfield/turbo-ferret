//! Painting skin elements through the `Painter`. TB: TBSkin::PaintSkin,
//! PaintSkinOverlay, PaintElement*, GetFlippedRect

use crate::arena::WidgetId;
use crate::geom::{Color, Rect};
use crate::id::TbId;
use crate::render::painter::Painter;
use crate::render::{BitmapId, FragmentId};
use crate::ui::View;
use crate::widget::SkinState;

use super::element::{MatchRule, SkinElement, SkinKind, find_state_element};
use super::{Chain, Skin};

/// Most skin elements one widget's skin paints (with its overrides and children).
/// Real skins use a handful.
const MAX_ELEMENTS_PER_PAINT: u32 = 256;

impl Skin {
    /// Paint element `id` (with overrides and children) at `dst`. Returns the element
    /// that was used (an override, or `id` itself). TB: TBSkin::PaintSkin
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_skin(
        &self,
        p: &mut Painter,
        dst: Rect,
        id: TbId,
        state: SkinState,
        v: &View<'_>,
        w: WidgetId,
    ) -> Option<TbId> {
        let mut budget = MAX_ELEMENTS_PER_PAINT;
        self.paint_skin_in(p, dst, id, state, v, w, None, &mut budget)
    }

    #[allow(clippy::too_many_arguments)]
    fn paint_skin_in(
        &self,
        p: &mut Painter,
        dst: Rect,
        id: TbId,
        state: SkinState,
        v: &View<'_>,
        w: WidgetId,
        up: Option<&Chain<'_>>,
        budget: &mut u32,
    ) -> Option<TbId> {
        let e = self.element(id)?;
        // Children that list each other repeat along every path (as in TB, whose
        // `is_painting` flag was per element too): bound the elements of one call.
        *budget = budget.checked_sub(1)?;
        // Avoid eternal recursion when overrides refer to elements referring back.
        let here = Chain::push(up, id)?;
        let mut used = e.id;
        let mut overridden = false;
        if let Some(o) = find_state_element(&e.overrides, state, v, w, MatchRule::Default) {
            if let Some(u) = self.paint_skin_in(p, dst, o.element, state, v, w, Some(&here), budget) {
                used = u;
                overridden = true;
            }
        }
        if !overridden {
            self.paint_element(p, dst, e);
        }
        for c in &e.children {
            if c.is_match(state, v, w, MatchRule::Default) {
                self.paint_skin_in(p, dst, c.element, c.state & state, v, w, Some(&here), budget);
            }
        }
        Some(used)
    }

    /// TB: TBSkin::PaintSkinOverlay
    pub(crate) fn paint_overlay(
        &self,
        p: &mut Painter,
        dst: Rect,
        e: &SkinElement,
        state: SkinState,
        v: &View<'_>,
        w: WidgetId,
    ) {
        for o in &e.overlays {
            if o.is_match(state, v, w, MatchRule::Default) {
                self.paint_skin(p, dst, o.element, o.state & state, v, w);
            }
        }
    }

    /// Paint fade-out bitmaps over the edges of `dst` that have scrolled-away content
    /// beyond them (`left`, `top`, `right`, `bottom` are the hidden distances).
    /// TB: tb_skin_util.cpp DrawEdgeFadeout
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn paint_edge_fadeout(
        &self,
        p: &mut Painter,
        dst: Rect,
        skin_x: TbId,
        skin_y: TbId,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    ) {
        let parts = |id: TbId| {
            let frag = self.element(id)?.bitmap?;
            Some((frag, self.bitmap(frag)?))
        };
        if let Some((frag, bmp)) = parts(skin_x) {
            let (bw, bh) = (frag.rect.w, frag.rect.h);
            let whole = Rect::new(0, 0, bw, bh);
            if left > 0 {
                p.draw_bitmap(Rect::new(dst.x, dst.y, bw, dst.h), src(frag, whole, false, false), bmp, Color::WHITE);
            }
            if right > 0 {
                let d = Rect::new(dst.right() - bw, dst.y, bw, dst.h);
                p.draw_bitmap(d, src(frag, whole, true, false), bmp, Color::WHITE);
            }
        }
        if let Some((frag, bmp)) = parts(skin_y) {
            let (bw, bh) = (frag.rect.w, frag.rect.h);
            let whole = Rect::new(0, 0, bw, bh);
            if top > 0 {
                p.draw_bitmap(Rect::new(dst.x, dst.y, dst.w, bh), src(frag, whole, false, false), bmp, Color::WHITE);
            }
            if bottom > 0 {
                let d = Rect::new(dst.x, dst.bottom() - bh, dst.w, bh);
                p.draw_bitmap(d, src(frag, whole, false, true), bmp, Color::WHITE);
            }
        }
    }

    fn bitmap(&self, f: FragmentId) -> Option<BitmapId> {
        self.atlas.bitmap(f.page)
    }

    /// TB: TBSkin::PaintElement
    pub(crate) fn paint_element(&self, p: &mut Painter, dst: Rect, e: &SkinElement) {
        if let Some(bg) = e.bg_color {
            if bg.a != 0 {
                p.fill_rect(dst, bg);
            }
        }
        let Some(frag) = e.bitmap else { return };
        let Some(bmp) = self.bitmap(frag) else { return };
        match e.kind {
            SkinKind::Image => paint_image(p, dst, e, frag, bmp),
            SkinKind::Tile => paint_tile(p, dst, e, frag, bmp),
            _ if e.kind == SkinKind::StretchImage || e.cut == 0 => paint_stretch_image(p, dst, e, frag, bmp),
            SkinKind::StretchBorder => paint_stretch_box(p, dst, e, frag, bmp, false),
            _ => paint_stretch_box(p, dst, e, frag, bmp, true),
        }
    }
}

/// Fragment-local source rect to atlas texels, with the element's flips.
/// TB: GetFlippedRect
fn src(frag: FragmentId, local: Rect, flip_x: bool, flip_y: bool) -> Rect {
    let mut r = local.offset(frag.rect.x, frag.rect.y);
    if flip_x {
        r.x += r.w;
        r.w = -r.w;
    }
    if flip_y {
        r.y += r.h;
        r.h = -r.h;
    }
    r
}

/// TB: PaintElementImage
fn paint_image(p: &mut Painter, dst: Rect, e: &SkinElement, frag: FragmentId, bmp: BitmapId) {
    let (bw, bh) = (frag.rect.w, frag.rect.h);
    let r = dst.expand_xy(e.expand, e.expand);
    // In 64 bits: the free space times the percentage may not fit in 32.
    let at = |start: i32, ofs: i32, free: i32, percent: i32| -> i32 {
        let v = i64::from(start) + i64::from(ofs) + i64::from(free) * i64::from(percent) / 100;
        v.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
    };
    let d = Rect::new(
        at(r.x, e.img_ofs.x, r.w.saturating_sub(bw), e.img_position.x),
        at(r.y, e.img_ofs.y, r.h.saturating_sub(bh), e.img_position.y),
        bw,
        bh,
    );
    p.draw_bitmap(d, src(frag, Rect::new(0, 0, bw, bh), e.flip_x, e.flip_y), bmp, Color::WHITE);
}

/// TB: PaintElementTile (DrawBitmapTile: repeat the bitmap from the top left).
fn paint_tile(p: &mut Painter, dst: Rect, e: &SkinElement, frag: FragmentId, bmp: BitmapId) {
    let r = dst.expand_xy(e.expand, e.expand);
    let (bw, bh) = (frag.rect.w, frag.rect.h);
    if bw <= 0 || bh <= 0 || r.is_empty() {
        return;
    }
    // Only the tiles that can be seen: those that meet the clip (in local
    // coordinates), starting on the grid that begins at the rect's top left. TB drew
    // one repeating quad; a quad per tile over a large widget would never finish.
    let t = p.translation();
    let clip = p.clip().offset(-t.x, -t.y).clip(&r);
    if clip.is_empty() {
        return;
    }
    let first = |start: i32, from: i32, step: i32| -> i32 {
        let (start, from, step) = (i64::from(start), i64::from(from), i64::from(step));
        (start + (from - start) / step * step) as i32 // between start and from
    };
    let mut y = first(r.y, clip.y, bh);
    while y < clip.bottom() {
        let h = bh.min(r.bottom() - y);
        let mut x = first(r.x, clip.x, bw);
        while x < clip.right() {
            let w = bw.min(r.right() - x);
            p.draw_bitmap(Rect::new(x, y, w, h), src(frag, Rect::new(0, 0, w, h), false, false), bmp, Color::WHITE);
            let Some(next) = x.checked_add(bw) else { break };
            x = next;
        }
        let Some(next) = y.checked_add(bh) else { break };
        y = next;
    }
}

/// TB: PaintElementStretchImage
fn paint_stretch_image(p: &mut Painter, dst: Rect, e: &SkinElement, frag: FragmentId, bmp: BitmapId) {
    if dst.is_empty() {
        return;
    }
    let r = dst.expand_xy(e.expand, e.expand);
    let s = src(frag, Rect::new(0, 0, frag.rect.w, frag.rect.h), e.flip_x, e.flip_y);
    p.draw_bitmap(r, s, bmp, Color::WHITE);
}

/// Nine-slice. TB: PaintElementStretchBox. TB flipped the destination rect; quads
/// cannot have negative size here, so each piece is mirrored inside the rect instead.
fn paint_stretch_box(p: &mut Painter, dst: Rect, e: &SkinElement, frag: FragmentId, bmp: BitmapId, fill_center: bool) {
    if dst.is_empty() {
        return;
    }
    let r = dst.expand_xy(e.expand, e.expand);
    let cut = e.cut;
    let cw = cut.min(r.w / 2);
    let ch = cut.min(r.h / 2);
    let (bw, bh) = (frag.rect.w, frag.rect.h);
    let lr_edges = r.h > ch * 2;
    let tb_edges = r.w > cw * 2;
    let mut piece = |d: Rect, s: Rect| {
        let mut d = d;
        if e.flip_x {
            d.x = r.x + r.right() - d.right();
        }
        if e.flip_y {
            d.y = r.y + r.bottom() - d.bottom();
        }
        if !d.is_empty() {
            p.draw_bitmap(d, src(frag, s, e.flip_x, e.flip_y), bmp, Color::WHITE);
        }
    };
    piece(Rect::new(r.x, r.y, cw, ch), Rect::new(0, 0, cut, cut));
    piece(Rect::new(r.right() - cw, r.y, cw, ch), Rect::new(bw - cut, 0, cut, cut));
    piece(Rect::new(r.x, r.bottom() - ch, cw, ch), Rect::new(0, bh - cut, cut, cut));
    piece(Rect::new(r.right() - cw, r.bottom() - ch, cw, ch), Rect::new(bw - cut, bh - cut, cut, cut));
    if lr_edges {
        piece(Rect::new(r.x, r.y + ch, cw, r.h - ch * 2), Rect::new(0, cut, cut, bh - cut * 2));
        piece(Rect::new(r.right() - cw, r.y + ch, cw, r.h - ch * 2), Rect::new(bw - cut, cut, cut, bh - cut * 2));
    }
    if tb_edges {
        piece(Rect::new(r.x + cw, r.y, r.w - cw * 2, ch), Rect::new(cut, 0, bw - cut * 2, cut));
        piece(Rect::new(r.x + cw, r.bottom() - ch, r.w - cw * 2, ch), Rect::new(cut, bh - cut, bw - cut * 2, cut));
    }
    if fill_center && lr_edges && tb_edges {
        piece(
            Rect::new(r.x + cw, r.y + ch, r.w - cw * 2, r.h - ch * 2),
            Rect::new(cut, cut, bw - cut * 2, bh - cut * 2),
        );
    }
}
