//! Review (2026-12-01) of the built-in widgets: regression tests (each failed before its fix).

use turbo_ferret::widgets::*;
use turbo_ferret::*;

fn ui() -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(800, 600));
    ui.set_time(1000);
    ui
}

fn panics(f: impl FnOnce() + std::panic::UnwindSafe) -> Option<String> {
    std::panic::catch_unwind(f).err().map(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    })
}

#[test]
fn r01_slider_nan_max_panics() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let s = ui.add(root, Slider::default());
        ui.set_rect(s, Rect::new(0, 0, 200, 20));
        ui.with_widget::<Slider, _>(s, |w, cx| w.set_limits(cx, 0.0, f64::NAN));
    });
    assert_eq!(p, None, "Slider::set_limits(0, NaN) panicked");
}

#[test]
fn r02_scroll_bar_nan_min_panics() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let s = ui.add(root, ScrollBar::default());
        ui.set_rect(s, Rect::new(0, 0, 200, 20));
        ui.with_widget::<ScrollBar, _>(s, |w, cx| w.set_limits(cx, f64::NAN, 10.0, 5.0));
    });
    assert_eq!(p, None, "ScrollBar::set_limits(NaN, 10, 5) panicked");
}

#[test]
fn r03a_scroll_container_wheel_with_a_huge_delta() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let sc = ui.add(root, ScrollContainer::default());
        ui.set_rect(sc, Rect::new(0, 0, 200, 200));
        ui.update();
        ui.wheel(Point::new(50, 50), Point::new(0, i32::MAX / 2), Modifiers::NONE);
    });
    assert_eq!(p, None, "ScrollContainer wheel");
}

#[test]
fn r03b_scroll_bar_wheel_with_a_huge_delta() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let sb = ui.add(root, ScrollBar::default());
        ui.set_rect(sb, Rect::new(0, 0, 200, 20));
        ui.update();
        ui.wheel(Point::new(50, 10), Point::new(0, i32::MAX / 2), Modifiers::NONE);
    });
    assert_eq!(p, None, "ScrollBar wheel");
}

#[test]
fn r04_resizer_drag_far_away() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let w = ui.add(root, Window::new("W"));
        // Partly off the left edge (the mover allows that).
        ui.set_rect(w, Rect::new(-20, 10, 200, 150));
        ui.update();
        let resizer = ui.children(w).iter().copied().find(|&c| ui.node(c).unwrap().type_name() == "Resizer").unwrap();
        ui.set_rect(resizer, Rect::new(190, 140, 10, 10));
        let p = ui.to_root(resizer, Point::new(9, 9));
        ui.pointer_down(p, 1, Modifiers::NONE);
        assert_eq!(ui.captured(), Some(resizer));
        ui.pointer_move(Point::new(i32::MAX - 5, 300), Modifiers::NONE);
    });
    assert_eq!(p, None, "Resizer drag");
}

#[test]
fn r05_dropdown_set_same_source_resets_selection() {
    let mut ui = ui();
    let root = ui.root();
    let dd = ui.add(root, SelectDropdown::default());
    let src = StringItemSource::shared();
    for s in ["a", "b", "c"] {
        src.borrow_mut().add(StringItem::new(s));
    }
    let sref: SourceRef = src.clone();
    ui.with_widget::<SelectDropdown, _>(dd, |w, cx| w.set_source(cx, Some(sref.clone())));
    ui.set_value(dd, 2);
    assert_eq!(ui.value(dd).as_int(), 2);
    // Setting the source it already has (TB: TBSelectItemViewer::SetSource returns at once).
    ui.with_widget::<SelectDropdown, _>(dd, |w, cx| w.set_source(cx, Some(sref.clone())));
    assert_eq!(ui.value(dd).as_int(), 2, "selection reset by set_source with the same source");
}

fn skinned() -> Ui {
    let res = format!("{}/../../resources", env!("CARGO_MANIFEST_DIR"));
    let mut ui = Ui::new(Config::default(), Services::with_loader(FsLoader::new(res)));
    ui.services_mut().log = None;
    ui.load_skin("default_skin/skin.tb.txt", None).unwrap();
    ui.add_font("DejaVuShadow", "default_font/dejavu_white_with_shadow.tb.txt");
    assert!(ui.set_default_font(FontDesc::new(tbid!("DejaVuShadow"), 14)));
    ui.set_viewport(Size::new(640, 480));
    ui.set_time(1000);
    ui
}

fn settle(ui: &mut Ui) {
    for _ in 0..60 {
        ui.set_time(ui.now() + 16);
        ui.update();
    }
}

/// An empty dropdown measured before its first update keeps its empty text field
/// (SelectDropdown does not forward `measure_content` to its Button).
#[test]
fn r06_empty_dropdown_size_before_first_update() {
    let mut ui = skinned();
    let root = ui.root();
    let w = ui.add(root, Window::new("T"));
    ui.inflate(w, "TBSelectDropdown: id: dd\n").unwrap();
    let dd = ui.find(w, tbid!("dd")).unwrap();
    let before = ui.preferred_size_free(dd).pref;
    let win_before = ui.fit_content_rect(w, ResizeFit::Preferred).size();
    settle(&mut ui);
    let after = ui.preferred_size_free(dd).pref;
    let win_after = ui.fit_content_rect(w, ResizeFit::Preferred).size();
    assert_eq!((before, win_before), (after, win_after), "dropdown / window size before vs after the first update");
}

/// A NaN value sticks and every later step reports a change.
#[test]
fn r07_slider_nan_value_sticks() {
    let mut ui = ui();
    let root = ui.root();
    let s = ui.add(root, Slider::default());
    ui.set_rect(s, Rect::new(0, 0, 200, 20));
    ui.set_value(s, Value::Float(f32::NAN));
    ui.set_focus(s);
    ui.key(None, SpecialKey::Right, Modifiers::NONE, true);
    let v = ui.value(s).as_float();
    assert!(!v.is_nan(), "slider value is {v} after set_value(NaN) and Right");
}

/// Layout overflow scroll: wheel delta times pixels_per_line in i32.
#[test]
fn r08_layout_wheel_with_a_huge_delta() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        ui.set_font(root, Some(FontDesc::new(TbId::NONE, 27)));
        let ids =
            ui.inflate(root, "TBLayout: id: l\n\tTBTextField: text: \"a very long text that overflows\"\n").unwrap();
        ui.set_rect(ids[0], Rect::new(0, 0, 50, 40));
        ui.update();
        assert!(ui.get::<Layout>(ids[0]).unwrap().overflow() > 0);
        ui.wheel(Point::new(20, 20), Point::new(0, i32::MAX / 2), Modifiers::NONE);
    });
    assert_eq!(p, None, "Layout wheel");
}

#[test]
fn r09_edit_field_wheel_with_a_huge_delta() {
    let p = panics(|| {
        let mut ui = ui();
        let root = ui.root();
        let ids = ui.inflate(root, "TBEditField: multiline: 1, text: \"a\\nb\\nc\"\n").unwrap();
        ui.set_rect(ids[0], Rect::new(0, 0, 100, 20));
        ui.update();
        ui.wheel(Point::new(10, 10), Point::new(0, i32::MAX / 2), Modifiers::NONE);
    });
    assert_eq!(p, None, "EditField wheel");
}
