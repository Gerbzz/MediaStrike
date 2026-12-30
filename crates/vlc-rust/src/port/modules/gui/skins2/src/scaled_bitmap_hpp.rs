//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/scaled_bitmap.hpp`
//! (and the accompanying `ScaledBitmap` scaling contract).
//!
//! Upstream provenance:
//! - File: `modules/gui/skins2/src/scaled_bitmap.hpp`
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - License: GPL-2.0-or-later / LGPL-2.1-or-later

use crate::prelude::*;

/// Number of bytes per pixel in a skins2 BGRA linear bitmap buffer (`B, G, R, A`).
pub const BGRA_BYTES_PER_PIXEL: usize = 4;

/// Generic bitmap interface mirroring `GenericBitmap` from `generic_bitmap.hpp`,
/// which `ScaledBitmap` inherits from and accepts as its scaling source.
///
/// Each pixel in [`GenericBitmap::get_data`] is stored in 4 bytes in `B, G, R, A` order.
pub trait GenericBitmap {
    /// Get the width of the bitmap in pixels.
    fn get_width(&self) -> usize;

    /// Get the height of the bitmap in pixels.
    fn get_height(&self) -> usize;

    /// Get a linear buffer containing the image data (`B, G, R, A` per pixel).
    fn get_data(&self) -> &[u8];

    /// Get the number of frames in the bitmap (defaults to `1` for static bitmaps).
    fn get_nb_frames(&self) -> usize {
        1
    }

    /// Get the number of frames per second for animated bitmaps (defaults to `0`).
    fn get_frame_rate(&self) -> usize {
        0
    }

    /// Get the number of loops for animated bitmaps (defaults to `0`).
    fn get_nb_loops(&self) -> usize {
        0
    }
}

/// Self-contained owned BGRA bitmap buffer implementing [`GenericBitmap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BitmapBuffer {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl BitmapBuffer {
    /// Construct a BGRA bitmap buffer, verifying `data.len() == width * height * 4`.
    pub fn new(width: usize, height: usize, data: Vec<u8>) -> VlcResult<Self> {
        let expected = checked_bgra_byte_len(width, height)?;
        if data.len() != expected {
            return Err(VlcError::InvalidArg(format!(
                "bitmap buffer length {} does not match {}x{}x{} ({expected})",
                data.len(),
                width,
                height,
                BGRA_BYTES_PER_PIXEL
            )));
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Construct a solid-color BGRA bitmap filled with `bgra` (`[B, G, R, A]`).
    pub fn filled(width: usize, height: usize, bgra: [u8; BGRA_BYTES_PER_PIXEL]) -> VlcResult<Self> {
        let byte_len = checked_bgra_byte_len(width, height)?;
        let mut data = Vec::with_capacity(byte_len);
        for _ in 0..(byte_len / BGRA_BYTES_PER_PIXEL) {
            data.extend_from_slice(&bgra);
        }
        Ok(Self {
            width,
            height,
            data,
        })
    }
}

impl GenericBitmap for BitmapBuffer {
    fn get_width(&self) -> usize {
        self.width
    }

    fn get_height(&self) -> usize {
        self.height
    }

    fn get_data(&self) -> &[u8] {
        &self.data
    }
}

/// Bitmap produced by scaling a [`GenericBitmap`] to target dimensions.
///
/// Direct Rust counterpart of `class ScaledBitmap : public GenericBitmap` in
/// `modules/gui/skins2/src/scaled_bitmap.hpp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledBitmap {
    width: usize,
    height: usize,
    data: Vec<u8>,
}

impl ScaledBitmap {
    /// Create a scaled bitmap from `bitmap` at target dimensions `(width, height)`.
    ///
    /// Uses VLC skins2's Bresenham horizontal resampling and nearest-neighbor
    /// vertical row mapping over 4-byte `B, G, R, A` pixels.
    pub fn new<B: GenericBitmap + ?Sized>(
        bitmap: &B,
        width: usize,
        height: usize,
    ) -> VlcResult<Self> {
        let dest_len = checked_bgra_byte_len(width, height)?;
        if width == 0 || height == 0 {
            return Ok(Self {
                width,
                height,
                data: Vec::new(),
            });
        }

        let src_width = bitmap.get_width();
        let src_height = bitmap.get_height();
        if src_width == 0 || src_height == 0 {
            return Err(VlcError::InvalidArg(
                "cannot scale from a bitmap with zero width or height".into(),
            ));
        }

        let src_data = bitmap.get_data();
        let required_src_len = checked_bgra_byte_len(src_width, src_height)?;
        if src_data.len() < required_src_len {
            return Err(VlcError::InvalidArg(format!(
                "source bitmap buffer too small: got {} bytes, need {required_src_len}",
                src_data.len()
            )));
        }

        let mut data = vec![0u8; dest_len];

        if width > src_width {
            // Horizontal enlargement via Bresenham decision variable
            let inc_x1: i128 = 2 * (src_width as i128 - 1);
            let inc_x2: i128 = inc_x1 - 2 * (width as i128 - 1);

            for y in 0..height {
                let mut d_x: i128 = inc_x1 - (width as i128 - 1);
                let src_y = ((y as u128 * src_height as u128) / height as u128) as usize;
                let row_start = src_y * src_width;
                let mut src_x = 0usize;

                for x in 0..width {
                    let src_idx = (row_start + src_x.min(src_width - 1)) * BGRA_BYTES_PER_PIXEL;
                    let dst_idx = (y * width + x) * BGRA_BYTES_PER_PIXEL;
                    data[dst_idx..dst_idx + BGRA_BYTES_PER_PIXEL]
                        .copy_from_slice(&src_data[src_idx..src_idx + BGRA_BYTES_PER_PIXEL]);

                    if d_x <= 0 {
                        d_x += inc_x1;
                    } else {
                        d_x += inc_x2;
                        src_x += 1;
                    }
                }
            }
        } else {
            // Horizontal reduction via Bresenham decision variable
            let inc_x1: i128 = 2 * (width as i128 - 1);
            let inc_x2: i128 = inc_x1 - 2 * (src_width as i128 - 1);

            for y in 0..height {
                let mut d_x: i128 = inc_x1 - (src_width as i128 - 1);
                let src_y = ((y as u128 * src_height as u128) / height as u128) as usize;
                let row_start = src_y * src_width;
                let mut src_x = 0usize;

                if width == 1 {
                    let src_idx = row_start * BGRA_BYTES_PER_PIXEL;
                    let dst_idx = y * BGRA_BYTES_PER_PIXEL;
                    data[dst_idx..dst_idx + BGRA_BYTES_PER_PIXEL]
                        .copy_from_slice(&src_data[src_idx..src_idx + BGRA_BYTES_PER_PIXEL]);
                } else {
                    for x in 0..width {
                        let src_idx = (row_start + src_x.min(src_width - 1)) * BGRA_BYTES_PER_PIXEL;
                        let dst_idx = (y * width + x) * BGRA_BYTES_PER_PIXEL;
                        data[dst_idx..dst_idx + BGRA_BYTES_PER_PIXEL]
                            .copy_from_slice(&src_data[src_idx..src_idx + BGRA_BYTES_PER_PIXEL]);
                        src_x += 1;

                        while d_x <= 0 {
                            d_x += inc_x1;
                            src_x += 1;
                        }
                        d_x += inc_x2;
                    }
                }
            }
        }

        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Create a scaled bitmap from signed C-style dimensions (`int width, int height`).
    pub fn from_signed_dims<B: GenericBitmap + ?Sized>(
        bitmap: &B,
        width: i32,
        height: i32,
    ) -> VlcResult<Self> {
        let w = usize::try_from(width)
            .map_err(|_| VlcError::InvalidArg(format!("negative target width: {width}")))?;
        let h = usize::try_from(height)
            .map_err(|_| VlcError::InvalidArg(format!("negative target height: {height}")))?;
        Self::new(bitmap, w, h)
    }

    /// Get the width of the scaled bitmap (`ScaledBitmap::getWidth`).
    pub fn get_width(&self) -> usize {
        self.width
    }

    /// Get the height of the scaled bitmap (`ScaledBitmap::getHeight`).
    pub fn get_height(&self) -> usize {
        self.height
    }

    /// Get the linear `B, G, R, A` pixel buffer (`ScaledBitmap::getData`).
    pub fn get_data(&self) -> &[u8] {
        &self.data
    }

    /// Get a mutable slice of the linear `B, G, R, A` pixel buffer.
    pub fn get_data_mut(&mut self) -> &mut [u8] {
        &mut self.data
    }

    /// Consume the scaled bitmap and return its owned `B, G, R, A` buffer.
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    /// Read the `[B, G, R, A]` pixel at `(x, y)`, or `None` if out of bounds.
    pub fn pixel(&self, x: usize, y: usize) -> Option<[u8; BGRA_BYTES_PER_PIXEL]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let idx = (y * self.width + x) * BGRA_BYTES_PER_PIXEL;
        let slice = self.data.get(idx..idx + BGRA_BYTES_PER_PIXEL)?;
        Some([slice[0], slice[1], slice[2], slice[3]])
    }
}

impl GenericBitmap for ScaledBitmap {
    fn get_width(&self) -> usize {
        self.width
    }

    fn get_height(&self) -> usize {
        self.height
    }

    fn get_data(&self) -> &[u8] {
        &self.data
    }
}

fn checked_bgra_byte_len(width: usize, height: usize) -> VlcResult<usize> {
    width
        .checked_mul(height)
        .and_then(|pixels| pixels.checked_mul(BGRA_BYTES_PER_PIXEL))
        .ok_or(VlcError::NoMem)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identity_scale_preserves_bgra_pixels() {
        let src = BitmapBuffer::new(
            2,
            2,
            vec![
                10, 20, 30, 255, 40, 50, 60, 255, // row 0
                70, 80, 90, 200, 100, 110, 120, 128, // row 1
            ],
        )
        .expect("valid 2x2 source");

        let scaled = ScaledBitmap::new(&src, 2, 2).expect("identity scale succeeds");
        assert_eq!(scaled.get_width(), 2);
        assert_eq!(scaled.get_height(), 2);
        assert_eq!(scaled.get_data(), src.get_data());
        assert_eq!(scaled.get_nb_frames(), 1);
        assert_eq!(scaled.get_frame_rate(), 0);
        assert_eq!(scaled.get_nb_loops(), 0);
    }

    #[test]
    fn enlargement_and_reduction_work_including_width_one() {
        let src = BitmapBuffer::new(
            3,
            1,
            vec![
                1, 0, 0, 255, // x=0
                2, 0, 0, 255, // x=1
                3, 0, 0, 255, // x=2
            ],
        )
        .expect("valid 3x1 source");

        let enlarged = ScaledBitmap::new(&src, 5, 2).expect("enlargement succeeds");
        assert_eq!(enlarged.get_width(), 5);
        assert_eq!(enlarged.get_height(), 2);
        assert_eq!(enlarged.get_data().len(), 5 * 2 * BGRA_BYTES_PER_PIXEL);
        assert_eq!(enlarged.pixel(0, 0), Some([1, 0, 0, 255]));
        assert_eq!(enlarged.pixel(4, 1), Some([3, 0, 0, 255]));

        let reduced_to_one = ScaledBitmap::new(&src, 1, 2).expect("width=1 reduction succeeds");
        assert_eq!(reduced_to_one.pixel(0, 0), Some([1, 0, 0, 255]));
        assert_eq!(reduced_to_one.pixel(0, 1), Some([1, 0, 0, 255]));
    }

    #[test]
    fn rejects_invalid_dimensions_and_overflow() {
        let single = BitmapBuffer::filled(1, 1, [0xaa, 0xbb, 0xcc, 0xff]).unwrap();
        assert!(matches!(
            ScaledBitmap::from_signed_dims(&single, -1, 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ScaledBitmap::new(&single, usize::MAX, 2),
            Err(VlcError::NoMem)
        ));

        let empty_src = BitmapBuffer::new(0, 0, Vec::new()).unwrap();
        assert!(matches!(
            ScaledBitmap::new(&empty_src, 4, 4),
            Err(VlcError::InvalidArg(_))
        ));

        let zero_dst = ScaledBitmap::new(&single, 0, 4).unwrap();
        assert_eq!(zero_dst.get_width(), 0);
        assert!(zero_dst.get_data().is_empty());
    }
}
