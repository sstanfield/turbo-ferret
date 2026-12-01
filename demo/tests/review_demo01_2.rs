//! Review: demo behaviour compared with TB's Demo01.cpp.

use turbo_ferret::geom::Size;
use turbo_ferret::*;
use turbo_ferret_demo::{Demo, default_resource_root, open_resource_window};

fn demo() -> Demo {
    let mut d = Demo::new(&default_resource_root(), Size::new(1280, 800), 96);
    d.frame(0);
    d
}

/// TB: AnimationsWindow reads "duration", "curve" and "fade" and uses them.
/// With fade unchecked and a 3000 ms duration, TB slides the window for 3 s and does not fade it.
#[test]
fn animations_window_uses_its_controls() {
    let mut d = demo();
    let w = open_resource_window(&mut d.ui, "demo01/ui_resources/test_animations.tb.txt").unwrap();
    d.frame(16);
    d.frame(3000); // let the window's own open animation finish
    assert!(!d.ui.is_animating(w) && d.ui.opacity(w) == 1.0);
    let fade = d.ui.find(w, tbid!("fade")).unwrap();
    d.ui.set_value(fade, 0);
    let duration = d.ui.find(w, tbid!("duration")).unwrap();
    d.ui.set_value(duration, 3000);
    d.frame(3016);
    let btn = d.ui.find(w, tbid!("Animate!")).unwrap();
    d.ui.invoke_event(Event::new(EventKind::Click, btn));
    d.frame(3032);
    let faded = d.ui.opacity(w) < 1.0;
    d.frame(3032 + 1000);
    let still_moving_after_1s = d.ui.is_animating(w);
    println!(
        "fade unchecked -> faded anyway: {faded}; duration 3000 -> still animating after 1 s: {still_moving_after_1s}"
    );
    assert!(!faded, "window faded although 'fade' is unchecked");
    assert!(still_moving_after_1s, "duration control ignored (fixed 500 ms)");
}

/// TB: ScrollContainerWindow::OnMessageReceived looks the target up in its own window.
#[test]
fn delayed_buttons_go_to_the_window_that_asked() {
    let mut d = demo();
    let sources = d.sources.clone();
    let w1 = turbo_ferret_demo::open_scroll_container_window(&mut d.ui, &sources).unwrap();
    let w2 = turbo_ferret_demo::open_scroll_container_window(&mut d.ui, &sources).unwrap();
    d.frame(16);
    let layout2 = d.ui.find(w2, tbid!("horizontal_layout")).unwrap();
    let btn = *d
        .ui
        .children(layout2)
        .iter()
        .find(|&&c| d.ui.node(c).is_some_and(|n| n.id() == tbid!("new buttons delayed")))
        .unwrap();
    let before2 = d.ui.children(layout2).len();
    let layout1 = d.ui.find(w1, tbid!("horizontal_layout")).unwrap();
    let before1 = d.ui.children(layout1).len();
    d.ui.invoke_event(Event::new(EventKind::Click, btn));
    let mut t = 16;
    while t < 6000 {
        t += 50;
        d.frame(t);
    }
    let (a1, a2) = (d.ui.children(layout1).len() - before1, d.ui.children(layout2).len() - before2);
    println!("buttons added: window 1 (did not ask) {a1}, window 2 (asked) {a2}");
    assert_eq!((a1, a2), (0, 10));
}

/// TB: DemoApplication::Init holds a TBAnimationBlocker while it opens the first windows.
#[test]
fn startup_windows_do_not_animate() {
    let mut d = Demo::new(&default_resource_root(), Size::new(1280, 800), 96);
    d.frame(16);
    let main = d.main.unwrap();
    println!("main window animating at startup: {}", d.ui.is_animating(main));
    assert!(!d.ui.is_animating(main));
}

/// TB: DemoWindow::OnEvent turns Esc into a click on the window's close button.
#[test]
fn esc_closes_a_demo_window() {
    let mut d = demo();
    let w = open_resource_window(&mut d.ui, "demo01/ui_resources/test_textwindow.tb.txt").unwrap();
    d.ui.activate_window(w);
    d.frame(16);
    let edit = d.ui.find(w, tbid!("editfield")).unwrap();
    d.ui.set_focus(edit);
    d.ui.key(None, SpecialKey::Esc, Modifiers::NONE, true);
    d.ui.key(None, SpecialKey::Esc, Modifiers::NONE, false);
    d.frame(1000);
    d.frame(2000);
    let open = d.ui.exists(w) && !d.ui.node(w).is_some_and(|n| n.is_dying());
    println!("text window still open after Esc: {open}");
    assert!(!open, "Esc does not close the window");
}
