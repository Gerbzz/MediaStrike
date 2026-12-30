//! Fast YV12/NV12 and planar/semi-planar chroma plane copy helpers.
//!
//! Pure-Rust port of upstream `videolan/vlc` `modules/video_chroma/copy.h`
//! (with corresponding implementations from `modules/video_chroma/copy.c`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2009–2010 Laurent Aimar
//! - Authors: Laurent Aimar, Victorien Le Couviour--Tuffet
//! - Licensed under the GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Copy cost factor when SSE2 acceleration is available (`CAN_COMPILE_SSE2`).
pub const COPY_COST_SIMD: f64 = 0.75;
/// Scalar fallback copy cost factor.
pub const COPY_COST_SCALAR: f64 = 1.0;

/// Relative chroma copy cost (`COPY_COST` in `copy.h`).
pub const COPY_COST: f64 = if cfg!(target_feature = "sse2") {
    COPY_COST_SIMD
} else {
    COPY_COST_SCALAR
};

/// Cache alignment requirement in bytes (64 bytes).
pub const COPY_CACHE_ALIGNMENT: usize = 64;
/// Minimum temporary cache buffer size in bytes (`16384`).
pub const COPY_CACHE_MIN_SIZE: usize = 16_384;

/// Standard YUV plane indices (`Y_PLANE`, `U_PLANE`, `V_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Chroma FourCC constants recognized by [`picture_UpdatePlanes`].
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// Scratch cache used by fast USWC/planar copy routines (`copy_cache_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
    pub size: usize,
}

#[allow(non_camel_case_types)]
pub type copy_cache_t = CopyCache;

/// Single image plane descriptor (`plane_t` subset needed by `copy.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyPlane {
    /// Backing pixel storage (`p_pixels`).
    pub pixels: Vec<u8>,
    /// Byte offset from the start of a contiguous frame buffer (`picture_UpdatePlanes`).
    pub offset: usize,
    /// Stride in bytes between consecutive rows (`i_pitch`).
    pub pitch: usize,
    /// Total number of allocated rows (`i_lines`).
    pub lines: usize,
    /// Visible bytes per row (`i_visible_pitch`).
    pub visible_pitch: usize,
    /// Visible number of rows (`i_visible_lines`).
    pub visible_lines: usize,
}

impl CopyPlane {
    /// Allocates a zero-initialized plane with the given byte pitch and line count.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            offset: 0,
            pitch,
            lines,
            visible_pitch: pitch,
            visible_lines: lines,
        }
    }
}

/// Destination picture descriptor (`picture_t` subset needed by `copy.h`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyPicture {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
    pub planes: Vec<CopyPlane>,
}

impl CopyPicture {
    /// Creates a new `CopyPicture` from explicit planes.
    pub fn new(chroma: VlcFourcc, width: usize, height: usize, planes: Vec<CopyPlane>) -> Self {
        Self {
            chroma,
            width,
            height,
            planes,
        }
    }

    /// Allocates a `CopyPicture` with `plane_specs` given as `(pitch, lines)` pairs.
    pub fn with_plane_dims(
        chroma: VlcFourcc,
        width: usize,
        height: usize,
        plane_specs: &[(usize, usize)],
    ) -> Self {
        let planes = plane_specs
            .iter()
            .map(|&(pitch, lines)| CopyPlane::new(pitch, lines))
            .collect();
        Self {
            chroma,
            width,
            height,
            planes,
        }
    }
}

/// Validates that a buffer has enough bytes for `lines` rows of `pitch` with `copy_bytes` accessed per row.
fn validate_plane_bounds(
    buf_len: usize,
    pitch: usize,
    lines: usize,
    copy_bytes: usize,
    label: &str,
) -> VlcResult<()> {
    if pitch == 0 {
        return Err(VlcError::InvalidArg(format!("{label}: pitch must be > 0")));
    }
    if lines == 0 {
        return Err(VlcError::InvalidArg(format!("{label}: lines must be > 0")));
    }
    if copy_bytes == 0 {
        return Err(VlcError::InvalidArg(format!(
            "{label}: copy width in bytes must be > 0"
        )));
    }
    let required = (lines - 1)
        .checked_mul(pitch)
        .and_then(|v| v.checked_add(copy_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label}: size overflow")))?;
    if buf_len < required {
        return Err(VlcError::InvalidArg(format!(
            "{label}: buffer too small ({buf_len} < {required})"
        )));
    }
    Ok(())
}

/// Validates the 16-bit bitshift contract from `copy.c`: `-6..=6` and even.
fn validate_bitshift(bitshift: i32) -> VlcResult<()> {
    if !(-6..=6).contains(&bitshift) || bitshift % 2 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid bitshift {bitshift}: expected even value in -6..=6"
        )));
    }
    Ok(())
}

/// Applies the signed bitshift to a 16-bit pixel sample.
#[inline]
fn shift_sample_u16(sample: u16, bitshift: i32) -> u16 {
    if bitshift == 0 {
        sample
    } else if bitshift > 0 {
        sample >> ((bitshift as u32) & 0xf)
    } else {
        sample << (((-bitshift) as u32) & 0xf)
    }
}

/// Copies a single 2D plane row-by-row, optionally shifting 16-bit samples.
fn copy_plane(
    dst: &mut [u8],
    dst_pitch: usize,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 {
        return Err(VlcError::InvalidArg("copy_plane: height must be > 0".into()));
    }
    let copy_pitch = src_pitch.min(dst_pitch);
    validate_plane_bounds(src.len(), src_pitch, height, copy_pitch, "copy_plane src")?;
    validate_plane_bounds(dst.len(), dst_pitch, height, copy_pitch, "copy_plane dst")?;

    if bitshift != 0 {
        let samples = copy_pitch / 2;
        for y in 0..height {
            let src_row = &src[y * src_pitch..y * src_pitch + samples * 2];
            let dst_row = &mut dst[y * dst_pitch..y * dst_pitch + samples * 2];
            for x in 0..samples {
                let sample = u16::from_ne_bytes([src_row[2 * x], src_row[2 * x + 1]]);
                let shifted = shift_sample_u16(sample, bitshift).to_ne_bytes();
                dst_row[2 * x] = shifted[0];
                dst_row[2 * x + 1] = shifted[1];
            }
        }
    } else if src_pitch == dst_pitch && src.len() >= copy_pitch * height && dst.len() >= copy_pitch * height {
        let total = copy_pitch * height;
        dst[..total].copy_from_slice(&src[..total]);
    } else {
        for y in 0..height {
            let src_row = &src[y * src_pitch..y * src_pitch + copy_pitch];
            let dst_row = &mut dst[y * dst_pitch..y * dst_pitch + copy_pitch];
            dst_row.copy_from_slice(src_row);
        }
    }
    Ok(())
}

/// De-interleaves an 8-bit semi-planar UV plane into separate planar U and V planes.
fn split_planes_8(
    dstu: &mut [u8],
    dstu_pitch: usize,
    dstv: &mut [u8],
    dstv_pitch: usize,
    src: &[u8],
    src_pitch: usize,
    height: usize,
) -> VlcResult<()> {
    if height == 0 {
        return Err(VlcError::InvalidArg(
            "split_planes_8: height must be > 0".into(),
        ));
    }
    let copy_pitch = (src_pitch / 2).min(dstu_pitch).min(dstv_pitch);
    validate_plane_bounds(src.len(), src_pitch, height, copy_pitch * 2, "split_8 src")?;
    validate_plane_bounds(dstu.len(), dstu_pitch, height, copy_pitch, "split_8 dstu")?;
    validate_plane_bounds(dstv.len(), dstv_pitch, height, copy_pitch, "split_8 dstv")?;

    for y in 0..height {
        let s = &src[y * src_pitch..y * src_pitch + copy_pitch * 2];
        let du = &mut dstu[y * dstu_pitch..y * dstu_pitch + copy_pitch];
        let dv = &mut dstv[y * dstv_pitch..y * dstv_pitch + copy_pitch];
        for x in 0..copy_pitch {
            du[x] = s[2 * x];
            dv[x] = s[2 * x + 1];
        }
    }
    Ok(())
}

/// De-interleaves a 16-bit semi-planar UV plane into separate planar U and V planes with bitshift.
fn split_planes_16(
    dstu: &mut [u8],
    dstu_pitch: usize,
    dstv: &mut [u8],
    dstv_pitch: usize,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 {
        return Err(VlcError::InvalidArg(
            "split_planes_16: height must be > 0".into(),
        ));
    }
    let copy_samples = (src_pitch / 4).min(dstu_pitch / 2).min(dstv_pitch / 2);
    validate_plane_bounds(
        src.len(),
        src_pitch,
        height,
        copy_samples * 4,
        "split_16 src",
    )?;
    validate_plane_bounds(
        dstu.len(),
        dstu_pitch,
        height,
        copy_samples * 2,
        "split_16 dstu",
    )?;
    validate_plane_bounds(
        dstv.len(),
        dstv_pitch,
        height,
        copy_samples * 2,
        "split_16 dstv",
    )?;

    for y in 0..height {
        let s = &src[y * src_pitch..y * src_pitch + copy_samples * 4];
        let du = &mut dstu[y * dstu_pitch..y * dstu_pitch + copy_samples * 2];
        let dv = &mut dstv[y * dstv_pitch..y * dstv_pitch + copy_samples * 2];
        for x in 0..copy_samples {
            let u = u16::from_ne_bytes([s[4 * x], s[4 * x + 1]]);
            let v = u16::from_ne_bytes([s[4 * x + 2], s[4 * x + 3]]);
            let u_out = shift_sample_u16(u, bitshift).to_ne_bytes();
            let v_out = shift_sample_u16(v, bitshift).to_ne_bytes();
            du[2 * x] = u_out[0];
            du[2 * x + 1] = u_out[1];
            dv[2 * x] = v_out[0];
            dv[2 * x + 1] = v_out[1];
        }
    }
    Ok(())
}

/// Interleaves separate 8-bit planar U and V planes into a semi-planar UV plane.
fn interleave_planes_8(
    dst_uv: &mut [u8],
    dst_pitch: usize,
    src_u: &[u8],
    src_u_pitch: usize,
    src_v: &[u8],
    src_v_pitch: usize,
    height: usize,
) -> VlcResult<()> {
    if height == 0 {
        return Err(VlcError::InvalidArg(
            "interleave_planes_8: height must be > 0".into(),
        ));
    }
    let copy_pitch = src_u_pitch.min(src_v_pitch).min(dst_pitch / 2);
    validate_plane_bounds(
        src_u.len(),
        src_u_pitch,
        height,
        copy_pitch,
        "interleave_8 src_u",
    )?;
    validate_plane_bounds(
        src_v.len(),
        src_v_pitch,
        height,
        copy_pitch,
        "interleave_8 src_v",
    )?;
    validate_plane_bounds(
        dst_uv.len(),
        dst_pitch,
        height,
        copy_pitch * 2,
        "interleave_8 dst_uv",
    )?;

    for y in 0..height {
        let su = &src_u[y * src_u_pitch..y * src_u_pitch + copy_pitch];
        let sv = &src_v[y * src_v_pitch..y * src_v_pitch + copy_pitch];
        let duv = &mut dst_uv[y * dst_pitch..y * dst_pitch + copy_pitch * 2];
        for x in 0..copy_pitch {
            duv[2 * x] = su[x];
            duv[2 * x + 1] = sv[x];
        }
    }
    Ok(())
}

/// Interleaves separate 16-bit planar U and V planes into a semi-planar UV plane with bitshift.
fn interleave_planes_16(
    dst_uv: &mut [u8],
    dst_pitch: usize,
    src_u: &[u8],
    src_u_pitch: usize,
    src_v: &[u8],
    src_v_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 {
        return Err(VlcError::InvalidArg(
            "interleave_planes_16: height must be > 0".into(),
        ));
    }
    let copy_samples = (src_u_pitch / 2).min(src_v_pitch / 2).min(dst_pitch / 4);
    validate_plane_bounds(
        src_u.len(),
        src_u_pitch,
        height,
        copy_samples * 2,
        "interleave_16 src_u",
    )?;
    validate_plane_bounds(
        src_v.len(),
        src_v_pitch,
        height,
        copy_samples * 2,
        "interleave_16 src_v",
    )?;
    validate_plane_bounds(
        dst_uv.len(),
        dst_pitch,
        height,
        copy_samples * 4,
        "interleave_16 dst_uv",
    )?;

    for y in 0..height {
        let su = &src_u[y * src_u_pitch..y * src_u_pitch + copy_samples * 2];
        let sv = &src_v[y * src_v_pitch..y * src_v_pitch + copy_samples * 2];
        let duv = &mut dst_uv[y * dst_pitch..y * dst_pitch + copy_samples * 4];
        for x in 0..copy_samples {
            let u = u16::from_ne_bytes([su[2 * x], su[2 * x + 1]]);
            let v = u16::from_ne_bytes([sv[2 * x], sv[2 * x + 1]]);
            let u_out = shift_sample_u16(u, bitshift).to_ne_bytes();
            let v_out = shift_sample_u16(v, bitshift).to_ne_bytes();
            duv[4 * x] = u_out[0];
            duv[4 * x + 1] = u_out[1];
            duv[4 * x + 2] = v_out[0];
            duv[4 * x + 3] = v_out[1];
        }
    }
    Ok(())
}

/// Initializes a `CopyCache` sized to at least `COPY_CACHE_MIN_SIZE`, rounded up to 64 bytes.
#[allow(non_snake_case)]
pub fn CopyInitCache(cache: &mut CopyCache, width: usize) -> VlcResult<()> {
    let aligned_width = width
        .checked_add(COPY_CACHE_ALIGNMENT - 1)
        .map(|w| w & !(COPY_CACHE_ALIGNMENT - 1))
        .ok_or(VlcError::NoMem)?;
    let size = aligned_width.max(COPY_CACHE_MIN_SIZE);
    cache.buffer = vec![0u8; size];
    cache.size = size;
    Ok(())
}

/// Releases the backing scratch buffer of a `CopyCache`.
#[allow(non_snake_case)]
pub fn CopyCleanCache(cache: &mut CopyCache) {
    cache.buffer.clear();
    cache.buffer.shrink_to_fit();
    cache.size = 0;
}

/// Copies a packed YUYV/RGB plane into plane 0 of `dst`.
#[allow(non_snake_case)]
pub fn CopyPacked(
    dst: &mut CopyPicture,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    let plane0 = dst
        .planes
        .get_mut(Y_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("CopyPacked: dst has no plane 0".into()))?;
    copy_plane(
        &mut plane0.pixels,
        plane0.pitch,
        src,
        src_pitch,
        height,
        0,
    )
}

/// Copies planes from NV12/NV21 to NV12/NV21 (`4:2:0` semi-planar to semi-planar).
#[allow(non_snake_case)]
pub fn Copy420_SP_to_SP(
    dst: &mut CopyPicture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_SP_to_SP: dst requires at least 2 planes".into(),
        ));
    }
    let p0 = &mut dst.planes[0];
    copy_plane(&mut p0.pixels, p0.pitch, src[0], src_pitch[0], height, 0)?;
    let p1 = &mut dst.planes[1];
    copy_plane(
        &mut p1.pixels,
        p1.pitch,
        src[1],
        src_pitch[1],
        height.div_ceil(2),
        0,
    )
}

/// Copies planes from I420/YV12 to I420/YV12 (`4:2:0` planar to planar).
#[allow(non_snake_case)]
pub fn Copy420_P_to_P(
    dst: &mut CopyPicture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_P_to_P: dst requires at least 3 planes".into(),
        ));
    }
    for n in 0..3 {
        let plane_height = if n == 0 { height } else { height.div_ceil(2) };
        let plane = &mut dst.planes[n];
        copy_plane(
            &mut plane.pixels,
            plane.pitch,
            src[n],
            src_pitch[n],
            plane_height,
            0,
        )?;
    }
    Ok(())
}

/// Copies planes from I420/YV12 to NV12/NV21 (`4:2:0` planar to semi-planar).
#[allow(non_snake_case)]
pub fn Copy420_P_to_SP(
    dst: &mut CopyPicture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_P_to_SP: dst requires at least 2 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(&mut y.pixels, y.pitch, src[0], src_pitch[0], height, 0)?;
    let uv = &mut dst.planes[1];
    interleave_planes_8(
        &mut uv.pixels,
        uv.pitch,
        src[U_PLANE],
        src_pitch[U_PLANE],
        src[V_PLANE],
        src_pitch[V_PLANE],
        height.div_ceil(2),
    )
}

/// Copies planes from NV12/NV21 to I420/YV12 (`4:2:0` semi-planar to planar).
#[allow(non_snake_case)]
pub fn Copy420_SP_to_P(
    dst: &mut CopyPicture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_SP_to_P: dst requires at least 3 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(&mut y.pixels, y.pitch, src[0], src_pitch[0], height, 0)?;
    let (first_two, rest) = dst.planes.split_at_mut(2);
    let u = &mut first_two[1];
    let v = &mut rest[0];
    split_planes_8(
        &mut u.pixels,
        u.pitch,
        &mut v.pixels,
        v.pitch,
        src[1],
        src_pitch[1],
        height.div_ceil(2),
    )
}

/// Copies planes from `I420_10` to `P010`.
///
/// A positive `bitshift` shifts bits to the right; a negative `bitshift` shifts bits to the left.
#[allow(non_snake_case)]
pub fn Copy420_16_P_to_SP(
    dst: &mut CopyPicture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    if dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_16_P_to_SP: dst requires at least 2 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(
        &mut y.pixels,
        y.pitch,
        src[0],
        src_pitch[0],
        height,
        bitshift,
    )?;
    let uv = &mut dst.planes[1];
    interleave_planes_16(
        &mut uv.pixels,
        uv.pitch,
        src[U_PLANE],
        src_pitch[U_PLANE],
        src[V_PLANE],
        src_pitch[V_PLANE],
        height.div_ceil(2),
        bitshift,
    )
}

/// Copies planes from `P010` to `I420_10`.
///
/// A positive `bitshift` shifts bits to the right; a negative `bitshift` shifts bits to the left.
#[allow(non_snake_case)]
pub fn Copy420_16_SP_to_P(
    dst: &mut CopyPicture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    if dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_16_SP_to_P: dst requires at least 3 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(
        &mut y.pixels,
        y.pitch,
        src[0],
        src_pitch[0],
        height,
        bitshift,
    )?;
    let (first_two, rest) = dst.planes.split_at_mut(2);
    let u = &mut first_two[1];
    let v = &mut rest[0];
    split_planes_16(
        &mut u.pixels,
        u.pitch,
        &mut v.pixels,
        v.pitch,
        src[1],
        src_pitch[1],
        height.div_ceil(2),
        bitshift,
    )
}

/// Copies planes from NV16/NV24 to I422/I444 (`4:2:2`/`4:4:4` semi-planar to planar).
#[allow(non_snake_case)]
pub fn Copy422_444_SP_to_P(
    dst: &mut CopyPicture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy422_444_SP_to_P: dst requires at least 3 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(&mut y.pixels, y.pitch, src[0], src_pitch[0], height, 0)?;
    let (first_two, rest) = dst.planes.split_at_mut(2);
    let u = &mut first_two[1];
    let v = &mut rest[0];
    split_planes_8(
        &mut u.pixels,
        u.pitch,
        &mut v.pixels,
        v.pitch,
        src[1],
        src_pitch[1],
        height,
    )
}

/// Copies planes from `P210`/`P410` to `I422_10`/`I444_10`.
///
/// A positive `bitshift` shifts bits to the right; a negative `bitshift` shifts bits to the left.
#[allow(non_snake_case)]
pub fn Copy422_444_16_SP_to_P(
    dst: &mut CopyPicture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    if dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy422_444_16_SP_to_P: dst requires at least 3 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(
        &mut y.pixels,
        y.pitch,
        src[0],
        src_pitch[0],
        height,
        bitshift,
    )?;
    let (first_two, rest) = dst.planes.split_at_mut(2);
    let u = &mut first_two[1];
    let v = &mut rest[0];
    split_planes_16(
        &mut u.pixels,
        u.pitch,
        &mut v.pixels,
        v.pitch,
        src[1],
        src_pitch[1],
        height,
        bitshift,
    )
}

/// Copies planes from I422/I444 to NV16/NV24 (`4:2:2`/`4:4:4` planar to semi-planar).
#[allow(non_snake_case)]
pub fn Copy422_444_P_to_SP(
    dst: &mut CopyPicture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy422_444_P_to_SP: dst requires at least 2 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(&mut y.pixels, y.pitch, src[0], src_pitch[0], height, 0)?;
    let uv = &mut dst.planes[1];
    interleave_planes_8(
        &mut uv.pixels,
        uv.pitch,
        src[U_PLANE],
        src_pitch[U_PLANE],
        src[V_PLANE],
        src_pitch[V_PLANE],
        height,
    )
}

/// Copies planes from `I422_10`/`I444_10` to `P210`/`P410`.
///
/// A positive `bitshift` shifts bits to the right; a negative `bitshift` shifts bits to the left.
#[allow(non_snake_case)]
pub fn Copy422_444_16_P_to_SP(
    dst: &mut CopyPicture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    if dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy422_444_16_P_to_SP: dst requires at least 2 planes".into(),
        ));
    }
    let y = &mut dst.planes[0];
    copy_plane(
        &mut y.pixels,
        y.pitch,
        src[0],
        src_pitch[0],
        height,
        bitshift,
    )?;
    let uv = &mut dst.planes[1];
    interleave_planes_16(
        &mut uv.pixels,
        uv.pitch,
        src[U_PLANE],
        src_pitch[U_PLANE],
        src[V_PLANE],
        src_pitch[V_PLANE],
        height,
        bitshift,
    )
}

/// Sets internal plane offsets, pitches, line counts, and (when `data` is non-empty)
/// populates each plane's pixel buffer from a contiguous surface buffer.
///
/// Mirrors `picture_UpdatePlanes(picture_t *picture, uint8_t *data, unsigned pitch)`.
#[allow(non_snake_case)]
pub fn picture_UpdatePlanes(
    picture: &mut CopyPicture,
    data: &[u8],
    pitch: usize,
) -> VlcResult<()> {
    if picture.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "picture_UpdatePlanes: picture must have at least 1 plane".into(),
        ));
    }

    let first_lines = picture.height;
    {
        let p0 = &mut picture.planes[0];
        p0.offset = 0;
        p0.pitch = pitch;
        p0.lines = first_lines;
        if p0.visible_pitch > p0.pitch || p0.visible_lines > p0.lines {
            return Err(VlcError::InvalidArg(
                "picture_UpdatePlanes: plane 0 visible dimensions exceed allocated dimensions"
                    .into(),
            ));
        }
    }

    let chroma = picture.chroma;
    if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV21 || chroma == VLC_CODEC_P010 {
        for n in 1..picture.planes.len() {
            let prev_end = picture.planes[n - 1]
                .offset
                .saturating_add(picture.planes[n - 1].lines.saturating_mul(picture.planes[n - 1].pitch));
            let p = &mut picture.planes[n];
            p.offset = prev_end;
            p.pitch = pitch;
            p.lines = picture.height / 2;
            if p.visible_pitch > p.pitch || p.visible_lines > p.lines {
                return Err(VlcError::InvalidArg(format!(
                    "picture_UpdatePlanes: plane {n} visible dimensions exceed allocated dimensions"
                )));
            }
        }
    } else if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        for n in 1..picture.planes.len() {
            let prev_end = picture.planes[n - 1]
                .offset
                .saturating_add(picture.planes[n - 1].lines.saturating_mul(picture.planes[n - 1].pitch));
            let p = &mut picture.planes[n];
            p.offset = prev_end;
            p.pitch = pitch / 2;
            p.lines = picture.height / 2;
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "picture_UpdatePlanes: unsupported chroma {chroma}"
        )));
    }

    if !data.is_empty() {
        let total_required = picture
            .planes
            .last()
            .map(|p| p.offset.saturating_add(p.lines.saturating_mul(p.pitch)))
            .unwrap_or(0);
        if data.len() < total_required {
            return Err(VlcError::InvalidArg(format!(
                "picture_UpdatePlanes: data slice too small ({} < {total_required})",
                data.len()
            )));
        }
        for p in &mut picture.planes {
            let byte_len = p.lines.saturating_mul(p.pitch);
            p.pixels = data[p.offset..p.offset + byte_len].to_vec();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_copy_cost_and_cache_lifecycle() {
        if cfg!(target_feature = "sse2") {
            assert_eq!(COPY_COST, 0.75);
        } else {
            assert_eq!(COPY_COST, 1.0);
        }

        let mut cache = CopyCache::default();
        CopyInitCache(&mut cache, 1920).expect("init cache");
        assert_eq!(cache.size, COPY_CACHE_MIN_SIZE);
        assert_eq!(cache.buffer.len(), COPY_CACHE_MIN_SIZE);

        CopyInitCache(&mut cache, 16_400).expect("resize cache");
        assert_eq!(cache.size, 16_448);
        assert_eq!(cache.size % COPY_CACHE_ALIGNMENT, 0);

        CopyCleanCache(&mut cache);
        assert_eq!(cache.size, 0);
        assert!(cache.buffer.is_empty());
    }

    #[test]
    fn test_copy_420_planar_semiplanar_odd_dimensions() {
        let mut cache = CopyCache::default();
        CopyInitCache(&mut cache, 8).unwrap();

        // 5x3 I420 -> NV12 -> I420 roundtrip (chroma height = ceil(3/2) = 2, chroma width = 3)
        let y_src = vec![
            1, 2, 3, 4, 5, 99, // pitch 6
            6, 7, 8, 9, 10, 99, //
            11, 12, 13, 14, 15, 99, //
        ];
        let u_src = vec![
            0x10, 0x20, 0x30, 0xff, // pitch 4
            0x40, 0x50, 0x60, 0xff, //
        ];
        let v_src = vec![
            0xa0, 0xb0, 0xc0, 0xff, // pitch 4
            0xd0, 0xe0, 0xf0, 0xff, //
        ];

        let mut nv12 = CopyPicture::with_plane_dims(VLC_CODEC_NV12, 5, 3, &[(6, 3), (8, 2)]);
        Copy420_P_to_SP(
            &mut nv12,
            [&y_src, &u_src, &v_src],
            [6, 4, 4],
            3,
            &cache,
        )
        .unwrap();
        assert_eq!(nv12.planes[0].pixels, y_src);
        assert_eq!(
            &nv12.planes[1].pixels[..8],
            &[0x10, 0xa0, 0x20, 0xb0, 0x30, 0xc0, 0xff, 0xff]
        );
        assert_eq!(
            &nv12.planes[1].pixels[8..16],
            &[0x40, 0xd0, 0x50, 0xe0, 0x60, 0xf0, 0xff, 0xff]
        );

        let mut i420_out =
            CopyPicture::with_plane_dims(VLC_CODEC_I420, 5, 3, &[(6, 3), (4, 2), (4, 2)]);
        let sp_planes = [
            nv12.planes[0].pixels.as_slice(),
            nv12.planes[1].pixels.as_slice(),
        ];
        Copy420_SP_to_P(&mut i420_out, sp_planes, [6, 8], 3, &cache).unwrap();
        assert_eq!(i420_out.planes[0].pixels, y_src);
        assert_eq!(i420_out.planes[1].pixels, u_src);
        assert_eq!(i420_out.planes[2].pixels, v_src);
    }

    #[test]
    fn test_copy_16bit_bitshift_roundtrip_and_validation() {
        let cache = CopyCache::default();
        let y_vals: [u16; 4] = [0x0102, 0x03ff, 0x0240, 0x0001];
        let u_vals: [u16; 2] = [0x0123, 0x02ab];
        let v_vals: [u16; 2] = [0x03cd, 0x00ef];

        let to_bytes = |vals: &[u16]| -> Vec<u8> {
            vals.iter().flat_map(|v| v.to_ne_bytes()).collect()
        };
        let from_bytes = |bytes: &[u8]| -> Vec<u16> {
            bytes
                .chunks_exact(2)
                .map(|c| u16::from_ne_bytes([c[0], c[1]]))
                .collect()
        };

        let y_src = to_bytes(&y_vals);
        let u_src = to_bytes(&u_vals);
        let v_src = to_bytes(&v_vals);

        let mut p010 = CopyPicture::with_plane_dims(VLC_CODEC_P010, 2, 2, &[(4, 2), (4, 1)]);
        Copy420_16_P_to_SP(&mut p010, [&y_src, &u_src, &v_src], [4, 2, 2], 2, -6, &cache)
            .unwrap();
        assert_eq!(
            from_bytes(&p010.planes[0].pixels),
            vec![0x0102 << 6, 0x03ff << 6, 0x0240 << 6, 0x0001 << 6]
        );
        assert_eq!(
            from_bytes(&p010.planes[1].pixels),
            vec![0x0123 << 6, 0x03cd << 6]
        );

        let mut i420_10 =
            CopyPicture::with_plane_dims(VLC_CODEC_I420, 2, 2, &[(4, 2), (2, 1), (2, 1)]);
        Copy420_16_SP_to_P(
            &mut i420_10,
            [&p010.planes[0].pixels, &p010.planes[1].pixels],
            [4, 4],
            2,
            6,
            &cache,
        )
        .unwrap();
        assert_eq!(from_bytes(&i420_10.planes[0].pixels), y_vals);
        assert_eq!(from_bytes(&i420_10.planes[1].pixels), vec![0x0123]);
        assert_eq!(from_bytes(&i420_10.planes[2].pixels), vec![0x03cd]);

        // Odd or out-of-range bitshift must be rejected
        assert!(matches!(
            Copy420_16_SP_to_P(
                &mut i420_10,
                [&p010.planes[0].pixels, &p010.planes[1].pixels],
                [4, 4],
                2,
                3,
                &cache,
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn test_copy_422_444_full_chroma_height() {
        let cache = CopyCache::default();
        let y = vec![10, 20, 30, 40];
        let u = vec![1, 2, 3, 4];
        let v = vec![5, 6, 7, 8];

        let mut nv24 = CopyPicture::with_plane_dims(
            VlcFourcc::from_bytes(*b"NV24"),
            2,
            2,
            &[(2, 2), (4, 2)],
        );
        Copy422_444_P_to_SP(&mut nv24, [&y, &u, &v], [2, 2, 2], 2, &cache).unwrap();
        assert_eq!(nv24.planes[1].pixels, vec![1, 5, 2, 6, 3, 7, 4, 8]);

        let mut i444 = CopyPicture::with_plane_dims(
            VlcFourcc::from_bytes(*b"I444"),
            2,
            2,
            &[(2, 2), (2, 2), (2, 2)],
        );
        Copy422_444_SP_to_P(
            &mut i444,
            [&nv24.planes[0].pixels, &nv24.planes[1].pixels],
            [2, 4],
            2,
            &cache,
        )
        .unwrap();
        assert_eq!(i444.planes[0].pixels, y);
        assert_eq!(i444.planes[1].pixels, u);
        assert_eq!(i444.planes[2].pixels, v);
    }

    #[test]
    fn test_picture_update_planes_layouts() {
        let raw_nv12: Vec<u8> = (0..24).collect();
        let mut nv12 = CopyPicture::new(
            VLC_CODEC_NV12,
            4,
            4,
            vec![CopyPlane::default(), CopyPlane::default()],
        );
        picture_UpdatePlanes(&mut nv12, &raw_nv12, 4).unwrap();
        assert_eq!(nv12.planes[0].offset, 0);
        assert_eq!(nv12.planes[0].pitch, 4);
        assert_eq!(nv12.planes[0].lines, 4);
        assert_eq!(nv12.planes[1].offset, 16);
        assert_eq!(nv12.planes[1].pitch, 4);
        assert_eq!(nv12.planes[1].lines, 2);
        assert_eq!(nv12.planes[1].pixels, (16u8..24).collect::<Vec<u8>>());

        let mut i420 = CopyPicture::new(
            VLC_CODEC_I420,
            4,
            4,
            vec![CopyPlane::default(), CopyPlane::default(), CopyPlane::default()],
        );
        picture_UpdatePlanes(&mut i420, &raw_nv12, 4).unwrap();
        assert_eq!(i420.planes[1].offset, 16);
        assert_eq!(i420.planes[1].pitch, 2);
        assert_eq!(i420.planes[2].offset, 20);
        assert_eq!(i420.planes[2].pitch, 2);
        assert_eq!(i420.planes[2].pixels, vec![20, 21, 22, 23]);

        let mut rgba = CopyPicture::new(
            VlcFourcc::from_bytes(*b"RGBA"),
            4,
            4,
            vec![CopyPlane::default()],
        );
        assert!(matches!(
            picture_UpdatePlanes(&mut rgba, &[], 16),
            Err(VlcError::Unsupported(_))
        ));
    }
}
