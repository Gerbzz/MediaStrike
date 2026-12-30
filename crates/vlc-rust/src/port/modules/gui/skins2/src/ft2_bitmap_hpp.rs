//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_bitmap.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/ft2_bitmap.hpp` (and `ft2_bitmap.cpp` contract)
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Number of bytes per pixel in `Ft2Bitmap` (B, G, R, A).
pub const FT2_BITMAP_BPP: usize = 4;

/// Generic interface for skins2 bitmaps (mirrors `GenericBitmap` in `generic_bitmap.hpp`).
pub trait GenericBitmap {
    /// Get the width of the bitmap in pixels.
    fn get_width(&self) -> i32;

    /// Get the height of the bitmap in pixels.
    fn get_height(&self) -> i32;

    /// Get a linear buffer containing the image data.
    /// Each pixel is stored in 4 bytes in the order B, G, R, A.
    fn get_data(&self) -> &[u8];

    /// Get the number of frames in the bitmap.
    fn get_nb_frames(&self) -> i32 {
        1
    }

    /// Get the number of frames per second (for animated bitmaps).
    fn get_frame_rate(&self) -> i32 {
        0
    }

    /// Get the number of loops (for animated bitmaps).
    fn get_nb_loops(&self) -> i32 {
        0
    }
}

/// Safe pure-Rust representation of a FreeType `FT_Bitmap` 8-bit grayscale glyph buffer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FtBitmap {
    /// Number of bitmap rows.
    pub rows: u32,
    /// Number of pixels per row.
    pub width: u32,
    /// Bytes taken by one bitmap row (negative indicates bottom-up row order).
    pub pitch: i32,
    /// Raw 8-bit alpha/coverage glyph buffer.
    pub buffer: Vec<u8>,
}

impl FtBitmap {
    /// Create a top-down `FtBitmap` whose pitch equals `width`.
    pub fn new(width: u32, rows: u32, buffer: Vec<u8>) -> VlcResult<Self> {
        let pitch = i32::try_from(width)
            .map_err(|_| VlcError::InvalidArg("FtBitmap width exceeds i32::MAX".into()))?;
        Self::from_rows(width, rows, pitch, buffer)
    }

    /// Create an `FtBitmap` with an explicit row `pitch`.
    pub fn from_rows(width: u32, rows: u32, pitch: i32, buffer: Vec<u8>) -> VlcResult<Self> {
        let stride = pitch.unsigned_abs() as usize;
        if rows > 0 && width > 0 && stride < width as usize {
            return Err(VlcError::InvalidArg(
                "FtBitmap |pitch| must be at least width".into(),
            ));
        }
        let required = (rows as usize)
            .checked_mul(stride)
            .ok_or(VlcError::NoMem)?;
        if buffer.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "FtBitmap buffer too small: got {}, need {required}",
                buffer.len()
            )));
        }
        Ok(Self {
            rows,
            width,
            pitch,
            buffer,
        })
    }
}

/// Class for rendering FreeType glyphs on a BGRA bitmap (`FT2Bitmap`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ft2Bitmap {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

impl Ft2Bitmap {
    /// Create an empty zero-initialized BGRA bitmap with the given signed dimensions.
    ///
    /// Mirrors `FT2Bitmap::FT2Bitmap(intf_thread_t *pIntf, int width, int height)`.
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        if width < 0 || height < 0 {
            return Err(VlcError::InvalidArg(
                "FT2Bitmap dimensions must be non-negative".into(),
            ));
        }
        Self::from_dimensions(width as u32, height as u32)
    }

    /// Create an empty zero-initialized BGRA bitmap with unsigned dimensions.
    pub fn from_dimensions(width: u32, height: u32) -> VlcResult<Self> {
        if width > i32::MAX as u32 || height > i32::MAX as u32 {
            return Err(VlcError::InvalidArg(
                "FT2Bitmap dimensions exceed i32::MAX".into(),
            ));
        }
        // Mirror upstream `mul_overflow((unsigned)width, (unsigned)height, &size) || mul_overflow(size, 4, &size)`.
        let pixels = width.checked_mul(height).ok_or(VlcError::NoMem)?;
        let size_u32 = pixels.checked_mul(FT2_BITMAP_BPP as u32).ok_or(VlcError::NoMem)?;
        let size = usize::try_from(size_u32).map_err(|_| VlcError::NoMem)?;
        Ok(Self {
            width,
            height,
            data: vec![0u8; size],
        })
    }

    /// Get the width of the bitmap.
    pub fn get_width(&self) -> i32 {
        self.width as i32
    }

    /// Get the height of the bitmap.
    pub fn get_height(&self) -> i32 {
        self.height as i32
    }

    /// Get the width of the bitmap as `u32`.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Get the height of the bitmap as `u32`.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Get a linear buffer containing the image data.
    /// Each pixel is stored in 4 bytes in the order B, G, R, A.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Get a mutable slice to the linear BGRA image buffer.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Read a single `[B, G, R, A]` pixel at `(x, y)`, or `None` if out of bounds.
    pub fn pixel(&self, x: u32, y: u32) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = ((y as usize) * (self.width as usize) + (x as usize)) * FT2_BITMAP_BPP;
        let slice = self.data.get(idx..idx + FT2_BITMAP_BPP)?;
        Some([slice[0], slice[1], slice[2], slice[3]])
    }

    /// Render a FreeType glyph bitmap on this bitmap at `(left, top)` with `0x00RRGGBB` `color`.
    ///
    /// Mirrors `FT2Bitmap::draw(const FT_Bitmap &rBitmap, int left, int top, uint32_t color)`.
    pub fn draw(&mut self, bitmap: &FtBitmap, left: i32, top: i32, color: u32) {
        if left < 0 || top < 0 {
            // In upstream `ft2_bitmap.cpp`, `unsigned y = top` / `unsigned x = left`
            // wraps negative coordinates past `m_height` / `m_width`, performing no draw.
            return;
        }

        let left_u = left as u32;
        let top_u = top as u32;
        if left_u >= self.width || top_u >= self.height {
            return;
        }

        let blue = (color & 0xff) as u16;
        let green = ((color >> 8) & 0xff) as u16;
        let red = ((color >> 16) & 0xff) as u16;

        let stride = if bitmap.pitch == 0 {
            bitmap.width as usize
        } else {
            bitmap.pitch.unsigned_abs() as usize
        };

        let y_end = top_u.saturating_add(bitmap.rows).min(self.height);
        let x_end = left_u.saturating_add(bitmap.width).min(self.width);

        for y in top_u..y_end {
            let src_y = (y - top_u) as usize;
            let src_row_idx = if bitmap.pitch < 0 {
                (bitmap.rows as usize - 1) - src_y
            } else {
                src_y
            };
            let Some(src_row_start) = src_row_idx.checked_mul(stride) else {
                break;
            };

            let dst_row_start = ((y as usize) * (self.width as usize) + (left_u as usize))
                * FT2_BITMAP_BPP;

            for x in left_u..x_end {
                let src_x = (x - left_u) as usize;
                let Some(&val) = bitmap.buffer.get(src_row_start + src_x) else {
                    continue;
                };
                let dst_idx = dst_row_start + src_x * FT2_BITMAP_BPP;
                if let Some(px) = self.data.get_mut(dst_idx..dst_idx + FT2_BITMAP_BPP) {
                    let alpha = val as u16;
                    px[0] = ((blue * alpha) >> 8) as u8;
                    px[1] = ((green * alpha) >> 8) as u8;
                    px[2] = ((red * alpha) >> 8) as u8;
                    px[3] = val;
                }
            }
        }
    }
}

impl GenericBitmap for Ft2Bitmap {
    fn get_width(&self) -> i32 {
        self.get_width()
    }

    fn get_height(&self) -> i32 {
        self.get_height()
    }

    fn get_data(&self) -> &[u8] {
        self.get_data()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_allocates_zeroed_bgra_buffer_and_rejects_invalid_dimensions() {
        let bmp = Ft2Bitmap::new(4, 3).expect("valid dimensions");
        assert_eq!(bmp.get_width(), 4);
        assert_eq!(bmp.get_height(), 3);
        assert_eq!(bmp.get_data().len(), 4 * 3 * FT2_BITMAP_BPP);
        assert!(bmp.get_data().iter().all(|&b| b == 0));

        let generic: &dyn GenericBitmap = &bmp;
        assert_eq!(generic.get_nb_frames(), 1);
        assert_eq!(generic.get_frame_rate(), 0);
        assert_eq!(generic.get_nb_loops(), 0);

        assert!(matches!(Ft2Bitmap::new(-1, 4), Err(VlcError::InvalidArg(_))));
        assert!(matches!(Ft2Bitmap::new(4, -2), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            Ft2Bitmap::from_dimensions(40_000, 40_000),
            Err(VlcError::NoMem)
        ));
    }

    #[test]
    fn draw_renders_alpha_glyph_in_bgra_order() {
        let mut target = Ft2Bitmap::new(4, 4).expect("target bitmap");
        let glyph = FtBitmap::new(2, 2, vec![0, 128, 255, 64]).expect("glyph bitmap");

        // Color 0x00RRGGBB: red = 0xAA (170), green = 0x55 (85), blue = 0xFF (255).
        target.draw(&glyph, 1, 1, 0x00_AA_55_FF);

        assert_eq!(target.pixel(0, 0), Some([0, 0, 0, 0]));
        assert_eq!(target.pixel(1, 1), Some([0, 0, 0, 0]));
        assert_eq!(
            target.pixel(2, 1),
            Some([
                ((255u16 * 128) >> 8) as u8,
                ((85u16 * 128) >> 8) as u8,
                ((170u16 * 128) >> 8) as u8,
                128,
            ])
        );
        assert_eq!(
            target.pixel(1, 2),
            Some([
                ((255u16 * 255) >> 8) as u8,
                ((85u16 * 255) >> 8) as u8,
                ((170u16 * 255) >> 8) as u8,
                255,
            ])
        );
        assert_eq!(
            target.pixel(2, 2),
            Some([
                ((255u16 * 64) >> 8) as u8,
                ((85u16 * 64) >> 8) as u8,
                ((170u16 * 64) >> 8) as u8,
                64,
            ])
        );
    }

    #[test]
    fn draw_clips_to_bounds_and_ignores_negative_origin() {
        let mut target = Ft2Bitmap::new(3, 3).expect("target bitmap");
        let glyph = FtBitmap::new(2, 2, vec![200, 100, 50, 25]).expect("glyph bitmap");

        target.draw(&glyph, -1, 0, 0x00_FF_FF_FF);
        assert!(target.get_data().iter().all(|&b| b == 0));

        target.draw(&glyph, 2, 2, 0x00_80_40_20);
        assert_eq!(
            target.pixel(2, 2),
            Some([
                ((0x20u16 * 200) >> 8) as u8,
                ((0x40u16 * 200) >> 8) as u8,
                ((0x80u16 * 200) >> 8) as u8,
                200,
            ])
        );
        assert_eq!(target.pixel(0, 0), Some([0, 0, 0, 0]));
        assert_eq!(target.pixel(3, 3), None);
    }

    #[test]
    fn ft_bitmap_validates_buffer_and_supports_negative_pitch() {
        assert!(matches!(
            FtBitmap::new(3, 2, vec![1, 2, 3]),
            Err(VlcError::InvalidArg(_))
        ));

        // Bottom-up bitmap: row 0 in memory is the bottom row (y = 1).
        let glyph = FtBitmap::from_rows(2, 2, -2, vec![10, 20, 30, 40]).expect("negative pitch");
        let mut target = Ft2Bitmap::new(2, 2).expect("target");
        target.draw(&glyph, 0, 0, 0x00_FF_FF_FF);

        assert_eq!(target.pixel(0, 0).map(|p| p[3]), Some(30));
        assert_eq!(target.pixel(1, 0).map(|p| p[3]), Some(40));
        assert_eq!(target.pixel(0, 1).map(|p| p[3]), Some(10));
        assert_eq!(target.pixel(1, 1).map(|p| p[3]), Some(20));
    }
}
