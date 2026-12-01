//! Review (2026-12-01) of text editing: each test asserts what a user expects; each
//! failed on the code as reviewed (names describe the defect).

use turbo_ferret::edit::*;
use turbo_ferret::geom::{Color, Point, Rect};
use turbo_ferret::widgets::TextAlign;
use turbo_ferret::{FontDesc, Modifiers, SpecialKey};

const CW: i32 = 10;
const LH: i32 = 20;

struct Env;

impl EditEnv for Env {
    fn string_width(&mut self, _font: FontDesc, text: &str) -> i32 {
        text.chars().count() as i32 * CW
    }
    fn font_height(&mut self, _font: FontDesc) -> i32 {
        LH
    }
    fn font_ascent(&mut self, _font: FontDesc) -> i32 {
        15
    }
}

#[derive(Default)]
struct Rec {
    strings: Vec<(Point, String)>,
}
impl EditPainter for Rec {
    fn string_width(&mut self, _font: FontDesc, text: &str) -> i32 {
        text.chars().count() as i32 * CW
    }
    fn draw_string(&mut self, pos: Point, _font: FontDesc, _color: Color, text: &str) {
        self.strings.push((pos, text.to_string()));
    }
    fn fill_rect(&mut self, _rect: Rect, _color: Color) {}
    fn draw_selection(&mut self, _rect: Rect) {}
    fn draw_caret(&mut self, _rect: Rect) {}
}

fn setup(wrapping: bool, w: i32) -> (StyleEdit, Env) {
    let mut env = Env;
    let mut se = StyleEdit::new();
    se.set_multiline(true);
    se.set_wrapping(&mut env, wrapping);
    se.set_layout_size(&mut env, w, 200, false);
    se.set_windows_style_break(false);
    se.reformat(&mut env, true);
    se.take_effects();
    (se, env)
}

fn key(se: &mut StyleEdit, env: &mut Env, k: SpecialKey, m: Modifiers) -> bool {
    se.key_down(env, None, k, m)
}

fn typed(se: &mut StyleEdit, env: &mut Env, s: &str) {
    for c in s.chars() {
        se.key_down(env, Some(c), SpecialKey::None, Modifiers::NONE);
    }
}

fn blocks(se: &StyleEdit) -> Vec<(String, i32, i32)> {
    se.blocks().iter().map(|b| (b.text.clone(), b.ypos, b.height)).collect()
}

// ---- R1: Enter over a selection that reaches the end of the text ----

/// Typed into `text` after pressing Enter at its end (no selection): at the open end
/// the editor makes two breaks and puts the caret between them.
fn enter_at_end_then_x(text: &str) -> String {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, text, CaretPos::End);
    key(&mut se, &mut env, SpecialKey::Enter, Modifiers::NONE);
    typed(&mut se, &mut env, "x");
    se.text()
}

#[test]
fn r1_enter_replacing_a_selection_at_the_end_moves_to_the_new_line() {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, "abc", CaretPos::End);
    // Select "c" (the caret is now at 2, the selection reaches the end).
    key(&mut se, &mut env, SpecialKey::Left, Modifiers::SHIFT);
    key(&mut se, &mut env, SpecialKey::Enter, Modifiers::NONE);
    typed(&mut se, &mut env, "x");
    // As Enter at the end of "ab": the x is on the new line (it was "abx\n").
    assert_eq!(se.text(), enter_at_end_then_x("ab"));
    assert!(se.text().starts_with("ab\nx"), "{:?}", se.text());
}

#[test]
fn r1b_select_all_enter_type() {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, "abc", CaretPos::Beginning);
    se.select_all();
    key(&mut se, &mut env, SpecialKey::Enter, Modifiers::NONE);
    typed(&mut se, &mut env, "x");
    // As Enter in an empty field (it was "x\n": the break before the x was lost).
    assert_eq!(se.text(), enter_at_end_then_x(""));
    assert!(se.text().starts_with("\nx"), "{:?}", se.text());
}

/// Every block right below the one before, and the content height their sum.
fn assert_stacked(se: &StyleEdit) {
    let b = blocks(se);
    let mut y = 0;
    for (text, ypos, h) in &b {
        assert_eq!(*ypos, y, "{text:?} drawn at y {ypos}: {b:?}");
        y += h;
    }
    assert_eq!(se.content_height(), y);
}

#[test]
fn r2_a_position_inside_a_crlf_is_before_it() {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, "a\r\nb\nc\nd", CaretPos::Beginning);
    // Offsets 2..7 (the host selects by offsets, EditField::select): offset 2 is
    // between the CR and the LF, which is read as before the break.
    se.select_global(2, 7);
    assert_eq!(se.selected_text(), "\r\nb\nc\n");
    key(&mut se, &mut env, SpecialKey::Delete, Modifiers::NONE);
    assert_eq!(se.text(), "ad");
    assert_stacked(&se);
    // A removal that leaves the first line's break: the lines below move up.
    se.set_text(&mut env, "a\nb\nc\nd", CaretPos::Beginning);
    se.select_global(2, 6);
    key(&mut se, &mut env, SpecialKey::Delete, Modifiers::NONE);
    assert_eq!(se.text(), "a\nd");
    assert_stacked(&se);
}

#[test]
fn r2b_typing_over_a_selection_that_starts_inside_a_crlf_replaces_the_break() {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, "a\r\nb", CaretPos::Beginning);
    se.select_global(2, 3); // the "\n" of the CRLF: the whole break
    typed(&mut se, &mut env, "x");
    // Was "ax\rb": the x went before the CR that was kept.
    assert_eq!(se.text(), "axb");
    assert_stacked(&se);
}

// ---- R3: lone CR from set_text ----

#[test]
fn r3_undo_restores_the_text_with_lone_crs() {
    let (mut se, mut env) = setup(false, 400);
    se.set_text(&mut env, "a\rb", CaretPos::Beginning);
    // A lone CR is a line feed (deviation 54), in set_text as in insert_text.
    assert_eq!(se.text(), "a\nb");
    let before = se.text();
    se.select_all();
    key(&mut se, &mut env, SpecialKey::Delete, Modifiers::NONE);
    se.undo(&mut env);
    assert_eq!(se.text(), before);
}

#[test]
fn r3b_undo_of_delete_all_keeps_the_lines() {
    let (mut se, mut env) = setup(false, 400);
    // Three lines: "a", "", "b".
    se.set_text(&mut env, "a\r", CaretPos::End);
    se.append_text(&mut env, "\nb", false);
    assert_eq!(se.blocks().len(), 3);
    let before = se.text();
    se.select_all();
    key(&mut se, &mut env, SpecialKey::Delete, Modifiers::NONE);
    se.undo(&mut env);
    assert_eq!(se.blocks().len(), 3, "{:?}", blocks(&se));
    assert_eq!(se.text(), before);
}

// ---- R4: wrapped line width ignores what follows the last break point ----

#[test]
fn r4_right_aligned_wrapped_text_ending_in_a_quote_overflows() {
    let (mut se, mut env) = setup(true, 200);
    se.set_align(&mut env, TextAlign::Right);
    se.set_text(&mut env, "say \"hi\"", CaretPos::Beginning);
    let b = &se.blocks()[0];
    let right = b.fragments.iter().map(|f| f.xpos + f.width).max().unwrap();
    assert_eq!(b.line_width_max, 80, "line width");
    assert!(right <= 200, "text reaches x {right} in a 200 wide field");
}

// ---- R5: caret line at a wrap point ----

#[test]
fn r5_click_at_start_of_wrapped_line_after_end_keeps_caret_on_previous_line() {
    let (mut se, mut env) = setup(true, 80);
    se.set_text(&mut env, "hello world", CaretPos::Beginning); // "hello " / "world"
    key(&mut se, &mut env, SpecialKey::End, Modifiers::NONE);
    assert_eq!((se.caret.pos.ofs, se.caret.y), (6, 0));
    se.mouse_down(&mut env, Point::new(2, 25), 1, false);
    se.mouse_up(&mut env, false, false);
    assert_eq!((se.caret.x, se.caret.y), (0, LH), "caret drawn at the end of line 1");
}

// ---- R6: Down on the last line ----

#[test]
fn r6_down_on_the_last_line_jumps_into_the_line() {
    let (mut se, mut env) = setup(true, 400);
    se.set_text(&mut env, "hello world", CaretPos::Beginning);
    key(&mut se, &mut env, SpecialKey::Down, Modifiers::NONE);
    // Either stay at 0 or go to the end; not to the start of the last word.
    assert!(se.caret.pos.ofs == 0 || se.caret.pos.ofs == 11, "caret at {}", se.caret.pos.ofs);
}

// ---- R7: password fields draw bullets for line breaks ----

#[test]
fn r7_password_draws_bullets_for_line_breaks() {
    let (mut se, mut env) = setup(false, 400);
    se.set_password(&mut env, true);
    se.set_text(&mut env, "ab\r\ncd", CaretPos::Beginning);
    let mut r = Rec::default();
    se.paint(&mut r, Rect::new(0, 0, 400, 200), Color::rgb(0, 0, 0));
    let line1 = r.strings.iter().filter(|(p, _)| p.y == 0).count();
    assert_eq!(line1, 2, "bullets on line 1: {:?}", r.strings);
}

// ---- R8: arrows enter style tags ----

#[test]
fn r8_right_arrow_steps_into_a_style_tag_and_typing_breaks_it() {
    let (mut se, mut env) = setup(false, 400);
    se.set_styling(true);
    se.set_text(&mut env, "a<u>b", CaretPos::Beginning);
    key(&mut se, &mut env, SpecialKey::Right, Modifiers::NONE);
    key(&mut se, &mut env, SpecialKey::Right, Modifiers::NONE);
    typed(&mut se, &mut env, "x");
    assert!(se.text().contains("<u>"), "tag broken: {:?}", se.text());
}

// ---- EditField ----

mod field {
    use turbo_ferret::widgets::*;
    use turbo_ferret::*;

    fn ui() -> Ui {
        let mut ui = Ui::new(Config::default(), Services::with_loader(MemLoader::new()));
        ui.services_mut().log = None;
        ui.set_viewport(Size::new(800, 600));
        ui.set_time(1000);
        let root = ui.root();
        ui.set_font(root, Some(FontDesc::new(TbId::NONE, 27)));
        ui
    }

    fn laid_out(src: &str) -> (Ui, WidgetId) {
        let mut ui = ui();
        let root = ui.root();
        let l = ui.inflate(root, src).unwrap()[0];
        ui.set_rect(l, Rect::new(0, 0, 400, 100));
        for _ in 0..5 {
            ui.update();
        }
        let e = ui.find(root, tbid!("ed")).unwrap();
        (ui, e)
    }

    /// R9: a single-line field that adapts to its content, centred or right aligned,
    /// gets no width and never shows its text.
    #[test]
    fn r9_adapt_to_content_centered_gets_zero_width() {
        let (ui, e) = laid_out(
            "TBLayout\n\tTBEditField: id: ed, adapt-to-content: 1, text-align: center, text: \"hello world\"\n",
        );
        assert!(ui.rect(e).w > 0, "field rect {:?}", ui.rect(e));
    }

    /// R4 seen from a field: a wrapping field that adapts to its content is too narrow
    /// for text ending in a quote, wraps, and is one line high: `"hi"` is cut off.
    #[test]
    fn r4b_adapt_to_content_wrapping_cuts_off_text_ending_in_a_quote() {
        let (ui, e) =
            laid_out("TBLayout\n\tTBEditField: id: ed, multiline: 1, adapt-to-content: 1, text: 'say \"hi\"'\n");
        let ch = ui.get::<EditField>(e).unwrap().style_edit().content_height();
        assert!(ch <= ui.rect(e).h, "content height {ch} in a field of {:?}", ui.rect(e));
    }
}
