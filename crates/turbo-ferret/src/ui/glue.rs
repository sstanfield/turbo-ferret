//! Skin integration (M3) and hooks into animation (M4).

use alloc::vec::Vec;

use crate::arena::WidgetId;
use crate::id::TbId;
use crate::layout::size::PreferredSize;
use crate::skin::{Skin, SkinElement, SkinError};

use super::Ui;
use super::ctx::call_hook;
use super::view::View;

impl Ui {
    pub fn view(&self) -> View<'_> {
        View { tree: &self.tree, input: &self.input, skin: &self.skin }
    }

    pub fn skin_data(&self) -> &Skin {
        &self.skin
    }

    pub fn skin_data_mut(&mut self) -> &mut Skin {
        &mut self.skin
    }

    /// Load a skin (and optionally an override skin on top) with its bitmaps. Bitmaps
    /// are uploaded to the renderer on the next paint. TB: TBSkin::Load
    pub fn load_skin(&mut self, path: &str, override_path: Option<&str>) -> Result<(), SkinError> {
        let dpi = self.config.dpi;
        let Ui { skin, services, refs, .. } = self;
        let r = skin.load_with_refs(&mut *services.loader, &mut *services.images, path, override_path, dpi, Some(refs));
        self.dim = self.skin.dim.clone();
        self.skin_dirty = true;
        self.repaint = true;
        let root = self.root();
        self.invalidate_layout_all(root);
        r
    }

    fn invalidate_layout_all(&mut self, id: WidgetId) {
        let mut all = Vec::new();
        self.tree.collect_subtree(id, &mut all);
        for w in all {
            if let Some(n) = self.tree.live_mut(w) {
                n.measure_cache = None;
                n.flags.insert(super::NodeFlags::NEEDS_ARRANGE);
            }
        }
    }

    /// The node's skin element after strong overrides. TB: GetSkinBgElement
    pub fn skin_element(&self, id: WidgetId) -> Option<&SkinElement> {
        self.view().element(id)
    }

    /// Apply the skin element's padding and size settings to a measured content size.
    /// TB: TBWidget::OnCalculatePreferredSize
    pub(crate) fn apply_skin_sizes(&self, id: WidgetId, ps: &mut PreferredSize) {
        let Some(e) = self.skin_element(id) else { return };
        let ph = e.padding.horizontal();
        let pv = e.padding.vertical();
        if let Some(v) = e.sizes.pref_width {
            ps.pref.w = v;
        } else if let (0, Some(iw)) = (ps.pref.w, e.intrinsic_width()) {
            ps.pref.w = iw;
        } else {
            ps.min.w = ps.min.w.saturating_add(ph);
            ps.pref.w = ps.pref.w.saturating_add(ph);
        }
        if let Some(v) = e.sizes.pref_height {
            ps.pref.h = v;
        } else if let (0, Some(ih)) = (ps.pref.h, e.intrinsic_height()) {
            ps.pref.h = ih;
        } else {
            ps.min.h = ps.min.h.saturating_add(pv);
            ps.pref.h = ps.pref.h.saturating_add(pv);
        }
        ps.min.w = e.sizes.min_width.unwrap_or_else(|| ps.min.w.max(e.intrinsic_min_width()));
        ps.min.h = e.sizes.min_height.unwrap_or_else(|| ps.min.h.max(e.intrinsic_min_height()));
        ps.max.w = e.sizes.max_width.unwrap_or(ps.max.w.saturating_add(ph));
        ps.max.h = e.sizes.max_height.unwrap_or(ps.max.h.saturating_add(pv));
        ps.pref = ps.pref.max(ps.min);
    }

    /// Re-resolve strong overrides; widgets whose element changed get
    /// `on_skin_changed` and a layout invalidation. TB: InvokeSkinUpdatesInternal
    pub(crate) fn process_skin_updates(&mut self) {
        if !core::mem::take(&mut self.skin_dirty) {
            return;
        }
        let mut all = Vec::new();
        self.tree.collect_subtree(self.root(), &mut all);
        let changed: Vec<(WidgetId, TbId)> = {
            let v = self.view();
            all.iter()
                .filter_map(|&w| {
                    let n = self.tree.live(w)?;
                    let e = v.element(w)?;
                    (e.id != n.skin_expected).then_some((w, e.id))
                })
                .collect()
        };
        for (w, eid) in changed {
            if let Some(n) = self.tree.live_mut(w) {
                n.skin_expected = eid;
            }
            call_hook(self, w, |b, cx| b.on_skin_changed(cx));
            self.invalidate_layout(w);
        }
    }

    /// The skin element's `spacing`.
    pub fn skin_spacing(&self, id: WidgetId) -> Option<i32> {
        self.skin_element(id).and_then(|e| e.spacing)
    }

    /// The skin's default spacing. TB: TBSkin::GetDefaultSpacing
    pub fn default_spacing(&self) -> i32 {
        self.skin.defaults.spacing
    }

    /// Load the skin's bitmaps again from their files (after they changed on disk,
    /// for example). TB: TBSkin::ReloadBitmaps
    pub fn reload_skin_bitmaps(&mut self) -> Result<(), SkinError> {
        let Ui { skin, services, .. } = self;
        let r = skin.reload_bitmaps(&mut *services.loader, &mut *services.images);
        self.repaint = true;
        r
    }

    /// Destroy every bitmap the UI made with `r` (skin, glyph and image pages); the
    /// next paint creates them again. For a renderer that is still alive (switching
    /// renderers, shutting down, freeing memory); after a real context loss, whose
    /// bitmaps are gone already, use [`renderer_lost`](Self::renderer_lost).
    /// TB: TBRendererListener::OnContextLost (TBSkin and the glyph cache delete their
    /// bitmaps)
    pub fn destroy_bitmaps(&mut self, r: &mut dyn crate::render::Renderer) {
        self.skin.atlas.destroy_bitmaps(r);
        self.fonts.destroy_bitmaps(r);
        self.images.destroy_bitmaps(r);
        self.repaint = true;
    }

    /// The renderer lost its context: forget every bitmap without destroying it (they
    /// are gone with the context); the next paint recreates them. On a renderer that
    /// is still alive this leaks them: use [`destroy_bitmaps`](Self::destroy_bitmaps).
    /// TB: TBRendererListener::OnContextLost/Restored
    pub fn renderer_lost(&mut self) {
        self.skin.atlas.renderer_lost();
        self.fonts.renderer_lost();
        self.images.renderer_lost();
        self.repaint = true;
    }
}
