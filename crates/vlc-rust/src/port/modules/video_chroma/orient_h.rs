//! Image reorientation video conversion plane transform table.
//!
//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/orient.h`.
//!
//! Upstream copyright & license provenance:
//! - Copyright (C) 2010 Laurent Aimar
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later).

use crate::prelude::*;

/// Maximum log2 pixel byte-size order supported by [`PlaneTransforms`].
///
/// Orders `0..=3` correspond to 1, 2, 4, and 8 bytes per pixel (8, 16, 32, and
/// 64 bits per pixel respectively).
///
/// Mirrors `PLANE_TRANSFORM_MAX_ORDER` in `modules/video_chroma/orient.h`.
pub const PLANE_TRANSFORM_MAX_ORDER: usize = 3;

/// Number of entries in each transform dispatch table
/// (`PLANE_TRANSFORM_MAX_ORDER + 1`).
pub const PLANE_TRANSFORM_ORDER_COUNT: usize = PLANE_TRANSFORM_MAX_ORDER + 1;

/// Safe Rust callback signature for transforming a single video plane.
///
/// Mirrors `plane_transform_cb`:
/// `typedef void (*plane_transform_cb)(void *, ptrdiff_t, const void *, ptrdiff_t, int, int);`
///
/// Parameters:
/// - `dst`: Destination plane byte buffer.
/// - `dst_stride`: Byte stride between consecutive rows of `dst`.
/// - `src`: Source plane byte buffer.
/// - `src_stride`: Byte stride between consecutive rows of `src`.
/// - `width`: Visible plane width in pixels (source width for transpose).
/// - `height`: Visible plane height in pixels (source height for transpose).
pub type PlaneTransformCb = fn(
    dst: &mut [u8],
    dst_stride: isize,
    src: &[u8],
    src_stride: isize,
    width: usize,
    height: usize,
);

/// Dispatch table of per-pixel-order horizontal-flip and transpose kernels.
///
/// Indexed by `order` (`0..=PLANE_TRANSFORM_MAX_ORDER`), where each pixel spans
/// `1usize << order` bytes.
///
/// Mirrors `struct plane_transforms` in `modules/video_chroma/orient.h`.
#[derive(Copy, Clone, Debug)]
pub struct PlaneTransforms {
    /// Horizontal flip callbacks for pixel orders `0..=PLANE_TRANSFORM_MAX_ORDER`.
    pub hflip: [PlaneTransformCb; PLANE_TRANSFORM_ORDER_COUNT],
    /// Matrix transpose callbacks for pixel orders `0..=PLANE_TRANSFORM_MAX_ORDER`.
    pub transpose: [PlaneTransformCb; PLANE_TRANSFORM_ORDER_COUNT],
}

impl PlaneTransforms {
    /// Creates a [`PlaneTransforms`] table from explicit `hflip` and `transpose`
    /// callback arrays.
    pub const fn new(
        hflip: [PlaneTransformCb; PLANE_TRANSFORM_ORDER_COUNT],
        transpose: [PlaneTransformCb; PLANE_TRANSFORM_ORDER_COUNT],
    ) -> Self {
        Self { hflip, transpose }
    }

    /// Returns a portable scalar [`PlaneTransforms`] table supporting 8-, 16-,
    /// 32-, and 64-bit pixel planes.
    pub const fn scalar() -> Self {
        Self {
            hflip: [
                hflip_bytes::<1>,
                hflip_bytes::<2>,
                hflip_bytes::<4>,
                hflip_bytes::<8>,
            ],
            transpose: [
                transpose_bytes::<1>,
                transpose_bytes::<2>,
                transpose_bytes::<4>,
                transpose_bytes::<8>,
            ],
        }
    }

    /// Returns the horizontal-flip callback for `order`, validating
    /// `order <= PLANE_TRANSFORM_MAX_ORDER`.
    pub fn hflip_for_order(&self, order: usize) -> VlcResult<PlaneTransformCb> {
        self.hflip.get(order).copied().ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "plane transform order {order} exceeds max {PLANE_TRANSFORM_MAX_ORDER}"
            ))
        })
    }

    /// Returns the transpose callback for `order`, validating
    /// `order <= PLANE_TRANSFORM_MAX_ORDER`.
    pub fn transpose_for_order(&self, order: usize) -> VlcResult<PlaneTransformCb> {
        self.transpose.get(order).copied().ok_or_else(|| {
            VlcError::InvalidArg(format!(
                "plane transform order {order} exceeds max {PLANE_TRANSFORM_MAX_ORDER}"
            ))
        })
    }

    /// Executes the horizontal-flip callback for `order`.
    pub fn apply_hflip(
        &self,
        order: usize,
        dst: &mut [u8],
        dst_stride: isize,
        src: &[u8],
        src_stride: isize,
        width: usize,
        height: usize,
    ) -> VlcResult<()> {
        let cb = self.hflip_for_order(order)?;
        cb(dst, dst_stride, src, src_stride, width, height);
        Ok(())
    }

    /// Executes the transpose callback for `order`.
    pub fn apply_transpose(
        &self,
        order: usize,
        dst: &mut [u8],
        dst_stride: isize,
        src: &[u8],
        src_stride: isize,
        src_width: usize,
        src_height: usize,
    ) -> VlcResult<()> {
        let cb = self.transpose_for_order(order)?;
        cb(dst, dst_stride, src, src_stride, src_width, src_height);
        Ok(())
    }
}

impl Default for PlaneTransforms {
    fn default() -> Self {
        Self::scalar()
    }
}

/// Computes a non-negative byte offset for `index * stride + pixel * bpp`.
fn checked_byte_offset(index: usize, stride: isize, pixel: usize, bpp: usize) -> Option<usize> {
    let idx = isize::try_from(index).ok()?;
    let row_off = idx.checked_mul(stride)?;
    let pix_off = isize::try_from(pixel.checked_mul(bpp)?).ok()?;
    usize::try_from(row_off.checked_add(pix_off)?).ok()
}

/// Portable scalar horizontal flip for pixels of `BPP` bytes.
pub fn hflip_bytes<const BPP: usize>(
    dst: &mut [u8],
    dst_stride: isize,
    src: &[u8],
    src_stride: isize,
    width: usize,
    height: usize,
) {
    if width == 0 || height == 0 || BPP == 0 || src_stride < 0 || dst_stride < 0 {
        return;
    }

    let Some(row_bytes) = width.checked_mul(BPP) else {
        return;
    };
    let Some(last_src_row) = checked_byte_offset(height - 1, src_stride, 0, BPP) else {
        return;
    };
    let Some(last_dst_row) = checked_byte_offset(height - 1, dst_stride, 0, BPP) else {
        return;
    };
    if last_src_row
        .checked_add(row_bytes)
        .is_none_or(|end| end > src.len())
        || last_dst_row
            .checked_add(row_bytes)
            .is_none_or(|end| end > dst.len())
    {
        return;
    }

    for y in 0..height {
        let Some(src_row) = checked_byte_offset(y, src_stride, 0, BPP) else {
            return;
        };
        let Some(dst_row) = checked_byte_offset(y, dst_stride, 0, BPP) else {
            return;
        };

        for x in 0..width {
            let src_off = src_row + x * BPP;
            let dst_off = dst_row + (width - 1 - x) * BPP;
            dst[dst_off..dst_off + BPP].copy_from_slice(&src[src_off..src_off + BPP]);
        }
    }
}

/// Portable scalar transpose for pixels of `BPP` bytes.
pub fn transpose_bytes<const BPP: usize>(
    dst: &mut [u8],
    dst_stride: isize,
    src: &[u8],
    src_stride: isize,
    src_width: usize,
    src_height: usize,
) {
    if src_width == 0 || src_height == 0 || BPP == 0 || src_stride < 0 || dst_stride < 0 {
        return;
    }

    let Some(src_row_bytes) = src_width.checked_mul(BPP) else {
        return;
    };
    let Some(dst_row_bytes) = src_height.checked_mul(BPP) else {
        return;
    };
    let Some(last_src_row) = checked_byte_offset(src_height - 1, src_stride, 0, BPP) else {
        return;
    };
    let Some(last_dst_row) = checked_byte_offset(src_width - 1, dst_stride, 0, BPP) else {
        return;
    };
    if last_src_row
        .checked_add(src_row_bytes)
        .is_none_or(|end| end > src.len())
        || last_dst_row
            .checked_add(dst_row_bytes)
            .is_none_or(|end| end > dst.len())
    {
        return;
    }

    for y in 0..src_height {
        for x in 0..src_width {
            let Some(src_off) = checked_byte_offset(y, src_stride, x, BPP) else {
                return;
            };
            let Some(dst_off) = checked_byte_offset(x, dst_stride, y, BPP) else {
                return;
            };
            dst[dst_off..dst_off + BPP].copy_from_slice(&src[src_off..src_off + BPP]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_order_bounds_match_upstream() {
        assert_eq!(PLANE_TRANSFORM_MAX_ORDER, 3);
        assert_eq!(PLANE_TRANSFORM_ORDER_COUNT, 4);

        let table = PlaneTransforms::default();
        for order in 0..=PLANE_TRANSFORM_MAX_ORDER {
            assert!(table.hflip_for_order(order).is_ok());
            assert!(table.transpose_for_order(order).is_ok());
        }
        assert!(matches!(
            table.hflip_for_order(PLANE_TRANSFORM_MAX_ORDER + 1),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            table.transpose_for_order(PLANE_TRANSFORM_MAX_ORDER + 1),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn hflip_8bit_and_32bit_with_padding_strides() {
        let table = PlaneTransforms::scalar();

        // 3x2 8-bit plane with src_stride=4, dst_stride=5
        let src8 = [
            10, 20, 30, 0xFF,
            40, 50, 60, 0xFF,
        ];
        let mut dst8 = [0u8; 10];
        table
            .apply_hflip(0, &mut dst8, 5, &src8, 4, 3, 2)
            .expect("order 0 hflip");
        assert_eq!(&dst8[0..3], &[30, 20, 10]);
        assert_eq!(&dst8[5..8], &[60, 50, 40]);

        // 2x2 32-bit (RGBA) plane, order = 2 (4 bytes/pixel)
        let src32 = [
            1, 2, 3, 4, 5, 6, 7, 8,
            9, 10, 11, 12, 13, 14, 15, 16,
        ];
        let mut dst32 = [0u8; 16];
        table
            .apply_hflip(2, &mut dst32, 8, &src32, 8, 2, 2)
            .expect("order 2 hflip");
        assert_eq!(
            dst32,
            [
                5, 6, 7, 8, 1, 2, 3, 4,
                13, 14, 15, 16, 9, 10, 11, 12,
            ]
        );
    }

    #[test]
    fn transpose_16bit_and_64bit_planes() {
        let table = PlaneTransforms::scalar();

        // 3x2 16-bit pixels (order = 1) -> 2x3 transposed
        let src16 = [
            1, 1, 2, 2, 3, 3,
            4, 4, 5, 5, 6, 6,
        ];
        let mut dst16 = [0u8; 12];
        table
            .apply_transpose(1, &mut dst16, 4, &src16, 6, 3, 2)
            .expect("order 1 transpose");
        assert_eq!(
            dst16,
            [
                1, 1, 4, 4,
                2, 2, 5, 5,
                3, 3, 6, 6,
            ]
        );

        // 2x1 64-bit pixels (order = 3) -> 1x2 transposed
        let src64 = [
            1, 2, 3, 4, 5, 6, 7, 8,
            11, 12, 13, 14, 15, 16, 17, 18,
        ];
        let mut dst64 = [0u8; 16];
        table
            .apply_transpose(3, &mut dst64, 8, &src64, 16, 2, 1)
            .expect("order 3 transpose");
        assert_eq!(dst64, src64);
    }

    #[test]
    fn zero_dimensions_and_invalid_strides_are_noops() {
        let table = PlaneTransforms::scalar();
        let src = [1u8, 2, 3, 4];
        let mut dst = [9u8; 4];

        table
            .apply_hflip(0, &mut dst, 2, &src, 2, 0, 2)
            .expect("zero width");
        assert_eq!(dst, [9u8; 4]);

        table
            .apply_transpose(0, &mut dst, -2, &src, 2, 2, 2)
            .expect("negative stride safely ignored");
        assert_eq!(dst, [9u8; 4]);
    }
}
