//! Review (2026-12): the debug overlays near the end of the time range.
#![cfg(feature = "debug")]

use turbo_ferret::*;

struct NullR {
    next: u32,
}
impl Renderer for NullR {
    fn create_bitmap(&mut self, _size: Size, _rgba: &[u8]) -> Option<BitmapId> {
        self.next += 1;
        Some(BitmapId(self.next))
    }
    fn update_bitmap(&mut self, _bitmap: BitmapId, _rgba: &[u8]) {}
    fn destroy_bitmap(&mut self, _bitmap: BitmapId) {}
    fn draw(&mut self, _bitmap: Option<BitmapId>, _clip: Rect, _quads: &[Quad]) {}
}

/// `prune` and the highlight check compute `t + 300` without saturating.
#[test]
fn layout_highlights_near_the_end_of_time() {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(200, 200));
    ui.set_time(u64::MAX - 10);
    let mut s = ui.debug_settings();
    s.layout_size_calculation = true;
    ui.set_debug_settings(s);
    let root = ui.root();
    let a = ui.add(root, turbo_ferret::widgets::Button::default());
    ui.set_text(a, "x");
    ui.update();
    let _ = ui.preferred_size_free(a);
    let mut r = NullR { next: 0 };
    ui.paint(&mut r);
}
