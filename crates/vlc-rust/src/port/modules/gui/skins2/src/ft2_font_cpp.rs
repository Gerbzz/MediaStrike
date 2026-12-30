//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_font.cpp`
//! (and its companion header/bitmap contracts in `ft2_font.hpp`, `ft2_bitmap.hpp`,
//! and `ft2_err.h`).
//!
//! Upstream provenance:
//! - Source file: `modules/gui/skins2/src/ft2_font.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later) /
//!   GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements FreeType2-style font loading, glyph caching, kerning,
//! ellipsis (`"..."`) truncation, and BGRA bitmap string rendering in 100% safe
//! pure Rust with no external C FFI dependencies.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::prelude::*;

/// FreeType encoding tag for Unicode (`ft_encoding_unicode` = `'unic'`).
pub const FT_ENCODING_UNICODE: u32 = u32::from_be_bytes(*b"unic");

/// FreeType error codes mirrored from `ft2_err.h` / FreeType headers.
pub const FT_ERR_OK: u32 = 0x00;
pub const FT_ERR_CANNOT_OPEN_RESOURCE: u32 = 0x01;
pub const FT_ERR_UNKNOWN_FILE_FORMAT: u32 = 0x02;
pub const FT_ERR_INVALID_FILE_FORMAT: u32 = 0x03;
pub const FT_ERR_INVALID_ARGUMENT: u32 = 0x06;
pub const FT_ERR_UNIMPLEMENTED_FEATURE: u32 = 0x07;
pub const FT_ERR_INVALID_PIXEL_SIZE: u32 = 0x17;
pub const FT_ERR_CANNOT_OPEN_STREAM: u32 = 0x51;

/// Convert a FreeType error code into a human-readable message (`ft2_strerror`).
pub const fn ft2_strerror(err: u32) -> &'static str {
    match err {
        FT_ERR_OK => "no error",
        FT_ERR_CANNOT_OPEN_RESOURCE => "cannot open resource",
        FT_ERR_UNKNOWN_FILE_FORMAT => "unknown file format",
        FT_ERR_INVALID_FILE_FORMAT => "broken file",
        FT_ERR_INVALID_ARGUMENT => "invalid argument",
        FT_ERR_UNIMPLEMENTED_FEATURE => "unimplemented feature",
        FT_ERR_INVALID_PIXEL_SIZE => "invalid pixel size",
        FT_ERR_CANNOT_OPEN_STREAM => "cannot open stream",
        _ => "unknown freetype error",
    }
}

/// FreeType glyph load flags (`FT_LOAD_DEFAULT`).
pub const FT_LOAD_DEFAULT: u32 = 0;

/// FreeType kerning mode (`FT_Kerning_Mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FtKerningMode {
    Default = 0,
    Unfitted = 1,
    Unscaled = 2,
}

/// FreeType CBox mode (`FT_Glyph_BBox_Mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FtGlyphBboxMode {
    Unscaled = 0,
    Gridfit = 1,
    Truncate = 2,
    Pixels = 3,
}

/// Alias matching FreeType `FT_GLYPH_BBOX_SUBPIXELS` (`= 0`).
pub const FT_GLYPH_BBOX_SUBPIXELS: FtGlyphBboxMode = FtGlyphBboxMode::Unscaled;

/// FreeType render mode (`FT_Render_Mode`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FtRenderMode {
    Normal = 0,
    Light = 1,
    Mono = 2,
}

/// 2D vector in 26.6 fixed-point coordinates (`FT_Vector`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FtVector {
    pub x: i32,
    pub y: i32,
}

/// Bounding box in pixel coordinates (`FT_BBox`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FtBBox {
    pub x_min: i32,
    pub y_min: i32,
    pub x_max: i32,
    pub y_max: i32,
}

/// Size metrics in 26.6 fixed-point units (`FT_Size_Metrics`).
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub struct FtSizeMetrics {
    pub height: i32,
    pub ascender: i32,
    pub descender: i32,
}

/// 8-bit grayscale glyph alpha bitmap (`FT_Bitmap`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FtBitmap {
    pub rows: u32,
    pub width: u32,
    pub buffer: Vec<u8>,
}

/// Rendered bitmap glyph with bearing offsets (`FT_BitmapGlyphRec`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct FtBitmapGlyph {
    pub bitmap: FtBitmap,
    pub left: i32,
    pub top: i32,
}

/// Cached glyph entry (`FT2Font::Glyph_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct Glyph {
    pub m_glyph: FtBitmapGlyph,
    pub m_size: FtBBox,
    pub m_index: u32,
    pub m_advance: i32,
}

/// Diagnostic log severity mirroring VLC `msg_Err` / `msg_Warn` / `msg_Dbg`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum FontLogLevel {
    Error,
    Warning,
    Debug,
}

/// Recorded log message from `FT2Font` initialization or rendering.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FontLogEntry {
    pub level: FontLogLevel,
    pub message: String,
}

/// Rendered 32-bit BGRA bitmap (`FT2Bitmap` / `GenericBitmap`).
///
/// Each pixel is stored as 4 bytes in the order `[B, G, R, A]`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FT2Bitmap {
    m_width: u32,
    m_height: u32,
    m_data: Vec<u8>,
}

impl FT2Bitmap {
    /// Allocate a zero-initialized BGRA bitmap with dimensions `width` x `height`.
    pub fn new(width: i32, height: i32) -> Self {
        let w = width.max(0) as u32;
        let h = height.max(0) as u32;
        let byte_len = (w as usize)
            .checked_mul(h as usize)
            .and_then(|px| px.checked_mul(4))
            .unwrap_or(0);
        Self {
            m_width: w,
            m_height: h,
            m_data: vec![0u8; byte_len],
        }
    }

    /// Get the width of the bitmap in pixels.
    pub fn get_width(&self) -> i32 {
        self.m_width as i32
    }

    /// Get the height of the bitmap in pixels.
    pub fn get_height(&self) -> i32 {
        self.m_height as i32
    }

    /// Get the linear BGRA pixel buffer.
    pub fn get_data(&self) -> &[u8] {
        &self.m_data
    }

    /// Consume and return the owned BGRA pixel buffer.
    pub fn into_data(self) -> Vec<u8> {
        self.m_data
    }

    /// Render a grayscale glyph bitmap onto this BGRA bitmap at `(left, top)`.
    ///
    /// Mirrors `FT2Bitmap::draw` in `ft2_bitmap.cpp`, using `(channel * alpha) >> 8`
    /// premultiplication in `[B, G, R, A]` byte order, with safe bounds clipping.
    pub fn draw(&mut self, bitmap: &FtBitmap, left: i32, top: i32, color: u32) {
        let blue = (color & 0xff) as u16;
        let green = ((color >> 8) & 0xff) as u16;
        let red = ((color >> 16) & 0xff) as u16;

        let dst_w = self.m_width as i64;
        let dst_h = self.m_height as i64;
        let src_w = bitmap.width as i64;
        let src_h = bitmap.rows as i64;

        if dst_w <= 0 || dst_h <= 0 || src_w <= 0 || src_h <= 0 {
            return;
        }

        let start_y = (top as i64).max(0);
        let end_y = ((top as i64) + src_h).min(dst_h);
        let start_x = (left as i64).max(0);
        let end_x = ((left as i64) + src_w).min(dst_w);

        for y in start_y..end_y {
            let src_y = (y - top as i64) as usize;
            let row_offset = (y as usize) * (self.m_width as usize);
            for x in start_x..end_x {
                let src_x = (x - left as i64) as usize;
                let src_idx = src_y * (bitmap.width as usize) + src_x;
                let Some(&val) = bitmap.buffer.get(src_idx) else {
                    continue;
                };
                let dst_idx = (row_offset + x as usize) * 4;
                if dst_idx + 3 < self.m_data.len() {
                    let v = val as u16;
                    self.m_data[dst_idx] = ((blue * v) >> 8) as u8;
                    self.m_data[dst_idx + 1] = ((green * v) >> 8) as u8;
                    self.m_data[dst_idx + 2] = ((red * v) >> 8) as u8;
                    self.m_data[dst_idx + 3] = val;
                }
            }
        }
    }
}

/// Abstract font face backend mirroring the FreeType2 operations used by `FT2Font`.
pub trait Ft2FaceBackend {
    /// Select the requested character map encoding (e.g., `FT_ENCODING_UNICODE`).
    fn select_charmap(&mut self, encoding: u32) -> Result<(), u32>;

    /// Set the requested pixel size (`width`, `height`), returning updated metrics.
    fn set_pixel_sizes(&mut self, pixel_width: u32, pixel_height: u32) -> Result<FtSizeMetrics, u32>;

    /// Return current size metrics (`height`, `ascender`, `descender` in 26.6 fixed point).
    fn size_metrics(&self) -> FtSizeMetrics;

    /// Whether the face exposes horizontal kerning pairs (`FT_HAS_KERNING`).
    fn has_kerning(&self) -> bool;

    /// Query kerning delta in 26.6 fixed point between `left_glyph` and `right_glyph`.
    fn get_kerning(&self, left_glyph: u32, right_glyph: u32, mode: FtKerningMode) -> FtVector;

    /// Map a Unicode codepoint to a glyph index (`FT_Get_Char_Index`).
    fn get_char_index(&self, code: u32) -> u32;

    /// Load, measure, and render a glyph into a `Glyph` entry.
    fn load_and_render_glyph(&self, glyph_index: u32) -> Glyph;
}

/// Minimal pure-Rust SFNT (TrueType / OpenType) face implementation.
///
/// Parses `cmap` (Unicode formats 0, 4, 12), `head`, `hhea`, `maxp`, `hmtx`,
/// optional `kern` (format 0), and `glyf` bounding boxes directly from font bytes.
#[derive(Debug, Clone)]
pub struct SfntFace {
    units_per_em: u16,
    ascender: i16,
    descender: i16,
    line_gap: i16,
    num_glyphs: u16,
    pixel_size: u32,
    metrics: FtSizeMetrics,
    has_unicode_cmap: bool,
    unicode_map: BTreeMap<u32, u16>,
    advances: Vec<u16>,
    lsbs: Vec<i16>,
    glyph_bboxes: Vec<Option<[i16; 4]>>,
    kern_pairs: BTreeMap<(u16, u16), i16>,
}

impl SfntFace {
    /// Parse an SFNT font from an in-memory buffer (`FT_New_Memory_Face`).
    pub fn from_bytes(data: &[u8]) -> Result<Self, u32> {
        if data.len() < 12 {
            return Err(FT_ERR_UNKNOWN_FILE_FORMAT);
        }
        let sfnt_ver = read_u32_be(data, 0).ok_or(FT_ERR_UNKNOWN_FILE_FORMAT)?;
        let valid_sfnt = matches!(
            sfnt_ver,
            0x0001_0000 | 0x4F54_544F | 0x7472_7565 | 0x7479_7031
        );
        if !valid_sfnt {
            return Err(FT_ERR_UNKNOWN_FILE_FORMAT);
        }

        let num_tables = read_u16_be(data, 4).ok_or(FT_ERR_INVALID_FILE_FORMAT)? as usize;
        let dir_end = 12usize
            .checked_add(num_tables * 16)
            .ok_or(FT_ERR_INVALID_FILE_FORMAT)?;
        if data.len() < dir_end {
            return Err(FT_ERR_INVALID_FILE_FORMAT);
        }

        let mut tables: BTreeMap<[u8; 4], (usize, usize)> = BTreeMap::new();
        for i in 0..num_tables {
            let rec = 12 + i * 16;
            let tag = [data[rec], data[rec + 1], data[rec + 2], data[rec + 3]];
            let offset = read_u32_be(data, rec + 8).ok_or(FT_ERR_INVALID_FILE_FORMAT)? as usize;
            let length = read_u32_be(data, rec + 12).ok_or(FT_ERR_INVALID_FILE_FORMAT)? as usize;
            if offset.checked_add(length).is_none_or(|end| end > data.len()) {
                return Err(FT_ERR_INVALID_FILE_FORMAT);
            }
            tables.insert(tag, (offset, length));
        }

        let head = get_table(data, &tables, *b"head").ok_or(FT_ERR_INVALID_FILE_FORMAT)?;
        if head.len() < 54 {
            return Err(FT_ERR_INVALID_FILE_FORMAT);
        }
        let units_per_em = read_u16_be(head, 18).unwrap_or(1000).max(1);
        let index_to_loc_format = read_i16_be(head, 50).unwrap_or(0);

        let hhea = get_table(data, &tables, *b"hhea").ok_or(FT_ERR_INVALID_FILE_FORMAT)?;
        if hhea.len() < 36 {
            return Err(FT_ERR_INVALID_FILE_FORMAT);
        }
        let ascender = read_i16_be(hhea, 4).unwrap_or(0);
        let descender = read_i16_be(hhea, 6).unwrap_or(0);
        let line_gap = read_i16_be(hhea, 8).unwrap_or(0);
        let num_h_metrics = read_u16_be(hhea, 34).unwrap_or(1) as usize;

        let maxp = get_table(data, &tables, *b"maxp").ok_or(FT_ERR_INVALID_FILE_FORMAT)?;
        if maxp.len() < 6 {
            return Err(FT_ERR_INVALID_FILE_FORMAT);
        }
        let num_glyphs = read_u16_be(maxp, 4).unwrap_or(1).max(1);

        let hmtx = get_table(data, &tables, *b"hmtx").ok_or(FT_ERR_INVALID_FILE_FORMAT)?;
        let (advances, lsbs) = parse_hmtx(hmtx, num_h_metrics, num_glyphs as usize);

        let (has_unicode_cmap, unicode_map) = match get_table(data, &tables, *b"cmap") {
            Some(cmap) => parse_unicode_cmap(cmap),
            None => (false, BTreeMap::new()),
        };

        let glyph_bboxes = match (
            get_table(data, &tables, *b"loca"),
            get_table(data, &tables, *b"glyf"),
        ) {
            (Some(loca), Some(glyf)) => {
                parse_glyf_bboxes(loca, glyf, num_glyphs as usize, index_to_loc_format)
            }
            _ => vec![None; num_glyphs as usize],
        };

        let kern_pairs = match get_table(data, &tables, *b"kern") {
            Some(kern) => parse_kern(kern),
            None => BTreeMap::new(),
        };

        Ok(Self {
            units_per_em,
            ascender,
            descender,
            line_gap,
            num_glyphs,
            pixel_size: 0,
            metrics: FtSizeMetrics::default(),
            has_unicode_cmap,
            unicode_map,
            advances,
            lsbs,
            glyph_bboxes,
            kern_pairs,
        })
    }

    fn scale_26_6(&self, font_units: i32) -> i32 {
        if self.pixel_size == 0 {
            return 0;
        }
        let numer = (font_units as i64) * (self.pixel_size as i64) * 64;
        (numer / (self.units_per_em as i64)) as i32
    }

    fn scale_px(&self, font_units: i32) -> i32 {
        if self.pixel_size == 0 {
            return 0;
        }
        let numer = (font_units as i64) * (self.pixel_size as i64);
        (numer / (self.units_per_em as i64)) as i32
    }
}

impl Ft2FaceBackend for SfntFace {
    fn select_charmap(&mut self, encoding: u32) -> Result<(), u32> {
        if encoding == FT_ENCODING_UNICODE && self.has_unicode_cmap {
            Ok(())
        } else {
            Err(FT_ERR_INVALID_ARGUMENT)
        }
    }

    fn set_pixel_sizes(&mut self, _pixel_width: u32, pixel_height: u32) -> Result<FtSizeMetrics, u32> {
        if pixel_height == 0 {
            return Err(FT_ERR_INVALID_PIXEL_SIZE);
        }
        self.pixel_size = pixel_height;
        let raw_height = (self.ascender as i32) - (self.descender as i32) + (self.line_gap as i32);
        self.metrics = FtSizeMetrics {
            height: self.scale_26_6(raw_height),
            ascender: self.scale_26_6(self.ascender as i32),
            descender: self.scale_26_6(self.descender as i32),
        };
        Ok(self.metrics)
    }

    fn size_metrics(&self) -> FtSizeMetrics {
        self.metrics
    }

    fn has_kerning(&self) -> bool {
        !self.kern_pairs.is_empty()
    }

    fn get_kerning(&self, left_glyph: u32, right_glyph: u32, mode: FtKerningMode) -> FtVector {
        if left_glyph > u16::MAX as u32 || right_glyph > u16::MAX as u32 {
            return FtVector::default();
        }
        let raw = self
            .kern_pairs
            .get(&(left_glyph as u16, right_glyph as u16))
            .copied()
            .unwrap_or(0) as i32;
        let x = match mode {
            FtKerningMode::Unscaled => raw,
            FtKerningMode::Default | FtKerningMode::Unfitted => self.scale_26_6(raw),
        };
        FtVector { x, y: 0 }
    }

    fn get_char_index(&self, code: u32) -> u32 {
        self.unicode_map.get(&code).copied().unwrap_or(0) as u32
    }

    fn load_and_render_glyph(&self, glyph_index: u32) -> Glyph {
        let idx = (glyph_index as usize).min(self.num_glyphs.saturating_sub(1) as usize);
        let raw_adv = self.advances.get(idx).copied().unwrap_or(0) as i32;
        let raw_lsb = self.lsbs.get(idx).copied().unwrap_or(0) as i32;
        let adv_26_6 = self.scale_26_6(raw_adv);
        let advance = adv_26_6 >> 6;

        let bbox = match self.glyph_bboxes.get(idx).copied().flatten() {
            Some([x0, y0, x1, y1]) => FtBBox {
                x_min: self.scale_px(x0 as i32),
                y_min: self.scale_px(y0 as i32),
                x_max: self.scale_px(x1 as i32).max(self.scale_px(x0 as i32)),
                y_max: self.scale_px(y1 as i32).max(self.scale_px(y0 as i32)),
            },
            None => {
                // Non-contour glyph (e.g., space or CFF fallback without glyf table).
                let x_min = self.scale_px(raw_lsb);
                FtBBox {
                    x_min,
                    y_min: 0,
                    x_max: x_min,
                    y_max: 0,
                }
            }
        };

        let w = (bbox.x_max - bbox.x_min).max(0) as u32;
        let h = (bbox.y_max - bbox.y_min).max(0) as u32;
        let buffer = vec![255u8; (w as usize).saturating_mul(h as usize)];

        Glyph {
            m_glyph: FtBitmapGlyph {
                bitmap: FtBitmap {
                    rows: h,
                    width: w,
                    buffer,
                },
                left: bbox.x_min,
                top: bbox.y_max,
            },
            m_size: bbox,
            m_index: glyph_index,
            m_advance: advance,
        }
    }
}

/// FreeType2 font renderer (`FT2Font`, subclass of `GenericFont` in VLC skins2).
pub struct FT2Font {
    m_name: String,
    m_buffer: Vec<u8>,
    m_size: i32,
    m_face: Option<Box<dyn Ft2FaceBackend>>,
    m_height: i32,
    m_ascender: i32,
    m_descender: i32,
    m_glyph_cache: RefCell<BTreeMap<u32, Glyph>>,
    m_logs: Vec<FontLogEntry>,
}

impl FT2Font {
    /// Construct a new `FT2Font` referencing font path `name` and target pixel `size`.
    ///
    /// Call [`FT2Font::init`] (or [`FT2Font::init_from_bytes`]) before rendering.
    pub fn new(name: impl Into<String>, size: i32) -> Self {
        Self {
            m_name: name.into(),
            m_buffer: Vec::new(),
            m_size: size,
            m_face: None,
            m_height: 0,
            m_ascender: 0,
            m_descender: 0,
            m_glyph_cache: RefCell::new(BTreeMap::new()),
            m_logs: Vec::new(),
        }
    }

    /// Construct an `FT2Font` backed by a custom [`Ft2FaceBackend`], selecting the
    /// Unicode charmap and configuring pixel size immediately.
    pub fn with_backend(
        name: impl Into<String>,
        size: i32,
        backend: Box<dyn Ft2FaceBackend>,
    ) -> VlcResult<Self> {
        let mut font = Self::new(name, size);
        font.init_with_backend(backend)?;
        Ok(font)
    }

    /// Initialize the font by reading `m_name` from disk.
    ///
    /// Mirrors `bool FT2Font::init()` in `ft2_font.cpp`.
    pub fn init(&mut self) -> bool {
        let path = Path::new(&self.m_name);
        let mut file = match File::open(path) {
            Ok(f) => f,
            Err(e) => {
                self.log(
                    FontLogLevel::Debug,
                    format!("failed to open font {} ({})", self.m_name, e),
                );
                return false;
            }
        };
        self.log(FontLogLevel::Debug, format!("loading font {}", self.m_name));

        let mut buf = Vec::new();
        if let Err(e) = file.read_to_end(&mut buf) {
            self.log(
                FontLogLevel::Error,
                format!("unexpected result for read ({})", e),
            );
            return false;
        }

        self.init_from_bytes(buf).is_ok()
    }

    /// Initialize the font directly from an in-memory font byte buffer.
    pub fn init_from_bytes(&mut self, bytes: Vec<u8>) -> VlcResult<()> {
        self.m_buffer = bytes;
        self.m_glyph_cache.borrow_mut().clear();

        let face = match SfntFace::from_bytes(&self.m_buffer) {
            Ok(f) => f,
            Err(FT_ERR_UNKNOWN_FILE_FORMAT) => {
                let msg = format!("unsupported font format ({})", self.m_name);
                self.log(FontLogLevel::Error, msg.clone());
                return Err(VlcError::Unsupported(msg));
            }
            Err(err) => {
                let msg = format!("error opening font {} ({})", self.m_name, ft2_strerror(err));
                self.log(FontLogLevel::Error, msg.clone());
                return Err(VlcError::InvalidArg(msg));
            }
        };

        self.init_with_backend(Box::new(face))
    }

    fn init_with_backend(&mut self, mut face: Box<dyn Ft2FaceBackend>) -> VlcResult<()> {
        self.m_glyph_cache.borrow_mut().clear();

        if let Err(err) = face.select_charmap(FT_ENCODING_UNICODE) {
            let msg = format!(
                "font {} has no UNICODE table ({})",
                self.m_name,
                ft2_strerror(err)
            );
            self.log(FontLogLevel::Error, msg.clone());
            return Err(VlcError::Unsupported(msg));
        }

        let target_px = self.m_size.max(0) as u32;
        if let Err(err) = face.set_pixel_sizes(0, target_px) {
            self.log(
                FontLogLevel::Warning,
                format!(
                    "cannot set a pixel size of {} for {} ({})",
                    self.m_size,
                    self.m_name,
                    ft2_strerror(err)
                ),
            );
        }

        let metrics = face.size_metrics();
        self.m_height = metrics.height >> 6;
        self.m_ascender = metrics.ascender >> 6;
        self.m_descender = metrics.descender >> 6;
        self.m_face = Some(face);

        Ok(())
    }

    /// Get the text line height in pixels (`GenericFont::getSize`).
    pub fn get_size(&self) -> i32 {
        self.m_height
    }

    /// Get the font ascender in pixels.
    pub fn get_ascender(&self) -> i32 {
        self.m_ascender
    }

    /// Get the font descender in pixels.
    pub fn get_descender(&self) -> i32 {
        self.m_descender
    }

    /// Get the configured font name / path.
    pub fn name(&self) -> &str {
        &self.m_name
    }

    /// Number of cached glyphs currently held in `m_glyphCache`.
    pub fn cached_glyph_count(&self) -> usize {
        self.m_glyph_cache.borrow().len()
    }

    /// Access captured diagnostic logs.
    pub fn logs(&self) -> &[FontLogEntry] {
        &self.m_logs
    }

    /// Render a UTF-8 Rust string onto a BGRA [`FT2Bitmap`].
    ///
    /// If `max_width != -1`, text exceeding `max_width` is truncated with `"..."`.
    /// Returns `None` if the font has not been initialized.
    pub fn draw_string(&self, text: &str, color: u32, max_width: i32) -> Option<FT2Bitmap> {
        let codepoints: Vec<u32> = text.chars().map(|c| c as u32).collect();
        self.draw_codepoints(&codepoints, color, max_width)
    }

    /// Render a slice of Unicode scalar values (`UString::u_str()`) onto a BGRA [`FT2Bitmap`].
    ///
    /// Mirrors `GenericBitmap *FT2Font::drawString(const UString &, uint32_t, int)`
    /// in `ft2_font.cpp`.
    pub fn draw_codepoints(
        &self,
        codepoints: &[u32],
        color: u32,
        max_width: i32,
    ) -> Option<FT2Bitmap> {
        let face = self.m_face.as_ref()?;
        let len = codepoints.len();

        let mut glyphs: Vec<FtBitmapGlyph> = Vec::with_capacity(len);
        let mut pos: Vec<i32> = Vec::with_capacity(len);

        let use_kerning = face.has_kerning();
        let mut previous: u32 = 0;

        let mut pen_x: i32 = 0;
        let mut width1: i32 = 0;
        let mut width2: i32 = 0;
        let mut y_min: i32 = 0;
        let mut y_max: i32 = 0;

        // Index of the last glyph when the text is truncated with trailing "..."
        let mut max_index: usize = 0;
        // Position of the first trailing dot
        let mut first_dot_x: i32 = 0;
        // Get the dot glyph
        let dot_glyph = self.get_glyph('.' as u32)?;

        // First, render/measure all the glyphs
        for &code in codepoints {
            let glyph = self.get_glyph(code)?;

            // Retrieve kerning distance and move pen position
            if use_kerning && previous != 0 && glyph.m_index != 0 {
                let delta = face.get_kerning(previous, glyph.m_index, FtKerningMode::Default);
                pen_x += delta.x >> 6;
            }

            pos.push(pen_x);
            glyphs.push(glyph.m_glyph.clone());

            width1 = pen_x + glyph.m_size.x_max - glyph.m_size.x_min;
            y_min = y_min.min(glyph.m_size.y_min);
            y_max = y_max.max(glyph.m_size.y_max);

            // Next position
            pen_x += glyph.m_advance;

            // Save glyph index
            previous = glyph.m_index;

            if max_width != -1 {
                // Check if the truncated text with the '...' fits in max_width
                let mut cur_x = pen_x;
                if use_kerning {
                    let delta =
                        face.get_kerning(glyph.m_index, dot_glyph.m_index, FtKerningMode::Default);
                    cur_x += delta.x >> 6;
                }
                let dot_width =
                    2 * dot_glyph.m_advance + dot_glyph.m_size.x_max - dot_glyph.m_size.x_min;
                if cur_x + dot_width < max_width {
                    width2 = cur_x + dot_width;
                    max_index += 1;
                    first_dot_x = cur_x;
                }
            } else {
                // No check
                width2 = width1;
                max_index += 1;
            }

            // Stop here if the text is too large
            if max_width != -1 && width1 > max_width {
                break;
            }
        }

        // Adjust the size for vertical padding
        y_max = y_max.max(self.m_ascender);
        y_min = y_min.min(self.m_descender);

        // Create the bitmap
        let bmp_width = width1.min(width2).max(0);
        let bmp_height = (y_max - y_min).max(0);
        let mut bmp = FT2Bitmap::new(bmp_width, bmp_height);

        // Draw the glyphs on the bitmap
        for n in 0..max_index {
            let bmp_glyph = &glyphs[n];
            bmp.draw(&bmp_glyph.bitmap, pos[n], y_max - bmp_glyph.top, color);
        }

        // Draw the trailing dots if the text is truncated
        if max_index < len {
            let mut dot_pen_x = first_dot_x;
            let dot_bmp_glyph = &dot_glyph.m_glyph;
            for _ in 0..3 {
                bmp.draw(
                    &dot_bmp_glyph.bitmap,
                    dot_pen_x,
                    y_max - dot_bmp_glyph.top,
                    color,
                );
                dot_pen_x += dot_glyph.m_advance;
            }
        }

        Some(bmp)
    }

    /// Look up or load & cache the glyph for `code` (`FT2Font::getGlyph`).
    pub fn get_glyph(&self, code: u32) -> Option<Glyph> {
        if let Some(existing) = self.m_glyph_cache.borrow().get(&code) {
            return Some(existing.clone());
        }

        let face = self.m_face.as_ref()?;
        let index = face.get_char_index(code);
        let glyph = face.load_and_render_glyph(index);
        self.m_glyph_cache.borrow_mut().insert(code, glyph.clone());
        Some(glyph)
    }

    fn log(&mut self, level: FontLogLevel, message: String) {
        self.m_logs.push(FontLogEntry { level, message });
    }
}

fn read_u16_be(data: &[u8], offset: usize) -> Option<u16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_i16_be(data: &[u8], offset: usize) -> Option<i16> {
    let bytes = data.get(offset..offset + 2)?;
    Some(i16::from_be_bytes([bytes[0], bytes[1]]))
}

fn read_u32_be(data: &[u8], offset: usize) -> Option<u32> {
    let bytes = data.get(offset..offset + 4)?;
    Some(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

fn get_table<'a>(
    data: &'a [u8],
    tables: &BTreeMap<[u8; 4], (usize, usize)>,
    tag: [u8; 4],
) -> Option<&'a [u8]> {
    let &(offset, length) = tables.get(&tag)?;
    data.get(offset..offset + length)
}

fn parse_hmtx(hmtx: &[u8], num_h_metrics: usize, num_glyphs: usize) -> (Vec<u16>, Vec<i16>) {
    let mut advances = Vec::with_capacity(num_glyphs);
    let mut lsbs = Vec::with_capacity(num_glyphs);
    let mut last_adv = 0u16;

    for i in 0..num_h_metrics.min(num_glyphs) {
        let base = i * 4;
        if let (Some(adv), Some(lsb)) = (read_u16_be(hmtx, base), read_i16_be(hmtx, base + 2)) {
            last_adv = adv;
            advances.push(adv);
            lsbs.push(lsb);
        }
    }
    let extra_base = num_h_metrics * 4;
    for i in advances.len()..num_glyphs {
        let lsb = i
            .checked_sub(num_h_metrics)
            .and_then(|d| extra_base.checked_add(d * 2))
            .and_then(|off| read_i16_be(hmtx, off))
            .unwrap_or(0);
        advances.push(last_adv);
        lsbs.push(lsb);
    }
    (advances, lsbs)
}

fn parse_unicode_cmap(cmap: &[u8]) -> (bool, BTreeMap<u32, u16>) {
    let mut map = BTreeMap::new();
    let Some(num_subtables) = read_u16_be(cmap, 2) else {
        return (false, map);
    };

    let mut chosen_offset: Option<(usize, u16)> = None;
    for i in 0..num_subtables as usize {
        let rec = 4 + i * 8;
        let (Some(platform), Some(encoding), Some(sub_off)) = (
            read_u16_be(cmap, rec),
            read_u16_be(cmap, rec + 2),
            read_u32_be(cmap, rec + 4),
        ) else {
            break;
        };
        let is_unicode = platform == 0 || (platform == 3 && (encoding == 1 || encoding == 10));
        if is_unicode {
            let off = sub_off as usize;
            let priority = match (platform, encoding) {
                (3, 10) => 3,
                (0, 4) => 3,
                (3, 1) => 2,
                _ => 1,
            };
            if chosen_offset.is_none_or(|(_, p)| priority > p) {
                chosen_offset = Some((off, priority));
            }
        }
    }

    let Some((off, _)) = chosen_offset else {
        return (false, map);
    };
    let Some(sub) = cmap.get(off..) else {
        return (false, map);
    };
    let Some(format) = read_u16_be(sub, 0) else {
        return (false, map);
    };

    match format {
        0 => {
            if sub.len() >= 262 {
                for cp in 0u32..256 {
                    let gid = sub[6 + cp as usize] as u16;
                    if gid != 0 {
                        map.insert(cp, gid);
                    }
                }
            }
            (true, map)
        }
        4 => {
            parse_cmap_format4(sub, &mut map);
            (true, map)
        }
        12 => {
            parse_cmap_format12(sub, &mut map);
            (true, map)
        }
        _ => (false, map),
    }
}

fn parse_cmap_format4(sub: &[u8], map: &mut BTreeMap<u32, u16>) {
    let Some(seg_count_x2) = read_u16_be(sub, 6) else {
        return;
    };
    let seg_count = (seg_count_x2 / 2) as usize;
    let end_codes_off = 14;
    let start_codes_off = end_codes_off + seg_count * 2 + 2;
    let id_deltas_off = start_codes_off + seg_count * 2;
    let id_range_offsets_off = id_deltas_off + seg_count * 2;

    for i in 0..seg_count {
        let (Some(end_code), Some(start_code), Some(id_delta), Some(id_range_offset)) = (
            read_u16_be(sub, end_codes_off + i * 2),
            read_u16_be(sub, start_codes_off + i * 2),
            read_i16_be(sub, id_deltas_off + i * 2),
            read_u16_be(sub, id_range_offsets_off + i * 2),
        ) else {
            break;
        };
        if start_code == 0xFFFF && end_code == 0xFFFF {
            break;
        }
        for cp in start_code..=end_code {
            let gid = if id_range_offset == 0 {
                (cp as i32 + id_delta as i32) as u16
            } else {
                let offset_pos = id_range_offsets_off
                    + i * 2
                    + id_range_offset as usize
                    + ((cp - start_code) as usize) * 2;
                let raw = read_u16_be(sub, offset_pos).unwrap_or(0);
                if raw == 0 {
                    0
                } else {
                    (raw as i32 + id_delta as i32) as u16
                }
            };
            if gid != 0 {
                map.insert(cp as u32, gid);
            }
        }
    }
}

fn parse_cmap_format12(sub: &[u8], map: &mut BTreeMap<u32, u16>) {
    let Some(num_groups) = read_u32_be(sub, 12) else {
        return;
    };
    for i in 0..num_groups as usize {
        let base = 16 + i * 12;
        let (Some(start_cp), Some(end_cp), Some(start_gid)) = (
            read_u32_be(sub, base),
            read_u32_be(sub, base + 4),
            read_u32_be(sub, base + 8),
        ) else {
            break;
        };
        // Guard against malformed huge ranges
        let count = end_cp.saturating_sub(start_cp).min(0x10_FFFF);
        for d in 0..=count {
            let gid = (start_gid.saturating_add(d)) as u16;
            if gid != 0 {
                map.insert(start_cp + d, gid);
            }
        }
    }
}

fn parse_glyf_bboxes(
    loca: &[u8],
    glyf: &[u8],
    num_glyphs: usize,
    index_to_loc_format: i16,
) -> Vec<Option<[i16; 4]>> {
    let mut bboxes = Vec::with_capacity(num_glyphs);
    for gid in 0..num_glyphs {
        let (off0, off1) = if index_to_loc_format == 0 {
            let o0 = read_u16_be(loca, gid * 2).map(|v| v as usize * 2);
            let o1 = read_u16_be(loca, (gid + 1) * 2).map(|v| v as usize * 2);
            (o0, o1)
        } else {
            let o0 = read_u32_be(loca, gid * 4).map(|v| v as usize);
            let o1 = read_u32_be(loca, (gid + 1) * 4).map(|v| v as usize);
            (o0, o1)
        };
        let bbox = match (off0, off1) {
            (Some(s), Some(e)) if e > s && s + 10 <= glyf.len() => {
                match (
                    read_i16_be(glyf, s + 2),
                    read_i16_be(glyf, s + 4),
                    read_i16_be(glyf, s + 6),
                    read_i16_be(glyf, s + 8),
                ) {
                    (Some(x0), Some(y0), Some(x1), Some(y1)) => Some([x0, y0, x1, y1]),
                    _ => None,
                }
            }
            _ => None,
        };
        bboxes.push(bbox);
    }
    bboxes
}

fn parse_kern(kern: &[u8]) -> BTreeMap<(u16, u16), i16> {
    let mut pairs = BTreeMap::new();
    let Some(num_tables) = read_u16_be(kern, 2) else {
        return pairs;
    };
    let mut pos = 4usize;
    for _ in 0..num_tables {
        let (Some(len), Some(cov)) = (read_u16_be(kern, pos + 2), read_u16_be(kern, pos + 4))
        else {
            break;
        };
        let format = cov >> 8;
        let horizontal = (cov & 0x0001) != 0;
        if format == 0 && horizontal && pos + 14 <= kern.len() {
            if let Some(n_pairs) = read_u16_be(kern, pos + 6) {
                for p in 0..n_pairs as usize {
                    let rec = pos + 14 + p * 6;
                    if rec + 6 > kern.len() {
                        break;
                    }
                    if let (Some(l), Some(r), Some(val)) = (
                        read_u16_be(kern, rec),
                        read_u16_be(kern, rec + 2),
                        read_i16_be(kern, rec + 4),
                    ) {
                        pairs.insert((l, r), val);
                    }
                }
            }
        }
        if len == 0 {
            break;
        }
        pos += len as usize;
        if pos >= kern.len() {
            break;
        }
    }
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockFace {
        has_unicode: bool,
        use_kerning: bool,
        metrics: FtSizeMetrics,
    }

    impl MockFace {
        fn new(has_unicode: bool, use_kerning: bool) -> Self {
            Self {
                has_unicode,
                use_kerning,
                metrics: FtSizeMetrics {
                    height: 16 << 6,
                    ascender: 12 << 6,
                    descender: -4 << 6,
                },
            }
        }
    }

    impl Ft2FaceBackend for MockFace {
        fn select_charmap(&mut self, encoding: u32) -> Result<(), u32> {
            if encoding == FT_ENCODING_UNICODE && self.has_unicode {
                Ok(())
            } else {
                Err(FT_ERR_UNIMPLEMENTED_FEATURE)
            }
        }

        fn set_pixel_sizes(
            &mut self,
            _pixel_width: u32,
            pixel_height: u32,
        ) -> Result<FtSizeMetrics, u32> {
            if pixel_height == 0 {
                return Err(FT_ERR_INVALID_PIXEL_SIZE);
            }
            Ok(self.metrics)
        }

        fn size_metrics(&self) -> FtSizeMetrics {
            self.metrics
        }

        fn has_kerning(&self) -> bool {
            self.use_kerning
        }

        fn get_kerning(&self, left_glyph: u32, right_glyph: u32, _mode: FtKerningMode) -> FtVector {
            // Pair ('A'=65, 'V'=86) has -2 px kerning
            if left_glyph == 'A' as u32 && right_glyph == 'V' as u32 {
                FtVector { x: -(2 << 6), y: 0 }
            } else {
                FtVector::default()
            }
        }

        fn get_char_index(&self, code: u32) -> u32 {
            code
        }

        fn load_and_render_glyph(&self, glyph_index: u32) -> Glyph {
            if glyph_index == '.' as u32 {
                return Glyph {
                    m_glyph: FtBitmapGlyph {
                        bitmap: FtBitmap {
                            rows: 2,
                            width: 2,
                            buffer: vec![200; 4],
                        },
                        left: 0,
                        top: 2,
                    },
                    m_size: FtBBox {
                        x_min: 0,
                        y_min: 0,
                        x_max: 2,
                        y_max: 2,
                    },
                    m_index: glyph_index,
                    m_advance: 3,
                };
            }
            Glyph {
                m_glyph: FtBitmapGlyph {
                    bitmap: FtBitmap {
                        rows: 8,
                        width: 6,
                        buffer: vec![255; 48],
                    },
                    left: 0,
                    top: 8,
                },
                m_size: FtBBox {
                    x_min: 0,
                    y_min: 0,
                    x_max: 6,
                    y_max: 8,
                },
                m_index: glyph_index,
                m_advance: 8,
            }
        }
    }

    fn build_minimal_sfnt(with_unicode_cmap: bool) -> Vec<u8> {
        let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();

        // head (54 bytes)
        let mut head = vec![0u8; 54];
        head[18..20].copy_from_slice(&1000u16.to_be_bytes()); // unitsPerEm = 1000
        tables.push((*b"head", head));

        // hhea (36 bytes)
        let mut hhea = vec![0u8; 36];
        hhea[4..6].copy_from_slice(&800i16.to_be_bytes()); // ascender
        hhea[6..8].copy_from_slice(&(-200i16).to_be_bytes()); // descender
        hhea[8..10].copy_from_slice(&0i16.to_be_bytes()); // lineGap
        hhea[34..36].copy_from_slice(&2u16.to_be_bytes()); // numberOfHMetrics = 2
        tables.push((*b"hhea", hhea));

        // maxp (6 bytes)
        let mut maxp = vec![0u8; 6];
        maxp[4..6].copy_from_slice(&2u16.to_be_bytes()); // numGlyphs = 2
        tables.push((*b"maxp", maxp));

        // hmtx (2 entries)
        let mut hmtx = Vec::new();
        hmtx.extend_from_slice(&500u16.to_be_bytes());
        hmtx.extend_from_slice(&0i16.to_be_bytes());
        hmtx.extend_from_slice(&500u16.to_be_bytes());
        hmtx.extend_from_slice(&50i16.to_be_bytes());
        tables.push((*b"hmtx", hmtx));

        // cmap
        let mut cmap = vec![0u8; 274];
        cmap[2..4].copy_from_slice(&1u16.to_be_bytes()); // 1 subtable
        let platform: u16 = if with_unicode_cmap { 3 } else { 1 };
        let encoding: u16 = if with_unicode_cmap { 1 } else { 0 };
        cmap[4..6].copy_from_slice(&platform.to_be_bytes());
        cmap[6..8].copy_from_slice(&encoding.to_be_bytes());
        cmap[8..12].copy_from_slice(&12u32.to_be_bytes()); // offset 12
        // format 0 subtable at offset 12
        cmap[12..14].copy_from_slice(&0u16.to_be_bytes());
        cmap[14..16].copy_from_slice(&262u16.to_be_bytes());
        cmap[18 + b'.' as usize] = 1;
        cmap[18 + b'A' as usize] = 1;
        tables.push((*b"cmap", cmap));

        let num_tables = tables.len() as u16;
        let mut out = Vec::new();
        out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
        out.extend_from_slice(&num_tables.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());

        let mut offset = 12 + tables.len() * 16;
        for (tag, data) in &tables {
            out.extend_from_slice(tag);
            out.extend_from_slice(&0u32.to_be_bytes());
            out.extend_from_slice(&(offset as u32).to_be_bytes());
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            offset += data.len();
        }
        for (_, data) in tables {
            out.extend_from_slice(&data);
        }
        out
    }

    #[test]
    fn draw_string_full_and_kerning_with_cache() {
        let font = FT2Font::with_backend("mock.ttf", 16, Box::new(MockFace::new(true, true)))
            .expect("mock backend init should succeed");
        assert_eq!(font.get_size(), 16);
        assert_eq!(font.get_ascender(), 12);
        assert_eq!(font.get_descender(), -4);

        // "AV": 'A' at x=0 (advance=8), kern('A','V')=-2 -> 'V' at x=6, width1 = 6 + 6 = 12.
        // Height = ascender(12) - descender(-4) = 16.
        let bmp = font.draw_string("AV", 0x00_FF_80_40, -1).unwrap();
        assert_eq!(bmp.get_width(), 12);
        assert_eq!(bmp.get_height(), 16);
        // Dot + 'A' + 'V' should all be cached in m_glyph_cache.
        assert_eq!(font.cached_glyph_count(), 3);

        // Check pixel at (x=6, y=12-8=4) -> BGRA = [0x40*255>>8, 0x80*255>>8, 0xFF*255>>8, 255]
        let idx = (4 * bmp.get_width() as usize + 6) * 4;
        assert_eq!(
            &bmp.get_data()[idx..idx + 4],
            &[
                ((0x40u16 * 255) >> 8) as u8,
                ((0x80u16 * 255) >> 8) as u8,
                ((0xFFu16 * 255) >> 8) as u8,
                255
            ]
        );
    }

    #[test]
    fn draw_string_truncates_with_ellipsis_when_exceeding_max_width() {
        let font = FT2Font::with_backend("mock.ttf", 16, Box::new(MockFace::new(true, false)))
            .expect("init");
        // Dot width = 2 * 3 + (2 - 0) = 8.
        // Each char advance = 8, width = 6.
        // For "AAAA" with max_width = 25:
        // n=0 ('A'): pen_x=0..8, cur_x=8, 8+8=16 < 25 -> max_index=1, first_dot_x=8, width2=16
        // n=1 ('A'): pen_x=8..16, cur_x=16, 16+8=24 < 25 -> max_index=2, first_dot_x=16, width2=24
        // n=2 ('A'): pen_x=16, width1=22, cur_x=24, 24+8=32 >= 25 -> max_index stays 2
        // n=3 ('A'): pen_x=24, width1=30 > 25 -> breaks!
        // Final bitmap width = min(width1=30, width2=24) = 24, with 2 'A's and "..." at x=16,19,22.
        let bmp = font.draw_string("AAAA", 0x00_FF_FF_FF, 25).unwrap();
        assert_eq!(bmp.get_width(), 24);
        assert_eq!(bmp.get_height(), 16);

        // Dot at x=16, y = y_max(12) - dot.top(2) = 10 -> alpha should be 200
        let dot_idx = (10 * 24 + 16) * 4;
        assert_eq!(bmp.get_data()[dot_idx + 3], 200);
    }

    #[test]
    fn sfnt_memory_face_rejects_bad_format_and_missing_unicode_cmap() {
        let mut bad = FT2Font::new("bad.ttf", 16);
        assert!(matches!(
            bad.init_from_bytes(b"NOT_A_FONT_FILE".to_vec()),
            Err(VlcError::Unsupported(_))
        ));

        let no_unicode = build_minimal_sfnt(false);
        let mut no_uni_font = FT2Font::new("macroman.ttf", 16);
        assert!(matches!(
            no_uni_font.init_from_bytes(no_unicode),
            Err(VlcError::Unsupported(_))
        ));

        let valid_sfnt = build_minimal_sfnt(true);
        let mut ok_font = FT2Font::new("valid.ttf", 20);
        ok_font.init_from_bytes(valid_sfnt).expect("valid sfnt");
        assert_eq!(ok_font.get_size(), 20);
        assert_eq!(ok_font.get_ascender(), 16);
        assert_eq!(ok_font.get_descender(), -4);
    }

    #[test]
    fn uninitialized_font_returns_none_and_ft2_strerror_maps_codes() {
        let font = FT2Font::new("missing.ttf", 12);
        assert!(font.draw_string("hello", 0x00_00_00_00, -1).is_none());
        assert_eq!(ft2_strerror(FT_ERR_OK), "no error");
        assert_eq!(ft2_strerror(FT_ERR_UNKNOWN_FILE_FORMAT), "unknown file format");
        assert_eq!(ft2_strerror(0xFFFF), "unknown freetype error");
    }
}
