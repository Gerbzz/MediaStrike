//! Wrapper for FFmpeg's Yadif (Yet Another DeInterlacing Filter) algorithm,
//! ported from `videolan/vlc` (`modules/video_filter/deinterlace/algo_yadif.c`,
//! including `yadif.h`, `algo_yadif.h`, and the first-frame `RenderX` fallback
//! from `algo_x.c`).
//!
//! Copyright (C) 2000-2011 VLC authors and VideoLAN
//! Authors: Laurent Aimar <fenrir@videolan.org>
//!          Juha Jeronen <juha.jeronen@jyu.fi> (soft field repeat hack)
//!          Michael Niedermayer <michaelni@gmx.at> (`yadif.h`)
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) or GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream `videolan/vlc` provenance.

use crate::prelude::*;

/// Number of frames retained in the deinterlacer temporal history buffer.
pub const HISTORY_SIZE: usize = 3;

/// Special parity value meaning "bypass Yadif filtering and copy lines from `cur`".
/// Used when `p_cur.nb_fields > 2` and `i_order == 1` (soft field repeat).
pub const YADIF_PARITY_BYPASS: i32 = 2;

/// Yadif mode enabling full spatial + temporal clamping (`y >= 2 && y < visible_lines - 2`).
pub const YADIF_MODE_TEMPORAL_SPATIAL: i32 = 0;

/// Yadif mode skipping `2 * prefs` / `2 * mrefs` vertical clamping near picture borders.
pub const YADIF_MODE_NO_SPATIAL: i32 = 2;

/// Single image plane descriptor mirroring VLC `plane_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
    pub pixel_pitch: usize,
}

impl Plane {
    /// Creates a zero-initialized plane buffer with tight `pitch == visible_pitch`.
    pub fn new(visible_width: usize, visible_lines: usize, pixel_pitch: usize) -> Self {
        let visible_pitch = visible_width.saturating_mul(pixel_pitch);
        let pitch = visible_pitch;
        Self {
            pixels: vec![0u8; pitch.saturating_mul(visible_lines)],
            pitch,
            visible_lines,
            visible_pitch,
            pixel_pitch,
        }
    }

    /// Creates a plane with an explicit stride (`pitch >= visible_pitch`).
    pub fn with_pitch(
        visible_width: usize,
        visible_lines: usize,
        pixel_pitch: usize,
        pitch: usize,
    ) -> VlcResult<Self> {
        let visible_pitch = visible_width.saturating_mul(pixel_pitch);
        if pixel_pitch == 0 || pitch < visible_pitch {
            return Err(VlcError::InvalidArg(
                "plane pitch must be >= visible_pitch and pixel_pitch > 0".into(),
            ));
        }
        Ok(Self {
            pixels: vec![0u8; pitch.saturating_mul(visible_lines)],
            pitch,
            visible_lines,
            visible_pitch,
            pixel_pitch,
        })
    }
}

/// Picture frame mirroring the fields of `picture_t` used by Yadif.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub nb_fields: i32,
    pub top_field_first: bool,
    pub date: VlcTick,
}

impl Picture {
    /// Creates a new `Picture` from a vector of planes with default 2-field timing.
    pub fn new(planes: Vec<Plane>) -> Self {
        Self {
            planes,
            nb_fields: 2,
            top_field_first: true,
            date: VLC_TICK_INVALID,
        }
    }
}

/// Temporal deinterlacing context mirroring `struct deinterlace_ctx`.
#[derive(Debug, Clone, Default)]
pub struct DeinterlaceContext {
    pub frame_offset: i32,
    /// History slots: `[0] = prev`, `[1] = cur`, `[2] = next`.
    pub history: [Option<Picture>; HISTORY_SIZE],
}

impl DeinterlaceContext {
    /// Shifts a new input frame into `history` (`[prev, cur, next]`).
    pub fn push_frame(&mut self, next: Picture) {
        self.history[0] = self.history[1].take();
        self.history[1] = self.history[2].take();
        self.history[2] = Some(next);
    }

    /// Clears the history buffer and resets `frame_offset`.
    pub fn flush(&mut self) {
        self.history = [None, None, None];
        self.frame_offset = 0;
    }
}

/// Deinterlace filter system state mirroring `filter_sys_t`.
#[derive(Debug, Clone)]
pub struct YadifFilterSys {
    /// Chroma component byte size (`1` for 8-bit, `2` for 16-bit).
    pub pixel_size: usize,
    pub context: DeinterlaceContext,
}

impl Default for YadifFilterSys {
    fn default() -> Self {
        Self {
            pixel_size: 1,
            context: DeinterlaceContext::default(),
        }
    }
}

/// Filter instance mirroring `filter_t` for Yadif rendering.
#[derive(Debug, Clone, Default)]
pub struct YadifFilter {
    pub sys: YadifFilterSys,
}

impl YadifFilter {
    /// Creates a new Yadif filter configured for `pixel_size` (`1` or `2` bytes per component).
    pub fn new(pixel_size: usize) -> VlcResult<Self> {
        if pixel_size != 1 && pixel_size != 2 {
            return Err(VlcError::Unsupported(format!(
                "unsupported yadif pixel_size {pixel_size}"
            )));
        }
        Ok(Self {
            sys: YadifFilterSys {
                pixel_size,
                context: DeinterlaceContext::default(),
            },
        })
    }
}

#[inline]
fn max3(a: i32, b: i32, c: i32) -> i32 {
    a.max(b).max(c)
}

#[inline]
fn min3(a: i32, b: i32, c: i32) -> i32 {
    a.min(b).min(c)
}

/// Computes `yadif_parity` accounting for soft field repeat (`nb_fields > 2`).
///
/// - Normal two-field frame (`nb_fields <= 2`): `(order + 1) % 2` -> `1` (`order 0`), `0` (`order 1`).
/// - Three-field repeat (`nb_fields > 2`): `(order + 1) % 3` -> `1` (`order 0`), `2` (`order 1`, bypass), `0` (`order 2`).
#[inline]
pub fn compute_yadif_parity(nb_fields: i32, order: i32) -> VlcResult<i32> {
    if !(0..=2).contains(&order) {
        return Err(VlcError::InvalidArg(format!(
            "yadif order must be in 0..=2, got {order}"
        )));
    }
    if nb_fields > 2 {
        Ok((order + 1) % 3)
    } else {
        Ok((order + 1) % 2)
    }
}

#[inline]
fn read_sample_8(buf: &[u8], row_base: usize, x: isize, width: usize) -> i32 {
    let cx = x.clamp(0, width as isize - 1) as usize;
    buf[row_base + cx] as i32
}

#[inline]
fn read_sample_16(buf: &[u8], row_base: usize, x: isize, width: usize) -> i32 {
    let cx = x.clamp(0, width as isize - 1) as usize;
    let idx = row_base + cx * 2;
    u16::from_ne_bytes([buf[idx], buf[idx + 1]]) as i32
}

#[inline]
fn write_sample_8(dst: &mut [u8], dst_base: usize, x: usize, val: i32) {
    dst[dst_base + x] = val.clamp(0, u8::MAX as i32) as u8;
}

#[inline]
fn write_sample_16(dst: &mut [u8], dst_base: usize, x: usize, val: i32) {
    let idx = dst_base + x * 2;
    let v = val.clamp(0, u16::MAX as i32) as u16;
    dst[idx..idx + 2].copy_from_slice(&v.to_ne_bytes());
}

fn validate_row_access(
    buf_len: usize,
    src_offset: usize,
    row_offset_bytes: isize,
    row_byte_len: usize,
) -> VlcResult<usize> {
    let pos = src_offset as isize + row_offset_bytes;
    if pos < 0 {
        return Err(VlcError::InvalidArg("negative source row offset".into()));
    }
    let start = pos as usize;
    if start.saturating_add(row_byte_len) > buf_len {
        return Err(VlcError::InvalidArg(
            "source plane buffer smaller than accessed row".into(),
        ));
    }
    Ok(start)
}

#[allow(clippy::too_many_arguments)]
fn yadif_filter_line_core(
    dst: &mut [u8],
    prev: &[u8],
    cur: &[u8],
    next: &[u8],
    dst_offset: usize,
    src_offset: usize,
    width: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
    is_16bit: bool,
) -> VlcResult<()> {
    if width == 0 {
        return Ok(());
    }

    let sample_bytes = if is_16bit { 2 } else { 1 };
    let row_byte_len = width.saturating_mul(sample_bytes);
    if dst_offset.saturating_add(row_byte_len) > dst.len() {
        return Err(VlcError::InvalidArg(
            "destination plane buffer smaller than output row".into(),
        ));
    }

    let cur_0 = validate_row_access(cur.len(), src_offset, 0, row_byte_len)?;
    let cur_m = validate_row_access(cur.len(), src_offset, mrefs, row_byte_len)?;
    let cur_p = validate_row_access(cur.len(), src_offset, prefs, row_byte_len)?;

    let prev_0 = validate_row_access(prev.len(), src_offset, 0, row_byte_len)?;
    let prev_m = validate_row_access(prev.len(), src_offset, mrefs, row_byte_len)?;
    let prev_p = validate_row_access(prev.len(), src_offset, prefs, row_byte_len)?;

    let next_0 = validate_row_access(next.len(), src_offset, 0, row_byte_len)?;
    let next_m = validate_row_access(next.len(), src_offset, mrefs, row_byte_len)?;
    let next_p = validate_row_access(next.len(), src_offset, prefs, row_byte_len)?;

    let (prev2, prev2_0, prev2_2m, prev2_2p) = if parity != 0 {
        let m2 = if mode < 2 {
            validate_row_access(prev.len(), src_offset, 2 * mrefs, row_byte_len)?
        } else {
            0
        };
        let p2 = if mode < 2 {
            validate_row_access(prev.len(), src_offset, 2 * prefs, row_byte_len)?
        } else {
            0
        };
        (prev, prev_0, m2, p2)
    } else {
        let m2 = if mode < 2 {
            validate_row_access(cur.len(), src_offset, 2 * mrefs, row_byte_len)?
        } else {
            0
        };
        let p2 = if mode < 2 {
            validate_row_access(cur.len(), src_offset, 2 * prefs, row_byte_len)?
        } else {
            0
        };
        (cur, cur_0, m2, p2)
    };

    let (next2, next2_0, next2_2m, next2_2p) = if parity != 0 {
        let m2 = if mode < 2 {
            validate_row_access(cur.len(), src_offset, 2 * mrefs, row_byte_len)?
        } else {
            0
        };
        let p2 = if mode < 2 {
            validate_row_access(cur.len(), src_offset, 2 * prefs, row_byte_len)?
        } else {
            0
        };
        (cur, cur_0, m2, p2)
    } else {
        let m2 = if mode < 2 {
            validate_row_access(next.len(), src_offset, 2 * mrefs, row_byte_len)?
        } else {
            0
        };
        let p2 = if mode < 2 {
            validate_row_access(next.len(), src_offset, 2 * prefs, row_byte_len)?
        } else {
            0
        };
        (next, next_0, m2, p2)
    };

    let read = if is_16bit {
        read_sample_16
    } else {
        read_sample_8
    };
    let write = if is_16bit {
        write_sample_16
    } else {
        write_sample_8
    };

    for x in 0..width {
        let xi = x as isize;
        let c = read(cur, cur_m, xi, width);
        let p2_0 = read(prev2, prev2_0, xi, width);
        let n2_0 = read(next2, next2_0, xi, width);
        let d = (p2_0 + n2_0) >> 1;
        let e = read(cur, cur_p, xi, width);

        let temporal_diff0 = (p2_0 - n2_0).abs();
        let temporal_diff1 = ((read(prev, prev_m, xi, width) - c).abs()
            + (read(prev, prev_p, xi, width) - e).abs())
            >> 1;
        let temporal_diff2 = ((read(next, next_m, xi, width) - c).abs()
            + (read(next, next_p, xi, width) - e).abs())
            >> 1;
        let mut diff = max3(temporal_diff0 >> 1, temporal_diff1, temporal_diff2);

        let mut spatial_pred = (c + e) >> 1;
        let mut spatial_score =
            (read(cur, cur_m, xi - 1, width) - read(cur, cur_p, xi - 1, width)).abs()
                + (c - e).abs()
                + (read(cur, cur_m, xi + 1, width) - read(cur, cur_p, xi + 1, width)).abs()
                - 1;

        let check = |j: isize, score_acc: &mut i32, pred_acc: &mut i32| -> bool {
            let score = (read(cur, cur_m, xi - 1 + j, width)
                - read(cur, cur_p, xi - 1 - j, width))
            .abs()
                + (read(cur, cur_m, xi + j, width) - read(cur, cur_p, xi - j, width)).abs()
                + (read(cur, cur_m, xi + 1 + j, width) - read(cur, cur_p, xi + 1 - j, width))
                    .abs();
            if score < *score_acc {
                *score_acc = score;
                *pred_acc =
                    (read(cur, cur_m, xi + j, width) + read(cur, cur_p, xi - j, width)) >> 1;
                true
            } else {
                false
            }
        };

        if check(-1, &mut spatial_score, &mut spatial_pred) {
            check(-2, &mut spatial_score, &mut spatial_pred);
        }
        if check(1, &mut spatial_score, &mut spatial_pred) {
            check(2, &mut spatial_score, &mut spatial_pred);
        }

        if mode < 2 {
            let b = (read(prev2, prev2_2m, xi, width) + read(next2, next2_2m, xi, width)) >> 1;
            let f = (read(prev2, prev2_2p, xi, width) + read(next2, next2_2p, xi, width)) >> 1;
            let max_v = max3(d - e, d - c, (b - c).min(f - e));
            let min_v = min3(d - e, d - c, (b - c).max(f - e));
            diff = max3(diff, min_v, -max_v);
        }

        if spatial_pred > d + diff {
            spatial_pred = d + diff;
        } else if spatial_pred < d - diff {
            spatial_pred = d - diff;
        }

        write(dst, dst_offset, x, spatial_pred);
    }

    Ok(())
}

/// Pure-Rust port of FFmpeg's 8-bit `yadif_filter_line_c` from `yadif.h`.
#[allow(clippy::too_many_arguments)]
pub fn yadif_filter_line_c(
    dst: &mut [u8],
    prev: &[u8],
    cur: &[u8],
    next: &[u8],
    dst_offset: usize,
    src_offset: usize,
    width: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) -> VlcResult<()> {
    yadif_filter_line_core(
        dst,
        prev,
        cur,
        next,
        dst_offset,
        src_offset,
        width,
        prefs,
        mrefs,
        parity,
        mode,
        false,
    )
}

/// Pure-Rust port of FFmpeg's 16-bit `yadif_filter_line_c_16bit` from `yadif.h`.
///
/// `prefs` and `mrefs` are byte strides matching VLC's `curp->i_pitch`.
#[allow(clippy::too_many_arguments)]
pub fn yadif_filter_line_c_16bit(
    dst: &mut [u8],
    prev: &[u8],
    cur: &[u8],
    next: &[u8],
    dst_offset: usize,
    src_offset: usize,
    width: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) -> VlcResult<()> {
    yadif_filter_line_core(
        dst,
        prev,
        cur,
        next,
        dst_offset,
        src_offset,
        width,
        prefs,
        mrefs,
        parity,
        mode,
        true,
    )
}

// Self-contained `RenderX` fallback for the very first frame (`!prev && !cur && next`),
// matching `algo_x.c` called at line 182 of `algo_yadif.c`.

#[inline]
fn ssd(a: i32) -> i32 {
    a * a
}

#[inline]
fn px(buf: &[u8], base: usize, offset: isize) -> i32 {
    let idx = (base as isize + offset).clamp(0, buf.len() as isize - 1) as usize;
    buf[idx] as i32
}

fn x_deint_8x8_detect(src: &[u8], base: usize, i_src: usize) -> bool {
    let mut fc = 0;
    let mut row = base;
    for _ in (0..7).step_by(2) {
        let mut ff = 0;
        let mut fr = 0;
        for x in 0..8 {
            let s0 = px(src, row, x);
            let s1 = px(src, row, i_src as isize + x);
            let s2 = px(src, row, 2 * i_src as isize + x);
            let s3 = px(src, row, 3 * i_src as isize + x);
            fr += ssd(s0 - s1) + ssd(s1 - s2);
            ff += ssd(s0 - s2) + ssd(s1 - s3);
        }
        if ff < 6 * fr / 8 && fr > 32 {
            fc += 1;
        }
        row += 2 * i_src;
    }
    fc >= 1
}

fn x_deint_8x8_merge(
    dst: &mut [u8],
    dst_base: usize,
    i_dst: usize,
    src: &[u8],
    src_base: usize,
    i_src: usize,
) {
    let mut d = dst_base;
    let mut s1 = src_base;
    let mut s2 = src_base + i_src;
    let step = 2 * i_src;
    for _ in (0..8).step_by(2) {
        dst[d..d + 8].copy_from_slice(&src[s1..s1 + 8]);
        d += i_dst;
        for x in 0..8 {
            let v = (src[s1 + x] as i32
                + 6 * src[s2 + x] as i32
                + src[s1 + step + x] as i32
                + 4)
                >> 3;
            dst[d + x] = v as u8;
        }
        d += i_dst;
        s1 += step;
        s2 += step;
    }
}

fn x_deint_8x8_field_e(
    dst: &mut [u8],
    dst_base: usize,
    i_dst: usize,
    src: &[u8],
    src_base: usize,
    i_src: usize,
) {
    let mut d = dst_base;
    let mut s = src_base;
    for _ in (0..8).step_by(2) {
        dst[d..d + 8].copy_from_slice(&src[s..s + 8]);
        d += i_dst;
        for x in 0..8 {
            dst[d + x] = ((src[s + x] as i32 + src[s + 2 * i_src + x] as i32) >> 1) as u8;
        }
        d += i_dst;
        s += 2 * i_src;
    }
}

fn x_deint_8x8_field(
    dst: &mut [u8],
    dst_base: usize,
    i_dst: usize,
    src: &[u8],
    src_base: usize,
    i_src: usize,
) {
    let mut d = dst_base;
    let mut s = src_base;
    for _ in (0..8).step_by(2) {
        dst[d..d + 8].copy_from_slice(&src[s..s + 8]);
        d += i_dst;
        let s2 = s + 2 * i_src;
        for x in 0..8 {
            let xi = x as isize;
            let c0 = (px(src, s, xi - 4) - px(src, s2, xi - 2)).abs()
                + (px(src, s, xi - 3) - px(src, s2, xi - 1)).abs()
                + (px(src, s, xi - 2) - px(src, s2, xi)).abs()
                + (px(src, s, xi - 1) - px(src, s2, xi + 1)).abs()
                + (px(src, s, xi) - px(src, s2, xi + 2)).abs()
                + (px(src, s, xi + 1) - px(src, s2, xi + 3)).abs()
                + (px(src, s, xi + 2) - px(src, s2, xi + 4)).abs()
                + (px(src, s, xi + 3) - px(src, s2, xi + 5)).abs();
            let c1 = (px(src, s, xi - 3) - px(src, s2, xi - 3)).abs()
                + (px(src, s, xi - 2) - px(src, s2, xi - 2)).abs()
                + (px(src, s, xi - 1) - px(src, s2, xi - 1)).abs()
                + (px(src, s, xi) - px(src, s2, xi)).abs()
                + (px(src, s, xi + 1) - px(src, s2, xi + 1)).abs()
                + (px(src, s, xi + 2) - px(src, s2, xi + 2)).abs()
                + (px(src, s, xi + 3) - px(src, s2, xi + 3)).abs()
                + (px(src, s, xi + 4) - px(src, s2, xi + 4)).abs();
            let c2 = (px(src, s, xi - 2) - px(src, s2, xi - 4)).abs()
                + (px(src, s, xi - 1) - px(src, s2, xi - 3)).abs()
                + (px(src, s, xi) - px(src, s2, xi - 2)).abs()
                + (px(src, s, xi + 1) - px(src, s2, xi - 1)).abs()
                + (px(src, s, xi + 2) - px(src, s2, xi)).abs()
                + (px(src, s, xi + 3) - px(src, s2, xi + 1)).abs()
                + (px(src, s, xi + 4) - px(src, s2, xi + 2)).abs()
                + (px(src, s, xi + 5) - px(src, s2, xi + 3)).abs();

            let val = if c0 < c1 && c1 <= c2 {
                (px(src, s, xi - 1) + px(src, s2, xi + 1)) >> 1
            } else if c2 < c1 && c1 <= c0 {
                (px(src, s, xi + 1) + px(src, s2, xi - 1)) >> 1
            } else {
                (px(src, s, xi) + px(src, s2, xi)) >> 1
            };
            dst[d + x] = val as u8;
        }
        d += i_dst;
        s += 2 * i_src;
    }
}

#[allow(clippy::too_many_arguments)]
fn x_deint_nxn(
    dst: &mut [u8],
    dst_base: usize,
    i_dst: usize,
    src: &[u8],
    src_base: usize,
    i_src: usize,
    width: usize,
    height: usize,
) {
    let mut ff = 0;
    let mut fr = 0;
    let mut fc = 0;
    if height >= 3 {
        for y in (0..height - 2).step_by(2) {
            let s = src_base + y * i_src;
            for x in 0..width {
                let s0 = px(src, s, x as isize);
                let s1 = px(src, s, i_src as isize + x as isize);
                let s2 = px(src, s, 2 * i_src as isize + x as isize);
                fr += ssd(s0 - s1);
                ff += ssd(s0 - s2);
            }
            if ff < fr && fr > (width as i32) / 2 {
                fc += 1;
            }
        }
    }
    let interlaced = fc >= 2;

    let mut d = dst_base;
    let mut s = src_base;
    for y in (0..height).step_by(2) {
        dst[d..d + width].copy_from_slice(&src[s..s + width]);
        d += i_dst;
        if y + 1 < height {
            for x in 0..width {
                let xi = x as isize;
                let v = if y + 2 < height {
                    if interlaced {
                        (px(src, s, xi) + px(src, s, 2 * i_src as isize + xi)) >> 1
                    } else {
                        (px(src, s, xi)
                            + 2 * px(src, s, i_src as isize + xi)
                            + px(src, s, 2 * i_src as isize + xi)
                            + 2)
                            >> 2
                    }
                } else {
                    (px(src, s, xi) + px(src, s, i_src as isize + xi)) >> 1
                };
                dst[d + x] = v as u8;
            }
        }
        d += i_dst;
        s += 2 * i_src;
    }
}

fn render_x(dst: &mut Picture, src: &Picture) -> VlcResult<()> {
    let n_planes = dst.planes.len().min(src.planes.len());
    for i_plane in 0..n_planes {
        let dstp = &mut dst.planes[i_plane];
        let srcp = &src.planes[i_plane];
        if dstp.visible_lines == 0 || dstp.visible_pitch == 0 {
            continue;
        }
        if dstp.pixels.len() < dstp.pitch.saturating_mul(dstp.visible_lines)
            || srcp.pixels.len() < srcp.pitch.saturating_mul(dstp.visible_lines)
        {
            return Err(VlcError::InvalidArg(
                "plane buffer too small for render_x fallback".into(),
            ));
        }
        let i_mby = ((dstp.visible_lines + 7) / 8).saturating_sub(1);
        let i_mbx = dstp.visible_pitch / 8;
        let i_mody = dstp.visible_lines - 8 * i_mby;
        let i_modx = dstp.visible_pitch - 8 * i_mbx;
        let i_dst = dstp.pitch;
        let i_src = srcp.pitch;

        for y in 0..i_mby {
            let mut d = 8 * y * i_dst;
            let mut s = 8 * y * i_src;
            for x in 0..i_mbx {
                if x_deint_8x8_detect(&srcp.pixels, s, i_src) {
                    if x == 0 || x == i_mbx - 1 {
                        x_deint_8x8_field_e(&mut dstp.pixels, d, i_dst, &srcp.pixels, s, i_src);
                    } else {
                        x_deint_8x8_field(&mut dstp.pixels, d, i_dst, &srcp.pixels, s, i_src);
                    }
                } else {
                    x_deint_8x8_merge(&mut dstp.pixels, d, i_dst, &srcp.pixels, s, i_src);
                }
                d += 8;
                s += 8;
            }
            if i_modx > 0 {
                x_deint_nxn(
                    &mut dstp.pixels,
                    d,
                    i_dst,
                    &srcp.pixels,
                    s,
                    i_src,
                    i_modx,
                    8,
                );
            }
        }

        if i_mody > 0 {
            let mut d = 8 * i_mby * i_dst;
            let mut s = 8 * i_mby * i_src;
            for _ in 0..i_mbx {
                x_deint_nxn(&mut dstp.pixels, d, i_dst, &srcp.pixels, s, i_src, 8, i_mody);
                d += 8;
                s += 8;
            }
            if i_modx > 0 {
                x_deint_nxn(
                    &mut dstp.pixels,
                    d,
                    i_dst,
                    &srcp.pixels,
                    s,
                    i_src,
                    i_modx,
                    i_mody,
                );
            }
        }
    }
    Ok(())
}

/// Renders one deinterlaced output frame using the Yadif algorithm (`RenderYadif` in `algo_yadif.c`).
///
/// - `order`: temporal field index (`0` = first, `1` = second, `2` = soft-repeated first).
/// - `field`: field to keep verbatim (`0` = top field, `1` = bottom field).
///
/// Returns `Ok(())` (`VLC_SUCCESS`) when `dst` is rendered (either via Yadif with 3 history
/// frames or via `RenderX` on the very first frame), or `Err(VlcError::Generic(_))`
/// (`VLC_EGENERIC`) when waiting for the 3-frame history buffer to fill (second frame).
pub fn render_yadif(
    filter: &mut YadifFilter,
    dst: &mut Picture,
    _src: Option<&Picture>,
    order: i32,
    field: i32,
) -> VlcResult<()> {
    if !(0..=2).contains(&order) {
        return Err(VlcError::InvalidArg(format!(
            "yadif order must be in 0..=2, got {order}"
        )));
    }
    if field != 0 && field != 1 {
        return Err(VlcError::InvalidArg(format!(
            "yadif field must be 0 or 1, got {field}"
        )));
    }

    let is_16bit = filter.sys.pixel_size == 2;

    let cur_nb_fields = filter.sys.context.history[1]
        .as_ref()
        .map_or(2, |c| c.nb_fields);
    let yadif_parity = compute_yadif_parity(cur_nb_fields, order)?;

    let (has_prev, has_cur, has_next) = (
        filter.sys.context.history[0].is_some(),
        filter.sys.context.history[1].is_some(),
        filter.sys.context.history[2].is_some(),
    );

    if has_prev && has_cur && has_next {
        let prev = filter.sys.context.history[0].as_ref().unwrap();
        let cur = filter.sys.context.history[1].as_ref().unwrap();
        let next = filter.sys.context.history[2].as_ref().unwrap();

        if dst.planes.len() > prev.planes.len()
            || dst.planes.len() > cur.planes.len()
            || dst.planes.len() > next.planes.len()
        {
            return Err(VlcError::InvalidArg(
                "history frame has fewer planes than destination".into(),
            ));
        }

        for (n, dstp) in dst.planes.iter_mut().enumerate() {
            let prevp = &prev.planes[n];
            let curp = &cur.planes[n];
            let nextp = &next.planes[n];

            if prevp.pitch != curp.pitch || curp.pitch != nextp.pitch {
                return Err(VlcError::InvalidArg(
                    "history picture plane pitches must match".into(),
                ));
            }
            if dstp.pixel_pitch == 0 {
                return Err(VlcError::InvalidArg("dst pixel_pitch must be > 0".into()));
            }

            let visible_lines = dstp.visible_lines;
            if visible_lines < 2 {
                continue;
            }

            for y in 1..visible_lines - 1 {
                if (y % 2) == field as usize || yadif_parity == YADIF_PARITY_BYPASS {
                    let dst_start = y * dstp.pitch;
                    let src_start = y * curp.pitch;
                    let copy_len = dstp.visible_pitch;
                    if dst_start + copy_len > dstp.pixels.len()
                        || src_start + copy_len > curp.pixels.len()
                    {
                        return Err(VlcError::InvalidArg(
                            "plane buffer too small for line copy".into(),
                        ));
                    }
                    dstp.pixels[dst_start..dst_start + copy_len]
                        .copy_from_slice(&curp.pixels[src_start..src_start + copy_len]);
                } else {
                    let mode = if y >= 2 && y < visible_lines - 2 {
                        YADIF_MODE_TEMPORAL_SPATIAL
                    } else {
                        YADIF_MODE_NO_SPATIAL
                    };
                    let width = dstp.visible_pitch / dstp.pixel_pitch;
                    let prefs = if y < visible_lines - 2 {
                        curp.pitch as isize
                    } else {
                        -(curp.pitch as isize)
                    };
                    let mrefs = if y - 1 != 0 {
                        -(curp.pitch as isize)
                    } else {
                        curp.pitch as isize
                    };

                    yadif_filter_line_core(
                        &mut dstp.pixels,
                        &prevp.pixels,
                        &curp.pixels,
                        &nextp.pixels,
                        y * dstp.pitch,
                        y * curp.pitch,
                        width,
                        prefs,
                        mrefs,
                        yadif_parity,
                        mode,
                        is_16bit,
                    )?;
                }

                // Duplicate the first and last lines.
                if y == 1 {
                    let copy_len = dstp
                        .pitch
                        .min(dstp.pixels.len().saturating_sub(dstp.pitch));
                    let (row0, rest) = dstp.pixels.split_at_mut(dstp.pitch);
                    row0[..copy_len].copy_from_slice(&rest[..copy_len]);
                } else if y == visible_lines - 2 {
                    let src_start = y * dstp.pitch;
                    let dst_start = (y + 1) * dstp.pitch;
                    let copy_len = dstp
                        .pitch
                        .min(dstp.pixels.len().saturating_sub(dst_start));
                    let (head, tail) = dstp.pixels.split_at_mut(dst_start);
                    tail[..copy_len].copy_from_slice(&head[src_start..src_start + copy_len]);
                }
            }
        }

        // `cur` will be rendered at the next frame too.
        filter.sys.context.frame_offset = 1;
        Ok(())
    } else if !has_prev && !has_cur && has_next {
        let next = filter.sys.context.history[2].as_ref().unwrap();
        render_x(dst, next)?;
        Ok(())
    } else {
        filter.sys.context.frame_offset = 1;
        Err(VlcError::Generic(
            "yadif requires three frames in history buffer".into(),
        ))
    }
}

/// Same as [`render_yadif`] with no temporal/field-doubling parameters (`order = 0, field = 0`),
/// mirroring `RenderYadifSingle` in `algo_yadif.c`.
pub fn render_yadif_single(
    filter: &mut YadifFilter,
    dst: &mut Picture,
    src: Option<&Picture>,
) -> VlcResult<()> {
    render_yadif(filter, dst, src, 0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_solid_picture(width: usize, height: usize, pixel_size: usize, val: u16) -> Picture {
        let mut plane = Plane::new(width, height, pixel_size);
        if pixel_size == 1 {
            plane.pixels.fill(val as u8);
        } else {
            for chunk in plane.pixels.chunks_exact_mut(2) {
                chunk.copy_from_slice(&val.to_ne_bytes());
            }
        }
        Picture::new(vec![plane])
    }

    #[test]
    fn parity_truth_table_and_validation() {
        assert_eq!(compute_yadif_parity(2, 0).unwrap(), 1);
        assert_eq!(compute_yadif_parity(2, 1).unwrap(), 0);
        // Soft field repeat (`nb_fields == 3`): 1, 2 (bypass), 0.
        assert_eq!(compute_yadif_parity(3, 0).unwrap(), 1);
        assert_eq!(compute_yadif_parity(3, 1).unwrap(), YADIF_PARITY_BYPASS);
        assert_eq!(compute_yadif_parity(3, 2).unwrap(), 0);

        assert!(matches!(compute_yadif_parity(2, -1), Err(VlcError::InvalidArg(_))));
        assert!(matches!(compute_yadif_parity(2, 3), Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn first_and_second_frame_history_transitions() {
        let mut filter = YadifFilter::new(1).unwrap();
        let frame1 = make_solid_picture(16, 16, 1, 80);
        filter.sys.context.push_frame(frame1);

        let mut dst = make_solid_picture(16, 16, 1, 0);
        // Frame 1: `[None, None, Some(next)]` -> uses RenderX fallback and succeeds.
        assert!(render_yadif_single(&mut filter, &mut dst, None).is_ok());
        assert_eq!(filter.sys.context.frame_offset, 0);
        assert_eq!(dst.planes[0].pixels[0], 80);

        // Frame 2: `[None, Some(cur), Some(next)]` -> sets frame_offset = 1 and returns Generic error.
        let frame2 = make_solid_picture(16, 16, 1, 120);
        filter.sys.context.push_frame(frame2);
        let res = render_yadif(&mut filter, &mut dst, None, 0, 0);
        assert!(matches!(res, Err(VlcError::Generic(_))));
        assert_eq!(filter.sys.context.frame_offset, 1);
    }

    #[test]
    fn yadif_8bit_interpolation_and_border_duplication() {
        let mut filter = YadifFilter::new(1).unwrap();
        let w = 10;
        let h = 8;

        // Build 3 identical static frames where even rows = 40 and odd rows = 100.
        // Keeping field 0 copies even rows verbatim; odd rows are interpolated between
        // spatial neighbors (40, 40) and temporal neighbors (100, 100).
        let make_striped = || {
            let mut pic = make_solid_picture(w, h, 1, 0);
            for y in 0..h {
                let val = if y % 2 == 0 { 40u8 } else { 100u8 };
                pic.planes[0].pixels[y * w..(y + 1) * w].fill(val);
            }
            pic
        };

        filter.sys.context.push_frame(make_striped());
        filter.sys.context.push_frame(make_striped());
        filter.sys.context.push_frame(make_striped());

        let mut dst = make_solid_picture(w, h, 1, 0);
        render_yadif(&mut filter, &mut dst, None, 0, 0).unwrap();
        assert_eq!(filter.sys.context.frame_offset, 1);

        let p = &dst.planes[0].pixels;
        // Row 1 (odd, border mode = YADIF_MODE_NO_SPATIAL): d = 100, diff = 0 -> clamped to 100.
        assert_eq!(&p[w..2 * w], &[100u8; 10]);
        // Row 2 (even, kept from cur) is 40.
        assert_eq!(&p[2 * w..3 * w], &[40u8; 10]);
        // Row 3 (odd, interior mode = YADIF_MODE_TEMPORAL_SPATIAL): alternating 40/100 stripes
        // trigger Yadif's spatial anti-combing check (b=d=f=100, c=e=40 => min_v=60, diff=60),
        // allowing spatial_pred = 40 to de-comb the line.
        assert_eq!(&p[3 * w..4 * w], &[40u8; 10]);
        // Row 0 duplicates Row 1, and Row h-1 duplicates Row h-2.
        assert_eq!(&p[0..w], &p[w..2 * w]);
        assert_eq!(&p[(h - 1) * w..h * w], &p[(h - 2) * w..(h - 1) * w]);

        // On a non-combed static step edge (rows 0..3 = 40, rows 3..8 = 100), interior row 3
        // has b=c=40 and d=e=f=100 so spatial clamping keeps diff = 0 -> temporal d = 100.
        let make_step = || {
            let mut pic = make_solid_picture(w, h, 1, 0);
            for y in 0..h {
                let val = if y < 3 { 40u8 } else { 100u8 };
                pic.planes[0].pixels[y * w..(y + 1) * w].fill(val);
            }
            pic
        };
        filter.sys.context.flush();
        filter.sys.context.push_frame(make_step());
        filter.sys.context.push_frame(make_step());
        filter.sys.context.push_frame(make_step());
        let mut dst_step = make_solid_picture(w, h, 1, 0);
        render_yadif(&mut filter, &mut dst_step, None, 0, 0).unwrap();
        assert_eq!(&dst_step.planes[0].pixels[3 * w..4 * w], &[100u8; 10]);
    }

    #[test]
    fn yadif_soft_field_repeat_bypass_and_16bit_support() {
        // 1) Soft field repeat bypass (`nb_fields == 3, order == 1`).
        let mut filter = YadifFilter::new(1).unwrap();
        let w = 8;
        let h = 6;
        let p0 = make_solid_picture(w, h, 1, 10);
        let mut p1 = make_solid_picture(w, h, 1, 0);
        p1.nb_fields = 3;
        for y in 0..h {
            p1.planes[0].pixels[y * w..(y + 1) * w].fill((y as u8) * 20 + 5);
        }
        let p2 = make_solid_picture(w, h, 1, 200);

        filter.sys.context.push_frame(p0);
        filter.sys.context.push_frame(p1);
        filter.sys.context.push_frame(p2);

        let mut dst = make_solid_picture(w, h, 1, 0);
        render_yadif(&mut filter, &mut dst, None, 1, 0).unwrap();
        // Interior lines 1..h-1 copied directly from `cur` (`y * 20 + 5`).
        for y in 1..h - 1 {
            assert_eq!(dst.planes[0].pixels[y * w], (y as u8) * 20 + 5);
        }
        // Line 0 duplicates line 1 (25), line h-1 duplicates line h-2 (85).
        assert_eq!(dst.planes[0].pixels[0], 25);
        assert_eq!(dst.planes[0].pixels[(h - 1) * w], 85);

        // 2) 16-bit path (`pixel_size == 2`) with moving temporal values.
        let mut filter16 = YadifFilter::new(2).unwrap();
        let f0 = make_solid_picture(8, 6, 2, 0x2000);
        let mut f1 = make_solid_picture(8, 6, 2, 0x1000);
        // Set even lines of `cur` (`f1`) to 0x3000 so spatial prediction is 0x3000.
        for y in (0..6).step_by(2) {
            for x in 0..8 {
                let idx = (y * 8 + x) * 2;
                f1.planes[0].pixels[idx..idx + 2].copy_from_slice(&0x3000u16.to_ne_bytes());
            }
        }
        let f2 = make_solid_picture(8, 6, 2, 0x2000);

        filter16.sys.context.push_frame(f0);
        filter16.sys.context.push_frame(f1);
        filter16.sys.context.push_frame(f2);

        let mut dst16 = make_solid_picture(8, 6, 2, 0);
        render_yadif(&mut filter16, &mut dst16, None, 0, 0).unwrap();

        // At row 3 (odd), prev2 = f0 (0x2000), next2 = f1 (0x1000) -> d = 0x1800,
        // spatial_pred = 0x3000, diff = max(0x0800, 0x1000, ...) -> spatial_pred clamped within range.
        let idx = (3 * 8 + 4) * 2;
        let sample = u16::from_ne_bytes([
            dst16.planes[0].pixels[idx],
            dst16.planes[0].pixels[idx + 1],
        ]);
        assert!((0x1800..=0x3000).contains(&sample));
    }
}
