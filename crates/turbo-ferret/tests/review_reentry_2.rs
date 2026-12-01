//! Review (2026-12): re-entrant removal and notification counts.
#![allow(clippy::type_complexity)]

use std::cell::RefCell;
use std::rc::Rc;

use turbo_ferret::anim::AnimSpec;
use turbo_ferret::*;

type Log = Rc<RefCell<Vec<String>>>;

fn ui() -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(400, 300));
    ui.set_time(1000);
    ui
}

#[derive(Default)]
struct W {
    name: &'static str,
    log: Option<Log>,
    removed: Option<Box<dyn FnMut(&mut Ctx)>>,
    child_removed: Option<Box<dyn FnMut(&mut Ctx, WidgetId)>>,
}

impl W {
    fn new(name: &'static str, log: &Log) -> W {
        W { name, log: Some(log.clone()), ..Default::default() }
    }
    fn rec(&self, s: &str) {
        if let Some(l) = &self.log {
            l.borrow_mut().push(format!("{}:{s}", self.name));
        }
    }
}

impl Widget for W {
    fn type_name(&self) -> &'static str {
        "W"
    }
    fn on_removed(&mut self, cx: &mut Ctx) {
        self.rec("removed");
        if let Some(f) = &mut self.removed {
            f(cx)
        }
    }
    fn on_child_removed(&mut self, cx: &mut Ctx, c: WidgetId) {
        self.rec("child_removed");
        if let Some(f) = &mut self.child_removed {
            f(cx, c)
        }
    }
    fn on_free(&mut self, _ui: &mut Ui) {
        self.rec("free");
    }
}

fn count(l: &Log, s: &str) -> usize {
    l.borrow().iter().filter(|e| *e == s).count()
}

/// A container that removes itself when its last child goes (from its own
/// `on_child_removed`). The child hears `on_removed` twice.
#[test]
fn parent_removing_itself_from_on_child_removed() {
    let l: Log = Rc::new(RefCell::new(Vec::new()));
    let mut ui = ui();
    let root = ui.root();
    let p = ui.add(
        root,
        W {
            child_removed: Some(Box::new(|cx, _c| {
                let me = cx.this();
                cx.remove(me);
            })),
            ..W::new("p", &l)
        },
    );
    let c = ui.add(p, W::new("c", &l));
    ui.remove(c);
    println!("{:?}", l.borrow());
    assert!(!ui.exists(p) && !ui.exists(c));
    assert_eq!(count(&l, "c:removed"), 1, "{:?}", l.borrow());
    assert_eq!(count(&l, "c:free"), 1);
}

/// A widget that dies from its own `on_removed` (graceful close requested while
/// being removed): it hears `on_removed` twice and its parent `on_child_removed` twice.
#[test]
fn die_from_own_on_removed() {
    let l: Log = Rc::new(RefCell::new(Vec::new()));
    let mut ui = ui();
    let root = ui.root();
    let p = ui.add(root, W::new("p", &l));
    let c = ui.add(
        p,
        W {
            removed: Some(Box::new(|cx| {
                let me = cx.this();
                cx.die(me);
            })),
            ..W::new("c", &l)
        },
    );
    ui.remove(c);
    println!("{:?}", l.borrow());
    assert_eq!(count(&l, "c:removed"), 1, "{:?}", l.borrow());
    assert_eq!(count(&l, "p:child_removed"), 1, "{:?}", l.borrow());
}

/// A rect animation from far left to far right overflows `b - a` in `lerp`.
#[test]
fn rect_animation_across_the_range() {
    let mut ui = ui();
    let root = ui.root();
    let a = ui.add(root, turbo_ferret::widgets::Plain);
    ui.animate(AnimSpec::rect(a, Rect::new(-2_000_000_000, 0, 10, 10), Rect::new(2_000_000_000, 0, 10, 10)));
    ui.set_time(1100);
    ui.update();
}

/// `default_arrange` subtracts sizes without saturating.
#[test]
fn arrange_between_extreme_sizes() {
    let mut ui = ui();
    let root = ui.root();
    let a = ui.add(root, turbo_ferret::widgets::Plain);
    let _b = ui.add(a, turbo_ferret::widgets::Plain);
    ui.set_rect(a, Rect::new(0, 0, i32::MAX, 10));
    ui.set_rect(a, Rect::new(0, 0, -10, 10));
}

/// `animate` replaces a running animation "of the same property", but a delta rect
/// animation (`RectDeltaIn`/`RectDeltaOut`) and a `Rect` one have different
/// discriminants, so both run and fight over the rect.
#[test]
fn rect_animation_replaces_delta_animation() {
    use turbo_ferret::anim::{AnimProp, Curve, OnDone, Start};
    let mut ui = ui();
    let root = ui.root();
    let a = ui.add(root, turbo_ferret::widgets::Plain);
    ui.set_rect(a, Rect::new(0, 0, 10, 10));
    ui.animate(AnimSpec {
        target: a,
        prop: AnimProp::RectDeltaIn(Rect::new(300, 0, 0, 0)),
        curve: Curve::Linear,
        duration_ms: 1000,
        start: Start::Immediately,
        on_done: OnDone::Nothing,
    });
    ui.animate(AnimSpec::rect(a, Rect::new(0, 0, 10, 10), Rect::new(50, 50, 10, 10)).duration(100));
    for t in [1050, 1100, 1200, 1500, 2000] {
        ui.set_time(t);
        ui.update();
    }
    assert_eq!(ui.rect(a), Rect::new(50, 50, 10, 10), "the last animate() should win");
}

/// Window A closes window B (the active one) from inside one of A's own hooks. A
/// becomes the active window, but `on_window_active_changed` is skipped (A is busy)
/// and nothing replays it, so A's mover never shows the active (SELECTED) state.
#[test]
fn window_activated_while_busy_keeps_inactive_mover() {
    use turbo_ferret::widgets::Window;
    let mut ui = ui();
    let root = ui.root();
    let a = ui.add(root, Window::new("A"));
    let b = ui.add(root, Window::new("B"));
    let mover_a = ui.children(a)[0];
    assert_eq!(ui.node(mover_a).unwrap().type_name(), "Mover");
    assert!(ui.is_active_window(b) && !ui.is_active_window(a));
    assert!(!ui.has_state(mover_a, WidgetState::SELECTED));
    ui.with_widget::<Window, _>(a, |_, cx| cx.remove(b));
    ui.update();
    assert!(ui.is_active_window(a));
    assert!(ui.has_state(a, WidgetState::SELECTED));
    assert!(ui.has_state(mover_a, WidgetState::SELECTED), "A is active but its mover is not SELECTED");
}

/// The same for focus: a widget that takes focus from one of its own hooks is
/// focused, but never hears `on_focus_changed(true)` (and later hears `false`).
#[test]
fn focus_taken_while_busy_is_not_announced() {
    #[derive(Default)]
    struct F(Option<Log>);
    impl Widget for F {
        fn type_name(&self) -> &'static str {
            "F"
        }
        fn on_create(&mut self, cx: &mut Ctx) {
            let me = cx.this();
            cx.set_focusable(me, true);
        }
        fn on_focus_changed(&mut self, _cx: &mut Ctx, f: bool) {
            self.0.as_ref().unwrap().borrow_mut().push(format!("focus={f}"));
        }
    }
    let l: Log = Rc::new(RefCell::new(Vec::new()));
    let mut ui = ui();
    let root = ui.root();
    let a = ui.add(root, F(Some(l.clone())));
    let b = ui.add(root, F(Some(l.clone())));
    ui.with_widget::<F, _>(a, |_, cx| {
        let me = cx.this();
        cx.set_focus(me);
    });
    assert_eq!(ui.focused(), Some(a));
    ui.set_focus(b);
    println!("{:?}", l.borrow());
    assert_eq!(l.borrow().as_slice(), ["focus=true", "focus=false", "focus=true"]);
}

#[test]
fn config_for_large_dpi() {
    let _ = Config::for_dpi(i32::MAX / 4);
}

/// A widget that removes its own child from `on_removed`: the child and the
/// grandchild still hear `on_removed`, once each.
#[test]
fn child_removed_from_on_removed_is_told_once() {
    let l: Log = Rc::new(RefCell::new(Vec::new()));
    let mut ui = ui();
    let root = ui.root();
    let x = ui.add(
        root,
        W {
            removed: Some(Box::new(|cx| {
                let me = cx.this();
                if let Some(&c) = cx.children(me).first() {
                    cx.remove(c);
                }
            })),
            ..W::new("x", &l)
        },
    );
    let y = ui.add(x, W::new("y", &l));
    let _z = ui.add(y, W::new("z", &l));
    ui.remove(x);
    for name in ["x", "y", "z"] {
        assert_eq!(count(&l, &format!("{name}:removed")), 1, "{:?}", l.borrow());
        assert_eq!(count(&l, &format!("{name}:free")), 1, "{:?}", l.borrow());
    }
}
