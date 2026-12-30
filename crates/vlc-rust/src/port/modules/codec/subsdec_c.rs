//! Pure-Rust port of `videolan/vlc` `modules/codec/subsdec.c` (text subtitle decoder).
//!
//! Upstream source: `modules/codec/subsdec.c` (~1087 LOC).
//! Preserves upstream LGPL-2.1-or-later / GPL-2.0-or-later provenance:
//! Copyright (C) 2000-2006 VLC authors and VideoLAN.
//!
//! Authors:
//! - Gildas Bazin <gbazin@videolan.org>
//! - Samuel Hocevar <sam@zoy.org>
//! - Derk-Jan Hartman <hartman at videolan dot org>
//! - Bernie Purcell <bitmap@videolan.org>

use crate::prelude::*;

/// Codec FOURCC for generic text subtitles (`VLC_CODEC_SUBT`).
pub const VLC_CODEC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");

/// Codec FOURCC for ITU-T T.140 real-time text (`VLC_CODEC_ITU_T140`).
pub const VLC_CODEC_ITU_T140: VlcFourcc = VlcFourcc::from_bytes(*b"t140");

/// Block/frame flag indicating corrupted input (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Subpicture region position flags (`SUBPICTURE_ALIGN_*` from `vlc_subpicture.h`).
pub const SUBPICTURE_ALIGN_LEFT: i32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: i32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: i32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: i32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: i32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

/// Text style alpha constants (`STYLE_ALPHA_*` from `vlc_text_style.h`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Feature flags for `TextStyle::features` (`STYLE_HAS_*` from `vlc_text_style.h`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
pub const STYLE_FULLY_SET: u16 = 0xFFFF;
pub const STYLE_HAS_FONT_COLOR: u16 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u16 = 1 << 1;
pub const STYLE_HAS_FLAGS: u16 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u16 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u16 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u16 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u16 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u16 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u16 = 1 << 8;
pub const STYLE_HAS_WRAP_INFO: u16 = 1 << 9;
pub const STYLE_HAS_BLENDING_MODE: u16 = 1 << 10;

/// Formatting style flags for `TextStyle::style_flags` (`vlc_text_style.h`).
pub const STYLE_BOLD: u16 = 1 << 0;
pub const STYLE_ITALIC: u16 = 1 << 1;
pub const STYLE_OUTLINE: u16 = 1 << 2;
pub const STYLE_SHADOW: u16 = 1 << 3;
pub const STYLE_BACKGROUND: u16 = 1 << 4;
pub const STYLE_UNDERLINE: u16 = 1 << 5;
pub const STYLE_STRIKEOUT: u16 = 1 << 6;
pub const STYLE_HALFWIDTH: u16 = 1 << 7;
pub const STYLE_MONOSPACED: u16 = 1 << 8;
pub const STYLE_DOUBLEWIDTH: u16 = 1 << 9;
pub const STYLE_BLINK_FOREGROUND: u16 = 1 << 10;
pub const STYLE_BLINK_BACKGROUND: u16 = 1 << 11;

pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// Module option names and descriptions (`subsdec.c`).
pub const OPT_SUBSDEC_ALIGN: &str = "subsdec-align";
pub const OPT_SUBSDEC_ENCODING: &str = "subsdec-encoding";
pub const OPT_SUBSDEC_AUTODETECT_UTF8: &str = "subsdec-autodetect-utf8";

pub const ENCODING_TEXT: &str = "Subtitle text encoding";
pub const ENCODING_LONGTEXT: &str = "Set the encoding used in text subtitles";
pub const ALIGN_TEXT: &str = "Subtitle justification";
pub const ALIGN_LONGTEXT: &str = "Set the justification of subtitles";
pub const AUTODETECT_UTF8_TEXT: &str = "UTF-8 subtitle autodetection";
pub const AUTODETECT_UTF8_LONGTEXT: &str =
    "This enables automatic detection of UTF-8 encoding within subtitle files.";
pub const NO_BREAKING_SPACE: &str = "&#160;";

/// Supported subtitle encoding identifiers (`ppsz_encodings`).
pub const ENCODINGS: &[&str] = &[
    "",
    "system",
    "UTF-8",
    "UTF-16",
    "UTF-16BE",
    "UTF-16LE",
    "GB18030",
    "ISO-8859-15",
    "Windows-1252",
    "IBM850",
    "ISO-8859-2",
    "Windows-1250",
    "ISO-8859-3",
    "ISO-8859-10",
    "Windows-1251",
    "KOI8-R",
    "KOI8-U",
    "ISO-8859-6",
    "Windows-1256",
    "ISO-8859-7",
    "Windows-1253",
    "ISO-8859-8",
    "Windows-1255",
    "ISO-8859-9",
    "Windows-1254",
    "ISO-8859-11",
    "Windows-874",
    "ISO-8859-13",
    "Windows-1257",
    "ISO-8859-14",
    "ISO-8859-16",
    "ISO-2022-CN-EXT",
    "EUC-CN",
    "ISO-2022-JP-2",
    "EUC-JP",
    "Shift_JIS",
    "CP949",
    "ISO-2022-KR",
    "Big5",
    "ISO-2022-TW",
    "Big5-HKSCS",
    "VISCII",
    "Windows-1258",
];

/// Human-readable labels corresponding to `ENCODINGS` (`ppsz_encoding_names`).
pub const ENCODING_NAMES: &[&str] = &[
    "Default (Windows-1252)",
    "System codeset",
    "Universal (UTF-8)",
    "Universal (UTF-16)",
    "Universal (big endian UTF-16)",
    "Universal (little endian UTF-16)",
    "Universal, Chinese (GB18030)",
    "Western European (Latin-9)",
    "Western European (Windows-1252)",
    "Western European (IBM 00850)",
    "Eastern European (Latin-2)",
    "Eastern European (Windows-1250)",
    "Esperanto (Latin-3)",
    "Nordic (Latin-6)",
    "Cyrillic (Windows-1251)",
    "Russian (KOI8-R)",
    "Ukrainian (KOI8-U)",
    "Arabic (ISO 8859-6)",
    "Arabic (Windows-1256)",
    "Greek (ISO 8859-7)",
    "Greek (Windows-1253)",
    "Hebrew (ISO 8859-8)",
    "Hebrew (Windows-1255)",
    "Turkish (ISO 8859-9)",
    "Turkish (Windows-1254)",
    "Thai (TIS 620-2533/ISO 8859-11)",
    "Thai (Windows-874)",
    "Baltic (Latin-7)",
    "Baltic (Windows-1257)",
    "Celtic (Latin-8)",
    "South-Eastern European (Latin-10)",
    "Simplified Chinese (ISO-2022-CN-EXT)",
    "Simplified Chinese Unix (EUC-CN)",
    "Japanese (7-bits JIS/ISO-2022-JP-2)",
    "Japanese Unix (EUC-JP)",
    "Japanese (Shift JIS)",
    "Korean (EUC-KR/CP949)",
    "Korean (ISO-2022-KR)",
    "Traditional Chinese (Big5)",
    "Traditional Chinese Unix (EUC-TW)",
    "Hong-Kong Supplementary (HKSCS)",
    "Vietnamese (VISCII)",
    "Vietnamese (Windows-1258)",
];

/// Justification values (`pi_justification`).
pub const JUSTIFICATIONS: &[i32] = &[-1, 0, SUBPICTURE_ALIGN_LEFT, SUBPICTURE_ALIGN_RIGHT];

/// Justification labels (`ppsz_justification_text`).
pub const JUSTIFICATION_NAMES: &[&str] = &["Auto", "Center", "Left", "Right"];

/// Line breaking policy (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TextWrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TextBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

/// Text style (`text_style_t` from `vlc_text_style.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub features: u16,
    pub style_flags: u16,
    pub font_relsize: f32,
    pub font_size: i32,
    pub font_color: u32,
    pub font_alpha: u8,
    pub spacing: i32,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub outline_width: i32,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub shadow_width: i32,
    pub background_color: u32,
    pub background_alpha: u8,
    pub wrapinfo: TextWrapInfo,
    pub blending_mode: TextBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new_no_defaults()
    }
}

impl TextStyle {
    /// Equivalent to `text_style_Create(STYLE_NO_DEFAULTS)`.
    pub fn new_no_defaults() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            features: STYLE_NO_DEFAULTS,
            style_flags: 0,
            font_relsize: 0.0,
            font_size: 0,
            font_color: 0,
            font_alpha: 0,
            spacing: 0,
            outline_color: 0,
            outline_alpha: 0,
            outline_width: 0,
            shadow_color: 0,
            shadow_alpha: 0,
            shadow_width: 0,
            background_color: 0,
            background_alpha: 0,
            wrapinfo: TextWrapInfo::Default,
            blending_mode: TextBlendingMode::Default,
        }
    }

    /// Equivalent to `text_style_Create(STYLE_FULLY_SET)` / `text_style_New()`.
    pub fn new_default() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            features: STYLE_FULLY_SET,
            style_flags: STYLE_OUTLINE,
            font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            font_size: STYLE_DEFAULT_FONT_SIZE,
            font_color: 0x00FF_FFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            spacing: -1,
            outline_color: 0x0000_0000,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            outline_width: 1,
            shadow_color: 0x0080_8080,
            shadow_alpha: STYLE_ALPHA_OPAQUE,
            shadow_width: 0,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_OPAQUE,
            wrapinfo: TextWrapInfo::Default,
            blending_mode: TextBlendingMode::Default,
        }
    }
}

/// Ruby annotation entry (`text_segment_ruby_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegmentRuby {
    pub base: String,
    pub rt: String,
}

/// Formatted subtitle text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
    pub ruby: Vec<TextSegmentRuby>,
}

impl TextSegment {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            style: None,
            ruby: Vec::new(),
        }
    }

    pub fn with_style(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style: Some(style),
            ruby: Vec::new(),
        }
    }

    fn append_char(&mut self, c: char) {
        self.text.push(c);
    }

    fn append_str(&mut self, s: &str) {
        self.text.push_str(s);
    }
}

/// Subtitle region updater data (`substext_updater_region_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubtextUpdaterRegion {
    pub align: i32,
    pub absolute: bool,
    pub in_window: bool,
    pub inner_align: i32,
    pub segments: Vec<TextSegment>,
}

/// Decoded subtitle output (`subpicture_t` + `subtext_updater_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Subpicture {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub ephemer: bool,
    pub region: SubtextUpdaterRegion,
}

/// Named HTML colors from `src/misc/text_style.c` (`p_html_colors`).
const HTML_COLORS: &[(&str, u32)] = &[
    ("Aqua", 0x00FFFF),
    ("Black", 0x000000),
    ("Blue", 0x0000FF),
    ("Fuchsia", 0xFF00FF),
    ("Gray", 0x808080),
    ("Green", 0x008000),
    ("Lime", 0x00FF00),
    ("Maroon", 0x800000),
    ("Navy", 0x000080),
    ("Olive", 0x808000),
    ("Purple", 0x800080),
    ("Red", 0xFF0000),
    ("Silver", 0xC0C0C0),
    ("Teal", 0x008080),
    ("White", 0xFFFFFF),
    ("Yellow", 0xFFFF00),
    ("AliceBlue", 0xF0F8FF),
    ("AntiqueWhite", 0xFAEBD7),
    ("Aquamarine", 0x7FFFD4),
    ("Azure", 0xF0FFFF),
    ("Beige", 0xF5F5DC),
    ("Bisque", 0xFFE4C4),
    ("BlanchedAlmond", 0xFFEBCD),
    ("BlueViolet", 0x8A2BE2),
    ("Brown", 0xA52A2A),
    ("BurlyWood", 0xDEB887),
    ("CadetBlue", 0x5F9EA0),
    ("Chartreuse", 0x7FFF00),
    ("Chocolate", 0xD2691E),
    ("Coral", 0xFF7F50),
    ("CornflowerBlue", 0x6495ED),
    ("Cornsilk", 0xFFF8DC),
    ("Crimson", 0xDC143C),
    ("Cyan", 0x00FFFF),
    ("DarkBlue", 0x00008B),
    ("DarkCyan", 0x008B8B),
    ("DarkGoldenRod", 0xB8860B),
    ("DarkGray", 0xA9A9A9),
    ("DarkGrey", 0xA9A9A9),
    ("DarkGreen", 0x006400),
    ("DarkKhaki", 0xBDB76B),
    ("DarkMagenta", 0x8B008B),
    ("DarkOliveGreen", 0x556B2F),
    ("Darkorange", 0xFF8C00),
    ("DarkOrchid", 0x9932CC),
    ("DarkRed", 0x8B0000),
    ("DarkSalmon", 0xE9967A),
    ("DarkSeaGreen", 0x8FBC8F),
    ("DarkSlateBlue", 0x483D8B),
    ("DarkSlateGray", 0x2F4F4F),
    ("DarkSlateGrey", 0x2F4F4F),
    ("DarkTurquoise", 0x00CED1),
    ("DarkViolet", 0x9400D3),
    ("DeepPink", 0xFF1493),
    ("DeepSkyBlue", 0x00BFFF),
    ("DimGray", 0x696969),
    ("DimGrey", 0x696969),
    ("DodgerBlue", 0x1E90FF),
    ("FireBrick", 0xB22222),
    ("FloralWhite", 0xFFFAF0),
    ("ForestGreen", 0x228B22),
    ("Gainsboro", 0xDCDCDC),
    ("GhostWhite", 0xF8F8FF),
    ("Gold", 0xFFD700),
    ("GoldenRod", 0xDAA520),
    ("Grey", 0x808080),
    ("GreenYellow", 0xADFF2F),
    ("HoneyDew", 0xF0FFF0),
    ("HotPink", 0xFF69B4),
    ("IndianRed", 0xCD5C5C),
    ("Indigo", 0x4B0082),
    ("Ivory", 0xFFFFF0),
    ("Khaki", 0xF0E68C),
    ("Lavender", 0xE6E6FA),
    ("LavenderBlush", 0xFFF0F5),
    ("LawnGreen", 0x7CFC00),
    ("LemonChiffon", 0xFFFACD),
    ("LightBlue", 0xADD8E6),
    ("LightCoral", 0xF08080),
    ("LightCyan", 0xE0FFFF),
    ("LightGoldenRodYellow", 0xFAFAD2),
    ("LightGray", 0xD3D3D3),
    ("LightGrey", 0xD3D3D3),
    ("LightGreen", 0x90EE90),
    ("LightPink", 0xFFB6C1),
    ("LightSalmon", 0xFFA07A),
    ("LightSeaGreen", 0x20B2AA),
    ("LightSkyBlue", 0x87CEFA),
    ("LightSlateGray", 0x778899),
    ("LightSlateGrey", 0x778899),
    ("LightSteelBlue", 0xB0C4DE),
    ("LightYellow", 0xFFFFE0),
    ("LimeGreen", 0x32CD32),
    ("Linen", 0xFAF0E6),
    ("Magenta", 0xFF00FF),
    ("MediumAquaMarine", 0x66CDAA),
    ("MediumBlue", 0x0000CD),
    ("MediumOrchid", 0xBA55D3),
    ("MediumPurple", 0x9370D8),
    ("MediumSeaGreen", 0x3CB371),
    ("MediumSlateBlue", 0x7B68EE),
    ("MediumSpringGreen", 0x00FA9A),
    ("MediumTurquoise", 0x48D1CC),
    ("MediumVioletRed", 0xC71585),
    ("MidnightBlue", 0x191970),
    ("MintCream", 0xF5FFFA),
    ("MistyRose", 0xFFE4E1),
    ("Moccasin", 0xFFE4B5),
    ("NavajoWhite", 0xFFDEAD),
    ("OldLace", 0xFDF5E6),
    ("OliveDrab", 0x6B8E23),
    ("Orange", 0xFFA500),
    ("OrangeRed", 0xFF4500),
    ("Orchid", 0xDA70D6),
    ("PaleGoldenRod", 0xEEE8AA),
    ("PaleGreen", 0x98FB98),
    ("PaleTurquoise", 0xAFEEEE),
    ("PaleVioletRed", 0xD87093),
    ("PapayaWhip", 0xFFEFD5),
    ("PeachPuff", 0xFFDAB9),
    ("Peru", 0xCD853F),
    ("Pink", 0xFFC0CB),
    ("Plum", 0xDDA0DD),
    ("PowderBlue", 0xB0E0E6),
    ("RebeccaPurple", 0x663399),
    ("RosyBrown", 0xBC8F8F),
    ("RoyalBlue", 0x4169E1),
    ("SaddleBrown", 0x8B4513),
    ("Salmon", 0xFA8072),
    ("SandyBrown", 0xF4A460),
    ("SeaGreen", 0x2E8B57),
    ("SeaShell", 0xFFF5EE),
    ("Sienna", 0xA0522D),
    ("SkyBlue", 0x87CEEB),
    ("SlateBlue", 0x6A5ACD),
    ("SlateGray", 0x708090),
    ("SlateGrey", 0x708090),
    ("Snow", 0xFFFAFA),
    ("SpringGreen", 0x00FF7F),
    ("SteelBlue", 0x4682B4),
    ("Tan", 0xD2B48C),
    ("Thistle", 0xD8BFD8),
    ("Tomato", 0xFF6347),
    ("Turquoise", 0x40E0D0),
    ("Violet", 0xEE82EE),
    ("Wheat", 0xF5DEB3),
    ("WhiteSmoke", 0xF5F5F5),
    ("YellowGreen", 0x9ACD32),
];

/// Parses an HTML color specification (`#RRGGBB`, `#RRGGBBAA`, `RRGGBB`, `rgb(...)`, `rgba(...)`,
/// or named HTML color) into `0xAARRGGBB`, matching `vlc_html_color`.
pub fn vlc_html_color(value: &str) -> Option<u32> {
    let has_hash = value.starts_with('#');
    let hex_part = if has_hash { &value[1..] } else { value };

    if has_hash || hex_part.as_bytes().first().is_some_and(|b| b.is_ascii_hexdigit()) {
        let hex_len = hex_part
            .bytes()
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        let rest = &hex_part[hex_len..];
        if rest.is_empty() || rest.as_bytes()[0].is_ascii_whitespace() {
            if hex_len == 8 {
                if let Ok(val) = u32::from_str_radix(&hex_part[..8], 16) {
                    return Some((val << 24) | (val >> 8));
                }
            } else if hex_len == 6 {
                if let Ok(val) = u32::from_str_radix(&hex_part[..6], 16) {
                    return Some(val | 0xFF00_0000);
                }
            }
        }
    }

    if !has_hash && value.starts_with("rgb") {
        if let Some(inner) = value
            .strip_prefix("rgba(")
            .and_then(|s| s.strip_suffix(')'))
        {
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() == 4 {
                if let (Ok(r), Ok(g), Ok(b), Ok(a)) = (
                    parts[0].trim().parse::<u32>(),
                    parts[1].trim().parse::<u32>(),
                    parts[2].trim().parse::<u32>(),
                    parts[3].trim().parse::<u32>(),
                ) {
                    return Some(
                        ((a & 0xFF) << 24) | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF),
                    );
                }
            }
        } else if let Some(inner) = value.strip_prefix("rgb(").and_then(|s| s.strip_suffix(')')) {
            let parts: Vec<&str> = inner.split(',').collect();
            if parts.len() == 3 {
                if let (Ok(r), Ok(g), Ok(b)) = (
                    parts[0].trim().parse::<u32>(),
                    parts[1].trim().parse::<u32>(),
                    parts[2].trim().parse::<u32>(),
                ) {
                    return Some(0xFF00_0000 | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF));
                }
            }
        }
    }

    if !has_hash {
        for &(name, rgb) in HTML_COLORS {
            if value.eq_ignore_ascii_case(name) {
                return Some(rgb | 0xFF00_0000);
            }
        }
    }

    None
}

fn vlc_html_color_or_zero(value: &str) -> u32 {
    vlc_html_color(value).unwrap_or(0)
}

/// C-compatible `atoi` parsing (leading whitespace, optional sign, prefix digits).
fn c_atoi(s: &str) -> i32 {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let (neg, rest) = if let Some(r) = trimmed.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = trimmed.strip_prefix('+') {
        (false, r)
    } else {
        (false, trimmed)
    };

    let digits_end = rest
        .bytes()
        .take_while(|b| b.is_ascii_digit())
        .count();
    if digits_end == 0 {
        return 0;
    }

    let mut acc: i64 = 0;
    for b in &rest.as_bytes()[..digits_end] {
        acc = acc.saturating_mul(10).saturating_add((b - b'0') as i64);
        if !neg && acc >= i32::MAX as i64 {
            return i32::MAX;
        }
        if neg && -acc <= i32::MIN as i64 {
            return i32::MIN;
        }
    }
    if neg { (-acc) as i32 } else { acc as i32 }
}

/// Returns the slice up to the first NUL byte (`0x00`), matching C string semantics.
fn c_str_prefix(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&b| b == 0) {
        Some(pos) => &bytes[..pos],
        None => bytes,
    }
}

/// Checks whether a byte slice (up to first NUL) is valid UTF-8 (`IsUTF8`).
pub fn is_utf8(bytes: &[u8]) -> bool {
    std::str::from_utf8(c_str_prefix(bytes)).is_ok()
}

/// Replaces invalid UTF-8 byte sequences (up to first NUL) with `'?'` (`EnsureUTF8`).
/// Returns `(sanitized_string, was_already_valid_utf8)`.
pub fn ensure_utf8(bytes: &[u8]) -> (String, bool) {
    let prefix = c_str_prefix(bytes);
    if let Ok(s) = std::str::from_utf8(prefix) {
        return (s.to_string(), true);
    }

    let mut out = String::with_capacity(prefix.len());
    let mut rest = prefix;
    while !rest.is_empty() {
        match std::str::from_utf8(rest) {
            Ok(valid) => {
                out.push_str(valid);
                break;
            }
            Err(err) => {
                let valid_up_to = err.valid_up_to();
                if valid_up_to > 0 {
                    // Safe because `valid_up_to` is guaranteed valid UTF-8.
                    if let Ok(valid) = std::str::from_utf8(&rest[..valid_up_to]) {
                        out.push_str(valid);
                    }
                }
                let bad_len = err.error_len().unwrap_or(rest.len() - valid_up_to);
                for _ in 0..bad_len {
                    out.push('?');
                }
                rest = &rest[valid_up_to + bad_len..];
            }
        }
    }
    (out, false)
}

/// Supported subtitle character encodings in pure Rust.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TextEncoding {
    Windows1252,
    Iso88591,
    Iso885915,
    Utf16Auto,
    Utf16Be,
    Utf16Le,
}

impl TextEncoding {
    /// Parses a VLC encoding name; returns `Ok(None)` for UTF-8, `Ok(Some(_))` for a supported
    /// non-UTF-8 encoding, or `Err` if unsupported in pure-Rust mode without `iconv`.
    pub fn from_name(name: &str) -> VlcResult<Option<Self>> {
        if name.eq_ignore_ascii_case("UTF-8") || name.eq_ignore_ascii_case("utf8") {
            return Ok(None);
        }
        if name.is_empty()
            || name.eq_ignore_ascii_case("system")
            || name.eq_ignore_ascii_case("Windows-1252")
            || name.eq_ignore_ascii_case("CP1252")
        {
            return Ok(Some(Self::Windows1252));
        }
        if name.eq_ignore_ascii_case("ISO-8859-1") || name.eq_ignore_ascii_case("Latin-1") {
            return Ok(Some(Self::Iso88591));
        }
        if name.eq_ignore_ascii_case("ISO-8859-15") || name.eq_ignore_ascii_case("Latin-9") {
            return Ok(Some(Self::Iso885915));
        }
        if name.eq_ignore_ascii_case("UTF-16") {
            return Ok(Some(Self::Utf16Auto));
        }
        if name.eq_ignore_ascii_case("UTF-16BE") {
            return Ok(Some(Self::Utf16Be));
        }
        if name.eq_ignore_ascii_case("UTF-16LE") {
            return Ok(Some(Self::Utf16Le));
        }
        Err(VlcError::Unsupported(format!(
            "cannot convert from {name} without iconv"
        )))
    }

    /// Decodes raw bytes into UTF-8 `String` (stopping at the first NUL character).
    pub fn decode(self, input: &[u8]) -> VlcResult<String> {
        match self {
            Self::Windows1252 => decode_cp1252(input),
            Self::Iso88591 => Ok(decode_iso_8859_1(input)),
            Self::Iso885915 => Ok(decode_iso_8859_15(input)),
            Self::Utf16Auto => {
                if input.starts_with(&[0xFE, 0xFF]) {
                    decode_utf16(&input[2..], true)
                } else if input.starts_with(&[0xFF, 0xFE]) {
                    decode_utf16(&input[2..], false)
                } else {
                    decode_utf16(input, true)
                }
            }
            Self::Utf16Be => decode_utf16(input, true),
            Self::Utf16Le => decode_utf16(input, false),
        }
    }
}

/// CP1252 `0x80..=0x9F` mapping (`None` marks undefined code points).
const CP1252_UPPER: [Option<char>; 32] = [
    Some('\u{20AC}'), // 0x80
    None,             // 0x81
    Some('\u{201A}'), // 0x82
    Some('\u{0192}'), // 0x83
    Some('\u{201E}'), // 0x84
    Some('\u{2026}'), // 0x85
    Some('\u{2020}'), // 0x86
    Some('\u{2021}'), // 0x87
    Some('\u{02C6}'), // 0x88
    Some('\u{2030}'), // 0x89
    Some('\u{0160}'), // 0x8A
    Some('\u{2039}'), // 0x8B
    Some('\u{0152}'), // 0x8C
    None,             // 0x8D
    Some('\u{017D}'), // 0x8E
    None,             // 0x8F
    None,             // 0x90
    Some('\u{2018}'), // 0x91
    Some('\u{2019}'), // 0x92
    Some('\u{201C}'), // 0x93
    Some('\u{201D}'), // 0x94
    Some('\u{2022}'), // 0x95
    Some('\u{2013}'), // 0x96
    Some('\u{2014}'), // 0x97
    Some('\u{02DC}'), // 0x98
    Some('\u{2122}'), // 0x99
    Some('\u{0161}'), // 0x9A
    Some('\u{203A}'), // 0x9B
    Some('\u{0153}'), // 0x9C
    None,             // 0x9D
    Some('\u{017E}'), // 0x9E
    Some('\u{0178}'), // 0x9F
];

fn decode_cp1252(input: &[u8]) -> VlcResult<String> {
    let mut out = String::with_capacity(input.len());
    for &b in input {
        if b == 0 {
            break;
        }
        if (0x80..=0x9F).contains(&b) {
            match CP1252_UPPER[(b - 0x80) as usize] {
                Some(c) => out.push(c),
                None => {
                    return Err(VlcError::InvalidArg(format!(
                        "invalid CP1252 byte 0x{b:02x}"
                    )));
                }
            }
        } else {
            out.push(b as char);
        }
    }
    Ok(out)
}

fn decode_iso_8859_1(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input {
        if b == 0 {
            break;
        }
        out.push(b as char);
    }
    out
}

fn decode_iso_8859_15(input: &[u8]) -> String {
    let mut out = String::with_capacity(input.len());
    for &b in input {
        if b == 0 {
            break;
        }
        let c = match b {
            0xA4 => '\u{20AC}',
            0xA6 => '\u{0160}',
            0xA8 => '\u{0161}',
            0xB4 => '\u{017D}',
            0xB8 => '\u{017E}',
            0xBC => '\u{0152}',
            0xBD => '\u{0153}',
            0xBE => '\u{0178}',
            _ => b as char,
        };
        out.push(c);
    }
    out
}

fn decode_utf16(input: &[u8], big_endian: bool) -> VlcResult<String> {
    if input.len() % 2 != 0 {
        return Err(VlcError::InvalidArg(
            "odd byte count for UTF-16 subtitle".to_string(),
        ));
    }
    let mut units = Vec::with_capacity(input.len() / 2);
    for chunk in input.chunks_exact(2) {
        let u = if big_endian {
            u16::from_be_bytes([chunk[0], chunk[1]])
        } else {
            u16::from_le_bytes([chunk[0], chunk[1]])
        };
        if u == 0 {
            break;
        }
        units.push(u);
    }
    let mut out = String::with_capacity(units.len());
    for decoded in char::decode_utf16(units) {
        match decoded {
            Ok(c) => out.push(c),
            Err(_) => {
                return Err(VlcError::InvalidArg(
                    "invalid UTF-16 surrogate pair".to_string(),
                ));
            }
        }
    }
    Ok(out)
}

/// Configuration parameters matching `OpenDecoder` (`subsdec.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecoderConfig {
    pub codec: VlcFourcc,
    pub demux_encoding: Option<String>,
    pub configured_encoding: Option<String>,
    pub autodetect_utf8: bool,
    pub align: i32,
    pub default_acp_encoding: String,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_SUBT,
            demux_encoding: None,
            configured_encoding: None,
            autodetect_utf8: true,
            align: -1,
            default_acp_encoding: "CP1252".to_string(),
        }
    }
}

/// Text subtitle decoder state (`decoder_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubsdecDecoder {
    pub align: i32,
    pub encoding: Option<TextEncoding>,
    pub autodetect_utf8: bool,
}

impl SubsdecDecoder {
    /// Probes and opens the text subtitle decoder (`OpenDecoder`).
    pub fn open(config: &DecoderConfig) -> VlcResult<Self> {
        if config.codec != VLC_CODEC_SUBT && config.codec != VLC_CODEC_ITU_T140 {
            return Err(VlcError::Generic(format!(
                "unsupported subtitle codec {}",
                config.codec
            )));
        }

        let mut autodetect_utf8 = false;
        let selected_encoding: &str = if config.codec == VLC_CODEC_ITU_T140 {
            "UTF-8"
        } else if let Some(enc) = config.demux_encoding.as_deref().filter(|s| !s.is_empty()) {
            enc
        } else {
            autodetect_utf8 = config.autodetect_utf8;
            if let Some(enc) = config
                .configured_encoding
                .as_deref()
                .filter(|s| !s.is_empty())
            {
                if enc == "system" { "" } else { enc }
            } else if config.default_acp_encoding.is_empty() {
                "CP1252"
            } else {
                &config.default_acp_encoding
            }
        };

        // Mirrors `subsdec.c`: if `vlc_iconv_open` fails, `iconv_handle` stays unset (`None`)
        // and `ParseText` falls back to `EnsureUTF8`.
        let encoding = TextEncoding::from_name(selected_encoding).unwrap_or(None);

        Ok(Self {
            align: config.align,
            encoding,
            autodetect_utf8,
        })
    }

    /// Decodes a single subtitle packet (`DecodeBlock`).
    /// Passing `None` (drain) returns `Ok(None)`.
    pub fn decode_block(&mut self, frame: Option<&VlcFrame>) -> VlcResult<Option<Subpicture>> {
        let Some(frame) = frame else {
            return Ok(None);
        };
        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Ok(None);
        }
        Ok(self.parse_text(frame))
    }

    /// Parses a text subtitle packet into a `Subpicture` (`ParseText`).
    pub fn parse_text(&mut self, frame: &VlcFrame) -> Option<Subpicture> {
        if (frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return None;
        }
        if frame.pts == VLC_TICK_INVALID {
            return None;
        }
        if frame.data.is_empty() {
            return None;
        }

        let subtitle = match self.encoding {
            None => {
                let (s, _) = ensure_utf8(&frame.data);
                s
            }
            Some(enc) => {
                if self.autodetect_utf8 {
                    if is_utf8(&frame.data) {
                        let prefix = c_str_prefix(&frame.data);
                        String::from_utf8_lossy(prefix).into_owned()
                    } else {
                        self.autodetect_utf8 = false;
                        enc.decode(&frame.data).ok()?
                    }
                } else {
                    enc.decode(&frame.data).ok()?
                }
            }
        };

        let mut inline_align: i32 = -1;
        let segments = parse_subtitles(&mut inline_align, &subtitle);

        let (align, inner_align) = if self.align >= 0 {
            (SUBPICTURE_ALIGN_BOTTOM | self.align, self.align)
        } else if inline_align >= 0 {
            (inline_align, inline_align)
        } else {
            (SUBPICTURE_ALIGN_BOTTOM, 0)
        };

        Some(Subpicture {
            start: frame.pts,
            stop: frame.pts.saturating_add(frame.length),
            ephemer: frame.length == 0,
            region: SubtextUpdaterRegion {
                align,
                absolute: false,
                in_window: true,
                inner_align,
                segments,
            },
        })
    }
}

/// Consumes one HTML/XML attribute (`name=value` or `name="value"` or `name='value'`)
/// matching `ConsumeAttribute` in `subsdec.c`.
fn consume_attribute<'a>(input: &mut &'a str) -> Option<(String, Option<String>)> {
    let mut s = *input;
    while let Some(rest) = s.strip_prefix(' ') {
        s = rest;
    }

    let attr_len = s
        .bytes()
        .take_while(|b| b.is_ascii_alphabetic())
        .count();
    if attr_len == s.len() || attr_len == 0 {
        return None;
    }
    let attr_name = s[..attr_len].to_string();
    s = &s[attr_len..];

    // Skip over to '='
    match s.find('=') {
        Some(eq_pos) => {
            s = &s[eq_pos + 1..];
        }
        None => {
            *input = "";
            return Some((attr_name, None));
        }
    }

    // Acknowledge delimiter if any
    s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());

    let delimiter = if s.starts_with('\'') {
        s = &s[1..];
        Some('\'')
    } else if s.starts_with('"') {
        s = &s[1..];
        Some('"')
    } else {
        None
    };

    // Skip spaces, just in case
    s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());

    let val_len = match delimiter {
        Some(delim) => s.bytes().take_while(|&b| b != delim as u8).count(),
        None => s
            .bytes()
            .take_while(|b| !b.is_ascii_whitespace() && *b != b'>')
            .count(),
    };

    if val_len == 0 {
        *input = s;
        return Some((attr_name, None));
    }

    let attr_value = s[..val_len].to_string();
    s = &s[val_len..];
    if delimiter.is_some() && !s.is_empty() {
        s = &s[1..];
    }
    *input = s;
    Some((attr_name, Some(attr_value)))
}

/// Parses an opening or closing `<tag` prefix (`GetTag` in `subsdec.c`).
/// Returns `Some((tagname, rest_after_tagname))` or `None` without advancing.
fn get_tag(input: &str, closing: bool) -> Option<(String, &str)> {
    let mut s = input.strip_prefix('<')?;
    if closing {
        if let Some(rest) = s.strip_prefix('/') {
            s = rest;
        }
    }
    while let Some(rest) = s.strip_prefix(' ') {
        s = rest;
    }
    let first = *s.as_bytes().first()?;
    if !first.is_ascii_alphabetic() {
        return None;
    }
    let tag_size = 1 + s.as_bytes()[1..]
        .iter()
        .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
        .count();
    let tagname = s[..tag_size].to_string();
    Some((tagname, &s[tag_size..]))
}

fn find_ascii_case_insensitive(haystack: &str, needle: &str) -> Option<usize> {
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.is_empty() {
        return Some(0);
    }
    if nb.len() > hb.len() {
        return None;
    }
    (0..=hb.len() - nb.len()).find(|&i| hb[i..i + nb.len()].eq_ignore_ascii_case(nb))
}

/// Checks whether an unknown opening tag has a matching closing `</tagname>` ahead (`IsClosed`).
fn is_closed(subtitle: &str, tagname: &str) -> bool {
    let Some(pos) = find_ascii_case_insensitive(subtitle, tagname) else {
        return false;
    };
    let after = subtitle[pos + tagname.len()..].trim_start_matches(' ');
    if !after.starts_with('>') {
        return false;
    }
    let before = subtitle[..pos].trim_end_matches(' ');
    before.ends_with("</")
}

fn has_tag(tag_stack: &mut Vec<String>, tagname: &str) -> bool {
    if let Some(rev_idx) = tag_stack
        .iter()
        .rev()
        .position(|t| t.eq_ignore_ascii_case(tagname))
    {
        let idx = tag_stack.len() - 1 - rev_idx;
        tag_stack.remove(idx);
        true
    } else {
        false
    }
}

fn push_styled_segment(segments: &mut Vec<TextSegment>, style_stack: &mut Vec<TextStyle>) {
    let dup = style_stack
        .last()
        .cloned()
        .unwrap_or_else(TextStyle::new_no_defaults);
    style_stack.push(dup.clone());
    segments.push(TextSegment::with_style("", dup));
}

fn pop_styled_segment(segments: &mut Vec<TextSegment>, style_stack: &mut Vec<TextStyle>) {
    style_stack.pop();
    let dup = style_stack
        .last()
        .cloned()
        .unwrap_or_else(TextStyle::new_no_defaults);
    segments.push(TextSegment::with_style("", dup));
}

fn current_segment_mut(segments: &mut Vec<TextSegment>) -> &mut TextSegment {
    if segments.is_empty() {
        segments.push(TextSegment::new(""));
    }
    let last_idx = segments.len() - 1;
    &mut segments[last_idx]
}

fn current_style_mut(segments: &mut [TextSegment]) -> Option<&mut TextStyle> {
    segments.last_mut().and_then(|seg| seg.style.as_mut())
}

/// Parses HTML, SSA (`{\...}`), and MicroDVD (`{x:y}`) formatted subtitle text into styled
/// segments and optional inline alignment (`ParseSubtitles` in `subsdec.c`).
pub fn parse_subtitles(align: &mut i32, subtitle: &str) -> Vec<TextSegment> {
    let mut segments: Vec<TextSegment> = vec![TextSegment::new("")];
    let mut style_stack: Vec<TextStyle> = Vec::new();
    let mut tag_stack: Vec<String> = Vec::new();

    *align = -1;
    let mut s = subtitle;

    while !s.is_empty() {
        let b = s.as_bytes();
        // HTML extensions
        if b[0] == b'<' {
            if let Some((tagname, after_tag)) = get_tag(s, false) {
                s = after_tag;
                if tagname.eq_ignore_ascii_case("br") {
                    current_segment_mut(&mut segments).append_char('\n');
                } else if tagname.eq_ignore_ascii_case("b") {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_BOLD;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_BOLD;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                } else if tagname.eq_ignore_ascii_case("i") {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_ITALIC;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_ITALIC;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                } else if tagname.eq_ignore_ascii_case("u") {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_UNDERLINE;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_UNDERLINE;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                } else if tagname.eq_ignore_ascii_case("s") {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_STRIKEOUT;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_STRIKEOUT;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                } else if tagname.eq_ignore_ascii_case("font") {
                    push_styled_segment(&mut segments, &mut style_stack);
                    while let Some((attr_name, maybe_val)) = consume_attribute(&mut s) {
                        let Some(attr_val) = maybe_val else {
                            continue;
                        };
                        if let (Some(st), Some(top)) =
                            (current_style_mut(&mut segments), style_stack.last_mut())
                        {
                            if attr_name.eq_ignore_ascii_case("face") {
                                st.fontname = Some(attr_val.clone());
                                top.fontname = Some(attr_val);
                            } else if attr_name.eq_ignore_ascii_case("family") {
                                st.monofontname = Some(attr_val.clone());
                                top.monofontname = Some(attr_val);
                            } else if attr_name.eq_ignore_ascii_case("size") {
                                let size = c_atoi(&attr_val);
                                if size != 0 {
                                    let rel = STYLE_DEFAULT_REL_FONT_SIZE
                                        * (STYLE_DEFAULT_FONT_SIZE as f32)
                                        / (size as f32);
                                    st.font_size = size;
                                    st.font_relsize = rel;
                                    top.font_size = size;
                                    top.font_relsize = rel;
                                }
                            } else if attr_name.eq_ignore_ascii_case("color") {
                                let c = vlc_html_color_or_zero(&attr_val);
                                st.font_color = c;
                                st.features |= STYLE_HAS_FONT_COLOR;
                                top.font_color = c;
                                top.features |= STYLE_HAS_FONT_COLOR;
                            } else if attr_name.eq_ignore_ascii_case("outline-color") {
                                let c = vlc_html_color_or_zero(&attr_val);
                                st.outline_color = c;
                                st.features |= STYLE_HAS_OUTLINE_COLOR;
                                top.outline_color = c;
                                top.features |= STYLE_HAS_OUTLINE_COLOR;
                            } else if attr_name.eq_ignore_ascii_case("shadow-color") {
                                let c = vlc_html_color_or_zero(&attr_val);
                                st.shadow_color = c;
                                st.features |= STYLE_HAS_SHADOW_COLOR;
                                top.shadow_color = c;
                                top.features |= STYLE_HAS_SHADOW_COLOR;
                            } else if attr_name.eq_ignore_ascii_case("outline-level") {
                                let w = c_atoi(&attr_val);
                                st.outline_width = w;
                                top.outline_width = w;
                            } else if attr_name.eq_ignore_ascii_case("shadow-level") {
                                let w = c_atoi(&attr_val);
                                st.shadow_width = w;
                                top.shadow_width = w;
                            } else if attr_name.eq_ignore_ascii_case("back-color") {
                                let c = vlc_html_color_or_zero(&attr_val);
                                st.background_color = c;
                                st.features |= STYLE_HAS_BACKGROUND_COLOR;
                                top.background_color = c;
                                top.features |= STYLE_HAS_BACKGROUND_COLOR;
                            } else if attr_name.eq_ignore_ascii_case("alpha") {
                                let a = c_atoi(&attr_val) as u8;
                                st.font_alpha = a;
                                st.features |= STYLE_HAS_FONT_ALPHA;
                                top.font_alpha = a;
                                top.features |= STYLE_HAS_FONT_ALPHA;
                            }
                        }
                    }
                } else {
                    // Unknown opening tag: hide if properly closed, display otherwise.
                    if !is_closed(s, &tagname) {
                        let seg = current_segment_mut(&mut segments);
                        seg.append_char('<');
                        seg.append_str(&tagname);
                        seg.append_char('>');
                    } else {
                        tag_stack.push(tagname);
                    }
                }

                // Skip potential spaces & end tag '>'
                if let Some(gt) = s.find('>') {
                    s = &s[gt + 1..];
                } else {
                    s = "";
                }
            } else if s.starts_with("</") {
                if let Some((closetagname, after_tag)) = get_tag(s, true) {
                    s = after_tag;
                    if closetagname.eq_ignore_ascii_case("b")
                        || closetagname.eq_ignore_ascii_case("i")
                        || closetagname.eq_ignore_ascii_case("u")
                        || closetagname.eq_ignore_ascii_case("s")
                        || closetagname.eq_ignore_ascii_case("font")
                    {
                        pop_styled_segment(&mut segments, &mut style_stack);
                    } else if !has_tag(&mut tag_stack, &closetagname) {
                        let seg = current_segment_mut(&mut segments);
                        seg.append_str("</");
                        seg.append_str(&closetagname);
                        seg.append_char('>');
                    }
                    while let Some(rest) = s.strip_prefix(' ') {
                        s = rest;
                    }
                    if let Some(rest) = s.strip_prefix('>') {
                        s = rest;
                    }
                } else {
                    current_segment_mut(&mut segments).append_str("</");
                    s = &s[2..];
                }
            } else {
                current_segment_mut(&mut segments).append_char('<');
                s = &s[1..];
            }
        }
        // SSA extensions: {\...}
        else if s.starts_with("{\\") && s.contains('}') {
            if *align < 0
                && s.starts_with("{\\an")
                && b.len() >= 6
                && (b'1'..=b'9').contains(&b[4])
                && b[5] == b'}'
            {
                const VERTICAL: [i32; 3] = [SUBPICTURE_ALIGN_BOTTOM, 0, SUBPICTURE_ALIGN_TOP];
                const HORIZONTAL: [i32; 3] = [SUBPICTURE_ALIGN_LEFT, 0, SUBPICTURE_ALIGN_RIGHT];
                let id = (b[4] - b'1') as usize;
                *align = VERTICAL[id / 3] | HORIZONTAL[id % 3];
            }
            if let Some(close_idx) = s.find('}') {
                s = &s[close_idx + 1..];
            } else {
                s = "";
            }
        }
        // MicroDVD extensions: {x:y}
        else if b.len() >= 4 && b[0] == b'{' && b[2] == b':' && s[2..].contains('}') {
            let tag_end = 2 + s[2..].find('}').unwrap_or(0);
            let inner = &s[3..tag_end];
            let kind = b[1];

            if kind == b'Y' || kind == b'y' {
                let mut off = 3usize;
                if b.get(off) == Some(&b'i') {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_ITALIC;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_ITALIC;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                    off += 1;
                }
                if b.get(off) == Some(&b'b') {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_BOLD;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_BOLD;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                    off += 1;
                }
                if b.get(off) == Some(&b'u') {
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.style_flags |= STYLE_UNDERLINE;
                        st.features |= STYLE_HAS_FLAGS;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.style_flags |= STYLE_UNDERLINE;
                        top.features |= STYLE_HAS_FLAGS;
                    }
                }
            } else if (kind == b'C' || kind == b'c')
                && inner.starts_with('$')
                && inner.len() >= 7
            {
                // MicroDVD uses $BBGGRR instead of RRGGBB
                let ib = inner.as_bytes();
                let color_hex = [ib[5], ib[6], ib[3], ib[4], ib[1], ib[2]];
                if let Ok(hex_str) = std::str::from_utf8(&color_hex) {
                    let c = vlc_html_color_or_zero(hex_str);
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.font_color = c;
                        st.features |= STYLE_HAS_FONT_COLOR;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.font_color = c;
                        top.features |= STYLE_HAS_FONT_COLOR;
                    }
                }
            } else if kind == b'F' || kind == b'f' {
                push_styled_segment(&mut segments, &mut style_stack);
                if let Some(st) = current_style_mut(&mut segments) {
                    st.fontname = Some(inner.to_string());
                }
                if let Some(top) = style_stack.last_mut() {
                    top.fontname = Some(inner.to_string());
                }
            } else if kind == b'S' || kind == b's' {
                let size = c_atoi(inner);
                if size != 0 {
                    let rel = STYLE_DEFAULT_REL_FONT_SIZE
                        * (STYLE_DEFAULT_FONT_SIZE as f32)
                        / (size as f32);
                    push_styled_segment(&mut segments, &mut style_stack);
                    if let Some(st) = current_style_mut(&mut segments) {
                        st.font_size = size;
                        st.font_relsize = rel;
                    }
                    if let Some(top) = style_stack.last_mut() {
                        top.font_size = size;
                        top.font_relsize = rel;
                    }
                }
            }

            s = &s[tag_end + 1..];
        } else if let Some(rest) = s.strip_prefix('\n') {
            current_segment_mut(&mut segments).append_char('\n');
            s = rest;
        } else if b.len() >= 2 && b[..2].eq_ignore_ascii_case(b"\\n") {
            current_segment_mut(&mut segments).append_char('\n');
            s = &s[2..];
        } else if b.len() >= 2 && b[..2].eq_ignore_ascii_case(b"\\h") {
            current_segment_mut(&mut segments).append_str("\u{00A0}");
            s = &s[2..];
        } else if let Some(ch) = s.chars().next() {
            current_segment_mut(&mut segments).append_char(ch);
            s = &s[ch.len_utf8()..];
        } else {
            break;
        }
    }

    segments
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_color_parsing_matches_vlc() {
        assert_eq!(vlc_html_color("#FF8040"), Some(0xFFFF_8040));
        assert_eq!(vlc_html_color("#11223380"), Some(0x8011_2233));
        assert_eq!(vlc_html_color("Red"), Some(0xFFFF_0000));
        assert_eq!(vlc_html_color("rebeccapurple"), Some(0xFF66_3399));
        assert_eq!(vlc_html_color("rgba(10, 20, 30, 128)"), Some(0x800A_141E));
        assert_eq!(vlc_html_color("notacolor"), None);
    }

    #[test]
    fn parse_html_and_ssa_alignment() {
        let mut align = -1;
        let segs = parse_subtitles(
            &mut align,
            "{\\an8}Hello <b>world <font color=\"#00FF00\" size=\"40\">green</font></b><br>line2\\hline3\\Nline4",
        );
        assert_eq!(align, SUBPICTURE_ALIGN_TOP);
        let combined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(combined, "Hello world green\nline2\u{00A0}line3\nline4");

        // Verify bold & green font segment styling.
        let green = segs.iter().find(|s| s.text == "green").expect("green segment");
        let style = green.style.as_ref().expect("style on green");
        assert_ne!(style.style_flags & STYLE_BOLD, 0);
        assert_eq!(style.font_color, 0xFF00_FF00);
        assert_eq!(style.font_size, 40);
    }

    #[test]
    fn parse_microdvd_and_unknown_tags() {
        let mut align = -1;
        let segs = parse_subtitles(
            &mut align,
            "{Y:ib}{C:$00FF00}{F:Arial}Text <hidden>ok</hidden> <unclosed>end",
        );
        assert_eq!(align, -1);
        let combined: String = segs.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(combined, "Text ok <unclosed>end");

        let styled = segs.iter().find(|s| s.text.starts_with("Text")).expect("styled segment");
        let st = styled.style.as_ref().expect("microdvd style");
        assert_ne!(st.style_flags & STYLE_ITALIC, 0);
        assert_ne!(st.style_flags & STYLE_BOLD, 0);
        assert_eq!(st.font_color, 0xFF00_FF00);
        assert_eq!(st.fontname.as_deref(), Some("Arial"));
    }

    #[test]
    fn decoder_open_and_cp1252_autodetect_fallback() {
        let bad_cfg = DecoderConfig {
            codec: VlcFourcc::from_bytes(*b"mp4v"),
            ..Default::default()
        };
        assert!(SubsdecDecoder::open(&bad_cfg).is_err());

        let cfg = DecoderConfig::default();
        let mut dec = SubsdecDecoder::open(&cfg).expect("open subt decoder");
        assert!(dec.autodetect_utf8);

        // Non-UTF-8 CP1252 byte 0x80 (Euro sign) disables UTF-8 autodetect and decodes via CP1252.
        let mut frame = VlcFrame::new(vec![b'E', b'u', b'r', b'o', b' ', 0x80]);
        frame.pts = vlc_tick_from_sec(1);
        frame.length = 0;

        let spu = dec.decode_block(Some(&frame)).expect("decode").expect("subpicture");
        assert!(!dec.autodetect_utf8);
        assert!(spu.ephemer);
        assert_eq!(spu.start, vlc_tick_from_sec(1));
        assert_eq!(spu.stop, vlc_tick_from_sec(1));
        assert_eq!(spu.region.segments[0].text, "Euro \u{20AC}");
    }
}
