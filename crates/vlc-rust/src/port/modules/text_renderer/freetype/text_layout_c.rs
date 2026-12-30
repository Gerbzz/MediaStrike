//! Pure-Rust port of `videolan/vlc` `modules/text_renderer/freetype/text_layout.c`
//! (and accompanying layout definitions from `text_layout.h` / `freetype.h`).
//!
//! Copyright (C) 2015 VLC authors and VideoLAN (upstream C implementation).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

#[allow(unused_imports)]
use crate::prelude::*;

/// Maximum number of fallback font faces tried per run (upstream `MAX_FACES`).
pub const MAX_FACES: usize = 5;

/// Style flags matching `vlc_text_style.h`.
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

pub const STYLE_ALPHA_OPAQUE: u8 = 0xFF;
pub const STYLE_ALPHA_TRANSPARENT: u8 = 0x00;
pub const STYLE_DEFAULT_FONT_SIZE: i32 = 20;
pub const STYLE_DEFAULT_REL_FONT_SIZE: f32 = 6.25;

/// FreeType face style flags (`FT_STYLE_FLAG_*`).
pub const FT_STYLE_FLAG_ITALIC: i32 = 1 << 0;
pub const FT_STYLE_FLAG_BOLD: i32 = 1 << 1;

/// Floor a 26.6 fixed-point coordinate to integer pixels (`FT_FLOOR`).
#[inline]
pub const fn ft_floor(x: i32) -> i32 {
    (x & !63) >> 6
}

/// Ceil a 26.6 fixed-point coordinate to integer pixels (`FT_CEIL`).
#[inline]
pub const fn ft_ceil(x: i32) -> i32 {
    ((x.saturating_add(63)) & !63) >> 6
}

/// Fixed-point 16.16 multiply (`FT_MulFix`).
#[inline]
pub const fn ft_mul_fix(v: i32, s: i32) -> i32 {
    (((v as i64) * (s as i64)) >> 16) as i32
}

/// 2D vector (`FT_Vector`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtVector {
    pub x: i32,
    pub y: i32,
}

/// Bounding box (`FT_BBox`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FtBBox {
    pub x_min: i32,
    pub y_min: i32,
    pub x_max: i32,
    pub y_max: i32,
}

impl Default for FtBBox {
    fn default() -> Self {
        Self::init()
    }
}

impl FtBBox {
    /// Initializes an inverted empty bounding box (`BBoxInit`).
    #[inline]
    pub const fn init() -> Self {
        Self {
            x_min: i32::MAX,
            y_min: i32::MAX,
            x_max: i32::MIN,
            y_max: i32::MIN,
        }
    }

    /// Expands this bounding box to include `other` (`BBoxEnlarge`).
    #[inline]
    pub fn enlarge(&mut self, other: &Self) {
        self.x_min = self.x_min.min(other.x_min);
        self.y_min = self.y_min.min(other.y_min);
        self.x_max = self.x_max.max(other.x_max);
        self.y_max = self.y_max.max(other.y_max);
    }

    #[inline]
    pub const fn width(&self) -> i32 {
        if self.x_max > self.x_min {
            self.x_max - self.x_min
        } else {
            0
        }
    }

    #[inline]
    pub const fn height(&self) -> i32 {
        if self.y_max > self.y_min {
            self.y_max - self.y_min
        } else {
            0
        }
    }
}

/// Initializes an inverted empty bounding box (`BBoxInit`).
#[inline]
pub fn bbox_init(box_: &mut FtBBox) {
    *box_ = FtBBox::init();
}

/// Enlarges `max` to enclose `other` (`BBoxEnlarge`).
#[inline]
pub fn bbox_enlarge(max: &mut FtBBox, other: &FtBBox) {
    max.enlarge(other);
}

/// 2x2 16.16 transformation matrix (`FT_Matrix`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtMatrix {
    pub xx: i32,
    pub xy: i32,
    pub yx: i32,
    pub yy: i32,
}

/// Glyph representation format (`FT_Glyph_Format`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum GlyphFormat {
    #[default]
    Outline,
    Bitmap,
}

/// Rendered or outline glyph metadata (`FT_BitmapGlyph` + `FT_Glyph`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct BitmapGlyph {
    pub format: GlyphFormat,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub rows: u32,
    /// 16.16 fixed-point advance X (matches `FT_GlyphRec::advance.x`).
    pub advance_x_16_16: i32,
    /// 16.16 fixed-point advance Y (matches `FT_GlyphRec::advance.y`).
    pub advance_y_16_16: i32,
    /// Pixel-space glyph control box (from `FT_Glyph_Get_CBox(..., FT_GLYPH_BBOX_PIXELS)`).
    pub cbox: FtBBox,
    pub style_flags: i32,
    pub stroked_radius: i32,
    pub transformed_matrix: Option<FtMatrix>,
    pub emboldened: bool,
}

/// Line breaking policy (`text_style_t::e_wrapinfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum WrapInfo {
    #[default]
    Default,
    Char,
    None,
}

/// Blending mode (`text_style_t::e_blending_mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BlendingMode {
    #[default]
    Default,
    Transparent,
}

/// Text style configuration (`text_style_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct TextStyle {
    pub fontname: String,
    pub monofontname: String,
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
    pub wrap_info: WrapInfo,
    pub blending_mode: BlendingMode,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            fontname: "sans-serif".to_string(),
            monofontname: "monospace".to_string(),
            features: 0,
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
            shadow_alpha: STYLE_ALPHA_TRANSPARENT,
            shadow_width: 0,
            background_color: 0x0000_0000,
            background_alpha: STYLE_ALPHA_TRANSPARENT,
            wrap_info: WrapInfo::Default,
            blending_mode: BlendingMode::Default,
        }
    }
}

/// Computes font width for halfwidth/doublewidth flags (`GetFontWidthForStyle`).
#[inline]
pub fn get_font_width_for_style(style: &TextStyle, mut size: i32) -> i32 {
    if (style.style_flags & STYLE_HALFWIDTH) != 0 {
        size /= 2;
    } else if (style.style_flags & STYLE_DOUBLEWIDTH) != 0 {
        size *= 2;
    }
    size
}

/// Font cache metrics (`vlc_ftcache_metrics_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtCacheMetrics {
    pub width_px: i32,
    pub height_px: i32,
}

/// Loaded font face metrics needed by `LayoutLine`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FaceMetrics {
    pub underline_position: i32,
    pub underline_thickness: i32,
    pub descender: i32,
    pub max_advance_height: i32,
    pub y_scale: i32,
    pub style_flags: i32,
}

impl Default for FaceMetrics {
    fn default() -> Self {
        Self {
            underline_position: -2,
            underline_thickness: 1,
            descender: -4,
            max_advance_height: 24,
            y_scale: 1 << 16,
            style_flags: 0,
        }
    }
}

/// Unicode bidirectional character type (FriBidi-compatible).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum BidiType {
    #[default]
    Ltr,
    Rtl,
    Al,
    En,
    An,
    Ws,
    Cs,
    On,
    Bs,
    Ss,
    Nsm,
    Bn,
}

/// Paragraph base direction (`FriBidiParType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ParDirection {
    Ltr,
    Rtl,
    #[default]
    Auto,
}

/// Run direction (`hb_direction_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum RunDirection {
    #[default]
    Ltr,
    Rtl,
}

/// Unicode script tag (`hb_script_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum UnicodeScript {
    #[default]
    Common,
    Inherited,
    Latin,
    Greek,
    Cyrillic,
    Hebrew,
    Arabic,
    Devanagari,
    Thai,
    Hangul,
    Hiragana,
    Katakana,
    Han,
}

/// Shaped glyph output produced by a shaper (HarfBuzz-compatible).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ShapedGlyph {
    pub glyph_index: u32,
    pub cluster: usize,
    pub x_offset: i32,
    pub y_offset: i32,
    pub x_advance: i32,
    pub y_advance: i32,
}

/// Backend interface abstracting FreeType/ftcache/HarfBuzz/font-fallback lookups.
pub trait TextLayoutBackend {
    /// Converts style font size into live pixel height (`ConvertToLiveSize`).
    fn convert_to_live_size(&self, style: &TextStyle) -> i32;

    /// Selects and loads a font face supporting `codepoint` (`SelectAndLoadFace`).
    fn select_and_load_face(&self, style: &TextStyle, codepoint: u32) -> Option<usize>;

    /// Looks up the glyph index in `face_id`'s charmap (`vlc_ftcache_LookupCMapIndex`).
    fn lookup_cmap_index(&self, face_id: usize, codepoint: u32) -> u32;

    /// Loads face metrics for `face_id` at `metrics` (`vlc_ftcache_LoadFaceByID`).
    fn load_face_by_id(&self, face_id: usize, metrics: &FtCacheMetrics) -> Option<FaceMetrics>;

    /// Fetches a glyph for `face_id` and `glyph_index` (`vlc_ftcache_GetGlyphForCurrentFace`).
    fn get_glyph(&self, face_id: usize, glyph_index: u32, metrics: &FtCacheMetrics) -> Option<BitmapGlyph>;

    /// Produces an outlined glyph (`vlc_ftcache_GetOutlinedGlyph`).
    fn get_outlined_glyph(
        &self,
        face_id: usize,
        glyph_index: u32,
        metrics: &FtCacheMetrics,
        radius: i32,
        source: &BitmapGlyph,
    ) -> Option<BitmapGlyph>;

    /// Shapes a run of codepoints, returning `Some(shaped)` when HarfBuzz-style shaping
    /// is available, or `None` to fall back to FriBidi/simple cmap glyph loading.
    fn shape_run(
        &self,
        face_id: usize,
        metrics: &FtCacheMetrics,
        code_points: &[u32],
        script: UnicodeScript,
        direction: RunDirection,
    ) -> Option<Vec<ShapedGlyph>>;
}

/// Configuration & state corresponding to `filter_t` / `filter_sys_t` for text layout.
#[derive(Debug, Clone)]
pub struct LayoutContext {
    pub default_face_id: Option<usize>,
    pub default_style: TextStyle,
    pub shadow_vector_x: f32,
    pub shadow_vector_y: f32,
    pub outline_thickness: i32,
    pub has_stroker: bool,
    pub text_direction: ParDirection,
    pub scale: i32,
    pub font_default_size: i32,
}

impl Default for LayoutContext {
    fn default() -> Self {
        Self {
            default_face_id: Some(1),
            default_style: TextStyle::default(),
            shadow_vector_x: 0.0,
            shadow_vector_y: 0.0,
            outline_thickness: 10,
            has_stroker: true,
            text_direction: ParDirection::Auto,
            scale: 100,
            font_default_size: STYLE_DEFAULT_FONT_SIZE,
        }
    }
}

/// Pure-Rust deterministic reference backend for testing and standalone layout.
#[derive(Debug, Clone)]
pub struct SimpleTextLayoutBackend {
    pub enable_shaping: bool,
    pub space_advance_px: i32,
    pub glyph_advance_px: i32,
    pub wide_advance_px: i32,
    pub scale: i32,
}

impl Default for SimpleTextLayoutBackend {
    fn default() -> Self {
        Self {
            enable_shaping: true,
            space_advance_px: 8,
            glyph_advance_px: 12,
            wide_advance_px: 20,
            scale: 100,
        }
    }
}

impl TextLayoutBackend for SimpleTextLayoutBackend {
    fn convert_to_live_size(&self, style: &TextStyle) -> i32 {
        let base = if style.font_size > 0 {
            style.font_size
        } else {
            STYLE_DEFAULT_FONT_SIZE
        };
        ((base * self.scale.max(1)) / 100).max(1)
    }

    fn select_and_load_face(&self, style: &TextStyle, _codepoint: u32) -> Option<usize> {
        let mut h: usize = 1;
        let name = if (style.style_flags & STYLE_MONOSPACED) != 0 {
            &style.monofontname
        } else {
            &style.fontname
        };
        for b in name.bytes() {
            h = h.wrapping_mul(31).wrapping_add(b as usize);
        }
        Some(h.max(1))
    }

    fn lookup_cmap_index(&self, _face_id: usize, codepoint: u32) -> u32 {
        if codepoint == 0 {
            0
        } else if codepoint == b' ' as u32 {
            3
        } else {
            codepoint
        }
    }

    fn load_face_by_id(&self, _face_id: usize, metrics: &FtCacheMetrics) -> Option<FaceMetrics> {
        let h = metrics.height_px.max(1);
        Some(FaceMetrics {
            underline_position: -(h / 10).max(1),
            underline_thickness: (h / 16).max(1),
            descender: -(h / 5).max(1),
            max_advance_height: (h * 6) / 5,
            y_scale: 1 << 16,
            style_flags: 0,
        })
    }

    fn get_glyph(
        &self,
        _face_id: usize,
        glyph_index: u32,
        metrics: &FtCacheMetrics,
    ) -> Option<BitmapGlyph> {
        if glyph_index == 0 {
            return None;
        }
        let scale_num = metrics.height_px.max(1);
        let base_adv = if glyph_index == 3 {
            (self.space_advance_px * scale_num) / STYLE_DEFAULT_FONT_SIZE
        } else if glyph_index >= 0x3000 {
            (self.wide_advance_px * scale_num) / STYLE_DEFAULT_FONT_SIZE
        } else {
            (self.glyph_advance_px * scale_num) / STYLE_DEFAULT_FONT_SIZE
        };
        let adv_px = base_adv.max(1);
        let is_space = glyph_index == 3;
        let ascent = (scale_num * 4) / 5;
        let descent = (scale_num / 5).max(1);
        let cbox = if is_space {
            FtBBox {
                x_min: 0,
                y_min: 0,
                x_max: 0,
                y_max: 0,
            }
        } else {
            FtBBox {
                x_min: 0,
                y_min: -descent,
                x_max: adv_px,
                y_max: ascent,
            }
        };
        Some(BitmapGlyph {
            format: GlyphFormat::Outline,
            left: cbox.x_min,
            top: cbox.y_max,
            width: if is_space { 0 } else { adv_px as u32 },
            rows: if is_space { 0 } else { (ascent + descent) as u32 },
            advance_x_16_16: adv_px << 16,
            advance_y_16_16: 0,
            cbox,
            style_flags: 0,
            stroked_radius: 0,
            transformed_matrix: None,
            emboldened: false,
        })
    }

    fn get_outlined_glyph(
        &self,
        _face_id: usize,
        _glyph_index: u32,
        _metrics: &FtCacheMetrics,
        radius: i32,
        source: &BitmapGlyph,
    ) -> Option<BitmapGlyph> {
        let mut out = source.clone();
        out.stroked_radius = radius;
        let r_px = ft_ceil(radius).max(0);
        if out.rows > 0 {
            out.cbox.x_min -= r_px;
            out.cbox.y_min -= r_px;
            out.cbox.x_max += r_px;
            out.cbox.y_max += r_px;
            out.left = out.cbox.x_min;
            out.top = out.cbox.y_max;
            out.width = out.width.saturating_add((r_px * 2) as u32);
            out.rows = out.rows.saturating_add((r_px * 2) as u32);
        }
        Some(out)
    }

    fn shape_run(
        &self,
        face_id: usize,
        metrics: &FtCacheMetrics,
        code_points: &[u32],
        _script: UnicodeScript,
        direction: RunDirection,
    ) -> Option<Vec<ShapedGlyph>> {
        if !self.enable_shaping || code_points.is_empty() {
            return None;
        }
        let mut glyphs = Vec::with_capacity(code_points.len());
        for (idx, &cp) in code_points.iter().enumerate() {
            let g_idx = self.lookup_cmap_index(face_id, cp);
            let adv_26_6 = if let Some(g) = self.get_glyph(face_id, g_idx, metrics) {
                g.advance_x_16_16 >> 10
            } else {
                0
            };
            glyphs.push(ShapedGlyph {
                glyph_index: g_idx,
                cluster: idx,
                x_offset: 0,
                y_offset: 0,
                x_advance: adv_26_6,
                y_advance: 0,
            });
        }
        // HarfBuzz returns RTL runs in visual (reversed) order.
        if direction == RunDirection::Rtl {
            glyphs.reverse();
        }
        Some(glyphs)
    }
}

/// A laid-out character (`line_character_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineCharacter {
    pub glyph: Option<BitmapGlyph>,
    pub outline: Option<BitmapGlyph>,
    pub shadow: Option<BitmapGlyph>,
    pub bbox: FtBBox,
    pub style: TextStyle,
    pub ruby_id: Option<usize>,
    pub line_offset: i32,
    pub line_thickness: i32,
}

impl Default for LineCharacter {
    fn default() -> Self {
        Self {
            glyph: None,
            outline: None,
            shadow: None,
            bbox: FtBBox::init(),
            style: TextStyle::default(),
            ruby_id: None,
            line_offset: 0,
            line_thickness: 0,
        }
    }
}

/// A laid-out line of glyphs (`line_desc_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct LineDesc {
    pub origin: FtVector,
    pub width: i32,
    pub height: i32,
    pub first_visible_char_index: isize,
    pub last_visible_char_index: isize,
    pub characters: Vec<LineCharacter>,
    pub bbox: FtBBox,
}

impl LineDesc {
    /// Allocates a new empty line with capacity `count` (`NewLine`).
    pub fn new(count: usize) -> Self {
        Self {
            origin: FtVector::default(),
            width: 0,
            height: 0,
            first_visible_char_index: -1,
            last_visible_char_index: -2,
            characters: Vec::with_capacity(count),
            bbox: FtBBox::init(),
        }
    }
}

/// Compatibility helper matching `NewLine`.
pub fn new_line(count: usize) -> LineDesc {
    LineDesc::new(count)
}

/// Compatibility helper matching `FreeLines`.
pub fn free_lines(lines: &mut Vec<LineDesc>) {
    lines.clear();
}

/// Ruby annotation block (`ruby_block_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct RubyBlock {
    pub uchars: Vec<u32>,
    pub style: TextStyle,
    pub laid: Option<LineDesc>,
}

/// Text block input parameters (`layout_text_block_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutTextBlockInput {
    pub uchars: Vec<u32>,
    pub styles: Vec<TextStyle>,
    /// Per-character index into `ruby_blocks`, if any.
    pub ruby_indices: Vec<Option<usize>>,
    pub balanced: bool,
    pub grid: bool,
    pub max_width: u32,
    pub max_height: u32,
}

/// Within a paragraph, `RunDesc` represents a run of characters sharing
/// font face, size, style, Unicode script, and text direction (`run_desc_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct RunDesc {
    pub start_offset: usize,
    pub end_offset: usize,
    pub face_id: Option<usize>,
    pub style: TextStyle,
    pub script: UnicodeScript,
    pub direction: RunDirection,
}

/// Glyph bitmaps and 26.6 positioning values (`glyph_bitmaps_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GlyphBitmaps {
    pub glyph: Option<BitmapGlyph>,
    pub outline: Option<BitmapGlyph>,
    pub shadow: Option<BitmapGlyph>,
    pub glyph_bbox: FtBBox,
    pub outline_bbox: FtBBox,
    pub shadow_bbox: FtBBox,
    pub x_offset: i32,
    pub y_offset: i32,
    pub x_advance: i32,
    pub y_advance: i32,
}

/// Paragraph shaping & layout workspace (`paragraph_t`).
#[derive(Debug, Clone)]
pub struct Paragraph {
    pub code_points: Vec<u32>,
    pub glyph_indices: Vec<u32>,
    pub styles: Vec<TextStyle>,
    pub ruby: Vec<Option<usize>>,
    pub faces_idx: Vec<Option<usize>>,
    pub run_ids: Vec<usize>,
    pub glyph_bitmaps: Vec<GlyphBitmaps>,
    pub runs: Vec<RunDesc>,
    pub scripts: Vec<UnicodeScript>,
    pub types: Vec<BidiType>,
    pub levels: Vec<u8>,
    pub reordered_indices: Vec<usize>,
    pub paragraph_type: ParDirection,
}

#[inline]
fn shift_char(c: &mut LineCharacter, x: i32, y: i32) {
    c.bbox.y_min += y;
    c.bbox.y_max += y;
    c.bbox.x_min += x;
    c.bbox.x_max += x;
}

#[inline]
fn shift_line(line: &mut LineDesc, x: i32, y: i32) {
    for ch in &mut line.characters {
        shift_char(ch, x, y);
    }
    line.origin.y += y;
    line.origin.x += x;
    line.bbox.y_min += y;
    line.bbox.y_max += y;
    line.bbox.x_min += x;
    line.bbox.x_max += x;
}

#[inline]
fn move_line_to(line: &mut LineDesc, x: i32, y: i32) {
    let dx = x - line.bbox.x_min;
    let dy = y - line.bbox.y_max;
    shift_line(line, dx, dy);
}

#[inline]
fn indent_chars_from(line: &mut LineDesc, start: usize, count: usize, w: i32, h: i32) {
    let end = start.saturating_add(count).min(line.characters.len());
    for ch in &mut line.characters[start..end] {
        shift_char(ch, w, h);
        line.bbox.enlarge(&ch.bbox);
    }
}

#[inline]
fn ruby_base_advance(line: &LineDesc, start: usize) -> (i32, usize) {
    let mut total = 0;
    let mut count = 0;
    let target_ruby = line.characters[start].ruby_id;
    for ch in &line.characters[start..] {
        if ch.ruby_id != target_ruby {
            break;
        }
        count += 1;
        total += ch.bbox.x_max - ch.bbox.x_min;
    }
    (total, count)
}

fn fix_glyph(
    glyph: &mut BitmapGlyph,
    bbox: &mut FtBBox,
    x_advance: i32,
    y_advance: i32,
    pen: &FtVector,
) {
    if bbox.x_min >= bbox.x_max {
        bbox.x_min = ft_ceil(pen.x);
        bbox.x_max = ft_ceil(pen.x + x_advance);
        glyph.left = bbox.x_min;
    }
    if bbox.y_min >= bbox.y_max {
        bbox.y_max = ft_ceil(pen.y);
        bbox.y_min = ft_ceil(pen.y + y_advance);
        glyph.top = bbox.y_max;
    }
}

fn glyph_to_bitmap(glyph: &mut BitmapGlyph, origin: &FtVector) {
    let dx = ft_floor(origin.x);
    let dy = ft_floor(origin.y);
    glyph.format = GlyphFormat::Bitmap;
    glyph.left += dx;
    glyph.top += dy;
    if glyph.cbox.x_min <= glyph.cbox.x_max {
        glyph.cbox.x_min += dx;
        glyph.cbox.x_max += dx;
    }
    if glyph.cbox.y_min <= glyph.cbox.y_max {
        glyph.cbox.y_min += dy;
        glyph.cbox.y_max += dy;
    }
}

/// Allocates and initializes a `Paragraph` (`NewParagraph`).
pub fn new_paragraph(
    ctx: &LayoutContext,
    size: usize,
    code_points: Option<&[u32]>,
    styles: Option<&[TextStyle]>,
    ruby: Option<&[Option<usize>]>,
    runs_size: usize,
) -> VlcResult<Paragraph> {
    let mut p_code_points = vec![0u32; size];
    if let Some(cp) = code_points {
        if cp.len() < size {
            return Err(VlcError::InvalidArg("code_points shorter than size".into()));
        }
        p_code_points.copy_from_slice(&cp[..size]);
    }

    let mut p_styles = vec![TextStyle::default(); size];
    if let Some(st) = styles {
        if st.len() < size {
            return Err(VlcError::InvalidArg("styles shorter than size".into()));
        }
        p_styles.clone_from_slice(&st[..size]);
    }

    let mut p_ruby = Vec::new();
    if let Some(rb) = ruby {
        if rb.len() < size {
            return Err(VlcError::InvalidArg("ruby shorter than size".into()));
        }
        p_ruby = rb[..size].to_vec();
    }

    let reordered_indices: Vec<usize> = (0..size).collect();

    Ok(Paragraph {
        code_points: p_code_points,
        glyph_indices: vec![0u32; size],
        styles: p_styles,
        ruby: p_ruby,
        faces_idx: vec![None; size],
        run_ids: vec![0usize; size],
        glyph_bitmaps: vec![GlyphBitmaps::default(); size],
        runs: Vec::with_capacity(runs_size),
        scripts: vec![UnicodeScript::Common; size],
        types: vec![BidiType::Ltr; size],
        levels: vec![0u8; size],
        reordered_indices,
        paragraph_type: ctx.text_direction,
    })
}

/// Classifies a Unicode scalar into a `BidiType`.
pub fn classify_bidi_type(cp: u32) -> BidiType {
    match cp {
        0x000A | 0x000D | 0x001C..=0x001E | 0x0085 | 0x2029 => BidiType::Bs,
        0x0009 | 0x000B | 0x001F => BidiType::Ss,
        0x0020 | 0x00A0 | 0x1680 | 0x2000..=0x200A | 0x202F | 0x205F | 0x3000 => BidiType::Ws,
        0x002C | 0x002E | 0x002F | 0x003A | 0x060C => BidiType::Cs,
        0x0030..=0x0039 => BidiType::En,
        0x0660..=0x0669 => BidiType::An,
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => BidiType::Rtl,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            BidiType::Al
        }
        0x0300..=0x036F | 0x0591..=0x05BD | 0x064B..=0x065F | 0x0670 => BidiType::Nsm,
        0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x2069 | 0xFEFF | 0x061C => BidiType::Bn,
        0x0021..=0x002B | 0x002D | 0x003B..=0x0040 | 0x005B..=0x0060 | 0x007B..=0x007E => {
            BidiType::On
        }
        _ => BidiType::Ltr,
    }
}

/// Classifies a Unicode scalar into a `UnicodeScript`.
pub fn classify_unicode_script(cp: u32) -> UnicodeScript {
    match cp {
        0x0041..=0x005A | 0x0061..=0x007A | 0x00C0..=0x024F | 0x1E00..=0x1EFF => {
            UnicodeScript::Latin
        }
        0x0370..=0x03FF | 0x1F00..=0x1FFF => UnicodeScript::Greek,
        0x0400..=0x052F => UnicodeScript::Cyrillic,
        0x0590..=0x05FF | 0xFB1D..=0xFB4F => UnicodeScript::Hebrew,
        0x0600..=0x06FF | 0x0750..=0x077F | 0x08A0..=0x08FF | 0xFB50..=0xFDFF | 0xFE70..=0xFEFF => {
            UnicodeScript::Arabic
        }
        0x0900..=0x097F => UnicodeScript::Devanagari,
        0x0E00..=0x0E7F => UnicodeScript::Thai,
        0x1100..=0x11FF | 0x3130..=0x318F | 0xAC00..=0xD7AF => UnicodeScript::Hangul,
        0x3040..=0x309F => UnicodeScript::Hiragana,
        0x30A0..=0x30FF => UnicodeScript::Katakana,
        0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0xF900..=0xFAFF => UnicodeScript::Han,
        0x0300..=0x036F | 0x200C | 0x200D => UnicodeScript::Inherited,
        _ => UnicodeScript::Common,
    }
}

/// Analyzes bidirectional levels and resolves Unicode scripts (`AnalyzeParagraph`).
pub fn analyze_paragraph(paragraph: &mut Paragraph) -> VlcResult<()> {
    let size = paragraph.code_points.len();
    if size == 0 {
        return Err(VlcError::Generic("Empty paragraph".into()));
    }

    for (i, &cp) in paragraph.code_points.iter().enumerate() {
        paragraph.types[i] = classify_bidi_type(cp);
        paragraph.scripts[i] = classify_unicode_script(cp);
    }

    // Determine base paragraph embedding level if Auto.
    let base_level: u8 = match paragraph.paragraph_type {
        ParDirection::Ltr => 0,
        ParDirection::Rtl => 1,
        ParDirection::Auto => {
            let mut found_rtl = false;
            for &bt in &paragraph.types {
                match bt {
                    BidiType::Ltr => {
                        found_rtl = false;
                        break;
                    }
                    BidiType::Rtl | BidiType::Al => {
                        found_rtl = true;
                        break;
                    }
                    _ => {}
                }
            }
            if found_rtl { 1 } else { 0 }
        }
    };

    for i in 0..size {
        paragraph.levels[i] = match paragraph.types[i] {
            BidiType::Rtl | BidiType::Al => {
                if base_level % 2 == 0 {
                    base_level + 1
                } else {
                    base_level
                }
            }
            BidiType::En | BidiType::An => {
                if base_level % 2 == 1 {
                    base_level + 1
                } else {
                    base_level
                }
            }
            BidiType::Ltr => {
                if base_level % 2 == 1 {
                    base_level + 1
                } else {
                    base_level
                }
            }
            _ => base_level,
        };
    }

    // Resolve HB_SCRIPT_COMMON / HB_SCRIPT_INHERITED to the last encountered valid
    // script value, or the first one following them otherwise.
    let mut last_script: Option<UnicodeScript> = None;
    let mut last_set_index: isize = -1;

    for i in 0..size {
        let sc = paragraph.scripts[i];
        if sc == UnicodeScript::Common || sc == UnicodeScript::Inherited {
            if let Some(prev) = last_script {
                paragraph.scripts[i] = prev;
                last_set_index = i as isize;
            }
        } else {
            let start = (last_set_index + 1) as usize;
            for j in start..i {
                paragraph.scripts[j] = sc;
            }
            last_script = Some(sc);
            last_set_index = i as isize;
        }
    }

    Ok(())
}

/// Appends a character run to `paragraph` (`AddRun`).
pub fn add_run(
    paragraph: &mut Paragraph,
    start_offset: usize,
    end_offset: usize,
    face_id: Option<usize>,
    style: Option<&TextStyle>,
) -> VlcResult<()> {
    let size = paragraph.code_points.len();
    if start_offset >= end_offset || start_offset >= size || end_offset == 0 || end_offset > size {
        return Err(VlcError::InvalidArg(format!(
            "AddRun() invalid parameters. Paragraph size: {size}, Start: {start_offset}, End: {end_offset}"
        )));
    }

    let run_id = paragraph.runs.len();
    let resolved_style = style
        .cloned()
        .unwrap_or_else(|| paragraph.styles[start_offset].clone());
    let script = paragraph.scripts[start_offset];
    let direction = if (paragraph.levels[start_offset] & 1) != 0 {
        RunDirection::Rtl
    } else {
        RunDirection::Ltr
    };

    paragraph.runs.push(RunDesc {
        start_offset,
        end_offset,
        face_id,
        style: resolved_style,
        script,
        direction,
    });

    for id in &mut paragraph.run_ids[start_offset..end_offset] {
        *id = run_id;
    }

    Ok(())
}

/// Adds a run with font fallback, splitting further when glyphs resolve to
/// different fallback faces (`AddRunWithFallback`).
pub fn add_run_with_fallback(
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
    start_offset: usize,
    end_offset: usize,
) -> VlcResult<()> {
    let size = paragraph.code_points.len();
    if start_offset >= end_offset || start_offset >= size || end_offset == 0 || end_offset > size {
        return Err(VlcError::InvalidArg(format!(
            "AddRunWithFallback() invalid parameters. Paragraph size: {size}, Start: {start_offset}, End: {end_offset}"
        )));
    }

    let style = paragraph.styles[start_offset].clone();
    let mut faces_pool: [Option<usize>; MAX_FACES] = [None; MAX_FACES];

    for i in start_offset..end_offset {
        // For whitespace, punctuation, and neutral characters, reuse the previous
        // character's font face if it supports the codepoint (VLC #20466).
        if i > start_offset {
            if let Some(prev_face) = paragraph.faces_idx[i - 1] {
                if matches!(
                    paragraph.types[i],
                    BidiType::Ws | BidiType::Cs | BidiType::On
                ) && backend.lookup_cmap_index(prev_face, paragraph.code_points[i]) != 0
                {
                    paragraph.faces_idx[i] = Some(prev_face);
                    continue;
                }
            }
        }

        for slot in &mut faces_pool {
            if let Some(candidate) = *slot {
                if backend.lookup_cmap_index(candidate, paragraph.code_points[i]) != 0 {
                    paragraph.faces_idx[i] = Some(candidate);
                    break;
                }
            } else {
                let loaded = backend.select_and_load_face(&style, paragraph.code_points[i]);
                *slot = loaded;
                paragraph.faces_idx[i] = loaded;
                break;
            }
        }
    }

    let mut run_start = start_offset;
    for i in start_offset..=end_offset {
        if i == end_offset || paragraph.faces_idx[run_start] != paragraph.faces_idx[i] {
            if let Some(face) = paragraph.faces_idx[run_start] {
                add_run(paragraph, run_start, i, Some(face), None)?;
            }
            run_start = i;
        }
    }

    Ok(())
}

/// Compares whether two text styles require distinct font faces (`FaceStyleEquals`).
pub fn face_style_equals(
    backend: &dyn TextLayoutBackend,
    style1: &TextStyle,
    style2: &TextStyle,
) -> bool {
    let style_mask = STYLE_BOLD | STYLE_ITALIC | STYLE_HALFWIDTH | STYLE_DOUBLEWIDTH;
    let fontname1 = if (style1.style_flags & STYLE_MONOSPACED) != 0 {
        &style1.monofontname
    } else {
        &style1.fontname
    };
    let fontname2 = if (style2.style_flags & STYLE_MONOSPACED) != 0 {
        &style2.monofontname
    } else {
        &style2.fontname
    };
    let size1 = backend.convert_to_live_size(style1);
    let size2 = backend.convert_to_live_size(style2);

    (style1.style_flags & style_mask) == (style2.style_flags & style_mask)
        && size1 == size2
        && fontname1.eq_ignore_ascii_case(fontname2)
}

/// Segments a paragraph into homogeneous runs (`ItemizeParagraph`).
pub fn itemize_paragraph(
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
) -> VlcResult<()> {
    let size = paragraph.code_points.len();
    if size == 0 {
        return Err(VlcError::Generic(
            "ItemizeParagraph() invalid parameters: empty paragraph".into(),
        ));
    }

    let mut last_run_start = 0usize;
    let mut last_style = paragraph.styles[0].clone();
    let mut last_script = paragraph.scripts[0];
    let mut last_level = paragraph.levels[0];

    for i in 0..=size {
        let boundary = if i == size {
            true
        } else {
            last_script != paragraph.scripts[i]
                || last_level != paragraph.levels[i]
                || !face_style_equals(backend, &last_style, &paragraph.styles[i])
        };

        if boundary {
            add_run_with_fallback(backend, paragraph, last_run_start, i)?;
            if i < size {
                last_run_start = i;
                last_style = paragraph.styles[i].clone();
                last_script = paragraph.scripts[i];
                last_level = paragraph.levels[i];
            }
        }
    }

    Ok(())
}

/// Shapes an itemized paragraph using HarfBuzz-style shaping (`ShapeParagraphHarfBuzz`).
/// Returns `Ok(true)` if shaped via `backend.shape_run`, or `Ok(false)` if the backend
/// does not provide shaping and caller should use the FriBidi/cmap path.
pub fn shape_paragraph_harfbuzz(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
) -> VlcResult<bool> {
    if paragraph.code_points.is_empty() || paragraph.runs.is_empty() {
        return Err(VlcError::Generic(
            "ShapeParagraphHarfBuzz() invalid parameters".into(),
        ));
    }

    let mut shaped_runs: Vec<Vec<ShapedGlyph>> = Vec::with_capacity(paragraph.runs.len());
    let mut total_glyphs = 0usize;

    for run in &mut paragraph.runs {
        if run.face_id.is_none() {
            let cp = paragraph.code_points[run.start_offset];
            run.face_id = backend.select_and_load_face(&run.style, cp);
            if run.face_id.is_none() {
                run.face_id = ctx.default_face_id;
                run.style = ctx.default_style.clone();
            }
        }

        let face_id = run
            .face_id
            .ok_or_else(|| VlcError::NotFound("Missing font face for run".into()))?;
        let height_px = backend.convert_to_live_size(&run.style);
        let width_px = get_font_width_for_style(&run.style, height_px);
        let metrics = FtCacheMetrics {
            width_px,
            height_px,
        };
        backend
            .load_face_by_id(face_id, &metrics)
            .ok_or_else(|| VlcError::NotFound("Failed to load font face".into()))?;

        let slice = &paragraph.code_points[run.start_offset..run.end_offset];
        let Some(shaped) = backend.shape_run(face_id, &metrics, slice, run.script, run.direction)
        else {
            return Ok(false);
        };
        if shaped.is_empty() {
            return Err(VlcError::Generic(
                "ShapeParagraphHarfBuzz() invalid glyph count in shaped run".into(),
            ));
        }
        total_glyphs += shaped.len();
        shaped_runs.push(shaped);
    }

    let has_ruby = !paragraph.ruby.is_empty();
    let mut new_para = new_paragraph(
        ctx,
        total_glyphs,
        None,
        None,
        None,
        paragraph.runs.len().max(1),
    )?;
    if has_ruby {
        new_para.ruby = vec![None; total_glyphs];
    }
    new_para.paragraph_type = paragraph.paragraph_type;

    let mut index = 0usize;
    for (run, shaped) in paragraph.runs.iter().zip(shaped_runs.iter()) {
        let glyph_count = shaped.len();
        for j in 0..glyph_count {
            // HarfBuzz reverses RTL runs; reverse back to logical order before line breaking.
            let run_index = if run.direction == RunDirection::Ltr {
                j
            } else {
                glyph_count - 1 - j
            };
            let info = shaped[run_index];
            let source_index = (info.cluster + run.start_offset).min(paragraph.code_points.len() - 1);

            new_para.code_points[index] = 0;
            new_para.glyph_indices[index] = info.glyph_index;
            new_para.scripts[index] = paragraph.scripts[source_index];
            new_para.types[index] = paragraph.types[source_index];
            new_para.levels[index] = paragraph.levels[source_index];
            new_para.styles[index] = paragraph.styles[source_index].clone();
            if has_ruby {
                new_para.ruby[index] = paragraph.ruby[source_index];
            }
            new_para.glyph_bitmaps[index].x_offset = info.x_offset;
            new_para.glyph_bitmaps[index].y_offset = info.y_offset;
            new_para.glyph_bitmaps[index].x_advance = info.x_advance;
            new_para.glyph_bitmaps[index].y_advance = info.y_advance;

            index += 1;
        }
        add_run(
            &mut new_para,
            index - glyph_count,
            index,
            run.face_id,
            Some(&run.style),
        )?;
    }

    *paragraph = new_para;
    Ok(true)
}

/// Removes zero-width control/formatting characters (`RemoveZeroWidthCharacters`).
pub fn remove_zero_width_characters(paragraph: &mut Paragraph) {
    for i in 0..paragraph.code_points.len() {
        let ch = paragraph.code_points[i];
        if ch == 0xFEFF
            || ch == 0x061C
            || (0x202A..=0x202E).contains(&ch)
            || (0x2060..=0x2069).contains(&ch)
            || (0x200B..=0x200F).contains(&ch)
        {
            let bm = &mut paragraph.glyph_bitmaps[i];
            bm.outline = None;
            bm.glyph = None;
            bm.shadow = None;
            bm.x_advance = 0;
            bm.y_advance = 0;
        }
    }
}

/// Zeroes advance of non-spacing marks when HarfBuzz is unavailable (`ZeroNsmAdvance`).
pub fn zero_nsm_advance(paragraph: &mut Paragraph) {
    for i in 0..paragraph.code_points.len() {
        if paragraph.types[i] == BidiType::Nsm {
            paragraph.glyph_bitmaps[i].x_advance = 0;
            paragraph.glyph_bitmaps[i].y_advance = 0;
        }
    }
}

fn release_glyph_bitmaps(bitmaps: &mut GlyphBitmaps) {
    bitmaps.shadow = None;
    bitmaps.outline = None;
    bitmaps.glyph = None;
}

/// Loads glyph bitmaps/outlines for each run (`LoadGlyphs`), returning max X advance in pixels.
pub fn load_glyphs(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
    use_glyph_indices: bool,
    overwrite_advance: bool,
) -> VlcResult<u32> {
    if paragraph.code_points.is_empty() || paragraph.runs.is_empty() {
        return Err(VlcError::Generic("LoadGlyphs() invalid parameters".into()));
    }

    let mut max_advance_x = 0u32;

    for run in &mut paragraph.runs {
        let mut style = run.style.clone();
        let mut metrics = FtCacheMetrics::default();

        if let Some(face_id) = run.face_id {
            metrics.height_px = backend.convert_to_live_size(&style);
            metrics.width_px = get_font_width_for_style(&style, metrics.height_px);
            if backend.load_face_by_id(face_id, &metrics).is_none() {
                run.face_id = None;
            }
        }

        if run.face_id.is_none() {
            metrics.height_px = backend.convert_to_live_size(&ctx.default_style);
            metrics.width_px = get_font_width_for_style(&ctx.default_style, metrics.height_px);
            if let Some(def_id) = ctx.default_face_id {
                if backend.load_face_by_id(def_id, &metrics).is_some() {
                    run.face_id = Some(def_id);
                    run.style = ctx.default_style.clone();
                    style = run.style.clone();
                } else {
                    continue;
                }
            } else {
                continue;
            }
        }

        let face_id = run.face_id.unwrap_or(0);
        let mut stroker_radius = 0i32;
        if ctx.has_stroker && (style.style_flags & STYLE_OUTLINE) != 0 {
            let f_outline_thickness = (ctx.outline_thickness as f64 / 100.0).clamp(0.0, 0.5);
            stroker_radius = (((metrics.height_px << 6) as f64) * f_outline_thickness) as i32;
        }

        for j in run.start_offset..run.end_offset {
            let mut glyph_index = if use_glyph_indices {
                paragraph.glyph_indices[j]
            } else {
                backend.lookup_cmap_index(face_id, paragraph.code_points[j])
            };

            let bitmaps = &mut paragraph.glyph_bitmaps[j];
            if glyph_index == 0 {
                let codepoint = paragraph.code_points[j];
                if codepoint == 0x0009
                    || codepoint == 0x00A0
                    || codepoint == 0x1680
                    || codepoint == 0x3000
                    || codepoint == 0x202F
                    || codepoint == 0x205F
                    || (0x2000..=0x200A).contains(&codepoint)
                    || matches!(
                        paragraph.types[j],
                        BidiType::Ws | BidiType::Cs | BidiType::Ss
                    )
                {
                    glyph_index = 3;
                } else if codepoint == 0x0D || paragraph.types[j] == BidiType::Bs {
                    release_glyph_bitmaps(bitmaps);
                    bitmaps.x_advance = 0;
                    bitmaps.y_advance = 0;
                    continue;
                }
            }

            let Some(mut glyph) = backend.get_glyph(face_id, glyph_index, &metrics) else {
                release_glyph_bitmaps(bitmaps);
                bitmaps.x_advance = 0;
                bitmaps.y_advance = 0;
                continue;
            };

            let mut style_flags = glyph.style_flags;
            let embolden =
                (style.style_flags & STYLE_BOLD) != 0 && (style_flags & FT_STYLE_FLAG_BOLD) == 0;
            let oblique = (style.style_flags & STYLE_ITALIC) != 0
                && (style_flags & FT_STYLE_FLAG_ITALIC) == 0;

            if (embolden || oblique) && glyph.format == GlyphFormat::Outline {
                if oblique {
                    glyph.transformed_matrix = Some(FtMatrix {
                        xx: 0x10000,
                        xy: (0.12 * 0x10000 as f64) as i32,
                        yx: 0,
                        yy: 0x10000,
                    });
                    style_flags |= FT_STYLE_FLAG_ITALIC;
                }
                if embolden {
                    glyph.emboldened = true;
                    style_flags |= FT_STYLE_FLAG_BOLD;
                }
                glyph.style_flags = style_flags;
            }

            if ctx.has_stroker && (style.style_flags & STYLE_OUTLINE) != 0 {
                bitmaps.outline = backend.get_outlined_glyph(
                    face_id,
                    glyph_index,
                    &metrics,
                    stroker_radius,
                    &glyph,
                );
            }

            if style.shadow_alpha != STYLE_ALPHA_TRANSPARENT {
                bitmaps.shadow = bitmaps.outline.clone().or_else(|| Some(glyph.clone()));
            }

            if overwrite_advance {
                bitmaps.x_advance = glyph.advance_x_16_16 >> 10;
                bitmaps.y_advance = glyph.advance_y_16_16 >> 10;
            }

            bitmaps.glyph = Some(glyph);

            let x_adv_px = ft_floor(bitmaps.x_advance.abs()).max(0) as u32;
            if x_adv_px > max_advance_x {
                max_advance_x = x_adv_px;
            }
        }
    }

    Ok(max_advance_x)
}

/// Reorders a slice of indices `[first_char..=last_char]` visually according to UAX #9
/// level runs (L2 rule, matching `fribidi_reorder_line`).
fn reorder_line_levels(
    levels: &[u8],
    reordered: &mut [usize],
    first_char: usize,
    last_char: usize,
) -> bool {
    let slice_len = 1 + last_char - first_char;
    for i in 0..slice_len {
        reordered[first_char + i] = first_char + i;
    }

    let max_level = levels[first_char..=last_char].iter().copied().max().unwrap_or(0);
    if max_level == 0 {
        return false;
    }

    let min_odd = levels[first_char..=last_char]
        .iter()
        .copied()
        .filter(|&l| l % 2 == 1)
        .min()
        .unwrap_or(1);

    let mut level = max_level;
    while level >= min_odd {
        let mut i = first_char;
        while i <= last_char {
            if levels[i] >= level {
                let start = i;
                while i <= last_char && levels[i] >= level {
                    i += 1;
                }
                let end = i;
                reordered[start..end].reverse();
            } else {
                i += 1;
            }
        }
        if level == 0 {
            break;
        }
        level -= 1;
    }

    true
}

/// Lays out a single line `[first_char..=last_char]` (`LayoutLine`).
pub fn layout_line(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
    first_char: usize,
    last_char: usize,
    grid: bool,
    ruby_blocks: &[RubyBlock],
) -> VlcResult<LineDesc> {
    let size = paragraph.code_points.len();
    if size == 0 || paragraph.runs.is_empty() || first_char > last_char || last_char >= size {
        return Err(VlcError::InvalidArg("LayoutLine() invalid parameters".into()));
    }

    let b_reordered = reorder_line_levels(
        &paragraph.levels,
        &mut paragraph.reordered_indices,
        first_char,
        last_char,
    );

    let mut line = LineDesc::new(1 + last_char - first_char);
    let mut last_run: Option<usize> = None;
    let mut face_metrics: Option<FaceMetrics> = None;
    let mut metrics = FtCacheMetrics::default();
    let mut pen = FtVector { x: 0, y: 0 };
    let mut font_max_advance_y = 0i32;
    let mut ul_offset = 0i32;
    let mut ul_thickness = 0i32;

    for i in first_char..=last_char {
        let paragraph_index = if b_reordered {
            paragraph.reordered_indices[i]
        } else {
            i
        };

        let ch_style = paragraph.styles[paragraph_index].clone();
        let ch_ruby = if !paragraph.ruby.is_empty() {
            paragraph.ruby[i]
        } else {
            None
        };

        if paragraph.glyph_bitmaps[paragraph_index].glyph.is_none() {
            continue;
        }

        let run_id = paragraph.run_ids[paragraph_index];
        if last_run != Some(run_id) {
            last_run = Some(run_id);
            let run = &paragraph.runs[run_id];
            metrics.height_px = backend.convert_to_live_size(&run.style);
            metrics.width_px = get_font_width_for_style(&run.style, metrics.height_px);
            face_metrics = run
                .face_id
                .and_then(|fid| backend.load_face_by_id(fid, &metrics));
        }

        let bitmaps = &mut paragraph.glyph_bitmaps[paragraph_index];
        let pen_new = FtVector {
            x: pen.x + bitmaps.x_offset,
            y: pen.y + bitmaps.y_offset,
        };
        let pen_shadow = FtVector {
            x: pen_new.x + (ctx.shadow_vector_x * ((metrics.width_px << 6) as f32)) as i32,
            y: pen_new.y + (ctx.shadow_vector_y * ((metrics.height_px << 6) as f32)) as i32,
        };

        if let Some(ref mut shadow) = bitmaps.shadow {
            glyph_to_bitmap(shadow, &pen_shadow);
        }

        if let Some(ref mut main_glyph) = bitmaps.glyph {
            glyph_to_bitmap(main_glyph, &pen_new);
            bitmaps.glyph_bbox = main_glyph.cbox;
            fix_glyph(
                main_glyph,
                &mut bitmaps.glyph_bbox,
                bitmaps.x_advance,
                bitmaps.y_advance,
                &pen_new,
            );
        }

        if let Some(ref mut outline) = bitmaps.outline {
            glyph_to_bitmap(outline, &pen_new);
            bitmaps.outline_bbox = outline.cbox;
            fix_glyph(
                outline,
                &mut bitmaps.outline_bbox,
                bitmaps.x_advance,
                bitmaps.y_advance,
                &pen_new,
            );
        }

        if let Some(ref mut shadow) = bitmaps.shadow {
            bitmaps.shadow_bbox = shadow.cbox;
            fix_glyph(
                shadow,
                &mut bitmaps.shadow_bbox,
                bitmaps.x_advance,
                bitmaps.y_advance,
                &pen_shadow,
            );
        }

        let mut line_offset = 0i32;
        let mut line_thickness = 0i32;

        if (ch_style.style_flags & (STYLE_UNDERLINE | STYLE_STRIKEOUT)) != 0 {
            if let Some(fm) = face_metrics {
                line_offset = ft_floor(ft_mul_fix(fm.underline_position, fm.y_scale)).abs();
                line_thickness = ft_ceil(ft_mul_fix(fm.underline_thickness, fm.y_scale)).abs();

                if (ch_style.style_flags & STYLE_STRIKEOUT) != 0 {
                    line_offset -= ft_floor(ft_mul_fix(fm.descender * 2, fm.y_scale)).abs();
                    bitmaps.glyph_bbox.y_max = bitmaps.glyph_bbox.y_max.max(-line_offset);
                    bitmaps.glyph_bbox.y_min =
                        bitmaps.glyph_bbox.y_min.min(line_offset - line_thickness);
                } else if line_thickness > 0 {
                    bitmaps.glyph_bbox.y_min =
                        bitmaps.glyph_bbox.y_min.min(-line_offset - line_thickness);
                    ul_offset = ul_offset.max(line_offset);
                    ul_thickness = ul_thickness.max(line_thickness);
                    line_thickness = -1;
                }
            }
        }

        let mut ch_bbox = bitmaps.glyph_bbox;
        if bitmaps.outline.is_some() {
            ch_bbox.enlarge(&bitmaps.outline_bbox);
        }
        if bitmaps.shadow.is_some() {
            ch_bbox.enlarge(&bitmaps.shadow_bbox);
        }

        line.bbox.enlarge(&ch_bbox);

        pen.x += bitmaps.x_advance;
        pen.y += bitmaps.y_advance;

        if grid && font_max_advance_y == 0 {
            if let Some(fm) = face_metrics {
                font_max_advance_y = ft_floor(ft_mul_fix(fm.max_advance_height, fm.y_scale)).abs();
            }
        }

        let has_rows = bitmaps
            .glyph
            .as_ref()
            .is_some_and(|g| g.rows > 0);
        if has_rows {
            if line.first_visible_char_index < 0 {
                line.first_visible_char_index = line.characters.len() as isize;
            }
            line.last_visible_char_index = line.characters.len() as isize;
        }

        line.characters.push(LineCharacter {
            glyph: bitmaps.glyph.clone(),
            outline: bitmaps.outline.clone(),
            shadow: bitmaps.shadow.clone(),
            bbox: ch_bbox,
            style: ch_style,
            ruby_id: ch_ruby,
            line_offset,
            line_thickness,
        });
    }

    // Second pass for ruby layout (mutating ruby_blocks layout copies if present).
    // Note: in `LayoutTextBlock`, ruby lines are laid out and aligned relative to base chars.
    if !paragraph.ruby.is_empty() && !ruby_blocks.is_empty() {
        let ruby_baseline = line.bbox.y_max;
        let mut prev_ruby: Option<usize> = None;
        let char_count = line.characters.len();
        let mut i = 0usize;
        while i < char_count {
            let cur_ruby = line.characters[i].ruby_id;
            let has_glyph = line.characters[i].glyph.is_some();
            if cur_ruby == prev_ruby || !has_glyph {
                i += 1;
                continue;
            }
            prev_ruby = cur_ruby;
            let Some(rid) = cur_ruby else {
                i += 1;
                continue;
            };
            let Some(ruby_line_orig) = ruby_blocks.get(rid).and_then(|r| r.laid.as_ref()) else {
                i += 1;
                continue;
            };
            let mut ruby_line = ruby_line_orig.clone();
            let ruby_advance = ruby_line.bbox.x_max - ruby_line.bbox.x_min;
            let ruby_height = ruby_line.bbox.y_max - ruby_line.bbox.y_min;
            let base_x_min = line.characters[i].bbox.x_min;
            move_line_to(&mut ruby_line, base_x_min, ruby_baseline + ruby_height);
            line.bbox.enlarge(&ruby_line.bbox);

            let (base_advance, count) = ruby_base_advance(&line, i);
            if base_advance < ruby_advance {
                indent_chars_from(&mut line, i, count, (ruby_advance - base_advance) / 2, 0);
                indent_chars_from(
                    &mut line,
                    i + count,
                    char_count.saturating_sub(i + count),
                    ruby_advance - base_advance + 1,
                    0,
                );
            } else if base_advance > ruby_advance + 1 {
                shift_line(&mut ruby_line, (base_advance - ruby_advance) / 2, 0);
                line.bbox.enlarge(&ruby_line.bbox);
            }
            i += 1;
        }
    }

    line.width = (line.bbox.x_max - line.bbox.x_min).max(0);
    line.height = if grid {
        font_max_advance_y
    } else {
        (line.bbox.y_max - line.bbox.y_min).max(0)
    };

    if ul_thickness > 0 {
        for ch in &mut line.characters {
            if ch.line_thickness < 0 {
                ch.line_offset = ul_offset;
                ch.line_thickness = ul_thickness;
            }
        }
    }

    Ok(line)
}

/// Checks whether character `i` in `paragraph` is whitespace (`IsWhitespaceAt`).
#[inline]
pub fn is_whitespace_at(paragraph: &Paragraph, i: usize) -> bool {
    paragraph.code_points[i] == b' ' as u32 || paragraph.types[i] == BidiType::Ws
}

/// Wraps and lays out a single paragraph into one or more lines (`LayoutParagraph`).
pub fn layout_paragraph(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    paragraph: &mut Paragraph,
    mut max_width: u32,
    mut max_advance_x: u32,
    grid: bool,
    balance: bool,
    ruby_blocks: &[RubyBlock],
) -> VlcResult<Vec<LineDesc>> {
    let size = paragraph.code_points.len();
    if size == 0 || paragraph.runs.is_empty() {
        return Err(VlcError::Generic(
            "LayoutParagraph() invalid parameters".into(),
        ));
    }

    if max_width <= max_advance_x {
        return Err(VlcError::InvalidArg(
            "LayoutParagraph(): Invalid max width".into(),
        ));
    }

    max_width <<= 6;
    max_advance_x <<= 6;

    let max_width_pos = max_width as i32;
    let max_advance_pos = max_advance_x as i32;

    let mut line_start = 0usize;
    let mut width = 0i32;
    let mut preferred_width = max_width_pos;
    let mut total_width = 0i32;
    let mut last_space_width = 0i32;
    let mut last_space: isize = -1;
    let mut lines = Vec::new();

    for i in 0..size {
        if !is_whitespace_at(paragraph, i) || (i as isize) != last_space + 1 {
            total_width += paragraph.glyph_bitmaps[i].x_advance;
        } else {
            last_space = i as isize;
        }
    }
    last_space = -1;

    if total_width == 0 {
        for bm in &mut paragraph.glyph_bitmaps {
            release_glyph_bitmaps(bm);
        }
        return Ok(lines);
    }

    if balance {
        let denom = (max_width_pos - max_advance_pos).max(1);
        let line_count = total_width / denom + 1;
        preferred_width = total_width / line_count;
    }

    let mut i = 0usize;
    while i <= size {
        if i == size {
            if line_start < i {
                let line = layout_line(
                    ctx,
                    backend,
                    paragraph,
                    line_start,
                    i - 1,
                    grid,
                    ruby_blocks,
                )?;
                lines.push(line);
            }
            break;
        }

        if !paragraph.ruby.is_empty() {
            if let Some(rid) = paragraph.ruby[i] {
                if let Some(ruby_laid) = ruby_blocks.get(rid).and_then(|r| r.laid.as_ref()) {
                    let mut advance = 0i32;
                    let advance_ruby = ruby_laid.width;
                    while i + 1 < size && paragraph.ruby[i + 1] == Some(rid) {
                        advance += paragraph.glyph_bitmaps[i].x_advance;
                        i += 1;
                    }
                    width += if advance < advance_ruby {
                        advance_ruby
                    } else {
                        advance
                    };
                    i += 1;
                    continue;
                }
            }
        }

        if is_whitespace_at(paragraph, i) {
            if line_start == i {
                release_glyph_bitmaps(&mut paragraph.glyph_bitmaps[i]);
                line_start = i + 1;
                i += 1;
                continue;
            }

            if last_space == (i as isize) - 1 {
                last_space = i as isize;
                i += 1;
                continue;
            }

            last_space = i as isize;
            last_space_width = width;
        }

        let wrap_info = paragraph.runs[paragraph.run_ids[i]].style.wrap_info;
        let advance_x = paragraph.glyph_bitmaps[i].x_advance;

        if (last_space_width + advance_x > preferred_width && wrap_info == WrapInfo::Default)
            || width + advance_x > max_width_pos
        {
            if line_start == i {
                for bm in &mut paragraph.glyph_bitmaps[i..] {
                    release_glyph_bitmaps(bm);
                }
                return Ok(lines);
            }

            let newline_start =
                if last_space > line_start as isize && wrap_info == WrapInfo::Default {
                    last_space as usize
                } else {
                    i
                };

            let line = layout_line(
                ctx,
                backend,
                paragraph,
                line_start,
                newline_start - 1,
                grid,
                ruby_blocks,
            )?;
            lines.push(line);

            if wrap_info == WrapInfo::None {
                for bm in &mut paragraph.glyph_bitmaps[i..] {
                    release_glyph_bitmaps(bm);
                }
                break;
            }

            if last_space >= 0 && newline_start == last_space as usize {
                width -= last_space_width;
                if newline_start + 1 < size {
                    line_start = newline_start + 1;
                    release_glyph_bitmaps(&mut paragraph.glyph_bitmaps[newline_start]);
                } else {
                    line_start = newline_start;
                }
            } else {
                width = 0;
                line_start = newline_start;
            }
            last_space_width = 0;
        }

        width += advance_x;
        i += 1;
    }

    Ok(lines)
}

/// Builds, analyzes, itemizes, shapes, and loads glyphs for a paragraph (`BuildParagraph`).
pub fn build_paragraph(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    uchars: &[u32],
    styles: &[TextStyle],
    ruby: Option<&[Option<usize>]>,
    runs_size: usize,
) -> VlcResult<(Paragraph, u32)> {
    let size = uchars.len();
    let mut paragraph = new_paragraph(ctx, size, Some(uchars), Some(styles), ruby, runs_size)?;

    analyze_paragraph(&mut paragraph)?;
    itemize_paragraph(backend, &mut paragraph)?;

    let shaped_with_hb = shape_paragraph_harfbuzz(ctx, backend, &mut paragraph)?;
    let max_advance_x = if shaped_with_hb {
        load_glyphs(ctx, backend, &mut paragraph, true, false)?
    } else {
        let max_adv = load_glyphs(ctx, backend, &mut paragraph, false, true)?;
        remove_zero_width_characters(&mut paragraph);
        zero_nsm_advance(&mut paragraph);
        max_adv
    };

    Ok((paragraph, max_advance_x))
}

/// Lays out a ruby annotation string into a single `LineDesc` (`LayoutRubyText`).
pub fn layout_ruby_text(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    uchars: &[u32],
    style: &TextStyle,
) -> VlcResult<LineDesc> {
    let styles = vec![style.clone(); uchars.len()];
    let (mut paragraph, _max_advance_x) =
        build_paragraph(ctx, backend, uchars, &styles, None, 1)?;
    let last_idx = paragraph.code_points.len().saturating_sub(1);
    layout_line(ctx, backend, &mut paragraph, 0, last_idx, false, &[])
}

/// Top-level text block layout (`LayoutTextBlock`).
///
/// Splits the input on `'\n'`, lays out ruby blocks, wraps paragraphs, enforces
/// `max_height`, computes line baselines, and returns `(lines, bbox, max_face_height)`.
pub fn layout_text_block(
    ctx: &LayoutContext,
    backend: &dyn TextLayoutBackend,
    textblock: &LayoutTextBlockInput,
    ruby_blocks: &mut [RubyBlock],
) -> VlcResult<(Vec<LineDesc>, FtBBox, i32)> {
    let count = textblock.uchars.len();
    if textblock.styles.len() != count {
        return Err(VlcError::InvalidArg(
            "styles length must match uchars length".into(),
        ));
    }
    if !textblock.ruby_indices.is_empty() && textblock.ruby_indices.len() != count {
        return Err(VlcError::InvalidArg(
            "ruby_indices length must match uchars length".into(),
        ));
    }

    // Prepare ruby content
    if !textblock.ruby_indices.is_empty() {
        let mut prev: Option<usize> = None;
        for &opt_rid in &textblock.ruby_indices {
            if opt_rid == prev {
                continue;
            }
            prev = opt_rid;
            if let Some(rid) = opt_rid {
                if let Some(rb) = ruby_blocks.get_mut(rid) {
                    if !rb.uchars.is_empty() {
                        if let Ok(laid) = layout_ruby_text(ctx, backend, &rb.uchars, &rb.style) {
                            rb.laid = Some(laid);
                        }
                    }
                }
            }
        }
    }

    let mut lines: Vec<LineDesc> = Vec::new();
    let mut paragraph_start = 0usize;
    let mut total_height = 0u32;
    let mut max_face_height = 0i32;

    let mut i = 0usize;
    while i <= count {
        if i == count || textblock.uchars[i] == b'\n' as u32 {
            if paragraph_start == i {
                paragraph_start = i + 1;
                i += 1;
                continue;
            }

            let ruby_slice = if textblock.ruby_indices.is_empty() {
                None
            } else {
                Some(&textblock.ruby_indices[paragraph_start..i])
            };

            let (mut paragraph, max_advance_x) = build_paragraph(
                ctx,
                backend,
                &textblock.uchars[paragraph_start..i],
                &textblock.styles[paragraph_start..i],
                ruby_slice,
                20,
            )?;

            let para_lines = layout_paragraph(
                ctx,
                backend,
                &mut paragraph,
                textblock.max_width,
                max_advance_x,
                textblock.grid,
                textblock.balanced,
                ruby_blocks,
            )?;

            let mut cut = false;
            for line in para_lines {
                if textblock.max_height > 0 && total_height > textblock.max_height {
                    cut = true;
                    break;
                }
                if line.height > max_face_height {
                    max_face_height = line.height;
                }
                total_height = total_height.saturating_add(line.height.max(0) as u32);
                lines.push(line);
            }

            if cut {
                break;
            }

            paragraph_start = i + 1;
        }
        i += 1;
    }

    let mut base_line = 0i32;
    let mut bbox = FtBBox::init();
    for line in &mut lines {
        line.origin.y = base_line;
        line.bbox.y_min -= base_line;
        line.bbox.y_max -= base_line;
        bbox.enlarge(&line.bbox);
        base_line += max_face_height;
    }

    Ok((lines, bbox, max_face_height))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_uchars(s: &str) -> Vec<u32> {
        s.chars().map(|c| c as u32).collect()
    }

    #[test]
    fn test_bbox_and_fixed_point_helpers() {
        assert_eq!(ft_floor(0), 0);
        assert_eq!(ft_floor(63), 0);
        assert_eq!(ft_floor(64), 1);
        assert_eq!(ft_ceil(0), 0);
        assert_eq!(ft_ceil(1), 1);
        assert_eq!(ft_ceil(64), 1);
        assert_eq!(ft_ceil(65), 2);
        assert_eq!(ft_mul_fix(100, 1 << 16), 100);

        let mut b = FtBBox::init();
        b.enlarge(&FtBBox {
            x_min: 5,
            y_min: -4,
            x_max: 20,
            y_max: 16,
        });
        assert_eq!(b.width(), 15);
        assert_eq!(b.height(), 20);

        let mut line = new_line(2);
        line.bbox = b;
        line.characters.push(LineCharacter {
            bbox: b,
            ..LineCharacter::default()
        });
        move_line_to(&mut line, 10, 30);
        assert_eq!(line.bbox.x_min, 10);
        assert_eq!(line.bbox.y_max, 30);
        assert_eq!(line.origin.x, 5);
        assert_eq!(line.origin.y, 14);
    }

    #[test]
    fn test_analyze_paragraph_scripts_and_bidi_reorder() {
        let ctx = LayoutContext::default();
        let uchars = to_uchars("Hi \u{05E9}\u{05DC}\u{05D5}\u{05DD}!");
        let styles = vec![TextStyle::default(); uchars.len()];
        let mut p = new_paragraph(&ctx, uchars.len(), Some(&uchars), Some(&styles), None, 4)
            .expect("new_paragraph");
        analyze_paragraph(&mut p).expect("analyze_paragraph");

        // Leading Latin + space should resolve space to Latin, trailing '!' resolves to Hebrew.
        assert_eq!(p.scripts[0], UnicodeScript::Latin);
        assert_eq!(p.scripts[2], UnicodeScript::Latin);
        assert_eq!(p.scripts[3], UnicodeScript::Hebrew);
        assert_eq!(p.scripts[7], UnicodeScript::Hebrew);

        // Visual reordering flips the RTL Hebrew sequence while preserving LTR prefix.
        let reordered = reorder_line_levels(&p.levels, &mut p.reordered_indices, 0, uchars.len() - 1);
        assert!(reordered);
        assert_eq!(p.reordered_indices[0], 0);
        assert_eq!(p.reordered_indices[3], 6);
        assert_eq!(p.reordered_indices[6], 3);
    }

    #[test]
    fn test_layout_paragraph_wrapping_and_wrap_none() {
        let ctx = LayoutContext::default();
        let backend = SimpleTextLayoutBackend::default();
        let uchars = to_uchars("hello world again");
        let styles = vec![TextStyle::default(); uchars.len()];

        let (mut para, max_adv) =
            build_paragraph(&ctx, &backend, &uchars, &styles, None, 4).expect("build_paragraph");
        let lines = layout_paragraph(&ctx, &backend, &mut para, 80, max_adv, false, false, &[])
            .expect("layout_paragraph");
        assert!(lines.len() >= 2);
        for l in &lines {
            assert!(l.width <= 80);
            assert!(l.first_visible_char_index >= 0);
        }

        // WrapInfo::None truncates after the first overflowed line.
        let mut nowrap_style = TextStyle::default();
        nowrap_style.wrap_info = WrapInfo::None;
        let nowrap_styles = vec![nowrap_style; uchars.len()];
        let (mut para_nw, max_adv_nw) =
            build_paragraph(&ctx, &backend, &uchars, &nowrap_styles, None, 4)
                .expect("build_paragraph nowrap");
        let lines_nw =
            layout_paragraph(&ctx, &backend, &mut para_nw, 80, max_adv_nw, false, false, &[])
                .expect("layout_paragraph nowrap");
        assert_eq!(lines_nw.len(), 1);
    }

    #[test]
    fn test_layout_text_block_multiline_and_ruby() {
        let ctx = LayoutContext::default();
        let backend = SimpleTextLayoutBackend::default();

        let mut ul_style = TextStyle::default();
        ul_style.style_flags = STYLE_UNDERLINE | STYLE_OUTLINE;

        let uchars = to_uchars("AB\nCD");
        let styles = vec![ul_style; uchars.len()];
        let ruby_indices = vec![Some(0), Some(0), None, None, None];
        let mut ruby_blocks = vec![RubyBlock {
            uchars: to_uchars("rubytext"),
            style: TextStyle::default(),
            laid: None,
        }];

        let input = LayoutTextBlockInput {
            uchars,
            styles,
            ruby_indices,
            balanced: false,
            grid: false,
            max_width: 400,
            max_height: 0,
        };

        let (lines, bbox, max_h) =
            layout_text_block(&ctx, &backend, &input, &mut ruby_blocks).expect("layout_text_block");

        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].origin.y, 0);
        assert_eq!(lines[1].origin.y, max_h);
        assert!(max_h > 0);
        assert!(bbox.width() > 0);
        assert!(bbox.height() >= max_h);
        assert!(ruby_blocks[0].laid.is_some());
        // Underline thickness should have been normalized to positive value.
        assert!(lines[0].characters[0].line_thickness > 0);
        assert!(lines[0].characters[0].outline.is_some());
    }
}
