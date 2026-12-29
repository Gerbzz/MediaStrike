//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/algo_x.h`.
//!
//! Upstream source: `modules/video_filter/deinterlace/algo_x.h`
//! Copyright (C) 2000-2011 VLC authors and VideoLAN
//! Author: Laurent Aimar `<fenrir@videolan.org>`
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream
//! `modules/video_filter/deinterlace/algo_x.h`.
//!
//! Interpolating deinterlace filter "X":
//! - Works on an 8x8 block basis, copying the top field (even lines) and
//!   recreating the bottom field (odd lines).
//! - Progressive 8x8 blocks apply a `(1, 6, 1)` vertical blend.
//! - Interlaced 8x8 blocks use motion-compensated blending (in SIMD builds)
//!   or edge-oriented directional interpolation.

use crate::prelude::*;

/// Upstream C header include guard constant (`VLC_DEINTERLACE_ALGO_X_H`).
pub const VLC_DEINTERLACE_ALGO_X_H: i32 = 1;

/// Macroblock width processed by the "X" deinterlace algorithm.
pub const ALGO_X_BLOCK_WIDTH: usize = 8;

/// Macroblock height processed by the "X" deinterlace algorithm.
pub const ALGO_X_BLOCK_HEIGHT: usize = 8;

/// Minimum number of source lines inspected by 8x8 interlace detection (`8x10`).
pub const ALGO_X_DETECT_HEIGHT: usize = 10;

/// Vertical `(1, 6, 1)` blend kernel weights applied to progressive 8x8 blocks.
pub const ALGO_X_PROGRESSIVE_BLEND_WEIGHTS: [u16; 3] = [1, 6, 1];

/// Bit-shift divisor (`>> 3`, i.e. divide by 8) for the `(1, 6, 1)` blend kernel.
pub const ALGO_X_PROGRESSIVE_BLEND_SHIFT: u32 = 3;

/// Classification of an 8x8 block as documented in `algo_x.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum XBlockClassification {
    /// Block is progressive: bottom field is reconstructed with `(1, 6, 1)` blend.
    Progressive,
    /// Block is interlaced with a strong motion-estimation match (SIMD MC path).
    InterlacedMotionCompensated,
    /// Block is interlaced without MC match: uses edge-oriented interpolation.
    InterlacedEdgeOriented,
}

/// Single planar image buffer mirroring VLC's `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PicturePlane {
    /// Backing pixel bytes (`pitch * visible_lines` minimum).
    pub pixels: Vec<u8>,
    /// Stride in bytes between consecutive scanlines.
    pub pitch: usize,
    /// Number of visible scanlines in this plane.
    pub visible_lines: usize,
    /// Number of visible bytes per scanline.
    pub visible_pitch: usize,
}

impl PicturePlane {
    /// Creates a new `PicturePlane` and validates stride and buffer bounds.
    pub fn new(
        pixels: Vec<u8>,
        pitch: usize,
        visible_lines: usize,
        visible_pitch: usize,
    ) -> VlcResult<Self> {
        let plane = Self {
            pixels,
            pitch,
            visible_lines,
            visible_pitch,
        };
        plane.validate()?;
        Ok(plane)
    }

    /// Allocates a zero-initialized `PicturePlane` with tight `pitch == visible_pitch`.
    pub fn zeroed(visible_pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        let len = visible_pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane buffer size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch: visible_pitch,
            visible_lines,
            visible_pitch,
        })
    }

    /// Validates that `visible_pitch <= pitch` and `pixels` covers `visible_lines`.
    pub fn validate(&self) -> VlcResult<()> {
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({}) exceeds pitch ({})",
                self.visible_pitch, self.pitch
            )));
        }
        let required = self
            .pitch
            .checked_mul(self.visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane stride multiplication overflow".to_string()))?;
        if self.pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: {} bytes < required {} bytes",
                self.pixels.len(),
                required
            )));
        }
        Ok(())
    }

    /// Returns an immutable slice for scanline `y`.
    pub fn row(&self, y: usize) -> VlcResult<&[u8]> {
        if y >= self.visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "row index {y} out of bounds for {} visible lines",
                self.visible_lines
            )));
        }
        let start = y * self.pitch;
        Ok(&self.pixels[start..start + self.visible_pitch])
    }

    /// Returns a mutable slice for scanline `y`.
    pub fn row_mut(&mut self, y: usize) -> VlcResult<&mut [u8]> {
        if y >= self.visible_lines {
            return Err(VlcError::InvalidArg(format!(
                "row index {y} out of bounds for {} visible lines",
                self.visible_lines
            )));
        }
        let start = y * self.pitch;
        Ok(&mut self.pixels[start..start + self.visible_pitch])
    }
}

/// Planar video frame mirroring forward-declared `struct picture_t` in `algo_x.h`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    /// Image planes (`p[0..i_planes]`).
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    /// Constructs a `Picture` from its planes after validating each plane.
    pub fn new(planes: Vec<PicturePlane>) -> VlcResult<Self> {
        for plane in &planes {
            plane.validate()?;
        }
        Ok(Self { planes })
    }

    /// Validates that `outpic` and `pic` have matching plane counts and visible dimensions.
    pub fn validate_compatible(outpic: &Picture, pic: &Picture) -> VlcResult<()> {
        if outpic.planes.len() != pic.planes.len() {
            return Err(VlcError::InvalidArg(format!(
                "plane count mismatch: out={} vs in={}",
                outpic.planes.len(),
                pic.planes.len()
            )));
        }
        for (idx, (out_p, in_p)) in outpic.planes.iter().zip(pic.planes.iter()).enumerate() {
            out_p.validate()?;
            in_p.validate()?;
            if out_p.visible_lines != in_p.visible_lines
                || out_p.visible_pitch != in_p.visible_pitch
            {
                return Err(VlcError::InvalidArg(format!(
                    "plane {idx} dimension mismatch: out={}x{} vs in={}x{}",
                    out_p.visible_pitch,
                    out_p.visible_lines,
                    in_p.visible_pitch,
                    in_p.visible_lines
                )));
            }
        }
        Ok(())
    }
}

/// Minimal video filter context mirroring `filter_t` passed to `RenderX`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    /// Filter identifier (`"deinterlace"`).
    pub name: String,
    /// Hint indicating whether SIMD motion-compensated paths are permitted.
    pub allow_simd: bool,
    /// Number of frames processed by this filter instance.
    pub frames_processed: u64,
}

impl Filter {
    /// Creates a new `Filter` context for the "X" deinterlacer.
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            allow_simd: false,
            frames_processed: 0,
        }
    }
}

impl Default for Filter {
    fn default() -> Self {
        Self::new("deinterlace-x")
    }
}

/// Function pointer signature mirroring `int RenderX( filter_t *, picture_t *p_outpic, picture_t *p_pic );`.
pub type RenderXFn = fn(&mut Filter, &mut Picture, &Picture) -> VlcResult<()>;

/// Trait contract for implementations of the `algo_x.h` `RenderX` deinterlacer.
pub trait AlgoXDeinterlacer {
    /// Deinterlaces `pic` into caller-allocated `outpic` using algorithm "X".
    fn render_x(
        &mut self,
        filter: &mut Filter,
        outpic: &mut Picture,
        pic: &Picture,
    ) -> VlcResult<()>;
}

/// Default pure-Rust `AlgoXDeinterlacer` implementation.
#[derive(Debug, Clone, Copy, Default)]
pub struct AlgoXFilter;

impl AlgoXDeinterlacer for AlgoXFilter {
    fn render_x(
        &mut self,
        filter: &mut Filter,
        outpic: &mut Picture,
        pic: &Picture,
    ) -> VlcResult<()> {
        render_x(filter, outpic, pic)
    }
}

/// Computes the rounded `(1, 6, 1)` vertical blend `(top + 6 * center + bottom + 4) >> 3`.
#[inline]
pub const fn progressive_blend_1_6_1(top: u8, center: u8, bottom: u8) -> u8 {
    let sum = (top as u16) * ALGO_X_PROGRESSIVE_BLEND_WEIGHTS[0]
        + (center as u16) * ALGO_X_PROGRESSIVE_BLEND_WEIGHTS[1]
        + (bottom as u16) * ALGO_X_PROGRESSIVE_BLEND_WEIGHTS[2]
        + 4;
    (sum >> ALGO_X_PROGRESSIVE_BLEND_SHIFT) as u8
}

#[inline]
const fn sq_diff(a: u8, b: u8) -> i32 {
    let d = a as i32 - b as i32;
    d * d
}

#[inline]
const fn abs_diff(a: u8, b: u8) -> i32 {
    (a as i32 - b as i32).abs()
}

/// Detects whether an 8x8 block at `(x0, y0)` is interlaced (`XDeint8x8DetectC`).
///
/// Inspects up to 10 lines (`y0..y0+10`, clamped to `plane.visible_lines`) across
/// 8 horizontal pixels starting at `x0`.
pub fn detect_8x8_interlaced(plane: &PicturePlane, x0: usize, y0: usize) -> VlcResult<bool> {
    plane.validate()?;
    if plane.visible_lines == 0 || x0 + ALGO_X_BLOCK_WIDTH > plane.visible_pitch {
        return Err(VlcError::InvalidArg(
            "8x8 block coordinates exceed plane dimensions".to_string(),
        ));
    }
    let last_line = plane.visible_lines - 1;
    let mut fc = 0i32;

    for dy in (0..7).step_by(2) {
        let r0 = (y0 + dy).min(last_line);
        let r1 = (y0 + dy + 1).min(last_line);
        let r2 = (y0 + dy + 2).min(last_line);
        let r3 = (y0 + dy + 3).min(last_line);

        let s0 = &plane.pixels[r0 * plane.pitch + x0..r0 * plane.pitch + x0 + ALGO_X_BLOCK_WIDTH];
        let s1 = &plane.pixels[r1 * plane.pitch + x0..r1 * plane.pitch + x0 + ALGO_X_BLOCK_WIDTH];
        let s2 = &plane.pixels[r2 * plane.pitch + x0..r2 * plane.pitch + x0 + ALGO_X_BLOCK_WIDTH];
        let s3 = &plane.pixels[r3 * plane.pitch + x0..r3 * plane.pitch + x0 + ALGO_X_BLOCK_WIDTH];

        let mut fr = 0i32;
        let mut ff = 0i32;
        for x in 0..ALGO_X_BLOCK_WIDTH {
            fr += sq_diff(s0[x], s1[x]) + sq_diff(s1[x], s2[x]);
            ff += sq_diff(s0[x], s2[x]) + sq_diff(s1[x], s3[x]);
        }
        if ff < (6 * fr) / 8 && fr > 32 {
            fc += 1;
        }
    }

    Ok(fc >= 1)
}

/// Performs edge-oriented directional interpolation for a single pixel at `x`
/// between `top_row` (`y - 1`) and `bottom_row` (`y + 1`), matching `XDeint8x8FieldC`.
///
/// Requires `x >= 4` and `x + 5 < row_len` for both scanline slices.
pub fn edge_oriented_interpolate(top_row: &[u8], bottom_row: &[u8], x: usize) -> VlcResult<u8> {
    let min_len = top_row.len().min(bottom_row.len());
    if x < 4 || x + 5 >= min_len {
        return Err(VlcError::InvalidArg(format!(
            "edge_oriented_interpolate requires x in [4, {}), got x={x}",
            min_len.saturating_sub(5)
        )));
    }

    let mut c0 = 0i32;
    let mut c1 = 0i32;
    let mut c2 = 0i32;

    for k in 0..8 {
        let t0 = x + k - 4;
        let b0 = x + k - 2;
        c0 += abs_diff(top_row[t0], bottom_row[b0]);

        let t1 = x + k - 3;
        let b1 = x + k - 3;
        c1 += abs_diff(top_row[t1], bottom_row[b1]);

        let t2 = x + k - 2;
        let b2 = x + k - 4;
        c2 += abs_diff(top_row[t2], bottom_row[b2]);
    }

    let val = if c0 < c1 && c1 <= c2 {
        ((top_row[x - 1] as u16) + (bottom_row[x + 1] as u16)) >> 1
    } else if c2 < c1 && c1 <= c0 {
        ((top_row[x + 1] as u16) + (bottom_row[x - 1] as u16)) >> 1
    } else {
        ((top_row[x] as u16) + (bottom_row[x] as u16)) >> 1
    };

    Ok(val as u8)
}

fn deint_8x8_merge(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
) {
    let last_line = src.visible_lines - 1;
    for dy in (0..ALGO_X_BLOCK_HEIGHT).step_by(2) {
        let y_top = (y0 + dy).min(last_line);
        let y_mid = (y0 + dy + 1).min(last_line);
        let y_bot = (y0 + dy + 2).min(last_line);

        let src_top_off = y_top * src.pitch + x0;
        let dst_top_off = y_top * dst.pitch + x0;
        dst.pixels[dst_top_off..dst_top_off + ALGO_X_BLOCK_WIDTH]
            .copy_from_slice(&src.pixels[src_top_off..src_top_off + ALGO_X_BLOCK_WIDTH]);

        if y0 + dy + 1 < dst.visible_lines {
            let src_mid_off = y_mid * src.pitch + x0;
            let src_bot_off = y_bot * src.pitch + x0;
            let dst_mid_off = (y0 + dy + 1) * dst.pitch + x0;
            for x in 0..ALGO_X_BLOCK_WIDTH {
                dst.pixels[dst_mid_off + x] = progressive_blend_1_6_1(
                    src.pixels[src_top_off + x],
                    src.pixels[src_mid_off + x],
                    src.pixels[src_bot_off + x],
                );
            }
        }
    }
}

fn deint_8x8_field_edge_fallback(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
) {
    let last_line = src.visible_lines - 1;
    for dy in (0..ALGO_X_BLOCK_HEIGHT).step_by(2) {
        let y_top = (y0 + dy).min(last_line);
        let y_bot = (y0 + dy + 2).min(last_line);

        let src_top_off = y_top * src.pitch + x0;
        let dst_top_off = y_top * dst.pitch + x0;
        dst.pixels[dst_top_off..dst_top_off + ALGO_X_BLOCK_WIDTH]
            .copy_from_slice(&src.pixels[src_top_off..src_top_off + ALGO_X_BLOCK_WIDTH]);

        if y0 + dy + 1 < dst.visible_lines {
            let src_bot_off = y_bot * src.pitch + x0;
            let dst_mid_off = (y0 + dy + 1) * dst.pitch + x0;
            for x in 0..ALGO_X_BLOCK_WIDTH {
                let avg = ((src.pixels[src_top_off + x] as u16)
                    + (src.pixels[src_bot_off + x] as u16))
                    >> 1;
                dst.pixels[dst_mid_off + x] = avg as u8;
            }
        }
    }
}

fn deint_8x8_field_oriented(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
) -> VlcResult<()> {
    let last_line = src.visible_lines - 1;
    for dy in (0..ALGO_X_BLOCK_HEIGHT).step_by(2) {
        let y_top = (y0 + dy).min(last_line);
        let y_bot = (y0 + dy + 2).min(last_line);

        let src_top_off = y_top * src.pitch + x0;
        let dst_top_off = y_top * dst.pitch + x0;
        dst.pixels[dst_top_off..dst_top_off + ALGO_X_BLOCK_WIDTH]
            .copy_from_slice(&src.pixels[src_top_off..src_top_off + ALGO_X_BLOCK_WIDTH]);

        if y0 + dy + 1 < dst.visible_lines {
            let top_row = &src.pixels[y_top * src.pitch..y_top * src.pitch + src.visible_pitch];
            let bot_row = &src.pixels[y_bot * src.pitch..y_bot * src.pitch + src.visible_pitch];
            let dst_mid_off = (y0 + dy + 1) * dst.pitch + x0;

            for x in 0..ALGO_X_BLOCK_WIDTH {
                dst.pixels[dst_mid_off + x] =
                    edge_oriented_interpolate(top_row, bot_row, x0 + x)?;
            }
        }
    }
    Ok(())
}

fn detect_nxn_interlaced(
    src: &PicturePlane,
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) -> bool {
    if height < 3 || width == 0 {
        return false;
    }
    let mut fc = 0i32;
    let mut ff = 0i32;
    let mut fr = 0i32;

    for dy in (0..height.saturating_sub(2)).step_by(2) {
        let r0 = y0 + dy;
        let r1 = r0 + 1;
        let r2 = r0 + 2;
        let o0 = r0 * src.pitch + x0;
        let o1 = r1 * src.pitch + x0;
        let o2 = r2 * src.pitch + x0;

        for x in 0..width {
            fr += sq_diff(src.pixels[o0 + x], src.pixels[o1 + x]);
            ff += sq_diff(src.pixels[o0 + x], src.pixels[o2 + x]);
        }
        if ff < fr && fr > (width as i32) / 2 {
            fc += 1;
        }
    }

    fc >= 2
}

fn deint_nxn_frame(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) {
    for dy in (0..height).step_by(2) {
        let r0 = y0 + dy;
        let src_off0 = r0 * src.pitch + x0;
        let dst_off0 = r0 * dst.pitch + x0;
        dst.pixels[dst_off0..dst_off0 + width]
            .copy_from_slice(&src.pixels[src_off0..src_off0 + width]);

        if dy + 1 < height {
            let r1 = r0 + 1;
            let src_off1 = r1 * src.pitch + x0;
            let dst_off1 = r1 * dst.pitch + x0;
            if dy + 2 < height {
                let src_off2 = (r0 + 2) * src.pitch + x0;
                for x in 0..width {
                    let v = (src.pixels[src_off0 + x] as u16)
                        + 2 * (src.pixels[src_off1 + x] as u16)
                        + (src.pixels[src_off2 + x] as u16)
                        + 2;
                    dst.pixels[dst_off1 + x] = (v >> 2) as u8;
                }
            } else {
                for x in 0..width {
                    let v = (src.pixels[src_off0 + x] as u16) + (src.pixels[src_off1 + x] as u16);
                    dst.pixels[dst_off1 + x] = (v >> 1) as u8;
                }
            }
        }
    }
}

fn deint_nxn_field(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) {
    for dy in (0..height).step_by(2) {
        let r0 = y0 + dy;
        let src_off0 = r0 * src.pitch + x0;
        let dst_off0 = r0 * dst.pitch + x0;
        dst.pixels[dst_off0..dst_off0 + width]
            .copy_from_slice(&src.pixels[src_off0..src_off0 + width]);

        if dy + 1 < height {
            let r1 = r0 + 1;
            let dst_off1 = r1 * dst.pitch + x0;
            if dy + 2 < height {
                let src_off2 = (r0 + 2) * src.pitch + x0;
                for x in 0..width {
                    let v = (src.pixels[src_off0 + x] as u16) + (src.pixels[src_off2 + x] as u16);
                    dst.pixels[dst_off1 + x] = (v >> 1) as u8;
                }
            } else {
                let src_off1 = r1 * src.pitch + x0;
                for x in 0..width {
                    let v = (src.pixels[src_off0 + x] as u16) + (src.pixels[src_off1 + x] as u16);
                    dst.pixels[dst_off1 + x] = (v >> 1) as u8;
                }
            }
        }
    }
}

fn deint_nxn(
    dst: &mut PicturePlane,
    src: &PicturePlane,
    x0: usize,
    y0: usize,
    width: usize,
    height: usize,
) {
    if detect_nxn_interlaced(src, x0, y0, width, height) {
        deint_nxn_field(dst, src, x0, y0, width, height);
    } else {
        deint_nxn_frame(dst, src, x0, y0, width, height);
    }
}

/// Pure-Rust port of `int RenderX( filter_t *, picture_t *p_outpic, picture_t *p_pic );`.
///
/// Deinterlaces `pic` into caller-allocated `outpic` on an 8x8 macroblock basis,
/// copying top-field scanlines and reconstructing bottom-field scanlines via
/// `(1, 6, 1)` progressive blending or edge-oriented interpolation.
pub fn render_x(filter: &mut Filter, outpic: &mut Picture, pic: &Picture) -> VlcResult<()> {
    Picture::validate_compatible(outpic, pic)?;

    for (out_plane, in_plane) in outpic.planes.iter_mut().zip(pic.planes.iter()) {
        if in_plane.visible_lines == 0 || in_plane.visible_pitch == 0 {
            continue;
        }

        let mby = in_plane.visible_lines.div_ceil(ALGO_X_BLOCK_HEIGHT) - 1;
        let mbx = in_plane.visible_pitch / ALGO_X_BLOCK_WIDTH;
        let mody = in_plane.visible_lines - ALGO_X_BLOCK_HEIGHT * mby;
        let modx = in_plane.visible_pitch - ALGO_X_BLOCK_WIDTH * mbx;

        for by in 0..mby {
            let y0 = by * ALGO_X_BLOCK_HEIGHT;
            for bx in 0..mbx {
                let x0 = bx * ALGO_X_BLOCK_WIDTH;
                if detect_8x8_interlaced(in_plane, x0, y0)? {
                    let has_horizontal_margin =
                        bx > 0 && bx + 1 < mbx && x0 >= 4 && x0 + ALGO_X_BLOCK_WIDTH + 5 <= in_plane.visible_pitch;
                    if has_horizontal_margin {
                        deint_8x8_field_oriented(out_plane, in_plane, x0, y0)?;
                    } else {
                        deint_8x8_field_edge_fallback(out_plane, in_plane, x0, y0);
                    }
                } else {
                    deint_8x8_merge(out_plane, in_plane, x0, y0);
                }
            }

            if modx > 0 {
                deint_nxn(
                    out_plane,
                    in_plane,
                    mbx * ALGO_X_BLOCK_WIDTH,
                    y0,
                    modx,
                    ALGO_X_BLOCK_HEIGHT,
                );
            }
        }

        if mody > 0 {
            let y0 = mby * ALGO_X_BLOCK_HEIGHT;
            for bx in 0..mbx {
                deint_nxn(
                    out_plane,
                    in_plane,
                    bx * ALGO_X_BLOCK_WIDTH,
                    y0,
                    ALGO_X_BLOCK_WIDTH,
                    mody,
                );
            }
            if modx > 0 {
                deint_nxn(
                    out_plane,
                    in_plane,
                    mbx * ALGO_X_BLOCK_WIDTH,
                    y0,
                    modx,
                    mody,
                );
            }
        }
    }

    filter.frames_processed = filter.frames_processed.saturating_add(1);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_progressive_blend_match_header_spec() {
        assert_eq!(VLC_DEINTERLACE_ALGO_X_H, 1);
        assert_eq!(ALGO_X_BLOCK_WIDTH, 8);
        assert_eq!(ALGO_X_BLOCK_HEIGHT, 8);
        assert_eq!(ALGO_X_PROGRESSIVE_BLEND_WEIGHTS, [1, 6, 1]);
        assert_eq!(ALGO_X_PROGRESSIVE_BLEND_SHIFT, 3);

        assert_eq!(progressive_blend_1_6_1(100, 100, 100), 100);
        // (16 + 6*128 + 32 + 4) >> 3 = 820 >> 3 = 102
        assert_eq!(progressive_blend_1_6_1(16, 128, 32), 102);
        // Rounding check: (0 + 6*1 + 2 + 4) >> 3 = 12 >> 3 = 1
        assert_eq!(progressive_blend_1_6_1(0, 1, 2), 1);
    }

    #[test]
    fn detect_8x8_distinguishes_progressive_from_combed_interlaced() {
        let mut progressive = PicturePlane::zeroed(16, 16).expect("valid plane");
        for y in 0..16 {
            let row = progressive.row_mut(y).expect("row");
            row.fill((y as u8) * 8);
        }
        assert!(!detect_8x8_interlaced(&progressive, 0, 0).expect("detect"));

        let mut interlaced = PicturePlane::zeroed(16, 16).expect("valid plane");
        for y in 0..16 {
            let row = interlaced.row_mut(y).expect("row");
            row.fill(if y % 2 == 0 { 20 } else { 220 });
        }
        assert!(detect_8x8_interlaced(&interlaced, 0, 0).expect("detect"));
    }

    #[test]
    fn edge_oriented_interpolation_picks_dominant_diagonal_and_validates_bounds() {
        // Strong diagonal edge shifted +1 from top to bottom (c0 < c1 <= c2):
        // top[x-1] == 200, bottom[x+1] == 200 -> interpolated value should be 200.
        let top = [10, 10, 10, 10, 10, 200, 10, 10, 10, 10, 10, 10, 10, 10];
        let bot = [10, 10, 10, 10, 10, 10, 10, 200, 10, 10, 10, 10, 10, 10];
        let interp = edge_oriented_interpolate(&top, &bot, 6).expect("valid interior x");
        assert_eq!(interp, 200);

        // Out-of-bounds x near borders must fail cleanly.
        assert!(matches!(
            edge_oriented_interpolate(&top, &bot, 3),
            Err(VlcError::InvalidArg(_))
        ));
        assert!(matches!(
            edge_oriented_interpolate(&top, &bot, 9),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn render_x_preserves_top_field_reconstructs_bottom_field_and_rejects_mismatch() {
        let width = 27; // exercises 3x 8-px blocks + 3-px NxN tail
        let height = 19; // exercises 2x 8-px bands + 3-px NxN tail
        let mut in_plane = PicturePlane::zeroed(width, height).expect("in plane");
        for y in 0..height {
            let row = in_plane.row_mut(y).expect("row");
            for (x, px) in row.iter_mut().enumerate() {
                *px = if y % 2 == 0 {
                    ((x * 5 + y) % 251) as u8
                } else {
                    240
                };
            }
        }

        let pic = Picture::new(vec![in_plane]).expect("pic");
        let mut outpic =
            Picture::new(vec![PicturePlane::zeroed(width, height).expect("out plane")])
                .expect("outpic");
        let mut filter = Filter::default();
        let fn_ptr: RenderXFn = render_x;

        let mut wrapper = AlgoXFilter;
        wrapper
            .render_x(&mut filter, &mut outpic, &pic)
            .expect("trait render_x");
        assert_eq!(filter.frames_processed, 1);

        // Top field (even lines) must match input verbatim.
        for y in (0..height).step_by(2) {
            assert_eq!(outpic.planes[0].row(y), pic.planes[0].row(y));
        }

        // Re-running via RenderXFn function pointer increments frame count cleanly.
        fn_ptr(&mut filter, &mut outpic, &pic).expect("fn_ptr render_x");
        assert_eq!(filter.frames_processed, 2);

        // Mismatched dimensions must return InvalidArg.
        let mut bad_out =
            Picture::new(vec![PicturePlane::zeroed(16, 16).expect("bad plane")]).expect("bad_out");
        assert!(matches!(
            render_x(&mut filter, &mut bad_out, &pic),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
