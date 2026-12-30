//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/freetype.c`.
//!
//! Upstream provenance:
//! - Source: `modules/text_renderer/freetype/freetype.c` (plus companion definitions
//!   from `freetype.h`, `text_layout.h`, `platform_fonts.h`, and `blend/{blend,rgb,yuv}.h`)
//! - Copyright (C) 2002 - 2020 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module implements the VLC FreeType2 subpicture text renderer lifecycle,
//! module option defaults/ranges, font attachment MIME filtering and loading,
//! text segment to UCS-4 + style + ruby expansion, YUVP palette/outline rendering,
//! YUVA/RGBA/BGRA/ARGB/ABGR pixel blending and knockout compositing, background box
//! layout, and subpicture region alignment/bounding-box calculation.

#![allow(dead_code)]

use std::collections::HashMap;
use std::f32::consts::PI;

use crate::prelude::*;

// ============================================================================
// Codec / Chroma FourCC Constants
// ============================================================================

pub const VLC_CODEC_YUVP: VlcFourcc = VlcFourcc::from_bytes(*b"YUVP");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

// ============================================================================
// Module Descriptor Constants & Option Tables
// ============================================================================

pub const MODULE_SHORTNAME: &str = "Text renderer";
pub const MODULE_DESCRIPTION: &str = "Freetype2 font renderer";
pub const MODULE_CAPABILITY: &str = "text renderer";
pub const MODULE_SCORE: i32 = 100;

pub const DEFAULT_FAMILY: &str = "Sans Serif";
pub const DEFAULT_MONOSPACE_FAMILY: &str = "Monospace";
pub const DEFAULT_FONT_FILE: &str = "FreeSerifBold.ttf";
pub const DEFAULT_MONOSPACE_FONT_FILE: &str = "FreeMono.ttf";

pub const DEFAULT_OPACITY: i64 = 255;
pub const DEFAULT_COLOR: u32 = 0x00FF_FFFF;
pub const DEFAULT_BOLD: bool = false;
pub const DEFAULT_BG_OPACITY: i64 = 0;
pub const DEFAULT_BG_COLOR: u32 = 0x0000_0000;
pub const DEFAULT_OUTLINE_OPACITY: i64 = 255;
pub const DEFAULT_OUTLINE_COLOR: u32 = 0x0000_0000;
pub const DEFAULT_OUTLINE_THICKNESS: i64 = 4;
pub const DEFAULT_SHADOW_OPACITY: i64 = 128;
pub const DEFAULT_SHADOW_COLOR: u32 = 0x0000_0000;
pub const DEFAULT_SHADOW_ANGLE: f32 = -45.0;
pub const DEFAULT_SHADOW_DISTANCE: f32 = 0.06;
pub const DEFAULT_CACHE_SIZE_KB: u32 = 200;
pub const MIN_CACHE_SIZE_KB: u32 = 25;
pub const MAX_CACHE_SIZE_KB: u32 = u32::MAX >> 10;
pub const DEFAULT_YUVP: bool = false;
pub const DEFAULT_BLENDING_MODE: i32 = 0;
pub const DEFAULT_TEXT_DIRECTION: i32 = 0;

/// Standard 16-entry HTML color table (`pi_color_values`).
pub const COLOR_VALUES: [u32; 16] = [
    0x0000_0000,
    0x0080_8080,
    0x00C0_C0C0,
    0x00FF_FFFF,
    0x0080_0000,
    0x00FF_0000,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0080_8000,
    0x0000_8000,
    0x0000_8080,
    0x0000_FF00,
    0x0080_0080,
    0x0000_0080,
    0x0000_00FF,
    0x0000_FFFF,
];

/// Descriptions matching `COLOR_VALUES` (`ppsz_color_descriptions`).
pub const COLOR_DESCRIPTIONS: [&str; 16] = [
    "Black", "Gray", "Silver", "White", "Maroon", "Red", "Fuchsia", "Yellow",
    "Olive", "Green", "Teal", "Lime", "Purple", "Navy", "Blue", "Aqua",
];

pub const OUTLINE_THICKNESS_VALUES: [i32; 4] = [0, 2, 4, 6];
pub const OUTLINE_THICKNESS_DESCRIPTIONS: [&str; 4] = ["None", "Thin", "Normal", "Thick"];

pub const TEXT_DIRECTION_VALUES: [i32; 3] = [0, 1, 2];
pub const TEXT_DIRECTION_DESCRIPTIONS: [&str; 3] = ["Left to right", "Right to left", "Auto"];

pub const BLENDING_MODE_VALUES: [i32; 2] = [0, 1];
pub const BLENDING_MODE_DESCRIPTIONS: [&str; 2] = ["Overlay", "Transparent"];

/// Supported attachment font MIME types (`fontMimeTypes` in `IsSupportedAttachment`).
pub const SUPPORTED_FONT_MIME_TYPES: [&str; 6] = [
    "application/x-truetype-font",
    "application/x-font-otf",
    "application/font-sfnt",
    "font/ttf",
    "font/otf",
    "font/sfnt",
];

/// Gamma table used by `RenderYUVP` (`pi_gamma`).
pub const YUVP_GAMMA: [u8; 16] = [
    0x00, 0x52, 0x84, 0x96, 0xb8, 0xca, 0xdc, 0xee,
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
];

// ============================================================================
// Style, Font & Subpicture Alignment Constants
// ============================================================================

pub const STYLE_ALPHA_TRANSPARENT: u8 = 0;
pub const STYLE_ALPHA_OPAQUE: u8 = 255;

pub const STYLE_BOLD: u32 = 1 << 0;
pub const STYLE_ITALIC: u32 = 1 << 1;
pub const STYLE_OUTLINE: u32 = 1 << 2;
pub const STYLE_SHADOW: u32 = 1 << 3;
pub const STYLE_BACKGROUND: u32 = 1 << 4;
pub const STYLE_UNDERLINE: u32 = 1 << 5;
pub const STYLE_STRIKEOUT: u32 = 1 << 6;
pub const STYLE_HALFWIDTH: u32 = 1 << 7;
pub const STYLE_DOUBLEWIDTH: u32 = 1 << 8;

pub const STYLE_HAS_FONT_COLOR: u32 = 1 << 0;
pub const STYLE_HAS_FONT_ALPHA: u32 = 1 << 1;
pub const STYLE_HAS_FLAGS: u32 = 1 << 2;
pub const STYLE_HAS_OUTLINE_COLOR: u32 = 1 << 3;
pub const STYLE_HAS_OUTLINE_ALPHA: u32 = 1 << 4;
pub const STYLE_HAS_SHADOW_COLOR: u32 = 1 << 5;
pub const STYLE_HAS_SHADOW_ALPHA: u32 = 1 << 6;
pub const STYLE_HAS_BACKGROUND_COLOR: u32 = 1 << 7;
pub const STYLE_HAS_BACKGROUND_ALPHA: u32 = 1 << 8;
pub const STYLE_HAS_BLENDING_MODE: u32 = 1 << 9;
pub const STYLE_HAS_FONT_SIZE: u32 = 1 << 10;

pub const VLC_FONT_FLAG_BOLD: u32 = 1 << 0;
pub const VLC_FONT_FLAG_ITALIC: u32 = 1 << 1;

pub const FT_STYLE_FLAG_ITALIC: u32 = 1 << 0;
pub const FT_STYLE_FLAG_BOLD: u32 = 1 << 1;

pub const SUBPICTURE_ALIGN_LEFT: u32 = 0x1;
pub const SUBPICTURE_ALIGN_RIGHT: u32 = 0x2;
pub const SUBPICTURE_ALIGN_TOP: u32 = 0x4;
pub const SUBPICTURE_ALIGN_BOTTOM: u32 = 0x8;
pub const SUBPICTURE_ALIGN_MASK: u32 =
    SUBPICTURE_ALIGN_LEFT | SUBPICTURE_ALIGN_RIGHT | SUBPICTURE_ALIGN_TOP | SUBPICTURE_ALIGN_BOTTOM;

pub const VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG: u32 = 1 << 16;
pub const VLC_SUBPIC_TEXT_FLAG_GRID_MODE: u32 = 1 << 17;
pub const VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED: u32 = 1 << 18;

// ============================================================================
// Core Geometry, Bitmap & Style Types
// ============================================================================

/// 2D FreeType vector (`FT_Vector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtVector {
    pub x: i32,
    pub y: i32,
}

/// FreeType bounding box (`FT_BBox`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtBBox {
    pub x_min: i32,
    pub y_min: i32,
    pub x_max: i32,
    pub y_max: i32,
}

impl FtBBox {
    /// Initializes an inverted empty bounding box (`BBoxInit`).
    pub fn init() -> Self {
        Self {
            x_min: i32::MAX,
            y_min: i32::MAX,
            x_max: i32::MIN,
            y_max: i32::MIN,
        }
    }

    /// Expands `self` to include `other` (`BBoxEnlarge`).
    pub fn enlarge(&mut self, other: &Self) {
        self.x_min = self.x_min.min(other.x_min);
        self.y_min = self.y_min.min(other.y_min);
        self.x_max = self.x_max.max(other.x_max);
        self.y_max = self.y_max.max(other.y_max);
    }

    pub fn width(&self) -> i32 {
        self.x_max - self.x_min
    }

    pub fn height(&self) -> i32 {
        self.y_max - self.y_min
    }

    pub fn is_valid(&self) -> bool {
        self.x_min < self.x_max && self.y_min < self.y_max
    }
}

/// 8-bit grayscale glyph bitmap (`FT_Bitmap`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtBitmap {
    pub rows: u32,
    pub width: u32,
    pub pitch: i32,
    pub buffer: Vec<u8>,
}

/// Positioned glyph bitmap (`FT_BitmapGlyph`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtBitmapGlyph {
    pub left: i32,
    pub top: i32,
    pub bitmap: FtBitmap,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum TextBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

impl TextBlendingMode {
    pub fn from_i32(value: i32) -> Self {
        if value == Self::Transparent as i32 {
            Self::Transparent
        } else {
            Self::Default
        }
    }
}

/// Text direction (`freetype-text-direction`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
#[repr(i32)]
pub enum TextDirection {
    #[default]
    LeftToRight = 0,
    RightToLeft = 1,
    Auto = 2,
}

/// Text styling attributes (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: Option<String>,
    pub monofontname: Option<String>,
    pub font_color: u32,
    pub font_alpha: u8,
    pub background_color: u32,
    pub background_alpha: u8,
    pub outline_color: u32,
    pub outline_alpha: u8,
    pub shadow_color: u32,
    pub shadow_alpha: u8,
    pub blending_mode: TextBlendingMode,
    pub font_size: i32,
    pub font_relsize: f32,
    pub style_flags: u32,
    pub features: u32,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self::no_defaults()
    }
}

impl TextStyle {
    /// Creates an empty style with no feature flags (`STYLE_NO_DEFAULTS`).
    pub fn no_defaults() -> Self {
        Self {
            fontname: None,
            monofontname: None,
            font_color: 0x00FF_FFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_TRANSPARENT,
            outline_color: 0x0000_0000,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            shadow_color: 0x0000_0000,
            shadow_alpha: 128,
            blending_mode: TextBlendingMode::Default,
            font_size: 0,
            font_relsize: 0.0,
            style_flags: 0,
            features: 0,
        }
    }

    /// Creates a fully populated default style (`STYLE_FULLY_SET`).
    pub fn fully_set() -> Self {
        Self {
            fontname: Some(DEFAULT_FAMILY.to_string()),
            monofontname: Some(DEFAULT_MONOSPACE_FAMILY.to_string()),
            font_color: DEFAULT_COLOR,
            font_alpha: DEFAULT_OPACITY as u8,
            background_color: DEFAULT_BG_COLOR,
            background_alpha: DEFAULT_BG_OPACITY as u8,
            outline_color: DEFAULT_OUTLINE_COLOR,
            outline_alpha: DEFAULT_OUTLINE_OPACITY as u8,
            shadow_color: DEFAULT_SHADOW_COLOR,
            shadow_alpha: DEFAULT_SHADOW_OPACITY as u8,
            blending_mode: TextBlendingMode::Default,
            font_size: 0,
            font_relsize: 5.0,
            style_flags: 0,
            features: STYLE_HAS_FONT_COLOR
                | STYLE_HAS_FONT_ALPHA
                | STYLE_HAS_FLAGS
                | STYLE_HAS_OUTLINE_COLOR
                | STYLE_HAS_OUTLINE_ALPHA
                | STYLE_HAS_SHADOW_COLOR
                | STYLE_HAS_SHADOW_ALPHA
                | STYLE_HAS_BACKGROUND_COLOR
                | STYLE_HAS_BACKGROUND_ALPHA
                | STYLE_HAS_BLENDING_MODE,
        }
    }

    /// Merges `src` into `self` (`text_style_Merge`).
    pub fn merge(&mut self, src: &Self, overwrite: bool) {
        if let Some(ref name) = src.fontname {
            if overwrite || self.fontname.is_none() {
                self.fontname = Some(name.clone());
            }
        }
        if let Some(ref mono) = src.monofontname {
            if overwrite || self.monofontname.is_none() {
                self.monofontname = Some(mono.clone());
            }
        }
        if (src.features & STYLE_HAS_FONT_COLOR) != 0
            && (overwrite || (self.features & STYLE_HAS_FONT_COLOR) == 0)
        {
            self.font_color = src.font_color;
            self.features |= STYLE_HAS_FONT_COLOR;
        }
        if (src.features & STYLE_HAS_FONT_ALPHA) != 0
            && (overwrite || (self.features & STYLE_HAS_FONT_ALPHA) == 0)
        {
            self.font_alpha = src.font_alpha;
            self.features |= STYLE_HAS_FONT_ALPHA;
        }
        if (src.features & STYLE_HAS_OUTLINE_COLOR) != 0
            && (overwrite || (self.features & STYLE_HAS_OUTLINE_COLOR) == 0)
        {
            self.outline_color = src.outline_color;
            self.features |= STYLE_HAS_OUTLINE_COLOR;
        }
        if (src.features & STYLE_HAS_OUTLINE_ALPHA) != 0
            && (overwrite || (self.features & STYLE_HAS_OUTLINE_ALPHA) == 0)
        {
            self.outline_alpha = src.outline_alpha;
            self.features |= STYLE_HAS_OUTLINE_ALPHA;
        }
        if (src.features & STYLE_HAS_SHADOW_COLOR) != 0
            && (overwrite || (self.features & STYLE_HAS_SHADOW_COLOR) == 0)
        {
            self.shadow_color = src.shadow_color;
            self.features |= STYLE_HAS_SHADOW_COLOR;
        }
        if (src.features & STYLE_HAS_SHADOW_ALPHA) != 0
            && (overwrite || (self.features & STYLE_HAS_SHADOW_ALPHA) == 0)
        {
            self.shadow_alpha = src.shadow_alpha;
            self.features |= STYLE_HAS_SHADOW_ALPHA;
        }
        if (src.features & STYLE_HAS_BACKGROUND_COLOR) != 0
            && (overwrite || (self.features & STYLE_HAS_BACKGROUND_COLOR) == 0)
        {
            self.background_color = src.background_color;
            self.features |= STYLE_HAS_BACKGROUND_COLOR;
        }
        if (src.features & STYLE_HAS_BACKGROUND_ALPHA) != 0
            && (overwrite || (self.features & STYLE_HAS_BACKGROUND_ALPHA) == 0)
        {
            self.background_alpha = src.background_alpha;
            self.features |= STYLE_HAS_BACKGROUND_ALPHA;
        }
        if (src.features & STYLE_HAS_BLENDING_MODE) != 0
            && (overwrite || (self.features & STYLE_HAS_BLENDING_MODE) == 0)
        {
            self.blending_mode = src.blending_mode;
            self.features |= STYLE_HAS_BLENDING_MODE;
        }
        if (src.features & STYLE_HAS_FONT_SIZE) != 0
            && (overwrite || (self.features & STYLE_HAS_FONT_SIZE) == 0)
        {
            self.font_size = src.font_size;
            self.font_relsize = src.font_relsize;
            self.features |= STYLE_HAS_FONT_SIZE;
        }
        if (src.features & STYLE_HAS_FLAGS) != 0 {
            if overwrite {
                self.style_flags |= src.style_flags;
            } else if (self.features & STYLE_HAS_FLAGS) == 0 {
                self.style_flags = src.style_flags;
            }
            self.features |= STYLE_HAS_FLAGS;
        }
    }

    /// Computes horizontal font width adjustment (`GetFontWidthForStyle`).
    pub fn font_width_for_size(&self, size: i32) -> i32 {
        if (self.style_flags & STYLE_HALFWIDTH) != 0 {
            size / 2
        } else if (self.style_flags & STYLE_DOUBLEWIDTH) != 0 {
            size * 2
        } else {
            size
        }
    }
}

/// Ruby annotation segment (`text_segment_ruby_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextSegmentRuby {
    pub base: String,
    pub rt: String,
}

/// Rich-text segment (`text_segment_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextSegment {
    pub text: String,
    pub style: Option<TextStyle>,
    pub ruby: Vec<TextSegmentRuby>,
}

/// Laid-out ruby annotation block (`ruby_block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct RubyBlock {
    pub uchars: Vec<u32>,
    pub style: TextStyle,
    pub laid: Option<Box<LineDesc>>,
}

/// Laid-out single glyph/character (`line_character_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineCharacter {
    pub glyph: Option<FtBitmapGlyph>,
    pub outline: Option<FtBitmapGlyph>,
    pub shadow: Option<FtBitmapGlyph>,
    pub bbox: FtBBox,
    pub style: TextStyle,
    pub ruby: Option<RubyBlock>,
    pub line_offset: i32,
    pub line_thickness: i32,
}

/// Laid-out line of text (`line_desc_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineDesc {
    pub origin: FtVector,
    pub width: i32,
    pub height: i32,
    pub first_visible_char_index: isize,
    pub last_visible_char_index: isize,
    pub characters: Vec<LineCharacter>,
    pub bbox: FtBBox,
    pub next: Option<Box<LineDesc>>,
}

impl Default for LineDesc {
    fn default() -> Self {
        Self {
            origin: FtVector::default(),
            width: 0,
            height: 0,
            first_visible_char_index: -1,
            last_visible_char_index: -1,
            characters: Vec::new(),
            bbox: FtBBox::default(),
            next: None,
        }
    }
}

/// Input text block passed to text shaping/layout (`layout_text_block_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutTextBlock {
    pub uchars: Vec<u32>,
    pub styles: Vec<TextStyle>,
    pub ruby: Vec<Option<RubyBlock>>,
    pub balanced: bool,
    pub grid: bool,
    pub max_width: u32,
    pub max_height: u32,
    pub laid: Option<Box<LineDesc>>,
}

// ============================================================================
// Picture, Format & Subpicture Region Types
// ============================================================================

/// Image plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub lines: usize,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
    pub transfer: u32,
    pub primaries: u32,
    pub space: u32,
    pub mastering: bool,
    pub palette: Vec<[u8; 4]>,
}

/// Rendered picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a picture buffer for the given format (`YUVP`, `YUVA`, `RGBA`/`BGRA`/`ARGB`/`ABGR`).
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let w = format.visible_width.max(format.width) as usize;
        let h = format.visible_height.max(format.height) as usize;

        let planes = if format.chroma == VLC_CODEC_YUVP {
            let mut fmt = format.clone();
            fmt.palette = vec![[0u8; 4]; 16];
            return Ok(Self {
                format: fmt,
                planes: vec![Plane {
                    pixels: vec![0u8; w.saturating_mul(h)],
                    pitch: w,
                    pixel_pitch: 1,
                    lines: h,
                }],
            });
        } else if format.chroma == VLC_CODEC_YUVA {
            (0..4)
                .map(|_| Plane {
                    pixels: vec![0u8; w.saturating_mul(h)],
                    pitch: w,
                    pixel_pitch: 1,
                    lines: h,
                })
                .collect()
        } else if format.chroma == VLC_CODEC_RGBA
            || format.chroma == VLC_CODEC_BGRA
            || format.chroma == VLC_CODEC_ARGB
            || format.chroma == VLC_CODEC_ABGR
        {
            let pitch = w.saturating_mul(4);
            vec![Plane {
                pixels: vec![0u8; pitch.saturating_mul(h)],
                pitch,
                pixel_pitch: 4,
                lines: h,
            }]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported chroma for picture allocation: {}",
                format.chroma
            )));
        };

        Ok(Self { format, planes })
    }
}

/// Subpicture region input/output (`subpicture_region_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SubpictureRegion {
    pub fmt: VideoFormat,
    pub picture: Option<Picture>,
    pub text: Vec<TextSegment>,
    pub x: i32,
    pub y: i32,
    pub max_width: i32,
    pub max_height: i32,
    pub align: u32,
    pub text_flags: u32,
    pub alpha: u8,
    pub absolute: bool,
    pub in_window: bool,
}

// ============================================================================
// Attachment Font Types
// ============================================================================

/// Media attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub data: Vec<u8>,
}

/// Parsed font face metadata extracted from an attachment.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AttachmentFontMeta {
    pub family_name: String,
    pub face_index: i32,
    pub style_flags: u32,
}

/// Registered font attachment record (`vlc_font_t` + `vlc_family_t` attachment link).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FontAttachmentEntry {
    pub family_name: String,
    pub attachment_uri: String,
    pub attachment_index: usize,
    pub face_index: i32,
    pub font_flags: u32,
    pub is_fallback: bool,
}

// ============================================================================
// Filter Configuration & State (`filter_sys_t`)
// ============================================================================

/// Configurable runtime options mirroring VLC's `var_Inherit*` parameters.
#[derive(Debug, Clone, PartialEq)]
pub struct FreetypeOptions {
    pub font: String,
    pub monofont: String,
    pub opacity: u8,
    pub color: u32,
    pub bold: bool,
    pub background_opacity: u8,
    pub background_color: u32,
    pub outline_opacity: u8,
    pub outline_color: u32,
    pub outline_thickness: i32,
    pub shadow_opacity: u8,
    pub shadow_color: u32,
    pub shadow_angle: f32,
    pub shadow_distance: f32,
    pub cache_size_kb: u32,
    pub yuvp: bool,
    pub blending_mode: TextBlendingMode,
    pub text_direction: TextDirection,
    pub sub_text_scale: i32,
    pub vars: HashMap<String, VlcValue>,
}

impl Default for FreetypeOptions {
    fn default() -> Self {
        Self {
            font: DEFAULT_FAMILY.to_string(),
            monofont: DEFAULT_MONOSPACE_FAMILY.to_string(),
            opacity: DEFAULT_OPACITY as u8,
            color: DEFAULT_COLOR,
            bold: DEFAULT_BOLD,
            background_opacity: DEFAULT_BG_OPACITY as u8,
            background_color: DEFAULT_BG_COLOR,
            outline_opacity: DEFAULT_OUTLINE_OPACITY as u8,
            outline_color: DEFAULT_OUTLINE_COLOR,
            outline_thickness: DEFAULT_OUTLINE_THICKNESS as i32,
            shadow_opacity: DEFAULT_SHADOW_OPACITY as u8,
            shadow_color: DEFAULT_SHADOW_COLOR,
            shadow_angle: DEFAULT_SHADOW_ANGLE,
            shadow_distance: DEFAULT_SHADOW_DISTANCE,
            cache_size_kb: DEFAULT_CACHE_SIZE_KB,
            yuvp: DEFAULT_YUVP,
            blending_mode: TextBlendingMode::Default,
            text_direction: TextDirection::LeftToRight,
            sub_text_scale: 100,
            vars: HashMap::new(),
        }
    }
}

/// FreeType filter state (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct FreetypeSys {
    pub options: FreetypeOptions,
    pub fmt_out_video: VideoFormat,
    pub default_style: TextStyle,
    pub forced_style: TextStyle,
    pub fontfile: String,
    pub monofontfile: String,
    pub shadow_vector_x: f32,
    pub shadow_vector_y: f32,
    pub font_attachments: Vec<InputAttachment>,
    pub registered_attachment_fonts: Vec<FontAttachmentEntry>,
    pub scale: i32,
    pub font_default_size: i32,
    pub outline_thickness: i32,
    pub forced_chroma: Option<VlcFourcc>,
    pub has_face_id: bool,
    pub has_stroker: bool,
    pub cache_size_kb: u32,
}

impl FreetypeSys {
    /// Initializes the FreeType renderer state (`Create`).
    pub fn create(options: FreetypeOptions, fmt_out_video: VideoFormat) -> VlcResult<Self> {
        let cache_size_kb = options
            .cache_size_kb
            .clamp(MIN_CACHE_SIZE_KB, MAX_CACHE_SIZE_KB);
        let (shadow_vector_x, shadow_vector_y) =
            compute_shadow_vector(options.shadow_angle, options.shadow_distance);

        let forced_chroma = if options.yuvp {
            Some(VLC_CODEC_YUVP)
        } else {
            None
        };

        let mut sys = Self {
            fontfile: options.font.clone(),
            monofontfile: options.monofont.clone(),
            options,
            fmt_out_video,
            default_style: TextStyle::fully_set(),
            forced_style: TextStyle::no_defaults(),
            shadow_vector_x,
            shadow_vector_y,
            font_attachments: Vec::new(),
            registered_attachment_fonts: Vec::new(),
            scale: 100,
            font_default_size: 0,
            outline_thickness: DEFAULT_OUTLINE_THICKNESS as i32,
            forced_chroma,
            has_face_id: false,
            has_stroker: true,
            cache_size_kb,
        };

        sys.fill_default_styles();
        Ok(sys)
    }

    /// Updates live-changeable default style fields (`UpdateDefaultLiveStyles`).
    pub fn update_default_live_styles(&mut self) {
        self.default_style.font_color = self.options.color;
        self.default_style.background_alpha = self.options.background_opacity;
        self.default_style.background_color = self.options.background_color;
        self.outline_thickness = self.options.outline_thickness.clamp(0, 50);
    }

    /// Populates `default_style` and `forced_style` from module options (`FillDefaultStyles`).
    pub fn fill_default_styles(&mut self) {
        let font = self.options.font.trim();
        self.default_style.fontname = Some(if font.is_empty() {
            DEFAULT_FAMILY.to_string()
        } else {
            font.to_string()
        });

        let monofont = self.options.monofont.trim();
        self.default_style.monofontname = Some(if monofont.is_empty() {
            DEFAULT_MONOSPACE_FAMILY.to_string()
        } else {
            monofont.to_string()
        });

        self.update_default_live_styles();

        self.default_style.font_alpha = self.options.opacity;
        self.default_style.outline_alpha = self.options.outline_opacity;
        self.default_style.outline_color = self.options.outline_color;
        self.default_style.shadow_alpha = self.options.shadow_opacity;
        self.default_style.shadow_color = self.options.shadow_color;
        self.default_style.blending_mode = self.options.blending_mode;
        self.default_style.features |= STYLE_HAS_BLENDING_MODE | STYLE_HAS_FLAGS;
        self.default_style.font_size = 0;
        self.default_style.style_flags |= STYLE_SHADOW;

        if self.options.bold {
            self.forced_style.style_flags |= STYLE_BOLD;
            self.forced_style.features |= STYLE_HAS_FLAGS;
        }

        self.default_style.merge(&self.forced_style, true);
    }

    /// Filters and registers TTF/OTF/SFNT font attachments (`LoadFontsFromAttachments`).
    ///
    /// `face_inspector` extracts zero or more `(family_name, style_flags)` faces from an
    /// attachment byte buffer (mirroring `FT_New_Memory_Face` iteration).
    pub fn load_fonts_from_attachments<F>(
        &mut self,
        attachments: Vec<InputAttachment>,
        mut face_inspector: F,
    ) -> usize
    where
        F: FnMut(&[u8]) -> Vec<AttachmentFontMeta>,
    {
        self.font_attachments.clear();
        self.registered_attachment_fonts.clear();

        for attach in attachments {
            if !attach.data.is_empty() && is_supported_attachment(&attach.mime) {
                let attach_idx = self.font_attachments.len();
                let faces = face_inspector(&attach.data);
                self.font_attachments.push(attach);

                for face in faces {
                    let mut flags = 0u32;
                    if (face.style_flags & FT_STYLE_FLAG_BOLD) != 0 {
                        flags |= VLC_FONT_FLAG_BOLD;
                    }
                    if (face.style_flags & FT_STYLE_FLAG_ITALIC) != 0 {
                        flags |= VLC_FONT_FLAG_ITALIC;
                    }
                    self.registered_attachment_fonts.push(FontAttachmentEntry {
                        family_name: face.family_name,
                        attachment_uri: format!(":/{attach_idx}"),
                        attachment_index: attach_idx,
                        face_index: face.face_index,
                        font_flags: flags,
                        is_fallback: true,
                    });
                }
            }
        }

        self.registered_attachment_fonts.len()
    }

    /// Appends UTF-8 text (and optional ruby annotation) with merged styles (`AddTextAndStyles`).
    pub fn add_text_and_styles(
        &self,
        text: &str,
        rt: Option<&str>,
        style: Option<&TextStyle>,
        text_block: &mut LayoutTextBlock,
    ) -> usize {
        let uchars = to_ucs4(text);
        let newchars = uchars.len();
        if newchars == 0 {
            return 0;
        }

        let mut merged_style = self.default_style.clone();
        if let Some(s) = style {
            merged_style.merge(s, true);
        }
        merged_style.merge(&self.forced_style, true);

        let ruby_block = rt.map(|rt_str| {
            let mut ruby_style = merged_style.clone();
            ruby_style.font_size = ((ruby_style.font_size as f32) * 0.4) as i32;
            ruby_style.font_relsize *= 0.4;
            RubyBlock {
                uchars: to_ucs4(rt_str),
                style: ruby_style,
                laid: None,
            }
        });

        text_block.uchars.extend_from_slice(&uchars);
        for _ in 0..newchars {
            text_block.styles.push(merged_style.clone());
            text_block.ruby.push(ruby_block.clone());
        }

        newchars
    }

    /// Flattens a slice of `TextSegment`s into `LayoutTextBlock` (`SegmentsToTextAndStyles`).
    pub fn segments_to_text_and_styles(
        &self,
        segments: &[TextSegment],
        text_block: &mut LayoutTextBlock,
    ) -> usize {
        let mut nb_char = 0usize;
        for seg in segments {
            if seg.text.is_empty() {
                continue;
            }
            if !seg.ruby.is_empty() {
                for ruby in &seg.ruby {
                    nb_char += self.add_text_and_styles(
                        &ruby.base,
                        Some(&ruby.rt),
                        seg.style.as_ref(),
                        text_block,
                    );
                }
            } else {
                nb_char += self.add_text_and_styles(
                    &seg.text,
                    None,
                    seg.style.as_ref(),
                    text_block,
                );
            }
        }
        nb_char
    }

    /// Computes live default pixel font size from `fmt_out_video` height and `scale`
    /// (`ConvertToLiveSize` equivalent when `font_size <= 0`).
    pub fn convert_to_live_size(&self, style: &TextStyle) -> i32 {
        let base_size = if style.font_size > 0 {
            style.font_size
        } else if style.font_relsize > 0.0 && self.fmt_out_video.visible_height > 0 {
            ((self.fmt_out_video.visible_height as f32) * style.font_relsize / 100.0).round() as i32
        } else {
            ((self.fmt_out_video.visible_height as f32) * 0.05).round().max(16.0) as i32
        };
        (base_size.saturating_mul(self.scale) / 100).max(1)
    }

    /// Renders a text `SubpictureRegion` into an output `SubpictureRegion` (`Render`).
    ///
    /// `layouter` performs glyph shaping/line layout (corresponding to `LayoutTextBlock`),
    /// returning `(laid_lines, overall_bbox, max_face_height)`.
    pub fn render<L>(
        &mut self,
        region_in: &SubpictureRegion,
        chroma_list: &[VlcFourcc],
        mut layouter: L,
    ) -> VlcResult<SubpictureRegion>
    where
        L: FnMut(&LayoutTextBlock) -> VlcResult<(LineDesc, FtBBox, i32)>,
    {
        let is_grid = (region_in.text_flags & VLC_SUBPIC_TEXT_FLAG_GRID_MODE) != 0;
        self.scale = if is_grid {
            100
        } else {
            self.options.sub_text_scale.max(1)
        };

        self.update_default_live_styles();

        let live_default_size = self.convert_to_live_size(&self.default_style);
        if !self.has_face_id || live_default_size != self.font_default_size {
            self.has_face_id = true;
            self.font_default_size = live_default_size;
        }

        let mut text_block = LayoutTextBlock {
            balanced: (region_in.text_flags & VLC_SUBPIC_TEXT_FLAG_TEXT_NOT_BALANCED) == 0,
            grid: is_grid,
            ..LayoutTextBlock::default()
        };

        let char_count = self.segments_to_text_and_styles(&region_in.text, &mut text_block);
        if char_count == 0 {
            return Err(VlcError::InvalidArg("empty text region".to_string()));
        }

        let mut max_width = self.fmt_out_video.visible_width;
        if region_in.max_width > 0 && (region_in.max_width as u32) < max_width {
            max_width = region_in.max_width as u32;
        } else if region_in.x > 0 && (region_in.x as u32) < max_width {
            max_width -= region_in.x as u32;
        }

        let mut max_height = self.fmt_out_video.visible_height;
        if region_in.max_height > 0 && (region_in.max_height as u32) < max_height {
            max_height = region_in.max_height as u32;
        } else if region_in.y > 0 && (region_in.y as u32) < max_height {
            max_height -= region_in.y as u32;
        }

        text_block.max_width = max_width;
        text_block.max_height = max_height;

        let (laid, bbox, max_face_height) = layouter(&text_block)?;
        if !bbox.is_valid() {
            return Err(VlcError::Generic("invalid laid-out bounding box".to_string()));
        }

        let mut margin = if self.default_style.background_alpha > 0 && !is_grid {
            (max_face_height / 4).max(0)
        } else {
            0
        };
        if (margin as u32).saturating_mul(2) >= max_width
            || (margin as u32).saturating_mul(2) >= max_height
        {
            margin = 0;
        }

        let paddedbbox = FtBBox {
            x_min: bbox.x_min - margin,
            x_max: bbox.x_max + margin,
            y_min: bbox.y_min - margin,
            y_max: bbox.y_max + margin,
        };

        let mut regionbbox = paddedbbox;

        let outertext_w = regionbbox.width().max(0) as u32;
        if region_in.max_width > 0 && outertext_w < region_in.max_width as u32 {
            let diff = (region_in.max_width as u32 - outertext_w) as i32;
            if (region_in.text_flags & SUBPICTURE_ALIGN_RIGHT) != 0 {
                regionbbox.x_min -= diff;
            } else if (region_in.text_flags & SUBPICTURE_ALIGN_LEFT) != 0 {
                regionbbox.x_max += diff;
            } else {
                regionbbox.x_min -= diff / 2;
                regionbbox.x_max += (diff + 1) / 2;
            }
        }

        let outertext_h = regionbbox.height().max(0) as u32;
        if region_in.max_height > 0 && outertext_h < region_in.max_height as u32 {
            let diff = (region_in.max_height as u32 - outertext_h) as i32;
            if (region_in.text_flags & SUBPICTURE_ALIGN_TOP) != 0 {
                regionbbox.y_min -= diff;
            } else if (region_in.text_flags & SUBPICTURE_ALIGN_BOTTOM) != 0 {
                regionbbox.y_max += diff;
            } else {
                regionbbox.y_min -= (diff + 1) / 2;
                regionbbox.y_max += diff / 2;
            }
        }

        let renderbbox = paddedbbox;
        let width = renderbbox.width().max(0) as u32;
        let height = renderbbox.height().max(0) as u32;

        let default_yuvp = [VLC_CODEC_YUVP];
        let default_rgba = [VLC_CODEC_RGBA];
        let candidates: &[VlcFourcc] = if self.forced_chroma == Some(VLC_CODEC_YUVP) {
            &default_yuvp
        } else if chroma_list.is_empty() {
            &default_rgba
        } else {
            chroma_list
        };

        let blending_mode = self.default_style.blending_mode;

        for &chroma in candidates {
            if chroma != VLC_CODEC_YUVP && get_drawing_functions(chroma, blending_mode).is_none() {
                continue;
            }

            let fmt = VideoFormat {
                chroma,
                width,
                height,
                visible_width: width,
                visible_height: height,
                sar: region_in.fmt.sar,
                transfer: region_in.fmt.transfer,
                primaries: region_in.fmt.primaries,
                space: region_in.fmt.space,
                mastering: region_in.fmt.mastering,
                palette: Vec::new(),
            };

            let mut picture = Picture::new(fmt.clone())?;
            if chroma == VLC_CODEC_YUVP {
                render_yuvp(region_in, &mut picture, &laid, &renderbbox, &bbox);
            } else if let Some(draw) = get_drawing_functions(chroma, blending_mode) {
                render_axyz(
                    self,
                    region_in,
                    &mut picture,
                    &laid,
                    &renderbbox,
                    &paddedbbox,
                    &bbox,
                    draw,
                );
            }

            let out_fmt = VideoFormat {
                palette: picture.format.palette.clone(),
                ..fmt
            };

            return Ok(SubpictureRegion {
                fmt: out_fmt,
                picture: Some(picture),
                text: Vec::new(),
                x: (paddedbbox.x_min - regionbbox.x_min) + region_in.x,
                y: (regionbbox.y_max - paddedbbox.y_max) + region_in.y,
                max_width: region_in.max_width,
                max_height: region_in.max_height,
                align: region_in.align,
                text_flags: region_in.text_flags,
                alpha: region_in.alpha,
                absolute: region_in.absolute,
                in_window: region_in.in_window,
            });
        }

        Err(VlcError::Unsupported(
            "no output chroma supported for rendering".to_string(),
        ))
    }
}

// ============================================================================
// Pure Helper Functions
// ============================================================================

/// Computes normalized shadow offset vector from angle (degrees) and clipped distance.
pub fn compute_shadow_vector(angle_deg: f32, distance: f32) -> (f32, f32) {
    let dist = distance.clamp(0.0, 1.0);
    let rad = 2.0 * PI * angle_deg / 360.0;
    (dist * rad.cos(), dist * rad.sin())
}

/// Converts UTF-8 `&str` to UCS-4 codepoints (`ToUCS4`).
pub fn to_ucs4(input: &str) -> Vec<u32> {
    input.chars().map(|c| c as u32).collect()
}

/// Checks if an attachment MIME type is a supported TTF/OTF/SFNT font (`IsSupportedAttachment`).
pub fn is_supported_attachment(mime: &str) -> bool {
    SUPPORTED_FONT_MIME_TYPES.iter().any(|&m| m == mime)
}

/// Computes horizontal alignment offset for a laid-out line (`GetAlignedOffset`).
pub fn get_aligned_offset(line: &LineDesc, textbbox: &FtBBox, align: u32) -> FtVector {
    let mut offsets = FtVector {
        x: textbbox.x_min - line.bbox.x_min,
        y: 0,
    };

    let text_width = textbbox.x_max - textbbox.x_min;
    if line.width < text_width && (align & SUBPICTURE_ALIGN_LEFT) == 0 {
        if (align & SUBPICTURE_ALIGN_RIGHT) != 0 {
            offsets.x += text_width - line.width;
        } else {
            offsets.x += (text_width - line.width) / 2;
        }
    }

    offsets
}

// ============================================================================
// Color Extraction, Surface Filling & Glyph Blending (`blend/{blend,rgb,yuv}.h`)
// ============================================================================

/// Extracts `(R, G, B)` from packed `0x00RRGGBB` (`RGBFromXRGB`).
pub fn rgb_from_xrgb(argb: u32) -> (u8, u8, u8) {
    let r = ((argb & 0x00FF_0000) >> 16) as u8;
    let g = ((argb & 0x0000_FF00) >> 8) as u8;
    let b = (argb & 0x0000_00FF) as u8;
    (r, g, b)
}

/// Converts packed `0x00RRGGBB` to BT.601 studio-range `(Y, U, V)` (`YUVFromXRGB`).
pub fn yuv_from_xrgb(argb: u32) -> (u8, u8, u8) {
    let r = ((argb & 0x00FF_0000) >> 16) as i32;
    let g = ((argb & 0x0000_FF00) >> 8) as i32;
    let b = (argb & 0x0000_00FF) as i32;

    let y = ((2104 * r + 4130 * g + 802 * b + 4096 + 131_072).abs() >> 13) as u8;
    let u = ((-1214 * r - 2384 * g + 3598 * b + 4096 + 1_048_576).abs() >> 13) as u8;
    let v = ((3598 * r - 3013 * g - 585 * b + 4096 + 1_048_576).abs() >> 13) as u8;
    (y.min(235), u.min(240), v.min(240))
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PixelFormatKind {
    Yuva,
    Rgba,
    Argb,
}

/// Safe dispatch table mirroring `ft_drawing_functions` from `blend/blend.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FtDrawingFunctions {
    pub kind: PixelFormatKind,
    pub knockout: bool,
}

impl FtDrawingFunctions {
    pub fn extract(self, color: u32) -> (u8, u8, u8) {
        match self.kind {
            PixelFormatKind::Yuva => yuv_from_xrgb(color),
            PixelFormatKind::Rgba | PixelFormatKind::Argb => rgb_from_xrgb(color),
        }
    }

    pub fn fill(
        self,
        picture: &mut Picture,
        a: u8,
        x: u8,
        y: u8,
        z: u8,
        px: i32,
        py: i32,
        w: i32,
        h: i32,
    ) {
        match self.kind {
            PixelFormatKind::Yuva => fill_yuva_picture(picture, a, x, y, z, px, py, w, h),
            PixelFormatKind::Rgba => {
                fill_packed_rgba_picture(picture, [3, 0, 1, 2], a, x, y, z, px, py, w, h)
            }
            PixelFormatKind::Argb => {
                fill_packed_rgba_picture(picture, [0, 1, 2, 3], a, x, y, z, px, py, w, h)
            }
        }
    }

    pub fn blend(
        self,
        picture: &mut Picture,
        picture_x: i32,
        picture_y: i32,
        a: u8,
        x: u8,
        y: u8,
        z: u8,
        glyph: &FtBitmapGlyph,
    ) {
        match (self.kind, self.knockout) {
            (PixelFormatKind::Yuva, false) => {
                blend_glyph_to_yuva(picture, picture_x, picture_y, a, x, y, z, glyph, false)
            }
            (PixelFormatKind::Yuva, true) => {
                blend_glyph_to_yuva(picture, picture_x, picture_y, a, x, y, z, glyph, true)
            }
            (PixelFormatKind::Rgba, false) => blend_glyph_to_packed_rgb(
                picture,
                [3, 0, 1, 2],
                picture_x,
                picture_y,
                a,
                x,
                y,
                z,
                glyph,
                false,
            ),
            (PixelFormatKind::Rgba, true) => blend_glyph_to_packed_rgb(
                picture,
                [3, 0, 1, 2],
                picture_x,
                picture_y,
                a,
                x,
                y,
                z,
                glyph,
                true,
            ),
            (PixelFormatKind::Argb, false) => blend_glyph_to_packed_rgb(
                picture,
                [0, 1, 2, 3],
                picture_x,
                picture_y,
                a,
                x,
                y,
                z,
                glyph,
                false,
            ),
            (PixelFormatKind::Argb, true) => blend_glyph_to_packed_rgb(
                picture,
                [0, 1, 2, 3],
                picture_x,
                picture_y,
                a,
                x,
                y,
                z,
                glyph,
                true,
            ),
        }
    }
}

/// Selects drawing functions for a given chroma and blending mode (`GetDrawingFunctions`).
pub fn get_drawing_functions(
    chroma: VlcFourcc,
    blending_mode: TextBlendingMode,
) -> Option<FtDrawingFunctions> {
    let knockout = blending_mode == TextBlendingMode::Transparent;
    if chroma == VLC_CODEC_YUVA {
        Some(FtDrawingFunctions {
            kind: PixelFormatKind::Yuva,
            knockout,
        })
    } else if chroma == VLC_CODEC_RGBA || chroma == VLC_CODEC_BGRA {
        Some(FtDrawingFunctions {
            kind: PixelFormatKind::Rgba,
            knockout,
        })
    } else if chroma == VLC_CODEC_ARGB || chroma == VLC_CODEC_ABGR {
        Some(FtDrawingFunctions {
            kind: PixelFormatKind::Argb,
            knockout,
        })
    } else {
        None
    }
}

#[inline]
fn blend_pixel_components(
    dst_a: &mut u8,
    dst_x: &mut u8,
    dst_y: &mut u8,
    dst_z: &mut u8,
    a: u8,
    x: u8,
    y: u8,
    z: u8,
    glyph_a: u8,
    knockout: bool,
) {
    if glyph_a == 0 {
        return;
    }

    let ga = glyph_a as i32;
    let ao = *dst_a as i32;
    if knockout {
        let an = (ao * (255 - ga) + (a as i32) * ga) / 255;
        *dst_a = an as u8;
        if an > 0 {
            *dst_x = ((*dst_x as i32 * (255 - ga) + x as i32 * ga) / 255) as u8;
            *dst_y = ((*dst_y as i32 * (255 - ga) + y as i32 * ga) / 255) as u8;
            *dst_z = ((*dst_z as i32 * (255 - ga) + z as i32 * ga) / 255) as u8;
        }
    } else {
        let an = (a as i32) * ga / 255;
        if ao == 0 {
            *dst_x = x;
            *dst_y = y;
            *dst_z = z;
            *dst_a = an as u8;
        } else {
            let ani = 255 - an;
            let new_a = 255 - (255 - ao) * ani / 255;
            *dst_a = new_a as u8;
            if new_a != 0 {
                let aoni = ao * ani / 255;
                *dst_x = ((*dst_x as i32 * aoni + x as i32 * an) / new_a) as u8;
                *dst_y = ((*dst_y as i32 * aoni + y as i32 * an) / new_a) as u8;
                *dst_z = ((*dst_z as i32 * aoni + z as i32 * an) / new_a) as u8;
            }
        }
    }
}

fn clamp_rect_to_picture(picture: &Picture, x: i32, y: i32, w: i32, h: i32) -> Option<(usize, usize, usize, usize)> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let pic_w = picture.format.visible_width as i32;
    let pic_h = picture.format.visible_height as i32;
    let x0 = x.max(0);
    let y0 = y.max(0);
    let x1 = (x + w).min(pic_w);
    let y1 = (y + h).min(pic_h);
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    Some((x0 as usize, y0 as usize, (x1 - x0) as usize, (y1 - y0) as usize))
}

fn fill_packed_rgba_picture(
    picture: &mut Picture,
    order: [usize; 4], // [APOS, XPOS, YPOS, ZPOS]
    a: u8,
    x: u8,
    y: u8,
    z: u8,
    px: i32,
    py: i32,
    w: i32,
    h: i32,
) {
    let Some((x0, y0, cw, ch)) = clamp_rect_to_picture(picture, px, py, w, h) else {
        return;
    };
    let Some(plane) = picture.planes.get_mut(0) else {
        return;
    };

    let pitch = plane.pitch;
    for dy in 0..ch {
        let row_start = (y0 + dy).saturating_mul(pitch) + x0.saturating_mul(4);
        for dx in 0..cw {
            let idx = row_start + dx * 4;
            if idx + 3 < plane.pixels.len() {
                plane.pixels[idx + order[0]] = a;
                plane.pixels[idx + order[1]] = x;
                plane.pixels[idx + order[2]] = y;
                plane.pixels[idx + order[3]] = z;
            }
        }
    }
}

fn fill_yuva_picture(
    picture: &mut Picture,
    a: u8,
    y_val: u8,
    u_val: u8,
    v_val: u8,
    px: i32,
    py: i32,
    w: i32,
    h: i32,
) {
    let Some((x0, y0, cw, ch)) = clamp_rect_to_picture(picture, px, py, w, h) else {
        return;
    };
    let values = [y_val, u_val, v_val, a];
    for (plane_idx, &val) in values.iter().enumerate() {
        let Some(plane) = picture.planes.get_mut(plane_idx) else {
            continue;
        };
        let pitch = plane.pitch;
        let pp = plane.pixel_pitch.max(1);
        for dy in 0..ch {
            let start = (y0 + dy).saturating_mul(pitch) + x0.saturating_mul(pp);
            let end = (start + cw.saturating_mul(pp)).min(plane.pixels.len());
            if start < end {
                plane.pixels[start..end].fill(val);
            }
        }
    }
}

fn blend_glyph_to_packed_rgb(
    picture: &mut Picture,
    order: [usize; 4], // [APOS, XPOS, YPOS, ZPOS]
    picture_x: i32,
    picture_y: i32,
    a: u8,
    x: u8,
    y: u8,
    z: u8,
    glyph: &FtBitmapGlyph,
    knockout: bool,
) {
    let pic_w = picture.format.visible_width as i32;
    let pic_h = picture.format.visible_height as i32;
    let Some(plane) = picture.planes.get_mut(0) else {
        return;
    };
    let dst_pitch = plane.pitch;
    let src_pitch = glyph.bitmap.pitch;

    for dy in 0..glyph.bitmap.rows {
        let dst_y = picture_y + dy as i32;
        if dst_y < 0 || dst_y >= pic_h {
            continue;
        }
        let src_row_off = (dy as i32).saturating_mul(src_pitch);
        if src_row_off < 0 {
            continue;
        }
        for dx in 0..glyph.bitmap.width {
            let dst_x = picture_x + dx as i32;
            if dst_x < 0 || dst_x >= pic_w {
                continue;
            }
            let src_idx = src_row_off as usize + dx as usize;
            let Some(&glyph_a) = glyph.bitmap.buffer.get(src_idx) else {
                continue;
            };
            let dst_idx = (dst_y as usize).saturating_mul(dst_pitch) + (dst_x as usize).saturating_mul(4);
            if dst_idx + 3 >= plane.pixels.len() {
                continue;
            }
            let mut da = plane.pixels[dst_idx + order[0]];
            let mut dx_c = plane.pixels[dst_idx + order[1]];
            let mut dy_c = plane.pixels[dst_idx + order[2]];
            let mut dz_c = plane.pixels[dst_idx + order[3]];
            blend_pixel_components(
                &mut da,
                &mut dx_c,
                &mut dy_c,
                &mut dz_c,
                a,
                x,
                y,
                z,
                glyph_a,
                knockout,
            );
            plane.pixels[dst_idx + order[0]] = da;
            plane.pixels[dst_idx + order[1]] = dx_c;
            plane.pixels[dst_idx + order[2]] = dy_c;
            plane.pixels[dst_idx + order[3]] = dz_c;
        }
    }
}

fn blend_glyph_to_yuva(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: u8,
    y_val: u8,
    u_val: u8,
    v_val: u8,
    glyph: &FtBitmapGlyph,
    knockout: bool,
) {
    if picture.planes.len() < 4 {
        return;
    }
    let pic_w = picture.format.visible_width as i32;
    let pic_h = picture.format.visible_height as i32;
    let src_pitch = glyph.bitmap.pitch;

    let (p0, rest) = picture.planes.split_at_mut(1);
    let (p1, rest) = rest.split_at_mut(1);
    let (p2, p3) = rest.split_at_mut(1);
    let y_plane = &mut p0[0];
    let u_plane = &mut p1[0];
    let v_plane = &mut p2[0];
    let a_plane = &mut p3[0];

    for dy in 0..glyph.bitmap.rows {
        let dst_y = picture_y + dy as i32;
        if dst_y < 0 || dst_y >= pic_h {
            continue;
        }
        let src_row_off = (dy as i32).saturating_mul(src_pitch);
        if src_row_off < 0 {
            continue;
        }
        for dx in 0..glyph.bitmap.width {
            let dst_x = picture_x + dx as i32;
            if dst_x < 0 || dst_x >= pic_w {
                continue;
            }
            let src_idx = src_row_off as usize + dx as usize;
            let Some(&glyph_a) = glyph.bitmap.buffer.get(src_idx) else {
                continue;
            };
            let yi = (dst_y as usize).saturating_mul(y_plane.pitch)
                + (dst_x as usize).saturating_mul(y_plane.pixel_pitch.max(1));
            let ui = (dst_y as usize).saturating_mul(u_plane.pitch)
                + (dst_x as usize).saturating_mul(u_plane.pixel_pitch.max(1));
            let vi = (dst_y as usize).saturating_mul(v_plane.pitch)
                + (dst_x as usize).saturating_mul(v_plane.pixel_pitch.max(1));
            let ai = (dst_y as usize).saturating_mul(a_plane.pitch)
                + (dst_x as usize).saturating_mul(a_plane.pixel_pitch.max(1));
            if yi >= y_plane.pixels.len()
                || ui >= u_plane.pixels.len()
                || vi >= v_plane.pixels.len()
                || ai >= a_plane.pixels.len()
            {
                continue;
            }
            blend_pixel_components(
                &mut a_plane.pixels[ai],
                &mut y_plane.pixels[yi],
                &mut u_plane.pixels[ui],
                &mut v_plane.pixels[vi],
                a,
                y_val,
                u_val,
                v_val,
                glyph_a,
                knockout,
            );
        }
    }
}

/// Blends an underline or strikethrough segment (`BlendAXYZLine`).
pub fn blend_axyz_line(
    picture: &mut Picture,
    picture_x: i32,
    picture_y: i32,
    a: u8,
    x: u8,
    y: u8,
    z: u8,
    current: &LineCharacter,
    next: Option<&LineCharacter>,
    draw: FtDrawingFunctions,
) {
    let Some(cur_glyph) = current.glyph.as_ref() else {
        return;
    };
    let mut line_width = cur_glyph.bitmap.width as i32;
    if let Some(next_ch) = next {
        if let Some(next_glyph) = next_ch.glyph.as_ref() {
            line_width = next_glyph.left - cur_glyph.left;
        }
    }

    draw.fill(
        picture,
        a,
        x,
        y,
        z,
        picture_x,
        picture_y + current.line_offset,
        line_width,
        current.line_thickness,
    );
}

// ============================================================================
// Renderers (`RenderYUVP`, `RenderBackground`, `RenderCharAXYZ`, `RenderAXYZ`)
// ============================================================================

/// Renders laid-out glyph lines into a 16-color palettized YUVP picture (`RenderYUVP`).
pub fn render_yuvp(
    region_in: &SubpictureRegion,
    picture: &mut Picture,
    line_head: &LineDesc,
    regionbbox: &FtBBox,
    bbox: &FtBBox,
) {
    let Some(first_ch) = line_head.characters.first() else {
        return;
    };

    let alpha = first_ch.style.font_alpha as i32;
    let (y_col, u_col, v_col) = yuv_from_xrgb(first_ch.style.font_color);

    // Build 16-entry palette
    picture.format.palette.resize(16, [0; 4]);
    for i in 0..8 {
        picture.format.palette[i][0] = 0;
        picture.format.palette[i][1] = 0x80;
        picture.format.palette[i][2] = 0x80;
        picture.format.palette[i][3] = ((YUVP_GAMMA[i] as i32) * alpha / 255) as u8;
    }
    for i in 8..16 {
        picture.format.palette[i][0] = ((i as i32) * 16 * (y_col as i32) / 256) as u8;
        picture.format.palette[i][1] = u_col;
        picture.format.palette[i][2] = v_col;
        picture.format.palette[i][3] = ((YUVP_GAMMA[i] as i32) * alpha / 255) as u8;
    }

    let width = picture.format.width as usize;
    let height = picture.format.height as usize;
    let Some(plane) = picture.planes.get_mut(0) else {
        return;
    };
    let pitch = plane.pitch;
    plane.pixels.fill(0);

    let mut cur_line = Some(line_head);
    while let Some(line) = cur_line {
        let offset = get_aligned_offset(line, bbox, region_in.align);
        for ch in &line.characters {
            let Some(glyph) = ch.glyph.as_ref() else {
                continue;
            };
            let glyph_y = offset.y + regionbbox.y_max - glyph.top + line.origin.y;
            let glyph_x = offset.x + glyph.left - regionbbox.x_min;

            for y in 0..glyph.bitmap.rows {
                let dst_y = glyph_y + y as i32;
                if dst_y < 0 || dst_y as usize >= height {
                    continue;
                }
                let src_row = (y as i32).saturating_mul(glyph.bitmap.pitch);
                if src_row < 0 {
                    continue;
                }
                for x in 0..glyph.bitmap.width {
                    let dst_x = glyph_x + x as i32;
                    if dst_x < 0 || dst_x as usize >= width {
                        continue;
                    }
                    let src_idx = src_row as usize + x as usize;
                    if let Some(&val) = glyph.bitmap.buffer.get(src_idx) {
                        if val != 0 {
                            let dst_idx = (dst_y as usize) * pitch + (dst_x as usize);
                            if dst_idx < plane.pixels.len() {
                                plane.pixels[dst_idx] = ((val as u16 + 8) / 16) as u8;
                            }
                        }
                    }
                }
            }
        }
        cur_line = line.next.as_deref();
    }

    // Outlining 3x3 smoothing pass mirroring the C `p_top` cache loop
    if width >= 3 && height >= 3 {
        let mut prev_row = vec![0u8; width];
        for y in 1..(height - 1) {
            let row_off = y * pitch;
            let next_row_off = (y + 1) * pitch;
            if next_row_off + width > plane.pixels.len() {
                break;
            }
            let mut left = 0u8;
            // Save unmodified current row after computing it so row y+1 sees pre-update row y
            let cur_snapshot = plane.pixels[row_off..row_off + width].to_vec();
            for x in 1..(width - 1) {
                let current = cur_snapshot[x];
                let sum = 8 * (current as i32)
                    + (left as i32)
                    + (cur_snapshot[x + 1] as i32)
                    + (prev_row[x - 1] as i32)
                    + (prev_row[x] as i32)
                    + (prev_row[x + 1] as i32)
                    + (plane.pixels[next_row_off + x - 1] as i32)
                    + (plane.pixels[next_row_off + x] as i32)
                    + (plane.pixels[next_row_off + x + 1] as i32);
                plane.pixels[row_off + x] = (sum / 16) as u8;
                left = current;
            }
            prev_row.copy_from_slice(&cur_snapshot);
        }
        let clear_len = width.min(plane.pixels.len());
        plane.pixels[..clear_len].fill(0);
    }
}

/// Renders per-character/per-line styled background rectangles (`RenderBackground`).
pub fn render_background(
    region_in: &SubpictureRegion,
    line_head: &LineDesc,
    regionbbox: &FtBBox,
    paddedbbox: &FtBBox,
    textbbox: &FtBBox,
    picture: &mut Picture,
    draw: FtDrawingFunctions,
) {
    let vis_w = picture.format.visible_width as i32;
    let vis_h = picture.format.visible_height as i32;

    let mut cur_line = Some(line_head);
    while let Some(line) = cur_line {
        if line.first_visible_char_index < 0 || line.last_visible_char_index < 0 {
            cur_line = line.next.as_deref();
            continue;
        }
        let first_idx = line.first_visible_char_index as usize;
        let last_idx = (line.last_visible_char_index as usize).min(line.characters.len().saturating_sub(1));
        if first_idx >= line.characters.len() || first_idx > last_idx {
            cur_line = line.next.as_deref();
            continue;
        }

        let offset = get_aligned_offset(line, textbbox, region_in.text_flags & SUBPICTURE_ALIGN_MASK);

        let mut linebgbox = line.bbox;
        linebgbox.x_min += offset.x;
        linebgbox.x_max += offset.x;
        linebgbox.y_max += offset.y;
        linebgbox.y_min += offset.y;

        // Add padding
        linebgbox.y_max += paddedbbox.y_max - textbbox.y_max;
        linebgbox.y_min -= textbbox.y_min - paddedbbox.y_min;
        linebgbox.x_min -= textbbox.x_min - paddedbbox.x_min;
        linebgbox.x_max += paddedbbox.x_max - textbbox.x_max;

        // Continue down to next line top if next line has visible characters
        if let Some(next_line) = line.next.as_deref() {
            if next_line.first_visible_char_index >= 0 {
                let next_top = line.bbox.y_min - (line.bbox.y_min - next_line.bbox.y_max);
                linebgbox.y_min = linebgbox.y_min.min(next_top);
            }
        }

        let mut segmentbgbox = linebgbox;
        let mut char_index = first_idx;
        if char_index > 0 {
            segmentbgbox.x_min = offset.x
                + line.characters[first_idx].bbox.x_min
                - (textbbox.x_min - paddedbbox.x_min);
        }

        while char_index <= last_idx {
            let seg_style = &line.characters[char_index].style;
            let mut seg_end = char_index;
            while seg_end + 1 <= last_idx && line.characters[seg_end + 1].style == *seg_style {
                seg_end += 1;
            }

            segmentbgbox.x_max = offset.x + line.characters[seg_end].bbox.x_max;
            if seg_end == last_idx {
                segmentbgbox.x_max += paddedbbox.x_max - textbbox.x_max;
            }

            let ch = &line.characters[char_index];
            if (ch.style.style_flags & STYLE_BACKGROUND) != 0 {
                let (c_x, c_y, c_z) = draw.extract(ch.style.background_color);
                let alpha = ch.style.background_alpha;
                if alpha != STYLE_ALPHA_TRANSPARENT {
                    let abs_x_min = (segmentbgbox.x_min - regionbbox.x_min).max(0);
                    let abs_x_max = (segmentbgbox.x_max - regionbbox.x_min).clamp(0, vis_w);
                    let abs_y_min = (regionbbox.y_max - segmentbgbox.y_min).clamp(0, vis_h);
                    let abs_y_max = (regionbbox.y_max - segmentbgbox.y_max).max(0);

                    draw.fill(
                        picture,
                        alpha,
                        c_x,
                        c_y,
                        c_z,
                        abs_x_min,
                        abs_y_max,
                        abs_x_max - abs_x_min,
                        abs_y_min - abs_y_max,
                    );
                }
            }

            segmentbgbox.x_min = segmentbgbox.x_max;
            char_index = seg_end + 1;
        }

        cur_line = line.next.as_deref();
    }
}

/// Renders shadow (`g == 0`), outline (`g == 1`), or normal (`g == 2`) glyphs for a line (`RenderCharAXYZ`).
pub fn render_char_axyz(
    sys: &FreetypeSys,
    picture: &mut Picture,
    line: &LineDesc,
    offset_x: i32,
    offset_y: i32,
    g: i32,
    draw: FtDrawingFunctions,
) {
    if line.first_visible_char_index < 0 || line.last_visible_char_index < 0 {
        return;
    }
    let first_idx = line.first_visible_char_index as usize;
    let last_idx = (line.last_visible_char_index as usize).min(line.characters.len().saturating_sub(1));
    if first_idx >= line.characters.len() || first_idx > last_idx {
        return;
    }

    for i in first_idx..=last_idx {
        let ch = &line.characters[i];
        let glyph_selected = match g {
            0 => ch.shadow.as_ref(),
            1 => ch.outline.as_ref(),
            _ => ch.glyph.as_ref(),
        };
        let glyph_main = ch.glyph.as_ref();
        if glyph_selected.is_none() && glyph_main.is_none() {
            continue;
        }

        let mut alpha = ch.style.font_alpha;
        let color = match g {
            0 => {
                alpha = ((alpha as i32) * (ch.style.shadow_alpha as i32) / 255) as u8;
                ch.style.shadow_color
            }
            1 => {
                if ch.style.blending_mode == TextBlendingMode::Default {
                    alpha = ((alpha as i32) * (ch.style.outline_alpha as i32) / 255) as u8;
                } else {
                    alpha = ch.style.outline_alpha;
                }
                ch.style.outline_color
            }
            _ => ch.style.font_color,
        };

        if let Some(ruby) = ch.ruby.as_ref() {
            if let Some(rubydesc) = ruby.laid.as_deref() {
                render_char_axyz(
                    sys,
                    picture,
                    rubydesc,
                    offset_x + rubydesc.origin.x,
                    offset_y - rubydesc.origin.y,
                    2,
                    draw,
                );
            }
        }

        if (g == 0 && (ch.style.style_flags & STYLE_SHADOW) == 0)
            || (g == 1 && (ch.style.style_flags & STYLE_OUTLINE) == 0)
        {
            continue;
        }

        let (c_x, c_y, c_z) = draw.extract(color);
        let Some(glyph) = glyph_selected.or(glyph_main) else {
            continue;
        };

        let mut glyph_y = offset_y - glyph.top;
        let mut glyph_x = offset_x + glyph.left;

        if g == 0 && glyph_selected.is_none() {
            let font_ref = if sys.font_default_size != 0 {
                sys.font_default_size
            } else {
                1
            };
            let sx = (sys.shadow_vector_x * font_ref as f32).round() as i32;
            let sy = (sys.shadow_vector_y * font_ref as f32).round() as i32;
            glyph_x += sx;
            glyph_y += sy;
        }

        draw.blend(picture, glyph_x, glyph_y, alpha, c_x, c_y, c_z, glyph);

        if g == 2 && ch.line_thickness > 0 {
            let next_ch = line.characters.get(i + 1);
            blend_axyz_line(
                picture,
                glyph_x,
                glyph_y + ch.bbox.y_max,
                alpha,
                c_x,
                c_y,
                c_z,
                ch,
                next_ch,
                draw,
            );
        }
    }
}

/// Renders background and 3-pass shadow/outline/glyph text into `picture` (`RenderAXYZ`).
pub fn render_axyz(
    sys: &FreetypeSys,
    region_in: &SubpictureRegion,
    picture: &mut Picture,
    line_head: &LineDesc,
    regionbbox: &FtBBox,
    paddedtextbbox: &FtBBox,
    textbbox: &FtBBox,
    draw: FtDrawingFunctions,
) {
    let vis_w = picture.format.visible_width as i32;
    let vis_h = picture.format.visible_height as i32;

    if (region_in.text_flags & VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG) != 0 {
        draw.fill(picture, STYLE_ALPHA_TRANSPARENT, 0, 0, 0, 0, 0, vis_w, vis_h);
    } else {
        let (c_x, c_y, c_z) = draw.extract(sys.default_style.background_color);
        draw.fill(
            picture,
            sys.default_style.background_alpha,
            c_x,
            c_y,
            c_z,
            0,
            0,
            vis_w,
            vis_h,
        );
    }

    render_background(
        region_in,
        line_head,
        regionbbox,
        paddedtextbbox,
        textbbox,
        picture,
        draw,
    );

    for g in 0..3 {
        let mut cur_line = Some(line_head);
        while let Some(line) = cur_line {
            let offset =
                get_aligned_offset(line, textbbox, region_in.text_flags & SUBPICTURE_ALIGN_MASK);
            let glyph_offset_y = offset.y + regionbbox.y_max + line.origin.y;
            let glyph_offset_x = offset.x - regionbbox.x_min;
            render_char_axyz(
                sys,
                picture,
                line,
                glyph_offset_x,
                glyph_offset_y,
                g,
                draw,
            );
            cur_line = line.next.as_deref();
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_video_format(w: u32, h: u32) -> VideoFormat {
        VideoFormat {
            chroma: VLC_CODEC_RGBA,
            width: w,
            height: h,
            visible_width: w,
            visible_height: h,
            sar: VlcRational::new(1, 1),
            ..VideoFormat::default()
        }
    }

    #[test]
    fn test_attachment_mime_and_shadow_vector() {
        assert!(is_supported_attachment("font/ttf"));
        assert!(is_supported_attachment("application/x-font-otf"));
        assert!(!is_supported_attachment("image/png"));

        let (sx, sy) = compute_shadow_vector(0.0, 2.5);
        // Distance is clamped to [0.0, 1.0]
        assert!((sx - 1.0).abs() < 1e-6);
        assert!(sy.abs() < 1e-6);
    }

    #[test]
    fn test_color_conversions_and_drawing_dispatch() {
        assert_eq!(rgb_from_xrgb(0x0012_3456), (0x12, 0x34, 0x56));

        let (y_black, u_black, v_black) = yuv_from_xrgb(0x0000_0000);
        assert_eq!((y_black, u_black, v_black), (16, 128, 128));

        let (y_white, u_white, v_white) = yuv_from_xrgb(0x00FF_FFFF);
        assert_eq!((y_white, u_white, v_white), (235, 128, 128));

        let rgba_draw = get_drawing_functions(VLC_CODEC_BGRA, TextBlendingMode::Transparent).unwrap();
        assert_eq!(rgba_draw.kind, PixelFormatKind::Rgba);
        assert!(rgba_draw.knockout);
        assert!(get_drawing_functions(VLC_CODEC_YUVP, TextBlendingMode::Default).is_none());
    }

    #[test]
    fn test_aligned_offset_and_segments_expansion() {
        let mut sys = FreetypeSys::create(
            FreetypeOptions {
                bold: true,
                color: 0x00FF_0000,
                ..FreetypeOptions::default()
            },
            sample_video_format(1920, 1080),
        )
        .unwrap();

        assert_eq!(sys.default_style.font_color, 0x00FF_0000);
        assert_ne!(sys.default_style.style_flags & STYLE_BOLD, 0);
        assert_ne!(sys.default_style.style_flags & STYLE_SHADOW, 0);

        let attached = sys.load_fonts_from_attachments(
            vec![
                InputAttachment {
                    name: "cover.jpg".into(),
                    mime: "image/jpeg".into(),
                    data: vec![1, 2, 3],
                },
                InputAttachment {
                    name: "sub.ttf".into(),
                    mime: "font/ttf".into(),
                    data: vec![0, 1, 0, 0],
                },
            ],
            |_| {
                vec![AttachmentFontMeta {
                    family_name: "CustomSub".into(),
                    face_index: 0,
                    style_flags: FT_STYLE_FLAG_BOLD | FT_STYLE_FLAG_ITALIC,
                }]
            },
        );
        assert_eq!(attached, 1);
        assert_eq!(sys.registered_attachment_fonts[0].attachment_uri, ":/0");
        assert_eq!(
            sys.registered_attachment_fonts[0].font_flags,
            VLC_FONT_FLAG_BOLD | VLC_FONT_FLAG_ITALIC
        );

        let mut block = LayoutTextBlock::default();
        let segs = vec![TextSegment {
            text: "Hi".into(),
            style: None,
            ruby: vec![TextSegmentRuby {
                base: "漢".into(),
                rt: "かん".into(),
            }],
        }];
        let count = sys.segments_to_text_and_styles(&segs, &mut block);
        assert_eq!(count, 1);
        assert_eq!(block.uchars, vec!['漢' as u32]);
        assert_eq!(
            block.ruby[0].as_ref().unwrap().uchars,
            vec!['か' as u32, 'ん' as u32]
        );

        let textbbox = FtBBox {
            x_min: 10,
            y_min: 0,
            x_max: 110,
            y_max: 40,
        };
        let line = LineDesc {
            width: 40,
            bbox: FtBBox {
                x_min: 15,
                y_min: 0,
                x_max: 55,
                y_max: 40,
            },
            ..LineDesc::default()
        };
        assert_eq!(get_aligned_offset(&line, &textbbox, SUBPICTURE_ALIGN_LEFT).x, -5);
        assert_eq!(get_aligned_offset(&line, &textbbox, SUBPICTURE_ALIGN_RIGHT).x, 55);
        assert_eq!(get_aligned_offset(&line, &textbbox, 0).x, 25);
    }

    #[test]
    fn test_render_rgba_and_yuvp() {
        let mut sys = FreetypeSys::create(
            FreetypeOptions::default(),
            sample_video_format(640, 360),
        )
        .unwrap();

        let glyph = FtBitmapGlyph {
            left: 2,
            top: 4,
            bitmap: FtBitmap {
                rows: 2,
                width: 2,
                pitch: 2,
                buffer: vec![255, 128, 128, 255],
            },
        };

        let line = LineDesc {
            origin: FtVector { x: 0, y: 0 },
            width: 4,
            height: 4,
            first_visible_char_index: 0,
            last_visible_char_index: 0,
            characters: vec![LineCharacter {
                glyph: Some(glyph),
                outline: None,
                shadow: None,
                bbox: FtBBox {
                    x_min: 0,
                    y_min: 0,
                    x_max: 6,
                    y_max: 6,
                },
                style: sys.default_style.clone(),
                ruby: None,
                line_offset: 0,
                line_thickness: 0,
            }],
            bbox: FtBBox {
                x_min: 0,
                y_min: 0,
                x_max: 6,
                y_max: 6,
            },
            next: None,
        };

        let region_in = SubpictureRegion {
            fmt: sample_video_format(640, 360),
            text: vec![TextSegment {
                text: "A".into(),
                style: None,
                ruby: Vec::new(),
            }],
            max_width: 20,
            max_height: 10,
            align: 0,
            text_flags: VLC_SUBPIC_TEXT_FLAG_NO_REGION_BG,
            alpha: 255,
            ..SubpictureRegion::default()
        };

        let out_rgba = sys
            .render(&region_in, &[VLC_CODEC_RGBA], |_| {
                Ok((
                    line.clone(),
                    FtBBox {
                        x_min: 0,
                        y_min: 0,
                        x_max: 6,
                        y_max: 6,
                    },
                    16,
                ))
            })
            .unwrap();
        assert_eq!(out_rgba.fmt.chroma, VLC_CODEC_RGBA);
        assert_eq!(out_rgba.fmt.visible_width, 6);
        assert_eq!(out_rgba.fmt.visible_height, 6);
        assert_eq!(out_rgba.x, 7);
        assert_eq!(out_rgba.y, 2);
        let pic = out_rgba.picture.unwrap();
        assert!(pic.planes[0].pixels.iter().any(|&b| b != 0));

        let out_yuvp = sys
            .render(&region_in, &[VLC_CODEC_YUVP], |_| {
                Ok((
                    line.clone(),
                    FtBBox {
                        x_min: 0,
                        y_min: 0,
                        x_max: 6,
                        y_max: 6,
                    },
                    16,
                ))
            })
            .unwrap();
        assert_eq!(out_yuvp.fmt.chroma, VLC_CODEC_YUVP);
        assert_eq!(out_yuvp.fmt.palette.len(), 16);
    }
}
