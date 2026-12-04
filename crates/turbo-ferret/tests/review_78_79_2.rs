//! Second review of deviation 79 (a word wider than its line is broken), after
//! the fix in 2f63dfb. The test here failed on that commit for the reason in its
//! comment (written by the reviewer); the commit after fixed it.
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

/// One long word is now cut in one splice, but every word that is broken still
/// gets its own `self.fragments.splice(i + 1..i + 1, pieces)` (block.rs, end of
/// `split_fragment`), which shifts every fragment after it in the block. A block
/// of m words each wider than the line (hashes or paths separated by spaces, in
/// one paragraph) costs m times the block's fragments: quadratic in m. Four times
/// the words should take about four times as long; it takes ~16x in release:
/// at 100 wide, 5 000 words of 15 characters 30 ms, 20 000 460 ms, 80 000 7.6 s;
/// at 570 wide, 40 000 hashes of 64 characters (2.6 MB) 1.85 s a layout where
/// the commit before deviation 79 took 14 ms (every keystroke in the block lays
/// it out again).
#[test]
fn many_words_wider_than_the_line_are_not_laid_out_in_quadratic_time() {
    let time = |m: usize| -> Duration {
        let (mut se, mut env) = setup(100);
        let text = "abcdefghijklmno ".repeat(m);
        let t = Instant::now();
        se.set_text(&mut env, &text, CaretPos::Beginning);
        let d = t.elapsed();
        // Each word "abcdefghij" + "klmno", then its space.
        assert_eq!(se.blocks()[0].fragments.len(), 3 * m, "every word broken once");
        d
    };
    let small = time(10_000).min(time(10_000));
    let big = time(40_000);
    let ratio = big.as_secs_f64() / small.as_secs_f64();
    assert!(ratio < 8.0, "4x the words took {ratio:.1}x as long ({small:?} -> {big:?}): quadratic");
}
