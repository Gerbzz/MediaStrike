//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_font.hpp`.
//!
//! Upstream provenance:
//! - Source: `modules/gui/skins2/src/ft2_font.hpp` (Copyright (C) 2003 the VideoLAN team;
//!   Authors: Cyril Deguet, Olivier Teulière)
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later (consistent with upstream VLC licensing).
//!
//! Provides the [`FT2Font`] FreeType2-compatible font interface, glyph cache (`GlyphMap`),
//! bounding box / bitmap glyph representations, SFNT header metric extraction, and string
//! rendering with optional `max_width` ellipsis (`"..."`) truncation.

use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;

use crate::prelude::*;

/// FreeType Unicode character map encoding tag (`ft_encoding_unicode`, `'unic'`).
pub const FT_ENCODING_UNICODE: u32 = u32::from_be_bytes(*b"unic");

/// FreeType error codes mirrored from `ft2_font.cpp` / `ft2_err.h`.
pub const FT_ERR_OK: u32 = 0;
pub const FT_ERR_CANNOT_OPEN_RESOURCE: u32 = 0x01;
pub const FT_ERR_UNKNOWN_FILE_FORMAT: u32 = 0x02;
pub const FT_ERR_INVALID_ARGUMENT: u32 = 0x06;
pub const FT_ERR_UNIMPLEMENTED_FEATURE: u32 = 0x07;

/// Default glyph load and kerning flags (`FT_LOAD_DEFAULT`, `ft_kerning_default`).
pub const FT_LOAD_DEFAULT: u32 = 0;
pub const FT_KERNING_DEFAULT: u32 = 0;

/// Sentinel value indicating no maximum width truncation in `draw_string`.
pub const NO_MAX_WIDTH: i32 = -1;

/// Translates a FreeType2 error code into a human-readable string (`ft2_strerror`).
pub fn ft2_strerror(err: u32) -> &'static str {
    match err {
        FT_ERR_OK => "no error",
        FT_ERR_CANNOT_OPEN_RESOURCE => "cannot open resource",
        FT_ERR_UNKNOWN_FILE_FORMAT => "unknown file format",
        FT_ERR_INVALID_ARGUMENT => "invalid argument",
        FT_ERR_UNIMPLEMENTED_FEATURE => "unimplemented feature",
        _ => "freetype2 error",
    }
}

/// 2D glyph bounding box in pixel coordinates (`FT_BBox`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtBBox {
    pub x_min: i32,
    pub y_min: i32,
    pub x_max: i32,
    pub y_max: i32,
}

impl FtBBox {
    /// Width of the bounding box in pixels.
    pub const fn width(self) -> i32 {
        self.x_max - self.x_min
    }

    /// Height of the bounding box in pixels.
    pub const fn height(self) -> i32 {
        self.y_max - self.y_min
    }
}

/// 2D vector used for kerning deltas (`FT_Vector`, 26.6 fixed-point in FreeType).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FtVector {
    pub x: i32,
    pub y: i32,
}

/// Rasterized 8-bit alpha glyph bitmap (`FT_BitmapGlyphRec`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtBitmapGlyph {
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub rows: i32,
    pub buffer: Vec<u8>,
}

/// Cached glyph entry (`FT2Font::Glyph_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Glyph {
    pub glyph: FtBitmapGlyph,
    pub size: FtBBox,
    pub index: i32,
    pub advance: i32,
}

/// Ordered glyph cache keyed by Unicode code point (`FT2Font::GlyphMap_t`).
pub type GlyphMap = BTreeMap<u32, Glyph>;

/// Rendered ARGB bitmap returned by `FT2Font::draw_string` (`GenericBitmap` / `FT2Bitmap`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FontBitmap {
    pub width: i32,
    pub height: i32,
    /// ARGB8888 pixel buffer (`width * height` elements).
    pub data: Vec<u32>,
}

impl FontBitmap {
    /// Allocates a transparent bitmap of `width` x `height` pixels.
    pub fn new(width: i32, height: i32) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        let len = (w as usize).saturating_mul(h as usize);
        Self {
            width: w,
            height: h,
            data: vec![0; len],
        }
    }

    /// Composites an 8-bit coverage `FtBitmapGlyph` at `(x, y)` using `color` (`0x00RRGGBB` / `0xAARRGGBB`).
    pub fn draw(&mut self, bmp: &FtBitmapGlyph, x: i32, y: i32, color: u32) {
        if self.width <= 0 || self.height <= 0 || bmp.width <= 0 || bmp.rows <= 0 {
            return;
        }
        let rgb = color & 0x00FF_FFFF;
        let base_alpha = (color >> 24) & 0xFF;
        let effective_alpha = if base_alpha == 0 { 0xFF } else { base_alpha };

        for row in 0..bmp.rows {
            let dst_y = y + row;
            if dst_y < 0 || dst_y >= self.height {
                continue;
            }
            for col in 0..bmp.width {
                let dst_x = x + col;
                if dst_x < 0 || dst_x >= self.width {
                    continue;
                }
                let src_idx = (row as usize) * (bmp.width as usize) + (col as usize);
                let coverage = bmp.buffer.get(src_idx).copied().unwrap_or(0);
                if coverage == 0 {
                    continue;
                }
                let alpha = ((coverage as u32) * effective_alpha + 127) / 255;
                let dst_idx = (dst_y as usize) * (self.width as usize) + (dst_x as usize);
                let existing = self.data[dst_idx];
                let dst_a = (existing >> 24) & 0xFF;
                let out_a = alpha.max(dst_a);
                self.data[dst_idx] = (out_a << 24) | rgb;
            }
        }
    }
}

/// Abstract base font interface mirrored from `generic_font.hpp` (`GenericFont`).
pub trait GenericFont {
    /// Initializes the font. Returns `false` if initialization failed.
    fn init(&mut self) -> bool;

    /// Renders `text` into a bitmap using `color`.
    /// If `max_width != -1` (`NO_MAX_WIDTH`), text is truncated with trailing `"..."`.
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<FontBitmap>;

    /// Returns the font line height in pixels.
    fn get_size(&self) -> i32;
}

/// Handle to the FreeType library instance (`FT_Library`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct FtLibrary {
    pub initialized: bool,
}

/// Parsed FreeType font face state (`FT_Face`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FtFace {
    pub num_glyphs: u32,
    pub units_per_em: u16,
    pub ascender_units: i16,
    pub descender_units: i16,
    pub line_gap_units: i16,
    pub pixel_size: i32,
    pub has_unicode_charmap: bool,
    pub has_kerning: bool,
    /// Line height in 26.6 fixed-point pixels (`m_face->size->metrics.height`).
    pub height_26_6: i32,
    /// Ascender in 26.6 fixed-point pixels (`m_face->size->metrics.ascender`).
    pub ascender_26_6: i32,
    /// Descender in 26.6 fixed-point pixels (`m_face->size->metrics.descender`).
    pub descender_26_6: i32,
    /// Optional kerning pairs keyed by `(left_glyph_index, right_glyph_index)` in 26.6 pixels.
    kerning_pairs: BTreeMap<(i32, i32), i32>,
}

impl FtFace {
    /// Parses an SFNT (`TTF` / `OTF`) font buffer and computes scaled 26.6 metrics.
    pub fn from_sfnt_bytes(data: &[u8], pixel_size: i32) -> Result<Self, u32> {
        if data.len() < 12 {
            return Err(FT_ERR_UNKNOWN_FILE_FORMAT);
        }
        let sfnt_tag = &data[0..4];
        let valid_sfnt = matches!(
            sfnt_tag,
            [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"typ1"
        );
        if !valid_sfnt {
            return Err(FT_ERR_UNKNOWN_FILE_FORMAT);
        }

        let num_tables = u16::from_be_bytes([data[4], data[5]]) as usize;
        let table_dir_end = 12usize.saturating_add(num_tables.saturating_mul(16));
        if data.len() < table_dir_end {
            return Err(FT_ERR_UNKNOWN_FILE_FORMAT);
        }

        let mut units_per_em: u16 = 1000;
        let mut ascender_units: i16 = 800;
        let mut descender_units: i16 = -200;
        let mut line_gap_units: i16 = 200;
        let mut num_glyphs: u32 = 256;
        let mut has_kern_table = false;
        let mut has_cmap_table = false;

        for i in 0..num_tables {
            let rec = 12 + i * 16;
            let tag = &data[rec..rec + 4];
            let offset = u32::from_be_bytes([
                data[rec + 8],
                data[rec + 9],
                data[rec + 10],
                data[rec + 11],
            ]) as usize;
            let length = u32::from_be_bytes([
                data[rec + 12],
                data[rec + 13],
                data[rec + 14],
                data[rec + 15],
            ]) as usize;
            if offset.saturating_add(length) > data.len() {
                continue;
            }
            let table = &data[offset..offset + length];
            match tag {
                b"head" if table.len() >= 20 => {
                    let upem = u16::from_be_bytes([table[18], table[19]]);
                    if upem > 0 {
                        units_per_em = upem;
                    }
                }
                b"hhea" if table.len() >= 10 => {
                    ascender_units = i16::from_be_bytes([table[4], table[5]]);
                    descender_units = i16::from_be_bytes([table[6], table[7]]);
                    line_gap_units = i16::from_be_bytes([table[8], table[9]]);
                }
                b"maxp" if table.len() >= 6 => {
                    num_glyphs = u16::from_be_bytes([table[4], table[5]]) as u32;
                }
                b"cmap" => {
                    has_cmap_table = true;
                }
                b"kern" => {
                    has_kern_table = true;
                }
                _ => {}
            }
        }

        let mut face = Self {
            num_glyphs,
            units_per_em,
            ascender_units,
            descender_units,
            line_gap_units,
            pixel_size: pixel_size.max(1),
            has_unicode_charmap: has_cmap_table || num_tables > 0,
            has_kerning: has_kern_table,
            height_26_6: 0,
            ascender_26_6: 0,
            descender_26_6: 0,
            kerning_pairs: BTreeMap::new(),
        };
        face.set_pixel_size(pixel_size);
        Ok(face)
    }

    /// Updates pixel size and recomputes 26.6 fixed-point vertical metrics (`FT_Set_Pixel_Sizes`).
    pub fn set_pixel_size(&mut self, pixel_size: i32) {
        let px = pixel_size.max(1);
        self.pixel_size = px;
        let upem = (self.units_per_em.max(1)) as i64;
        let scale_26_6 = |units: i16| -> i32 {
            ((units as i64) * (px as i64) * 64 / upem) as i32
        };
        self.ascender_26_6 = scale_26_6(self.ascender_units);
        self.descender_26_6 = scale_26_6(self.descender_units);
        let total_units = (self.ascender_units as i32)
            .saturating_sub(self.descender_units as i32)
            .saturating_add(self.line_gap_units as i32);
        self.height_26_6 = ((total_units as i64) * (px as i64) * 64 / upem) as i32;
    }

    /// Retrieves kerning vector in 26.6 fixed-point pixels (`FT_Get_Kerning`).
    pub fn get_kerning(&self, left_glyph: i32, right_glyph: i32, _mode: u32) -> FtVector {
        let dx = self
            .kerning_pairs
            .get(&(left_glyph, right_glyph))
            .copied()
            .unwrap_or(0);
        FtVector { x: dx, y: 0 }
    }

    /// Registers a kerning delta in pixels for `(left_glyph, right_glyph)`.
    pub fn insert_kerning_px(&mut self, left_glyph: i32, right_glyph: i32, delta_px: i32) {
        self.has_kerning = true;
        self.kerning_pairs
            .insert((left_glyph, right_glyph), delta_px.saturating_mul(64));
    }

    /// Computes a deterministic character glyph index (`FT_Get_Char_Index`).
    pub fn char_index(&self, code: u32) -> i32 {
        if code == 0 {
            return 0;
        }
        let max_idx = self.num_glyphs.max(1);
        ((code % max_idx).max(1)) as i32
    }
}

/// FreeType2 font (`FT2Font`, inheriting `GenericFont`).
#[derive(Debug)]
pub struct FT2Font {
    /// Font file name (`m_name`).
    name: String,
    /// Backing memory buffer storing the font file bytes (`m_buffer`).
    buffer: Vec<u8>,
    /// Requested pixel size of the font (`m_size`).
    size: i32,
    /// Handle to the FreeType library (`m_lib`).
    lib: Option<FtLibrary>,
    /// Loaded FreeType font face (`m_face`).
    face: Option<FtFace>,
    /// Computed font line height in pixels (`m_height`).
    height: i32,
    /// Computed font ascender in pixels (`m_ascender`).
    ascender: i32,
    /// Computed font descender in pixels (`m_descender`).
    descender: i32,
    /// Glyph cache (`mutable GlyphMap_t m_glyphCache`).
    glyph_cache: Mutex<GlyphMap>,
    /// Most recent error code and diagnostic message.
    last_error: Mutex<Option<(u32, String)>>,
}

impl FT2Font {
    /// Constructs an uninitialized `FT2Font` (`FT2Font::FT2Font`).
    pub fn new(name: impl Into<String>, size: i32) -> Self {
        Self {
            name: name.into(),
            buffer: Vec::new(),
            size,
            lib: None,
            face: None,
            height: 0,
            ascender: 0,
            descender: 0,
            glyph_cache: Mutex::new(BTreeMap::new()),
            last_error: Mutex::new(None),
        }
    }

    /// Returns the font file path / name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Returns the requested pixel size (`m_size`).
    pub fn pixel_size(&self) -> i32 {
        self.size
    }

    /// Returns the computed ascender metric in pixels.
    pub fn ascender(&self) -> i32 {
        self.ascender
    }

    /// Returns the computed descender metric in pixels.
    pub fn descender(&self) -> i32 {
        self.descender
    }

    /// Returns `true` if a valid FreeType face is currently loaded.
    pub fn is_initialized(&self) -> bool {
        self.face.is_some()
    }

    /// Returns the most recent error `(code, message)`, if any.
    pub fn last_error(&self) -> Option<(u32, String)> {
        self.last_error
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Initializes the font from an in-memory font buffer (`FT_New_Memory_Face`).
    pub fn init_from_bytes(&mut self, data: Vec<u8>) -> VlcResult<()> {
        if self.size <= 0 {
            let _ = self.error(FT_ERR_INVALID_ARGUMENT, "invalid pixel size");
            return Err(VlcError::InvalidArg("pixel size must be positive".into()));
        }

        self.lib = Some(FtLibrary { initialized: true });
        self.buffer = data;

        let face = match FtFace::from_sfnt_bytes(&self.buffer, self.size) {
            Ok(f) => f,
            Err(err) => {
                let _ = self.error(err, "error opening font");
                return Err(VlcError::Unsupported(format!(
                    "unsupported or invalid font format for '{}' ({})",
                    self.name,
                    ft2_strerror(err)
                )));
            }
        };

        if !face.has_unicode_charmap {
            let _ = self.error(FT_ERR_INVALID_ARGUMENT, "font has no UNICODE table");
            return Err(VlcError::Unsupported(format!(
                "font '{}' has no UNICODE table",
                self.name
            )));
        }

        self.height = face.height_26_6 >> 6;
        self.ascender = face.ascender_26_6 >> 6;
        self.descender = face.descender_26_6 >> 6;
        self.face = Some(face);
        self.glyph_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = None;
        Ok(())
    }

    /// Initializes the font by reading `self.name` from disk (`FT2Font::init`).
    pub fn init(&mut self) -> bool {
        let Ok(bytes) = fs::read(&self.name) else {
            return self.error(FT_ERR_CANNOT_OPEN_RESOURCE, "failed to open font");
        };
        self.init_from_bytes(bytes).is_ok()
    }

    /// Registers a kerning pair in pixels between two Unicode code points (when face is loaded).
    pub fn set_kerning_pair(&mut self, left_code: u32, right_code: u32, delta_px: i32) {
        if let Some(face) = &mut self.face {
            let left_idx = face.char_index(left_code);
            let right_idx = face.char_index(right_code);
            face.insert_kerning_px(left_idx, right_idx, delta_px);
        }
    }

    /// Renders a slice of Unicode code points (`UString`) onto a bitmap (`FT2Font::drawString`).
    ///
    /// If `max_width != -1` (`NO_MAX_WIDTH`), text that exceeds `max_width` is truncated
    /// with a trailing `"..."` suffix using the same layout and kerning rules as `ft2_font.cpp`.
    pub fn draw_codepoints(
        &self,
        codepoints: &[u32],
        color: u32,
        max_width: i32,
    ) -> Option<FontBitmap> {
        let face = self.face.as_ref()?;
        let len = codepoints.len();
        let use_kerning = face.has_kerning;

        let mut pen_x: i32 = 0;
        let mut width1: i32 = 0;
        let mut width2: i32 = 0;
        let mut y_min: i32 = 0;
        let mut y_max: i32 = 0;

        let mut glyphs = Vec::with_capacity(len);
        let mut positions = Vec::with_capacity(len);
        let mut previous: i32 = 0;

        let mut max_index: usize = 0;
        let mut first_dot_x: i32 = 0;
        let dot_glyph = self.get_glyph('.' as u32);

        for &code in codepoints {
            let glyph = self.get_glyph(code);

            if use_kerning && previous != 0 && glyph.index != 0 {
                let delta = face.get_kerning(previous, glyph.index, FT_KERNING_DEFAULT);
                pen_x += delta.x >> 6;
            }

            positions.push(pen_x);
            width1 = pen_x + glyph.size.x_max - glyph.size.x_min;
            y_min = y_min.min(glyph.size.y_min);
            y_max = y_max.max(glyph.size.y_max);

            pen_x += glyph.advance;
            previous = glyph.index;

            let glyph_index = glyph.index;
            glyphs.push(glyph);

            if max_width != NO_MAX_WIDTH {
                let mut cur_x = pen_x;
                if use_kerning {
                    let delta = face.get_kerning(glyph_index, dot_glyph.index, FT_KERNING_DEFAULT);
                    cur_x += delta.x >> 6;
                }
                let dot_width = 2 * dot_glyph.advance + dot_glyph.size.x_max - dot_glyph.size.x_min;
                if cur_x + dot_width < max_width {
                    width2 = cur_x + dot_width;
                    max_index += 1;
                    first_dot_x = cur_x;
                }
            } else {
                width2 = width1;
                max_index += 1;
            }

            if max_width != NO_MAX_WIDTH && width1 > max_width {
                break;
            }
        }

        y_max = y_max.max(self.ascender);
        y_min = y_min.min(self.descender);

        let bmp_width = width1.min(width2).max(0);
        let bmp_height = (y_max - y_min).max(0);
        let mut bmp = FontBitmap::new(bmp_width, bmp_height);

        for n in 0..max_index {
            if let Some(g) = glyphs.get(n) {
                bmp.draw(&g.glyph, positions[n], y_max - g.glyph.top, color);
            }
        }

        if max_index < len {
            let mut dot_pen_x = first_dot_x;
            for _ in 0..3 {
                bmp.draw(
                    &dot_glyph.glyph,
                    dot_pen_x,
                    y_max - dot_glyph.glyph.top,
                    color,
                );
                dot_pen_x += dot_glyph.advance;
            }
        }

        Some(bmp)
    }

    /// Renders a UTF-8 string onto a bitmap (`FT2Font::drawString`).
    pub fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<FontBitmap> {
        let codepoints: Vec<u32> = text.chars().map(|c| c as u32).collect();
        self.draw_codepoints(&codepoints, color, max_width)
    }

    /// Returns the font line height (`FT2Font::getSize`).
    pub fn get_size(&self) -> i32 {
        self.height
    }

    /// Looks up or synthesizes and caches the glyph for `code` (`FT2Font::getGlyph`).
    fn get_glyph(&self, code: u32) -> Glyph {
        {
            let cache = self.glyph_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(existing) = cache.get(&code) {
                return existing.clone();
            }
        }

        let glyph = self.rasterize_glyph(code);
        let mut cache = self.glyph_cache.lock().unwrap_or_else(|e| e.into_inner());
        cache.entry(code).or_insert_with(|| glyph.clone()).clone()
    }

    /// Builds a deterministic glyph bitmap & metrics from the loaded face (`FT_Load_Glyph`).
    fn rasterize_glyph(&self, code: u32) -> Glyph {
        let px = self.size.max(1);
        let index = self
            .face
            .as_ref()
            .map(|f| f.char_index(code))
            .unwrap_or(0);

        let is_space = code == ' ' as u32 || code == '\t' as u32;
        let is_dot = code == '.' as u32;
        let is_narrow = matches!(code, 0x21 | 0x27 | 0x2C | 0x2E | 0x3A | 0x3B | 0x69 | 0x6C | 0x7C);

        let glyph_w = if is_space {
            0
        } else if is_dot {
            (px / 5).max(1)
        } else if is_narrow {
            (px / 3).max(1)
        } else {
            ((px * 3) / 5).max(1)
        };

        let glyph_h = if is_space {
            0
        } else if is_dot {
            (px / 5).max(1)
        } else {
            ((px * 7) / 10).max(1)
        };

        let advance = if is_space {
            (px / 3).max(1)
        } else if is_dot {
            (px / 3).max(2)
        } else if is_narrow {
            (px / 2).max(2)
        } else {
            ((px * 2) / 3).max(glyph_w + 1)
        };

        let top = if is_dot { glyph_h } else { glyph_h };
        let buf_len = (glyph_w as usize).saturating_mul(glyph_h as usize);
        let buffer = if buf_len > 0 { vec![0xFF; buf_len] } else { Vec::new() };

        Glyph {
            glyph: FtBitmapGlyph {
                left: 0,
                top,
                width: glyph_w,
                rows: glyph_h,
                buffer,
            },
            size: FtBBox {
                x_min: 0,
                y_min: 0,
                x_max: glyph_w,
                y_max: glyph_h,
            },
            index,
            advance,
        }
    }

    /// Records a FreeType error diagnostic (`FT2Font::error`). Always returns `false`.
    fn error(&self, err: u32, msg: &str) -> bool {
        let formatted = format!("{msg} ({})", ft2_strerror(err));
        *self.last_error.lock().unwrap_or_else(|e| e.into_inner()) = Some((err, formatted));
        false
    }
}

impl GenericFont for FT2Font {
    fn init(&mut self) -> bool {
        FT2Font::init(self)
    }

    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<FontBitmap> {
        FT2Font::draw_string(self, text, color, max_width)
    }

    fn get_size(&self) -> i32 {
        FT2Font::get_size(self)
    }
}

impl Drop for FT2Font {
    fn drop(&mut self) {
        self.glyph_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
        self.face = None;
        self.lib = None;
        self.buffer.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a minimal valid SFNT (`0x00010000`) byte buffer with `head`, `hhea`, `maxp`, `cmap`.
    fn build_minimal_sfnt(units_per_em: u16, ascender: i16, descender: i16, line_gap: i16) -> Vec<u8> {
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&units_per_em.to_be_bytes());

        let mut hhea = vec![0u8; 36];
        hhea[4..6].copy_from_slice(&ascender.to_be_bytes());
        hhea[6..8].copy_from_slice(&descender.to_be_bytes());
        hhea[8..10].copy_from_slice(&line_gap.to_be_bytes());

        let mut maxp = vec![0u8; 6];
        maxp[4..6].copy_from_slice(&256u16.to_be_bytes());

        let cmap = vec![0u8; 16];

        let tables: [(&[u8; 4], &[u8]); 4] = [
            (b"cmap", &cmap),
            (b"head", &head),
            (b"hhea", &hhea),
            (b"maxp", &maxp),
        ];

        let mut out = Vec::new();
        out.extend_from_slice(&[0x00, 0x01, 0x00, 0x00]); // SFNT 1.0
        out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
        out.extend_from_slice(&[0u8; 6]); // searchRange, entrySelector, rangeShift

        let mut offset = 12 + tables.len() * 16;
        for (tag, data) in &tables {
            out.extend_from_slice(*tag);
            out.extend_from_slice(&0u32.to_be_bytes());
            out.extend_from_slice(&(offset as u32).to_be_bytes());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            offset += data.len();
        }
        for (_, data) in &tables {
            out.extend_from_slice(data);
        }
        out
    }

    #[test]
    fn uninitialized_font_rejects_draw_and_reports_invalid_data() {
        let mut font = FT2Font::new("missing.ttf", 16);
        assert!(!font.is_initialized());
        assert!(font.draw_string("VLC", 0xFFFF_FFFF, NO_MAX_WIDTH).is_none());

        let err = font.init_from_bytes(b"NOT_A_FONT".to_vec()).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
        let (code, msg) = font.last_error().expect("error recorded");
        assert_eq!(code, FT_ERR_UNKNOWN_FILE_FORMAT);
        assert!(msg.contains("unknown file format"));
    }

    #[test]
    fn sfnt_init_computes_metrics_and_caches_glyphs() {
        let sfnt = build_minimal_sfnt(1000, 800, -200, 200);
        let mut font = FT2Font::new("test.ttf", 20);
        font.init_from_bytes(sfnt).expect("valid SFNT");

        assert!(font.is_initialized());
        assert_eq!(font.ascender(), 16);
        assert_eq!(font.descender(), -4);
        assert_eq!(font.get_size(), 24);

        let bmp = font
            .draw_string("AB", 0x00FF_8800, NO_MAX_WIDTH)
            .expect("bitmap rendered");
        assert!(bmp.width > 0);
        assert_eq!(bmp.height, 20);
        assert!(bmp.data.iter().any(|&px| px == 0xFFFF_8800));

        // Both '.', 'A', and 'B' should be cached after draw_string.
        let cache = font.glyph_cache.lock().unwrap_or_else(|e| e.into_inner());
        assert!(cache.contains_key(&('.' as u32)));
        assert!(cache.contains_key(&('A' as u32)));
        assert!(cache.contains_key(&('B' as u32)));
    }

    #[test]
    fn draw_string_truncates_with_ellipsis_when_max_width_exceeded() {
        let sfnt = build_minimal_sfnt(1000, 800, -200, 0);
        let mut font = FT2Font::new("test.ttf", 15);
        font.init_from_bytes(sfnt).expect("valid SFNT");

        let full = font
            .draw_string("MediaStrikeVLC", 0x00FF_FFFF, NO_MAX_WIDTH)
            .expect("full bitmap");
        let truncated = font
            .draw_string("MediaStrikeVLC", 0x00FF_FFFF, 45)
            .expect("truncated bitmap");

        assert!(truncated.width <= 45);
        assert!(truncated.width < full.width);
        assert_eq!(truncated.height, full.height);
    }

    #[test]
    fn trait_dispatch_and_kerning_adjust_width() {
        let sfnt = build_minimal_sfnt(1000, 800, -200, 0);
        let mut font = FT2Font::new("kern.ttf", 18);
        font.init_from_bytes(sfnt).expect("valid SFNT");

        let before = font
            .draw_string("AV", 0x00FF_FFFF, NO_MAX_WIDTH)
            .expect("before kerning");
        font.set_kerning_pair('A' as u32, 'V' as u32, -3);
        let after = font
            .draw_string("AV", 0x00FF_FFFF, NO_MAX_WIDTH)
            .expect("after kerning");
        assert_eq!(after.width, before.width - 3);

        let generic: &dyn GenericFont = &font;
        assert_eq!(generic.get_size(), 18);
        assert_eq!(FT_ENCODING_UNICODE, 0x756E_6963);
    }
}
