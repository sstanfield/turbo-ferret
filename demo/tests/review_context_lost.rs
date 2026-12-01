//! Review (2026-12-01): the demo's "test context lost" button forgot every bitmap
//! without destroying it, so each press leaked every renderer bitmap (GL textures
//! with the miniquad renderer). TB's InvokeContextLost deletes them. It now has the
//! host destroy them (`Demo::before_paint`, `Ui::destroy_bitmaps`).

use turbo_ferret::geom::{Color, Size};
use turbo_ferret::*;
use turbo_ferret_demo::{Demo, default_resource_root};
use turbo_ferret_soft::SoftRenderer;

#[test]
fn context_lost_button_does_not_leak_bitmaps() {
    let size = Size::new(1280, 800);
    let mut demo = Demo::new(&default_resource_root(), size, 96);
    let main = demo.main.unwrap();
    let mut r = SoftRenderer::new(size);
    demo.frame(0);
    r.clear(Color::BLACK);
    demo.ui.paint(&mut r);
    let before = r.bitmap_count();
    let btn = demo.ui.find(main, tbid!("test context lost")).expect("button");
    for i in 0..3 {
        demo.ui.invoke_event(Event::new(EventKind::Click, btn));
        demo.frame(100 * (i + 1));
        demo.before_paint(&mut r);
        r.clear(Color::BLACK);
        demo.ui.paint(&mut r);
        println!("after press {}: {} live bitmaps (started with {before})", i + 1, r.bitmap_count());
    }
    assert_eq!(r.bitmap_count(), before, "bitmaps leaked");
}
