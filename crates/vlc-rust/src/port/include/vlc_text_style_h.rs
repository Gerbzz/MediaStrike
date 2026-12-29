//! Pure-Rust port of `videolan/vlc` `include/vlc_text_style.h` (with semantics
//! from `src/misc/text_style.c`).
//!
//! Upstream provenance:
//! - File: `include/vlc_text_style.h`
//! - Copyright (C) 1999-2010 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, basOS G
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later.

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
///
/// `Default::default()` produces a zero-filled style equivalent to
/// `text_style_Create(STYLE_NO_DEFAULTS)`. Use [`TextStyle::new`] for VLC's
/// default text style (`text_style_New()`).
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

    /// Line-breaking mode (`e_wrapinfo`).
    pub wrap_info: StyleWrap,
    /// Blending mode (`e_blending_mode`).
    pub blending_mode: StyleBlendingMode,
}

/// C-style type alias for [`TextStyle`].
pub type text_style_t = TextStyle;

impl TextStyle {
    /// Creates a default text style (`text_style_New()`).
    pub fn new() -> Self {
        Self::create(STYLE_FULLY_SET)
    }

    /// Creates a text style (`text_style_Create`).
    ///
    /// Pass [`STYLE_NO_DEFAULTS`] for a zero-filled style, or [`STYLE_FULLY_SET`]
    /// (or any non-zero value) for VLC's sensible defaults.
    pub fn create(defaults: u16) -> Self {
        if defaults == STYLE_NO_DEFAULTS {
            return Self::default();
        }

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

    /// Copies `src` into `self` (`text_style_Copy`).
    pub fn copy_from(&mut self, src: &Self) -> &mut Self {
        *self = src.clone();
        self
    }

    /// Duplicates this text style (`text_style_Duplicate`).
    pub fn duplicate(&self) -> Self {
        self.clone()
    }

    /// Merges non-default values from `src` into `self` (`text_style_Merge`).
    ///
    /// When `override_existing` is `true`, non-default fields from `src` overwrite
    /// existing non-default fields on `self`.
    pub fn merge(&mut self, src: &Self, override_existing: bool) {
        if let Some(ref font) = src.fontname {
            if self.fontname.is_none() || override_existing {
                self.fontname = Some(font.clone());
            }
        }

        if let Some(ref monofont) = src.monofontname {
            if self.monofontname.is_none() || override_existing {
                self.monofontname = Some(monofont.clone());
            }
        }

        if src.features != STYLE_NO_DEFAULTS {
            macro_rules! merge_feature {
                ($field:ident, $flag:expr) => {
                    if (src.features & $flag) != 0
                        && (override_existing || (self.features & $flag) == 0)
                    {
                        self.$field = src.$field;
                    }
                };
            }

            merge_feature!(font_color, STYLE_HAS_FONT_COLOR);
            merge_feature!(font_alpha, STYLE_HAS_FONT_ALPHA);
            merge_feature!(outline_color, STYLE_HAS_OUTLINE_COLOR);
            merge_feature!(outline_alpha, STYLE_HAS_OUTLINE_ALPHA);
            merge_feature!(shadow_color, STYLE_HAS_SHADOW_COLOR);
            merge_feature!(shadow_alpha, STYLE_HAS_SHADOW_ALPHA);
            merge_feature!(background_color, STYLE_HAS_BACKGROUND_COLOR);
            merge_feature!(background_alpha, STYLE_HAS_BACKGROUND_ALPHA);
            merge_feature!(wrap_info, STYLE_HAS_WRAP_INFO);
            merge_feature!(blending_mode, STYLE_HAS_BLENDING_MODE);

            self.features |= src.features;
            self.style_flags |= src.style_flags;
        }

        if src.font_relsize > 0.0 && (override_existing || self.font_relsize <= 0.0) {
            self.font_relsize = src.font_relsize;
        }
        if src.font_size > 0 && (override_existing || self.font_size <= 0) {
            self.font_size = src.font_size;
        }
        if src.outline_width > 0 && (override_existing || self.outline_width <= 0) {
            self.outline_width = src.outline_width;
        }
        if src.shadow_width > 0 && (override_existing || self.shadow_width <= 0) {
            self.shadow_width = src.shadow_width;
        }
        if src.spacing > 0 && (override_existing || self.spacing <= 0) {
            self.spacing = src.spacing;
        }
    }

    /// Returns `true` if all bits in `feature_mask` are enabled in `features`.
    pub const fn has_feature(&self, feature_mask: u16) -> bool {
        (self.features & feature_mask) == feature_mask
    }

    /// Returns `true` if all bits in `flag_mask` are enabled in `style_flags`.
    pub const fn has_style_flag(&self, flag_mask: u16) -> bool {
        (self.style_flags & flag_mask) == flag_mask
    }
}

/// Text segment ruby annotation for subtitles (`text_segment_ruby_t`).
#[derive(Debug, Eq, PartialEq, Default)]
pub struct TextSegmentRuby {
    pub base: String,
    pub rt: String,
    pub next: Option<Box<TextSegmentRuby>>,
}

/// C-style type alias for [`TextSegmentRuby`].
pub type text_segment_ruby_t = TextSegmentRuby;

impl TextSegmentRuby {
    /// Creates a new ruby annotation node (`text_segment_ruby_New`).
    pub fn new(base: impl Into<String>, rt: impl Into<String>) -> Self {
        Self {
            base: base.into(),
            rt: rt.into(),
            next: None,
        }
    }

    /// Deep-copies this ruby node and its `next` chain iteratively.
    pub fn copy_chain(&self) -> Box<Self> {
        let mut head = Box::new(Self {
            base: self.base.clone(),
            rt: self.rt.clone(),
            next: None,
        });
        let mut tail = &mut head;
        let mut cur = self.next.as_deref();
        while let Some(node) = cur {
            let new_node = Box::new(Self {
                base: node.base.clone(),
                rt: node.rt.clone(),
                next: None,
            });
            tail.next = Some(new_node);
            tail = tail.next.as_mut().expect("just inserted next node");
            cur = node.next.as_deref();
        }
        head
    }
}

impl Clone for TextSegmentRuby {
    fn clone(&self) -> Self {
        *self.copy_chain()
    }
}

impl Drop for TextSegmentRuby {
    fn drop(&mut self) {
        // Drain linked nodes iteratively to avoid recursive stack overflow on long chains.
        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Formatted text segment for subtitles (`text_segment_t`).
#[derive(Debug, PartialEq, Default)]
pub struct TextSegment {
    /// Text string of the segment (`psz_text`).
    pub text: Option<String>,
    /// Style applied to this segment (`style`).
    pub style: Option<Box<TextStyle>>,
    /// Next segment in the chain (`p_next`).
    pub next: Option<Box<TextSegment>>,
    /// Ruby annotations attached to this segment (`p_ruby`).
    pub ruby: Option<Box<TextSegmentRuby>>,
}

/// C-style type alias for [`TextSegment`].
pub type text_segment_t = TextSegment;

impl TextSegment {
    /// Creates a new text segment duplicating `text` (`text_segment_New`).
    pub fn new(text: Option<&str>) -> Self {
        Self {
            text: text.map(str::to_owned),
            style: None,
            next: None,
            ruby: None,
        }
    }

    /// Creates a new text segment with no text and a duplicated `style`
    /// (`text_segment_NewInheritStyle`).
    pub fn new_inherit_style(style: &TextStyle) -> Self {
        Self {
            text: None,
            style: Some(Box::new(style.duplicate())),
            next: None,
            ruby: None,
        }
    }

    /// Creates a text segment from a ruby chain and builds the concatenated base
    /// fallback string (`text_segment_FromRuby`).
    pub fn from_ruby(ruby: Option<Box<TextSegmentRuby>>) -> Self {
        let mut fallback = String::new();
        let mut cur = ruby.as_deref();
        while let Some(node) = cur {
            fallback.push_str(&node.base);
            cur = node.next.as_deref();
        }

        Self {
            text: Some(fallback),
            style: None,
            next: None,
            ruby,
        }
    }

    /// Deep-copies this segment and its entire `next` chain iteratively (`text_segment_Copy`).
    pub fn copy_chain(&self) -> Box<Self> {
        let clone_single = |seg: &Self| -> Box<Self> {
            Box::new(Self {
                text: seg.text.clone(),
                style: seg.style.as_deref().map(|s| Box::new(s.duplicate())),
                next: None,
                ruby: seg.ruby.as_deref().map(TextSegmentRuby::copy_chain),
            })
        };

        let mut head = clone_single(self);
        let mut tail = &mut head;
        let mut cur = self.next.as_deref();
        while let Some(node) = cur {
            tail.next = Some(clone_single(node));
            tail = tail.next.as_mut().expect("just inserted next segment");
            cur = node.next.as_deref();
        }
        head
    }
}

impl Clone for TextSegment {
    fn clone(&self) -> Self {
        *self.copy_chain()
    }
}

impl Drop for TextSegment {
    fn drop(&mut self) {
        // Drain linked segments iteratively to avoid recursive stack overflow on long chains.
        let mut cur = self.next.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

/// Creates a default text style (`text_style_New`).
pub fn text_style_new() -> TextStyle {
    TextStyle::new()
}

/// C-named wrapper for [`text_style_new`].
pub fn text_style_New() -> TextStyle {
    TextStyle::new()
}

/// Creates a text style with optional defaults (`text_style_Create`).
pub fn text_style_create(defaults: i32) -> TextStyle {
    if defaults == STYLE_NO_DEFAULTS as i32 {
        TextStyle::create(STYLE_NO_DEFAULTS)
    } else {
        TextStyle::create(STYLE_FULLY_SET)
    }
}

/// C-named wrapper for [`text_style_create`].
pub fn text_style_Create(defaults: i32) -> TextStyle {
    text_style_create(defaults)
}

/// Copies `src` into `dst` (`text_style_Copy`).
pub fn text_style_copy<'a>(dst: &'a mut TextStyle, src: Option<&TextStyle>) -> &'a mut TextStyle {
    if let Some(src) = src {
        dst.copy_from(src);
    }
    dst
}

/// C-named wrapper for [`text_style_copy`].
pub fn text_style_Copy<'a>(dst: &'a mut TextStyle, src: Option<&TextStyle>) -> &'a mut TextStyle {
    text_style_copy(dst, src)
}

/// Duplicates an optional text style (`text_style_Duplicate`).
pub fn text_style_duplicate(src: Option<&TextStyle>) -> Option<TextStyle> {
    src.map(TextStyle::duplicate)
}

/// C-named wrapper for [`text_style_duplicate`].
pub fn text_style_Duplicate(src: Option<&TextStyle>) -> Option<TextStyle> {
    text_style_duplicate(src)
}

/// Merges `src` into `dst` (`text_style_Merge`).
pub fn text_style_merge(dst: &mut TextStyle, src: &TextStyle, override_existing: bool) {
    dst.merge(src, override_existing);
}

/// C-named wrapper for [`text_style_merge`].
pub fn text_style_Merge(dst: &mut TextStyle, src: &TextStyle, override_existing: bool) {
    text_style_merge(dst, src, override_existing);
}

/// Drops a boxed text style (`text_style_Delete`).
pub fn text_style_delete(_style: Option<Box<TextStyle>>) {}

/// C-named wrapper for [`text_style_delete`].
pub fn text_style_Delete(style: Option<Box<TextStyle>>) {
    text_style_delete(style);
}

/// Creates a new text segment (`text_segment_New`).
pub fn text_segment_new(text: Option<&str>) -> TextSegment {
    TextSegment::new(text)
}

/// C-named wrapper for [`text_segment_new`].
pub fn text_segment_New(text: Option<&str>) -> TextSegment {
    TextSegment::new(text)
}

/// Creates a new text segment inheriting `style` (`text_segment_NewInheritStyle`).
pub fn text_segment_new_inherit_style(style: Option<&TextStyle>) -> Option<TextSegment> {
    style.map(TextSegment::new_inherit_style)
}

/// C-named wrapper for [`text_segment_new_inherit_style`].
pub fn text_segment_NewInheritStyle(style: Option<&TextStyle>) -> Option<TextSegment> {
    text_segment_new_inherit_style(style)
}

/// Drops a single text segment (`text_segment_Delete`).
pub fn text_segment_delete(_segment: Option<Box<TextSegment>>) {}

/// C-named wrapper for [`text_segment_delete`].
pub fn text_segment_Delete(segment: Option<Box<TextSegment>>) {
    text_segment_delete(segment);
}

/// Destroys a chain of text segments iteratively (`text_segment_ChainDelete`).
pub fn text_segment_chain_delete(mut segment: Option<Box<TextSegment>>) {
    while let Some(mut cur) = segment {
        segment = cur.next.take();
    }
}

/// C-named wrapper for [`text_segment_chain_delete`].
pub fn text_segment_ChainDelete(segment: Option<Box<TextSegment>>) {
    text_segment_chain_delete(segment);
}

/// Deep-copies a text segment chain (`text_segment_Copy`).
pub fn text_segment_copy(src: Option<&TextSegment>) -> Option<Box<TextSegment>> {
    src.map(TextSegment::copy_chain)
}

/// C-named wrapper for [`text_segment_copy`].
pub fn text_segment_Copy(src: Option<&TextSegment>) -> Option<Box<TextSegment>> {
    text_segment_copy(src)
}

/// Creates a ruby annotation node (`text_segment_ruby_New`).
pub fn text_segment_ruby_new(base: &str, rt: &str) -> TextSegmentRuby {
    TextSegmentRuby::new(base, rt)
}

/// C-named wrapper for [`text_segment_ruby_new`].
pub fn text_segment_ruby_New(base: &str, rt: &str) -> TextSegmentRuby {
    TextSegmentRuby::new(base, rt)
}

/// Destroys a chain of ruby annotation nodes iteratively (`text_segment_ruby_ChainDelete`).
pub fn text_segment_ruby_chain_delete(mut ruby: Option<Box<TextSegmentRuby>>) {
    while let Some(mut cur) = ruby {
        ruby = cur.next.take();
    }
}

/// C-named wrapper for [`text_segment_ruby_chain_delete`].
pub fn text_segment_ruby_ChainDelete(ruby: Option<Box<TextSegmentRuby>>) {
    text_segment_ruby_chain_delete(ruby);
}

/// Creates a text segment from a ruby chain with fallback text (`text_segment_FromRuby`).
pub fn text_segment_from_ruby(ruby: Option<Box<TextSegmentRuby>>) -> TextSegment {
    TextSegment::from_ruby(ruby)
}

/// C-named wrapper for [`text_segment_from_ruby`].
pub fn text_segment_FromRuby(ruby: Option<Box<TextSegmentRuby>>) -> TextSegment {
    TextSegment::from_ruby(ruby)
}

/// Named HTML/CSS colors from VLC `src/misc/text_style.c` (`p_html_colors`).
const HTML_COLORS: &[(&str, u32)] = &[
    // Official HTML colors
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
    // Extended CSS/X11 colors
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
        // Missing closing ')'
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

/// Parses an HTML color string into an ARGB `u32` (`0xAARRGGBB`).
///
/// Supports:
/// - Standard HTML/CSS color names (case-insensitive, e.g. `"Red"`, `"cyan"`)
/// - Hexadecimal strings `[#]RRGGBB` and `[#]RRGGBBAA`
/// - Functional decimal notation `rgb(RRR,GGG,BBB)` and `rgba(RRR,GGG,BBB,AAA)`
pub fn parse_html_color(value: &str) -> Option<u32> {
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

/// C-compatible wrapper for [`parse_html_color`] (`vlc_html_color`).
pub fn vlc_html_color(value: &str, ok: Option<&mut bool>) -> u32 {
    match parse_html_color(value) {
        Some(color) => {
            if let Some(flag) = ok {
                *flag = true;
            }
            color
        }
        None => {
            if let Some(flag) = ok {
                *flag = false;
            }
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_style_defaults_and_zero_init() {
        let zeroed = text_style_create(STYLE_NO_DEFAULTS as i32);
        assert_eq!(zeroed.features, STYLE_NO_DEFAULTS);
        assert_eq!(zeroed.style_flags, 0);
        assert_eq!(zeroed.font_size, 0);
        assert_eq!(zeroed.font_alpha, 0);

        let default_style = text_style_new();
        assert_eq!(default_style.features, STYLE_FULLY_SET);
        assert_eq!(default_style.style_flags, STYLE_OUTLINE);
        assert_eq!(default_style.font_size, STYLE_DEFAULT_FONT_SIZE);
        assert_eq!(default_style.font_relsize, STYLE_DEFAULT_REL_FONT_SIZE);
        assert_eq!(default_style.font_color, 0x00FF_FFFF);
        assert_eq!(default_style.font_alpha, STYLE_ALPHA_OPAQUE);
        assert_eq!(default_style.shadow_color, 0x0080_8080);
        assert_eq!(default_style.outline_width, 1);
        assert_eq!(default_style.spacing, -1);
    }

    #[test]
    fn text_style_merge_respects_override_and_feature_masks() {
        let mut dst = TextStyle::create(STYLE_NO_DEFAULTS);
        dst.fontname = Some("Arial".to_owned());
        dst.features = STYLE_HAS_FONT_COLOR;
        dst.font_color = 0x0011_2233;
        dst.font_size = 24;

        let mut src = TextStyle::create(STYLE_NO_DEFAULTS);
        src.fontname = Some("DejaVu Sans".to_owned());
        src.monofontname = Some("DejaVu Sans Mono".to_owned());
        src.features = STYLE_HAS_FONT_COLOR | STYLE_HAS_FONT_ALPHA | STYLE_HAS_WRAP_INFO;
        src.style_flags = STYLE_BOLD | STYLE_ITALIC;
        src.font_color = 0x00AA_BBCC;
        src.font_alpha = 0x80;
        src.wrap_info = StyleWrap::Char;
        src.font_size = 32;
        src.outline_width = 2;

        // Without override: existing fontname, font_color, and positive font_size are kept.
        dst.merge(&src, false);
        assert_eq!(dst.fontname.as_deref(), Some("Arial"));
        assert_eq!(dst.monofontname.as_deref(), Some("DejaVu Sans Mono"));
        assert_eq!(dst.font_color, 0x0011_2233);
        assert_eq!(dst.font_alpha, 0x80);
        assert_eq!(dst.wrap_info, StyleWrap::Char);
        assert_eq!(dst.font_size, 24);
        assert_eq!(dst.outline_width, 2);
        assert!(dst.has_style_flag(STYLE_BOLD | STYLE_ITALIC));

        // With override: src overwrites existing non-default fields.
        dst.merge(&src, true);
        assert_eq!(dst.fontname.as_deref(), Some("DejaVu Sans"));
        assert_eq!(dst.font_color, 0x00AA_BBCC);
        assert_eq!(dst.font_size, 32);
    }

    #[test]
    fn text_segment_ruby_and_chain_copy() {
        let mut r1 = Box::new(text_segment_ruby_new("漢", "かん"));
        let r2 = Box::new(text_segment_ruby_new("字", "じ"));
        r1.next = Some(r2);

        let mut style = TextStyle::new();
        style.style_flags |= STYLE_BOLD;

        let mut seg1 = text_segment_from_ruby(Some(r1));
        seg1.style = Some(Box::new(style.clone()));

        let mut seg2 = text_segment_new_inherit_style(Some(&style)).expect("valid style");
        seg2.text = Some(" tail".to_owned());
        seg1.next = Some(Box::new(seg2));

        assert_eq!(seg1.text.as_deref(), Some("漢字"));

        let copied = text_segment_copy(Some(&seg1)).expect("copied chain");
        assert_eq!(copied.text.as_deref(), Some("漢字"));
        assert_eq!(copied.ruby.as_ref().map(|r| r.rt.as_str()), Some("かん"));
        assert_eq!(
            copied.next.as_ref().and_then(|n| n.text.as_deref()),
            Some(" tail")
        );
        assert_eq!(
            copied
                .next
                .as_ref()
                .and_then(|n| n.style.as_ref())
                .map(|s| s.style_flags),
            Some(STYLE_OUTLINE | STYLE_BOLD)
        );
    }

    #[test]
    fn html_color_parsing_formats() {
        let mut ok = false;

        assert_eq!(vlc_html_color("#FF8000", Some(&mut ok)), 0xFFFF_8000);
        assert!(ok);

        assert_eq!(vlc_html_color("112233", Some(&mut ok)), 0xFF11_2233);
        assert!(ok);

        assert_eq!(vlc_html_color("#11223344", Some(&mut ok)), 0x4411_2233);
        assert!(ok);

        assert_eq!(vlc_html_color("rgb(10, 20, 30)", Some(&mut ok)), 0xFF0A_141E);
        assert!(ok);

        assert_eq!(
            vlc_html_color("rgba(10,20,30,128)", Some(&mut ok)),
            0x800A_141E
        );
        assert!(ok);

        assert_eq!(vlc_html_color("rebeccapurple", Some(&mut ok)), 0xFF66_3399);
        assert!(ok);

        assert_eq!(vlc_html_color("Cyan", Some(&mut ok)), 0xFF00_FFFF);
        assert!(ok);

        // Invalid inputs
        assert_eq!(vlc_html_color("#Red", Some(&mut ok)), 0);
        assert!(!ok);
        assert_eq!(vlc_html_color("#12345", Some(&mut ok)), 0);
        assert!(!ok);
        assert_eq!(vlc_html_color("", Some(&mut ok)), 0);
        assert!(!ok);
    }
}
