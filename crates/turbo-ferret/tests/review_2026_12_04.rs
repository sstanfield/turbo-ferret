//! Review of deviations 72 to 77 (2026-12-04): what an independent reader found
//! in menus with the keys, message windows fitted to their text and the item
//! widgets, each a test that failed before its fix.

use std::cell::RefCell;
use std::rc::Rc;

use turbo_ferret::widgets::*;
use turbo_ferret::*;

fn ui() -> Ui {
    let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(800, 600));
    ui.set_time(1000);
    ui.lang_mut().set("TBMessageWindow.ok", "Ok");
    ui.lang_mut().set("TBMessageWindow.cancel", "Cancel");
    ui
}

fn settle(ui: &mut Ui) {
    for _ in 0..40 {
        ui.set_time(ui.now() + 16);
        ui.update();
    }
}

fn items() -> Rc<RefCell<StringItemSource>> {
    let src = StringItemSource::shared();
    src.borrow_mut().add(StringItem::with_id("Copy", tbid!("copy")));
    src.borrow_mut().add(StringItem::with_id("Paste", tbid!("paste")));
    src
}

type Log = Rc<RefCell<Vec<(EventKind, TbId, TbId, Option<i32>)>>>;

/// Records the clicks that reach it (as a host's widget behind a menu would).
struct Recorder(Log);

impl Widget for Recorder {
    fn type_name(&self) -> &'static str {
        "Recorder"
    }
    fn on_event(&mut self, cx: &mut Ctx, ev: &Event) -> bool {
        if ev.kind == EventKind::Click {
            let tid = cx.node(ev.target).map_or(TbId::NONE, |n| n.id());
            self.0.borrow_mut().push((ev.kind, tid, ev.ref_id, ev.value.as_ref().map(|v| v.as_int())));
        }
        false
    }
}

/// Records the keys that reach it.
struct KeyRecorder(Rc<RefCell<Vec<SpecialKey>>>);

impl Widget for KeyRecorder {
    fn type_name(&self) -> &'static str {
        "KeyRecorder"
    }
    fn on_event(&mut self, _cx: &mut Ctx, ev: &Event) -> bool {
        if ev.kind == EventKind::KeyDown {
            self.0.borrow_mut().push(ev.special);
        }
        false
    }
}

/// A menu took the focus from its target: closed, it gives it back (the target
/// was left with none).
#[test]
fn closing_a_menu_gives_the_focus_back_to_its_target() {
    let mut ui = ui();
    let root = ui.root();
    let b = ui.add(root, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 10, 80, 20));
    assert!(ui.set_focus(b));
    let source: SourceRef = items();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    assert_eq!(ui.focused(), Some(menu));
    ui.key(None, SpecialKey::Esc, Modifiers::NONE, true);
    settle(&mut ui);
    assert!(!ui.exists(menu));
    assert_eq!(ui.focused(), Some(b), "the focus is lost after the menu closed");
}

/// At once, not when the menu has faded out: keys typed meanwhile went nowhere.
#[test]
fn keys_right_after_a_menu_closes_reach_the_target() {
    let mut ui = ui();
    let root = ui.root();
    let win = ui.add(root, Window::default());
    ui.set_rect(win, Rect::new(0, 0, 400, 300));
    let b = ui.add(win, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 30, 80, 20));
    assert!(ui.set_focus(b));
    settle(&mut ui);
    assert_eq!(ui.focused(), Some(b));
    let source: SourceRef = items();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    settle(&mut ui);
    assert_eq!(ui.focused(), Some(menu));
    ui.key(None, SpecialKey::Esc, Modifiers::NONE, true);
    assert!(ui.is_dying(menu));
    assert_eq!(ui.focused(), Some(b), "while the menu fades out nothing has the focus");
}

/// Escape in a sub menu closes it alone, and its menu has the keys again.
#[test]
fn escape_in_a_sub_menu_gives_the_keys_back_to_its_menu() {
    let mut ui = ui();
    let root = ui.root();
    let win = ui.add(root, Window::default());
    ui.set_rect(win, Rect::new(0, 0, 400, 300));
    let b = ui.add(win, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 30, 80, 20));
    assert!(ui.set_focus(b));
    let sub: SourceRef = items();
    let top = StringItemSource::shared();
    top.borrow_mut().add(StringItem::with_id("First", tbid!("first")));
    top.borrow_mut().add(StringItem::with_sub_source("More", &sub));
    let source: SourceRef = top.clone();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    settle(&mut ui);
    ui.key(None, SpecialKey::Down, Modifiers::NONE, true);
    ui.key(None, SpecialKey::Down, Modifiers::NONE, true);
    ui.key(None, SpecialKey::Enter, Modifiers::NONE, true);
    let submenu = *ui.children(root).last().unwrap();
    assert!(submenu != menu && ui.get::<MenuWindow>(submenu).is_some());
    assert_eq!(ui.focused(), Some(submenu));
    ui.key(None, SpecialKey::Esc, Modifiers::NONE, true);
    settle(&mut ui);
    assert!(!ui.exists(submenu));
    assert!(ui.exists(menu) && !ui.is_dying(menu), "Escape in the sub menu closed its parent too");
    assert_eq!(ui.focused(), Some(menu), "the menu has lost the keys");
}

/// Enter in a sub menu answers as the top menu, as a click does, and closes both.
#[test]
fn enter_in_a_sub_menu_answers_as_a_click_does() {
    let mut ui = ui();
    let root = ui.root();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let rec = ui.add(root, Recorder(log.clone()));
    ui.set_rect(rec, Rect::new(0, 0, 400, 400));
    let b = ui.add(rec, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 10, 80, 20));
    let sub: SourceRef = items();
    let top = StringItemSource::shared();
    top.borrow_mut().add(StringItem::with_id("First", tbid!("first")));
    top.borrow_mut().add(StringItem::with_sub_source("More", &sub));
    let source: SourceRef = top.clone();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    ui.key(None, SpecialKey::End, Modifiers::NONE, true);
    ui.key(None, SpecialKey::Enter, Modifiers::NONE, true);
    let submenu = *ui.children(root).last().unwrap();
    assert!(submenu != menu && ui.get::<MenuWindow>(submenu).is_some());
    assert_eq!(ui.focused(), Some(submenu));
    ui.key(None, SpecialKey::End, Modifiers::NONE, true);
    log.borrow_mut().clear();
    ui.key(None, SpecialKey::Enter, Modifiers::NONE, true);
    assert_eq!(*log.borrow(), [(EventKind::Click, tbid!("ctx"), tbid!("paste"), Some(1))]);
    assert!(ui.is_dying(menu) || !ui.exists(menu), "the top menu is still open");
    assert!(ui.is_dying(submenu) || !ui.exists(submenu), "the sub menu is still open");
}

/// Keys given to the menu stay there: an arrow at the end of the list, a letter.
#[test]
fn arrows_the_menu_cannot_use_do_not_reach_its_target() {
    let mut ui = ui();
    let root = ui.root();
    let keys = Rc::new(RefCell::new(Vec::new()));
    let rec = ui.add(root, KeyRecorder(keys.clone()));
    ui.set_rect(rec, Rect::new(0, 0, 400, 400));
    let b = ui.add(rec, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 10, 80, 20));
    let source: SourceRef = items();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    assert_eq!(ui.focused(), Some(menu));
    ui.key(None, SpecialKey::End, Modifiers::NONE, true);
    ui.key(None, SpecialKey::Down, Modifiers::NONE, true);
    ui.key(Some('x'), SpecialKey::None, Modifiers::NONE, true);
    assert!(ui.exists(menu) && !ui.is_dying(menu));
    assert_eq!(*keys.borrow(), [], "keys given to the menu reached its target");
}

#[test]
fn unwrapped_width_keeps_the_scroll_position() {
    let mut ui = ui();
    let root = ui.root();
    ui.set_font(root, Some(FontDesc::new(TbId::NONE, 27)));
    let e = ui.add(root, EditField::default());
    ui.with_widget::<EditField, _>(e, |w, cx| {
        w.set_multiline(cx, true);
        w.set_wrapping(cx, true);
    });
    ui.set_rect(e, Rect::new(10, 10, 200, 5 * 27));
    ui.update();
    let text: String = (0..10).map(|_| format!("{}\n", "word ".repeat(12))).collect();
    ui.set_text(e, &text);
    ui.update();
    let overflow = ui.get::<EditField>(e).unwrap().overflow_y();
    assert!(overflow > 10 * 27, "wrapped: {overflow}");
    ui.scroll_to(e, Point::new(0, overflow));
    let before = ui.get::<EditField>(e).unwrap().style_edit().scroll();
    assert_eq!(before.y, overflow);
    let w = ui.with_widget::<EditField, _>(e, |f, cx| f.unwrapped_width(cx)).unwrap();
    assert!(w >= 590, "{w}");
    let after = ui.get::<EditField>(e).unwrap().style_edit().scroll();
    assert_eq!(after, before, "the scroll position moved");
}

/// `fit_message` again on the same root keeps a message where it was scrolled.
#[test]
fn fitting_a_message_again_keeps_its_scroll_position() {
    let mut ui = ui();
    let root = ui.root();
    let b = ui.add(root, Button::new("b"));
    let message: String = (0..100).map(|i| format!("{i} {}\n", "word ".repeat(30))).collect();
    let win = ui.show_message(b, tbid!("m"), "T", &message, &MessageSettings::default()).unwrap();
    ui.update();
    let text = ui.get::<MessageWindow>(win).unwrap().text_field().unwrap();
    let pos = |ui: &Ui| ui.get::<EditField>(text).unwrap().style_edit().scroll().y;
    ui.key(None, SpecialKey::End, Modifiers::NONE, true);
    ui.update();
    let end = pos(&ui);
    assert!(end > 0 && end == ui.get::<EditField>(text).unwrap().overflow_y());
    let r = ui.rect(win);
    ui.fit_message(win);
    ui.update();
    assert_eq!(ui.rect(win), r, "the same size");
    assert_eq!(pos(&ui), end, "scrolled back");
}

/// Measured in the font the text is shown in (the root's), not the default.
#[test]
fn a_message_is_as_wide_as_its_line_in_the_roots_font() {
    let mut ui = ui();
    let root = ui.root();
    let font = FontDesc::new(TbId::NONE, 27); // the box font: 10 pixels a character
    ui.set_font(root, Some(font));
    let b = ui.add(root, Button::new("b"));
    let line = "A line of forty characters, give or take";
    let win = ui.show_message(b, tbid!("m"), "T", line, &MessageSettings::default()).unwrap();
    ui.update();
    let text = ui.get::<MessageWindow>(win).unwrap().text_field().unwrap();
    let h = ui.get::<EditField>(text).unwrap().style_edit().content_height();
    assert!(ui.rect(text).w >= ui.text_width(font, line), "{:?} for {}", ui.rect(text), ui.text_width(font, line));
    assert!(h <= 27, "wrapped: {h} high");
}

/// A click on a disabled item chooses nothing and says nothing to the target.
#[test]
fn a_click_on_a_disabled_menu_item_does_nothing() {
    let mut ui = ui();
    let root = ui.root();
    let log: Log = Rc::new(RefCell::new(Vec::new()));
    let rec = ui.add(root, Recorder(log.clone()));
    ui.set_rect(rec, Rect::new(0, 0, 400, 400));
    let b = ui.add(rec, Button::new("b"));
    ui.set_rect(b, Rect::new(10, 10, 80, 20));
    let src = StringItemSource::shared();
    src.borrow_mut().add(StringItem::with_id("Copy", tbid!("copy")).disabled(true).shortcut("Ctrl+C"));
    src.borrow_mut().add(StringItem::with_id("Paste", tbid!("paste")));
    let source: SourceRef = src.clone();
    let menu = ui.show_menu(b, tbid!("ctx"), source, &PopupAlignment::default(), -1).unwrap();
    ui.update();
    let list = ui.get::<MenuWindow>(menu).unwrap().list().unwrap();
    let copy = ui.get::<SelectList>(list).unwrap().item_widget(&ui, 0).unwrap();
    let r = ui.rect(copy);
    assert!(r.w > 0 && r.h > 0, "{r:?}");
    let c = ui.to_root(copy, Point::new(r.w / 2, r.h / 2));
    ui.pointer_down(c, 1, Modifiers::NONE);
    ui.pointer_up(c, Modifiers::NONE);
    assert!(ui.exists(menu) && !ui.is_dying(menu));
    assert!(log.borrow().is_empty(), "{:?}", log.borrow());
}

/// A message's scroll bar (shown in a multi line field whether the text
/// scrolls or not) does not take the width its widest line was given (found
/// with patter's Help): scrolling, and not.
#[test]
fn a_scrolling_message_keeps_its_widest_line_clear_of_the_scroll_bar() {
    let mut loader = MemLoader::new();
    let skin = "elements\n\tTBScrollBarBgY\n\t\twidth 12\n\tTBScrollBarFgY\n\t\twidth 12\n";
    loader.add_owned("skin.tb.txt", skin.as_bytes().to_vec());
    let mut ui = Ui::new(Config::default(), Services::with_loader(loader));
    ui.services_mut().log = None;
    ui.set_viewport(Size::new(800, 600));
    ui.load_skin("skin.tb.txt", None).unwrap();
    let root = ui.root();
    let font = FontDesc::new(TbId::NONE, 27);
    ui.set_font(root, Some(font));
    let b = ui.add(root, Button::new("b"));
    let message: String = (0..60).map(|i| format!("line {i:02} of the text\n")).collect();
    let win = ui.show_message(b, tbid!("m"), "T", &message, &MessageSettings::default()).unwrap();
    ui.update();
    let text = ui.get::<MessageWindow>(win).unwrap().text_field().unwrap();
    let field = ui.get::<EditField>(text).unwrap();
    assert!(field.overflow_y() > 0, "the text scrolls");
    let bar = field.scroll_bar_y().unwrap();
    let (tr, br) = (ui.rect(text), ui.rect(bar));
    assert!(br.w > 0 && ui.opacity(bar) > 0.0, "the bar shows: {br:?}");
    let widest = ui.text_width(font, "line 00 of the text");
    // The room left of the bar holds the widest line.
    assert!(br.x >= widest, "text {tr:?}, bar {br:?}, line {widest}");
    // One short line: the same.
    let short = ui.show_message(b, tbid!("s"), "T", "line 00 of the text", &MessageSettings::default()).unwrap();
    ui.update();
    let text = ui.get::<MessageWindow>(short).unwrap().text_field().unwrap();
    let field = ui.get::<EditField>(text).unwrap();
    assert_eq!(field.overflow_y(), 0);
    let br = ui.rect(field.scroll_bar_y().unwrap());
    assert!(br.w > 0 && br.x >= widest, "bar {br:?}, line {widest}");
}
