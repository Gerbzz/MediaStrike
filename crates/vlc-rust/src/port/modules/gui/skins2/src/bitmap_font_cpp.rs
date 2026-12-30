//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/bitmap_font.cpp`
//! (and matching declarations from `modules/gui/skins2/src/bitmap_font.hpp`).
//!
//! Copyright (C) 2004 the VideoLAN team
//! Authors: Cyril Deguet <asmax@via.ecp.fr>
//!
//! Licensed under the GNU General Public License as published by the Free Software
//! Foundation; either version 2 of the License, or (at your option) any later
//! version (GPL-2.0-or-later / compatible with LGPL-2.1-or-later).

use crate::prelude::*;

/// Special punctuation glyphs from `BitmapFont::BitmapFont` (`rType == "text"`).
///
/// Note: upstream declares 20 entries (ending with `'#'`), and its loop
/// iterates `i < 19`, mapping `.` through `$` across columns `11..=29` on row 1.
const TEXT_SPECIAL_CHARS: [u8; 20] = [
    b'.', b':', b'(', b')', b'-', b'\'', b'!', b'_', b'+', b'\\', b'/', b'[', b']', b'^', b'&',
    b'%', b',', b'=', b'$', b'#',
];

/// Abstract 32-bit BGRA bitmap surface matching `GenericBitmap`.
pub trait GenericBitmap {
    /// Width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Linear pixel buffer in B, G, R, A byte order (4 bytes per pixel).
    fn data(&self) -> &[u8];

    /// Number of animation frames (defaults to `1`).
    fn nb_frames(&self) -> i32 {
        1
    }

    /// Animation frame rate in frames per second (defaults to `0`).
    fn frame_rate(&self) -> i32 {
        0
    }

    /// Number of animation loops (defaults to `0`).
    fn nb_loops(&self) -> i32 {
        0
    }
}

/// Owned 32-bit BGRA bitmap buffer matching `BitmapImpl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapBuffer {
    width: i32,
    height: i32,
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Creates a zero-initialized BGRA bitmap of `width` x `height` pixels.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        Self::with_animation(width, height, 1, 0, 0)
    }

    /// Creates a zero-initialized BGRA bitmap with explicit animation metadata.
    pub fn with_animation(
        width: i32,
        height: i32,
        nb_frames: i32,
        frame_rate: i32,
        nb_loops: i32,
    ) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let byte_len = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;

        Ok(Self {
            width,
            height,
            nb_frames,
            frame_rate,
            nb_loops,
            data: vec![0u8; byte_len],
        })
    }

    /// Wraps an existing BGRA pixel buffer after validating its byte length.
    pub fn from_bgra(width: i32, height: i32, data: Vec<u8>) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(format!(
                "bitmap dimensions must be non-negative: {width}x{height}"
            )));
        }
        let expected = (width as usize)
            .checked_mul(height as usize)
            .and_then(|px| px.checked_mul(4))
            .ok_or(VlcError::NoMem)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "expected {expected} BGRA bytes for {width}x{height}, got {}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
            data,
        })
    }

    /// Mutable access to the underlying BGRA pixel buffer.
    pub fn data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Consumes the buffer and returns the raw BGRA bytes.
    pub fn into_bytes(self) -> Vec<u8> {
        self.data
    }

    /// Copies a rectangular region from `source` onto `self`, matching `BitmapImpl::drawBitmap`.
    ///
    /// Returns `false` if either the source or destination rectangle is out of bounds.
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
        if width < 0 || height < 0 || x_src < 0 || y_src < 0 || x_dest < 0 || y_dest < 0 {
            return false;
        }
        let src_w = source.width();
        let src_h = source.height();
        if src_w < 0 || src_h < 0 {
            return false;
        }
        let Some(src_x_end) = x_src.checked_add(width) else {
            return false;
        };
        let Some(src_y_end) = y_src.checked_add(height) else {
            return false;
        };
        if src_x_end > src_w || src_y_end > src_h {
            return false;
        }

        let Some(dst_x_end) = x_dest.checked_add(width) else {
            return false;
        };
        let Some(dst_y_end) = y_dest.checked_add(height) else {
            return false;
        };
        if dst_x_end > self.width || dst_y_end > self.height {
            return false;
        }

        let src_data = source.data();
        let Some(src_expected) = (src_w as usize)
            .checked_mul(src_h as usize)
            .and_then(|px| px.checked_mul(4))
        else {
            return false;
        };
        if src_data.len() < src_expected {
            return false;
        }

        let row_bytes = (width as usize) * 4;
        let src_stride = (src_w as usize) * 4;
        let dst_stride = (self.width as usize) * 4;
        let x_src_bytes = (x_src as usize) * 4;
        let x_dst_bytes = (x_dest as usize) * 4;

        for y in 0..(height as usize) {
            let src_start = (y_src as usize + y) * src_stride + x_src_bytes;
            let dst_start = (y_dest as usize + y) * dst_stride + x_dst_bytes;
            self.data[dst_start..dst_start + row_bytes]
                .copy_from_slice(&src_data[src_start..src_start + row_bytes]);
        }

        true
    }
}

impl GenericBitmap for BitmapBuffer {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> &[u8] {
        &self.data
    }

    fn nb_frames(&self) -> i32 {
        self.nb_frames
    }

    fn frame_rate(&self) -> i32 {
        self.frame_rate
    }

    fn nb_loops(&self) -> i32 {
        self.nb_loops
    }
}

/// Abstract font rendering interface matching `GenericFont`.
pub trait GenericFont {
    /// Initializes the font (returns `true` on success).
    fn init(&mut self) -> bool;

    /// Renders `text` into a newly allocated bitmap.
    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> VlcResult<BitmapBuffer>;

    /// Returns the font size in pixels.
    fn size(&self) -> i32;
}

/// Glyph coordinates within a `BitmapFont` sprite sheet (`BitmapFont::Glyph_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Glyph {
    /// X offset in the source bitmap (`-1` means unmapped / non-displayable).
    pub x_pos: i32,
    /// Y offset in the source bitmap.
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

/// Recognized bitmap font layout types in `BitmapFont::BitmapFont`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum BitmapFontKind {
    Digits,
    Text,
    Unknown,
}

impl BitmapFontKind {
    /// Parses the upstream `rType` string (`"digits"`, `"text"`, or unknown).
    pub fn from_type_str(font_type: &str) -> Self {
        match font_type {
            "digits" => Self::Digits,
            "text" => Self::Text,
            _ => Self::Unknown,
        }
    }
}

/// Fixed-cell bitmap font renderer matching `BitmapFont`.
#[derive(Debug, Clone)]
pub struct BitmapFont<B = BitmapBuffer> {
    bitmap: B,
    width: i32,
    height: i32,
    advance: i32,
    skip: i32,
    table: [Glyph; 256],
}

impl<B> BitmapFont<B> {
    /// Constructs a `BitmapFont` from a sprite-sheet bitmap and font type string
    /// (`"digits"` or `"text"`).
    pub fn new(bitmap: B, font_type: &str) -> Self {
        let mut width = 0;
        let mut height = 0;
        let mut advance = 0;
        let mut skip = 0;
        let mut table = [Glyph::default(); 256];

        match font_type {
            "digits" => {
                width = 9;
                height = 13;
                advance = 12;
                skip = 6;
                for i in 0..=9 {
                    table[b'0' as usize + i].x_pos = (i as i32) * width;
                }
                table[b' ' as usize].x_pos = 10 * width;
                table[b'-' as usize].x_pos = 11 * width;
            }
            "text" => {
                width = 5;
                height = 6;
                advance = 5;
                skip = 5;
                for i in 0..26 {
                    let x = (i as i32) * width;
                    table[b'A' as usize + i].x_pos = x;
                    table[b'a' as usize + i].x_pos = x;
                }
                table[b'"' as usize].x_pos = 26 * width;
                table[b'@' as usize].x_pos = 27 * width;
                table[b' ' as usize].x_pos = 29 * width;
                for i in 0..=9 {
                    table[b'0' as usize + i].x_pos = (i as i32) * width;
                    table[b'0' as usize + i].y_pos = height;
                }
                for (i, &ch) in TEXT_SPECIAL_CHARS[..19].iter().enumerate() {
                    table[ch as usize].x_pos = (11 + i as i32) * width;
                    table[ch as usize].y_pos = height;
                }
                table[b'?' as usize].x_pos = 4 * width;
                table[b'*' as usize].x_pos = 5 * width;
                table[b'?' as usize].y_pos = 2 * height;
                table[b'*' as usize].y_pos = 2 * height;
            }
            _ => {}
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

    /// Reference to the underlying glyph sprite-sheet bitmap.
    pub fn bitmap(&self) -> &B {
        &self.bitmap
    }

    /// Glyph cell width in pixels.
    pub fn glyph_width(&self) -> i32 {
        self.width
    }

    /// Glyph cell height in pixels (also returned by `getSize` / `size`).
    pub fn glyph_height(&self) -> i32 {
        self.height
    }

    /// Horizontal advance in pixels for mapped characters.
    pub fn advance(&self) -> i32 {
        self.advance
    }

    /// Horizontal advance in pixels for unmapped characters.
    pub fn skip(&self) -> i32 {
        self.skip
    }

    /// Looks up the glyph descriptor for a Unicode code point.
    pub fn glyph(&self, codepoint: u32) -> Option<Glyph> {
        if codepoint < 256 {
            let g = self.table[codepoint as usize];
            if g.x_pos != -1 {
                return Some(g);
            }
        }
        None
    }

    /// Computes the total rendered width in pixels for a slice of Unicode code points.
    pub fn measure_codepoints_width(&self, codepoints: &[u32]) -> i32 {
        let mut total: i32 = 0;
        for &c in codepoints {
            let step = if self.glyph(c).is_some() {
                self.advance
            } else {
                self.skip
            };
            total = total.saturating_add(step);
        }
        total
    }

    /// Computes the total rendered width in pixels for a UTF-8 string.
    pub fn measure_width(&self, text: &str) -> i32 {
        let mut total: i32 = 0;
        for ch in text.chars() {
            let step = if self.glyph(ch as u32).is_some() {
                self.advance
            } else {
                self.skip
            };
            total = total.saturating_add(step);
        }
        total
    }
}

impl<B: GenericBitmap> BitmapFont<B> {
    /// Renders a sequence of Unicode code points onto a newly created bitmap,
    /// returning both the bitmap and the count of glyphs ignored due to out-of-bounds blits.
    ///
    /// Mirrors `BitmapFont::drawString(const UString &, uint32_t color, int maxWidth)`.
    pub fn draw_codepoints_with_warnings(
        &self,
        codepoints: &[u32],
        _color: u32,
        _max_width: i32,
    ) -> VlcResult<(BitmapBuffer, usize)> {
        let total_width = self.measure_codepoints_width(codepoints);
        let mut bmp = BitmapBuffer::new(total_width, self.height)?;
        let mut x_dest: i32 = 0;
        let mut ignored = 0usize;

        for &c in codepoints {
            if let Some(glyph) = self.glyph(c) {
                if !bmp.draw_bitmap(
                    &self.bitmap,
                    glyph.x_pos,
                    glyph.y_pos,
                    x_dest,
                    0,
                    self.width,
                    self.height,
                ) {
                    ignored += 1;
                }
                x_dest = x_dest.saturating_add(self.advance);
            } else {
                x_dest = x_dest.saturating_add(self.skip);
            }
        }

        Ok((bmp, ignored))
    }

    /// Renders a sequence of Unicode code points onto a newly created bitmap.
    pub fn draw_codepoints(
        &self,
        codepoints: &[u32],
        color: u32,
        max_width: i32,
    ) -> VlcResult<BitmapBuffer> {
        self.draw_codepoints_with_warnings(codepoints, color, max_width)
            .map(|(bmp, _)| bmp)
    }

    /// Renders a UTF-8 string onto a newly created bitmap, matching `BitmapFont::drawString`.
    pub fn draw_string(
        &self,
        text: &str,
        color: u32,
        max_width: i32,
    ) -> VlcResult<BitmapBuffer> {
        let codepoints: Vec<u32> = text.chars().map(|ch| ch as u32).collect();
        self.draw_codepoints(&codepoints, color, max_width)
    }
}

impl<B: GenericBitmap> GenericFont for BitmapFont<B> {
    fn init(&mut self) -> bool {
        true
    }

    fn draw_string(&self, text: &str, color: u32, max_width: i32) -> VlcResult<BitmapBuffer> {
        BitmapFont::draw_string(self, text, color, max_width)
    }

    fn size(&self) -> i32 {
        self.height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_checker_sheet(width: i32, height: i32) -> BitmapBuffer {
        let mut sheet = BitmapBuffer::new(width, height).expect("valid sheet");
        let stride = width as usize;
        let data = sheet.data_mut();
        for y in 0..(height as usize) {
            for x in 0..stride {
                let idx = (y * stride + x) * 4;
                data[idx] = (x & 0xff) as u8;
                data[idx + 1] = (y & 0xff) as u8;
                data[idx + 2] = ((x + y) & 0xff) as u8;
                data[idx + 3] = 0xff;
            }
        }
        sheet
    }

    #[test]
    fn digits_font_table_and_metrics() {
        let sheet = make_checker_sheet(12 * 9, 13);
        let mut font = BitmapFont::new(sheet, "digits");

        assert!(font.init());
        assert_eq!(font.size(), 13);
        assert_eq!(font.glyph_width(), 9);
        assert_eq!(font.glyph_height(), 13);
        assert_eq!(font.advance(), 12);
        assert_eq!(font.skip(), 6);

        assert_eq!(font.glyph(b'0' as u32), Some(Glyph { x_pos: 0, y_pos: 0 }));
        assert_eq!(font.glyph(b'9' as u32), Some(Glyph { x_pos: 81, y_pos: 0 }));
        assert_eq!(font.glyph(b' ' as u32), Some(Glyph { x_pos: 90, y_pos: 0 }));
        assert_eq!(font.glyph(b'-' as u32), Some(Glyph { x_pos: 99, y_pos: 0 }));
        assert_eq!(font.glyph(b'A' as u32), None);
        assert_eq!(font.measure_width("01:23"), 4 * 12 + 6);
    }

    #[test]
    fn text_font_table_case_folding_and_specials() {
        let sheet = make_checker_sheet(30 * 5, 3 * 6);
        let font = BitmapFont::new(sheet, "text");

        assert_eq!(font.size(), 6);
        assert_eq!(font.glyph(b'A' as u32), font.glyph(b'a' as u32));
        assert_eq!(font.glyph(b'Z' as u32), Some(Glyph { x_pos: 25 * 5, y_pos: 0 }));
        assert_eq!(font.glyph(b'"' as u32), Some(Glyph { x_pos: 26 * 5, y_pos: 0 }));
        assert_eq!(font.glyph(b'@' as u32), Some(Glyph { x_pos: 27 * 5, y_pos: 0 }));
        assert_eq!(font.glyph(b' ' as u32), Some(Glyph { x_pos: 29 * 5, y_pos: 0 }));
        assert_eq!(font.glyph(b'5' as u32), Some(Glyph { x_pos: 5 * 5, y_pos: 6 }));
        assert_eq!(font.glyph(b'.' as u32), Some(Glyph { x_pos: 11 * 5, y_pos: 6 }));
        assert_eq!(font.glyph(b'$' as u32), Some(Glyph { x_pos: 29 * 5, y_pos: 6 }));
        // Upstream loop runs `i < 19`, leaving `'#'` (index 19) unmapped.
        assert_eq!(font.glyph(b'#' as u32), None);
        assert_eq!(font.glyph(b'?' as u32), Some(Glyph { x_pos: 4 * 5, y_pos: 12 }));
        assert_eq!(font.glyph(b'*' as u32), Some(Glyph { x_pos: 5 * 5, y_pos: 12 }));
    }

    #[test]
    fn draw_string_renders_glyphs_and_skips_unmapped() {
        let sheet = make_checker_sheet(12 * 9, 13);
        let font = BitmapFont::new(sheet, "digits");

        // '1' (advance 12) + ':' unmapped (skip 6) + '5' (advance 12) => width 30, height 13
        let rendered = font.draw_string("1:5", 0x00ff_ffff, 10).expect("draw succeeds");
        assert_eq!(rendered.width(), 30);
        assert_eq!(rendered.height(), 13);

        // First pixel of '1' comes from sheet x = 9, y = 0.
        let data = rendered.data();
        assert_eq!(&data[0..4], &[9, 0, 9, 255]);

        // Gap at x = 12..18 stays zero-initialized.
        let gap_idx = 12 * 4;
        assert_eq!(&data[gap_idx..gap_idx + 4], &[0, 0, 0, 0]);

        // First pixel of '5' at xDest = 18 comes from sheet x = 45, y = 0.
        let five_idx = 18 * 4;
        assert_eq!(&data[five_idx..five_idx + 4], &[45, 0, 45, 255]);
    }

    #[test]
    fn empty_string_and_small_source_sheet_warning() {
        let small_sheet = make_checker_sheet(9, 13);
        let font = BitmapFont::new(small_sheet, "digits");

        let empty = font.draw_string("", 0, -1).expect("empty bitmap");
        assert_eq!(empty.width(), 0);
        assert_eq!(empty.height(), 13);
        assert!(empty.data().is_empty());

        // '0' fits in 9x13, while '1' (xSrc=9) exceeds small_sheet width and is ignored.
        let (bmp, ignored) = font
            .draw_codepoints_with_warnings(&[b'0' as u32, b'1' as u32], 0, -1)
            .expect("draw with warnings");
        assert_eq!(bmp.width(), 24);
        assert_eq!(ignored, 1);
    }
}
