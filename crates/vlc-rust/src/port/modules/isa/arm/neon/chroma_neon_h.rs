//! ARM NEON chroma conversion buffer descriptors and routines.
//!
//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/neon/chroma_neon.h`
//! (and the corresponding fixed-point BT.709 / chroma-packing contracts in
//! `modules/isa/arm/neon/{i420_rgb,i420_rv16,nv12_rgb,nv21_rgb}.S`).
//!
//! Upstream license: GNU Lesser General Public License v2.1 or later
//! (`Copyright (C) 2011 Rémi Denis-Courmont`).

use crate::prelude::*;

/// Required plane start alignment and pitch granularity in bytes for NEON
/// chroma kernels ("Planes must start on a 16-bytes boundary. Pitches must be
/// multiples of 16 bytes even for subsampled components.").
pub const NEON_ALIGNMENT: usize = 16;

/// Fixed-point (Q6, scale 64) BT.709 luminance coefficient (`1.164 * 64`).
pub const COEF_Y: i32 = 74;
/// Fixed-point (Q6, scale 64) BT.709 Cr-to-R coefficient (`1.793 * 64`).
pub const COEF_RV: i32 = 115;
/// Fixed-point (Q6, scale 64) BT.709 Cb-to-G coefficient (`0.213 * 64`).
pub const COEF_GU: i32 = 14;
/// Fixed-point (Q6, scale 64) BT.709 Cr-to-G coefficient (`0.533 * 64`).
pub const COEF_GV: i32 = 34;
/// Fixed-point (Q6, scale 64) BT.709 Cb-to-B coefficient (`2.112 * 64`).
pub const COEF_BU: i32 = 135;

/// Pre-shifted chroma offset for red channel (`-248 * 64`).
pub const CHROMA_OFFSET_R: i32 = -15_872;
/// Pre-shifted chroma offset for green channel (`78 * 64`).
pub const CHROMA_OFFSET_G: i32 = 4_992;
/// Pre-shifted chroma offset for blue channel (`-288 * 64`).
pub const CHROMA_OFFSET_B: i32 = -18_432;

/// Planar YUV picture buffer (`struct yuv_planes`).
///
/// `pitch` corresponds to the luminance (`y`) component in bytes. Chrominance
/// (`u`, `v`) pitches are inferred from the color subsampling ratio (for I420
/// and I422, `pitch / 2`; for NV12/NV21 semiplanar input, `u` carries the
/// interleaved chroma plane at `pitch` bytes per chroma row and `v` may be
/// empty).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YuvPlanes {
    pub y: Vec<u8>,
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    pub pitch: usize,
}

impl YuvPlanes {
    /// Allocates zeroed planar YUV buffers for 4:2:0 or 4:2:2 planar layouts.
    pub fn new_planar(pitch: usize, height: usize, uv_height: usize, uv_pitch: usize) -> Self {
        Self {
            y: vec![0u8; pitch.saturating_mul(height)],
            u: vec![0u8; uv_pitch.saturating_mul(uv_height)],
            v: vec![0u8; uv_pitch.saturating_mul(uv_height)],
            pitch,
        }
    }

    /// Allocates zeroed buffers for semiplanar NV12/NV21 input (`u` holds
    /// interleaved chroma at `pitch` bytes per chroma row).
    pub fn new_semiplanar(pitch: usize, height: usize, uv_height: usize) -> Self {
        Self {
            y: vec![0u8; pitch.saturating_mul(height)],
            u: vec![0u8; pitch.saturating_mul(uv_height)],
            v: Vec::new(),
            pitch,
        }
    }

    /// Returns `true` when `pitch` satisfies the 16-byte NEON pitch alignment rule.
    pub const fn has_neon_pitch(&self) -> bool {
        is_neon_aligned_pitch(self.pitch)
    }
}

/// Planar chroma buffers (`struct uv_planes`).
///
/// `pitch` is in bytes for both `u` and `v` planes.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UvPlanes {
    pub u: Vec<u8>,
    pub v: Vec<u8>,
    pub pitch: usize,
}

impl UvPlanes {
    /// Allocates zeroed planar chroma buffers with the given stride and height.
    pub fn new(pitch: usize, height: usize) -> Self {
        let len = pitch.saturating_mul(height);
        Self {
            u: vec![0u8; len],
            v: vec![0u8; len],
            pitch,
        }
    }

    /// Returns `true` when `pitch` satisfies the 16-byte NEON pitch alignment rule.
    pub const fn has_neon_pitch(&self) -> bool {
        is_neon_aligned_pitch(self.pitch)
    }
}

/// Packed picture or interleaved chroma buffer (`struct yuv_pack`).
///
/// `pitch` is in bytes (not pixels).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct YuvPack {
    pub yuv: Vec<u8>,
    pub pitch: usize,
}

impl YuvPack {
    /// Allocates a zeroed packed buffer with `pitch * height` bytes.
    pub fn new(pitch: usize, height: usize) -> Self {
        Self {
            yuv: vec![0u8; pitch.saturating_mul(height)],
            pitch,
        }
    }

    /// Returns `true` when `pitch` satisfies the 16-byte NEON pitch alignment rule.
    pub const fn has_neon_pitch(&self) -> bool {
        is_neon_aligned_pitch(self.pitch)
    }
}

/// Returns `true` if `pitch` is a non-zero multiple of `NEON_ALIGNMENT` (16 bytes).
#[inline]
pub const fn is_neon_aligned_pitch(pitch: usize) -> bool {
    pitch != 0 && pitch % NEON_ALIGNMENT == 0
}

/// Rounds `size` up to the next multiple of `NEON_ALIGNMENT` (16).
#[inline]
pub const fn align_up_16(size: usize) -> usize {
    (size + (NEON_ALIGNMENT - 1)) & !(NEON_ALIGNMENT - 1)
}

/// Converts a single `(y, u, v)` pixel to `[r, g, b, 255]` using the exact
/// Q6 fixed-point coefficients and `vqrshrun.s16 #6` rounding from `i420_rgb.S`.
#[inline]
pub const fn yuv_to_rgba_pixel(y: u8, u: u8, v: u8) -> [u8; 4] {
    let lumi = (y as i32) * COEF_Y;
    let chro_r = CHROMA_OFFSET_R + (v as i32) * COEF_RV;
    let chro_g = CHROMA_OFFSET_G - ((u as i32) * COEF_GU + (v as i32) * COEF_GV);
    let chro_b = CHROMA_OFFSET_B + (u as i32) * COEF_BU;

    let r = clamp_q6_u8(saturate_i16(lumi + chro_r));
    let g = clamp_q6_u8(saturate_i16(lumi + chro_g));
    let b = clamp_q6_u8(saturate_i16(lumi + chro_b));
    [r, g, b, 255]
}

/// Packs 8-bit `(r, g, b)` channels into little-endian RGB565 (`RV16`) bytes,
/// matching the `vshl`/`vsri` bit-packing in `i420_rv16.S`.
#[inline]
pub const fn rgb_to_rv16_le(r: u8, g: u8, b: u8) -> [u8; 2] {
    let low = ((g & 0x1C) << 3) | (b >> 3);
    let high = (r & 0xF8) | (g >> 5);
    [low, high]
}

#[inline]
const fn saturate_i16(v: i32) -> i32 {
    if v < i16::MIN as i32 {
        i16::MIN as i32
    } else if v > i16::MAX as i32 {
        i16::MAX as i32
    } else {
        v
    }
}

#[inline]
const fn clamp_q6_u8(v: i32) -> u8 {
    let rounded = (v + 32) >> 6;
    if rounded < 0 {
        0
    } else if rounded > 255 {
        255
    } else {
        rounded as u8
    }
}

fn check_plane_bounds(
    buf_len: usize,
    pitch: usize,
    row_bytes: usize,
    rows: usize,
    label: &str,
) -> VlcResult<()> {
    if rows == 0 || row_bytes == 0 {
        return Ok(());
    }
    if pitch < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "{label} pitch ({pitch}) is smaller than row width ({row_bytes})"
        )));
    }
    let required = (rows - 1)
        .checked_mul(pitch)
        .and_then(|v| v.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} dimensions overflow")))?;
    if buf_len < required {
        return Err(VlcError::InvalidArg(format!(
            "{label} buffer too small: {buf_len} < {required}"
        )));
    }
    Ok(())
}

fn packed_422_to_i422(
    out: &mut YuvPlanes,
    input: &YuvPack,
    width: usize,
    height: usize,
    uyvy_order: bool,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    if width % 2 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "packed 4:2:2 width ({width}) must be even"
        )));
    }
    let uv_width = width / 2;
    let uv_pitch = out.pitch / 2;

    check_plane_bounds(input.yuv.len(), input.pitch, width * 2, height, "input yuv")?;
    check_plane_bounds(out.y.len(), out.pitch, width, height, "output y")?;
    check_plane_bounds(out.u.len(), uv_pitch, uv_width, height, "output u")?;
    check_plane_bounds(out.v.len(), uv_pitch, uv_width, height, "output v")?;

    for row in 0..height {
        let in_row = &input.yuv[row * input.pitch..row * input.pitch + width * 2];
        let y_row = &mut out.y[row * out.pitch..row * out.pitch + width];
        let u_row = &mut out.u[row * uv_pitch..row * uv_pitch + uv_width];
        let v_row = &mut out.v[row * uv_pitch..row * uv_pitch + uv_width];

        for pair in 0..uv_width {
            let base = pair * 4;
            if uyvy_order {
                u_row[pair] = in_row[base];
                y_row[pair * 2] = in_row[base + 1];
                v_row[pair] = in_row[base + 2];
                y_row[pair * 2 + 1] = in_row[base + 3];
            } else {
                y_row[pair * 2] = in_row[base];
                u_row[pair] = in_row[base + 1];
                y_row[pair * 2 + 1] = in_row[base + 2];
                v_row[pair] = in_row[base + 3];
            }
        }
    }
    Ok(())
}

/// YUYV (`Y0 U0 Y1 V0`) to planar I422 conversion (`yuyv_i422_neon`).
pub fn yuyv_i422_neon(
    out: &mut YuvPlanes,
    input: &YuvPack,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    packed_422_to_i422(out, input, width, height, false)
}

/// UYVY (`U0 Y0 V0 Y1`) to planar I422 conversion (`uyvy_i422_neon`).
pub fn uyvy_i422_neon(
    out: &mut YuvPlanes,
    input: &YuvPack,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    packed_422_to_i422(out, input, width, height, true)
}

/// Semiplanar interleaved chroma (`U0 V0 U1 V1 ...`) to planar `U` and `V`
/// conversion (`deinterleave_chroma_neon`).
///
/// `width` and `height` are in chroma samples (e.g., `luma_width / 2` and
/// `luma_height / 2` for 4:2:0).
pub fn deinterleave_chroma_neon(
    out: &mut UvPlanes,
    input: &YuvPack,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    check_plane_bounds(input.yuv.len(), input.pitch, width * 2, height, "input uv")?;
    check_plane_bounds(out.u.len(), out.pitch, width, height, "output u")?;
    check_plane_bounds(out.v.len(), out.pitch, width, height, "output v")?;

    for row in 0..height {
        let in_row = &input.yuv[row * input.pitch..row * input.pitch + width * 2];
        let u_row = &mut out.u[row * out.pitch..row * out.pitch + width];
        let v_row = &mut out.v[row * out.pitch..row * out.pitch + width];

        for col in 0..width {
            u_row[col] = in_row[col * 2];
            v_row[col] = in_row[col * 2 + 1];
        }
    }
    Ok(())
}

/// Planar I420 to RGBA conversion (`i420_rgb_neon`).
pub fn i420_rgb_neon(
    out: &mut YuvPack,
    input: &YuvPlanes,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    let uv_width = width.div_ceil(2);
    let uv_height = height.div_ceil(2);
    let uv_pitch = input.pitch / 2;

    check_plane_bounds(out.yuv.len(), out.pitch, width * 4, height, "output rgba")?;
    check_plane_bounds(input.y.len(), input.pitch, width, height, "input y")?;
    check_plane_bounds(input.u.len(), uv_pitch, uv_width, uv_height, "input u")?;
    check_plane_bounds(input.v.len(), uv_pitch, uv_width, uv_height, "input v")?;

    for row in 0..height {
        let y_row = &input.y[row * input.pitch..row * input.pitch + width];
        let uv_row_idx = (row / 2) * uv_pitch;
        let u_row = &input.u[uv_row_idx..uv_row_idx + uv_width];
        let v_row = &input.v[uv_row_idx..uv_row_idx + uv_width];
        let out_row = &mut out.yuv[row * out.pitch..row * out.pitch + width * 4];

        for col in 0..width {
            let rgba = yuv_to_rgba_pixel(y_row[col], u_row[col / 2], v_row[col / 2]);
            let dst = col * 4;
            out_row[dst..dst + 4].copy_from_slice(&rgba);
        }
    }
    Ok(())
}

/// Planar I420 to RGB565 (`RV16`, little-endian) conversion (`i420_rv16_neon`).
pub fn i420_rv16_neon(
    out: &mut YuvPack,
    input: &YuvPlanes,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    let uv_width = width.div_ceil(2);
    let uv_height = height.div_ceil(2);
    let uv_pitch = input.pitch / 2;

    check_plane_bounds(out.yuv.len(), out.pitch, width * 2, height, "output rv16")?;
    check_plane_bounds(input.y.len(), input.pitch, width, height, "input y")?;
    check_plane_bounds(input.u.len(), uv_pitch, uv_width, uv_height, "input u")?;
    check_plane_bounds(input.v.len(), uv_pitch, uv_width, uv_height, "input v")?;

    for row in 0..height {
        let y_row = &input.y[row * input.pitch..row * input.pitch + width];
        let uv_row_idx = (row / 2) * uv_pitch;
        let u_row = &input.u[uv_row_idx..uv_row_idx + uv_width];
        let v_row = &input.v[uv_row_idx..uv_row_idx + uv_width];
        let out_row = &mut out.yuv[row * out.pitch..row * out.pitch + width * 2];

        for col in 0..width {
            let [r, g, b, _] = yuv_to_rgba_pixel(y_row[col], u_row[col / 2], v_row[col / 2]);
            let rv16 = rgb_to_rv16_le(r, g, b);
            let dst = col * 2;
            out_row[dst..dst + 2].copy_from_slice(&rv16);
        }
    }
    Ok(())
}

fn semiplanar_rgb_neon(
    out: &mut YuvPack,
    input: &YuvPlanes,
    width: usize,
    height: usize,
    vu_order: bool,
) -> VlcResult<()> {
    if width == 0 || height == 0 {
        return Ok(());
    }
    let uv_row_bytes = width.div_ceil(2) * 2;
    let uv_height = height.div_ceil(2);

    check_plane_bounds(out.yuv.len(), out.pitch, width * 4, height, "output rgba")?;
    check_plane_bounds(input.y.len(), input.pitch, width, height, "input y")?;
    check_plane_bounds(
        input.u.len(),
        input.pitch,
        uv_row_bytes,
        uv_height,
        "input uv",
    )?;

    for row in 0..height {
        let y_row = &input.y[row * input.pitch..row * input.pitch + width];
        let uv_row_idx = (row / 2) * input.pitch;
        let uv_row = &input.u[uv_row_idx..uv_row_idx + uv_row_bytes];
        let out_row = &mut out.yuv[row * out.pitch..row * out.pitch + width * 4];

        for col in 0..width {
            let uv_idx = (col / 2) * 2;
            let (u, v) = if vu_order {
                (uv_row[uv_idx + 1], uv_row[uv_idx])
            } else {
                (uv_row[uv_idx], uv_row[uv_idx + 1])
            };
            let rgba = yuv_to_rgba_pixel(y_row[col], u, v);
            let dst = col * 4;
            out_row[dst..dst + 4].copy_from_slice(&rgba);
        }
    }
    Ok(())
}

/// Semiplanar NV21 (`Y`, interleaved `VU`) to RGBA conversion (`nv21_rgb_neon`).
///
/// Follows the upstream NEON ABI where `input.u` carries the interleaved `VU`
/// plane at `input.pitch` bytes per chroma row.
pub fn nv21_rgb_neon(
    out: &mut YuvPack,
    input: &YuvPlanes,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    semiplanar_rgb_neon(out, input, width, height, true)
}

/// Semiplanar NV12 (`Y`, interleaved `UV`) to RGBA conversion (`nv12_rgb_neon`).
///
/// Follows the upstream NEON ABI where `input.u` carries the interleaved `UV`
/// plane at `input.pitch` bytes per chroma row.
pub fn nv12_rgb_neon(
    out: &mut YuvPack,
    input: &YuvPlanes,
    width: usize,
    height: usize,
) -> VlcResult<()> {
    semiplanar_rgb_neon(out, input, width, height, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_alignment_and_constants() {
        assert_eq!(NEON_ALIGNMENT, 16);
        assert!(!is_neon_aligned_pitch(0));
        assert!(is_neon_aligned_pitch(16));
        assert!(!is_neon_aligned_pitch(24));
        assert_eq!(align_up_16(1), 16);
        assert_eq!(align_up_16(16), 16);
        assert_eq!(align_up_16(17), 32);
    }

    #[test]
    fn test_yuyv_and_uyvy_to_i422() {
        let mut pack = YuvPack::new(16, 2);
        // Row 0: Y0=10, U0=20, Y1=30, V0=40, Y2=50, U1=60, Y3=70, V1=80
        pack.yuv[..8].copy_from_slice(&[10, 20, 30, 40, 50, 60, 70, 80]);
        pack.yuv[16..24].copy_from_slice(&[11, 21, 31, 41, 51, 61, 71, 81]);

        let mut i422 = YuvPlanes::new_planar(16, 2, 2, 8);
        yuyv_i422_neon(&mut i422, &pack, 4, 2).unwrap();
        assert_eq!(&i422.y[..4], &[10, 30, 50, 70]);
        assert_eq!(&i422.u[..2], &[20, 60]);
        assert_eq!(&i422.v[..2], &[40, 80]);
        assert_eq!(&i422.y[16..20], &[11, 31, 51, 71]);
        assert_eq!(&i422.u[8..10], &[21, 61]);
        assert_eq!(&i422.v[8..10], &[41, 81]);

        let mut i422_uyvy = YuvPlanes::new_planar(16, 2, 2, 8);
        uyvy_i422_neon(&mut i422_uyvy, &pack, 4, 2).unwrap();
        assert_eq!(&i422_uyvy.u[..2], &[10, 50]);
        assert_eq!(&i422_uyvy.y[..4], &[20, 40, 60, 80]);
        assert_eq!(&i422_uyvy.v[..2], &[30, 70]);
    }

    #[test]
    fn test_deinterleave_chroma_neon() {
        let mut pack = YuvPack::new(16, 2);
        pack.yuv[..6].copy_from_slice(&[1, 2, 3, 4, 5, 6]);
        pack.yuv[16..22].copy_from_slice(&[7, 8, 9, 10, 11, 12]);

        let mut out = UvPlanes::new(16, 2);
        deinterleave_chroma_neon(&mut out, &pack, 3, 2).unwrap();
        assert_eq!(&out.u[..3], &[1, 3, 5]);
        assert_eq!(&out.v[..3], &[2, 4, 6]);
        assert_eq!(&out.u[16..19], &[7, 9, 11]);
        assert_eq!(&out.v[16..19], &[8, 10, 12]);
    }

    #[test]
    fn test_i420_nv12_nv21_rgb_and_rv16() {
        // 2x2 white-ish pixel block: Y=236, U=128, V=128 -> [255, 255, 255, 255]
        let mut i420 = YuvPlanes::new_planar(16, 2, 1, 8);
        i420.y[0..2].copy_from_slice(&[236, 236]);
        i420.y[16..18].copy_from_slice(&[236, 236]);
        i420.u[0] = 128;
        i420.v[0] = 128;

        let mut rgba = YuvPack::new(16, 2);
        i420_rgb_neon(&mut rgba, &i420, 2, 2).unwrap();
        assert_eq!(&rgba.yuv[0..8], &[255, 255, 255, 255, 255, 255, 255, 255]);
        assert_eq!(&rgba.yuv[16..24], &[255, 255, 255, 255, 255, 255, 255, 255]);

        let mut rv16 = YuvPack::new(16, 2);
        i420_rv16_neon(&mut rv16, &i420, 2, 2).unwrap();
        assert_eq!(&rv16.yuv[0..4], &[0xFF, 0xFF, 0xFF, 0xFF]);

        // Test NV12 vs NV21 chroma ordering with strong U/V contrast
        let mut nv12 = YuvPlanes::new_semiplanar(16, 2, 1);
        nv12.y[0..2].copy_from_slice(&[128, 128]);
        nv12.y[16..18].copy_from_slice(&[128, 128]);
        nv12.u[0..2].copy_from_slice(&[200, 60]); // U=200, V=60

        let mut out_nv12 = YuvPack::new(16, 2);
        nv12_rgb_neon(&mut out_nv12, &nv12, 2, 2).unwrap();
        let expected_nv12 = yuv_to_rgba_pixel(128, 200, 60);
        assert_eq!(&out_nv12.yuv[0..4], &expected_nv12);

        let mut out_nv21 = YuvPack::new(16, 2);
        nv21_rgb_neon(&mut out_nv21, &nv12, 2, 2).unwrap();
        let expected_nv21 = yuv_to_rgba_pixel(128, 60, 200);
        assert_eq!(&out_nv21.yuv[0..4], &expected_nv21);
        assert_ne!(expected_nv12, expected_nv21);
    }

    #[test]
    fn test_invalid_inputs_return_errors() {
        let pack = YuvPack::new(16, 2);
        let mut out = YuvPlanes::new_planar(16, 2, 2, 8);
        assert!(yuyv_i422_neon(&mut out, &pack, 3, 2).is_err());

        let small_pack = YuvPack::new(4, 1);
        let mut small_uv = UvPlanes::new(2, 1);
        assert!(deinterleave_chroma_neon(&mut small_uv, &small_pack, 4, 1).is_err());
    }
}
