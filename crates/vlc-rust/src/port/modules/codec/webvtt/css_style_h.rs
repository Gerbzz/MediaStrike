//! Pure-Rust port of `videolan/vlc` `modules/codec/webvtt/css_style.h`
//! (with CSS-to-style conversion semantics from `modules/codec/webvtt/css_style.c`,
//! CSS AST interface types from `modules/codec/webvtt/css_parser.h`, and text style
//! primitives from `include/vlc_text_style.h`).
//!
//! Upstream provenance:
//! - File: `modules/codec/webvtt/css_style.h`
//! - Copyright (C) 2017 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Fully opaque alpha value (`STYLE_ALPHA_OPAQUE`).
pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
/// Fully transparent alpha value (`STYLE_ALPHA_TRANSPARENT`).
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/// Feature flag indicating no defaults / no features set (`STYLE_NO_DEFAULTS`).
pub const STYLE_NO_DEFAULTS: u16 = 0x0;
/// Feature flag indicating all features set (`STYLE_FULLY_SET`).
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

/// Formatting style flags for [`TextStyle::style_flags`].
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

/// Default absolute font size in pixels (`STYLE_DEFAULT_FONT_SIZE`).
pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;
/// Default relative font size in percentage of video height (`STYLE_DEFAULT_REL_FONT_SIZE`).
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// Line-breaking mode for [`TextStyle::wrap_info`] (`e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum StyleWrap {
    /// Breaks on whitespace or falls back to character wrapping (`STYLE_WRAP_DEFAULT`).
    #[default]
    Default = 0,
    /// Breaks at character level only (`STYLE_WRAP_CHAR`).
    Char = 1,
    /// No line breaks except explicit ones (`STYLE_WRAP_NONE`).
    None = 2,
}

pub const STYLE_WRAP_DEFAULT: StyleWrap = StyleWrap::Default;
pub const STYLE_WRAP_CHAR: StyleWrap = StyleWrap::Char;
pub const STYLE_WRAP_NONE: StyleWrap = StyleWrap::None;

/// Blending mode for [`TextStyle::blending_mode`] (`e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum StyleBlendingMode {
    /// Overlay blending style (`STYLE_BLENDING_DEFAULT`).
    #[default]
    Default = 0,
    /// Knockout / transparent blending style (`STYLE_BLENDING_TRANSPARENT`).
    Transparent = 1,
}

pub const STYLE_BLENDING_DEFAULT: StyleBlendingMode = StyleBlendingMode::Default;
pub const STYLE_BLENDING_TRANSPARENT: StyleBlendingMode = StyleBlendingMode::Transparent;

/// Text formatting specification (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextStyle {
    /// The name of the proportional font (`psz_fontname`).
    pub fontname: Option<String>,
    /// The name of the monospace font (`psz_monofontname`).
    pub monofontname: Option<String>,

    /// Feature flags indicating non-default fields (`i_features`).
    pub features: u16,
    /// Formatting style bitmask (`i_style_flags`).
    pub style_flags: u16,

    /// The font size in video height % (`f_font_relsize`).
    pub font_relsize: f32,
    /// The font size in pixels (`i_font_size`).
    pub font_size: i32,
    /// The color of the text in XRGB (`i_font_color`).
    pub font_color: u32,
    /// The opacity/alpha of the text (`i_font_alpha`).
    pub font_alpha: u8,
    /// The spacing between glyphs in pixels (`i_spacing`).
    pub spacing: i32,

    /// The color of the outline in XRGB (`i_outline_color`).
    pub outline_color: u32,
    /// The opacity/alpha of the outline (`i_outline_alpha`).
    pub outline_alpha: u8,
    /// The width of the outline in pixels (`i_outline_width`).
    pub outline_width: i32,

    /// The color of the shadow in XRGB (`i_shadow_color`).
    pub shadow_color: u32,
    /// The opacity/alpha of the shadow (`i_shadow_alpha`).
    pub shadow_alpha: u8,
    /// The width of the shadow in pixels (`i_shadow_width`).
    pub shadow_width: i32,

    /// The color of the background in XRGB (`i_background_color`).
    pub background_color: u32,
    /// The opacity/alpha of the background (`i_background_alpha`).
    pub background_alpha: u8,

    /// Line breaking behavior (`e_wrapinfo`).
    pub wrap_info: StyleWrap,
    /// Blending mode (`e_blending_mode`).
    pub blending_mode: StyleBlendingMode,
}

/// C-compatibility alias for `text_style_t`.
pub type TextStyleT = TextStyle;

impl TextStyle {
    /// Creates a zero-initialized [`TextStyle`] (`text_style_Create(STYLE_NO_DEFAULTS)`).
    pub fn empty() -> Self {
        Self::default()
    }

    /// Creates a [`TextStyle`] populated with VLC defaults (`text_style_New()`).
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
            wrap_info: StyleWrap::Default,
            blending_mode: StyleBlendingMode::Default,
        }
    }
}

/// Discriminant for [`VlcCssTerm`] (`vlc_css_term_t::type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
#[repr(i32)]
pub enum VlcCssTermType {
    /// Invalid term (`TYPE_INVALID`).
    Invalid = -1,
    /// Unitless numeric term (`TYPE_NONE`).
    #[default]
    None = 0,
    /// `em` length (`TYPE_EMS`).
    Ems = 1,
    /// `ex` length (`TYPE_EXS`).
    Exs = 2,
    /// `px` length (`TYPE_PIXELS`).
    Pixels = 3,
    /// `pt` length (`TYPE_POINTS`).
    Points = 4,
    /// `mm` length (`TYPE_MILLIMETERS`).
    Millimeters = 5,
    /// Percentage value (`TYPE_PERCENT`).
    Percent = 6,
    /// `ms` duration (`TYPE_MILLISECONDS`).
    Milliseconds = 7,
    /// `Hz` frequency (`TYPE_HERTZ`).
    Hertz = 8,
    /// `deg` angle (`TYPE_DEGREES`).
    Degrees = 9,
    /// Generic numeric dimension (`TYPE_DIMENSION`).
    Dimension = 10,
    /// Quoted string literal (`TYPE_STRING`).
    String = 0x20,
    /// Functional notation such as `rgb(...)` (`TYPE_FUNCTION`).
    Function = 0x21,
    /// Unquoted CSS identifier (`TYPE_IDENTIFIER`).
    Identifier = 0x22,
    /// Hex color token (`TYPE_HEXCOLOR`).
    HexColor = 0x23,
    /// Unicode range token (`TYPE_UNICODERANGE`).
    UnicodeRange = 0x24,
    /// `url(...)` token (`TYPE_URI`).
    Uri = 0x25,
}

pub const TYPE_INVALID: VlcCssTermType = VlcCssTermType::Invalid;
pub const TYPE_NONE: VlcCssTermType = VlcCssTermType::None;
pub const TYPE_EMS: VlcCssTermType = VlcCssTermType::Ems;
pub const TYPE_EXS: VlcCssTermType = VlcCssTermType::Exs;
pub const TYPE_PIXELS: VlcCssTermType = VlcCssTermType::Pixels;
pub const TYPE_POINTS: VlcCssTermType = VlcCssTermType::Points;
pub const TYPE_MILLIMETERS: VlcCssTermType = VlcCssTermType::Millimeters;
pub const TYPE_PERCENT: VlcCssTermType = VlcCssTermType::Percent;
pub const TYPE_MILLISECONDS: VlcCssTermType = VlcCssTermType::Milliseconds;
pub const TYPE_HERTZ: VlcCssTermType = VlcCssTermType::Hertz;
pub const TYPE_DEGREES: VlcCssTermType = VlcCssTermType::Degrees;
pub const TYPE_DIMENSION: VlcCssTermType = VlcCssTermType::Dimension;
pub const TYPE_STRING: VlcCssTermType = VlcCssTermType::String;
pub const TYPE_FUNCTION: VlcCssTermType = VlcCssTermType::Function;
pub const TYPE_IDENTIFIER: VlcCssTermType = VlcCssTermType::Identifier;
pub const TYPE_HEXCOLOR: VlcCssTermType = VlcCssTermType::HexColor;
pub const TYPE_UNICODERANGE: VlcCssTermType = VlcCssTermType::UnicodeRange;
pub const TYPE_URI: VlcCssTermType = VlcCssTermType::Uri;

/// CSS value term (`vlc_css_term_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssTerm {
    /// Numeric value for numeric/dimension terms (`val`).
    pub val: f32,
    /// Text payload for string/identifier/hex/function-name terms (`psz`).
    pub psz: Option<String>,
    /// Argument expression list for function terms (`function`).
    pub function: Option<Box<VlcCssExpr>>,
    /// Term category (`type`).
    pub term_type: VlcCssTermType,
}

/// C-compatibility alias for `vlc_css_term_t`.
pub type VlcCssTermT = VlcCssTerm;

impl VlcCssTerm {
    /// Constructs a numeric term with the given type and value.
    pub fn numeric(term_type: VlcCssTermType, val: f32) -> Self {
        Self {
            val,
            psz: None,
            function: None,
            term_type,
        }
    }

    /// Constructs a textual/identifier/hex term with the given type and string.
    pub fn text(term_type: VlcCssTermType, value: impl Into<String>) -> Self {
        Self {
            val: 0.0,
            psz: Some(value.into()),
            function: None,
            term_type,
        }
    }

    /// Constructs a function term (`name(args)`).
    pub fn function(name: impl Into<String>, args: VlcCssExpr) -> Self {
        Self {
            val: 0.0,
            psz: Some(name.into()),
            function: Some(Box::new(args)),
            term_type: VlcCssTermType::Function,
        }
    }
}

/// Single entry inside a [`VlcCssExpr`] sequence.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssExprItem {
    /// Separator operator preceding this term (`'\0'`, `' '`, `','`, `'/'`).
    pub op: char,
    /// CSS term value.
    pub term: VlcCssTerm,
}

/// CSS value expression (`vlc_css_expr_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssExpr {
    /// Sequence of operator-prefixed terms (`seq`).
    pub seq: Vec<VlcCssExprItem>,
}

/// C-compatibility alias for `vlc_css_expr_t`.
pub type VlcCssExprT = VlcCssExpr;

impl VlcCssExpr {
    /// Creates an expression initialized with a single root term.
    pub fn new(term: VlcCssTerm) -> Self {
        Self {
            seq: vec![VlcCssExprItem { op: '\0', term }],
        }
    }

    /// Appends an operator + term to the expression.
    pub fn add_term(&mut self, op: char, term: VlcCssTerm) {
        self.seq.push(VlcCssExprItem { op, term });
    }
}

/// CSS property declaration (`vlc_css_declaration_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VlcCssDeclaration {
    /// CSS property name (`psz_property`).
    pub property: Option<String>,
    /// CSS property value expression (`expr`).
    pub expr: Option<VlcCssExpr>,
    /// Optional next declaration in a linked list (`p_next`).
    pub next: Option<Box<VlcCssDeclaration>>,
}

/// C-compatibility alias for `vlc_css_declaration_t`.
pub type VlcCssDeclarationT = VlcCssDeclaration;

impl VlcCssDeclaration {
    /// Creates a new declaration for `property` with `expr`.
    pub fn new(property: impl Into<String>, expr: VlcCssExpr) -> Self {
        Self {
            property: Some(property.into()),
            expr: Some(expr),
            next: None,
        }
    }
}

/// Named HTML/CSS colors matching VLC `p_html_colors` in `src/misc/text_style.c`.
const HTML_COLORS: &[(&str, u32)] = &[
    ("Aqua", 0x00FF_FF),
    ("Black", 0x0000_00),
    ("Blue", 0x0000_FF),
    ("Fuchsia", 0xFF00_FF),
    ("Gray", 0x8080_80),
    ("Green", 0x0080_00),
    ("Lime", 0x00FF_00),
    ("Maroon", 0x8000_00),
    ("Navy", 0x0000_80),
    ("Olive", 0x8080_00),
    ("Purple", 0x8000_80),
    ("Red", 0xFF00_00),
    ("Silver", 0xC0C0_C0),
    ("Teal", 0x0080_80),
    ("White", 0xFFFF_FF),
    ("Yellow", 0xFFFF_00),
    ("AliceBlue", 0xF0F8_FF),
    ("AntiqueWhite", 0xFAEB_D7),
    ("Aquamarine", 0x7FFF_D4),
    ("Azure", 0xF0FF_FF),
    ("Beige", 0xF5F5_DC),
    ("Bisque", 0xFFE4_C4),
    ("BlanchedAlmond", 0xFFEB_CD),
    ("BlueViolet", 0x8A2B_E2),
    ("Brown", 0xA52A_2A),
    ("BurlyWood", 0xDEB8_87),
    ("CadetBlue", 0x5F9E_A0),
    ("Chartreuse", 0x7FFF_00),
    ("Chocolate", 0xD269_1E),
    ("Coral", 0xFF7F_50),
    ("CornflowerBlue", 0x6495_ED),
    ("Cornsilk", 0xFFF8_DC),
    ("Crimson", 0xDC14_3C),
    ("Cyan", 0x00FF_FF),
    ("DarkBlue", 0x0000_8B),
    ("DarkCyan", 0x008B_8B),
    ("DarkGoldenRod", 0xB886_0B),
    ("DarkGray", 0xA9A9_A9),
    ("DarkGrey", 0xA9A9_A9),
    ("DarkGreen", 0x0064_00),
    ("DarkKhaki", 0xBDB7_6B),
    ("DarkMagenta", 0x8B00_8B),
    ("DarkOliveGreen", 0x556B_2F),
    ("Darkorange", 0xFF8C_00),
    ("DarkOrchid", 0x9932_CC),
    ("DarkRed", 0x8B00_00),
    ("DarkSalmon", 0xE996_7A),
    ("DarkSeaGreen", 0x8FBC_8F),
    ("DarkSlateBlue", 0x483D_8B),
    ("DarkSlateGray", 0x2F4F_4F),
    ("DarkSlateGrey", 0x2F4F_4F),
    ("DarkTurquoise", 0x00CE_D1),
    ("DarkViolet", 0x9400_D3),
    ("DeepPink", 0xFF14_93),
    ("DeepSkyBlue", 0x00BF_FF),
    ("DimGray", 0x6969_69),
    ("DimGrey", 0x6969_69),
    ("DodgerBlue", 0x1E90_FF),
    ("FireBrick", 0xB222_22),
    ("FloralWhite", 0xFFFA_F0),
    ("ForestGreen", 0x228B_22),
    ("Gainsboro", 0xDCDC_DC),
    ("GhostWhite", 0xF8F8_FF),
    ("Gold", 0xFFD7_00),
    ("GoldenRod", 0xDAA5_20),
    ("Grey", 0x8080_80),
    ("GreenYellow", 0xADFF_2F),
    ("HoneyDew", 0xF0FF_F0),
    ("HotPink", 0xFF69_B4),
    ("IndianRed", 0xCD5C_5C),
    ("Indigo", 0x4B00_82),
    ("Ivory", 0xFFFF_F0),
    ("Khaki", 0xF0E6_8C),
    ("Lavender", 0xE6E6_FA),
    ("LavenderBlush", 0xFFF0_F5),
    ("LawnGreen", 0x7CFC_00),
    ("LemonChiffon", 0xFFFA_CD),
    ("LightBlue", 0xADD8_E6),
    ("LightCoral", 0xF080_80),
    ("LightCyan", 0xE0FF_FF),
    ("LightGoldenRodYellow", 0xFAFA_D2),
    ("LightGray", 0xD3D3_D3),
    ("LightGrey", 0xD3D3_D3),
    ("LightGreen", 0x90EE_90),
    ("LightPink", 0xFFB6_C1),
    ("LightSalmon", 0xFFA0_7A),
    ("LightSeaGreen", 0x20B2_AA),
    ("LightSkyBlue", 0x87CE_FA),
    ("LightSlateGray", 0x7788_99),
    ("LightSlateGrey", 0x7788_99),
    ("LightSteelBlue", 0xB0C4_DE),
    ("LightYellow", 0xFFFF_E0),
    ("LimeGreen", 0x32CD_32),
    ("Linen", 0xFAF0_E6),
    ("Magenta", 0xFF00_FF),
    ("MediumAquaMarine", 0x66CD_AA),
    ("MediumBlue", 0x0000_CD),
    ("MediumOrchid", 0xBA55_D3),
    ("MediumPurple", 0x9370_D8),
    ("MediumSeaGreen", 0x3CB3_71),
    ("MediumSlateBlue", 0x7B68_EE),
    ("MediumSpringGreen", 0x00FA_9A),
    ("MediumTurquoise", 0x48D1_CC),
    ("MediumVioletRed", 0xC715_85),
    ("MidnightBlue", 0x1919_70),
    ("MintCream", 0xF5FF_FA),
    ("MistyRose", 0xFFE4_E1),
    ("Moccasin", 0xFFE4_B5),
    ("NavajoWhite", 0xFFDE_AD),
    ("OldLace", 0xFDF5_E6),
    ("OliveDrab", 0x6B8E_23),
    ("Orange", 0xFFA5_00),
    ("OrangeRed", 0xFF45_00),
    ("Orchid", 0xDA70_D6),
    ("PaleGoldenRod", 0xEEE8_AA),
    ("PaleGreen", 0x98FB_98),
    ("PaleTurquoise", 0xAFEE_EE),
    ("PaleVioletRed", 0xD870_93),
    ("PapayaWhip", 0xFFEF_D5),
    ("PeachPuff", 0xFFDA_B9),
    ("Peru", 0xCD85_3F),
    ("Pink", 0xFFC0_CB),
    ("Plum", 0xDDA0_DD),
    ("PowderBlue", 0xB0E0_E6),
    ("RebeccaPurple", 0x6633_99),
    ("RosyBrown", 0xBC8F_8F),
    ("RoyalBlue", 0x4169_E1),
    ("SaddleBrown", 0x8B45_13),
    ("Salmon", 0xFA80_72),
    ("SandyBrown", 0xF4A4_60),
    ("SeaGreen", 0x2E8B_57),
    ("SeaShell", 0xFFF5_EE),
    ("Sienna", 0xA052_2D),
    ("SkyBlue", 0x87CE_EB),
    ("SlateBlue", 0x6A5A_CD),
    ("SlateGray", 0x7080_90),
    ("SlateGrey", 0x7080_90),
    ("Snow", 0xFFFA_FA),
    ("SpringGreen", 0x00FF_7F),
    ("SteelBlue", 0x4682_B4),
    ("Tan", 0xD2B4_8C),
    ("Thistle", 0xD8BF_D8),
    ("Tomato", 0xFF63_47),
    ("Turquoise", 0x40E0_D0),
    ("Violet", 0xEE82_EE),
    ("Wheat", 0xF5DE_B3),
    ("WhiteSmoke", 0xF5F5_F5),
    ("YellowGreen", 0x9ACD_32),
];

fn parse_u3_component(s: &str) -> Option<u32> {
    let trimmed = s.trim_ascii();
    if trimmed.is_empty() || trimmed.len() > 3 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u32>().ok()
}

fn parse_rgb_tuple(body: &str, expected: usize) -> Option<[u32; 4]> {
    let inner = body.split(')').next()?;
    if body.len() == inner.len() {
        return None;
    }
    let mut parts = inner.split(',');
    let mut out = [0, 0, 0, 0xFF];
    for slot in out.iter_mut().take(expected) {
        *slot = parse_u3_component(parts.next()?)?;
    }
    if parts.next().is_some() {
        return None;
    }
    Some(out)
}

fn parse_html_color(value: &str) -> Option<u32> {
    let has_hash = value.starts_with('#');
    let hex_candidate = if has_hash { &value[1..] } else { value };

    if has_hash || hex_candidate.as_bytes().first().is_some_and(u8::is_ascii_hexdigit) {
        let hex_len = hex_candidate
            .bytes()
            .take_while(u8::is_ascii_hexdigit)
            .count();
        let trailing = &hex_candidate[hex_len..];
        if (hex_len == 6 || hex_len == 8)
            && (trailing.is_empty() || trailing.as_bytes()[0].is_ascii_whitespace())
        {
            if let Ok(parsed) = u32::from_str_radix(&hex_candidate[..hex_len], 16) {
                return Some(if hex_len == 8 {
                    (parsed << 24) | (parsed >> 8)
                } else {
                    parsed | 0xFF00_0000
                });
            }
        }
    }

    if !has_hash && value.starts_with("rgb") {
        let parsed = if let Some(rest) = value.strip_prefix("rgba(") {
            parse_rgb_tuple(rest, 4)
        } else if let Some(rest) = value.strip_prefix("rgb(") {
            parse_rgb_tuple(rest, 3)
        } else {
            None
        };
        if let Some([r, g, b, a]) = parsed {
            return Some(
                ((a & 0xFF) << 24) | ((r & 0xFF) << 16) | ((g & 0xFF) << 8) | (b & 0xFF),
            );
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
                let r = func.seq[0].term.val as u32;
                let g = func.seq[1].term.val as u32;
                let b = func.seq[2].term.val as u32;
                *color = (r << 16) | (g << 8) | b;
                *feat |= cflag;
                if psz == "rgba" {
                    *alpha = (func.seq[3].term.val * STYLE_ALPHA_OPAQUE as f32) as u8;
                    *feat |= aflag;
                }
            }
        }
    } else if matches!(
        term.term_type,
        VlcCssTermType::String | VlcCssTermType::HexColor | VlcCssTermType::Identifier
    ) {
        if let Some(argb) = parse_html_color(psz) {
            *alpha = ((argb & 0xFF00_0000) >> 24) as u8;
            *color = argb & 0x00FF_FFFF;
            *feat |= cflag | aflag;
        }
    }
}

fn apply_outline_width(term: &VlcCssTerm, style: &mut TextStyle) {
    if term.term_type >= VlcCssTermType::Pixels {
        style.outline_width = term.val as i32;
        style.style_flags |= STYLE_OUTLINE;
        style.features |= STYLE_HAS_FLAGS;
    }
}

fn apply_outline_color(term: &VlcCssTerm, style: &mut TextStyle) {
    apply_color(
        term,
        &mut style.outline_color,
        &mut style.outline_alpha,
        &mut style.features,
        STYLE_HAS_OUTLINE_COLOR,
        STYLE_HAS_OUTLINE_ALPHA,
    );
}

fn apply_shadow_drop(term: &VlcCssTerm, style: &mut TextStyle) {
    if term.term_type >= VlcCssTermType::Pixels {
        style.shadow_width = term.val as i32;
        style.style_flags |= STYLE_SHADOW;
        style.features |= STYLE_HAS_FLAGS;
    }
}

fn apply_shadow_color(term: &VlcCssTerm, style: &mut TextStyle) {
    apply_color(
        term,
        &mut style.shadow_color,
        &mut style.shadow_alpha,
        &mut style.features,
        STYLE_HAS_SHADOW_COLOR,
        STYLE_HAS_SHADOW_ALPHA,
    );
}

/// Applies a parsed CSS declaration onto a VLC [`TextStyle`]
/// (`webvtt_FillStyleFromCssDeclaration`).
pub fn webvtt_fill_style_from_css_declaration(decl: &VlcCssDeclaration, style: &mut TextStyle) {
    let Some(property) = decl.property.as_deref() else {
        return;
    };
    let Some(expr) = decl.expr.as_ref() else {
        return;
    };
    let Some(first_item) = expr.seq.first() else {
        return;
    };

    let term0 = &first_item.term;

    if property.eq_ignore_ascii_case("color") {
        apply_color(
            term0,
            &mut style.font_color,
            &mut style.font_alpha,
            &mut style.features,
            STYLE_HAS_FONT_COLOR,
            STYLE_HAS_FONT_ALPHA,
        );
    } else if property.eq_ignore_ascii_case("text-decoration") {
        if term0.term_type == VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("none") {
                    style.style_flags &= !(STYLE_STRIKEOUT | STYLE_UNDERLINE);
                    style.features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("line-through") {
                    style.style_flags |= STYLE_STRIKEOUT;
                    style.features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("underline") {
                    style.style_flags |= STYLE_UNDERLINE;
                    style.features |= STYLE_HAS_FLAGS;
                }
            }
        }
    } else if property.eq_ignore_ascii_case("text-shadow") {
        apply_shadow_drop(term0, style);
        if expr.seq.len() == 3 {
            apply_shadow_color(&expr.seq[2].term, style);
        }
    } else if property.eq_ignore_ascii_case("background-color") {
        apply_color(
            term0,
            &mut style.background_color,
            &mut style.background_alpha,
            &mut style.features,
            STYLE_HAS_BACKGROUND_COLOR,
            STYLE_HAS_BACKGROUND_ALPHA,
        );
        style.style_flags |= STYLE_BACKGROUND;
        style.features |= STYLE_HAS_FLAGS;
    } else if property.eq_ignore_ascii_case("outline-color") {
        apply_outline_color(term0, style);
    } else if property.eq_ignore_ascii_case("outline-width") {
        apply_outline_width(term0, style);
    } else if property.eq_ignore_ascii_case("outline") {
        apply_outline_width(term0, style);
        if expr.seq.len() == 3 {
            apply_outline_color(&expr.seq[2].term, style);
        }
    } else if property.eq_ignore_ascii_case("font-family") {
        if term0.term_type >= VlcCssTermType::String {
            let mut joined = String::new();
            for (i, item) in expr.seq.iter().enumerate() {
                let term = &item.term;
                if term.term_type < VlcCssTermType::String {
                    continue;
                }
                let Some(name) = term.psz.as_deref() else {
                    continue;
                };
                if i > 0 {
                    joined.push_str(", ");
                }
                if term.term_type == VlcCssTermType::String {
                    joined.push('"');
                }
                joined.push_str(name);
                if term.term_type == VlcCssTermType::String {
                    joined.push('"');
                }
            }
            style.fontname = Some(joined);
        }
    } else if property.eq_ignore_ascii_case("font-style") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.style_flags &= !STYLE_ITALIC;
                    style.features |= STYLE_HAS_FLAGS;
                } else if val.eq_ignore_ascii_case("italic") {
                    style.style_flags |= STYLE_ITALIC;
                    style.features |= STYLE_HAS_FLAGS;
                }
            }
        }
    } else if property.eq_ignore_ascii_case("font-weight") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.style_flags &= !STYLE_BOLD;
                    style.features |= STYLE_HAS_FLAGS;
                }
                if val.eq_ignore_ascii_case("bold") {
                    style.style_flags |= STYLE_BOLD;
                    style.features |= STYLE_HAS_FLAGS;
                }
            }
        } else if term0.term_type == VlcCssTermType::None {
            if term0.val >= 700.0 {
                style.style_flags |= STYLE_BOLD;
            } else {
                style.style_flags &= !STYLE_BOLD;
            }
            style.features |= STYLE_HAS_FLAGS;
        }
    } else if property.eq_ignore_ascii_case("font-size") {
        match term0.term_type {
            VlcCssTermType::Pixels => {
                style.font_size = term0.val as i32;
            }
            VlcCssTermType::Ems => {
                style.font_relsize = term0.val * 5.33 / 1.06;
            }
            VlcCssTermType::Percent => {
                style.font_relsize = term0.val * 5.33 / 100.0;
            }
            _ => {}
        }
    } else if property.eq_ignore_ascii_case("font") {
        // Shorthand `font` is currently ignored in upstream VLC.
    } else if property.eq_ignore_ascii_case("white-space") {
        if term0.term_type >= VlcCssTermType::String {
            if let Some(val) = term0.psz.as_deref() {
                if val.eq_ignore_ascii_case("normal") {
                    style.wrap_info = StyleWrap::Default;
                }
                if val.eq_ignore_ascii_case("nowrap") {
                    style.wrap_info = StyleWrap::None;
                }
            }
        }
    }
}

/// C-compatible entrypoint matching `webvtt_FillStyleFromCssDeclaration` in
/// `modules/codec/webvtt/css_style.h`.
#[allow(non_snake_case)]
pub fn webvtt_FillStyleFromCssDeclaration(
    decl: Option<&VlcCssDeclaration>,
    style: Option<&mut TextStyle>,
) {
    if let (Some(d), Some(s)) = (decl, style) {
        webvtt_fill_style_from_css_declaration(d, s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fills_foreground_and_background_colors() {
        let mut style = TextStyle::empty();

        let decl_color = VlcCssDeclaration::new(
            "color",
            VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::HexColor, "#11223380")),
        );
        webvtt_fill_style_from_css_declaration(&decl_color, &mut style);
        assert_eq!(style.font_color, 0x0011_2233);
        assert_eq!(style.font_alpha, 0x80);
        assert_ne!(style.features & STYLE_HAS_FONT_COLOR, 0);
        assert_ne!(style.features & STYLE_HAS_FONT_ALPHA, 0);

        let mut rgba_args = VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::None, 10.0));
        rgba_args.add_term(',', VlcCssTerm::numeric(VlcCssTermType::None, 20.0));
        rgba_args.add_term(',', VlcCssTerm::numeric(VlcCssTermType::None, 30.0));
        rgba_args.add_term(',', VlcCssTerm::numeric(VlcCssTermType::None, 0.5));
        let decl_bg = VlcCssDeclaration::new(
            "background-color",
            VlcCssExpr::new(VlcCssTerm::function("rgba", rgba_args)),
        );
        webvtt_FillStyleFromCssDeclaration(Some(&decl_bg), Some(&mut style));
        assert_eq!(style.background_color, 0x000A_141E);
        assert_eq!(style.background_alpha, (0.5_f32 * 255.0_f32) as u8);
        assert_ne!(style.style_flags & STYLE_BACKGROUND, 0);
        assert_ne!(
            style.features & (STYLE_HAS_BACKGROUND_COLOR | STYLE_HAS_BACKGROUND_ALPHA | STYLE_HAS_FLAGS),
            0
        );
    }

    #[test]
    fn fills_font_properties_and_decorations() {
        let mut style = TextStyle::empty();

        let mut fam_expr = VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::String, "DejaVu Sans"));
        fam_expr.add_term(',', VlcCssTerm::text(VlcCssTermType::Identifier, "sans-serif"));
        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new("font-family", fam_expr),
            &mut style,
        );
        assert_eq!(style.fontname.as_deref(), Some("\"DejaVu Sans\", sans-serif"));

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "font-weight",
                VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::None, 700.0)),
            ),
            &mut style,
        );
        assert_ne!(style.style_flags & STYLE_BOLD, 0);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "font-weight",
                VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::None, 400.0)),
            ),
            &mut style,
        );
        assert_eq!(style.style_flags & STYLE_BOLD, 0);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "font-style",
                VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::Identifier, "italic")),
            ),
            &mut style,
        );
        assert_ne!(style.style_flags & STYLE_ITALIC, 0);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "text-decoration",
                VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::String, "underline")),
            ),
            &mut style,
        );
        assert_ne!(style.style_flags & STYLE_UNDERLINE, 0);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "text-decoration",
                VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::String, "none")),
            ),
            &mut style,
        );
        assert_eq!(style.style_flags & (STYLE_UNDERLINE | STYLE_STRIKEOUT), 0);
    }

    #[test]
    fn fills_outline_shadow_font_size_and_wrap() {
        let mut style = TextStyle::empty();

        let mut shadow_expr = VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::Pixels, 2.0));
        shadow_expr.add_term(' ', VlcCssTerm::numeric(VlcCssTermType::Pixels, 2.0));
        shadow_expr.add_term(' ', VlcCssTerm::text(VlcCssTermType::Identifier, "Red"));
        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new("text-shadow", shadow_expr),
            &mut style,
        );
        assert_eq!(style.shadow_width, 2);
        assert_eq!(style.shadow_color, 0x00FF_0000);
        assert_eq!(style.shadow_alpha, STYLE_ALPHA_OPAQUE);
        assert_ne!(style.style_flags & STYLE_SHADOW, 0);

        let mut outline_expr = VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::Pixels, 3.0));
        outline_expr.add_term(' ', VlcCssTerm::text(VlcCssTermType::Identifier, "solid"));
        outline_expr.add_term(' ', VlcCssTerm::text(VlcCssTermType::HexColor, "#00FF00"));
        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new("outline", outline_expr),
            &mut style,
        );
        assert_eq!(style.outline_width, 3);
        assert_eq!(style.outline_color, 0x0000_FF00);
        assert_ne!(style.style_flags & STYLE_OUTLINE, 0);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "font-size",
                VlcCssExpr::new(VlcCssTerm::numeric(VlcCssTermType::Ems, 1.06)),
            ),
            &mut style,
        );
        assert!((style.font_relsize - 5.33).abs() < 1e-4);

        webvtt_fill_style_from_css_declaration(
            &VlcCssDeclaration::new(
                "white-space",
                VlcCssExpr::new(VlcCssTerm::text(VlcCssTermType::Identifier, "nowrap")),
            ),
            &mut style,
        );
        assert_eq!(style.wrap_info, StyleWrap::None);
    }

    #[test]
    fn handles_null_or_empty_declarations_safely() {
        let mut style = TextStyle::new_default();
        let snapshot = style.clone();

        webvtt_FillStyleFromCssDeclaration(None, Some(&mut style));
        assert_eq!(style, snapshot);

        let empty_decl = VlcCssDeclaration::default();
        webvtt_fill_style_from_css_declaration(&empty_decl, &mut style);
        assert_eq!(style, snapshot);

        let no_expr = VlcCssDeclaration {
            property: Some("color".to_string()),
            expr: None,
            next: None,
        };
        webvtt_fill_style_from_css_declaration(&no_expr, &mut style);
        assert_eq!(style, snapshot);
    }
}
