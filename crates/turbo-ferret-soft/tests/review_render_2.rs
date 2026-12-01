//! Review (2026-12-01) of the software renderer and bitmap lifetime.

use turbo_ferret::geom::{Color, Rect, Size};
use turbo_ferret::render::{Quad, Renderer};
use turbo_ferret::*;
use turbo_ferret_soft::SoftRenderer;

/// `Ui::renderer_lost` forgets every bitmap id without destroying it (right after a
/// real context loss). A host that wants to free them on a live renderer calls
/// `Ui::destroy_bitmaps`, which reaches the skin atlas too: nothing leaks.
#[test]
fn destroy_bitmaps_frees_every_page() {
    let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let size = Size::new(300, 200);
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(res)));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.set_viewport(size);
    let root = ui.root();
    let ids = ui
        .inflate(root, "TBLayout\n\tTBButton: text: Hello\n\tTBImageWidget: filename: \"demo01/images/image_9.png\"\n")
        .unwrap();
    ui.set_rect(ids[0], Rect::new(0, 0, 300, 200));
    ui.update();
    let mut r = SoftRenderer::new(size);
    ui.paint(&mut r);
    let live = r.bitmap_count();
    for _ in 0..3 {
        ui.destroy_bitmaps(&mut r);
        assert_eq!(r.bitmap_count(), 0);
        ui.paint(&mut r);
    }
    println!("bitmaps after one paint: {live}, after three destroy_bitmaps + paint: {}", r.bitmap_count());
    assert_eq!(r.bitmap_count(), live, "bitmaps of the old pages were never destroyed");
}

/// The counters are `u32` and use `+=`: a debug build panics on overflow. `draw`
/// adds the quad count before anything else, so a long-running host using the soft
/// renderer as its real renderer (embedded, the reason it is `no_std`) panics after
/// 2^32 quads: 20 hours at 1000 quads a frame and 60 frames a second.
#[test]
fn quad_counter_wraps() {
    let mut r = SoftRenderer::new(Size::new(4, 4));
    let quads = vec![Quad { dst: Rect::ZERO, src: Rect::ZERO, color: Color::WHITE }; 1 << 20];
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for _ in 0..4097 {
            // An empty clip: nothing is drawn, only counted.
            r.draw(None, Rect::ZERO, &quads);
        }
    }));
    println!("panicked: {}", result.is_err());
    assert!(result.is_ok(), "the statistics counter overflowed");
}

/// `texel` works in i64, but `2 * src_x * dst_w + (2 * i + 1) * src_w` overflows
/// it for quads near the i32 limits (a debug build panics).
#[test]
fn texel_mapping_handles_extreme_quads() {
    let mut r = SoftRenderer::new(Size::new(4, 4));
    let b = r.create_bitmap(Size::new(1, 1), &[255; 4]).unwrap();
    let q = Quad {
        dst: Rect::new(-(1 << 30), 0, i32::MAX, 1),
        src: Rect::new(i32::MAX, 0, i32::MAX, 1),
        color: Color::WHITE,
    };
    let result =
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| r.draw(Some(b), Rect::new(0, 0, 4, 4), &[q])));
    println!("panicked: {}", result.is_err());
    assert!(result.is_ok());
}
