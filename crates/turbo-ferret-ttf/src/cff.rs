//! PostScript outlines: the `CFF ` table of an OpenType font (sfnt version `OTTO`)
//! and the Type 2 charstrings in it.
//!
//! The formats are described in Adobe's Technical Notes #5176 (the Compact Font
//! Format) and #5177 (Type 2 charstrings). The code is written for this crate from
//! those notes.
//!
//! Only what drawing needs is read: the CharStrings, the global and local
//! subroutines, and for CID-keyed fonts the FDSelect and the Font DICTs that pick a
//! glyph's local subroutines. Hints are skipped, the width operand is dropped
//! (advances come from `hmtx`), and the charset is not needed (`cmap` maps to glyph
//! ids). Fonts are untrusted: every read is bounds checked, and a glyph's work is
//! limited (operators run, subroutine depth, points), so a damaged font gives an
//! empty or partial glyph, never a panic or a hang.

use alloc::vec::Vec;

use crate::font::{Pen, Table, u8_at, u16_at, u32_at};

/// The deepest nesting of subroutine calls (Type 2 charstrings allow 10).
const MAX_SUBR_DEPTH: u32 = 10;

/// The argument stack of a charstring holds at most this many numbers.
const MAX_STACK: usize = 48;

/// Most operators and operands one glyph may run, subroutines included, so a
/// malicious loop of subroutine calls ends.
const MAX_GLYPH_OPS: u32 = 100_000;

/// Most Font DICTs read from a CID-keyed font's FDArray. FDSelect picks one with a
/// byte, so more could never be used.
const MAX_FONT_DICTS: usize = 256;

/// An INDEX: `count` items whose data lie between offsets, all relative to the
/// start of the `CFF ` table.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct Index {
    count: u32,
    off_size: u8,
    /// Where the `count + 1` offsets start.
    offsets: usize,
    /// The byte before the data: offsets count from 1.
    data_base: usize,
    /// Where the INDEX ends (the byte after its data).
    end: usize,
}

impl Index {
    /// Read an INDEX at `at`. `None` if any part of it lies outside `cff` or its
    /// offsets are of a size other than 1 to 4.
    fn read(cff: &[u8], at: usize) -> Option<Index> {
        let count = u32::from(u16_at(cff, at)?);
        if count == 0 {
            // An empty INDEX is only its count.
            return Some(Index { count: 0, off_size: 1, offsets: at + 2, data_base: at + 2, end: at + 2 });
        }
        let off_size = u8_at(cff, at + 2)?;
        if !(1..=4).contains(&off_size) {
            return None;
        }
        let offsets = at + 3;
        let data_base = offsets.checked_add((count as usize + 1).checked_mul(usize::from(off_size))?)? - 1;
        let mut index = Index { count, off_size, offsets, data_base, end: 0 };
        let last = index.offset(cff, count)?;
        index.end = data_base.checked_add(last)?;
        if index.end > cff.len() || index.offset(cff, 0)? != 1 {
            return None;
        }
        Some(index)
    }

    fn offset(&self, cff: &[u8], i: u32) -> Option<usize> {
        let at = self.offsets.checked_add(i as usize * usize::from(self.off_size))?;
        let mut v = 0usize;
        for k in 0..usize::from(self.off_size) {
            v = v << 8 | usize::from(u8_at(cff, at + k)?);
        }
        Some(v)
    }

    pub(crate) fn len(&self) -> u32 {
        self.count
    }

    /// Item `i`'s bytes. `None` if there is no such item or its offsets are out of
    /// order or outside the table.
    fn get<'a>(&self, cff: &'a [u8], i: u32) -> Option<&'a [u8]> {
        if i >= self.count {
            return None;
        }
        let start = self.data_base.checked_add(self.offset(cff, i)?)?;
        let end = self.data_base.checked_add(self.offset(cff, i + 1)?)?;
        if start > end || end > self.end {
            return None;
        }
        cff.get(start..end)
    }
}

/// How a CID-keyed font picks a glyph's Font DICT.
#[derive(Copy, Clone, Debug)]
enum FdSelect {
    /// Format 0: one byte per glyph, from this offset.
    Bytes(usize),
    /// Format 3: `count` ranges (first glyph, Font DICT) from this offset, then a
    /// sentinel glyph id.
    Ranges { at: usize, count: u16 },
}

/// What a font needs to draw its glyphs from the `CFF ` table.
#[derive(Clone, Debug)]
pub(crate) struct Cff {
    /// The table in the file.
    table: Table,
    char_strings: Index,
    global_subrs: Index,
    /// The local subroutines of a font that is not CID-keyed.
    local_subrs: Option<Index>,
    /// For a CID-keyed font: the FDSelect and each Font DICT's local subroutines.
    fd_select: Option<FdSelect>,
    fd_subrs: Vec<Option<Index>>,
}

/// The DICT operators read here (two-byte operators are 1200 + the second byte).
mod op {
    pub const CHARSET_TYPE: u16 = 1206;
    pub const CHAR_STRINGS: u16 = 17;
    pub const PRIVATE: u16 = 18;
    pub const SUBRS: u16 = 19;
    pub const ROS: u16 = 1230;
    pub const FD_ARRAY: u16 = 1236;
    pub const FD_SELECT: u16 = 1237;
}

/// One operator of a DICT with its operands (at most [`MAX_STACK`]; reals read
/// as 0, since no operator used here takes one).
struct DictEntry {
    op: u16,
    args: [i32; MAX_STACK],
    len: usize,
}

/// Walk a DICT's entries. `None` if it is malformed; `f` returns `None` to stop.
fn read_dict(d: &[u8], mut f: impl FnMut(&DictEntry) -> Option<()>) -> Option<()> {
    let mut e = DictEntry { op: 0, args: [0; MAX_STACK], len: 0 };
    let mut o = 0usize;
    while o < d.len() {
        let b0 = d[o];
        o += 1;
        let v = match b0 {
            0..=21 => {
                e.op = if b0 == 12 {
                    o += 1;
                    1200 + u16::from(u8_at(d, o - 1)?)
                } else {
                    u16::from(b0)
                };
                f(&e)?;
                e.len = 0;
                continue;
            }
            28 => {
                o += 2;
                i32::from(u16_at(d, o - 2)? as i16)
            }
            29 => {
                o += 4;
                u32_at(d, o - 4)? as i32
            }
            30 => {
                // A real: nibbles up to one of 0xf.
                loop {
                    let b = u8_at(d, o)?;
                    o += 1;
                    if b & 0x0f == 0x0f || b >> 4 == 0x0f {
                        break;
                    }
                }
                0
            }
            32..=246 => i32::from(b0) - 139,
            247..=250 => {
                o += 1;
                (i32::from(b0) - 247) * 256 + i32::from(u8_at(d, o - 1)?) + 108
            }
            251..=254 => {
                o += 1;
                -(i32::from(b0) - 251) * 256 - i32::from(u8_at(d, o - 1)?) - 108
            }
            _ => return None, // 22..=27, 31, 255: reserved
        };
        if e.len == MAX_STACK {
            return None;
        }
        e.args[e.len] = v;
        e.len += 1;
    }
    Some(())
}

/// The offset of a Private DICT's local subroutines, if it has any, read from the
/// Private DICT at `[offset, offset + size)` of the table.
fn private_subrs(cff: &[u8], size: i32, offset: i32) -> Option<Index> {
    let (size, offset) = (usize::try_from(size).ok()?, usize::try_from(offset).ok()?);
    let private = cff.get(offset..offset.checked_add(size)?)?;
    let mut subrs = None;
    read_dict(private, |e| {
        if e.op == op::SUBRS && e.len == 1 {
            subrs = usize::try_from(e.args[0]).ok();
        }
        Some(())
    })?;
    // Subrs is relative to the start of the Private DICT.
    Index::read(cff, offset.checked_add(subrs?)?)
}

impl Cff {
    /// Read the table `t` of the file `d`. `None` if it is not a CFF table version 1
    /// with Type 2 charstrings and one font, or a part needed to draw is malformed.
    pub(crate) fn parse(d: &[u8], t: Table) -> Option<Cff> {
        let cff = d.get(t.offset..t.offset.checked_add(t.len)?)?;
        if u8_at(cff, 0)? != 1 {
            return None;
        }
        let header_size = usize::from(u8_at(cff, 2)?);
        let names = Index::read(cff, header_size)?;
        let top_dicts = Index::read(cff, names.end)?;
        let strings = Index::read(cff, top_dicts.end)?;
        let global_subrs = Index::read(cff, strings.end)?;
        let top = top_dicts.get(cff, 0)?;

        let mut char_strings = None;
        let mut private = None;
        let (mut cid, mut fd_array, mut fd_select) = (false, None, None);
        let mut charstring_type = 2;
        read_dict(top, |e| {
            let first = e.args[0];
            match (e.op, e.len) {
                (op::CHAR_STRINGS, 1) => char_strings = Some(first),
                (op::PRIVATE, 2) => private = Some((first, e.args[1])),
                (op::ROS, _) => cid = true,
                (op::FD_ARRAY, 1) => fd_array = Some(first),
                (op::FD_SELECT, 1) => fd_select = Some(first),
                (op::CHARSET_TYPE, 1) => charstring_type = first,
                _ => {}
            }
            Some(())
        })?;
        if charstring_type != 2 {
            return None;
        }
        let char_strings = Index::read(cff, usize::try_from(char_strings?).ok()?)?;

        let mut font =
            Cff { table: t, char_strings, global_subrs, local_subrs: None, fd_select: None, fd_subrs: Vec::new() };
        if cid {
            // Each Font DICT has a Private DICT with its own local subroutines.
            let fd_array = Index::read(cff, usize::try_from(fd_array?).ok()?)?;
            for i in 0..fd_array.len().min(MAX_FONT_DICTS as u32) {
                let mut private = None;
                read_dict(fd_array.get(cff, i)?, |e| {
                    if e.op == op::PRIVATE && e.len == 2 {
                        private = Some((e.args[0], e.args[1]));
                    }
                    Some(())
                })?;
                font.fd_subrs.push(private.and_then(|(size, offset)| private_subrs(cff, size, offset)));
            }
            let at = usize::try_from(fd_select?).ok()?;
            font.fd_select = Some(match u8_at(cff, at)? {
                0 => {
                    cff.get(at + 1..(at + 1).checked_add(char_strings.len() as usize)?)?;
                    FdSelect::Bytes(at + 1)
                }
                3 => {
                    let count = u16_at(cff, at + 1)?;
                    // The ranges and the sentinel must be in the table.
                    cff.get(at + 3..at + 3 + usize::from(count) * 3 + 2)?;
                    FdSelect::Ranges { at: at + 3, count }
                }
                _ => return None,
            });
        } else if let Some((size, offset)) = private {
            font.local_subrs = private_subrs(cff, size, offset);
        }
        Some(font)
    }

    /// How many glyphs the CharStrings INDEX holds.
    pub(crate) fn num_glyphs(&self) -> u32 {
        self.char_strings.len()
    }

    /// The Font DICT of a glyph in a CID-keyed font.
    fn font_dict(&self, cff: &[u8], glyph: u16) -> Option<usize> {
        match self.fd_select? {
            FdSelect::Bytes(at) => u8_at(cff, at + usize::from(glyph)).map(usize::from),
            FdSelect::Ranges { at, count } => {
                // The last range whose first glyph is <= glyph, if glyph is before
                // the sentinel.
                let first = |i: u16| u16_at(cff, at + usize::from(i) * 3);
                let sentinel = first(count)?;
                if count == 0 || glyph < first(0)? || glyph >= sentinel {
                    return None;
                }
                let (mut lo, mut hi) = (0u16, count);
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if first(mid)? <= glyph {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                u8_at(cff, at + usize::from(lo) * 3 + 2).map(usize::from)
            }
        }
    }

    /// Send a glyph's outline to `pen`. `None` if the glyph does not exist or its
    /// charstring is malformed; the contour open at that point is closed, so what was
    /// sent before still makes sense.
    pub(crate) fn outline(&self, data: &[u8], glyph: u16, pen: &mut Pen) -> Option<()> {
        let cff = data.get(self.table.offset..self.table.offset + self.table.len)?;
        let code = self.char_strings.get(cff, u32::from(glyph))?;
        let local = if self.fd_select.is_some() {
            self.fd_subrs.get(self.font_dict(cff, glyph)?).copied().flatten()
        } else {
            self.local_subrs
        };
        let mut cx = Charstring {
            cff,
            global: self.global_subrs,
            local,
            stack: [0.0; MAX_STACK],
            sp: 0,
            x: 0.0,
            y: 0.0,
            stems: 0,
            width_done: false,
            open: false,
            drawn: false,
            start: (0.0, 0.0),
            ops: MAX_GLYPH_OPS,
            pen,
        };
        let r = cx.run(code, 0);
        cx.close();
        r.map(|_| ())
    }
}

/// The bias added to a subroutine number, from how many subroutines there are.
fn subr_bias(count: u32) -> i32 {
    if count < 1240 {
        107
    } else if count < 33900 {
        1131
    } else {
        32768
    }
}

/// What a charstring did when it stopped.
enum Flow {
    /// It returned from a subroutine (or ran off its end).
    Return,
    /// It ended the glyph.
    End,
}

/// The state of a Type 2 charstring interpreter for one glyph.
struct Charstring<'a, 'p, 's> {
    cff: &'a [u8],
    global: Index,
    local: Option<Index>,
    stack: [f32; MAX_STACK],
    sp: usize,
    /// The current point.
    x: f32,
    y: f32,
    /// Stem hints declared so far (they size the hint masks).
    stems: usize,
    /// The optional width has been seen (or ruled out).
    width_done: bool,
    /// A contour has been begun with a move.
    open: bool,
    /// The open contour has been sent to the pen: its move is sent with its first
    /// line or curve, so a contour that draws nothing is not sent at all.
    drawn: bool,
    /// Where the open contour begins.
    start: (f32, f32),
    /// Operators and operands left to run.
    ops: u32,
    pen: &'p mut Pen<'s>,
}

impl Charstring<'_, '_, '_> {
    fn push(&mut self, v: f32) -> Option<()> {
        if self.sp == MAX_STACK {
            return None;
        }
        self.stack[self.sp] = v;
        self.sp += 1;
        Some(())
    }

    /// The first stack-clearing operator may have one argument more than it takes:
    /// the glyph's width, at the bottom of the stack. Drop it if the count says it
    /// is there (`extra` is true when the operator's count has one too many).
    fn drop_width(&mut self, extra: bool) {
        if !self.width_done && extra && self.sp > 0 {
            self.stack.copy_within(1..self.sp, 0);
            self.sp -= 1;
        }
        self.width_done = true;
    }

    /// Close the open contour, if anything of it was drawn.
    fn close(&mut self) {
        if self.drawn {
            self.pen.close();
        }
        self.open = false;
        self.drawn = false;
    }

    fn move_to(&mut self, dx: f32, dy: f32) {
        self.close();
        self.x += dx;
        self.y += dy;
        self.start = (self.x, self.y);
        self.open = true;
    }

    /// Before a line or a curve: the contour must have begun, and its move is sent
    /// now if it was not yet.
    fn begin_segment(&mut self) -> Option<()> {
        if !self.open {
            return None; // drawing before the first move
        }
        if !self.drawn {
            self.pen.move_to(self.start.0, self.start.1);
            self.drawn = true;
        }
        Some(())
    }

    fn line_to(&mut self, dx: f32, dy: f32) -> Option<()> {
        self.begin_segment()?;
        self.x += dx;
        self.y += dy;
        self.pen.line_to(self.x, self.y)
    }

    /// A cubic from the current point by three relative steps.
    fn curve_to(&mut self, d: [f32; 6]) -> Option<()> {
        self.begin_segment()?;
        let (x1, y1) = (self.x + d[0], self.y + d[1]);
        let (x2, y2) = (x1 + d[2], y1 + d[3]);
        self.x = x2 + d[4];
        self.y = y2 + d[5];
        self.pen.cubic_to(x1, y1, x2, y2, self.x, self.y)
    }

    /// Count stem hints (pairs of arguments) and clear the stack.
    fn stems(&mut self) {
        self.drop_width(self.sp % 2 == 1);
        self.stems += self.sp / 2;
        self.sp = 0;
    }

    /// Run a charstring (the glyph's own or a subroutine's).
    fn run(&mut self, code: &[u8], depth: u32) -> Option<Flow> {
        let s = |cx: &Self, i: usize| cx.stack[i];
        let mut o = 0usize;
        while o < code.len() {
            self.ops = self.ops.checked_sub(1)?;
            let b0 = code[o];
            o += 1;
            match b0 {
                // Operands.
                32..=246 => self.push(f32::from(b0) - 139.0)?,
                247..=250 => {
                    let b1 = u8_at(code, o)?;
                    o += 1;
                    self.push((f32::from(b0) - 247.0) * 256.0 + f32::from(b1) + 108.0)?;
                }
                251..=254 => {
                    let b1 = u8_at(code, o)?;
                    o += 1;
                    self.push(-(f32::from(b0) - 251.0) * 256.0 - f32::from(b1) - 108.0)?;
                }
                28 => {
                    let v = u16_at(code, o)? as i16;
                    o += 2;
                    self.push(f32::from(v))?;
                }
                255 => {
                    // 16.16 fixed point.
                    let v = u32_at(code, o)? as i32;
                    o += 4;
                    self.push(v as f32 / 65536.0)?;
                }

                // Hints: only counted, to know how long the masks are.
                1 | 3 | 18 | 23 => self.stems(), // hstem, vstem, hstemhm, vstemhm
                19 | 20 => {
                    // hintmask, cntrmask: arguments before the first are vstems.
                    self.stems();
                    o += self.stems.div_ceil(8);
                    if o > code.len() {
                        return None;
                    }
                }

                // Moves.
                21 => {
                    // rmoveto
                    self.drop_width(self.sp > 2);
                    if self.sp < 2 {
                        return None;
                    }
                    self.move_to(s(self, self.sp - 2), s(self, self.sp - 1));
                    self.sp = 0;
                }
                22 | 4 => {
                    // hmoveto, vmoveto
                    self.drop_width(self.sp > 1);
                    if self.sp < 1 {
                        return None;
                    }
                    let v = s(self, self.sp - 1);
                    if b0 == 22 {
                        self.move_to(v, 0.0)
                    } else {
                        self.move_to(0.0, v)
                    }
                    self.sp = 0;
                }

                // Lines.
                5 => {
                    // rlineto: {dx dy}+
                    if self.sp < 2 {
                        return None;
                    }
                    let mut i = 0;
                    while i + 1 < self.sp {
                        self.line_to(s(self, i), s(self, i + 1))?;
                        i += 2;
                    }
                    self.sp = 0;
                }
                6 | 7 => {
                    // hlineto, vlineto: alternating horizontal and vertical lines.
                    if self.sp < 1 {
                        return None;
                    }
                    let mut horizontal = b0 == 6;
                    for i in 0..self.sp {
                        let v = s(self, i);
                        if horizontal {
                            self.line_to(v, 0.0)?
                        } else {
                            self.line_to(0.0, v)?
                        }
                        horizontal = !horizontal;
                    }
                    self.sp = 0;
                }

                // Curves.
                8 => {
                    // rrcurveto: {dxa dya dxb dyb dxc dyc}+
                    if self.sp < 6 {
                        return None;
                    }
                    let mut i = 0;
                    while i + 5 < self.sp {
                        self.curve_to(self.six(i))?;
                        i += 6;
                    }
                    self.sp = 0;
                }
                26 | 27 => {
                    // vvcurveto: dx1? {dya dxb dyb dyc}+, hhcurveto: dy1? {dxa dxb dyb dxc}+
                    if self.sp < 4 {
                        return None;
                    }
                    let mut i = 0;
                    let mut f = 0.0;
                    if self.sp % 2 == 1 {
                        f = s(self, 0);
                        i = 1;
                    }
                    while i + 3 < self.sp {
                        let (a, b, c, d) = (s(self, i), s(self, i + 1), s(self, i + 2), s(self, i + 3));
                        if b0 == 27 {
                            self.curve_to([a, f, b, c, d, 0.0])?;
                        } else {
                            self.curve_to([f, a, b, c, 0.0, d])?;
                        }
                        f = 0.0;
                        i += 4;
                    }
                    self.sp = 0;
                }
                30 | 31 => {
                    // vhcurveto, hvcurveto: curves that start vertical and end
                    // horizontal, or the other way, alternating; the last may end
                    // with one more delta.
                    if self.sp < 4 {
                        return None;
                    }
                    let mut vertical = b0 == 30;
                    let mut i = 0;
                    while i + 3 < self.sp {
                        let (a, b, c, d) = (s(self, i), s(self, i + 1), s(self, i + 2), s(self, i + 3));
                        let last = if self.sp - i == 5 { s(self, i + 4) } else { 0.0 };
                        if vertical {
                            self.curve_to([0.0, a, b, c, d, last])?;
                        } else {
                            self.curve_to([a, 0.0, b, c, last, d])?;
                        }
                        vertical = !vertical;
                        i += 4;
                    }
                    self.sp = 0;
                }
                24 => {
                    // rcurveline: {dxa dya dxb dyb dxc dyc}+ dxd dyd
                    if self.sp < 8 {
                        return None;
                    }
                    let mut i = 0;
                    while i + 5 < self.sp - 2 {
                        self.curve_to(self.six(i))?;
                        i += 6;
                    }
                    if i + 1 >= self.sp {
                        return None;
                    }
                    self.line_to(s(self, i), s(self, i + 1))?;
                    self.sp = 0;
                }
                25 => {
                    // rlinecurve: {dxa dya}+ dxb dyb dxc dyc dxd dyd
                    if self.sp < 8 {
                        return None;
                    }
                    let mut i = 0;
                    while i + 1 < self.sp - 6 {
                        self.line_to(s(self, i), s(self, i + 1))?;
                        i += 2;
                    }
                    if i + 5 >= self.sp {
                        return None;
                    }
                    self.curve_to(self.six(i))?;
                    self.sp = 0;
                }

                // Subroutines.
                10 | 29 => {
                    // callsubr, callgsubr
                    if self.sp < 1 || depth >= MAX_SUBR_DEPTH {
                        return None;
                    }
                    self.sp -= 1;
                    let index = if b0 == 10 { self.local? } else { self.global };
                    let n = (s(self, self.sp) as i32).saturating_add(subr_bias(index.len()));
                    let subr = index.get(self.cff, u32::try_from(n).ok()?)?;
                    if let Flow::End = self.run(subr, depth + 1)? {
                        return Some(Flow::End);
                    }
                }
                11 => return Some(Flow::Return),
                14 => {
                    // endchar. Four more arguments are the deprecated `seac`
                    // (an accented character from two glyphs of the standard
                    // encoding), which is not drawn.
                    self.drop_width(self.sp == 1 || self.sp == 5);
                    self.close();
                    self.sp = 0;
                    return Some(Flow::End);
                }

                12 => {
                    let b1 = u8_at(code, o)?;
                    o += 1;
                    self.flex(b1)?;
                    self.sp = 0;
                }

                // 0, 2, 9, 13, 15, 16, 17: reserved.
                _ => return None,
            }
        }
        Some(Flow::Return)
    }

    /// Six stack values from `i`.
    fn six(&self, i: usize) -> [f32; 6] {
        let mut d = [0.0; 6];
        d.copy_from_slice(&self.stack[i..i + 6]);
        d
    }

    /// The two-byte operators: the flex forms, each drawn as two curves, and the
    /// deprecated `dotsection`, which does nothing. Other two-byte operators (the
    /// arithmetic and storage operators of Type 2, which fonts hardly use) are
    /// refused.
    fn flex(&mut self, b1: u8) -> Option<()> {
        let s = &self.stack;
        match (b1, self.sp) {
            // flex: dx1 dy1 dx2 dy2 dx3 dy3 dx4 dy4 dx5 dy5 dx6 dy6 fd
            (35, 13) => {
                let (a, b) = (self.six(0), self.six(6));
                self.curve_to(a)?;
                self.curve_to(b)
            }
            // hflex: dx1 dx2 dy2 dx3 dx4 dx5 dx6
            (34, 7) => {
                let a = [s[0], 0.0, s[1], s[2], s[3], 0.0];
                let b = [s[4], 0.0, s[5], -s[2], s[6], 0.0];
                self.curve_to(a)?;
                self.curve_to(b)
            }
            // hflex1: dx1 dy1 dx2 dy2 dx3 dx4 dx5 dy5 dx6
            (36, 9) => {
                let a = [s[0], s[1], s[2], s[3], s[4], 0.0];
                let b = [s[5], 0.0, s[6], s[7], s[8], -(s[1] + s[3] + s[7])];
                self.curve_to(a)?;
                self.curve_to(b)
            }
            // flex1: dx1 dy1 dx2 dy2 dx3 dy3 dx4 dy4 dx5 dy5 d6. The last point
            // moves by d6 along the axis the curve went further on, and comes back
            // to the start's level on the other.
            // dotsection: deprecated, and to be ignored (TN #5177, appendix B).
            (0, _) => Some(()),
            (37, 11) => {
                let dx = s[0] + s[2] + s[4] + s[6] + s[8];
                let dy = s[1] + s[3] + s[5] + s[7] + s[9];
                let (dx6, dy6) =
                    if turbo_ferret::math::abs(dx) > turbo_ferret::math::abs(dy) { (s[10], -dy) } else { (-dx, s[10]) };
                let a = [s[0], s[1], s[2], s[3], s[4], s[5]];
                let b = [s[6], s[7], s[8], s[9], dx6, dy6];
                self.curve_to(a)?;
                self.curve_to(b)
            }
            _ => None,
        }
    }
}
