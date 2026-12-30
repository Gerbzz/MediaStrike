//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/ft2_bitmap.cpp`
//! (and `ft2_bitmap.hpp` interface).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/ft2_bitmap.cpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet, Olivier Teulière
//! - License: GPL-2.0-or-later (compatible with VLC LGPL-2.1-or-later / GPL-2.0-or-later)

use crate::prelude::*;

/// Number of bytes per pixel in [`Ft2Bitmap`] (B, G, R, A).
pub const FT2_BITMAP_BPP: u32 = 4;

/// FreeType monochrome/grayscale glyph bitmap input (`FT_Bitmap` subset used by `FT2Bitmap::draw`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FtBitmap {
    /// Number of bitmap rows.
    pub rows: u32,
    /// Number of pixels in bitmap row.
    pub width: u32,
    /// Linear alpha coverage buffer (`rows * width` bytes).
    pub buffer: Vec<u8>,
}

impl FtBitmap {
    /// Creates a new FreeType glyph bitmap descriptor.
    pub fn new(width: u32, rows: u32, buffer: Vec<u8>) -> Self {
        Self { rows, width, buffer }
    }
}

/// Pure-Rust port of `FT2Bitmap` for rendering FreeType glyphs onto a BGRA bitmap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ft2Bitmap {
    width: u32,
    height: u32,
    data: Vec<u8>,
}

/// Upstream C++ class name alias (`FT2Bitmap`).
pub type FT2Bitmap = Ft2Bitmap;

impl Ft2Bitmap {
    /// Creates an empty zero-initialized BGRA bitmap of `width` x `height` pixels.
    ///
    /// Mirrors `FT2Bitmap::FT2Bitmap(intf_thread_t *pIntf, int width, int height)`,
    /// returning `Err(VlcError::NoMem)` if dimensions are negative or the byte size
    /// (`width * height * 4`) overflows `u32` (matching C++ `mul_overflow` + `std::bad_alloc`).
    pub fn new(width: i32, height: i32) -> VlcResult<Self> {
        let w = u32::try_from(width).map_err(|_| VlcError::NoMem)?;
        let h = u32::try_from(height).map_err(|_| VlcError::NoMem)?;

        let size = w
            .checked_mul(h)
            .and_then(|pixels| pixels.checked_mul(FT2_BITMAP_BPP))
            .ok_or(VlcError::NoMem)?;

        let size_usize = usize::try_from(size).map_err(|_| VlcError::NoMem)?;

        Ok(Self {
            width: w,
            height: h,
            data: vec![0u8; size_usize],
        })
    }

    /// Returns the width of the bitmap in pixels (`FT2Bitmap::getWidth`).
    pub fn get_width(&self) -> i32 {
        self.width as i32
    }

    /// Returns the height of the bitmap in pixels (`FT2Bitmap::getHeight`).
    pub fn get_height(&self) -> i32 {
        self.height as i32
    }

    /// Returns the width of the bitmap as an unsigned pixel count.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Returns the height of the bitmap as an unsigned pixel count.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Returns a linear slice containing the image data (`FT2Bitmap::getData`).
    ///
    /// Each pixel is stored in 4 bytes in the order `B, G, R, A`.
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Returns a mutable linear slice containing the image data in `B, G, R, A` order.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Renders a glyph bitmap onto this bitmap at `(left, top)` with `0x00RRGGBB` `color`
    /// (`FT2Bitmap::draw`).
    pub fn draw(&mut self, bitmap: &FtBitmap, left: i32, top: i32, color: u32) {
        if left < 0 || top < 0 || self.width == 0 || self.height == 0 {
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

        let y_end = top_u.saturating_add(bitmap.rows).min(self.height);
        let x_end = left_u.saturating_add(bitmap.width).min(self.width);

        let mut buf_idx: usize = 0;

        for y in top_u..y_end {
            let row_start = (self.width as usize) * (y as usize) + (left_u as usize);
            let mut data_idx = row_start * (FT2_BITMAP_BPP as usize);

            for _x in left_u..x_end {
                let Some(&val) = bitmap.buffer.get(buf_idx) else {
                    return;
                };
                buf_idx += 1;

                let val_u16 = val as u16;
                self.data[data_idx] = ((blue * val_u16) >> 8) as u8;
                self.data[data_idx + 1] = ((green * val_u16) >> 8) as u8;
                self.data[data_idx + 2] = ((red * val_u16) >> 8) as u8;
                self.data[data_idx + 3] = val;
                data_idx += FT2_BITMAP_BPP as usize;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_allocates_zeroed_bgra_buffer() {
        let bmp = Ft2Bitmap::new(4, 3).expect("valid bitmap allocation");
        assert_eq!(bmp.get_width(), 4);
        assert_eq!(bmp.get_height(), 3);
        assert_eq!(bmp.get_data().len(), 4 * 3 * 4);
        assert!(bmp.get_data().iter().all(|&b| b == 0));
    }

    #[test]
    fn new_rejects_negative_or_overflowing_dimensions() {
        assert_eq!(Ft2Bitmap::new(-1, 10), Err(VlcError::NoMem));
        assert_eq!(Ft2Bitmap::new(10, -2), Err(VlcError::NoMem));
        assert_eq!(Ft2Bitmap::new(65_536, 65_536), Err(VlcError::NoMem));
        assert_eq!(Ft2Bitmap::new(1_000_000, 2_000), Err(VlcError::NoMem));
    }

    #[test]
    fn draw_renders_bgra_pixels_with_alpha_scaling() {
        let mut dst = Ft2Bitmap::new(4, 4).expect("valid bitmap");
        // 0x00RRGGBB: red = 0xff, green = 0x80, blue = 0x40
        let color = 0x00ff_8040;
        let glyph = FtBitmap::new(2, 2, vec![0x00, 0x80, 0xff, 0x40]);

        dst.draw(&glyph, 1, 1, color);

        let data = dst.get_data();
        // Pixel (1, 1): alpha = 0x00
        let p11 = 4 * (4 * 1 + 1);
        assert_eq!(&data[p11..p11 + 4], &[0, 0, 0, 0]);

        // Pixel (2, 1): alpha = 0x80
        let p21 = 4 * (4 * 1 + 2);
        assert_eq!(
            &data[p21..p21 + 4],
            &[
                ((0x40u16 * 0x80) >> 8) as u8,
                ((0x80u16 * 0x80) >> 8) as u8,
                ((0xffu16 * 0x80) >> 8) as u8,
                0x80,
            ]
        );

        // Pixel (1, 2): alpha = 0xff
        let p12 = 4 * (4 * 2 + 1);
        assert_eq!(
            &data[p12..p12 + 4],
            &[
                ((0x40u16 * 0xff) >> 8) as u8,
                ((0x80u16 * 0xff) >> 8) as u8,
                ((0xffu16 * 0xff) >> 8) as u8,
                0xff,
            ]
        );

        // Pixel (2, 2): alpha = 0x40
        let p22 = 4 * (4 * 2 + 2);
        assert_eq!(
            &data[p22..p22 + 4],
            &[
                ((0x40u16 * 0x40) >> 8) as u8,
                ((0x80u16 * 0x40) >> 8) as u8,
                ((0xffu16 * 0x40) >> 8) as u8,
                0x40,
            ]
        );
    }

    #[test]
    fn draw_clips_bounds_and_ignores_negative_offsets() {
        let mut dst = Ft2Bitmap::new(2, 2).expect("valid bitmap");
        let glyph = FtBitmap::new(2, 2, vec![0xff, 0xff, 0xff, 0xff]);

        dst.draw(&glyph, -1, 0, 0x00ff_ffff);
        assert!(dst.get_data().iter().all(|&b| b == 0));

        dst.draw(&glyph, 1, 1, 0x00ff_ffff);
        let p11 = 4 * (2 * 1 + 1);
        assert_eq!(&dst.get_data()[p11..p11 + 4], &[0xfe, 0xfe, 0xfe, 0xff]);
        // Pixel (0, 0) remains untouched
        assert_eq!(&dst.get_data()[0..4], &[0, 0, 0, 0]);
    }
}
