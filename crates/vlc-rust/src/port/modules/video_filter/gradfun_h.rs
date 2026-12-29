//! Pure-Rust port of `videolan/vlc` `modules/video_filter/gradfun.h`.
//!
//! Copyright (c) 2010 Nolan Lum <nol888@gmail.com>
//! Copyright (c) 2009 Loren Merritt <lorenm@u.washignton.edu>
//!
//! Originally part of Libav / VLC's `gradfun` video filter.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), matching upstream `modules/video_filter/gradfun.h`.
//!
//! # Debanding algorithm (from `gradfun2db` by prunedtree)
//!
//! 1. Compute a separable 2D box blur over the plane at higher precision.
//! 2. For each pixel, if it is within `thresh` of the blurred value, pull it
//!    closer to the blurred estimate using a quadratic falloff weight, leaving
//!    high-contrast detail edges untouched.
//! 3. Apply an 8x8 ordered dither matrix and round/clamp back to 8-bit.
//!
//! Note: Upstream x86 inline-assembly kernels (`filter_line_ssse3`,
//! `blur_line_sse2`) are replaced by the portable safe Rust scalar kernels
//! [`filter_line_c`] and [`blur_line_c`].

use crate::prelude::*;

/// Constant vector of 127s (`pw_7f`), used in threshold weight clamping.
pub const PW_7F: [u16; 8] = [127; 8];

/// Constant vector of 255s (`pw_ff`), used in 8-bit pixel unpacking.
pub const PW_FF: [u16; 8] = [255; 8];

/// 8x8 ordered dither matrix (`dither[8][8]`), scaled to 7-bit fractional space (`0..=126`).
pub const DITHER: [[u16; 8]; 8] = [
    [0, 96, 24, 120, 6, 102, 30, 126],
    [64, 32, 88, 56, 70, 38, 94, 62],
    [16, 112, 8, 104, 22, 118, 14, 110],
    [80, 48, 72, 40, 86, 54, 78, 46],
    [4, 100, 28, 124, 2, 98, 26, 122],
    [68, 36, 92, 60, 66, 34, 90, 58],
    [20, 116, 12, 108, 18, 114, 10, 106],
    [84, 52, 76, 44, 82, 50, 74, 42],
];

/// Line-filtering kernel callback matching `vf_priv_s::filter_line`.
pub type FilterLineFn =
    fn(dst: &mut [u8], src: &[u8], dc: &[u16], width: usize, thresh: i32, dithers: &[u16; 8]);

/// Vertical 2-row box-blur accumulation kernel callback matching `vf_priv_s::blur_line`.
pub type BlurLineFn =
    fn(dc: &mut [u16], buf: &mut [u16], buf1: &[u16], src: &[u8], sstride: usize, width: usize);

/// Private filter context state (`struct vf_priv_s`).
#[derive(Debug, Clone)]
pub struct VfPriv {
    /// Debanding threshold parameter (`thresh`).
    pub thresh: i32,
    /// Box-blur radius (`radius`).
    pub radius: i32,
    /// Scratch buffer holding the `dc` row and circular `buf` rows (`buf`).
    pub buf: Vec<u16>,
    /// Line-filtering kernel (`filter_line`).
    pub filter_line: FilterLineFn,
    /// Line-blurring kernel (`blur_line`).
    pub blur_line: BlurLineFn,
}

impl Default for VfPriv {
    fn default() -> Self {
        Self {
            thresh: 0,
            radius: 0,
            buf: Vec::new(),
            filter_line: filter_line_c,
            blur_line: blur_line_c,
        }
    }
}

impl VfPriv {
    /// Creates a new `VfPriv` context using the portable safe Rust kernels.
    pub fn new(thresh: i32, radius: i32) -> Self {
        Self {
            thresh,
            radius,
            buf: Vec::new(),
            filter_line: filter_line_c,
            blur_line: blur_line_c,
        }
    }

    /// Overrides the line-filter and line-blur kernel functions.
    pub fn with_kernels(mut self, filter_line: FilterLineFn, blur_line: BlurLineFn) -> Self {
        self.filter_line = filter_line;
        self.blur_line = blur_line;
        self
    }

    /// Computes the minimum `buf` element count required for `filter_plane`
    /// at the given `width` and blur `radius`.
    pub fn required_buf_len(width: usize, radius: usize) -> usize {
        let bstride = ((width + 15) & !15) / 2;
        let dc_pad = (radius / 2).max(16);
        let dc_len = bstride.max(radius) + 16;
        dc_pad + dc_len + radius * bstride
    }

    /// Ensures `self.buf` is allocated and zeroed for at least `width` and `radius`.
    pub fn alloc_buf(&mut self, width: usize, radius: usize) {
        let len = Self::required_buf_len(width, radius);
        self.buf.resize(len, 0);
        self.buf.fill(0);
    }

    /// Convenience wrapper around [`filter_plane`].
    #[allow(clippy::too_many_arguments)]
    pub fn filter_plane(
        &mut self,
        dst: &mut [u8],
        src: &[u8],
        width: usize,
        height: usize,
        dstride: usize,
        sstride: usize,
        r: usize,
    ) -> VlcResult<()> {
        filter_plane(self, dst, src, width, height, dstride, sstride, r)
    }
}

/// Clips a signed 32-bit integer to `[0, 255]` (`av_clip_uint8`).
#[inline]
pub const fn av_clip_uint8(v: i32) -> u8 {
    if v < 0 {
        0
    } else if v > 255 {
        255
    } else {
        v as u8
    }
}

/// Portable scalar line-debanding and ordered-dithering kernel (`filter_line_c`).
///
/// Each pixel is scaled to 15-bit range (`src[x] << 7`) and blended toward its
/// local box-blurred estimate `dc` according to `thresh`, then dithered with
/// `dithers[x & 7]` and clipped back to 8-bit.
pub fn filter_line_c(
    dst: &mut [u8],
    src: &[u8],
    dc: &[u16],
    width: usize,
    thresh: i32,
    dithers: &[u16; 8],
) {
    let mut dc_idx = 0usize;
    for x in 0..width {
        let pix = i32::from(src[x]) << 7;
        let delta = i32::from(dc[dc_idx]) - pix;
        let m = ((i64::from(delta.abs()) * i64::from(thresh)) >> 16) as i32;
        let m = (127 - m).max(0);
        let m = ((i64::from(m) * i64::from(m) * i64::from(delta)) >> 14) as i32;
        let dithered = pix + m + i32::from(dithers[x & 7]);
        dst[x] = av_clip_uint8(dithered >> 7);
        // Preserves C `for (int x = 0; x < width; x++, dc += x & 1)` comma-operator order.
        dc_idx += (x + 1) & 1;
    }
}

/// Portable scalar 2x2-block vertical running-sum kernel (`blur_line_c`).
///
/// Accumulates 2x2 pixel blocks from two adjacent `src` rows onto `buf1`,
/// stores the new modular 16-bit running sum in `buf`, and writes the vertical
/// window difference `new_sum - old_sum` to `dc`.
pub fn blur_line_c(
    dc: &mut [u16],
    buf: &mut [u16],
    buf1: &[u16],
    src: &[u8],
    sstride: usize,
    width: usize,
) {
    for x in 0..width {
        let two_x = 2 * x;
        let v = u32::from(buf1[x])
            + u32::from(src[two_x])
            + u32::from(src[two_x + 1])
            + u32::from(src[two_x + sstride])
            + u32::from(src[two_x + 1 + sstride]);
        let old = buf[x];
        let v16 = v as u16;
        buf[x] = v16;
        dc[x] = v16.wrapping_sub(old);
    }
}

/// Copies up to 2 source rows into `scratch`, clamping the second row when
/// `row + 1 >= height` so odd-height or tiny-height planes never read out of bounds.
fn fill_clamped_row_pair(
    scratch: &mut Vec<u8>,
    src: &[u8],
    height: usize,
    width: usize,
    sstride: usize,
    row: usize,
) {
    let needed = sstride + width;
    if scratch.len() < needed {
        scratch.resize(needed, 0);
    }
    let r0 = row.min(height - 1);
    let r1 = (row + 1).min(height - 1);
    scratch[..width].copy_from_slice(&src[r0 * sstride..r0 * sstride + width]);
    scratch[sstride..sstride + width].copy_from_slice(&src[r1 * sstride..r1 * sstride + width]);
}

/// Invokes `ctx.blur_line` with a 2-row slice from `src` starting at `row`,
/// borrowing directly in the common case (`row + 1 < height`) and falling back
/// to `row_scratch` at clamped edges.
#[allow(clippy::too_many_arguments)]
fn call_blur_line(
    blur_line: BlurLineFn,
    dc: &mut [u16],
    buf0: &mut [u16],
    buf1: &[u16],
    src: &[u8],
    height: usize,
    width: usize,
    sstride: usize,
    row: usize,
    half_w: usize,
    row_scratch: &mut Vec<u8>,
) {
    if row + 1 < height {
        blur_line(dc, buf0, buf1, &src[row * sstride..], sstride, half_w);
    } else {
        fill_clamped_row_pair(row_scratch, src, height, width, sstride, row);
        blur_line(dc, buf0, buf1, row_scratch, sstride, half_w);
    }
}

/// Applies the gradfun debanding filter across an entire 8-bit plane (`filter_plane`).
///
/// `r` is the box-blur radius (in pixels, must be `> 0`). `dstride` and `sstride`
/// are the row strides in bytes for `dst` and `src`, respectively.
#[allow(clippy::too_many_arguments)]
pub fn filter_plane(
    ctx: &mut VfPriv,
    dst: &mut [u8],
    src: &[u8],
    width: usize,
    height: usize,
    dstride: usize,
    sstride: usize,
    r: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    if r == 0 {
        return Err(VlcError::InvalidArg(
            "gradfun blur radius r must be > 0".to_string(),
        ));
    }
    if dstride < width {
        return Err(VlcError::InvalidArg(format!(
            "dstride ({dstride}) must be >= width ({width})"
        )));
    }
    if sstride < width {
        return Err(VlcError::InvalidArg(format!(
            "sstride ({sstride}) must be >= width ({width})"
        )));
    }
    let min_dst_len = (height - 1) * dstride + width;
    if dst.len() < min_dst_len {
        return Err(VlcError::InvalidArg(format!(
            "dst slice length ({}) smaller than required ({min_dst_len})",
            dst.len()
        )));
    }
    let min_src_len = (height - 1) * sstride + width;
    if src.len() < min_src_len {
        return Err(VlcError::InvalidArg(format!(
            "src slice length ({}) smaller than required ({min_src_len})",
            src.len()
        )));
    }

    let bstride = ((width + 15) & !15) / 2;
    let half_w = width / 2;
    let dc_factor = (1u64 << 21) / ((r * r) as u64);
    let dc_pad = (r / 2).max(16);
    let dc_len = bstride.max(r) + 16;
    let required_len = dc_pad + dc_len + r * bstride;
    if ctx.buf.len() < required_len {
        ctx.buf.resize(required_len, 0);
    }

    let dc_base = dc_pad;
    let buf_base = dc_pad + dc_len;
    let thresh = ctx.thresh;
    let blur_line = ctx.blur_line;
    let filter_line = ctx.filter_line;

    // Zero left padding and `dc` (which in C also serves as the zeroed `buf[-1]` row).
    ctx.buf[..buf_base].fill(0);

    let mut row_scratch = Vec::new();
    let zero_row = vec![0u16; bstride];
    let mut scratch_buf1 = Vec::new();

    for y in 0..r {
        let (head, buf_region) = ctx.buf.split_at_mut(buf_base);
        let dc_region = &mut head[dc_base..];
        if y == 0 {
            let buf0 = &mut buf_region[..bstride];
            call_blur_line(
                blur_line,
                dc_region,
                buf0,
                &zero_row,
                src,
                height,
                width,
                sstride,
                0,
                half_w,
                &mut row_scratch,
            );
        } else {
            let (before, after) = buf_region.split_at_mut(y * bstride);
            let buf1 = &before[(y - 1) * bstride..y * bstride];
            let buf0 = &mut after[..bstride];
            call_blur_line(
                blur_line,
                dc_region,
                buf0,
                buf1,
                src,
                height,
                width,
                sstride,
                2 * y,
                half_w,
                &mut row_scratch,
            );
        }
    }

    let mut y = r;
    loop {
        if y + r < height {
            let mod_idx = ((y + r) / 2) % r;
            let prev_idx = if mod_idx != 0 { mod_idx - 1 } else { r - 1 };

            {
                let (head, buf_region) = ctx.buf.split_at_mut(buf_base);
                let dc_region = &mut head[dc_base..];
                if mod_idx == prev_idx {
                    // Only reachable when r == 1: copy previous row before overwriting.
                    scratch_buf1.resize(bstride, 0);
                    scratch_buf1.copy_from_slice(&buf_region[..bstride]);
                    let buf0 = &mut buf_region[..bstride];
                    call_blur_line(
                        blur_line,
                        dc_region,
                        buf0,
                        &scratch_buf1,
                        src,
                        height,
                        width,
                        sstride,
                        y + r,
                        half_w,
                        &mut row_scratch,
                    );
                } else if prev_idx < mod_idx {
                    let (before, after) = buf_region.split_at_mut(mod_idx * bstride);
                    let buf1 = &before[prev_idx * bstride..(prev_idx + 1) * bstride];
                    let buf0 = &mut after[..bstride];
                    call_blur_line(
                        blur_line,
                        dc_region,
                        buf0,
                        buf1,
                        src,
                        height,
                        width,
                        sstride,
                        y + r,
                        half_w,
                        &mut row_scratch,
                    );
                } else {
                    let (before, after) = buf_region.split_at_mut(prev_idx * bstride);
                    let buf0 = &mut before[mod_idx * bstride..(mod_idx + 1) * bstride];
                    let buf1 = &after[..bstride];
                    call_blur_line(
                        blur_line,
                        dc_region,
                        buf0,
                        buf1,
                        src,
                        height,
                        width,
                        sstride,
                        y + r,
                        half_w,
                        &mut row_scratch,
                    );
                }
            }

            let mut v: i64 = 0;
            let mut x: usize = 0;
            while x < r {
                v += i64::from(ctx.buf[dc_base + x]);
                x += 1;
            }
            while x < half_w {
                v += i64::from(ctx.buf[dc_base + x]) - i64::from(ctx.buf[dc_base + x - r]);
                ctx.buf[dc_base + x - r] = ((v as u64 * dc_factor) >> 16) as u16;
                x += 1;
            }
            let end_x = (width + r + 1) / 2;
            while x < end_x {
                ctx.buf[dc_base + x - r] = ((v as u64 * dc_factor) >> 16) as u16;
                x += 1;
            }
            let left_pad = r / 2;
            let dc0 = ctx.buf[dc_base];
            for pad_i in 0..left_pad {
                ctx.buf[dc_base - left_pad + pad_i] = dc0;
            }
        }

        let dc_slice = &ctx.buf[dc_base - r / 2..dc_base + dc_len];
        if y == r {
            for y0 in 0..r.min(height) {
                filter_line(
                    &mut dst[y0 * dstride..y0 * dstride + width],
                    &src[y0 * sstride..y0 * sstride + width],
                    dc_slice,
                    width,
                    thresh,
                    &DITHER[y0 & 7],
                );
            }
        }
        if y >= height {
            break;
        }
        filter_line(
            &mut dst[y * dstride..y * dstride + width],
            &src[y * sstride..src.len().min(y * sstride + width)],
            dc_slice,
            width,
            thresh,
            &DITHER[y & 7],
        );
        y += 1;
        if y >= height {
            break;
        }
        filter_line(
            &mut dst[y * dstride..y * dstride + width],
            &src[y * sstride..src.len().min(y * sstride + width)],
            dc_slice,
            width,
            thresh,
            &DITHER[y & 7],
        );
        y += 1;
        if y >= height {
            break;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_dither_matrix() {
        assert_eq!(PW_7F, [127; 8]);
        assert_eq!(PW_FF, [255; 8]);

        // Verify all 64 even integers 0, 2, ..., 126 appear once in the 8x8 dither matrix.
        let mut seen = [false; 64];
        for row in &DITHER {
            for &val in row {
                assert_eq!(val % 2, 0);
                let idx = (val / 2) as usize;
                assert!(idx < 64);
                assert!(!seen[idx]);
                seen[idx] = true;
            }
        }
        assert!(seen.iter().all(|&v| v));
    }

    #[test]
    fn test_blur_line_c_and_modular_wrap() {
        let src = [10u8, 20, 30, 40, 50, 60, 70, 80];
        let buf1 = [65_500u16, 100];
        let mut buf = [65_400u16, 50];
        let mut dc = [0u16; 2];

        blur_line_c(&mut dc, &mut buf, &buf1, &src, 4, 2);

        // x = 0: 65500 + (10 + 20 + 50 + 60) = 65640 -> mod 65536 = 104
        // dc[0] = 104 - 65400 (mod 65536) = 240 (exact sum 65640 - 65400)
        assert_eq!(buf[0], 104);
        assert_eq!(dc[0], 240);

        // x = 1: 100 + (30 + 40 + 70 + 80) = 320; dc[1] = 320 - 50 = 270
        assert_eq!(buf[1], 320);
        assert_eq!(dc[1], 270);
    }

    #[test]
    fn test_filter_line_c_smooths_shallow_and_preserves_sharp_edge() {
        let src = [100u8; 8];
        let mut dst = [0u8; 8];
        let dithers = DITHER[0];

        // Shallow difference: dc = 104 << 7 = 13312 vs pix = 100 << 7 = 12800 (delta = 512).
        // With thresh = 4096, m = (512 * 4096) >> 16 = 32 => weight = 127 - 32 = 95 => pulls up.
        let dc_shallow = [104u16 << 7; 5];
        filter_line_c(&mut dst, &src, &dc_shallow, 8, 4096, &dithers);
        assert!(dst.iter().all(|&p| p > 100 && p <= 104));

        // Sharp edge: dc = 250 << 7 (delta = 19200), thresh = 1024 -> (19200 * 1024) >> 16 = 300 >= 127.
        // Weight m becomes 0, so pixels remain unchanged at 100.
        let dc_sharp = [250u16 << 7; 5];
        filter_line_c(&mut dst, &src, &dc_sharp, 8, 1024, &dithers);
        assert_eq!(dst, [100u8; 8]);
    }

    #[test]
    fn test_filter_plane_constant_and_banded_gradient() {
        let w = 16;
        let h = 16;
        let r = 4;

        // Constant plane of value 100 should remain 100 everywhere (zero bias).
        let src_const = vec![100u8; w * h];
        let mut dst_const = vec![0u8; w * h];
        let mut ctx = VfPriv::new(2048, r as i32);
        ctx.alloc_buf(w, r);
        filter_plane(&mut ctx, &mut dst_const, &src_const, w, h, w, w, r).unwrap();
        assert!(dst_const.iter().all(|&p| p == 100));

        // Two-band step (96 on left half, 104 on right half) should smoothly blend near x = 8.
        let mut src_band = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                src_band[y * w + x] = if x < w / 2 { 96 } else { 104 };
            }
        }
        let mut dst_band = vec![0u8; w * h];
        filter_plane(&mut ctx, &mut dst_band, &src_band, w, h, w, w, r).unwrap();
        let mid_row = &dst_band[8 * w..9 * w];
        assert!(mid_row[7] > 96 && mid_row[8] < 104);
    }

    #[test]
    fn test_filter_plane_validation_and_odd_dimensions() {
        let mut ctx = VfPriv::new(2048, 4);

        // Empty plane is a no-op.
        assert!(filter_plane(&mut ctx, &mut [], &[], 0, 16, 0, 0, 4).is_ok());

        // Zero radius is rejected.
        let mut dst = vec![0u8; 16 * 16];
        let src = vec![128u8; 16 * 16];
        assert!(matches!(
            filter_plane(&mut ctx, &mut dst, &src, 16, 16, 16, 16, 0),
            Err(VlcError::InvalidArg(_))
        ));

        // Stride smaller than width is rejected.
        assert!(matches!(
            filter_plane(&mut ctx, &mut dst, &src, 16, 16, 15, 16, 4),
            Err(VlcError::InvalidArg(_))
        ));

        // Odd dimensions with padding stride work cleanly without panicking.
        let w = 19;
        let h = 17;
        let stride = 24;
        let src_odd = vec![120u8; h * stride];
        let mut dst_odd = vec![0u8; h * stride];
        filter_plane(&mut ctx, &mut dst_odd, &src_odd, w, h, stride, stride, 4).unwrap();
        for y in 0..h {
            assert!(dst_odd[y * stride..y * stride + w].iter().all(|&p| p == 120));
        }
    }
}
