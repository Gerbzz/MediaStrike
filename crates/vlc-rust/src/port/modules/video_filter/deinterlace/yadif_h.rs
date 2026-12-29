//! Pure-Rust port of `videolan/vlc` `modules/video_filter/deinterlace/yadif.h`.
//!
//! Upstream provenance:
//! - Original author: Copyright (C) 2006 Michael Niedermayer <michaelni@gmx.at> (FFmpeg)
//! - Upstream VLC path: `modules/video_filter/deinterlace/yadif.h`
//! - License: GNU General Public License v2.0 or later (GPL-2.0-or-later),
//!   integrated into VLC's deinterlace module (`LGPL-2.1-or-later` / `GPL-2.0-or-later`).
//!
//! Implements the core YADIF (Yet Another DeInterlacing Filter) spatial/temporal
//! line interpolation kernel for 8-bit and 16-bit video planes in safe pure Rust.

#[allow(unused_imports)]
use crate::prelude::*;

/// YADIF filtering mode enabling temporal/vertical spatial checks (`mode < 2`).
pub const YADIF_MODE_SPATIAL_CHECK: i32 = 0;

/// YADIF filtering mode bypassing the extra temporal/vertical spatial check (`mode >= 2`),
/// typically used near top/bottom image borders where 2-line vertical neighbors are unavailable.
pub const YADIF_MODE_NO_SPATIAL_CHECK: i32 = 2;

/// Absolute value helper matching upstream `FFABS`.
#[inline]
pub const fn ffabs(v: i32) -> i32 {
    v.abs()
}

/// Minimum of two values matching upstream `FFMIN`.
#[inline]
pub const fn ffmin(a: i32, b: i32) -> i32 {
    if a < b { a } else { b }
}

/// Maximum of two values matching upstream `FFMAX`.
#[inline]
pub const fn ffmax(a: i32, b: i32) -> i32 {
    if a > b { a } else { b }
}

/// Minimum of three values matching upstream `FFMIN3`.
#[inline]
pub const fn ffmin3(a: i32, b: i32, c: i32) -> i32 {
    ffmin(ffmin(a, b), c)
}

/// Maximum of three values matching upstream `FFMAX3`.
#[inline]
pub const fn ffmax3(a: i32, b: i32, c: i32) -> i32 {
    ffmax(ffmax(a, b), c)
}

/// Safely reads an 8-bit pixel at `base_offset + idx`, clamping to valid slice bounds.
#[inline]
fn sample_u8(buf: &[u8], base_offset: usize, idx: isize) -> i32 {
    if buf.is_empty() {
        return 0;
    }
    let pos = (base_offset as isize)
        .saturating_add(idx)
        .clamp(0, (buf.len() - 1) as isize) as usize;
    buf[pos] as i32
}

/// Safely reads a native-endian 16-bit pixel at `base_byte_offset + elem_idx * 2`,
/// clamping to valid slice bounds.
#[inline]
fn sample_u16_bytes(buf: &[u8], base_byte_offset: usize, elem_idx: isize) -> i32 {
    if buf.len() < 2 {
        return 0;
    }
    let byte_pos = (base_byte_offset as isize)
        .saturating_add(elem_idx.saturating_mul(2))
        .clamp(0, (buf.len() - 2) as isize) as usize;
    u16::from_ne_bytes([buf[byte_pos], buf[byte_pos + 1]]) as i32
}

/// Safely reads a 16-bit pixel from a `&[u16]` slice at `base_offset + idx`.
#[inline]
fn sample_u16(buf: &[u16], base_offset: usize, idx: isize) -> i32 {
    if buf.is_empty() {
        return 0;
    }
    let pos = (base_offset as isize)
        .saturating_add(idx)
        .clamp(0, (buf.len() - 1) as isize) as usize;
    buf[pos] as i32
}

/// Core YADIF `FILTER` + `CHECK` line algorithm parameterized over pixel readers and writer.
///
/// Mirrors the exact integer arithmetic, nested `CHECK(-1)/CHECK(-2)` and
/// `CHECK(1)/CHECK(2)` spatial edge-direction search, `mode < 2` temporal/vertical
/// limiting, and final `[d - diff, d + diff]` clamping from `yadif.h`.
#[allow(clippy::too_many_arguments)]
fn yadif_filter_line_core<RPrev, RCur, RNext, WDst>(
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
    read_prev: RPrev,
    read_cur: RCur,
    read_next: RNext,
    mut write_dst: WDst,
) where
    RPrev: Fn(isize) -> i32,
    RCur: Fn(isize) -> i32,
    RNext: Fn(isize) -> i32,
    WDst: FnMut(usize, i32),
{
    let parity_nonzero = parity != 0;
    let read_prev2 = |idx: isize| -> i32 {
        if parity_nonzero {
            read_prev(idx)
        } else {
            read_cur(idx)
        }
    };
    let read_next2 = |idx: isize| -> i32 {
        if parity_nonzero {
            read_cur(idx)
        } else {
            read_next(idx)
        }
    };

    for x in 0..w {
        let xi = x as isize;
        let xm = xi.saturating_add(mrefs);
        let xp = xi.saturating_add(prefs);

        let c = read_cur(xm);
        let d = (read_prev2(xi) + read_next2(xi)) >> 1;
        let e = read_cur(xp);

        let temporal_diff0 = ffabs(read_prev2(xi) - read_next2(xi));
        let temporal_diff1 = (ffabs(read_prev(xm) - c) + ffabs(read_prev(xp) - e)) >> 1;
        let temporal_diff2 = (ffabs(read_next(xm) - c) + ffabs(read_next(xp) - e)) >> 1;
        let mut diff = ffmax3(temporal_diff0 >> 1, temporal_diff1, temporal_diff2);

        let mut spatial_pred = (c + e) >> 1;
        let mut spatial_score = ffabs(read_cur(xm - 1) - read_cur(xp - 1))
            + ffabs(c - e)
            + ffabs(read_cur(xm + 1) - read_cur(xp + 1))
            - 1;

        let check_dir = |j: isize, spatial_score: &mut i32, spatial_pred: &mut i32| -> bool {
            let score = ffabs(read_cur(xm - 1 + j) - read_cur(xp - 1 - j))
                + ffabs(read_cur(xm + j) - read_cur(xp - j))
                + ffabs(read_cur(xm + 1 + j) - read_cur(xp + 1 - j));
            if score < *spatial_score {
                *spatial_score = score;
                *spatial_pred = (read_cur(xm + j) + read_cur(xp - j)) >> 1;
                true
            } else {
                false
            }
        };

        // Upstream `CHECK(-1) CHECK(-2) }}` and `CHECK(1) CHECK(2) }}`:
        // the +/-2 diagonal check is nested inside the +/-1 `if (score < spatial_score)`.
        if check_dir(-1, &mut spatial_score, &mut spatial_pred) {
            check_dir(-2, &mut spatial_score, &mut spatial_pred);
        }
        if check_dir(1, &mut spatial_score, &mut spatial_pred) {
            check_dir(2, &mut spatial_score, &mut spatial_pred);
        }

        if mode < 2 {
            let xm2 = xi.saturating_add(mrefs.saturating_mul(2));
            let xp2 = xi.saturating_add(prefs.saturating_mul(2));
            let b = (read_prev2(xm2) + read_next2(xm2)) >> 1;
            let f = (read_prev2(xp2) + read_next2(xp2)) >> 1;
            let max = ffmax3(d - e, d - c, ffmin(b - c, f - e));
            let min = ffmin3(d - e, d - c, ffmax(b - c, f - e));

            diff = ffmax3(diff, min, -max);
        }

        if spatial_pred > d + diff {
            spatial_pred = d + diff;
        } else if spatial_pred < d - diff {
            spatial_pred = d - diff;
        }

        write_dst(x, spatial_pred);
    }
}

/// Filters a single 8-bit scanline using the YADIF C reference algorithm (`yadif_filter_line_c`).
///
/// Each buffer slice is paired with its byte offset for the target scanline (`*_offset`).
/// `prefs` and `mrefs` are signed byte offsets to the next and previous scanlines.
/// `parity != 0` selects `prev`/`cur` as `prev2`/`next2`; `parity == 0` selects `cur`/`next`.
#[allow(clippy::too_many_arguments)]
pub fn yadif_filter_line_c(
    dst: &mut [u8],
    dst_offset: usize,
    prev: &[u8],
    prev_offset: usize,
    cur: &[u8],
    cur_offset: usize,
    next: &[u8],
    next_offset: usize,
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) {
    if w == 0 || dst_offset >= dst.len() {
        return;
    }
    let count = w.min(dst.len() - dst_offset);

    yadif_filter_line_core(
        count,
        prefs,
        mrefs,
        parity,
        mode,
        |idx| sample_u8(prev, prev_offset, idx),
        |idx| sample_u8(cur, cur_offset, idx),
        |idx| sample_u8(next, next_offset, idx),
        |x, val| {
            dst[dst_offset + x] = val.clamp(0, u8::MAX as i32) as u8;
        },
    );
}

/// Filters a single 16-bit scanline stored in native-endian byte buffers (`yadif_filter_line_c_16bit`).
///
/// `w` is the pixel width (in `u16` elements). `prefs` and `mrefs` are signed byte offsets
/// between scanlines (divided by 2 internally to obtain `u16` element offsets, matching upstream).
#[allow(clippy::too_many_arguments)]
pub fn yadif_filter_line_c_16bit(
    dst8: &mut [u8],
    dst_offset: usize,
    prev8: &[u8],
    prev_offset: usize,
    cur8: &[u8],
    cur_offset: usize,
    next8: &[u8],
    next_offset: usize,
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) {
    if w == 0 || dst_offset.saturating_add(1) >= dst8.len() {
        return;
    }
    let max_elems = (dst8.len() - dst_offset) / 2;
    let count = w.min(max_elems);
    let mrefs_elems = mrefs / 2;
    let prefs_elems = prefs / 2;

    yadif_filter_line_core(
        count,
        prefs_elems,
        mrefs_elems,
        parity,
        mode,
        |idx| sample_u16_bytes(prev8, prev_offset, idx),
        |idx| sample_u16_bytes(cur8, cur_offset, idx),
        |idx| sample_u16_bytes(next8, next_offset, idx),
        |x, val| {
            let byte_pos = dst_offset + x * 2;
            let clamped = val.clamp(0, u16::MAX as i32) as u16;
            dst8[byte_pos..byte_pos + 2].copy_from_slice(&clamped.to_ne_bytes());
        },
    );
}

/// Typed `&[u16]` variant of [`yadif_filter_line_c_16bit`] using `u16` element offsets and strides.
#[allow(clippy::too_many_arguments)]
pub fn yadif_filter_line_c_16bit_u16(
    dst: &mut [u16],
    dst_offset: usize,
    prev: &[u16],
    prev_offset: usize,
    cur: &[u16],
    cur_offset: usize,
    next: &[u16],
    next_offset: usize,
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) {
    if w == 0 || dst_offset >= dst.len() {
        return;
    }
    let count = w.min(dst.len() - dst_offset);

    yadif_filter_line_core(
        count,
        prefs,
        mrefs,
        parity,
        mode,
        |idx| sample_u16(prev, prev_offset, idx),
        |idx| sample_u16(cur, cur_offset, idx),
        |idx| sample_u16(next, next_offset, idx),
        |x, val| {
            dst[dst_offset + x] = val.clamp(0, u16::MAX as i32) as u16;
        },
    );
}

/// Safe pure-Rust equivalent of `vlcpriv_yadif_filter_line_ssse3` declared in `yadif.h`.
#[allow(clippy::too_many_arguments)]
pub fn vlcpriv_yadif_filter_line_ssse3(
    dst: &mut [u8],
    dst_offset: usize,
    prev: &[u8],
    prev_offset: usize,
    cur: &[u8],
    cur_offset: usize,
    next: &[u8],
    next_offset: usize,
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) {
    yadif_filter_line_c(
        dst,
        dst_offset,
        prev,
        prev_offset,
        cur,
        cur_offset,
        next,
        next_offset,
        w,
        prefs,
        mrefs,
        parity,
        mode,
    );
}

/// Safe pure-Rust equivalent of `vlcpriv_yadif_filter_line_sse2` declared in `yadif.h`.
#[allow(clippy::too_many_arguments)]
pub fn vlcpriv_yadif_filter_line_sse2(
    dst: &mut [u8],
    dst_offset: usize,
    prev: &[u8],
    prev_offset: usize,
    cur: &[u8],
    cur_offset: usize,
    next: &[u8],
    next_offset: usize,
    w: usize,
    prefs: isize,
    mrefs: isize,
    parity: i32,
    mode: i32,
) {
    yadif_filter_line_c(
        dst,
        dst_offset,
        prev,
        prev_offset,
        cur,
        cur_offset,
        next,
        next_offset,
        w,
        prefs,
        mrefs,
        parity,
        mode,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ff_math_helpers() {
        assert_eq!(ffabs(-42), 42);
        assert_eq!(ffabs(42), 42);
        assert_eq!(ffabs(0), 0);
        assert_eq!(ffmin(3, -5), -5);
        assert_eq!(ffmax(3, -5), 3);
        assert_eq!(ffmin3(10, -2, 4), -2);
        assert_eq!(ffmax3(10, -2, 4), 10);
    }

    #[test]
    fn test_yadif_8bit_static_and_zero_motion() {
        // 5 rows x 8 cols: static frame where prev == cur == next, alternating field stripes.
        let w = 8usize;
        let h = 5usize;
        let pitch = w as isize;
        let mut frame = vec![0u8; w * h];
        for y in 0..h {
            let val = if y % 2 == 0 { 100u8 } else { 200u8 };
            for x in 0..w {
                frame[y * w + x] = val;
            }
        }
        let mut dst = vec![0u8; w * h];
        let row2 = 2 * w;

        // With identical frames, temporal_diff0..2 == 0 -> diff == 0,
        // and mode == 2 (no spatial check) clamps spatial_pred(150) to d(200) -> 200.
        // Wait: row 2 has value 100, rows 1 and 3 have 200.
        // d = (prev2[row2] + next2[row2]) >> 1 = 100, diff = 0 -> output is 100.
        yadif_filter_line_c(
            &mut dst,
            row2,
            &frame,
            row2,
            &frame,
            row2,
            &frame,
            row2,
            w,
            pitch,
            -pitch,
            0,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );
        assert_eq!(&dst[row2..row2 + w], &[100u8; 8]);

        // With mode == 0, b and f (at +/-2*pitch = rows 0 and 4) are 100, c = e = 200, d = 100:
        // d-e = -100, d-c = -100, min(b-c, f-e) = -100 => max = -100 => -max = 100 => diff = 100.
        // spatial_pred = (200 + 200) >> 1 = 200, within [100-100, 100+100] -> outputs 200.
        yadif_filter_line_c(
            &mut dst,
            row2,
            &frame,
            row2,
            &frame,
            row2,
            &frame,
            row2,
            w,
            pitch,
            -pitch,
            1,
            YADIF_MODE_SPATIAL_CHECK,
        );
        assert_eq!(&dst[row2..row2 + w], &[200u8; 8]);
    }

    #[test]
    fn test_yadif_8bit_parity_and_simd_dispatch_wrappers() {
        let w = 8usize;
        let h = 5usize;
        let pitch = w as isize;
        let row2 = 2 * w;

        let mut prev = vec![240u8; w * h];
        let mut cur = vec![240u8; w * h];
        let mut next = vec![240u8; w * h];
        prev[row2..row2 + w].fill(20);
        cur[row2..row2 + w].fill(20);
        next[row2..row2 + w].fill(200);

        let mut dst_p0 = vec![0u8; w * h];
        let mut dst_p1 = vec![0u8; w * h];
        let mut dst_sse2 = vec![0u8; w * h];
        let mut dst_ssse3 = vec![0u8; w * h];

        // parity = 0 -> prev2 = cur(20), next2 = next(200) => d = 110, diff = 90 => clamped to 200
        yadif_filter_line_c(
            &mut dst_p0,
            row2,
            &prev,
            row2,
            &cur,
            row2,
            &next,
            row2,
            w,
            pitch,
            -pitch,
            0,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );
        // parity = 1 -> prev2 = prev(20), next2 = cur(20) => d = 20, diff = 0 => clamped to 20
        yadif_filter_line_c(
            &mut dst_p1,
            row2,
            &prev,
            row2,
            &cur,
            row2,
            &next,
            row2,
            w,
            pitch,
            -pitch,
            1,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );
        vlcpriv_yadif_filter_line_sse2(
            &mut dst_sse2,
            row2,
            &prev,
            row2,
            &cur,
            row2,
            &next,
            row2,
            w,
            pitch,
            -pitch,
            0,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );
        vlcpriv_yadif_filter_line_ssse3(
            &mut dst_ssse3,
            row2,
            &prev,
            row2,
            &cur,
            row2,
            &next,
            row2,
            w,
            pitch,
            -pitch,
            0,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );

        assert_eq!(dst_p0[row2 + 4], 200);
        assert_eq!(dst_p1[row2 + 4], 20);
        assert_ne!(dst_p0[row2 + 4], dst_p1[row2 + 4]);
        assert_eq!(dst_p0, dst_sse2);
        assert_eq!(dst_p0, dst_ssse3);
    }

    #[test]
    fn test_yadif_8bit_diagonal_edge_and_safe_borders() {
        let w = 8usize;
        let h = 3usize;
        let pitch = w as isize;
        let mut cur = vec![0u8; w * h];
        // Row 0: [10, 10, 10, 200, 200, 200, 200, 200]
        // Row 2: [10, 200, 200, 200, 200, 200, 200, 200]
        cur[0..w].copy_from_slice(&[10, 10, 10, 200, 200, 200, 200, 200]);
        cur[w..2 * w].copy_from_slice(&[0; 8]);
        cur[2 * w..3 * w].copy_from_slice(&[10, 200, 200, 200, 200, 200, 200, 200]);

        let prev = cur.clone();
        let mut next = cur.clone();
        // Make temporal_diff0 large at x=2 (d = (0 + 250)>>1 = 125, diff >= 125) so spatial_pred isn't clamped.
        next[w + 2] = 250;

        let mut dst = vec![0u8; w * h];
        yadif_filter_line_c(
            &mut dst,
            w,
            &prev,
            w,
            &cur,
            w,
            &next,
            w,
            w,
            pitch,
            -pitch,
            0,
            YADIF_MODE_NO_SPATIAL_CHECK,
        );
        // At x=2, CHECK(+1) finds exact diagonal match (200, 200) with score=0.
        assert_eq!(dst[w + 2], 200);

        // Zero-width and out-of-bounds offset calls must safely be no-ops.
        yadif_filter_line_c(&mut dst, 0, &prev, 0, &cur, 0, &next, 0, 0, pitch, -pitch, 0, 0);
        let oob_offset = dst.len() + 4;
        yadif_filter_line_c(
            &mut dst,
            oob_offset,
            &prev,
            0,
            &cur,
            0,
            &next,
            0,
            w,
            pitch,
            -pitch,
            0,
            0,
        );
    }

    #[test]
    fn test_yadif_16bit_byte_and_u16_variants() {
        let w = 8usize;
        let h = 5usize;
        let elem_pitch = w as isize;
        let byte_pitch = (w * 2) as isize;

        let mut prev_u16 = vec![1000u16; w * h];
        let mut cur_u16 = vec![3000u16; w * h];
        let mut next_u16 = vec![5000u16; w * h];
        // Give row 1 and row 3 of cur a distinct high-bit-depth value.
        for x in 0..w {
            prev_u16[w + x] = 4000;
            cur_u16[w + x] = 4000;
            next_u16[w + x] = 4000;
            prev_u16[3 * w + x] = 4000;
            cur_u16[3 * w + x] = 4000;
            next_u16[3 * w + x] = 4000;
        }

        let to_bytes = |src: &[u16]| -> Vec<u8> {
            let mut out = Vec::with_capacity(src.len() * 2);
            for &v in src {
                out.extend_from_slice(&v.to_ne_bytes());
            }
            out
        };

        let prev8 = to_bytes(&prev_u16);
        let cur8 = to_bytes(&cur_u16);
        let next8 = to_bytes(&next_u16);
        let mut dst8 = vec![0u8; w * h * 2];
        let mut dst_u16 = vec![0u16; w * h];

        let row2_elems = 2 * w;
        let row2_bytes = row2_elems * 2;

        yadif_filter_line_c_16bit(
            &mut dst8,
            row2_bytes,
            &prev8,
            row2_bytes,
            &cur8,
            row2_bytes,
            &next8,
            row2_bytes,
            w,
            byte_pitch,
            -byte_pitch,
            0,
            YADIF_MODE_SPATIAL_CHECK,
        );
        yadif_filter_line_c_16bit_u16(
            &mut dst_u16,
            row2_elems,
            &prev_u16,
            row2_elems,
            &cur_u16,
            row2_elems,
            &next_u16,
            row2_elems,
            w,
            elem_pitch,
            -elem_pitch,
            0,
            YADIF_MODE_SPATIAL_CHECK,
        );

        let dst_from_bytes: Vec<u16> = dst8
            .chunks_exact(2)
            .map(|c| u16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(dst_from_bytes, dst_u16);
        // d = (3000 + 5000)>>1 = 4000, c = e = 4000 => output = 4000.
        assert_eq!(dst_u16[row2_elems + 3], 4000);
    }
}
