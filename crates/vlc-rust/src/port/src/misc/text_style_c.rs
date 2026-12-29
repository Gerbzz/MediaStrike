//! Pure-Rust port of `videolan/vlc` `src/misc/text_style.c` (and accompanying
//! public definitions from `include/vlc_text_style.h`).
//!
//! Copyright (C) 1999-2010 VLC authors and VideoLAN
//! Author: basOS G
//!
//! Licensed under the GNU Lesser General Public License as published by the
//! Free Software Foundation; either version 2.1 of the License, or (at your
//! option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use crate::prelude::*;

pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

/* Features flags for `TextStyle::i_features` */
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

/* Style flags for `TextStyle::i_style_flags` */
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

/// Line-breaking mode (`e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleWrapInfo {
    /// Breaks on whitespace or fallback on char.
    #[default]
    Default = 0,
    /// Breaks at character level only.
    Char = 1,
    /// No line breaks (except explicit ones).
    None = 2,
}

pub const STYLE_WRAP_DEFAULT: StyleWrapInfo = StyleWrapInfo::Default;
pub const STYLE_WRAP_CHAR: StyleWrapInfo = StyleWrapInfo::Char;
pub const STYLE_WRAP_NONE: StyleWrapInfo = StyleWrapInfo::None;

/// Blending style (`e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleBlendingMode {
    /// Overlay blending style.
    #[default]
    Default = 0,
    /// Knockout blending style.
    Transparent = 1,
}

pub const STYLE_BLENDING_DEFAULT: StyleBlendingMode = StyleBlendingMode::Default;
pub const STYLE_BLENDING_TRANSPARENT: StyleBlendingMode = StyleBlendingMode::Transparent;

/// Named HTML colors (`p_html_colors` in `src/misc/text_style.c`).
pub const HTML_COLORS: &[(&str, u32)] = &[
    /* Official html colors */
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
    /* Common ones */
    ("AliceBlue", 0xF0F8FF),
    ("AntiqueWhite", 0xFAEBD7),
    ("Aqua", 0x00FFFF),
    ("Aquamarine", 0x7FFFD4),
    ("Azure", 0xF0FFFF),
    ("Beige", 0xF5F5DC),
    ("Bisque", 0xFFE4C4),
    ("Black", 0x000000),
    ("BlanchedAlmond", 0xFFEBCD),
    ("Blue", 0x0000FF),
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
    ("Fuchsia", 0xFF00FF),
    ("Gainsboro", 0xDCDCDC),
    ("GhostWhite", 0xF8F8FF),
    ("Gold", 0xFFD700),
    ("GoldenRod", 0xDAA520),
    ("Gray", 0x808080),
    ("Grey", 0x808080),
    ("Green", 0x008000),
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
    ("Lime", 0x00FF00),
    ("LimeGreen", 0x32CD32),
    ("Linen", 0xFAF0E6),
    ("Magenta", 0xFF00FF),
    ("Maroon", 0x800000),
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
    ("Navy", 0x000080),
    ("OldLace", 0xFDF5E6),
    ("Olive", 0x808000),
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
    ("Purple", 0x800080),
    ("RebeccaPurple", 0x663399),
    ("Red", 0xFF0000),
    ("RosyBrown", 0xBC8F8F),
    ("RoyalBlue", 0x4169E1),
    ("SaddleBrown", 0x8B4513),
    ("Salmon", 0xFA8072),
    ("SandyBrown", 0xF4A460),
    ("SeaGreen", 0x2E8B57),
    ("SeaShell", 0xFFF5EE),
    ("Sienna", 0xA0522D),
    ("Silver", 0xC0C0C0),
    ("SkyBlue", 0x87CEEB),
    ("SlateBlue", 0x6A5ACD),
    ("SlateGray", 0x708090),
    ("SlateGrey", 0x708090),
    ("Snow", 0xFFFAFA),
    ("SpringGreen", 0x00FF7F),
    ("SteelBlue", 0x4682B4),
    ("Tan", 0xD2B48C),
    ("Teal", 0x008080),
    ("Thistle", 0xD8BFD8),
    ("Tomato", 0xFF6347),
    ("Turquoise", 0x40E0D0),
    ("Violet", 0xEE82EE),
    ("Wheat", 0xF5DEB3),
    ("White", 0xFFFFFF),
    ("WhiteSmoke", 0xF5F5F5),
    ("Yellow", 0xFFFF00),
    ("YellowGreen", 0x9ACD32),
];

/// Text style (`text_style_t`).
#[derive(Debug, Clone, PartialEq, Default)]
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

    pub e_wrapinfo: StyleWrapInfo,
    pub e_blending_mode: StyleBlendingMode,
}

pub type text_style_t = TextStyle;

impl TextStyle {
    /// Creates a default text style (`text_style_New`).
    pub fn new() -> Self {
        Self::create(STYLE_FULLY_SET as i32)
    }

    /// Creates a text style (`text_style_Create`).
    ///
    /// Pass `STYLE_NO_DEFAULTS as i32` for a zero-filled object, or
    /// `STYLE_FULLY_SET as i32` (or anything else) for sensible defaults.
    pub fn create(i_defaults: i32) -> Self {
        if i_defaults == STYLE_NO_DEFAULTS as i32 {
            return Self::default();
        }

        Self {
            psz_fontname: None,
            psz_monofontname: None,
            i_features: STYLE_FULLY_SET,
            i_style_flags: STYLE_OUTLINE,
            f_font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            i_font_size: STYLE_DEFAULT_FONT_SIZE,
            i_font_color: 0xffffff,
            i_font_alpha: STYLE_ALPHA_OPAQUE,
            i_outline_color: 0x000000,
            i_outline_alpha: STYLE_ALPHA_OPAQUE,
            i_shadow_color: 0x808080,
            i_shadow_alpha: STYLE_ALPHA_OPAQUE,
            i_background_color: 0x000000,
            i_background_alpha: STYLE_ALPHA_OPAQUE,
            i_outline_width: 1,
            i_shadow_width: 0,
            i_spacing: -1,
            e_wrapinfo: StyleWrapInfo::Default,
            e_blending_mode: StyleBlendingMode::Default,
        }
    }

    /// Merges `src` into `self` (`text_style_Merge`).
    pub fn merge(&mut self, src: &Self, b_override: bool) {
        if let Some(ref fontname) = src.psz_fontname
            && (self.psz_fontname.is_none() || b_override)
        {
            self.psz_fontname = Some(fontname.clone());
        }

        if let Some(ref monofontname) = src.psz_monofontname
            && (self.psz_monofontname.is_none() || b_override)
        {
            self.psz_monofontname = Some(monofontname.clone());
        }

        if src.i_features != STYLE_NO_DEFAULTS {
            macro_rules! merge_feature {
                ($field:ident, $flag:expr) => {
                    if (src.i_features & $flag) != 0 && (b_override || (self.i_features & $flag) == 0) {
                        self.$field = src.$field;
                    }
                };
            }

            merge_feature!(i_font_color, STYLE_HAS_FONT_COLOR);
            merge_feature!(i_font_alpha, STYLE_HAS_FONT_ALPHA);
            merge_feature!(i_outline_color, STYLE_HAS_OUTLINE_COLOR);
            merge_feature!(i_outline_alpha, STYLE_HAS_OUTLINE_ALPHA);
            merge_feature!(i_shadow_color, STYLE_HAS_SHADOW_COLOR);
            merge_feature!(i_shadow_alpha, STYLE_HAS_SHADOW_ALPHA);
            merge_feature!(i_background_color, STYLE_HAS_BACKGROUND_COLOR);
            merge_feature!(i_background_alpha, STYLE_HAS_BACKGROUND_ALPHA);
            merge_feature!(e_wrapinfo, STYLE_HAS_WRAP_INFO);
            merge_feature!(e_blending_mode, STYLE_HAS_BLENDING_MODE);

            self.i_features |= src.i_features;
            self.i_style_flags |= src.i_style_flags;
        }

        if src.f_font_relsize > 0.0 && (b_override || self.f_font_relsize <= 0.0) {
            self.f_font_relsize = src.f_font_relsize;
        }
        if src.i_font_size > 0 && (b_override || self.i_font_size <= 0) {
            self.i_font_size = src.i_font_size;
        }
        if src.i_outline_width > 0 && (b_override || self.i_outline_width <= 0) {
            self.i_outline_width = src.i_outline_width;
        }
        if src.i_shadow_width > 0 && (b_override || self.i_shadow_width <= 0) {
            self.i_shadow_width = src.i_shadow_width;
        }
        if src.i_spacing > 0 && (b_override || self.i_spacing <= 0) {
            self.i_spacing = src.i_spacing;
        }
    }
}

pub fn text_style_New() -> TextStyle {
    TextStyle::new()
}

pub fn text_style_Create(i_defaults: i32) -> TextStyle {
    TextStyle::create(i_defaults)
}

pub fn text_style_Copy<'a>(dst: &'a mut TextStyle, src: Option<&TextStyle>) -> &'a mut TextStyle {
    if let Some(src) = src {
        *dst = src.clone();
    }
    dst
}

pub fn text_style_Merge(dst: &mut TextStyle, src: &TextStyle, b_override: bool) {
    dst.merge(src, b_override);
}

pub fn text_style_Duplicate(src: Option<&TextStyle>) -> Option<TextStyle> {
    src.cloned()
}

pub fn text_style_Delete(_style: Option<TextStyle>) {}

/// Text segment ruby annotation (`text_segment_ruby_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegmentRuby {
    pub psz_base: String,
    pub psz_rt: String,
    pub p_next: Option<Box<TextSegmentRuby>>,
}

pub type text_segment_ruby_t = TextSegmentRuby;

impl Drop for TextSegmentRuby {
    fn drop(&mut self) {
        let mut current = self.p_next.take();
        while let Some(mut node) = current {
            current = node.p_next.take();
        }
    }
}

impl TextSegmentRuby {
    pub fn new(base: &str, rt: &str) -> Self {
        Self {
            psz_base: base.to_owned(),
            psz_rt: rt.to_owned(),
            p_next: None,
        }
    }

    /// Deep-copies this ruby chain iteratively (`text_segment_ruby_Duplicate`).
    pub fn duplicate_chain(&self) -> Box<Self> {
        let mut head = Box::new(Self::new(&self.psz_base, &self.psz_rt));
        let mut tail = head.as_mut();
        let mut cur = self.p_next.as_deref();
        while let Some(node) = cur {
            let next_box = Box::new(Self::new(&node.psz_base, &node.psz_rt));
            tail = tail.p_next.insert(next_box).as_mut();
            cur = node.p_next.as_deref();
        }
        head
    }
}

pub fn text_segment_ruby_ChainDelete(_ruby: Option<Box<TextSegmentRuby>>) {}

pub fn text_segment_ruby_New(base: &str, rt: &str) -> TextSegmentRuby {
    TextSegmentRuby::new(base, rt)
}

/// Text segment for subtitles (`text_segment_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TextSegment {
    pub psz_text: Option<String>,
    pub style: Option<TextStyle>,
    pub p_next: Option<Box<TextSegment>>,
    pub p_ruby: Option<Box<TextSegmentRuby>>,
}

pub type text_segment_t = TextSegment;

impl Drop for TextSegment {
    fn drop(&mut self) {
        let mut current = self.p_next.take();
        while let Some(mut node) = current {
            current = node.p_next.take();
        }
    }
}

impl TextSegment {
    pub fn new(text: Option<&str>) -> Self {
        Self {
            psz_text: text.map(str::to_owned),
            style: None,
            p_next: None,
            p_ruby: None,
        }
    }

    pub fn new_inherit_style(style: Option<&TextStyle>) -> Option<Self> {
        let style = style?;
        Some(Self {
            psz_text: None,
            style: Some(style.clone()),
            p_next: None,
            p_ruby: None,
        })
    }

    pub fn from_ruby(ruby: Option<Box<TextSegmentRuby>>) -> Self {
        let mut fallback = String::new();
        let mut cur = ruby.as_deref();
        while let Some(node) = cur {
            fallback.push_str(&node.psz_base);
            cur = node.p_next.as_deref();
        }
        Self {
            psz_text: Some(fallback),
            style: None,
            p_next: None,
            p_ruby: ruby,
        }
    }

    /// Deep-copies this segment and its entire chain (`text_segment_Copy`).
    pub fn copy_chain(&self) -> Box<Self> {
        let clone_single = |src: &TextSegment| -> Box<TextSegment> {
            Box::new(TextSegment {
                psz_text: src.psz_text.clone(),
                style: src.style.clone(),
                p_next: None,
                p_ruby: src.p_ruby.as_deref().map(TextSegmentRuby::duplicate_chain),
            })
        };

        let mut head = clone_single(self);
        let mut tail = head.as_mut();
        let mut cur = self.p_next.as_deref();
        while let Some(node) = cur {
            tail = tail.p_next.insert(clone_single(node)).as_mut();
            cur = node.p_next.as_deref();
        }
        head
    }
}

pub fn text_segment_New(text: Option<&str>) -> TextSegment {
    TextSegment::new(text)
}

pub fn text_segment_NewInheritStyle(style: Option<&TextStyle>) -> Option<TextSegment> {
    TextSegment::new_inherit_style(style)
}

pub fn text_segment_FromRuby(ruby: Option<Box<TextSegmentRuby>>) -> TextSegment {
    TextSegment::from_ruby(ruby)
}

pub fn text_segment_Delete(_segment: Option<TextSegment>) {}

pub fn text_segment_ChainDelete(_segment: Option<Box<TextSegment>>) {}

pub fn text_segment_Copy(src: Option<&TextSegment>) -> Option<Box<TextSegment>> {
    src.map(TextSegment::copy_chain)
}

/// Parses up to 3 ASCII decimal digits (after skipping optional ASCII whitespace),
/// mirroring `sscanf` `%3u` behavior for `rgb(...)` / `rgba(...)`.
fn parse_sscanf_u3(bytes: &[u8], pos: &mut usize) -> Option<u32> {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
    let start = *pos;
    let mut val: u32 = 0;
    let mut count = 0usize;
    while *pos < bytes.len() && count < 3 && bytes[*pos].is_ascii_digit() {
        val = val * 10 + u32::from(bytes[*pos] - b'0');
        *pos += 1;
        count += 1;
    }
    if *pos == start {
        None
    } else {
        Some(val)
    }
}

fn parse_rgb_function(value: &str) -> Option<u32> {
    let is_rgba = value.starts_with("rgba(");
    let prefix_len = if is_rgba {
        5
    } else if value.starts_with("rgb(") {
        4
    } else {
        return None;
    };

    let bytes = value.as_bytes();
    let mut pos = prefix_len;

    let r = parse_sscanf_u3(bytes, &mut pos)?;
    if bytes.get(pos).copied() != Some(b',') {
        return None;
    }
    pos += 1;

    let g = parse_sscanf_u3(bytes, &mut pos)?;
    if bytes.get(pos).copied() != Some(b',') {
        return None;
    }
    pos += 1;

    let b = parse_sscanf_u3(bytes, &mut pos)?;

    let a = if is_rgba {
        if bytes.get(pos).copied() != Some(b',') {
            return None;
        }
        pos += 1;
        parse_sscanf_u3(bytes, &mut pos)?
    } else {
        0xFF
    };

    if bytes.get(pos).copied() != Some(b')') {
        return None;
    }

    Some((a << 24) | (r << 16) | (g << 8) | b)
}

/// Parses an HTML color into an ARGB `u32` (`vlc_html_color`).
///
/// Supports:
/// - Hexadecimal colors of the form `[#]RRGGBB[AA]` (returned as `0xAARRGGBB`,
///   with `AA = 0xFF` when omitted).
/// - Decimal `rgb(RRR,GGG,BBB)` and `rgba(RRR,GGG,BBB,AAA)`.
/// - Standard case-insensitive HTML color names from [`HTML_COLORS`].
pub fn vlc_html_color(value: &str, ok: Option<&mut bool>) -> u32 {
    let mut color: u32 = 0;
    let mut success = false;

    let has_hash = value.starts_with('#');
    let hex_str = if has_hash { &value[1..] } else { value };

    if has_hash || hex_str.as_bytes().first().is_some_and(u8::is_ascii_hexdigit) {
        let hex_len = hex_str
            .as_bytes()
            .iter()
            .take_while(|b| b.is_ascii_hexdigit())
            .count();
        let rest = &hex_str[hex_len..];
        if rest.is_empty() || rest.as_bytes()[0].is_ascii_whitespace() {
            if let Ok(parsed) = u32::from_str_radix(&hex_str[..hex_len], 16) {
                match hex_len {
                    8 => {
                        color = (parsed << 24) | (parsed >> 8);
                        success = true;
                    }
                    6 => {
                        color = parsed | 0xFF00_0000;
                        success = true;
                    }
                    _ => {}
                }
            }
        }
    }

    if !success
        && !has_hash
        && value.starts_with("rgb")
        && let Some(parsed) = parse_rgb_function(value)
    {
        color = parsed;
        success = true;
    }

    if !success && !has_hash {
        for &(name, val) in HTML_COLORS {
            if value.eq_ignore_ascii_case(name) {
                // Assume opaque color since the table doesn't specify an alpha.
                color = val | 0xFF00_0000;
                success = true;
                break;
            }
        }
    }

    if let Some(ok_flag) = ok {
        *ok_flag = success;
    }

    color
}

/// Idiomatic Rust wrapper around [`vlc_html_color`].
pub fn parse_html_color(value: &str) -> Option<u32> {
    let mut ok = false;
    let color = vlc_html_color(value, Some(&mut ok));
    if ok { Some(color) } else { None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn style_create_defaults_and_no_defaults() {
        let blank = text_style_Create(STYLE_NO_DEFAULTS as i32);
        assert_eq!(blank.i_features, STYLE_NO_DEFAULTS);
        assert_eq!(blank.i_font_size, 0);
        assert_eq!(blank.i_font_alpha, 0);

        let def = text_style_New();
        assert_eq!(def.i_features, STYLE_FULLY_SET);
        assert_eq!(def.i_style_flags, STYLE_OUTLINE);
        assert_eq!(def.i_font_size, STYLE_DEFAULT_FONT_SIZE);
        assert_eq!(def.f_font_relsize, STYLE_DEFAULT_REL_FONT_SIZE);
        assert_eq!(def.i_font_color, 0xffffff);
        assert_eq!(def.i_font_alpha, STYLE_ALPHA_OPAQUE);
        assert_eq!(def.i_shadow_color, 0x808080);
        assert_eq!(def.i_outline_width, 1);
        assert_eq!(def.i_spacing, -1);
    }

    #[test]
    fn style_merge_respects_override_and_sizes() {
        let mut dst = text_style_Create(STYLE_NO_DEFAULTS as i32);
        dst.psz_fontname = Some("Sans".to_string());
        dst.i_features = STYLE_HAS_FONT_COLOR;
        dst.i_font_color = 0x112233;
        dst.i_font_size = 16;

        let mut src = text_style_Create(STYLE_NO_DEFAULTS as i32);
        src.psz_fontname = Some("Mono".to_string());
        src.psz_monofontname = Some("Courier".to_string());
        src.i_features = STYLE_HAS_FONT_COLOR | STYLE_HAS_OUTLINE_COLOR;
        src.i_style_flags = STYLE_BOLD;
        src.i_font_color = 0x445566;
        src.i_outline_color = 0xabcdef;
        src.i_font_size = 24;
        src.i_outline_width = 2;

        text_style_Merge(&mut dst, &src, false);
        assert_eq!(dst.psz_fontname.as_deref(), Some("Sans"));
        assert_eq!(dst.psz_monofontname.as_deref(), Some("Courier"));
        assert_eq!(dst.i_font_color, 0x112233);
        assert_eq!(dst.i_outline_color, 0xabcdef);
        assert_eq!(dst.i_font_size, 16);
        assert_eq!(dst.i_outline_width, 2);
        assert_eq!(dst.i_style_flags & STYLE_BOLD, STYLE_BOLD);

        text_style_Merge(&mut dst, &src, true);
        assert_eq!(dst.psz_fontname.as_deref(), Some("Mono"));
        assert_eq!(dst.i_font_color, 0x445566);
        assert_eq!(dst.i_font_size, 24);
    }

    #[test]
    fn segment_ruby_and_copy_chain() {
        let mut rb1 = text_segment_ruby_New("漢", "かん");
        let rb2 = text_segment_ruby_New("字", "じ");
        rb1.p_next = Some(Box::new(rb2));

        let mut seg1 = text_segment_FromRuby(Some(Box::new(rb1)));
        assert_eq!(seg1.psz_text.as_deref(), Some("漢字"));

        let mut seg2 = text_segment_NewInheritStyle(Some(&text_style_New())).unwrap();
        seg2.psz_text = Some(" world".to_string());
        seg1.p_next = Some(Box::new(seg2));

        let copied = text_segment_Copy(Some(&seg1)).unwrap();
        assert_eq!(copied.psz_text.as_deref(), Some("漢字"));
        assert_eq!(
            copied.p_ruby.as_deref().unwrap().p_next.as_deref().unwrap().psz_rt,
            "じ"
        );
        let copied_next = copied.p_next.as_deref().unwrap();
        assert_eq!(copied_next.psz_text.as_deref(), Some(" world"));
        assert_eq!(
            copied_next.style.as_ref().unwrap().i_font_size,
            STYLE_DEFAULT_FONT_SIZE
        );
    }

    #[test]
    fn html_color_parsing_hex_rgb_and_names() {
        assert_eq!(parse_html_color("#112233"), Some(0xFF11_2233));
        assert_eq!(parse_html_color("#11223380"), Some(0x8011_2233));
        assert_eq!(parse_html_color("AABBCC "), Some(0xFFAA_BBCC));
        assert_eq!(parse_html_color("#123"), None);
        assert_eq!(parse_html_color("rgb(10, 20, 30)"), Some(0xFF0A_141E));
        assert_eq!(parse_html_color("rgba(10,20,30,128)"), Some(0x800A_141E));
        assert_eq!(parse_html_color("rebeccapurple"), Some(0xFF66_3399));
        assert_eq!(parse_html_color("DARKORANGE"), Some(0xFFFF_8C00));
        assert_eq!(parse_html_color("notacolor"), None);

        let mut ok = true;
        let bad = vlc_html_color("", Some(&mut ok));
        assert!(!ok);
        assert_eq!(bad, 0);
    }
}
