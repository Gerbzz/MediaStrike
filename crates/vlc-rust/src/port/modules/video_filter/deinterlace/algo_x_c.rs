//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/algo_x.c`
//! and `modules/video_filter/deinterlace/algo_x.h`.
//!
//! Original C implementation:
//! Copyright (C) 2000-2011 VLC authors and VideoLAN
//! Author: Laurent Aimar <fenrir@videolan.org>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).
//!
//! Implements the "X" deinterlacing algorithm:
//! - Divides each plane into 8x8 macroblocks plus remainder (`NxN`) edge bands.
//! - Classifies each 8x8 block as progressive or interlaced via field vs. frame
//!   sum-of-squared-differences (`XDeint8x8DetectC`).
//! - Progressive 8x8 blocks are merged with a `(1, 6, 1)` vertical filter
//!   (`XDeint8x8MergeC`).
//! - Interlaced 8x8 blocks use simple `(1, 0, 1)` interpolation on horizontal
//!   border blocks (`XDeint8x8FieldEC`) and edge-oriented directional
//!   interpolation on interior blocks (`XDeint8x8FieldC`).
//! - Remainder blocks (`i_modx`, `i_mody`) fall back to `XDeintNxN`.

use crate::prelude::*;

/// Macroblock dimension used by the "X" deinterlacer.
pub const X_DEINT_BLOCK_SIZE: usize = 8;

/// Minimum frame-difference energy (`fr > 32`) required in `XDeint8x8DetectC`
/// before a line pair votes as interlaced.
pub const X_DEINT_8X8_FR_THRESHOLD: i32 = 32;

/// Minimal filter context mirroring `filter_t` for `RenderX`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DeinterlaceFilter;

/// Single image plane mirroring VLC's `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeinterlacePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl DeinterlacePlane {
    /// Allocates a zero-initialized plane buffer with the given dimensions.
    pub fn new(visible_pitch: usize, visible_lines: usize, pitch: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let len = pitch.checked_mul(visible_lines).ok_or_else(|| {
            VlcError::InvalidArg("plane buffer size overflow".to_string())
        })?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Wraps an existing pixel buffer, validating pitch and minimum byte length.
    pub fn from_pixels(
        pixels: Vec<u8>,
        visible_pitch: usize,
        visible_lines: usize,
        pitch: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        if visible_lines > 0 && visible_pitch > 0 {
            let min_len = (visible_lines - 1)
                .checked_mul(pitch)
                .and_then(|v| v.checked_add(visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane size overflow".to_string()))?;
            if pixels.len() < min_len {
                return Err(VlcError::InvalidArg(format!(
                    "pixel buffer too small: {} < {}",
                    pixels.len(),
                    min_len
                )));
            }
        }
        Ok(Self {
            pixels,
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Total number of complete/accessible rows backed by `pixels`.
    #[inline]
    fn backed_lines(&self) -> usize {
        if self.pitch == 0 {
            self.visible_lines
        } else {
            let full_rows = self.pixels.len() / self.pitch;
            let rem = self.pixels.len() % self.pitch;
            if rem >= self.visible_pitch && self.visible_pitch > 0 {
                full_rows + 1
            } else {
                full_rows
            }
        }
    }
}

/// Multi-plane picture container mirroring VLC's `picture_t`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeinterlacePicture {
    pub planes: Vec<DeinterlacePlane>,
}

impl DeinterlacePicture {
    /// Creates a picture from its constituent planes.
    pub fn new(planes: Vec<DeinterlacePlane>) -> Self {
        Self { planes }
    }
}

/// Squared difference helper (`ssd(a) = a * a`).
#[inline]
pub const fn ssd(a: i32) -> i32 {
    a * a
}

/// Detects whether an 8x8 block at `(bx, by)` is interlaced (`XDeint8x8DetectC`).
///
/// Examines 4 line pairs (`y = 0, 2, 4, 6`) comparing frame-adjacent line
/// differences (`fr`) against same-field differences (`ff`), accessing up to
/// row `by + 9` when available in the plane buffer.
#[inline]
pub fn x_deint_8x8_detect(
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    available_lines: usize,
) -> bool {
    if available_lines == 0 {
        return false;
    }
    let max_row = available_lines - 1;
    let mut fc = 0i32;

    for y in (0..7).step_by(2) {
        let r0 = (by + y).min(max_row) * i_src + bx;
        let r1 = (by + y + 1).min(max_row) * i_src + bx;
        let r2 = (by + y + 2).min(max_row) * i_src + bx;
        let r3 = (by + y + 3).min(max_row) * i_src + bx;

        let mut ff = 0i32;
        let mut fr = 0i32;
        for x in 0..8 {
            let p0 = src[r0 + x] as i32;
            let p1 = src[r1 + x] as i32;
            let p2 = src[r2 + x] as i32;
            let p3 = src[r3 + x] as i32;

            fr += ssd(p0 - p1) + ssd(p1 - p2);
            ff += ssd(p0 - p2) + ssd(p1 - p3);
        }
        if ff < (6 * fr) / 8 && fr > X_DEINT_8X8_FR_THRESHOLD {
            fc += 1;
        }
    }

    fc >= 1
}

/// Progressive 8x8 merge using a `(1, 6, 1)` vertical filter (`XDeint8x8MergeC`).
#[inline]
pub fn x_deint_8x8_merge(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
) {
    for y in (0..8).step_by(2) {
        let d0 = (by + y) * i_dst + bx;
        let d1 = (by + y + 1) * i_dst + bx;
        let s0 = (by + y) * i_src + bx;
        let s1 = (by + y + 1) * i_src + bx;
        let s2 = (by + y + 2) * i_src + bx;

        dst[d0..d0 + 8].copy_from_slice(&src[s0..s0 + 8]);

        for x in 0..8 {
            let val = (src[s0 + x] as i32 + 6 * (src[s1 + x] as i32) + src[s2 + x] as i32 + 4) >> 3;
            dst[d1 + x] = val as u8;
        }
    }
}

/// Simple `(1, 0, 1)` field interpolation for border 8x8 blocks (`XDeint8x8FieldEC`).
#[inline]
pub fn x_deint_8x8_field_e(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
) {
    for y in (0..8).step_by(2) {
        let d0 = (by + y) * i_dst + bx;
        let d1 = (by + y + 1) * i_dst + bx;
        let s0 = (by + y) * i_src + bx;
        let s2 = (by + y + 2) * i_src + bx;

        dst[d0..d0 + 8].copy_from_slice(&src[s0..s0 + 8]);

        for x in 0..8 {
            dst[d1 + x] = ((src[s0 + x] as i32 + src[s2 + x] as i32) >> 1) as u8;
        }
    }
}

/// Edge-oriented directional interpolation for interior 8x8 blocks (`XDeint8x8FieldC`).
///
/// Requires at least 4 pixels to the left (`bx >= 4`) and 5 pixels to the right
/// of the 8-pixel block (`bx + 12 < visible_pitch`). Falls back to
/// [`x_deint_8x8_field_e`] if horizontal margins are insufficient.
#[inline]
pub fn x_deint_8x8_field(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    visible_pitch: usize,
) {
    if bx < 4 || bx + 13 > visible_pitch {
        x_deint_8x8_field_e(dst, i_dst, src, i_src, bx, by);
        return;
    }

    for y in (0..8).step_by(2) {
        let d0 = (by + y) * i_dst + bx;
        let d1 = (by + y + 1) * i_dst + bx;
        let s0 = (by + y) * i_src;
        let s2 = (by + y + 2) * i_src;

        dst[d0..d0 + 8].copy_from_slice(&src[s0 + bx..s0 + bx + 8]);

        for x in 0..8 {
            let px = bx + x;

            let c0: i32 = (-4_isize..=3)
                .map(|k| {
                    let a = src[s0 + px.wrapping_add_signed(k)] as i32;
                    let b = src[s2 + px.wrapping_add_signed(k + 2)] as i32;
                    (a - b).abs()
                })
                .sum();

            let c1: i32 = (-3_isize..=4)
                .map(|k| {
                    let a = src[s0 + px.wrapping_add_signed(k)] as i32;
                    let b = src[s2 + px.wrapping_add_signed(k)] as i32;
                    (a - b).abs()
                })
                .sum();

            let c2: i32 = (-2_isize..=5)
                .map(|k| {
                    let a = src[s0 + px.wrapping_add_signed(k)] as i32;
                    let b = src[s2 + px.wrapping_add_signed(k - 2)] as i32;
                    (a - b).abs()
                })
                .sum();

            dst[d1 + x] = if c0 < c1 && c1 <= c2 {
                ((src[s0 + px - 1] as i32 + src[s2 + px + 1] as i32) >> 1) as u8
            } else if c2 < c1 && c1 <= c0 {
                ((src[s0 + px + 1] as i32 + src[s2 + px - 1] as i32) >> 1) as u8
            } else {
                ((src[s0 + px] as i32 + src[s2 + px] as i32) >> 1) as u8
            };
        }
    }
}

/// Arbitrary `NxN` block interlacing detector (`XDeintNxNDetect`).
#[inline]
pub fn x_deint_nxn_detect(
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    width: usize,
    height: usize,
) -> bool {
    let mut ff = 0i32;
    let mut fr = 0i32;
    let mut fc = 0i32;

    for y in (0..height.saturating_sub(2)).step_by(2) {
        let s0 = (by + y) * i_src + bx;
        let s1 = (by + y + 1) * i_src + bx;
        let s2 = (by + y + 2) * i_src + bx;

        for x in 0..width {
            let p0 = src[s0 + x] as i32;
            let p1 = src[s1 + x] as i32;
            let p2 = src[s2 + x] as i32;
            fr += ssd(p0 - p1);
            ff += ssd(p0 - p2);
        }
        if ff < fr && fr > (width as i32) / 2 {
            fc += 1;
        }
    }

    fc >= 2
}

/// Progressive `NxN` frame-mode deinterlacer (`XDeintNxNFrame`).
#[inline]
pub fn x_deint_nxn_frame(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    width: usize,
    height: usize,
) {
    for y in (0..height).step_by(2) {
        let d0 = (by + y) * i_dst + bx;
        let s0 = (by + y) * i_src + bx;
        dst[d0..d0 + width].copy_from_slice(&src[s0..s0 + width]);

        if y + 1 < height {
            let d1 = (by + y + 1) * i_dst + bx;
            let s1 = (by + y + 1) * i_src + bx;
            if y + 2 < height {
                let s2 = (by + y + 2) * i_src + bx;
                for x in 0..width {
                    let val = (src[s0 + x] as i32
                        + 2 * (src[s1 + x] as i32)
                        + src[s2 + x] as i32
                        + 2)
                        >> 2;
                    dst[d1 + x] = val as u8;
                }
            } else {
                for x in 0..width {
                    dst[d1 + x] = ((src[s0 + x] as i32 + src[s1 + x] as i32) >> 1) as u8;
                }
            }
        }
    }
}

/// Interlaced `NxN` field-mode deinterlacer (`XDeintNxNField`).
#[inline]
pub fn x_deint_nxn_field(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    width: usize,
    height: usize,
) {
    for y in (0..height).step_by(2) {
        let d0 = (by + y) * i_dst + bx;
        let s0 = (by + y) * i_src + bx;
        dst[d0..d0 + width].copy_from_slice(&src[s0..s0 + width]);

        if y + 1 < height {
            let d1 = (by + y + 1) * i_dst + bx;
            if y + 2 < height {
                let s2 = (by + y + 2) * i_src + bx;
                for x in 0..width {
                    dst[d1 + x] = ((src[s0 + x] as i32 + src[s2 + x] as i32) >> 1) as u8;
                }
            } else {
                let s1 = (by + y + 1) * i_src + bx;
                for x in 0..width {
                    dst[d1 + x] = ((src[s0 + x] as i32 + src[s1 + x] as i32) >> 1) as u8;
                }
            }
        }
    }
}

/// Arbitrary `NxN` block deinterlacing (`XDeintNxN`).
#[inline]
pub fn x_deint_nxn(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    bx: usize,
    by: usize,
    width: usize,
    height: usize,
) {
    if width == 0 || height == 0 {
        return;
    }
    if x_deint_nxn_detect(src, i_src, bx, by, width, height) {
        x_deint_nxn_field(dst, i_dst, src, i_src, bx, by, width, height);
    } else {
        x_deint_nxn_frame(dst, i_dst, src, i_src, bx, by, width, height);
    }
}

/// Processes one horizontal band of 8-pixel-tall macroblocks (`XDeintBand8x8C`).
#[inline]
fn x_deint_band_8x8(
    dst: &mut [u8],
    i_dst: usize,
    src: &[u8],
    i_src: usize,
    by: usize,
    i_mbx: usize,
    i_modx: usize,
    visible_pitch: usize,
    available_lines: usize,
) {
    for x in 0..i_mbx {
        let bx = x * X_DEINT_BLOCK_SIZE;
        if x_deint_8x8_detect(src, i_src, bx, by, available_lines) {
            if x == 0 || x == i_mbx - 1 {
                x_deint_8x8_field_e(dst, i_dst, src, i_src, bx, by);
            } else {
                x_deint_8x8_field(dst, i_dst, src, i_src, bx, by, visible_pitch);
            }
        } else {
            x_deint_8x8_merge(dst, i_dst, src, i_src, bx, by);
        }
    }

    if i_modx > 0 {
        x_deint_nxn(
            dst,
            i_dst,
            src,
            i_src,
            i_mbx * X_DEINT_BLOCK_SIZE,
            by,
            i_modx,
            X_DEINT_BLOCK_SIZE,
        );
    }
}

/// Interpolating deinterlace filter "X" (`RenderX` in `algo_x.c`).
///
/// Works on an 8x8 macroblock basis across all planes of `pic`, copying the
/// even (top) field lines and reconstructing the odd (bottom) field lines into
/// `outpic`.
pub fn render_x(
    _filter: Option<&mut DeinterlaceFilter>,
    outpic: &mut DeinterlacePicture,
    pic: &DeinterlacePicture,
) -> VlcResult<()> {
    if outpic.planes.len() != pic.planes.len() {
        return Err(VlcError::InvalidArg(format!(
            "plane count mismatch: outpic has {}, pic has {}",
            outpic.planes.len(),
            pic.planes.len()
        )));
    }

    for (plane_idx, (out_plane, in_plane)) in
        outpic.planes.iter_mut().zip(pic.planes.iter()).enumerate()
    {
        let vis_lines = out_plane.visible_lines;
        let vis_pitch = out_plane.visible_pitch;

        if in_plane.visible_lines != vis_lines || in_plane.visible_pitch != vis_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx} dimension mismatch: in={}x{}, out={}x{}",
                in_plane.visible_pitch, in_plane.visible_lines, vis_pitch, vis_lines
            )));
        }

        if vis_lines == 0 || vis_pitch == 0 {
            continue;
        }

        if in_plane.pitch < vis_pitch || out_plane.pitch < vis_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx} pitch smaller than visible_pitch"
            )));
        }

        let in_min = (vis_lines - 1)
            .checked_mul(in_plane.pitch)
            .and_then(|v| v.checked_add(vis_pitch))
            .ok_or_else(|| VlcError::InvalidArg("input plane size overflow".to_string()))?;
        let out_min = (vis_lines - 1)
            .checked_mul(out_plane.pitch)
            .and_then(|v| v.checked_add(vis_pitch))
            .ok_or_else(|| VlcError::InvalidArg("output plane size overflow".to_string()))?;

        if in_plane.pixels.len() < in_min || out_plane.pixels.len() < out_min {
            return Err(VlcError::InvalidArg(format!(
                "plane {plane_idx} pixel buffer undersized"
            )));
        }

        let i_mby = (vis_lines + 7) / 8 - 1;
        let i_mbx = vis_pitch / 8;
        let i_mody = vis_lines - 8 * i_mby;
        let i_modx = vis_pitch - 8 * i_mbx;

        let i_dst = out_plane.pitch;
        let i_src = in_plane.pitch;
        let available_lines = in_plane.backed_lines().max(vis_lines);

        let dst = &mut out_plane.pixels;
        let src = &in_plane.pixels;

        for y in 0..i_mby {
            x_deint_band_8x8(
                dst,
                i_dst,
                src,
                i_src,
                8 * y,
                i_mbx,
                i_modx,
                vis_pitch,
                available_lines,
            );
        }

        if i_mody > 0 {
            let by = 8 * i_mby;
            for x in 0..i_mbx {
                x_deint_nxn(dst, i_dst, src, i_src, 8 * x, by, 8, i_mody);
            }
            if i_modx > 0 {
                x_deint_nxn(dst, i_dst, src, i_src, 8 * i_mbx, by, i_modx, i_mody);
            }
        }
    }

    Ok(())
}

/// Upstream C symbol alias for [`render_x`].
#[inline]
pub fn RenderX(
    filter: Option<&mut DeinterlaceFilter>,
    outpic: &mut DeinterlacePicture,
    pic: &DeinterlacePicture,
) -> VlcResult<()> {
    render_x(filter, outpic, pic)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progressive_vertical_ramp_uses_1_6_1_merge() {
        let w = 16;
        let h = 16;
        let mut src_pixels = vec![0u8; w * h];
        for y in 0..h {
            let val = (y as u8) * 10;
            src_pixels[y * w..(y + 1) * w].fill(val);
        }
        let pic = DeinterlacePicture::new(vec![
            DeinterlacePlane::from_pixels(src_pixels, w, h, w).unwrap(),
        ]);
        let mut out = DeinterlacePicture::new(vec![DeinterlacePlane::new(w, h, w).unwrap()]);

        render_x(None, &mut out, &pic).unwrap();

        let dst = &out.planes[0].pixels;
        // Top-field rows are copied verbatim.
        for y in (0..h).step_by(2) {
            assert_eq!(dst[y * w], (y as u8) * 10);
        }
        // Bottom-field row 1: (0 + 6*10 + 20 + 4) >> 3 = 84 >> 3 = 10.
        assert_eq!(dst[1 * w], 10);
        // Bottom-field row 3: (20 + 6*30 + 40 + 4) >> 3 = 244 >> 3 = 30.
        assert_eq!(dst[3 * w], 30);
    }

    #[test]
    fn interlaced_comb_triggers_detection_and_field_interpolation() {
        let w = 24;
        let h = 16;
        let mut src_pixels = vec![0u8; w * h];
        // Strong alternating field comb: even rows = 200, odd rows = 20.
        for y in 0..h {
            let val = if y % 2 == 0 { 200u8 } else { 20u8 };
            src_pixels[y * w..(y + 1) * w].fill(val);
        }

        assert!(x_deint_8x8_detect(&src_pixels, w, 0, 0, h));
        assert!(x_deint_8x8_detect(&src_pixels, w, 8, 0, h));

        let pic = DeinterlacePicture::new(vec![
            DeinterlacePlane::from_pixels(src_pixels, w, h, w).unwrap(),
        ]);
        let mut out = DeinterlacePicture::new(vec![DeinterlacePlane::new(w, h, w).unwrap()]);
        RenderX(None, &mut out, &pic).unwrap();

        let dst = &out.planes[0].pixels;
        // Both border (XDeint8x8FieldEC) and interior (XDeint8x8FieldC) reconstruct
        // odd rows from the even field (200 + 200) >> 1 = 200, eliminating combing.
        for y in 0..8 {
            for x in 0..w {
                assert_eq!(dst[y * w + x], 200, "mismatch at ({x}, {y})");
            }
        }
    }

    #[test]
    fn directional_edge_interpolation_selects_diagonal_candidate() {
        // Construct a 24x16 frame with a sharp bright diagonal edge shifted +2 px
        // between row 0 and row 2 so c0 < c1 <= c2 triggers (src[x-1] + src2[x+1]) >> 1.
        let w = 24;
        let h = 16;
        let mut src = vec![0u8; w * h];
        // Make row 2 match a +2 horizontal shift relative to row 0:
        for y in (0..h).step_by(2) {
            let edge = if y % 4 == 0 { 11 } else { 13 };
            for x in 0..w {
                src[y * w + x] = if x >= edge { 240 } else { 20 };
            }
        }
        // Odd rows stay dark so the block is clearly detected as interlaced.
        let mut dst = vec![0u8; w * h];
        x_deint_8x8_field(&mut dst, w, &src, w, 8, 0, w);

        // At bx=8, x=4 => px=12. src[0, 11]=240, src[2, 13]=240 => (240+240)>>1 = 240
        // whereas vertical (src[0,12]=240, src[2,12]=20) would yield 130.
        assert_eq!(dst[1 * w + 8 + 4], 240);
    }

    #[test]
    fn non_multiple_dimensions_and_validation_errors() {
        // Odd width & height (19x13) exercises i_modx=3, i_mody=5, and odd-height guard.
        let w = 19;
        let h = 13;
        let mut src_pixels = vec![0u8; w * h];
        for y in 0..h {
            for x in 0..w {
                src_pixels[y * w + x] = ((y * 17 + x * 5) & 0xff) as u8;
            }
        }
        let pic = DeinterlacePicture::new(vec![
            DeinterlacePlane::from_pixels(src_pixels.clone(), w, h, w).unwrap(),
        ]);
        let mut out = DeinterlacePicture::new(vec![DeinterlacePlane::new(w, h, w).unwrap()]);
        render_x(None, &mut out, &pic).unwrap();

        // Even lines must match input verbatim across the entire frame including edges.
        for y in (0..h).step_by(2) {
            assert_eq!(
                &out.planes[0].pixels[y * w..y * w + w],
                &src_pixels[y * w..y * w + w]
            );
        }

        // Plane count mismatch must return InvalidArg.
        let empty_pic = DeinterlacePicture::new(vec![]);
        let err = render_x(None, &mut out, &empty_pic).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
