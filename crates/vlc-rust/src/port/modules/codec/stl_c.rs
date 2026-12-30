//! Pure-Rust port of `videolan/vlc` `modules/codec/stl.c` (EBU STL subtitles decoder).
//!
//! Upstream provenance:
//! - Source: `modules/codec/stl.c` (Copyright (C) 2010 Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// FourCC for EBU STL subtitles (`VLC_FOURCC('S','T','L',' ')`).
pub const VLC_CODEC_EBU_STL: VlcFourcc = VlcFourcc::from_bytes(*b"STL ");

/// Frame/block flags matching `vlc_frame.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// EBU STL GSI header block size in bytes.
pub const GSI_BLOCK_SIZE: usize = 1024;

/// Maximum subtitle group number (inclusive, 0..=255).
pub const STL_GROUPS_MAX: usize = 255;

/// EBU STL Text and Timing Information (TTI) sizes.
pub const STL_TEXTFIELD_SIZE: usize = 112;
pub const STL_TTI_HEADER_SIZE: usize = 16;
pub const STL_TTI_SIZE: usize = STL_TTI_HEADER_SIZE + STL_TEXTFIELD_SIZE;

/// EBU STL text field control and character range constants.
pub const STL_TF_TELETEXT_FIRST: u8 = 0x00;
pub const STL_TF_TELETEXT_LAST: u8 = 0x1f;
pub const STL_TF_CHARCODE1_FIRST: u8 = 0x20;
pub const STL_TF_CHARCODE1_LAST: u8 = 0x7f;
pub const STL_TF_ITALICS_ON: u8 = 0x80;
pub const STL_TF_ITALICS_OFF: u8 = 0x81;
pub const STL_TF_UNDERLINE_ON: u8 = 0x82;
pub const STL_TF_UNDERLINE_OFF: u8 = 0x83;
pub const STL_TF_BOXING_ON: u8 = 0x84;
pub const STL_TF_BOXING_OFF: u8 = 0x85;
pub const STL_TF_LINEBREAK: u8 = 0x8a;
pub const STL_TF_END_FILL: u8 = 0x8f;
pub const STL_TF_CHARCODE2_FIRST: u8 = 0xa1;

/// Text style constants matching `include/vlc_text_style.h`.
pub const STYLE_ALPHA_OPAQUE: u8 = 0xff;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;

pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;

pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// Subpicture alignment flags matching `include/vlc_subpicture.h`.
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;

/// EBU STL Code Page / Character Code Table (`cct_number_value_t`).
#[repr(u16)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub enum CctNumberValue {
    Iso6937_2 = 0x3030,
    Iso8859_5 = 0x3031,
    Iso8859_6 = 0x3032,
    Iso8859_7 = 0x3033,
    Iso8859_8 = 0x3034,
}

pub const CCT_BEGIN: u16 = CctNumberValue::Iso6937_2 as u16;
pub const CCT_END: u16 = CctNumberValue::Iso8859_8 as u16;

impl CctNumberValue {
    /// Converts a raw 16-bit CCT code from the GSI header into `CctNumberValue`.
    pub const fn from_u16(raw: u16) -> Option<Self> {
        match raw {
            0x3030 => Some(Self::Iso6937_2),
            0x3031 => Some(Self::Iso8859_5),
            0x3032 => Some(Self::Iso8859_6),
            0x3033 => Some(Self::Iso8859_7),
            0x3034 => Some(Self::Iso8859_8),
            _ => None,
        }
    }

    /// Returns the VLC iconv/charset identifier string (`cct_nums`).
    pub const fn charset_str(self) -> &'static str {
        CCT_NUMS[(self as u16 - CCT_BEGIN) as usize].str_name
    }

    /// Looks up a `CctNumberValue` from a charset identifier string.
    pub fn from_charset_str(charset: &str) -> Option<Self> {
        CCT_NUMS
            .iter()
            .find(|entry| entry.str_name == charset)
            .map(|entry| entry.value)
    }
}

/// Entry mapping `CctNumberValue` to its charset string (`cct_number_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CctNumber {
    pub value: CctNumberValue,
    pub str_name: &'static str,
}

pub const CCT_NUMS: [CctNumber; 5] = [
    CctNumber {
        value: CctNumberValue::Iso6937_2,
        str_name: "ISO_6937-2",
    },
    CctNumber {
        value: CctNumberValue::Iso8859_5,
        str_name: "ISO_8859-5",
    },
    CctNumber {
        value: CctNumberValue::Iso8859_6,
        str_name: "ISO_8859-6",
    },
    CctNumber {
        value: CctNumberValue::Iso8859_7,
        str_name: "ISO_8859-7",
    },
    CctNumber {
        value: CctNumberValue::Iso8859_8,
        str_name: "ISO_8859-8",
    },
];

/// Text formatting style (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            features: STYLE_NO_DEFAULTS,
            style_flags: 0,
            font_relsize: 0.0,
            font_size: 0,
            font_color: 0,
            font_alpha: STYLE_ALPHA_TRANSPARENT,
            background_color: 0,
            background_alpha: STYLE_ALPHA_TRANSPARENT,
        }
    }
}

/// Styled text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
}

/// Subtitle region updater payload (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct SubtextUpdaterRegion {
    pub segments: Vec<TextSegment>,
    pub b_absolute: bool,
    pub b_in_window: bool,
    pub align: i32,
    pub inner_align: i32,
}

impl Default for SubtextUpdaterRegion {
    fn default() -> Self {
        Self {
            segments: Vec::new(),
            b_absolute: false,
            b_in_window: false,
            align: SUBPICTURE_ALIGN_BOTTOM,
            inner_align: 0,
        }
    }
}

/// Subtitle updater state (`subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubtextUpdaterSys {
    pub region: SubtextUpdaterRegion,
}

/// Decoded EBU STL subpicture (`subpicture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct StlSubpicture {
    pub updater: SubtextUpdaterSys,
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
}

impl Default for StlSubpicture {
    fn default() -> Self {
        Self {
            updater: SubtextUpdaterSys::default(),
            start: VLC_TICK_INVALID,
            stop: VLC_TICK_INVALID,
            ephemer: false,
        }
    }
}

/// Subtitle group accumulator (`stl_sg_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct StlSg {
    pub accumulating: bool,
    pub justify: u8,
    pub start: VlcTick,
    pub end: VlcTick,
    pub style: Option<TextStyle>,
    pub segments: Vec<TextSegment>,
}

impl Default for StlSg {
    fn default() -> Self {
        Self {
            accumulating: false,
            justify: 0,
            start: VLC_TICK_INVALID,
            end: VLC_TICK_INVALID,
            style: None,
            segments: Vec::new(),
        }
    }
}

/// EBU STL decoder state (`decoder_sys_t`).
#[derive(Debug, Clone)]
pub struct StlDecoder {
    pub groups: Vec<StlSg>,
    pub cct: CctNumberValue,
    pub fps: u8,
}

/// Creates the default group style (`CreateGroupStyle`).
pub fn create_group_style() -> TextStyle {
    TextStyle {
        features: STYLE_HAS_FLAGS | STYLE_HAS_BACKGROUND_ALPHA | STYLE_HAS_BACKGROUND_COLOR,
        // Teletext needs default background to black
        background_alpha: STYLE_ALPHA_OPAQUE,
        background_color: 0x000000,
        font_size: 0,
        font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
        ..TextStyle::default()
    }
}

/// Decodes EBU STL character bytes from one of the 5 supported CCTs into UTF-8.
pub fn from_charset(charset: &str, input: &[u8]) -> String {
    match CctNumberValue::from_charset_str(charset) {
        Some(CctNumberValue::Iso6937_2) => decode_iso_6937_2(input),
        Some(CctNumberValue::Iso8859_5) => decode_iso_8859_5(input),
        Some(CctNumberValue::Iso8859_6) => decode_iso_8859_6(input),
        Some(CctNumberValue::Iso8859_7) => decode_iso_8859_7(input),
        Some(CctNumberValue::Iso8859_8) => decode_iso_8859_8(input),
        None => input
            .iter()
            .map(|&b| if b < 0x80 { b as char } else { '\u{FFFD}' })
            .collect(),
    }
}

fn decode_iso_6937_2(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len());
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if (0xC1..=0xCF).contains(&b) && !matches!(b, 0xC9 | 0xCC) {
            if i + 1 < input.len() {
                let base = input[i + 1];
                if let Some(composed) = compose_iso_6937_2(b, base) {
                    out.push(composed);
                    i += 2;
                    continue;
                }
                if let Some(comb) = combining_iso_6937_2(b) {
                    if let Some(base_ch) = single_iso_6937_2(base) {
                        out.push(base_ch);
                        out.push(comb);
                        i += 2;
                        continue;
                    }
                }
            }
            i += 1;
            continue;
        }
        if let Some(ch) = single_iso_6937_2(b) {
            out.push(ch);
        }
        i += 1;
    }
    out
}

const fn combining_iso_6937_2(diacritic: u8) -> Option<char> {
    match diacritic {
        0xC1 => Some('\u{0300}'), // grave
        0xC2 => Some('\u{0301}'), // acute
        0xC3 => Some('\u{0302}'), // circumflex
        0xC4 => Some('\u{0303}'), // tilde
        0xC5 => Some('\u{0304}'), // macron
        0xC6 => Some('\u{0306}'), // breve
        0xC7 => Some('\u{0307}'), // dot above
        0xC8 => Some('\u{0308}'), // diaeresis
        0xCA => Some('\u{030A}'), // ring above
        0xCB => Some('\u{0327}'), // cedilla
        0xCD => Some('\u{030B}'), // double acute
        0xCE => Some('\u{0328}'), // ogonek
        0xCF => Some('\u{030C}'), // caron
        _ => None,
    }
}

const fn compose_iso_6937_2(diacritic: u8, base: u8) -> Option<char> {
    match (diacritic, base) {
        // Grave (0xC1)
        (0xC1, b'A') => Some('À'),
        (0xC1, b'E') => Some('È'),
        (0xC1, b'I') => Some('Ì'),
        (0xC1, b'O') => Some('Ò'),
        (0xC1, b'U') => Some('Ù'),
        (0xC1, b'a') => Some('à'),
        (0xC1, b'e') => Some('è'),
        (0xC1, b'i') => Some('ì'),
        (0xC1, b'o') => Some('ò'),
        (0xC1, b'u') => Some('ù'),
        // Acute (0xC2)
        (0xC2, b'A') => Some('Á'),
        (0xC2, b'C') => Some('Ć'),
        (0xC2, b'E') => Some('É'),
        (0xC2, b'I') => Some('Í'),
        (0xC2, b'L') => Some('Ĺ'),
        (0xC2, b'N') => Some('Ń'),
        (0xC2, b'O') => Some('Ó'),
        (0xC2, b'R') => Some('Ŕ'),
        (0xC2, b'S') => Some('Ś'),
        (0xC2, b'U') => Some('Ú'),
        (0xC2, b'Y') => Some('Ý'),
        (0xC2, b'Z') => Some('Ź'),
        (0xC2, b'a') => Some('á'),
        (0xC2, b'c') => Some('ć'),
        (0xC2, b'e') => Some('é'),
        (0xC2, b'i') => Some('í'),
        (0xC2, b'l') => Some('ĺ'),
        (0xC2, b'n') => Some('ń'),
        (0xC2, b'o') => Some('ó'),
        (0xC2, b'r') => Some('ŕ'),
        (0xC2, b's') => Some('ś'),
        (0xC2, b'u') => Some('ú'),
        (0xC2, b'y') => Some('ý'),
        (0xC2, b'z') => Some('ź'),
        // Circumflex (0xC3)
        (0xC3, b'A') => Some('Â'),
        (0xC3, b'C') => Some('Ĉ'),
        (0xC3, b'E') => Some('Ê'),
        (0xC3, b'G') => Some('Ĝ'),
        (0xC3, b'H') => Some('Ĥ'),
        (0xC3, b'I') => Some('Î'),
        (0xC3, b'J') => Some('Ĵ'),
        (0xC3, b'O') => Some('Ô'),
        (0xC3, b'S') => Some('Ŝ'),
        (0xC3, b'U') => Some('Û'),
        (0xC3, b'W') => Some('Ŵ'),
        (0xC3, b'Y') => Some('Ŷ'),
        (0xC3, b'a') => Some('â'),
        (0xC3, b'c') => Some('ĉ'),
        (0xC3, b'e') => Some('ê'),
        (0xC3, b'g') => Some('ĝ'),
        (0xC3, b'h') => Some('ĥ'),
        (0xC3, b'i') => Some('î'),
        (0xC3, b'j') => Some('ĵ'),
        (0xC3, b'o') => Some('ô'),
        (0xC3, b's') => Some('ŝ'),
        (0xC3, b'u') => Some('û'),
        (0xC3, b'w') => Some('ŵ'),
        (0xC3, b'y') => Some('ŷ'),
        // Tilde (0xC4)
        (0xC4, b'A') => Some('Ã'),
        (0xC4, b'I') => Some('Ĩ'),
        (0xC4, b'N') => Some('Ñ'),
        (0xC4, b'O') => Some('Õ'),
        (0xC4, b'U') => Some('Ũ'),
        (0xC4, b'a') => Some('ã'),
        (0xC4, b'i') => Some('ĩ'),
        (0xC4, b'n') => Some('ñ'),
        (0xC4, b'o') => Some('õ'),
        (0xC4, b'u') => Some('ũ'),
        // Macron (0xC5)
        (0xC5, b'A') => Some('Ā'),
        (0xC5, b'E') => Some('Ē'),
        (0xC5, b'I') => Some('Ī'),
        (0xC5, b'O') => Some('Ō'),
        (0xC5, b'U') => Some('Ū'),
        (0xC5, b'a') => Some('ā'),
        (0xC5, b'e') => Some('ē'),
        (0xC5, b'i') => Some('ī'),
        (0xC5, b'o') => Some('ō'),
        (0xC5, b'u') => Some('ū'),
        // Breve (0xC6)
        (0xC6, b'A') => Some('Ă'),
        (0xC6, b'G') => Some('Ğ'),
        (0xC6, b'U') => Some('Ŭ'),
        (0xC6, b'a') => Some('ă'),
        (0xC6, b'g') => Some('ğ'),
        (0xC6, b'u') => Some('ŭ'),
        // Dot above (0xC7)
        (0xC7, b'C') => Some('Ċ'),
        (0xC7, b'E') => Some('Ė'),
        (0xC7, b'G') => Some('Ġ'),
        (0xC7, b'I') => Some('İ'),
        (0xC7, b'Z') => Some('Ż'),
        (0xC7, b'c') => Some('ċ'),
        (0xC7, b'e') => Some('ė'),
        (0xC7, b'g') => Some('ġ'),
        (0xC7, b'z') => Some('ż'),
        // Diaeresis (0xC8)
        (0xC8, b'A') => Some('Ä'),
        (0xC8, b'E') => Some('Ë'),
        (0xC8, b'I') => Some('Ï'),
        (0xC8, b'O') => Some('Ö'),
        (0xC8, b'U') => Some('Ü'),
        (0xC8, b'Y') => Some('Ÿ'),
        (0xC8, b'a') => Some('ä'),
        (0xC8, b'e') => Some('ë'),
        (0xC8, b'i') => Some('ï'),
        (0xC8, b'o') => Some('ö'),
        (0xC8, b'u') => Some('ü'),
        (0xC8, b'y') => Some('ÿ'),
        // Ring above (0xCA)
        (0xCA, b'A') => Some('Å'),
        (0xCA, b'U') => Some('Ů'),
        (0xCA, b'a') => Some('å'),
        (0xCA, b'u') => Some('ů'),
        // Cedilla (0xCB)
        (0xCB, b'C') => Some('Ç'),
        (0xCB, b'G') => Some('Ģ'),
        (0xCB, b'K') => Some('Ķ'),
        (0xCB, b'L') => Some('Ļ'),
        (0xCB, b'N') => Some('Ņ'),
        (0xCB, b'R') => Some('Ŗ'),
        (0xCB, b'S') => Some('Ş'),
        (0xCB, b'T') => Some('Ţ'),
        (0xCB, b'c') => Some('ç'),
        (0xCB, b'g') => Some('ģ'),
        (0xCB, b'k') => Some('ķ'),
        (0xCB, b'l') => Some('ļ'),
        (0xCB, b'n') => Some('ņ'),
        (0xCB, b'r') => Some('ŗ'),
        (0xCB, b's') => Some('ş'),
        (0xCB, b't') => Some('ţ'),
        // Double acute (0xCD)
        (0xCD, b'O') => Some('Ő'),
        (0xCD, b'U') => Some('Ű'),
        (0xCD, b'o') => Some('ő'),
        (0xCD, b'u') => Some('ű'),
        // Ogonek (0xCE)
        (0xCE, b'A') => Some('Ą'),
        (0xCE, b'E') => Some('Ę'),
        (0xCE, b'I') => Some('Į'),
        (0xCE, b'U') => Some('Ų'),
        (0xCE, b'a') => Some('ą'),
        (0xCE, b'e') => Some('ę'),
        (0xCE, b'i') => Some('į'),
        (0xCE, b'u') => Some('ų'),
        // Caron (0xCF)
        (0xCF, b'C') => Some('Č'),
        (0xCF, b'D') => Some('Ď'),
        (0xCF, b'E') => Some('Ě'),
        (0xCF, b'L') => Some('Ľ'),
        (0xCF, b'N') => Some('Ň'),
        (0xCF, b'R') => Some('Ř'),
        (0xCF, b'S') => Some('Š'),
        (0xCF, b'T') => Some('Ť'),
        (0xCF, b'Z') => Some('Ž'),
        (0xCF, b'c') => Some('č'),
        (0xCF, b'd') => Some('ď'),
        (0xCF, b'e') => Some('ě'),
        (0xCF, b'l') => Some('ľ'),
        (0xCF, b'n') => Some('ň'),
        (0xCF, b'r') => Some('ř'),
        (0xCF, b's') => Some('š'),
        (0xCF, b't') => Some('ť'),
        (0xCF, b'z') => Some('ž'),
        _ => None,
    }
}

const fn single_iso_6937_2(b: u8) -> Option<char> {
    match b {
        0x0A => Some('\n'),
        0x24 => Some('¤'),
        0x20..=0x7E => Some(b as char),
        0xA0 => Some('\u{00A0}'),
        0xA1 => Some('¡'),
        0xA2 => Some('¢'),
        0xA3 => Some('£'),
        0xA4 => Some('$'),
        0xA5 => Some('¥'),
        0xA7 => Some('§'),
        0xA8 => Some('¤'),
        0xA9 => Some('‘'),
        0xAA => Some('“'),
        0xAB => Some('«'),
        0xAC => Some('←'),
        0xAD => Some('↑'),
        0xAE => Some('→'),
        0xAF => Some('↓'),
        0xB0 => Some('°'),
        0xB1 => Some('±'),
        0xB2 => Some('²'),
        0xB3 => Some('³'),
        0xB4 => Some('×'),
        0xB5 => Some('µ'),
        0xB6 => Some('¶'),
        0xB7 => Some('·'),
        0xB8 => Some('÷'),
        0xB9 => Some('’'),
        0xBA => Some('”'),
        0xBB => Some('»'),
        0xBC => Some('¼'),
        0xBD => Some('½'),
        0xBE => Some('¾'),
        0xBF => Some('¿'),
        0xD0 => Some('―'),
        0xD1 => Some('¹'),
        0xD2 => Some('®'),
        0xD3 => Some('©'),
        0xD4 => Some('™'),
        0xD5 => Some('♪'),
        0xD6 => Some('¬'),
        0xD7 => Some('¦'),
        0xDC => Some('⅛'),
        0xDD => Some('⅜'),
        0xDE => Some('⅝'),
        0xDF => Some('⅞'),
        0xE0 => Some('Ω'),
        0xE1 => Some('Æ'),
        0xE2 => Some('Đ'),
        0xE3 => Some('ª'),
        0xE4 => Some('Ħ'),
        0xE6 => Some('Ĳ'),
        0xE7 => Some('Ŀ'),
        0xE8 => Some('Ł'),
        0xE9 => Some('Ø'),
        0xEA => Some('Œ'),
        0xEB => Some('º'),
        0xEC => Some('Þ'),
        0xED => Some('Ŧ'),
        0xEE => Some('Ŋ'),
        0xEF => Some('ŉ'),
        0xF0 => Some('ĸ'),
        0xF1 => Some('æ'),
        0xF2 => Some('đ'),
        0xF3 => Some('ð'),
        0xF4 => Some('ħ'),
        0xF5 => Some('ı'),
        0xF6 => Some('ĳ'),
        0xF7 => Some('ŀ'),
        0xF8 => Some('ł'),
        0xF9 => Some('ø'),
        0xFA => Some('œ'),
        0xFB => Some('ß'),
        0xFC => Some('þ'),
        0xFD => Some('ŧ'),
        0xFE => Some('ŋ'),
        0xFF => Some('\u{00AD}'),
        _ => None,
    }
}

fn decode_iso_8859_5(input: &[u8]) -> String {
    input
        .iter()
        .filter_map(|&b| match b {
            0x0A => Some('\n'),
            0x20..=0x7E => Some(b as char),
            0xA0 => Some('\u{00A0}'),
            0xA1..=0xAC => char::from_u32(0x0401 + (b - 0xA1) as u32),
            0xAD => Some('\u{00AD}'),
            0xAE..=0xEF => char::from_u32(0x040E + (b - 0xAE) as u32),
            0xF0 => Some('№'),
            0xF1..=0xFC => char::from_u32(0x0451 + (b - 0xF1) as u32),
            0xFD => Some('§'),
            0xFE..=0xFF => char::from_u32(0x045E + (b - 0xFE) as u32),
            _ => None,
        })
        .collect()
}

fn decode_iso_8859_6(input: &[u8]) -> String {
    input
        .iter()
        .filter_map(|&b| match b {
            0x0A => Some('\n'),
            0x20..=0x7E => Some(b as char),
            0xA0 => Some('\u{00A0}'),
            0xA4 => Some('¤'),
            0xAC => Some('،'),
            0xAD => Some('\u{00AD}'),
            0xBB => Some('؛'),
            0xBF => Some('؟'),
            0xC1..=0xDA => char::from_u32(0x0621 + (b - 0xC1) as u32),
            0xE0..=0xF2 => char::from_u32(0x0640 + (b - 0xE0) as u32),
            _ => None,
        })
        .collect()
}

fn decode_iso_8859_7(input: &[u8]) -> String {
    input
        .iter()
        .filter_map(|&b| match b {
            0x0A => Some('\n'),
            0x20..=0x7E => Some(b as char),
            0xA0 => Some('\u{00A0}'),
            0xA1 => Some('‘'),
            0xA2 => Some('’'),
            0xA3 => Some('£'),
            0xA4 => Some('€'),
            0xA5 => Some('₯'),
            0xA6 => Some('¦'),
            0xA7 => Some('§'),
            0xA8 => Some('¨'),
            0xA9 => Some('©'),
            0xAA => Some('ͺ'),
            0xAB => Some('«'),
            0xAC => Some('¬'),
            0xAD => Some('\u{00AD}'),
            0xAF => Some('―'),
            0xB0 => Some('°'),
            0xB1 => Some('±'),
            0xB2 => Some('²'),
            0xB3 => Some('³'),
            0xB4 => Some('΄'),
            0xB5 => Some('΅'),
            0xB6 => Some('Ά'),
            0xB7 => Some('·'),
            0xB8 => Some('Έ'),
            0xB9 => Some('Ή'),
            0xBA => Some('Ί'),
            0xBB => Some('»'),
            0xBC => Some('Ό'),
            0xBD => Some('½'),
            0xBE => Some('Ύ'),
            0xBF => Some('Ώ'),
            0xC0 => Some('ΐ'),
            0xC1..=0xD1 => char::from_u32(0x0391 + (b - 0xC1) as u32),
            0xD3..=0xDB => char::from_u32(0x03A3 + (b - 0xD3) as u32),
            0xDC..=0xE0 => char::from_u32(0x03AC + (b - 0xDC) as u32),
            0xE1..=0xFE => char::from_u32(0x03B1 + (b - 0xE1) as u32),
            _ => None,
        })
        .collect()
}

fn decode_iso_8859_8(input: &[u8]) -> String {
    input
        .iter()
        .filter_map(|&b| match b {
            0x0A => Some('\n'),
            0x20..=0x7E => Some(b as char),
            0xA0 => Some('\u{00A0}'),
            0xAA => Some('×'),
            0xAF => Some('¯'),
            0xB0..=0xB9 => char::from_u32(b as u32),
            0xBA => Some('÷'),
            0xBB..=0xBE => char::from_u32(b as u32),
            0xDF => Some('‗'),
            0xE0..=0xFA => char::from_u32(0x05D0 + (b - 0xE0) as u32),
            0xFD => Some('\u{200E}'),
            0xFE => Some('\u{200F}'),
            0xA2..=0xA9 | 0xAB..=0xAE => char::from_u32(b as u32),
            _ => None,
        })
        .collect()
}

/// Flushes accumulated text bytes into a new `TextSegment` on `group` (`TextBufferFlush`).
pub fn text_buffer_flush(group: &mut StlSg, buffer: &mut Vec<u8>, charset: &str) {
    if buffer.is_empty() {
        return;
    }

    let utf8 = from_charset(charset, buffer);
    group.segments.push(TextSegment {
        text: utf8,
        style: group.style.clone(),
    });
    buffer.clear();
}

/// Applies a Teletext style control code (0x00..=0x1f) to `group` (`GroupParseTeletext`).
pub fn group_parse_teletext(group: &mut StlSg, code: u8) {
    let style = group.style.get_or_insert_with(create_group_style);

    // See ETS 300 706 Table 26 as EBU 3264 does only name values
    // and does not explain at all
    const COLORS: [u32; 8] = [
        0x000000, 0xFF0000, 0x00FF00, 0xFFFF00, 0x0000FF, 0xFF00FF, 0x00FFFF, 0xFFFFFF,
    ];

    // Teletext data received, so we need to enable background
    style.style_flags |= STYLE_BACKGROUND;

    match code {
        0x0c => {
            style.font_relsize = STYLE_DEFAULT_REL_FONT_SIZE;
            style.style_flags &= !(STYLE_DOUBLEWIDTH | STYLE_HALFWIDTH);
        }
        0x0d => {
            // double height
            style.font_relsize = STYLE_DEFAULT_REL_FONT_SIZE * 2.0;
            style.style_flags &= !STYLE_DOUBLEWIDTH;
            style.style_flags |= STYLE_HALFWIDTH;
        }
        0x0e => {
            // double width
            style.font_relsize = STYLE_DEFAULT_REL_FONT_SIZE;
            style.style_flags &= !STYLE_HALFWIDTH;
            style.style_flags |= STYLE_DOUBLEWIDTH;
        }
        0x0f => {
            // double size
            style.font_relsize = STYLE_DEFAULT_REL_FONT_SIZE * 2.0;
            style.style_flags &= !(STYLE_DOUBLEWIDTH | STYLE_HALFWIDTH);
        }
        0x1d => {
            style.background_color = style.font_color;
            style.features &= !STYLE_HAS_FONT_COLOR;
        }
        0x1c => {
            style.background_color = COLORS[0];
        }
        _ => {
            if code < 8 {
                style.font_color = COLORS[code as usize];
                style.features |= STYLE_HAS_FONT_COLOR;
            }
        }
    }
}

/// Applies EBU STL italics/underline/boxing codes (`GroupApplyStyle`).
pub fn group_apply_style(group: &mut StlSg, code: u8) {
    let style = group.style.get_or_insert_with(create_group_style);

    match code {
        STL_TF_ITALICS_ON => {
            style.style_flags |= STYLE_ITALIC;
        }
        STL_TF_ITALICS_OFF => {
            style.style_flags &= !STYLE_ITALIC;
        }
        STL_TF_UNDERLINE_ON => {
            style.style_flags |= STYLE_UNDERLINE;
        }
        STL_TF_UNDERLINE_OFF => {
            style.style_flags &= !STYLE_UNDERLINE;
        }
        STL_TF_BOXING_ON | STL_TF_BOXING_OFF => {}
        _ => {}
    }
}

/// Parses a 4-byte HH:MM:SS:FF EBU STL timecode into `VlcTick` (`ParseTimeCode`).
pub fn parse_time_code(data: &[u8], fps: f64) -> VlcTick {
    if data.len() < 4 || fps <= 0.0 {
        return VLC_TICK_INVALID;
    }
    let sec = (data[0] as f64) * 3600.0
        + (data[1] as f64) * 60.0
        + (data[2] as f64)
        + (data[3] as f64) / fps;
    (sec * (CLOCK_FREQ as f64)) as VlcTick
}

/// Resets per-line Teletext attributes on `group` (`ClearTeletextStyles`).
pub fn clear_teletext_styles(group: &mut StlSg) {
    if let Some(style) = group.style.as_mut() {
        style.features &= !STYLE_HAS_FONT_COLOR;
        style.background_color = 0x000000;
        style.font_relsize = STYLE_DEFAULT_REL_FONT_SIZE;
        style.style_flags &= !(STYLE_DOUBLEWIDTH | STYLE_HALFWIDTH);
    }
}

/// Parses one 128-byte TTI block (`ParseTTI`). Returns `true` if group should be output.
pub fn parse_tti(group: &mut StlSg, data: &[u8], charset: &str, fps: f64) -> bool {
    if data.len() < STL_TTI_SIZE {
        return false;
    }

    // Header
    let ebn = data[3];
    if ebn > 0xef && ebn != 0xff {
        return false;
    }

    if data[15] != 0x00 {
        // comment flag
        return false;
    }

    if data[14] > 0x00 {
        group.justify = data[14];
    }

    // Accumulating started or continuing.
    // We must not flush current segments on output and continue on next block.
    group.accumulating = data[4] == 0x01 || data[4] == 0x02;

    group.start = parse_time_code(&data[5..9], fps);
    group.end = parse_time_code(&data[9..13], fps);

    let mut buffer = Vec::with_capacity(STL_TEXTFIELD_SIZE);

    // Text Field
    for &code in &data[STL_TTI_HEADER_SIZE..STL_TTI_SIZE] {
        match code {
            STL_TF_LINEBREAK => {
                buffer.push(b'\n');
                text_buffer_flush(group, &mut buffer, charset);
                // Clear teletext styles on each new row
                clear_teletext_styles(group);
            }
            STL_TF_END_FILL => {
                text_buffer_flush(group, &mut buffer, charset);
                clear_teletext_styles(group);
                return true;
            }
            _ => {
                if code <= STL_TF_TELETEXT_LAST {
                    text_buffer_flush(group, &mut buffer, charset);
                    group_parse_teletext(group, code);
                } else if (STL_TF_CHARCODE1_FIRST..=STL_TF_CHARCODE1_LAST).contains(&code)
                    || code >= STL_TF_CHARCODE2_FIRST
                {
                    buffer.push(code);
                } else if (STL_TF_ITALICS_ON..=STL_TF_BOXING_OFF).contains(&code) {
                    text_buffer_flush(group, &mut buffer, charset);
                    group_apply_style(group, code);
                }
            }
        }
    }

    text_buffer_flush(group, &mut buffer, charset);
    false
}

/// Transfers or clones `group` segments and alignment into `spu_sys` (`FillSubpictureUpdater`).
pub fn fill_subpicture_updater(group: &mut StlSg, spu_sys: &mut SubtextUpdaterSys) {
    if group.accumulating {
        spu_sys.region.segments = group.segments.clone();
    } else {
        spu_sys.region.segments = std::mem::take(&mut group.segments);
    }

    spu_sys.region.b_absolute = false;
    spu_sys.region.b_in_window = false;
    spu_sys.region.align = SUBPICTURE_ALIGN_BOTTOM;
    if group.justify == 0x01 {
        spu_sys.region.inner_align = SUBPICTURE_ALIGN_LEFT;
    } else if group.justify == 0x03 {
        spu_sys.region.inner_align = SUBPICTURE_ALIGN_RIGHT;
    }
}

/// Resets all subtitle groups in `groups` (`ResetGroups`).
pub fn reset_groups(groups: &mut [StlSg]) {
    for group in groups.iter_mut() {
        group.segments.clear();
        group.style = None;
        group.accumulating = false;
        group.end = VLC_TICK_INVALID;
        group.start = VLC_TICK_INVALID;
        group.justify = 0;
    }
}

fn parse_dfc_fps(b0: u8, b1: u8) -> u8 {
    let raw = [b0, b1];
    let text = std::str::from_utf8(&raw).unwrap_or("");
    let trimmed = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    let mut end = if !bytes.is_empty() && (bytes[0] == b'+' || bytes[0] == b'-') {
        1
    } else {
        0
    };
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        end += 1;
    }
    let fps = trimmed[..end].parse::<i32>().unwrap_or(0);
    if !(1..=60).contains(&fps) {
        25
    } else {
        fps as u8
    }
}

/// Parses the 1024-byte EBU STL GSI header (`ParseGSI`), returning `(fps, cct)`.
pub fn parse_gsi(extra: Option<&[u8]>) -> VlcResult<(u8, CctNumberValue)> {
    let header = extra.ok_or_else(|| VlcError::Generic("NULL EBU header (GSI block)".into()))?;
    if header.len() != GSI_BLOCK_SIZE {
        return Err(VlcError::Generic(format!(
            "EBU header is not in expected size ({})",
            header.len()
        )));
    }

    let fps = parse_dfc_fps(header[6], header[7]);

    let cct_raw = ((header[12] as u16) << 8) | (header[13] as u16);
    let cct = CctNumberValue::from_u16(cct_raw).ok_or_else(|| {
        VlcError::Generic(format!("EBU header contains illegal CCT (0x{cct_raw:x})"))
    })?;

    Ok((fps, cct))
}

impl StlDecoder {
    /// Opens an EBU STL decoder from codec FourCC and GSI extradata (`Open`).
    pub fn open(codec: VlcFourcc, extra: Option<&[u8]>) -> VlcResult<Self> {
        if codec != VLC_CODEC_EBU_STL {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {codec}, expected {VLC_CODEC_EBU_STL}"
            )));
        }

        let (fps, cct) = parse_gsi(extra)?;
        let groups = vec![StlSg::default(); STL_GROUPS_MAX + 1];

        Ok(Self { groups, cct, fps })
    }

    /// Decodes a packet containing one or more 128-byte TTI blocks (`Decode`).
    pub fn decode(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Vec<StlSubpicture>> {
        let Some(frame) = frame else {
            // No drain
            return Ok(Vec::new());
        };

        let mut flags = frame.flags;
        if frame.data.len() < STL_TTI_SIZE {
            flags |= BLOCK_FLAG_CORRUPTED;
        }

        if (flags & (BLOCK_FLAG_CORRUPTED | BLOCK_FLAG_DISCONTINUITY)) != 0 {
            reset_groups(&mut self.groups);
            if (flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return Ok(Vec::new());
            }
        }

        let charset = self.cct.charset_str();
        let fps = self.fps as f64;
        let mut out = Vec::new();
        let group_idx = frame.data[0] as usize;

        for tti in frame.data.chunks_exact(STL_TTI_SIZE) {
            let group = &mut self.groups[group_idx];
            if parse_tti(group, tti, charset, fps) && !group.segments.is_empty() {
                let mut sub = StlSubpicture::default();
                fill_subpicture_updater(group, &mut sub.updater);

                if group.end != VLC_TICK_INVALID && group.start >= frame.dts {
                    sub.start = VLC_TICK_0 + group.start;
                    sub.stop = VLC_TICK_0 + group.end;
                } else {
                    sub.start = frame.pts;
                    sub.stop = frame.pts + frame.length;
                    sub.ephemer = frame.length == 0;
                }
                out.push(sub);
            }
        }

        reset_groups(&mut self.groups);
        Ok(out)
    }

    /// Closes the decoder and releases group state (`Close`).
    pub fn close(mut self) {
        reset_groups(&mut self.groups);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_gsi(dfc_fps: [u8; 2], cct: u16) -> Vec<u8> {
        let mut gsi = vec![b' '; GSI_BLOCK_SIZE];
        gsi[6] = dfc_fps[0];
        gsi[7] = dfc_fps[1];
        gsi[12] = (cct >> 8) as u8;
        gsi[13] = (cct & 0xff) as u8;
        gsi
    }

    fn make_tti(
        sgn: u8,
        ebn: u8,
        cs: u8,
        tci: [u8; 4],
        tco: [u8; 4],
        jc: u8,
        cf: u8,
        text: &[u8],
    ) -> Vec<u8> {
        let mut tti = vec![STL_TF_END_FILL; STL_TTI_SIZE];
        tti[0] = sgn;
        tti[3] = ebn;
        tti[4] = cs;
        tti[5..9].copy_from_slice(&tci);
        tti[9..13].copy_from_slice(&tco);
        tti[14] = jc;
        tti[15] = cf;
        let copy_len = text.len().min(STL_TEXTFIELD_SIZE);
        tti[STL_TTI_HEADER_SIZE..STL_TTI_HEADER_SIZE + copy_len].copy_from_slice(&text[..copy_len]);
        tti
    }

    #[test]
    fn gsi_validation_and_fps_fallback() {
        assert!(StlDecoder::open(VlcFourcc::from_bytes(*b"NONE"), None).is_err());
        assert!(StlDecoder::open(VLC_CODEC_EBU_STL, Some(&[0u8; 10])).is_err());
        assert!(StlDecoder::open(VLC_CODEC_EBU_STL, Some(&make_gsi(*b"25", 0x3099))).is_err());

        let dec_bad_fps =
            StlDecoder::open(VLC_CODEC_EBU_STL, Some(&make_gsi(*b"99", 0x3030))).unwrap();
        assert_eq!(dec_bad_fps.fps, 25);
        assert_eq!(dec_bad_fps.cct, CctNumberValue::Iso6937_2);

        let dec_30 = StlDecoder::open(VLC_CODEC_EBU_STL, Some(&make_gsi(*b"30", 0x3031))).unwrap();
        assert_eq!(dec_30.fps, 30);
        assert_eq!(dec_30.cct, CctNumberValue::Iso8859_5);
    }

    #[test]
    fn decode_tti_with_teletext_styles_and_timing() {
        let mut dec =
            StlDecoder::open(VLC_CODEC_EBU_STL, Some(&make_gsi(*b"25", 0x3030))).unwrap();

        // Teletext red (0x01) + double height (0x0d) + "Hi" + linebreak + italics on (0x80) + "World" + end fill
        let payload = [
            0x01,
            0x0d,
            b'H',
            b'i',
            STL_TF_LINEBREAK,
            STL_TF_ITALICS_ON,
            b'W',
            b'o',
            b'r',
            b'l',
            b'd',
            STL_TF_END_FILL,
        ];
        let tti = make_tti(0, 0x00, 0x00, [0, 0, 10, 0], [0, 0, 12, 12], 0x01, 0x00, &payload);
        let mut frame = VlcFrame::new(tti);
        frame.dts = vlc_tick_from_sec(1);
        frame.pts = vlc_tick_from_sec(1);

        let subs = dec.decode(Some(&frame)).unwrap();
        assert_eq!(subs.len(), 1);
        let sub = &subs[0];
        assert_eq!(sub.start, VLC_TICK_0 + vlc_tick_from_sec(10));
        assert_eq!(sub.stop, VLC_TICK_0 + 12_480_000);
        assert_eq!(sub.updater.region.inner_align, SUBPICTURE_ALIGN_LEFT);
        assert_eq!(sub.updater.region.segments.len(), 2);

        let seg0 = &sub.updater.region.segments[0];
        assert_eq!(seg0.text, "Hi\n");
        let s0 = seg0.style.as_ref().unwrap();
        assert_eq!(s0.font_color, 0xFF0000);
        assert_ne!(s0.style_flags & STYLE_HALFWIDTH, 0);
        assert_ne!(s0.style_flags & STYLE_BACKGROUND, 0);

        let seg1 = &sub.updater.region.segments[1];
        assert_eq!(seg1.text, "World");
        let s1 = seg1.style.as_ref().unwrap();
        assert_ne!(s1.style_flags & STYLE_ITALIC, 0);
        // Linebreak cleared double-height / font color feature
        assert_eq!(s1.features & STYLE_HAS_FONT_COLOR, 0);
        assert_eq!(s1.style_flags & STYLE_HALFWIDTH, 0);
    }

    #[test]
    fn decode_handles_corrupted_and_comment_blocks() {
        let mut dec =
            StlDecoder::open(VLC_CODEC_EBU_STL, Some(&make_gsi(*b"25", 0x3030))).unwrap();

        // Too-short frame -> marked corrupted -> empty output
        let short_frame = VlcFrame::new(vec![0u8; 64]);
        assert!(dec.decode(Some(&short_frame)).unwrap().is_empty());

        // Comment block (cf = 0x01) -> ignored
        let comment_tti = make_tti(0, 0x00, 0x00, [0, 0, 1, 0], [0, 0, 2, 0], 0x00, 0x01, b"Note");
        let comment_frame = VlcFrame::new(comment_tti);
        assert!(dec.decode(Some(&comment_frame)).unwrap().is_empty());

        // Fallback to frame pts/length when timecode start < dts
        let tti = make_tti(0, 0xff, 0x00, [0, 0, 1, 0], [0, 0, 2, 0], 0x03, 0x00, b"Sub");
        let mut frame = VlcFrame::new(tti);
        frame.dts = vlc_tick_from_sec(50);
        frame.pts = vlc_tick_from_sec(50);
        frame.length = 0;

        let subs = dec.decode(Some(&frame)).unwrap();
        assert_eq!(subs.len(), 1);
        assert_eq!(subs[0].start, vlc_tick_from_sec(50));
        assert_eq!(subs[0].stop, vlc_tick_from_sec(50));
        assert!(subs[0].ephemer);
        assert_eq!(subs[0].updater.region.inner_align, SUBPICTURE_ALIGN_RIGHT);
    }

    #[test]
    fn iso_6937_2_and_8859_5_charset_decoding() {
        // ISO 6937-2: 0xC2 + 'e' => 'é', 0xA4 => '$'
        let s = from_charset("ISO_6937-2", &[b'C', b'a', b'f', 0xC2, b'e', b' ', 0xA4, b'5']);
        assert_eq!(s, "Café $5");

        // ISO 8859-5 Cyrillic: "Да" -> 0xB4, 0xD0
        let cyr = from_charset("ISO_8859-5", &[0xB4, 0xD0]);
        assert_eq!(cyr, "Да");
    }
}
