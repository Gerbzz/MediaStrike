//! Pure-Rust port of `videolan/vlc` `modules/gui/skins2/src/scaled_bitmap.cpp`
//! (with interface definitions from `modules/gui/skins2/src/scaled_bitmap.hpp`
//! and `modules/gui/skins2/src/generic_bitmap.hpp`).
//!
//! Upstream provenance:
//! - Copyright (C) 2003 the VideoLAN team
//! - Authors: Cyril Deguet <asmax@via.ecp.fr>, Olivier Teulière <ipkiss@via.ecp.fr>
//! - Licensed under GPL-2.0-or-later (compatible with VLC / MediaStrike LGPL-2.1-or-later
//!   & GPL-2.0-or-later upstream provenance).
//!
//! Scales a linear BGRA (4 bytes per pixel) bitmap to target dimensions using
//! Bresenham horizontal resampling and nearest-neighbor vertical resampling.

use crate::prelude::*;

/// Number of bytes per pixel in skins2 bitmaps (B, G, R, A order).
pub const BITMAP_BYTES_PER_PIXEL: usize = 4;

/// Generic bitmap interface corresponding to `GenericBitmap` in `generic_bitmap.hpp`.
pub trait GenericBitmap {
    /// Width of the bitmap in pixels.
    fn width(&self) -> i32;

    /// Height of the bitmap in pixels.
    fn height(&self) -> i32;

    /// Linear pixel buffer in `B, G, R, A` byte order (4 bytes per pixel).
    fn data(&self) -> &[u8];

    /// Number of animation frames in the bitmap.
    fn nb_frames(&self) -> i32 {
        1
    }

    /// Frame rate for animated bitmaps.
    fn frame_rate(&self) -> i32 {
        0
    }

    /// Loop count for animated bitmaps.
    fn nb_loops(&self) -> i32 {
        0
    }
}

/// Concrete borrowed BGRA bitmap view implementing [`GenericBitmap`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BitmapView<'a> {
    width: i32,
    height: i32,
    data: &'a [u8],
    nb_frames: i32,
    frame_rate: i32,
    nb_loops: i32,
}

impl<'a> BitmapView<'a> {
    /// Creates a new borrowed bitmap view after validating dimensions and buffer length.
    pub fn new(width: i32, height: i32, data: &'a [u8]) -> VlcResult<Self> {
        let required = checked_bitmap_byte_len(width, height)?;
        if data.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "bitmap buffer too small: got {} bytes, need {required} for {width}x{height}",
                data.len()
            )));
        }
        Ok(Self {
            width,
            height,
            data: &data[..required],
            nb_frames: 1,
            frame_rate: 0,
            nb_loops: 0,
        })
    }

    /// Attaches animation metadata matching `GenericBitmap` defaults/fields.
    pub const fn with_animation(mut self, nb_frames: i32, frame_rate: i32, nb_loops: i32) -> Self {
        self.nb_frames = nb_frames;
        self.frame_rate = frame_rate;
        self.nb_loops = nb_loops;
        self
    }
}

impl GenericBitmap for BitmapView<'_> {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> &[u8] {
        self.data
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

/// Bitmap scaled from a source [`GenericBitmap`] (`ScaledBitmap` in `scaled_bitmap.cpp`).
///
/// Each pixel is stored in 4 bytes in `B, G, R, A` order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScaledBitmap {
    width: i32,
    height: i32,
    data: Vec<u8>,
}

impl ScaledBitmap {
    /// Creates a scaled bitmap from `bitmap` at target `width` x `height`.
    ///
    /// Mirrors `ScaledBitmap::ScaledBitmap(intf_thread_t*, const GenericBitmap&, int, int)`.
    pub fn new(bitmap: &dyn GenericBitmap, width: i32, height: i32) -> VlcResult<Self> {
        Self::from_bgra(bitmap.data(), bitmap.width(), bitmap.height(), width, height)
    }

    /// Scales raw BGRA pixel data of size `src_width` x `src_height` to `width` x `height`.
    pub fn from_bgra(
        src_data: &[u8],
        src_width: i32,
        src_height: i32,
        width: i32,
        height: i32,
    ) -> VlcResult<Self> {
        let dest_size = checked_bitmap_byte_len(width, height)?;
        let mut data = vec![0u8; dest_size];

        if width == 0 || height == 0 {
            return Ok(Self {
                width,
                height,
                data,
            });
        }

        if src_width <= 0 || src_height <= 0 {
            return Err(VlcError::InvalidArg(format!(
                "source bitmap dimensions must be positive when scaling to non-empty {width}x{height}, got {src_width}x{src_height}"
            )));
        }

        let src_required = checked_bitmap_byte_len(src_width, src_height)?;
        if src_data.len() < src_required {
            return Err(VlcError::InvalidArg(format!(
                "source bitmap buffer too small: got {} bytes, need {src_required} for {src_width}x{src_height}",
                src_data.len()
            )));
        }

        scale_bgra_pixels(
            &src_data[..src_required],
            src_width as usize,
            src_height as usize,
            &mut data,
            width as usize,
            height as usize,
        );

        Ok(Self {
            width,
            height,
            data,
        })
    }

    /// Returns the width of the scaled bitmap in pixels (`getWidth()`).
    pub const fn width(&self) -> i32 {
        self.width
    }

    /// Returns the height of the scaled bitmap in pixels (`getHeight()`).
    pub const fn height(&self) -> i32 {
        self.height
    }

    /// Returns the linear `B, G, R, A` pixel buffer (`getData()`).
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    /// Consumes the bitmap and returns the owned BGRA pixel buffer.
    pub fn into_data(self) -> Vec<u8> {
        self.data
    }

    /// Returns the row stride in bytes (`width * 4`).
    pub const fn stride(&self) -> usize {
        if self.width <= 0 {
            0
        } else {
            (self.width as usize) * BITMAP_BYTES_PER_PIXEL
        }
    }

    /// Returns the total byte length of the pixel buffer.
    pub fn byte_len(&self) -> usize {
        self.data.len()
    }
}

impl GenericBitmap for ScaledBitmap {
    fn width(&self) -> i32 {
        self.width
    }

    fn height(&self) -> i32 {
        self.height
    }

    fn data(&self) -> &[u8] {
        &self.data
    }
}

/// Validates non-negative dimensions and mirrors C++ `mul_overflow((unsigned)width, (unsigned)height, &size)`
/// followed by `mul_overflow(size, 4, &size)`.
fn checked_bitmap_byte_len(width: i32, height: i32) -> VlcResult<usize> {
    if width < 0 || height < 0 {
        return Err(VlcError::InvalidArg(format!(
            "bitmap dimensions must be non-negative, got {width}x{height}"
        )));
    }

    let w32 = width as u32;
    let h32 = height as u32;
    let bytes32 = w32
        .checked_mul(h32)
        .and_then(|pixels| pixels.checked_mul(BITMAP_BYTES_PER_PIXEL as u32))
        .ok_or(VlcError::NoMem)?;

    usize::try_from(bytes32).map_err(|_| VlcError::NoMem)
}

/// Bresenham horizontal scaling + nearest-neighbor vertical scaling from `scaled_bitmap.cpp`.
fn scale_bgra_pixels(
    src: &[u8],
    src_width: usize,
    src_height: usize,
    dest: &mut [u8],
    width: usize,
    height: usize,
) {
    if width > src_width {
        // Algorithm for horizontal enlargement
        let inc_x1 = 2 * (src_width as i64 - 1);
        let inc_x2 = inc_x1 - 2 * (width as i64 - 1);

        for y in 0..height {
            let mut d_x = inc_x1 - (width as i64 - 1);
            let src_y = ((y as u64 * src_height as u64) / height as u64) as usize;
            let row_start = src_y * src_width;
            let mut src_x = 0usize;

            for x in 0..width {
                let src_off = (row_start + src_x) * BITMAP_BYTES_PER_PIXEL;
                let dst_off = (y * width + x) * BITMAP_BYTES_PER_PIXEL;
                dest[dst_off..dst_off + BITMAP_BYTES_PER_PIXEL]
                    .copy_from_slice(&src[src_off..src_off + BITMAP_BYTES_PER_PIXEL]);

                if d_x <= 0 {
                    d_x += inc_x1;
                } else {
                    d_x += inc_x2;
                    src_x += 1;
                }
            }
        }
    } else {
        // Algorithm for horizontal reduction
        let inc_x1 = 2 * (width as i64 - 1);
        let inc_x2 = inc_x1 - 2 * (src_width as i64 - 1);

        for y in 0..height {
            let mut d_x = inc_x1 - (src_width as i64 - 1);
            let src_y = ((y as u64 * src_height as u64) / height as u64) as usize;
            let row_start = src_y * src_width;
            let mut src_x = 0usize;

            if width == 1 {
                let src_off = row_start * BITMAP_BYTES_PER_PIXEL;
                let dst_off = y * BITMAP_BYTES_PER_PIXEL;
                dest[dst_off..dst_off + BITMAP_BYTES_PER_PIXEL]
                    .copy_from_slice(&src[src_off..src_off + BITMAP_BYTES_PER_PIXEL]);
            } else {
                for x in 0..width {
                    let src_off = (row_start + src_x) * BITMAP_BYTES_PER_PIXEL;
                    let dst_off = (y * width + x) * BITMAP_BYTES_PER_PIXEL;
                    dest[dst_off..dst_off + BITMAP_BYTES_PER_PIXEL]
                        .copy_from_slice(&src[src_off..src_off + BITMAP_BYTES_PER_PIXEL]);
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_pixels(count: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(count * 4);
        for i in 0..count {
            out.push((i as u8).wrapping_add(1));
            out.push((i as u8).wrapping_mul(2));
            out.push((i as u8).wrapping_mul(3));
            out.push(0xFF);
        }
        out
    }

    #[test]
    fn test_identity_scale_preserves_pixels() {
        let src_bytes = make_pixels(6); // 3x2
        let view = BitmapView::new(3, 2, &src_bytes).expect("valid source view");
        let scaled = ScaledBitmap::new(&view, 3, 2).expect("identity scale succeeds");

        assert_eq!(scaled.width(), 3);
        assert_eq!(scaled.height(), 2);
        assert_eq!(scaled.stride(), 12);
        assert_eq!(scaled.byte_len(), 24);
        assert_eq!(scaled.data(), src_bytes.as_slice());

        let as_generic: &dyn GenericBitmap = &scaled;
        assert_eq!(as_generic.width(), 3);
        assert_eq!(as_generic.height(), 2);
        assert_eq!(as_generic.nb_frames(), 1);
    }

    #[test]
    fn test_horizontal_enlargement_and_single_pixel() {
        // 2x2 -> 5x4 enlargement:
        // inc_x1 = 2*(2-1) = 2, inc_x2 = 2 - 2*(5-1) = -6, initial d_x = 2 - 4 = -2
        // x=0: src_x=0, d_x=-2 <= 0 -> d_x=0
        // x=1: src_x=0, d_x=0 <= 0  -> d_x=2
        // x=2: src_x=0, d_x=2 > 0   -> d_x=-4, src_x=1
        // x=3: src_x=1, d_x=-4 <= 0 -> d_x=-2
        // x=4: src_x=1, d_x=-2 <= 0 -> d_x=0
        let p = |id: u8| [id, 0, 0, 255];
        let mut src = Vec::new();
        src.extend_from_slice(&p(10));
        src.extend_from_slice(&p(20));
        src.extend_from_slice(&p(30));
        src.extend_from_slice(&p(40));

        let view = BitmapView::new(2, 2, &src).unwrap();
        let enlarged = ScaledBitmap::new(&view, 5, 4).unwrap();
        let got: Vec<[u8; 4]> = enlarged
            .data()
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect();

        let expected = vec![
            p(10), p(10), p(10), p(20), p(20),
            p(10), p(10), p(10), p(20), p(20),
            p(30), p(30), p(30), p(40), p(40),
            p(30), p(30), p(30), p(40), p(40),
        ];
        assert_eq!(got, expected);

        // 1x1 -> 4x3 enlargement
        let single = ScaledBitmap::from_bgra(&p(99), 1, 1, 4, 3).unwrap();
        assert_eq!(single.data().chunks_exact(4).count(), 12);
        assert!(single.data().chunks_exact(4).all(|c| c == p(99)));
    }

    #[test]
    fn test_horizontal_reduction_and_width_one() {
        // 5x2 -> 2x1 reduction:
        // inc_x1 = 2*(2-1) = 2, inc_x2 = 2 - 2*(5-1) = -6, initial d_x = 2 - 4 = -2
        // x=0: read 0, src_x=1; while d_x<=0: (-2->0, src_x=2), (0->2, src_x=3); d_x = 2-6 = -4
        // x=1: read 3, src_x=4; ...
        let src = make_pixels(10); // 5x2
        let reduced = ScaledBitmap::from_bgra(&src, 5, 2, 2, 1).unwrap();
        assert_eq!(reduced.byte_len(), 8);
        assert_eq!(&reduced.data()[0..4], &src[0..4]);
        assert_eq!(&reduced.data()[4..8], &src[12..16]);

        // 4x2 -> 1x2 special case (width == 1)
        let src4x2 = make_pixels(8);
        let col = ScaledBitmap::from_bgra(&src4x2, 4, 2, 1, 2).unwrap();
        assert_eq!(&col.data()[0..4], &src4x2[0..4]);
        assert_eq!(&col.data()[4..8], &src4x2[16..20]);
    }

    #[test]
    fn test_edge_cases_and_overflow_guards() {
        let src = make_pixels(4);
        let empty = ScaledBitmap::from_bgra(&src, 2, 2, 0, 5).unwrap();
        assert_eq!(empty.byte_len(), 0);
        assert_eq!(empty.stride(), 0);

        assert!(matches!(
            ScaledBitmap::from_bgra(&src, 2, 2, -1, 4),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ScaledBitmap::from_bgra(&src[..8], 2, 2, 2, 2),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            ScaledBitmap::from_bgra(&src, 0, 2, 2, 2),
            Err(VlcError::InvalidArg(_))
        ));
        // 40_000 * 40_000 * 4 = 6_400_000_000 > u32::MAX -> NoMem
        assert_eq!(
            ScaledBitmap::from_bgra(&src, 2, 2, 40_000, 40_000),
            Err(VlcError::NoMem)
        );
    }
}
