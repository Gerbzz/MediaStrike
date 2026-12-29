//! Pure-Rust port of `videolan/vlc` `modules/video_filter/hqdn3d.h`.
//!
//! Upstream provenance:
//! - Copyright (C) 2003 Daniel Moreno <comac@comac.darktech.org>
//! - Originally part of MPlayer (`GPL-2.0-or-later`), distributed in VideoLAN VLC
//!   under `modules/video_filter/hqdn3d.h` (`GPL-2.0-or-later` / `LGPL-2.1-or-later`
//!   repository provenance).
//!
//! High-quality 3D denoiser (spatial horizontal/vertical + temporal IIR low-pass
//! filter) operating on 8-bit planar video frames with 16-bit fixed-point state.

use crate::prelude::*;

/// Default spatial luma strength (`PARAM1_DEFAULT`).
pub const PARAM1_DEFAULT: f64 = 4.0;
/// Default spatial chroma strength (`PARAM2_DEFAULT`).
pub const PARAM2_DEFAULT: f64 = 3.0;
/// Default temporal luma strength (`PARAM3_DEFAULT`).
pub const PARAM3_DEFAULT: f64 = 6.0;

/// Number of `i32` entries in each lookup table (`512 * 16`).
pub const COEF_TABLE_LEN: usize = 512 * 16;
/// Zero-difference midpoint index inside a coefficient table (`16 * 256`).
pub const COEF_OFFSET: usize = 16 * 256;
/// Number of coefficient tables in `VfPriv` (`4`).
pub const COEF_PLANES: usize = 4;

/// Rounding/offset constants matching the upstream 16.8 / 24.8 fixed-point pipeline.
const LOWPASS_BIAS: i32 = 0x0100_07FF;
const TEMPORAL_ROUND_BIAS: u32 = 0x1000_007F;
const PIXEL_OUT_ROUND_BIAS: u32 = 0x1000_7FFF;

/// Filter private state mirroring upstream `struct vf_priv_s`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VfPriv {
    /// Precomputed 3D denoise lookup tables (`Coefs[4][512*16]`).
    pub coefs: [[i32; COEF_TABLE_LEN]; COEF_PLANES],
    /// Previous-line spatial state buffer (`Line`).
    pub line: Vec<u32>,
    /// Previous-frame temporal state buffers per plane (`Frame[3]`).
    pub frame: [Option<Vec<u16>>; 3],
}

impl Default for VfPriv {
    fn default() -> Self {
        Self::new()
    }
}

impl VfPriv {
    /// Allocates a zero-initialized `VfPriv` state.
    pub fn new() -> Self {
        Self {
            coefs: [[0i32; COEF_TABLE_LEN]; COEF_PLANES],
            line: Vec::new(),
            frame: [None, None, None],
        }
    }

    /// Allocates a `VfPriv` state with a line buffer sized for `width` pixels.
    pub fn with_width(width: usize) -> Self {
        Self {
            coefs: [[0i32; COEF_TABLE_LEN]; COEF_PLANES],
            line: vec![0u32; width],
            frame: [None, None, None],
        }
    }

    /// Ensures the line scratch buffer holds at least `width` elements.
    pub fn ensure_line_capacity(&mut self, width: usize) {
        if self.line.len() < width {
            self.line.resize(width, 0);
        }
    }

    /// Clears stored temporal frame histories for all 3 planes.
    pub fn reset_frames(&mut self) {
        self.frame = [None, None, None];
    }

    /// Precomputes the lookup table at `table_idx` (`0..COEF_PLANES`) for `dist25`.
    pub fn precalc_table(&mut self, table_idx: usize, dist25: f64) -> VlcResult<()> {
        let table = self.coefs.get_mut(table_idx).ok_or_else(|| {
            VlcError::InvalidArg(format!("coef table index {table_idx} out of range"))
        })?;
        precalc_coefs(table, dist25);
        Ok(())
    }
}

/// Validates plane dimensions, strides, and input/output buffer lengths.
///
/// Returns `Ok(false)` when `w == 0 || h == 0` (no-op frame).
fn validate_plane_args(
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    src_len: usize,
    dst_len: usize,
) -> VlcResult<bool> {
    if w == 0 || h == 0 {
        return Ok(false);
    }
    if s_stride < w {
        return Err(VlcError::InvalidArg(format!(
            "source stride {s_stride} < width {w}"
        )));
    }
    if d_stride < w {
        return Err(VlcError::InvalidArg(format!(
            "dest stride {d_stride} < width {w}"
        )));
    }
    let req_src = (h - 1)
        .checked_mul(s_stride)
        .and_then(|off| off.checked_add(w))
        .ok_or_else(|| VlcError::InvalidArg("source plane size overflow".to_string()))?;
    let req_dst = (h - 1)
        .checked_mul(d_stride)
        .and_then(|off| off.checked_add(w))
        .ok_or_else(|| VlcError::InvalidArg("dest plane size overflow".to_string()))?;
    if src_len < req_src {
        return Err(VlcError::InvalidArg(format!(
            "source buffer length {src_len} < required {req_src}"
        )));
    }
    if dst_len < req_dst {
        return Err(VlcError::InvalidArg(format!(
            "dest buffer length {dst_len} < required {req_dst}"
        )));
    }
    Ok(true)
}

fn validate_coef_table(name: &str, coef: &[i32]) -> VlcResult<()> {
    if coef.len() < COEF_TABLE_LEN {
        return Err(VlcError::InvalidArg(format!(
            "{name} coefficient table length {} < required {COEF_TABLE_LEN}",
            coef.len()
        )));
    }
    Ok(())
}

/// Fixed-point IIR low-pass lookup step (`LowPassMul`).
///
/// `prev_mul` and `curr_mul` are 24-bit scaled pixel intensities (8.16 fixed point).
#[inline]
pub fn low_pass_mul(prev_mul: u32, curr_mul: u32, coef: &[i32]) -> u32 {
    let d_mul = prev_mul.wrapping_sub(curr_mul) as i32;
    let d = ((d_mul.wrapping_add(LOWPASS_BIAS) as u32) >> 12) as usize;
    let delta = coef.get(d).copied().unwrap_or(0) as u32;
    curr_mul.wrapping_add(delta)
}

/// Temporal-only denoising pass (`deNoiseTemporal`).
pub fn denoise_temporal(
    frame: &[u8],
    frame_dest: &mut [u8],
    frame_ant: &mut [u16],
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    temporal: &[i32],
) -> VlcResult<()> {
    if !validate_plane_args(w, h, s_stride, d_stride, frame.len(), frame_dest.len())? {
        return Ok(());
    }
    validate_coef_table("temporal", temporal)?;
    let req_ant = w
        .checked_mul(h)
        .ok_or_else(|| VlcError::InvalidArg("temporal history size overflow".to_string()))?;
    if frame_ant.len() < req_ant {
        return Err(VlcError::InvalidArg(format!(
            "frame_ant length {} < required {req_ant}",
            frame_ant.len()
        )));
    }

    for y in 0..h {
        let src_row = &frame[y * s_stride..y * s_stride + w];
        let dst_row = &mut frame_dest[y * d_stride..y * d_stride + w];
        let ant_row = &mut frame_ant[y * w..y * w + w];
        for x in 0..w {
            let pixel_dst = low_pass_mul(
                (ant_row[x] as u32) << 8,
                (src_row[x] as u32) << 16,
                temporal,
            );
            ant_row[x] = (pixel_dst.wrapping_add(TEMPORAL_ROUND_BIAS) >> 8) as u16;
            dst_row[x] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;
        }
    }

    Ok(())
}

/// Spatial-only denoising pass (`deNoiseSpacial`).
#[allow(clippy::too_many_arguments)]
pub fn denoise_spacial(
    frame: &[u8],
    frame_dest: &mut [u8],
    line_ant: &mut [u32],
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    horizontal: &[i32],
    vertical: &[i32],
) -> VlcResult<()> {
    if !validate_plane_args(w, h, s_stride, d_stride, frame.len(), frame_dest.len())? {
        return Ok(());
    }
    if line_ant.len() < w {
        return Err(VlcError::InvalidArg(format!(
            "line_ant length {} < width {w}",
            line_ant.len()
        )));
    }
    validate_coef_table("horizontal", horizontal)?;
    validate_coef_table("vertical", vertical)?;

    // First pixel has no left nor top neighbor.
    let mut pixel_ant = (frame[0] as u32) << 16;
    let mut pixel_dst = pixel_ant;
    line_ant[0] = pixel_dst;
    frame_dest[0] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;

    // First line has no top neighbor, only left.
    // Note: preserves upstream hqdn3d.h behavior where `pixel_ant` stays at `frame[0] << 16`
    // across row 0 in `deNoiseSpacial`.
    for x in 1..w {
        pixel_dst = low_pass_mul(pixel_ant, (frame[x] as u32) << 16, horizontal);
        line_ant[x] = pixel_dst;
        frame_dest[x] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;
    }

    for y in 1..h {
        let s_off = y * s_stride;
        let d_off = y * d_stride;

        // First pixel on each line doesn't have previous pixel.
        pixel_ant = (frame[s_off] as u32) << 16;
        pixel_dst = low_pass_mul(line_ant[0], pixel_ant, vertical);
        line_ant[0] = pixel_dst;
        frame_dest[d_off] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;

        for x in 1..w {
            pixel_ant = low_pass_mul(pixel_ant, (frame[s_off + x] as u32) << 16, horizontal);
            pixel_dst = low_pass_mul(line_ant[x], pixel_ant, vertical);
            line_ant[x] = pixel_dst;
            frame_dest[d_off + x] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;
        }
    }

    Ok(())
}

/// Full 3D (spatial + temporal) plane denoiser (`deNoise`).
///
/// Lazily initializes `frame_ant` on first call, and automatically dispatches
/// to [`denoise_temporal`] or [`denoise_spacial`] when spatial or temporal
/// coefficients are disabled (`table[0] == 0`).
#[allow(clippy::too_many_arguments)]
pub fn denoise(
    frame: &[u8],
    frame_dest: &mut [u8],
    line_ant: &mut [u32],
    frame_ant_opt: &mut Option<Vec<u16>>,
    w: usize,
    h: usize,
    s_stride: usize,
    d_stride: usize,
    horizontal: &[i32],
    vertical: &[i32],
    temporal: &[i32],
) -> VlcResult<()> {
    if !validate_plane_args(w, h, s_stride, d_stride, frame.len(), frame_dest.len())? {
        return Ok(());
    }
    if line_ant.len() < w {
        return Err(VlcError::InvalidArg(format!(
            "line_ant length {} < width {w}",
            line_ant.len()
        )));
    }
    validate_coef_table("horizontal", horizontal)?;
    validate_coef_table("vertical", vertical)?;
    validate_coef_table("temporal", temporal)?;

    let ant_len = w
        .checked_mul(h)
        .ok_or_else(|| VlcError::InvalidArg("frame_ant size overflow".to_string()))?;

    if frame_ant_opt.is_none() {
        let mut init = vec![0u16; ant_len];
        for y in 0..h {
            let src = &frame[y * s_stride..y * s_stride + w];
            let dst = &mut init[y * w..y * w + w];
            for x in 0..w {
                dst[x] = (src[x] as u16) << 8;
            }
        }
        *frame_ant_opt = Some(init);
    }
    let frame_ant = frame_ant_opt
        .as_mut()
        .expect("frame_ant initialized")
        .as_mut_slice();
    if frame_ant.len() < ant_len {
        return Err(VlcError::InvalidArg(format!(
            "frame_ant length {} < required {ant_len}",
            frame_ant.len()
        )));
    }

    if horizontal[0] == 0 && vertical[0] == 0 {
        return denoise_temporal(frame, frame_dest, frame_ant, w, h, s_stride, d_stride, temporal);
    }
    if temporal[0] == 0 {
        return denoise_spacial(
            frame, frame_dest, line_ant, w, h, s_stride, d_stride, horizontal, vertical,
        );
    }

    // First pixel has no left nor top neighbor. Only previous frame.
    let mut pixel_ant = (frame[0] as u32) << 16;
    line_ant[0] = pixel_ant;
    let mut pixel_dst = low_pass_mul((frame_ant[0] as u32) << 8, pixel_ant, temporal);
    frame_ant[0] = (pixel_dst.wrapping_add(TEMPORAL_ROUND_BIAS) >> 8) as u16;
    frame_dest[0] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;

    // First line has no top neighbor. Only left one for each pixel and last frame.
    for x in 1..w {
        pixel_ant = low_pass_mul(pixel_ant, (frame[x] as u32) << 16, horizontal);
        line_ant[x] = pixel_ant;
        pixel_dst = low_pass_mul((frame_ant[x] as u32) << 8, pixel_ant, temporal);
        frame_ant[x] = (pixel_dst.wrapping_add(TEMPORAL_ROUND_BIAS) >> 8) as u16;
        frame_dest[x] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;
    }

    for y in 1..h {
        let s_off = y * s_stride;
        let d_off = y * d_stride;
        let line_prev = &mut frame_ant[y * w..y * w + w];

        // First pixel on each line doesn't have previous pixel.
        pixel_ant = (frame[s_off] as u32) << 16;
        line_ant[0] = low_pass_mul(line_ant[0], pixel_ant, vertical);
        pixel_dst = low_pass_mul((line_prev[0] as u32) << 8, line_ant[0], temporal);
        line_prev[0] = (pixel_dst.wrapping_add(TEMPORAL_ROUND_BIAS) >> 8) as u16;
        frame_dest[d_off] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;

        for x in 1..w {
            pixel_ant = low_pass_mul(pixel_ant, (frame[s_off + x] as u32) << 16, horizontal);
            line_ant[x] = low_pass_mul(line_ant[x], pixel_ant, vertical);
            pixel_dst = low_pass_mul((line_prev[x] as u32) << 8, line_ant[x], temporal);
            line_prev[x] = (pixel_dst.wrapping_add(TEMPORAL_ROUND_BIAS) >> 8) as u16;
            frame_dest[d_off + x] = (pixel_dst.wrapping_add(PIXEL_OUT_ROUND_BIAS) >> 16) as u8;
        }
    }

    Ok(())
}

/// Precomputes a 512x16 fixed-point low-pass coefficient lookup table (`PrecalcCoefs`).
///
/// `ct[0]` stores whether filtering is active (`1` if `dist25 != 0.0`, else `0`),
/// while entries `16..=8176` map quantized pixel intensity differences to filter deltas.
pub fn precalc_coefs(ct: &mut [i32; COEF_TABLE_LEN], dist25: f64) {
    let denom_arg = 1.0 - dist25 / 255.0 - 0.00001;
    let gamma = 0.25_f64.ln() / denom_arg.ln();

    for i in -(255_i32 * 16)..=(255_i32 * 16) {
        let simil: f64 = 1.0 - (i.abs() as f64) / (16.0 * 255.0);
        let c = simil.powf(gamma) * 65536.0 * (i as f64) / 16.0;
        let idx = ((COEF_OFFSET as isize) + (i as isize)) as usize;
        ct[idx] = if c < 0.0 {
            (c - 0.5) as i32
        } else {
            (c + 0.5) as i32
        };
    }

    ct[0] = i32::from(dist25 != 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_defaults_and_precalc_coefs_symmetry() {
        assert_eq!(PARAM1_DEFAULT, 4.0);
        assert_eq!(PARAM2_DEFAULT, 3.0);
        assert_eq!(PARAM3_DEFAULT, 6.0);
        assert_eq!(COEF_TABLE_LEN, 8192);

        let mut ct_zero = [0i32; COEF_TABLE_LEN];
        precalc_coefs(&mut ct_zero, 0.0);
        assert_eq!(ct_zero[0], 0);
        assert_eq!(ct_zero[COEF_OFFSET], 0);

        let mut ct = [0i32; COEF_TABLE_LEN];
        precalc_coefs(&mut ct, PARAM1_DEFAULT);
        assert_eq!(ct[0], 1);
        assert_eq!(ct[COEF_OFFSET], 0);
        for i in 1..=(255 * 16) {
            assert_eq!(ct[COEF_OFFSET + i], -ct[COEF_OFFSET - i]);
        }
    }

    #[test]
    fn test_low_pass_mul_identity_and_attenuation() {
        let mut ct = [0i32; COEF_TABLE_LEN];
        precalc_coefs(&mut ct, PARAM1_DEFAULT);

        for px in [0u32, 64, 128, 255] {
            let scaled = px << 16;
            assert_eq!(low_pass_mul(scaled, scaled, &ct), scaled);
        }

        // Small difference should pull current toward previous.
        let prev = 104u32 << 16;
        let curr = 100u32 << 16;
        let out = low_pass_mul(prev, curr, &ct);
        assert!(out > curr && out < prev);
    }

    #[test]
    fn test_denoise_dispatch_temporal_and_spatial() {
        let mut priv_state = VfPriv::with_width(4);
        priv_state.precalc_table(0, 0.0).unwrap();
        priv_state.precalc_table(1, PARAM3_DEFAULT).unwrap();

        let w = 4;
        let h = 2;
        let frame1 = vec![100u8; w * h];
        let mut dst1 = vec![0u8; w * h];
        let t_spatial = &priv_state.coefs[0];
        let t_temporal = &priv_state.coefs[1];

        // Temporal-only dispatch when spatial tables have [0] == 0.
        denoise(
            &frame1,
            &mut dst1,
            &mut priv_state.line,
            &mut priv_state.frame[0],
            w,
            h,
            w,
            w,
            t_spatial,
            t_spatial,
            t_temporal,
        )
        .unwrap();
        assert_eq!(dst1, frame1);
        assert!(priv_state.frame[0].is_some());

        // Step up slightly on pixel 0; temporal filter should attenuate jump.
        let mut frame2 = frame1.clone();
        frame2[0] = 104;
        let mut dst2 = vec![0u8; w * h];
        denoise(
            &frame2,
            &mut dst2,
            &mut priv_state.line,
            &mut priv_state.frame[0],
            w,
            h,
            w,
            w,
            t_spatial,
            t_spatial,
            t_temporal,
        )
        .unwrap();
        assert!(dst2[0] >= 100 && dst2[0] < 104);
        assert_eq!(dst2[1], 100);
    }

    #[test]
    fn test_denoise_combined_with_strides_and_reset() {
        let mut priv_state = VfPriv::with_width(4);
        priv_state.precalc_table(0, PARAM1_DEFAULT).unwrap();
        priv_state.precalc_table(1, PARAM3_DEFAULT).unwrap();

        let w = 4;
        let h = 3;
        let s_stride = 6;
        let d_stride = 5;
        let mut src = vec![0xAAu8; s_stride * h];
        for y in 0..h {
            for x in 0..w {
                src[y * s_stride + x] = 120;
            }
        }
        // Slight spike in interior pixel should be smoothed.
        src[1 * s_stride + 2] = 124;

        let mut dst = vec![0x55u8; d_stride * h];
        let t_spatial = &priv_state.coefs[0];
        let t_temporal = &priv_state.coefs[1];
        denoise(
            &src,
            &mut dst,
            &mut priv_state.line,
            &mut priv_state.frame[0],
            w,
            h,
            s_stride,
            d_stride,
            t_spatial,
            t_spatial,
            t_temporal,
        )
        .unwrap();

        // Padding byte at end of each destination row must remain untouched.
        for y in 0..h {
            assert_eq!(dst[y * d_stride + w], 0x55);
        }
        assert!(dst[1 * d_stride + 2] >= 120 && dst[1 * d_stride + 2] <= 124);

        priv_state.reset_frames();
        assert!(priv_state.frame.iter().all(Option::is_none));
    }

    #[test]
    fn test_validation_and_empty_dimensions() {
        let mut priv_state = VfPriv::new();
        let mut dst = Vec::new();
        let t0 = &priv_state.coefs[0];
        let t1 = &priv_state.coefs[1];

        // Zero-sized plane is a clean no-op.
        assert!(denoise(
            &[],
            &mut dst,
            &mut priv_state.line,
            &mut priv_state.frame[0],
            0,
            4,
            0,
            0,
            t0,
            t0,
            t1,
        )
        .is_ok());

        // Stride smaller than width returns InvalidArg.
        let src = [0u8; 8];
        let mut dst_small = [0u8; 8];
        let mut line = [0u32; 4];
        let err = denoise_spacial(&src, &mut dst_small, &mut line, 4, 2, 3, 4, t0, t0).unwrap_err();
        assert!(matches!(err, VlcError::InvalidArg(_)));
    }
}
