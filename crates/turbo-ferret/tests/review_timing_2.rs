//! Review (2026-12): time and coordinate extremes in input, scrolling, animations.

use turbo_ferret::widgets::*;
use turbo_ferret::*;

fn ui_at(t: u64) -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(800, 600));
    ui.set_time(t);
    ui
}

fn container(ui: &mut Ui) -> (WidgetId, WidgetId) {
    let root = ui.root();
    let sc = ui.add(root, ScrollContainer::new(ScrollMode::Off));
    let c = ui.add(ui.content_root(sc), Plain);
    ui.set_layout_params(c, Some(LayoutParams::fixed(100, 5000)));
    ui.set_rect(sc, Rect::new(10, 10, 100, 100));
    ui.update();
    (sc, c)
}

fn drag(ui: &mut Ui, from: Point, step: Point, n: i32) -> Point {
    ui.pointer_down(from, 1, Modifiers::NONE);
    let mut p = from;
    for _ in 0..n {
        ui.set_time(ui.now().saturating_add(10));
        p += step;
        ui.pointer_move(p, Modifiers::NONE);
        ui.update();
    }
    p
}

/// A pan released near the end of the time range: `now >= t + 50` overflows.
#[test]
fn flick_near_the_end_of_time() {
    let mut ui = ui_at(u64::MAX - 1000);
    let (_sc, _c) = container(&mut ui);
    let p = drag(&mut ui, Point::new(50, 90), Point::new(0, -10), 5);
    ui.set_time(u64::MAX - 5);
    ui.pointer_move(p + Point::new(0, -10), Modifiers::NONE);
    ui.pointer_up(p + Point::new(0, -10), Modifiers::NONE);
    ui.update();
}

/// A scroll that is started again near the end of the time range: `now < t + 600`
/// overflows (the previous scroll's start time survives `stop_scroller`).
#[test]
fn second_scroll_near_the_end_of_time() {
    let mut ui = ui_at(u64::MAX - 10);
    let (sc, _c) = container(&mut ui);
    ui.scroll_by_smooth(sc, Point::new(0, 30));
    assert!(ui.is_scroller_started(sc));
    ui.stop_scroller(sc);
    ui.set_time(u64::MAX);
    ui.scroll_by_smooth(sc, Point::new(0, 30));
}

/// Quick vertical flicks up and down, as when browsing a list. The pan power of an
/// axis is multiplied by 1.3 on every pan that starts within 600 ms of the last
/// scroll, and reset only when that axis changes direction; the x axis never moves,
/// so its power grows without bound. At infinity, `0 / dt * inf` is NaN, the x
/// duration is NaN, and the scroll never ends: `next_wake_time` stays `Some(now)`.
#[test]
fn rapid_flicks_never_settle() {
    let mut ui = ui_at(1000);
    let root = ui.root();
    let sc = ui.add(root, ScrollContainer::new(ScrollMode::Off));
    let c = ui.add(ui.content_root(sc), Plain);
    ui.set_layout_params(c, Some(LayoutParams::fixed(100, 1_000_000)));
    ui.set_rect(sc, Rect::new(10, 10, 100, 100));
    ui.update();
    ui.scroll_to(sc, Point::new(0, 500_000));
    for i in 0..400 {
        let dir = if i % 2 == 0 { -10 } else { 10 };
        let start = Point::new(50, 60);
        ui.pointer_down(start, 1, Modifiers::NONE);
        let mut p = start;
        for _ in 0..3 {
            ui.set_time(ui.now() + 10);
            p += Point::new(0, dir);
            ui.pointer_move(p, Modifiers::NONE);
            ui.update();
        }
        let before = ui.scroll_info(sc).unwrap().pos;
        ui.pointer_up(p, Modifiers::NONE);
        ui.set_time(ui.now() + 16);
        ui.update();
        if i % 50 == 0 || i > 395 {
            println!(
                "flick {i}: scrolling {} moved {:?}",
                ui.is_scrolling(sc),
                ui.scroll_info(sc).unwrap().pos - before
            );
        }
        if i < 399 {
            ui.scroll_to(sc, Point::new(0, 500_000)); // keep away from the ends
        }
    }
    // Leave it alone for a minute.
    for _ in 0..3750 {
        if ui.next_wake_time().is_none() {
            break;
        }
        ui.set_time(ui.now() + 16);
        ui.update();
    }
    assert_eq!(ui.next_wake_time(), None, "still scrolling: {}", ui.is_scrolling(sc));
}

/// Panning, then a pointer far away: `d.y.abs()` of `i32::MIN` overflows.
#[test]
fn pan_then_extreme_pointer() {
    let mut ui = ui_at(1000);
    let (sc, _c) = container(&mut ui);
    ui.set_rect(sc, Rect::new(0, 0, 100, 100));
    ui.update();
    // Pressed 1 pixel into the content: the pan start compensation moves the
    // press position above it (1 - 4 = -3).
    let p = drag(&mut ui, Point::new(50, 1), Point::new(0, -10), 8);
    println!("scroll pos {:?} down_pos {:?}", ui.scroll_info(sc).map(|i| i.pos), ui.pointer_down_pos());
    ui.set_time(ui.now() + 10);
    ui.pointer_move(Point::new(p.x, i32::MAX), Modifiers::NONE);
}
