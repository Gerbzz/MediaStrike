//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_style.c`.
//!
//! CSS styles conversions for WebVTT subtitle styling (`text_style_t` populated
//! from parsed `vlc_css_declaration_t` entries).
//!
//! Upstream provenance: `modules/codec/webvtt/css_style.c` (and accompanying
//! declarations from `modules/codec/webvtt/css_style.h`,
//! `modules/codec/webvtt/css_parser.h`, `include/vlc_text_style.h`, and
//! `vlc_html_color` from `src/misc/text_style.c`).
//! Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Fully opaque alpha value (`STYLE_ALPHA_OPAQUE`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
/// Fully transparent alpha value (`STYLE_ALPHA_TRANSPARENT`).
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Feature flags for `TextStyle::i_features` (`STYLE_NO_DEFAULTS`, etc.).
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

/// Style flags for `TextStyle::i_style_flags`.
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

/// Line breaking mode (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleWrap {
    /// Breaks on whitespace or fallback on char (`STYLE_WRAP_DEFAULT`).
    #[default]
    Default = 0,
    /// Breaks at character level only (`STYLE_WRAP_CHAR`).
    Char = 1,
    /// No line breaks except explicit ones (`STYLE_WRAP_NONE`).
    None = 2,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleBlendingMode {
    /// Overlay blending style (`STYLE_BLENDING_DEFAULT`).
    #[default]
    Default = 0,
    /// Knockout blending style (`STYLE_BLENDING_TRANSPARENT`).
    Transparent = 1,
}

/// Text style descriptor (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub psz_fontname: Option<String>,
    pub psz_monofontname: Option<String>,
    pub i_features: u16,
    pub i_style_flags: u16,
    pub f_font_relsize: f32,
    pub i_font_size: i32,
    pub i_font_color: u32,
    pub i_font_alpha: u8,
    pub i_spacing: i32,
    pub i_outline_color: u32,
    pub i_outline_alpha: u8,
    pub i_outline_width: i32,
    pub i_shadow_color: u32,
    pub i_shadow_alpha: u8,
    pub i_shadow_width: i32,
    pub i_background_color: u32,
    pub i_background_alpha: u8,
    pub e_wrapinfo: StyleWrap,
    pub e_blending_mode: StyleBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::new()
    }
}

impl TextStyle {
    /// Creates a text style initialized with VLC's sensible defaults (`text_style_New`).
    pub fn new() -> Self {
        Self::create(STYLE_FULLY_SET)
    }

    /// Creates a zero-filled text style (`STYLE_NO_DEFAULTS`) or default-filled style (`text_style_Create`).
    pub fn create(defaults: u16) -> Self {
        if defaults == STYLE_NO_DEFAULTS {
            return Self {
                psz_fontname: None,
                psz_monofontname: None,
                i_features: 0,
                i_style_flags: 0,
                f_font_relsize: 0.0,
                i_font_size: 0,
                i_font_color: 0,
                i_font_alpha: 0,
                i_spacing: 0,
                i_outline_color: 0,
                i_outline_alpha: 0,
                i_outline_width: 0,
                i_shadow_color: 0,
                i_shadow_alpha: 0,
                i_shadow_width: 0,
                i_background_color: 0,
                i_background_alpha: 0,
                e_wrapinfo: StyleWrap::Default,
                e_blending_mode: StyleBlendingMode::Default,
            };
        }

        Self {
            psz_fontname: None,
            psz_monofontname: None,
            i_features: STYLE_FULLY_SET,
            i_style_flags: STYLE_OUTLINE,
            f_font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            i_font_size: STYLE_DEFAULT_FONT_SIZE,
            i_font_color: 0x00FF_FFFF,
            i_font_alpha: STYLE_ALPHA_OPAQUE,
            i_spacing: -1,
            i_outline_color: 0x0000_0000,
            i_outline_alpha: STYLE_ALPHA_OPAQUE,
            i_outline_width: 1,
            i_shadow_color: 0x0080_8080,
            i_shadow_alpha: STYLE_ALPHA_OPAQUE,
            i_shadow_width: 0,
            i_background_color: 0x0000_0000,
            i_background_alpha: STYLE_ALPHA_OPAQUE,
            e_wrapinfo: StyleWrap::Default,
            e_blending_mode: StyleBlendingMode::Default,
        }
    }
}

/// CSS term type (`vlc_css_term_t::type` in `css_parser.h`).
///
/// Discriminants preserve C's numeric ordering so comparisons like
/// `term_type >= VlcCssTermType::Pixels` and `term_type >= VlcCssTermType::String`
/// match upstream semantics.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(u8)]
pub enum VlcCssTermType {
    /// Corresponds to both `TYPE_INVALID` and `TYPE_NONE` (0).
    #[default]
    None = 0,
    Ems = 1,
    Exs = 2,
    Pixels = 3,
    Points = 4,
    Millimeters = 5,
    Percent = 6,
    Milliseconds = 7,
    Hertz = 8,
    Degrees = 9,
    Dimension = 10,
    String = 0x20,
    Function = 0x21,
    Identifier = 0x22,
    Hexcolor = 0x23,
    UnicodeRange = 0x24,
    Uri = 0x25,
}

impl VlcCssTermType {
    pub const INVALID: Self = Self::None;
}

/// CSS expression term (`vlc_css_term_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssTerm {
    pub val: f32,
    pub psz: Option<String>,
    pub function: Option<Box<VlcCssExpr>>,
    pub term_type: VlcCssTermType,
}

/// Single element in a CSS expression sequence.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssExprItem {
    pub op: char,
    pub term: VlcCssTerm,
}

/// CSS expression (`vlc_css_expr_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssExpr {
    pub seq: Vec<VlcCssExprItem>,
}

/// CSS declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssDeclaration {
    pub psz_property: Option<String>,
    pub expr: Option<VlcCssExpr>,
}

/// Standard and common HTML color table (`p_html_colors` in `src/misc/text_style.c`).
const HTML_COLORS: &[(&str, u32)] = &[
    // Official HTML colors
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
    // Common CSS/HTML colors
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

fn parse_rgb_u32_token(s: &str) -> Option<(u32, &str)> {
    let s = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut len = 0usize;
    for (idx, b) in s.bytes().enumerate() {
        if b.is_ascii_digit() && len < 3 {
            len = idx + 1;
        } else {
            break;
        }
    }
    if len == 0 {
        return None;
    }
    let val = s[..len].parse::<u32>().ok()?;
    Some((val, &s[len..]))
}

fn parse_rgb_func(value: &str) -> Option<u32> {
    if let Some(rest) = value.strip_prefix("rgba(") {
        let (r, rest) = parse_rgb_u32_token(rest)?;
        let rest = rest.strip_prefix(',')?;
        let (g, rest) = parse_rgb_u32_token(rest)?;
        let rest = rest.strip_prefix(',')?;
        let (b, rest) = parse_rgb_u32_token(rest)?;
        let rest = rest.strip_prefix(',')?;
        let (a, rest) = parse_rgb_u32_token(rest)?;
        if !rest.starts_with(')') {
            return None;
        }
        return Some((a << 24) | (r << 16) | (g << 8) | b);
    }

    if let Some(rest) = value.strip_prefix("rgb(") {
        let (r, rest) = parse_rgb_u32_token(rest)?;
        let rest = rest.strip_prefix(',')?;
        let (g, rest) = parse_rgb_u32_token(rest)?;
        let rest = rest.strip_prefix(',')?;
        let (b, rest) = parse_rgb_u32_token(rest)?;
        if !rest.starts_with(')') {
            return None;
        }
        return Some((0xFFu32 << 24) | (r << 16) | (g << 8) | b);
    }

    None
}

/// Parses an HTML/CSS color string into `0xAARRGGBB` (`vlc_html_color`).
///
/// Supports `[#]RRGGBB`, `[#]RRGGBBAA`, `rgb(r,g,b)`, `rgba(r,g,b,a)`, and
/// standard named HTML colors (case-insensitive).
pub fn vlc_html_color(value: &str) -> Option<u32> {
    let has_hash = value.starts_with('#');
    let hex_part = value.strip_prefix('#').unwrap_or(value);

    let first_is_hex = hex_part
        .as_bytes()
        .first()
        .is_some_and(|b| b.is_ascii_hexdigit());
    if has_hash || first_is_hex {
        let trimmed = if has_hash {
            hex_part.trim_start_matches(|c: char| c.is_ascii_whitespace())
        } else {
            hex_part
        };
        let hex_len = trimmed
            .bytes()
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        let after = &trimmed[hex_len..];
        let ends_cleanly = after.is_empty()
            || after
                .as_bytes()
                .first()
                .is_some_and(|b| b.is_ascii_whitespace());
        if ends_cleanly && (hex_len == 6 || hex_len == 8) {
            if let Ok(parsed) = u32::from_str_radix(&trimmed[..hex_len], 16) {
                return Some(if hex_len == 8 {
                    (parsed << 24) | (parsed >> 8)
                } else {
                    parsed | 0xFF00_0000
                });
            }
        }
    }

    if !has_hash && value.starts_with("rgb") {
        if let Some(c) = parse_rgb_func(value) {
            return Some(c);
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

fn apply_color(
    term: &VlcCssTerm,
    color: &mut u32,
    alpha: &mut u8,
    feat: &mut u16,
    cflag: u16,
    aflag: u16,
) {
    let Some(psz) = term.psz.as_deref() else {
        return;
    };

    if term.term_type == VlcCssTermType::Function {
        if let Some(func) = term.function.as_deref() {
            if (psz == "rgb" && func.seq.len() == 3) || (psz == "rgba" && func.seq.len() == 4) {
                *color = ((func.seq[0].term.val as u32) << 16)
                    | ((func.seq[1].term.val as u32) << 8)
                    | (func.seq[2].term.val as u32);
                *feat |= cflag;
                if psz.len() > 3 {
                    // rgba
                    *alpha = (func.seq[3].term.val * STYLE_ALPHA_OPAQUE as f32) as u8;
                    *feat |= aflag;
                }
            }
        }
    } else if matches!(
        term.term_type,
        VlcCssTermType::String | VlcCssTermType::Hexcolor | VlcCssTermType::Identifier
    ) {
        if let Some(i_color) = vlc_html_color(psz) {
            *alpha = ((i_color & 0xFF00_0000) >> 24) as u8;
            *color = i_color & 0x00FF_FFFF;
            *feat |= cflag | aflag;
        }
    }
}

fn outline_width(term: &VlcCssTerm, style: &mut TextStyle) {
    if term.term_type >= VlcCssTermType::Pixels {
        style.i_outline_width = term.val as i32;
        style.i_style_flags |= STYLE_OUTLINE;
        style.i_features |= STYLE_HAS_FLAGS;
    }
}

fn outline_color(term: &VlcCssTerm, style: &mut TextStyle) {
    apply_color(
        term,
        &mut style.i_outline_color,
        &mut style.i_outline_alpha,
        &mut style.i_features,
        STYLE_HAS_OUTLINE_COLOR,
        STYLE_HAS_OUTLINE_ALPHA,
    );
}

fn shadow_drop(term: &VlcCssTerm, style: &mut TextStyle) {
    if term.term_type >= VlcCssTermType::Pixels {
        style.i_shadow_width = term.val as i32;
        style.i_style_flags |= STYLE_SHADOW;
        style.i_features |= STYLE_HAS_FLAGS;
    }
}

fn shadow_color(term: &VlcCssTerm, style: &mut TextStyle) {
    apply_color(
        term,
        &mut style.i_shadow_color,
        &mut style.i_shadow_alpha,
        &mut style.i_features,
        STYLE_HAS_SHADOW_COLOR,
        STYLE_HAS_SHADOW_ALPHA,
    );
}

/// Applies a single parsed CSS declaration to a `TextStyle`
/// (`webvtt_FillStyleFromCssDeclaration`).
pub fn webvtt_fill_style_from_css_declaration(decl: &VlcCssDeclaration, style: &mut TextStyle) {
    let Some(property) = decl.psz_property.as_deref() else {
        return;
    };

    // Only support simple expressions for now
    let Some(expr) = decl.expr.as_ref() else {
        return;
    };
    if expr.seq.is_empty() {
        return;
    }

    let term0 = &expr.seq[0].term;

    if property.eq_ignore_ascii_case("color") {
        apply_color(
            term0,
            &mut style.i_font_color,
            &mut style.i_font_alpha,
            &mut style.i_features,
            STYLE_HAS_FONT_COLOR,
            STYLE_HAS_FONT_ALPHA,
        );
    } else if property.eq_ignore_ascii_case("text-decoration") {
        if term0.term_type == VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("none") {
                    style.i_style_flags &= !(STYLE_STRIKEOUT | STYLE_UNDERLINE);
                    style.i_features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("line-through") {
                    style.i_style_flags |= STYLE_STRIKEOUT;
                    style.i_features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("underline") {
                    style.i_style_flags |= STYLE_UNDERLINE;
                    style.i_features |= STYLE_HAS_FLAGS;
                }
            }
        }
    } else if property.eq_ignore_ascii_case("text-shadow") {
        shadow_drop(term0, style);
        if expr.seq.len() == 3 {
            shadow_color(&expr.seq[2].term, style);
        }
    } else if property.eq_ignore_ascii_case("background-color") {
        apply_color(
            term0,
            &mut style.i_background_color,
            &mut style.i_background_alpha,
            &mut style.i_features,
            STYLE_HAS_BACKGROUND_COLOR,
            STYLE_HAS_BACKGROUND_ALPHA,
        );
        style.i_style_flags |= STYLE_BACKGROUND;
        style.i_features |= STYLE_HAS_FLAGS;
    } else if property.eq_ignore_ascii_case("outline-color") {
        outline_color(term0, style);
    } else if property.eq_ignore_ascii_case("outline-width") {
        outline_width(term0, style);
    } else if property.eq_ignore_ascii_case("outline") {
        outline_width(term0, style);
        if expr.seq.len() == 3 {
            outline_color(&expr.seq[2].term, style);
        }
    } else if property.eq_ignore_ascii_case("font-family") {
        if term0.term_type >= VlcCssTermType::String {
            let mut joined = String::new();
            for (i, item) in expr.seq.iter().enumerate() {
                let term = &item.term;
                if term.term_type < VlcCssTermType::String {
                    continue;
                }
                if i > 0 {
                    joined.push_str(", ");
                }
                let text = term.psz.as_deref().unwrap_or("");
                if term.term_type == VlcCssTermType::String {
                    joined.push('"');
                }
                joined.push_str(text);
                if term.term_type == VlcCssTermType::String {
                    joined.push('"');
                }
            }
            style.psz_fontname = Some(joined);
        }
    } else if property.eq_ignore_ascii_case("font-style") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.i_style_flags &= !STYLE_ITALIC;
                    style.i_features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("italic") {
                    style.i_style_flags |= STYLE_ITALIC;
                    style.i_features |= STYLE_HAS_FLAGS;
                }
            }
        }
    } else if property.eq_ignore_ascii_case("font-weight") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.i_style_flags &= !STYLE_BOLD;
                    style.i_features |= STYLE_HAS_FLAGS;
                }
                if val.eq_ignore_ascii_case("bold") {
                    style.i_style_flags |= STYLE_BOLD;
                    style.i_features |= STYLE_HAS_FLAGS;
                }
            }
        } else if term0.term_type == VlcCssTermType::None {
            if term0.val >= 700.0 {
                style.i_style_flags |= STYLE_BOLD;
            } else {
                style.i_style_flags &= !STYLE_BOLD;
            }
            style.i_features |= STYLE_HAS_FLAGS;
        }
    } else if property.eq_ignore_ascii_case("font-size") {
        if term0.term_type == VlcCssTermType::Pixels {
            style.i_font_size = term0.val as i32;
        } else if term0.term_type == VlcCssTermType::Ems {
            style.f_font_relsize = ((term0.val as f64) * 5.33 / 1.06) as f32;
        } else if term0.term_type == VlcCssTermType::Percent {
            style.f_font_relsize = ((term0.val as f64) * 5.33 / 100.0) as f32;
        }
    } else if property.eq_ignore_ascii_case("font") {
        // what to do ?
    } else if property.eq_ignore_ascii_case("white-space") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.e_wrapinfo = StyleWrap::Default;
                }
                if val.eq_ignore_ascii_case("nowrap") {
                    style.e_wrapinfo = StyleWrap::None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term_str(term_type: VlcCssTermType, s: &str) -> VlcCssTerm {
        VlcCssTerm {
            val: 0.0,
            psz: Some(s.to_string()),
            function: None,
            term_type,
        }
    }

    fn term_num(term_type: VlcCssTermType, val: f32) -> VlcCssTerm {
        VlcCssTerm {
            val,
            psz: None,
            function: None,
            term_type,
        }
    }

    fn decl(prop: &str, terms: Vec<VlcCssTerm>) -> VlcCssDeclaration {
        VlcCssDeclaration {
            psz_property: Some(prop.to_string()),
            expr: Some(VlcCssExpr {
                seq: terms
                    .into_iter()
                    .map(|term| VlcCssExprItem { op: ' ', term })
                    .collect(),
            }),
        }
    }

    #[test]
    fn test_color_hex_named_and_rgba_function() {
        let mut style = TextStyle::create(STYLE_NO_DEFAULTS);

        // Hex color with alpha (#RRGGBBAA)
        let d_hex = decl("color", vec![term_str(VlcCssTermType::Hexcolor, "#11223380")]);
        webvtt_fill_style_from_css_declaration(&d_hex, &mut style);
        assert_eq!(style.i_font_color, 0x0011_2233);
        assert_eq!(style.i_font_alpha, 0x80);
        assert_eq!(
            style.i_features & (STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA),
            STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA
        );

        // Named HTML color via background-color
        let d_bg = decl(
            "background-color",
            vec![term_str(VlcCssTermType::Identifier, "RebeccaPurple")],
        );
        webvtt_fill_style_from_css_declaration(&d_bg, &mut style);
        assert_eq!(style.i_background_color, 0x0066_3399);
        assert_eq!(style.i_background_alpha, STYLE_ALPHA_OPAQUE);
        assert_ne!(style.i_style_flags & STYLE_BACKGROUND, 0);
        assert_ne!(style.i_features & STYLE_HAS_BACKGROUND_COLOR, 0);

        // rgba() function term
        let rgba_fn = VlcCssExpr {
            seq: vec![
                VlcCssExprItem {
                    op: ' ',
                    term: term_num(VlcCssTermType::None, 10.0),
                },
                VlcCssExprItem {
                    op: ',',
                    term: term_num(VlcCssTermType::None, 20.0),
                },
                VlcCssExprItem {
                    op: ',',
                    term: term_num(VlcCssTermType::None, 30.0),
                },
                VlcCssExprItem {
                    op: ',',
                    term: term_num(VlcCssTermType::None, 0.5),
                },
            ],
        };
        let d_rgba = decl(
            "outline-color",
            vec![VlcCssTerm {
                val: 0.0,
                psz: Some("rgba".to_string()),
                function: Some(Box::new(rgba_fn)),
                term_type: VlcCssTermType::Function,
            }],
        );
        webvtt_fill_style_from_css_declaration(&d_rgba, &mut style);
        assert_eq!(style.i_outline_color, (10 << 16) | (20 << 8) | 30);
        assert_eq!(style.i_outline_alpha, (0.5f32 * 255.0) as u8);
        assert_ne!(
            style.i_features & (STYLE_HAS_OUTLINE_COLOR | STYLE_HAS_OUTLINE_ALPHA),
            0
        );
    }

    #[test]
    fn test_font_family_style_weight_and_size() {
        let mut style = TextStyle::new();

        let d_fam = decl(
            "font-family",
            vec![
                term_str(VlcCssTermType::String, "DejaVu Sans"),
                term_str(VlcCssTermType::Identifier, "sans-serif"),
            ],
        );
        webvtt_fill_style_from_css_declaration(&d_fam, &mut style);
        assert_eq!(
            style.psz_fontname.as_deref(),
            Some("\"DejaVu Sans\", sans-serif")
        );

        let d_italic = decl("font-style", vec![term_str(VlcCssTermType::Identifier, "italic")]);
        webvtt_fill_style_from_css_declaration(&d_italic, &mut style);
        assert_ne!(style.i_style_flags & STYLE_ITALIC, 0);

        let d_bold_num = decl("font-weight", vec![term_num(VlcCssTermType::None, 700.0)]);
        webvtt_fill_style_from_css_declaration(&d_bold_num, &mut style);
        assert_ne!(style.i_style_flags & STYLE_BOLD, 0);

        let d_light_num = decl("font-weight", vec![term_num(VlcCssTermType::None, 400.0)]);
        webvtt_fill_style_from_css_declaration(&d_light_num, &mut style);
        assert_eq!(style.i_style_flags & STYLE_BOLD, 0);

        let d_ems = decl("font-size", vec![term_num(VlcCssTermType::Ems, 1.06)]);
        webvtt_fill_style_from_css_declaration(&d_ems, &mut style);
        assert!((style.f_font_relsize - 5.33).abs() < 1e-4);

        let d_pct = decl("font-size", vec![term_num(VlcCssTermType::Percent, 100.0)]);
        webvtt_fill_style_from_css_declaration(&d_pct, &mut style);
        assert!((style.f_font_relsize - 5.33).abs() < 1e-4);
    }

    #[test]
    fn test_text_decoration_outline_shadow_and_whitespace() {
        let mut style = TextStyle::create(STYLE_NO_DEFAULTS);

        webvtt_fill_style_from_css_declaration(
            &decl("text-decoration", vec![term_str(VlcCssTermType::String, "underline")]),
            &mut style,
        );
        webvtt_fill_style_from_css_declaration(
            &decl(
                "text-decoration",
                vec![term_str(VlcCssTermType::String, "line-through")],
            ),
            &mut style,
        );
        assert_eq!(
            style.i_style_flags & (STYLE_UNDERLINE | STYLE_STRIKEOUT),
            STYLE_UNDERLINE | STYLE_STRIKEOUT
        );

        webvtt_fill_style_from_css_declaration(
            &decl("text-decoration", vec![term_str(VlcCssTermType::String, "none")]),
            &mut style,
        );
        assert_eq!(
            style.i_style_flags & (STYLE_UNDERLINE | STYLE_STRIKEOUT),
            0
        );

        webvtt_fill_style_from_css_declaration(
            &decl(
                "text-shadow",
                vec![
                    term_num(VlcCssTermType::Pixels, 2.0),
                    term_num(VlcCssTermType::Pixels, 2.0),
                    term_str(VlcCssTermType::Identifier, "red"),
                ],
            ),
            &mut style,
        );
        assert_eq!(style.i_shadow_width, 2);
        assert_eq!(style.i_shadow_color, 0x00FF_0000);
        assert_ne!(style.i_style_flags & STYLE_SHADOW, 0);

        webvtt_fill_style_from_css_declaration(
            &decl("white-space", vec![term_str(VlcCssTermType::Identifier, "nowrap")]),
            &mut style,
        );
        assert_eq!(style.e_wrapinfo, StyleWrap::None);
    }
}
