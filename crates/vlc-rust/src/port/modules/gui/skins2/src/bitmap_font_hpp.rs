//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/bitmap_font.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/bitmap_font.hpp` (with glyph-table & rendering
//!   contracts from `modules/gui/skins2/src/bitmap_font.cpp`)
//! - Copyright (C) 2004 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use std::fmt;

use crate::prelude::*;

/// Number of single-byte glyph slots in [`BitmapFont`]'s lookup table (`m_table[256]`).
pub const BITMAP_FONT_TABLE_SIZE: usize = 256;

/// Bytes per pixel in [`GenericBitmap`] buffers (`B, G, R, A`).
pub const BITMAP_BPP: usize = 4;

/// Description of a single glyph cell inside a bitmap font atlas (`Glyph_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Glyph {
    /// Horizontal offset in pixels inside the source bitmap (`-1` if undefined).
    pub x_pos: i32,
    /// Vertical offset in pixels inside the source bitmap.
    pub y_pos: i32,
}

impl Default for Glyph {
    fn default() -> Self {
        Self {
            x_pos: -1,
            y_pos: 0,
        }
    }
}

impl Glyph {
    /// Creates an undefined glyph (`x_pos = -1, y_pos = 0`).
    pub const fn new() -> Self {
        Self {
            x_pos: -1,
            y_pos: 0,
        }
    }

    /// Creates a glyph located at `(x_pos, y_pos)` in the font atlas.
    pub const fn at(x_pos: i32, y_pos: i32) -> Self {
        Self { x_pos, y_pos }
    }

    /// Returns `true` when this glyph slot maps to a valid region in the atlas.
    pub const fn is_valid(self) -> bool {
        self.x_pos != -1
    }
}

/// Generic interface for skins2 bitmaps (`GenericBitmap`).
///
/// Pixel data is stored in linear `B, G, R, A` order (4 bytes per pixel).
pub trait GenericBitmap {
    /// Width of the bitmap in pixels.
    fn get_width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn get_height(&self) -> i32;

    /// Linear pixel buffer in `B, G, R, A` byte order.
    fn get_data(&self) -> &[u8];

    /// Number of animation frames in the bitmap (defaults to `1`).
    fn get_nb_frames(&self) -> i32 {
        1
    }

    /// Frame rate in frames per second for animated bitmaps (defaults to `0`).
    fn get_frame_rate(&self) -> i32 {
        0
    }

    /// Loop count for animated bitmaps (defaults to `0`).
    fn get_nb_loops(&self) -> i32 {
        0
    }
}

/// Basic in-memory BGRA bitmap implementation (`BitmapImpl`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct BitmapImpl {
    width: i32,
    height: i32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    data: Vec<u8>,
}

impl BitmapImpl {
    /// Creates a zero-initialized BGRA bitmap of `width` x `height` pixels.
    ///
    /// Negative dimensions are clamped to `0`.
    pub fn new(width: i32, height: i32) -> Self {
        Self::with_animation(width, height, 1, 0, 0)
    }

    /// Creates a zero-initialized BGRA bitmap with explicit animation metadata.
    pub fn with_animation(
        width: i32,
        height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    ) -> Self {
        let w = width.max(0);
        let h = height.max(0);
        let byte_len = (w as usize)
            .saturating_mul(h as usize)
            .saturating_mul(BITMAP_BPP);
        Self {
            width: w,
            height: h,
            nb_frames,
            frame_rate,
            nb_loops,
            data: vec![0u8; byte_len],
        }
    }

    /// Fallible constructor validating non-negative dimensions and buffer size.
    pub fn try_new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid bitmap dimensions {width}x{height}"
            )));
        }
        let pixels = (width as usize)
            .checked_mul(height as usize)
            .and_then(|p| p.checked_mul(BITMAP_BPP))
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data: vec![0u8; pixels],
        })
    }

    /// Returns a mutable slice to the underlying BGRA pixel buffer.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Copies a `(width x height)` rectangle from `source` at `(x_src, y_src)`
    /// into `self` at `(x_dest, y_dest)`.
    ///
    /// Returns `false` if any source or destination rectangle lies out of bounds.
    pub fn draw_bitmap(
        &mut self,
        source: &dyn GenericBitmap,
        x_src: i32,
        y_src: i32,
        x_dest: i32,
        y_dest: i32,
        width: i32,
        height: i32,
    ) -> bool {
        if width < 0 || height < 0 {
            return false;
        }
        if width == 0 || height == 0 {
            return true;
        }

        let src_w = source.get_width();
        let src_h = source.get_height();
        if x_src < 0
            || y_src < 0
            || x_dest < 0
            || y_dest < 0
            || x_src.checked_add(width).is_none_or(|end| end > src_w)
            || y_src.checked_add(height).is_none_or(|end| end > src_h)
            || x_dest.checked_add(width).is_none_or(|end| end > self.width)
            || y_dest.checked_add(height).is_none_or(|end| end > self.height)
        {
            return false;
        }

        let src_data = source.get_data();
        let row_bytes = (width as usize).saturating_mul(BITMAP_BPP);
        let src_stride = (src_w as usize).saturating_mul(BITMAP_BPP);
        let dst_stride = (self.width as usize).saturating_mul(BITMAP_BPP);

        let Some(required_src_len) = (src_h as usize).checked_mul(src_stride) else {
            return false;
        };
        if src_data.len() < required_src_len {
            return false;
        }

        for row in 0..(height as usize) {
            let sy = (y_src as usize) + row;
            let dy = (y_dest as usize) + row;
            let src_start = sy * src_stride + (x_src as usize) * BITMAP_BPP;
            let dst_start = dy * dst_stride + (x_dest as usize) * BITMAP_BPP;
            let src_end = src_start + row_bytes;
            let dst_end = dst_start + row_bytes;
            self.data[dst_start..dst_end].copy_from_slice(&src_data[src_start..src_end]);
        }

        true
    }
}

impl GenericBitmap for BitmapImpl {
    fn get_width(&self) -> i32 {
        self.width
    }

    fn get_height(&self) -> i32 {
        self.height
    }

    fn get_data(&self) -> &[u8] {
        &self.data
    }

    fn get_nb_frames(&self) -> i32 {
        self.nb_frames
    }

    fn get_frame_rate(&self) -> i32 {
        self.frame_rate
    }

    fn get_nb_loops(&self) -> i32 {
        self.nb_loops
    }
}

/// Base interface for skins2 fonts (`GenericFont`).
pub trait GenericFont {
    /// Initializes the font, returning `true` on success.
    fn init(&mut self) -> bool;

    /// Renders `text` into a newly allocated bitmap.
    ///
    /// If `max_width != -1`, implementations may truncate text with `'...'`.
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> BitmapImpl;

    /// Returns the font height / size in pixels.
    fn get_size(&self) -> i32;
}

/// Bitmap-atlas font handler (`BitmapFont` from `bitmap_font.hpp`).
pub struct BitmapFont<'a> {
    /// Source glyph atlas bitmap (`m_rBitmap`).
    bitmap: &'a dyn GenericBitmap,
    /// Glyph width in pixels (`m_width`).
    width: i32,
    /// Glyph height in pixels (`m_height`).
    height: i32,
    /// Horizontal advance between two valid glyphs (`m_advance`).
    advance: i32,
    /// Horizontal advance for non-displayable characters (`m_skip`).
    skip: i32,
    /// 256-entry character lookup table (`m_table[256]`).
    table: [Glyph; BITMAP_FONT_TABLE_SIZE],
}

impl<'a> fmt::Debug for BitmapFont<'a> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BitmapFont")
            .field("bitmap_width", &self.bitmap.get_width())
            .field("bitmap_height", &self.bitmap.get_height())
            .field("width", &self.width)
            .field("height", &self.height)
            .field("advance", &self.advance)
            .field("skip", &self.skip)
            .finish()
    }
}

impl<'a> BitmapFont<'a> {
    /// Constructs a new [`BitmapFont`] for the given `bitmap` atlas and `font_type`
    /// (`"digits"` or `"text"`).
    pub fn new(bitmap: &'a dyn GenericBitmap, font_type: &str) -> Self {
        let mut table = [Glyph::new(); BITMAP_FONT_TABLE_SIZE];
        let mut width = 0;
        let mut height = 0;
        let mut advance = 0;
        let mut skip = 0;

        if font_type == "digits" {
            width = 9;
            height = 13;
            advance = 12;
            skip = 6;
            for i in 0..=9 {
                table[(b'0' + i) as usize].x_pos = (i as i32) * width;
            }
            table[b' ' as usize].x_pos = 10 * width;
            table[b'-' as usize].x_pos = 11 * width;
        } else if font_type == "text" {
            width = 5;
            height = 6;
            advance = 5;
            skip = 5;
            for i in 0..26 {
                let x = (i as i32) * width;
                table[(b'A' + i) as usize].x_pos = x;
                table[(b'a' + i) as usize].x_pos = x;
            }
            table[b'"' as usize].x_pos = 26 * width;
            table[b'@' as usize].x_pos = 27 * width;
            table[b' ' as usize].x_pos = 29 * width;
            for i in 0..=9 {
                let idx = (b'0' + i) as usize;
                table[idx].x_pos = (i as i32) * width;
                table[idx].y_pos = height;
            }
            const SPECIAL_CHARS: [u8; 20] = [
                b'.', b':', b'(', b')', b'-', b'\'', b'!', b'_', b'+', b'\\', b'/', b'[', b']',
                b'^', b'&', b'%', b',', b'=', b'$', b'#',
            ];
            // Matches upstream `for( i = 0; i < 19; i++ )`.
            for (i, &ch) in SPECIAL_CHARS[..19].iter().enumerate() {
                let idx = ch as usize;
                table[idx].x_pos = (11 + i as i32) * width;
                table[idx].y_pos = height;
            }
            table[b'?' as usize].x_pos = 4 * width;
            table[b'*' as usize].x_pos = 5 * width;
            table[b'?' as usize].y_pos = 2 * height;
            table[b'*' as usize].y_pos = 2 * height;
        }

        Self {
            bitmap,
            width,
            height,
            advance,
            skip,
            table,
        }
    }

    /// Fallible constructor that rejects unknown `font_type` names.
    pub fn try_new(bitmap: &'a dyn GenericBitmap, font_type: &str) -> VlcResult<Self> {
        match font_type {
            "digits" | "text" => Ok(Self::new(bitmap, font_type)),
            other => Err(VlcError::Unsupported(format!(
                "unsupported bitmap font type: {other}"
            ))),
        }
    }

    /// Returns the single-glyph width in pixels.
    pub const fn glyph_width(&self) -> i32 {
        self.width
    }

    /// Returns the single-glyph height in pixels.
    pub const fn glyph_height(&self) -> i32 {
        self.height
    }

    /// Returns the horizontal advance for displayable characters.
    pub const fn advance(&self) -> i32 {
        self.advance
    }

    /// Returns the horizontal advance for non-displayable characters.
    pub const fn skip(&self) -> i32 {
        self.skip
    }

    /// Looks up the glyph slot for Unicode scalar value `ch`.
    pub fn glyph_for(&self, ch: char) -> Option<Glyph> {
        let code = ch as u32;
        if (code as usize) < BITMAP_FONT_TABLE_SIZE {
            let glyph = self.table[code as usize];
            if glyph.is_valid() {
                return Some(glyph);
            }
        }
        None
    }

    /// Computes the total rendered width in pixels for `text`.
    pub fn measure_width(&self, text: &str) -> i32 {
        let mut total = 0i32;
        for ch in text.chars() {
            if self.glyph_for(ch).is_some() {
                total = total.saturating_add(self.advance);
            } else {
                total = total.saturating_add(self.skip);
            }
        }
        total
    }

    /// Returns a read-only view of the 256-entry glyph table.
    pub const fn table(&self) -> &[Glyph; BITMAP_FONT_TABLE_SIZE] {
        &self.table
    }
}

impl<'a> GenericFont for BitmapFont<'a> {
    fn init(&mut self) -> bool {
        true
    }

    fn draw_string(&self, text: &str, _color: u32, _max_width: i32) -> BitmapImpl {
        let total_width = self.measure_width(text);
        let mut out = BitmapImpl::new(total_width, self.height);
        let mut x_dest = 0i32;

        for ch in text.chars() {
            if let Some(glyph) = self.glyph_for(ch) {
                let _ = out.draw_bitmap(
                    self.bitmap,
                    glyph.x_pos,
                    glyph.y_pos,
                    x_dest,
                    0,
                    self.width,
                    self.height,
                );
                x_dest = x_dest.saturating_add(self.advance);
            } else {
                x_dest = x_dest.saturating_add(self.skip);
            }
        }

        out
    }

    fn get_size(&self) -> i32 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digits_font_table_and_metrics() {
        let atlas = BitmapImpl::new(108, 13);
        let mut font = BitmapFont::new(&atlas, "digits");
        assert!(font.init());
        assert_eq!(font.get_size(), 13);
        assert_eq!(font.glyph_width(), 9);
        assert_eq!(font.advance(), 12);
        assert_eq!(font.skip(), 6);

        assert_eq!(font.glyph_for('0'), Some(Glyph::at(0, 0)));
        assert_eq!(font.glyph_for('9'), Some(Glyph::at(81, 0)));
        assert_eq!(font.glyph_for(' '), Some(Glyph::at(90, 0)));
        assert_eq!(font.glyph_for('-'), Some(Glyph::at(99, 0)));
        assert_eq!(font.glyph_for('A'), None);
        // "12:34" -> 4 valid digits (4 * 12) + 1 skipped ':' (6) = 54 px.
        assert_eq!(font.measure_width("12:34"), 54);
    }

    #[test]
    fn text_font_case_folding_and_special_glyphs() {
        let atlas = BitmapImpl::new(150, 18);
        let font = BitmapFont::new(&atlas, "text");
        assert_eq!(font.get_size(), 6);
        assert_eq!(font.glyph_width(), 5);
        assert_eq!(font.glyph_for('a'), font.glyph_for('A'));
        assert_eq!(font.glyph_for('z'), Some(Glyph::at(25 * 5, 0)));
        assert_eq!(font.glyph_for('0'), Some(Glyph::at(0, 6)));
        assert_eq!(font.glyph_for('.'), Some(Glyph::at(11 * 5, 6)));
        assert_eq!(font.glyph_for('?'), Some(Glyph::at(20, 12)));
        assert_eq!(font.glyph_for('*'), Some(Glyph::at(25, 12)));
        assert_eq!(font.glyph_for('#'), None);
    }

    #[test]
    fn draw_string_blits_glyph_pixels_accurately() {
        // Atlas for "digits": 12 slots * 9px wide = 108px, 13px tall.
        let mut atlas = BitmapImpl::new(108, 13);
        let stride = 108 * BITMAP_BPP;
        // Paint top-left pixel of '1' (x = 9, y = 0) with BGRA [10, 20, 30, 255].
        let one_offset = 9 * BITMAP_BPP;
        atlas.get_data_mut()[one_offset..one_offset + 4].copy_from_slice(&[10, 20, 30, 255]);
        // Paint bottom-right pixel of '-' (x = 99 + 8 = 107, y = 12) with BGRA [40, 50, 60, 255].
        let dash_offset = 12 * stride + 107 * BITMAP_BPP;
        atlas.get_data_mut()[dash_offset..dash_offset + 4].copy_from_slice(&[40, 50, 60, 255]);

        let font = BitmapFont::new(&atlas, "digits");
        // Render "1X-": '1' at x=0..9 (adv 12), 'X' skipped (adv 6 -> x=18), '-' at x=18..27 (adv 12 -> total 30).
        let rendered = font.draw_string("1X-", 0xFFFF_FFFF, -1);
        assert_eq!(rendered.get_width(), 30);
        assert_eq!(rendered.get_height(), 13);

        // Check '1' top-left pixel at dest x=0, y=0.
        assert_eq!(&rendered.get_data()[0..4], &[10, 20, 30, 255]);
        // Check '-' bottom-right pixel at dest x=18 + 8 = 26, y=12.
        let out_stride = 30 * BITMAP_BPP;
        let out_dash = 12 * out_stride + 26 * BITMAP_BPP;
        assert_eq!(&rendered.get_data()[out_dash..out_dash + 4], &[40, 50, 60, 255]);
    }

    #[test]
    fn try_new_and_draw_bitmap_bounds_validation() {
        let atlas = BitmapImpl::new(10, 10);
        assert!(matches!(
            BitmapFont::try_new(&atlas, "unknown"),
            Err(VlcError::Unsupported(_))
        ));
        assert!(matches!(
            BitmapImpl::try_new(-1, 5),
            Err(VlcError::InvalidArg(_))
        ));

        let mut dst = BitmapImpl::new(4, 4);
        assert!(!dst.draw_bitmap(&atlas, 8, 0, 0, 0, 4, 4));
        assert!(!dst.draw_bitmap(&atlas, 0, 0, 2, 0, 4, 4));
        assert!(dst.draw_bitmap(&atlas, 0, 0, 0, 0, 0, 0));
    }
}
