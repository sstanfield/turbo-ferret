//! Review of deviations 78 (popups in the root sideways) and 79 (a word wider
//! than its line is broken), commit f7ee939. Each test here failed on that commit
//! for the reason in its comment (written by the reviewer); the commit after
//! fixed them.
//!
//! The environment measures every character 10 wide and 20 high, as in
//! `m7_style_edit.rs`.

use std::time::{Duration, Instant};

use turbo_ferret::FontDesc;
use turbo_ferret::edit::*;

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

/// A multiline wrapping style edit `w` wide.
fn setup(w: i32) -> (StyleEdit, Env) {
    let mut env = Env;
    let mut se = StyleEdit::new();
    se.set_multiline(true);
    se.set_wrapping(&mut env, true);
    se.set_layout_size(&mut env, w, 1000, false);
    se.reformat(&mut env, true);
    se.take_effects();
    (se, env)
}

/// The visible characters of block 0 that lie past the right edge of a field `w`
/// wide: (text, x).
fn outside(se: &StyleEdit, w: i32) -> Vec<(String, i32)> {
    let b = &se.blocks()[0];
    b.fragments
        .iter()
        .filter(|f| !f.is_space() && !f.is_break() && f.len > 0 && f.xpos + f.width > w)
        .map(|f| (b.str(f).to_string(), f.xpos))
        .collect()
}

/// Deviation 79 says a word of n characters costs about n log n to lay out. It
/// costs n² at a narrow width: every line that breaks a piece calls
/// `split_fragment`, whose `self.fragments.splice(i + 1..i + 1, pieces)`
/// (block.rs:513) shifts every fragment after the piece, and those are all the
/// rest of the word's pieces (cut in chunks of `2 * k + 8` characters,
/// block.rs:494), so a layout moves about n² / (4 k²) fragments for k characters
/// a line. Four times the characters should take about four times as long (n log
/// n: ~4.5x); it takes ~11x in a debug build, ~16x in release (200 000
/// characters at one a line: 2 s a layout, and every keystroke in the block lays
/// it out again; the commit before took 0.5 ms, one fragment).
#[test]
fn a_long_word_at_a_narrow_width_is_not_laid_out_in_quadratic_time() {
    let time = |n: usize| -> Duration {
        let (mut se, mut env) = setup(10);
        let text = "a".repeat(n);
        let t = Instant::now();
        se.set_text(&mut env, &text, CaretPos::Beginning);
        let d = t.elapsed();
        assert_eq!(se.blocks()[0].fragments.len(), n, "one character a line");
        d
    };
    let small = time(50_000).min(time(50_000));
    let big = time(200_000);
    let ratio = big.as_secs_f64() / small.as_secs_f64();
    assert!(ratio < 8.0, "4x the characters took {ratio:.1}x as long ({small:?} -> {big:?}): quadratic");
}

/// A rule of dashes wider than the field (a separator line in a message) is cut
/// after the first line's dashes, as deviation 79 means it to be; but the wrapped
/// lines are indented by the first line's leading "list point" characters
/// (`start_indentation`, block.rs:207, counts `-`, `*`, `•` and spaces), which
/// here is the whole first line, 100 of 100. Every following line then starts at
/// x = 100, where nothing fits, and the new rule "an empty line takes one
/// character at least" (block.rs:372) puts one dash per line, every one of them
/// wholly outside the field: 30 dashes give 21 lines, 20 of them blank to the
/// user. (TB, and the commit before, kept the dashes on one line, overflowing.)
/// Correct: three lines of ten dashes inside the field (an indentation that leaves
/// no room on the line is not used).
#[test]
fn a_rule_of_dashes_wider_than_the_field_wraps_inside_it() {
    let (mut se, mut env) = setup(100);
    se.set_text(&mut env, &"-".repeat(30), CaretPos::Beginning);
    assert_eq!(outside(&se, 100), [], "dashes drawn outside the field");
    assert_eq!(se.content_height(), 3 * LH);
}

/// The same cause with a word after leading spaces as wide as the field (or more):
/// the wrapped lines are indented to x = 40 in a field 30 wide, and the word is cut
/// one character a line there, all outside the field (nine lines for nine
/// characters; the commit before had one line, also outside). Correct: the word
/// broken inside the field ("abc", "def", "ghi" after the line of spaces).
#[test]
fn a_word_after_indentation_as_wide_as_the_field_breaks_inside_it() {
    let (mut se, mut env) = setup(30);
    se.set_text(&mut env, "    abcdefghi", CaretPos::Beginning);
    assert_eq!(outside(&se, 30), [], "characters drawn outside the field");
    assert_eq!(se.content_height(), 4 * LH);
}
