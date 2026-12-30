//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/freetype.h`.
//!
//! Upstream provenance:
//! - File: `modules/text_renderer/freetype/freetype.h`
//! - Copyright (C) 2015 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal Helberg, Gildas Bazin, Jean-Baptiste Kempf,
//!            Laurent Aimar, Salah-Eddin Shaban
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)
//!
//! Provides FreeType version/fixed-point helpers, Unicode codepoint and encoding
//! definitions, glyph bounding-box initialization/enlargement helpers, text-style
//! width scaling, and the `FilterSys` (`filter_sys_t`) renderer state structure.

use crate::prelude::{VlcError, VlcFourcc, VlcResult};

/// FreeType signed coordinate / fixed-point position type (`FT_Pos`).
pub type FtPos = i64;

/// Unicode scalar/codepoint type (`uni_char_t`, `uint32_t`).
pub type UniChar = u32;

/// Target UCS-4 iconv encoding name matching host endianness (`FREETYPE_TO_UCS`).
#[cfg(target_endian = "big")]
pub const FREETYPE_TO_UCS: &str = "UCS-4BE";

/// Target UCS-4 iconv encoding name matching host endianness (`FREETYPE_TO_UCS`).
#[cfg(target_endian = "little")]
pub const FREETYPE_TO_UCS: &str = "UCS-4LE";

/// FreeType Unicode character-map encoding tag (`FT_ENCODING_UNICODE`, `'unic'`).
pub const FT_ENCODING_UNICODE: u32 = u32::from_be_bytes(*b"unic");

/// Legacy FreeType `< 2.1.5` bounding-box mode constants.
pub const FT_GLYPH_BBOX_UNSCALED: u32 = 0;
pub const FT_GLYPH_BBOX_SUBPIXELS: u32 = 0;
pub const FT_GLYPH_BBOX_GRIDFIT: u32 = 1;
pub const FT_GLYPH_BBOX_TRUNCATE: u32 = 2;
pub const FT_GLYPH_BBOX_PIXELS: u32 = 3;

/// Encodes a FreeType version tuple `(a, b, c)` into a comparable integer
/// (`MAKE_VERSION(a, b, c)`).
pub const fn make_version(major: u32, minor: u32, patch: u32) -> u32 {
    (major * 0x100) | (minor * 0x10) | patch
}

/// Minimum FreeType version threshold checked in upstream `freetype.h` (`2.1.5`).
pub const FREETYPE_VERSION_2_1_5: u32 = make_version(2, 1, 5);

/// Default FreeType API version assumed by this pure-Rust port (`FREETYPE_VERSION`).
pub const FREETYPE_VERSION: u32 = make_version(2, 13, 0);

/// Floors a 26.6 fixed-point FreeType coordinate to whole pixels (`FT_FLOOR`).
pub const fn ft_floor(x: FtPos) -> FtPos {
    (x & -64) >> 6
}

/// Ceils a 26.6 fixed-point FreeType coordinate to whole pixels (`FT_CEIL`).
pub const fn ft_ceil(x: FtPos) -> FtPos {
    (x.wrapping_add(63) & -64) >> 6
}

/// Multiplies two 16.16 fixed-point values and shifts right by 16 (`FT_MulFix`).
pub const fn ft_mul_fix(v: FtPos, s: FtPos) -> FtPos {
    ((v as i128 * s as i128) >> 16) as FtPos
}

/// Bounding-box computation mode (`FT_Glyph_BBox_Mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum FtGlyphBboxMode {
    /// Return unscaled font units (`FT_GLYPH_BBOX_UNSCALED` / `FT_GLYPH_BBOX_SUBPIXELS`).
    #[default]
    Unscaled = FT_GLYPH_BBOX_UNSCALED,
    /// Return grid-fitted 26.6 coordinates (`FT_GLYPH_BBOX_GRIDFIT`).
    Gridfit = FT_GLYPH_BBOX_GRIDFIT,
    /// Return truncated pixel coordinates (`FT_GLYPH_BBOX_TRUNCATE`).
    Truncate = FT_GLYPH_BBOX_TRUNCATE,
    /// Return grid-fitted pixel coordinates (`FT_GLYPH_BBOX_PIXELS`).
    Pixels = FT_GLYPH_BBOX_PIXELS,
}

impl FtGlyphBboxMode {
    /// Alias matching `FT_GLYPH_BBOX_SUBPIXELS` (`== FT_GLYPH_BBOX_UNSCALED`).
    pub const SUBPIXELS: Self = Self::Unscaled;
}

/// Glyph or region bounding box (`FT_BBox`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct FtBBox {
    pub x_min: FtPos,
    pub y_min: FtPos,
    pub x_max: FtPos,
    pub y_max: FtPos,
}

impl FtBBox {
    /// Creates an empty sentinel bounding box ready for `enlarge` (`BBoxInit`).
    pub const fn init() -> Self {
        Self {
            x_min: FtPos::MAX,
            y_min: FtPos::MAX,
            x_max: FtPos::MIN,
            y_max: FtPos::MIN,
        }
    }

    /// Resets this bounding box to empty sentinel bounds (`BBoxInit`).
    pub fn reset(&mut self) {
        bbox_init(self);
    }

    /// Expands this bounding box to include `other` (`BBoxEnlarge`).
    pub fn enlarge(&mut self, other: &Self) {
        bbox_enlarge(self, other);
    }

    /// Returns `true` if the bounding box has not been populated or is inverted.
    pub const fn is_empty(&self) -> bool {
        self.x_min > self.x_max || self.y_min > self.y_max
    }

    /// Returns the horizontal span (`x_max - x_min`), or `0` when empty.
    pub const fn width(&self) -> FtPos {
        if self.is_empty() {
            0
        } else {
            self.x_max.saturating_sub(self.x_min)
        }
    }

    /// Returns the vertical span (`y_max - y_min`), or `0` when empty.
    pub const fn height(&self) -> FtPos {
        if self.is_empty() {
            0
        } else {
            self.y_max.saturating_sub(self.y_min)
        }
    }
}

impl Default for FtBBox {
    fn default() -> Self {
        Self::init()
    }
}

/// Initializes `box_` to inverted extreme sentinel bounds (`BBoxInit`).
#[inline]
pub fn bbox_init(box_: &mut FtBBox) {
    box_.x_min = FtPos::MAX;
    box_.y_min = FtPos::MAX;
    box_.x_max = FtPos::MIN;
    box_.y_max = FtPos::MIN;
}

/// Expands `max` in-place to enclose `box_` (`BBoxEnlarge`).
#[inline]
pub fn bbox_enlarge(max: &mut FtBBox, box_: &FtBBox) {
    max.x_min = max.x_min.min(box_.x_min);
    max.y_min = max.y_min.min(box_.y_min);
    max.x_max = max.x_max.max(box_.x_max);
    max.y_max = max.y_max.max(box_.y_max);
}

/* Text style constants and structures mirrored from `vlc_text_style.h` so this
 * module remains completely self-contained. */

pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;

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

/// Line-wrapping behavior (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleWrapInfo {
    #[default]
    Default = 0,
    Char = 1,
    None = 2,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum StyleBlendingMode {
    #[default]
    Default = 0,
    Transparent = 1,
}

/// Text formatting style descriptor (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub font_name: Option<String>,
    pub mono_font_name: Option<String>,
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
    pub wrap_info: StyleWrapInfo,
    pub blending_mode: StyleBlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font_name: None,
            mono_font_name: None,
            features: STYLE_NO_DEFAULTS,
            style_flags: 0,
            font_relsize: STYLE_DEFAULT_REL_FONT_SIZE,
            font_size: STYLE_DEFAULT_FONT_SIZE,
            font_color: 0x00FF_FFFF,
            font_alpha: STYLE_ALPHA_OPAQUE,
            spacing: 0,
            outline_color: 0x0000_0000,
            outline_alpha: STYLE_ALPHA_OPAQUE,
            outline_width: 1,
            shadow_color: 0x0000_0000,
            shadow_alpha: STYLE_ALPHA_OPAQUE,
            shadow_width: 1,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_OPAQUE,
            wrap_info: StyleWrapInfo::Default,
            blending_mode: StyleBlendingMode::Default,
        }
    }
}

/// Adjusts glyph width based on `STYLE_HALFWIDTH` / `STYLE_DOUBLEWIDTH` flags
/// (`GetFontWidthForStyle`).
///
/// Mirrors the exact precedence of the upstream C helper: `STYLE_HALFWIDTH`
/// is checked before `STYLE_DOUBLEWIDTH`.
#[inline]
pub const fn get_font_width_for_style(style: &TextStyle, size: i32) -> i32 {
    if (style.style_flags & STYLE_HALFWIDTH) != 0 {
        size / 2
    } else if (style.style_flags & STYLE_DOUBLEWIDTH) != 0 {
        size * 2
    } else {
        size
    }
}

/// Font face identifier (`vlc_face_id_t` from `ftcache.h`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct VlcFaceId {
    pub filename: String,
    pub idx: u32,
    pub charmap_index: u32,
}

/// Font family descriptor (`vlc_family_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcFamily {
    pub name: String,
}

/// FreeType library handle state (`FT_Library`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtLibrary {
    pub version: u32,
    pub initialized: bool,
}

/// FreeType path stroker handle state (`FT_Stroker`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtStroker {
    pub radius: FtPos,
    pub initialized: bool,
}

/// Embedded input font attachment (`input_attachment_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct InputAttachment {
    pub name: String,
    pub mime: String,
    pub description: String,
    pub data: Vec<u8>,
}

/// Platform font-selection context (`vlc_font_select_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcFontSelect {
    pub families: Vec<VlcFamily>,
    pub default_family: Option<String>,
}

/// Face and glyph cache state (`vlc_ftcache_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VlcFtcache {
    pub active_face_id: Option<VlcFaceId>,
    pub max_faces: u32,
}

/// Freetype renderer filter private state (`filter_sys_t`).
///
/// Mirrors the fields of `filter_sys_t` in `modules/text_renderer/freetype/freetype.h`
/// using owned safe Rust fields instead of raw pointers and explicit counts.
#[derive(Debug, Clone, PartialEq)]
pub struct FilterSys {
    /// Handle to FreeType library (`p_library`).
    pub library: Option<FtLibrary>,
    /// Active face identifier (`p_faceid`).
    pub face_id: Option<VlcFaceId>,
    /// Handle to FreeType path stroker (`p_stroker`).
    pub stroker: Option<FtStroker>,
    /// Default text style (`p_default_style`).
    pub default_style: Option<TextStyle>,
    /// Renderer-forced style overrides (`p_forced_style`).
    pub forced_style: Option<TextStyle>,
    /// Default font file path (`psz_fontfile`).
    pub font_file: Option<String>,
    /// Monospace font file path (`psz_monofontfile`).
    pub mono_font_file: Option<String>,
    /// Horizontal drop-shadow vector (`f_shadow_vector_x`).
    pub shadow_vector_x: f32,
    /// Vertical drop-shadow vector (`f_shadow_vector_y`).
    pub shadow_vector_y: f32,
    /// Attached font resources (`pp_font_attachments` / `i_font_attachments`).
    pub font_attachments: Vec<InputAttachment>,
    /// Current text scaling percentage, defaulting to `100` (`i_scale`).
    pub scale: i32,
    /// Default font pixel size (`i_font_default_size`).
    pub font_default_size: i32,
    /// Outline thickness in pixels (`i_outline_thickness`).
    pub outline_thickness: i32,
    /// Optional forced output chroma (`i_forced_chroma`).
    pub forced_chroma: VlcFourcc,
    /// Font-selection context (`fs`).
    pub fs: Option<VlcFontSelect>,
    /// Font face and glyph cache (`ftcache`).
    pub ftcache: Option<VlcFtcache>,
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            library: None,
            face_id: None,
            stroker: None,
            default_style: None,
            forced_style: None,
            font_file: None,
            mono_font_file: None,
            shadow_vector_x: 0.0,
            shadow_vector_y: 0.0,
            font_attachments: Vec::new(),
            scale: 100,
            font_default_size: STYLE_DEFAULT_FONT_SIZE,
            outline_thickness: 0,
            forced_chroma: VlcFourcc::default(),
            fs: None,
            ftcache: None,
        }
    }
}

impl FilterSys {
    /// Creates a new `FilterSys` with upstream default scaling (`100%`) and font size.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the number of attached font resources (`i_font_attachments`).
    pub fn font_attachment_count(&self) -> usize {
        self.font_attachments.len()
    }

    /// Validates that `scale` is strictly positive, returning it or `InvalidArg`.
    pub fn validate_scale(&self) -> VlcResult<i32> {
        if self.scale <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "freetype scale must be > 0, got {}",
                self.scale
            )));
        }
        Ok(self.scale)
    }

    /// Computes the horizontal glyph width for `style` and `size` (`GetFontWidthForStyle`).
    pub const fn effective_font_width(&self, style: &TextStyle, size: i32) -> i32 {
        get_font_width_for_style(style, size)
    }
}

/// Contract for selecting and loading a font face (`SelectAndLoadFace`).
pub trait FaceLoader {
    /// Selects and loads the appropriate font face for `style` and `codepoint`.
    fn select_and_load_face(
        &mut self,
        style: &TextStyle,
        codepoint: UniChar,
    ) -> VlcResult<VlcFaceId>;
}

impl FaceLoader for FilterSys {
    fn select_and_load_face(
        &mut self,
        style: &TextStyle,
        _codepoint: UniChar,
    ) -> VlcResult<VlcFaceId> {
        let is_mono = (style.style_flags & STYLE_MONOSPACED) != 0;

        if is_mono {
            if let Some(mono) = &self.mono_font_file {
                let face = VlcFaceId {
                    filename: mono.clone(),
                    idx: 0,
                    charmap_index: 0,
                };
                self.face_id = Some(face.clone());
                return Ok(face);
            }
        }

        if let Some(font) = &self.font_file {
            let face = VlcFaceId {
                filename: font.clone(),
                idx: 0,
                charmap_index: 0,
            };
            self.face_id = Some(face.clone());
            return Ok(face);
        }

        if let Some(active) = self.ftcache.as_ref().and_then(|c| c.active_face_id.as_ref()) {
            let face = active.clone();
            self.face_id = Some(face.clone());
            return Ok(face);
        }

        if let Some(existing) = &self.face_id {
            return Ok(existing.clone());
        }

        Err(VlcError::NotFound(
            "no configured font file or cached face available".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_and_fixed_point_macros_match_c() {
        assert_eq!(make_version(2, 1, 5), 0x215);
        assert!(FREETYPE_VERSION >= FREETYPE_VERSION_2_1_5);

        assert_eq!(ft_floor(0), 0);
        assert_eq!(ft_floor(63), 0);
        assert_eq!(ft_floor(64), 1);
        assert_eq!(ft_floor(-1), -1);
        assert_eq!(ft_floor(-64), -1);
        assert_eq!(ft_floor(-65), -2);

        assert_eq!(ft_ceil(0), 0);
        assert_eq!(ft_ceil(1), 1);
        assert_eq!(ft_ceil(64), 1);
        assert_eq!(ft_ceil(65), 2);
        assert_eq!(ft_ceil(-64), -1);
        assert_eq!(ft_ceil(-63), 0);

        assert_eq!(ft_mul_fix(100, 1 << 16), 100);
        assert_eq!(ft_mul_fix(-100, 1 << 15), -50);
    }

    #[test]
    fn bbox_init_and_enlarge_track_extents() {
        let mut max_box = FtBBox::init();
        assert!(max_box.is_empty());
        assert_eq!(max_box.width(), 0);
        assert_eq!(max_box.height(), 0);

        let a = FtBBox {
            x_min: 10,
            y_min: -20,
            x_max: 50,
            y_max: 30,
        };
        bbox_enlarge(&mut max_box, &a);
        assert_eq!(max_box, a);
        assert!(!max_box.is_empty());
        assert_eq!(max_box.width(), 40);
        assert_eq!(max_box.height(), 50);

        let b = FtBBox {
            x_min: -5,
            y_min: 0,
            x_max: 40,
            y_max: 80,
        };
        max_box.enlarge(&b);
        assert_eq!(
            max_box,
            FtBBox {
                x_min: -5,
                y_min: -20,
                x_max: 50,
                y_max: 80,
            }
        );

        bbox_init(&mut max_box);
        assert!(max_box.is_empty());
    }

    #[test]
    fn font_width_for_style_honors_halfwidth_and_doublewidth_precedence() {
        let mut style = TextStyle::default();
        assert_eq!(get_font_width_for_style(&style, 24), 24);

        style.style_flags = STYLE_HALFWIDTH;
        assert_eq!(get_font_width_for_style(&style, 24), 12);

        style.style_flags = STYLE_DOUBLEWIDTH;
        assert_eq!(get_font_width_for_style(&style, 24), 48);

        // Upstream checks STYLE_HALFWIDTH before STYLE_DOUBLEWIDTH.
        style.style_flags = STYLE_HALFWIDTH | STYLE_DOUBLEWIDTH;
        assert_eq!(get_font_width_for_style(&style, 24), 12);
    }

    #[test]
    fn filter_sys_defaults_and_face_selection() {
        let mut sys = FilterSys::new();
        assert_eq!(sys.scale, 100);
        assert_eq!(sys.validate_scale(), Ok(100));
        assert_eq!(sys.font_attachment_count(), 0);

        let style = TextStyle::default();
        assert!(matches!(
            sys.select_and_load_face(&style, 'A' as UniChar),
            Err(VlcError::NotFound(_))
        ));

        sys.font_file = Some("sans.ttf".to_string());
        sys.mono_font_file = Some("mono.ttf".to_string());

        let normal_face = sys
            .select_and_load_face(&style, 'A' as UniChar)
            .expect("default font should resolve");
        assert_eq!(normal_face.filename, "sans.ttf");

        let mono_style = TextStyle {
            style_flags: STYLE_MONOSPACED,
            ..TextStyle::default()
        };
        let mono_face = sys
            .select_and_load_face(&mono_style, 'A' as UniChar)
            .expect("mono font should resolve");
        assert_eq!(mono_face.filename, "mono.ttf");
    }
}
