//! What a font says about itself: the `OS/2` table (weight, style bits, typographic
//! line metrics), the `post` table (underline, fixed pitch, italic angle) and the
//! `name` table (family and style names).
//!
//! The formats are described in Microsoft's OpenType specification and Apple's
//! TrueType Reference Manual. Every read is bounds checked; a missing or short
//! table gives `None`.

use alloc::string::String;

use crate::font::{Font, Table, u16_at, u32_at};

/// What the `OS/2` table says. The fields of later versions are `None` in tables
/// too short for them (Apple's version 0 ends before the typographic metrics).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Os2 {
    pub version: u16,
    /// xAvgCharWidth: the average advance, in font units.
    pub x_avg_char_width: i16,
    /// usWeightClass: 100 to 900; 400 is regular, 700 bold.
    pub weight_class: u16,
    /// usWidthClass: 1 (ultra-condensed) to 9 (ultra-expanded); 5 is normal.
    pub width_class: u16,
    /// fsSelection: see [`is_italic`](Self::is_italic) and the others.
    pub fs_selection: u16,
    pub strikeout_size: i16,
    pub strikeout_position: i16,
    /// sTypoAscender, sTypoDescender (negative below the baseline), sTypoLineGap.
    pub typo_ascender: Option<i16>,
    pub typo_descender: Option<i16>,
    pub typo_line_gap: Option<i16>,
    /// usWinAscent, usWinDescent (both positive).
    pub win_ascent: Option<u16>,
    pub win_descent: Option<u16>,
    /// sxHeight, sCapHeight (version 2 and later).
    pub x_height: Option<i16>,
    pub cap_height: Option<i16>,
}

impl Os2 {
    /// fsSelection bit 0.
    pub fn is_italic(&self) -> bool {
        self.fs_selection & 1 != 0
    }

    /// fsSelection bit 5.
    pub fn is_bold(&self) -> bool {
        self.fs_selection & (1 << 5) != 0
    }

    /// fsSelection bit 6.
    pub fn is_regular(&self) -> bool {
        self.fs_selection & (1 << 6) != 0
    }

    /// fsSelection bit 7 (USE_TYPO_METRICS): the line metrics to use are the
    /// typographic ones, not `hhea`'s.
    pub fn use_typo_metrics(&self) -> bool {
        self.fs_selection & (1 << 7) != 0
    }

    /// fsSelection bit 9 (version 4 and later).
    pub fn is_oblique(&self) -> bool {
        self.fs_selection & (1 << 9) != 0
    }
}

/// What the `post` table says.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Post {
    /// In degrees, counter-clockwise from the vertical (negative for a font that
    /// leans right).
    pub italic_angle: f32,
    /// The top of the underline, in font units above the baseline (usually negative).
    pub underline_position: i16,
    pub underline_thickness: i16,
    /// The font is monospaced.
    pub is_fixed_pitch: bool,
}

/// The tables read here, located when the font is parsed.
#[derive(Copy, Clone, Debug, Default)]
pub(crate) struct InfoTables {
    pub(crate) os2: Option<Table>,
    pub(crate) post: Option<Table>,
    pub(crate) name: Option<Table>,
    /// `head`'s macStyle.
    pub(crate) mac_style: u16,
}

/// Name ids: family, subfamily (style), typographic family and subfamily.
pub mod name_id {
    pub const COPYRIGHT: u16 = 0;
    pub const FAMILY: u16 = 1;
    pub const SUBFAMILY: u16 = 2;
    pub const UNIQUE_ID: u16 = 3;
    pub const FULL_NAME: u16 = 4;
    pub const VERSION: u16 = 5;
    pub const POSTSCRIPT_NAME: u16 = 6;
    pub const TYPOGRAPHIC_FAMILY: u16 = 16;
    pub const TYPOGRAPHIC_SUBFAMILY: u16 = 17;
}

/// The characters 0x80 to 0xFF of Mac Roman (below 0x80 it is ASCII).
const MAC_ROMAN: [char; 128] = [
    '\u{00C4}', '\u{00C5}', '\u{00C7}', '\u{00C9}', '\u{00D1}', '\u{00D6}', '\u{00DC}', '\u{00E1}', '\u{00E0}',
    '\u{00E2}', '\u{00E4}', '\u{00E3}', '\u{00E5}', '\u{00E7}', '\u{00E9}', '\u{00E8}', '\u{00EA}', '\u{00EB}',
    '\u{00ED}', '\u{00EC}', '\u{00EE}', '\u{00EF}', '\u{00F1}', '\u{00F3}', '\u{00F2}', '\u{00F4}', '\u{00F6}',
    '\u{00F5}', '\u{00FA}', '\u{00F9}', '\u{00FB}', '\u{00FC}', '\u{2020}', '\u{00B0}', '\u{00A2}', '\u{00A3}',
    '\u{00A7}', '\u{2022}', '\u{00B6}', '\u{00DF}', '\u{00AE}', '\u{00A9}', '\u{2122}', '\u{00B4}', '\u{00A8}',
    '\u{2260}', '\u{00C6}', '\u{00D8}', '\u{221E}', '\u{00B1}', '\u{2264}', '\u{2265}', '\u{00A5}', '\u{00B5}',
    '\u{2202}', '\u{2211}', '\u{220F}', '\u{03C0}', '\u{222B}', '\u{00AA}', '\u{00BA}', '\u{03A9}', '\u{00E6}',
    '\u{00F8}', '\u{00BF}', '\u{00A1}', '\u{00AC}', '\u{221A}', '\u{0192}', '\u{2248}', '\u{2206}', '\u{00AB}',
    '\u{00BB}', '\u{2026}', '\u{00A0}', '\u{00C0}', '\u{00C3}', '\u{00D5}', '\u{0152}', '\u{0153}', '\u{2013}',
    '\u{2014}', '\u{201C}', '\u{201D}', '\u{2018}', '\u{2019}', '\u{00F7}', '\u{25CA}', '\u{00FF}', '\u{0178}',
    '\u{2044}', '\u{20AC}', '\u{2039}', '\u{203A}', '\u{FB01}', '\u{FB02}', '\u{2021}', '\u{00B7}', '\u{201A}',
    '\u{201E}', '\u{2030}', '\u{00C2}', '\u{00CA}', '\u{00C1}', '\u{00CB}', '\u{00C8}', '\u{00CD}', '\u{00CE}',
    '\u{00CF}', '\u{00CC}', '\u{00D3}', '\u{00D4}', '\u{F8FF}', '\u{00D2}', '\u{00DA}', '\u{00DB}', '\u{00D9}',
    '\u{0131}', '\u{02C6}', '\u{02DC}', '\u{00AF}', '\u{02D8}', '\u{02D9}', '\u{02DA}', '\u{00B8}', '\u{02DD}',
    '\u{02DB}', '\u{02C7}',
];

/// Most name records looked at.
const MAX_NAME_RECORDS: usize = 4096;

fn slice(d: &[u8], t: Table) -> &[u8] {
    d.get(t.offset..t.offset.saturating_add(t.len)).unwrap_or(&[])
}

fn i16_at(d: &[u8], o: usize) -> Option<i16> {
    u16_at(d, o).map(|v| v as i16)
}

impl Font {
    /// The `OS/2` table, if the font has one of at least version 0's 68 bytes.
    pub fn os2(&self) -> Option<Os2> {
        let t = slice(self.data(), self.info_tables().os2?);
        if t.len() < 68 {
            return None;
        }
        let long = t.len() >= 78;
        let v2 = long && t.len() >= 96 && u16_at(t, 0)? >= 2;
        Some(Os2 {
            version: u16_at(t, 0)?,
            x_avg_char_width: i16_at(t, 2)?,
            weight_class: u16_at(t, 4)?,
            width_class: u16_at(t, 6)?,
            strikeout_size: i16_at(t, 26)?,
            strikeout_position: i16_at(t, 28)?,
            fs_selection: u16_at(t, 62)?,
            typo_ascender: long.then(|| i16_at(t, 68)).flatten(),
            typo_descender: long.then(|| i16_at(t, 70)).flatten(),
            typo_line_gap: long.then(|| i16_at(t, 72)).flatten(),
            win_ascent: long.then(|| u16_at(t, 74)).flatten(),
            win_descent: long.then(|| u16_at(t, 76)).flatten(),
            x_height: v2.then(|| i16_at(t, 86)).flatten(),
            cap_height: v2.then(|| i16_at(t, 88)).flatten(),
        })
    }

    /// The `post` table's header, if the font has one.
    pub fn post(&self) -> Option<Post> {
        let t = slice(self.data(), self.info_tables().post?);
        if t.len() < 16 {
            return None;
        }
        Some(Post {
            italic_angle: u32_at(t, 4)? as i32 as f32 / 65536.0,
            underline_position: i16_at(t, 8)?,
            underline_thickness: i16_at(t, 10)?,
            is_fixed_pitch: u32_at(t, 12)? != 0,
        })
    }

    /// `head`'s macStyle: bit 0 bold, bit 1 italic.
    pub fn mac_style(&self) -> u16 {
        self.info_tables().mac_style
    }

    /// The string of name `id` (see [`name_id`]), from the best record the
    /// `name` table has for it: English first on any platform, so a font can be
    /// named in a configuration written in English. Windows Unicode in American
    /// English, then in another English, then the Unicode platform (no language),
    /// then Mac Roman in English, then Windows Unicode in other languages, then
    /// Mac Roman in others. Records in other encodings are skipped. (Some Apple
    /// fonts, Al Tarikh and Al Nile, have their Windows names in Arabic only.)
    pub fn name(&self, id: u16) -> Option<String> {
        let t = slice(self.data(), self.info_tables().name?);
        let count = usize::from(u16_at(t, 2)?).min(MAX_NAME_RECORDS);
        let strings = usize::from(u16_at(t, 4)?);
        let mut best: Option<(u8, &[u8], bool)> = None;
        for i in 0..count {
            let rec = 6 + i * 12;
            if u16_at(t, rec + 6)? != id {
                continue;
            }
            let (platform, encoding, language) = (u16_at(t, rec)?, u16_at(t, rec + 2)?, u16_at(t, rec + 4)?);
            let (score, utf16) = match (platform, encoding) {
                // Windows language ids: the low ten bits are the language, 0x09
                // English. From 0x8000 they name the table's language tags.
                (3, 1 | 10) if language == 0x409 => (7, true),
                (3, 1 | 10) if language < 0x8000 && language & 0x3ff == 0x09 => (6, true),
                (0, _) => (5, true),
                (1, 0) if language == 0 => (4, false),
                (3, 1 | 10) => (3, true),
                (1, 0) => (2, false),
                _ => continue,
            };
            let len = usize::from(u16_at(t, rec + 8)?);
            let at = strings.checked_add(usize::from(u16_at(t, rec + 10)?))?;
            let Some(bytes) = t.get(at..at.saturating_add(len)) else { continue };
            if best.is_none_or(|(s, _, _)| score > s) {
                best = Some((score, bytes, utf16));
            }
        }
        let (_, bytes, utf16) = best?;
        Some(if utf16 {
            let units = bytes.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]]));
            char::decode_utf16(units).map(|r| r.unwrap_or(char::REPLACEMENT_CHARACTER)).collect()
        } else {
            bytes.iter().map(|&b| if b < 0x80 { char::from(b) } else { MAC_ROMAN[usize::from(b - 0x80)] }).collect()
        })
    }

    /// The family name: the typographic family (name 16) if there is one, else the
    /// family (name 1). Fonts with more than the four classic styles put the family
    /// in 16 and something like "Source Code Pro Semibold" in 1.
    pub fn family_name(&self) -> Option<String> {
        self.name(name_id::TYPOGRAPHIC_FAMILY).or_else(|| self.name(name_id::FAMILY))
    }

    /// The style name: the typographic subfamily (name 17) if there is one, else
    /// the subfamily (name 2), such as "Regular", "Bold Italic" or "Book".
    pub fn subfamily_name(&self) -> Option<String> {
        self.name(name_id::TYPOGRAPHIC_SUBFAMILY).or_else(|| self.name(name_id::SUBFAMILY))
    }
}
