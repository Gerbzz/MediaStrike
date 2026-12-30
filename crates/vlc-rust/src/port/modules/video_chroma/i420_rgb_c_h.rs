//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_rgb_c.h`.
//!
//! YUV transformation constants and fixed-point conversion coefficients for the
//! portable C I420-to-RGB/grayscale/palette lookup tables.
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/i420_rgb_c.h`
//! - Copyright (C) 1999, 2000 VLC authors and VideoLAN
//! - Authors: Vincent Seguin <seguin@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

/// Margin reserved on each side of the red lookup region for out-of-range
/// YUV-to-RGB clamping (`2 * RED_MARGIN + 256` entries total).
pub const RED_MARGIN: usize = 178;

/// Margin reserved on each side of the green lookup region for out-of-range
/// YUV-to-RGB clamping (`2 * GREEN_MARGIN + 256` entries total).
pub const GREEN_MARGIN: usize = 135;

/// Margin reserved on each side of the blue lookup region for out-of-range
/// YUV-to-RGB clamping (`2 * BLUE_MARGIN + 256` entries total).
pub const BLUE_MARGIN: usize = 224;

/// Zero-luminance base offset of the red table within the shared RGB lookup table
/// (covers indices `1323..1935`).
pub const RED_OFFSET: usize = 1501;

/// Zero-luminance base offset of the green table within the shared RGB lookup table
/// (covers indices `0..526`).
pub const GREEN_OFFSET: usize = 135;

/// Zero-luminance base offset of the blue table within the shared RGB lookup table
/// (covers indices `594..1298`).
pub const BLUE_OFFSET: usize = 818;

/// Total length of the cache-line-separated RGB lookup table (`RED_OFFSET + 256 + RED_MARGIN`).
pub const RGB_TABLE_SIZE: usize = 1935;

/// Margin reserved on each side of the grayscale Y-lookup table.
pub const GRAY_MARGIN: usize = 384;

/// Total length of the grayscale lookup table (`2 * GRAY_MARGIN + 256`).
pub const GRAY_TABLE_SIZE: usize = 1024;

/// Size of the YUV -> 8bpp palette lookup table.
pub const PALETTE_TABLE_SIZE: usize = 2176;

/// Fixed-point shift bit count used for YUV pixel conversion coefficients.
pub const SHIFT: u32 = 20;

/// Fixed-point coefficient for U contribution to green: `(int)(-0.391 * (1 << SHIFT) / 1.164)`.
pub const U_GREEN_COEF: i32 = ((-0.391_f64 * ((1_i32 << SHIFT) as f64)) / 1.164_f64) as i32;

/// Fixed-point coefficient for U contribution to blue: `(int)(2.018 * (1 << SHIFT) / 1.164)`.
pub const U_BLUE_COEF: i32 = ((2.018_f64 * ((1_i32 << SHIFT) as f64)) / 1.164_f64) as i32;

/// Fixed-point coefficient for V contribution to red: `(int)(1.596 * (1 << SHIFT) / 1.164)`.
pub const V_RED_COEF: i32 = ((1.596_f64 * ((1_i32 << SHIFT) as f64)) / 1.164_f64) as i32;

/// Fixed-point coefficient for V contribution to green: `(int)(-0.813 * (1 << SHIFT) / 1.164)`.
pub const V_GREEN_COEF: i32 = ((-0.813_f64 * ((1_i32 << SHIFT) as f64)) / 1.164_f64) as i32;

/// Computes the signed `(red, green, blue)` table index deltas from 8-bit `u` and `v`
/// chroma samples using the upstream BT.601 fixed-point coefficients (`>> SHIFT`).
#[inline]
pub const fn yuv_chroma_offsets(u: u8, v: u8) -> (i32, i32, i32) {
    let u_diff = (u as i32) - 128;
    let v_diff = (v as i32) - 128;
    let r_delta = (v_diff * V_RED_COEF) >> SHIFT;
    let g_delta = (u_diff * U_GREEN_COEF + v_diff * V_GREEN_COEF) >> SHIFT;
    let b_delta = (u_diff * U_BLUE_COEF) >> SHIFT;
    (r_delta, g_delta, b_delta)
}

/// Computes a bounds-checked index into the combined RGB lookup table given a
/// channel base offset (`RED_OFFSET`, `GREEN_OFFSET`, or `BLUE_OFFSET`), luminance `y`,
/// and signed chroma delta.
#[inline]
pub fn rgb_table_index(offset: usize, y: u8, chroma_delta: i32) -> VlcResult<usize> {
    let idx = (offset as isize) + (y as isize) + (chroma_delta as isize);
    if idx < 0 || (idx as usize) >= RGB_TABLE_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "RGB table index {idx} out of bounds [0, {RGB_TABLE_SIZE})"
        )));
    }
    Ok(idx as usize)
}

/// Computes a bounds-checked index into the grayscale lookup table for luminance `y`
/// and signed adjustment `delta`.
#[inline]
pub fn gray_table_index(y: u8, delta: i32) -> VlcResult<usize> {
    let idx = (GRAY_MARGIN as isize) + (y as isize) + (delta as isize);
    if idx < 0 || (idx as usize) >= GRAY_TABLE_SIZE {
        return Err(VlcError::InvalidArg(format!(
            "gray table index {idx} out of bounds [0, {GRAY_TABLE_SIZE})"
        )));
    }
    Ok(idx as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_offsets_and_margins_match_upstream_layout() {
        // Green region: 0..526
        assert_eq!(GREEN_OFFSET - GREEN_MARGIN, 0);
        let green_end = GREEN_OFFSET + 256 + GREEN_MARGIN;
        assert_eq!(green_end, 526);

        // Blue region: 594..1298 (disjoint from green)
        let blue_start = BLUE_OFFSET - BLUE_MARGIN;
        let blue_end = BLUE_OFFSET + 256 + BLUE_MARGIN;
        assert_eq!(blue_start, 594);
        assert_eq!(blue_end, 1298);
        assert!(green_end < blue_start);

        // Red region: 1323..1935 (disjoint from blue)
        let red_start = RED_OFFSET - RED_MARGIN;
        let red_end = RED_OFFSET + 256 + RED_MARGIN;
        assert_eq!(red_start, 1323);
        assert_eq!(red_end, RGB_TABLE_SIZE);
        assert!(blue_end < red_start);

        assert_eq!(2 * GRAY_MARGIN + 256, GRAY_TABLE_SIZE);
        assert_eq!(PALETTE_TABLE_SIZE, 2176);
    }

    #[test]
    fn fixed_point_coefficients_match_c_truncation() {
        assert_eq!(SHIFT, 20);
        assert_eq!(U_GREEN_COEF, -352_227);
        assert_eq!(U_BLUE_COEF, 1_817_892);
        assert_eq!(V_RED_COEF, 1_437_738);
        assert_eq!(V_GREEN_COEF, -732_381);
    }

    #[test]
    fn chroma_deltas_stay_within_channel_margins() {
        assert_eq!(yuv_chroma_offsets(128, 128), (0, 0, 0));

        for &u in &[0u8, 16, 128, 240, 255] {
            for &v in &[0u8, 16, 128, 240, 255] {
                let (r, g, b) = yuv_chroma_offsets(u, v);
                assert!(r.abs() <= RED_MARGIN as i32);
                assert!(g.abs() <= GREEN_MARGIN as i32);
                assert!(b.abs() <= BLUE_MARGIN as i32);

                for &y in &[0u8, 16, 128, 235, 255] {
                    assert!(rgb_table_index(RED_OFFSET, y, r).is_ok());
                    assert!(rgb_table_index(GREEN_OFFSET, y, g).is_ok());
                    assert!(rgb_table_index(BLUE_OFFSET, y, b).is_ok());
                }
            }
        }
    }

    #[test]
    fn checked_table_indices_reject_out_of_bounds() {
        assert_eq!(gray_table_index(0, 0).unwrap(), GRAY_MARGIN);
        assert!(gray_table_index(0, -(GRAY_MARGIN as i32) - 1).is_err());
        assert!(rgb_table_index(GREEN_OFFSET, 0, -(GREEN_MARGIN as i32) - 1).is_err());
        assert!(rgb_table_index(RED_OFFSET, 255, (RED_MARGIN as i32) + 1).is_err());
    }
}
