//! Pure-Rust port of `videolan/vlc` module `modules/video_chroma/copy.c`
//! (Fast YV12/NV12/P010/422/444 planar and semi-planar plane copy & conversion).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/video_chroma/copy.c` (and `copy.h`)
//! - Copyright (C) 2009-2010 Laurent Aimar
//! - Authors: Laurent Aimar <fenrir _AT_ videolan _DOT_ org>
//!            Victorien Le Couviour--Tuffet <victorien.lecouviour.tuffet@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   also compatible with GPL-2.0-or-later in MediaStrike.

use crate::prelude::*;

/// Relative copy cost constant from `copy.h` (`COPY_COST` without SSE2).
pub const COPY_COST: f64 = 1.0;

/// Relative copy cost constant from `copy.h` (`COPY_COST` when SSE2 USWC path is active).
pub const COPY_COST_SIMD: f64 = 0.75;

/// Cache line alignment used by `CopyInitCache`.
pub const COPY_CACHE_ALIGNMENT: usize = 64;

/// Minimum staging cache size in bytes allocated by `CopyInitCache`.
pub const COPY_CACHE_MIN_SIZE: usize = 16_384;

/// Standard VLC picture plane indices.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;
pub const PICTURE_PLANE_MAX: usize = 5;

/// Planar YUV 4:2:0 Y:U:V 8-bit (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YUV 4:2:0 Y:V:U 8-bit (`YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Planar YUV 4:2:0 10-bit stored on 16-bit LSB (`I0AL`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// Planar YUV 4:2:2 8-bit (`I422`).
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
/// Planar YUV 4:2:2 10-bit stored on 16-bit LSB (`I2AL`).
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
/// Planar YUV 4:4:4 8-bit (`I444`).
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
/// Planar YUV 4:4:4 10-bit stored on 16-bit LSB (`I4AL`).
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");

/// Semi-planar 2-plane Y/UV 4:2:0 8-bit (`NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Semi-planar 2-plane Y/VU 4:2:0 8-bit (`NV21`).
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
/// Semi-planar 2-plane Y/UV 4:2:2 8-bit (`NV16`).
pub const VLC_CODEC_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"NV16");
/// Semi-planar 2-plane Y/UV 4:4:4 8-bit (`NV24`).
pub const VLC_CODEC_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"NV24");
/// Semi-planar 2-plane Y/UV 4:2:0 10-bit MSB little-endian (`P010`).
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");
/// Semi-planar 2-plane Y/UV 4:2:2 10-bit MSB little-endian (`P210`).
pub const VLC_CODEC_P210: VlcFourcc = VlcFourcc::from_bytes(*b"P210");
/// Semi-planar 2-plane Y/UV 4:4:4 10-bit MSB little-endian (`P410`).
pub const VLC_CODEC_P410: VlcFourcc = VlcFourcc::from_bytes(*b"P410");

/// Temporary line cache (`copy_cache_t`) used by USWC/SIMD copy paths.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
    pub size: usize,
}

impl CopyCache {
    /// Creates and initializes a new [`CopyCache`] for lines of `width` bytes.
    pub fn new(width: usize) -> VlcResult<Self> {
        let mut cache = Self::default();
        CopyInitCache(&mut cache, width)?;
        Ok(cache)
    }

    /// Releases the internal cache buffer and resets `size` to 0.
    pub fn clean(&mut self) {
        CopyCleanCache(self);
    }
}

/// Video plane descriptor (`plane_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plane {
    pub p_pixels: Vec<u8>,
    /// Byte offset into a contiguous picture buffer when configured by [`picture_UpdatePlanes`].
    pub offset: usize,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_pixel_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

impl Plane {
    /// Allocates a plane with `lines` rows of `pitch` bytes.
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize) -> VlcResult<Self> {
        let total = lines
            .checked_mul(pitch)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".into()))?;
        Ok(Self {
            p_pixels: vec![0u8; total],
            offset: 0,
            i_lines: lines,
            i_pitch: pitch,
            i_pixel_pitch: pixel_pitch,
            i_visible_lines: lines,
            i_visible_pitch: pitch,
        })
    }
}

/// Minimal video format descriptor (`video_format_t`) for picture layout and plane updates.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
}

impl VideoFormat {
    /// Initializes a `VideoFormat` with 1:1 sample aspect ratio (`video_format_Setup`).
    pub fn setup(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_visible_width: visible_width,
            i_visible_height: visible_height,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: sar_num,
            i_sar_den: sar_den,
        }
    }
}

/// Video picture container (`picture_t`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub p: Vec<Plane>,
    pub i_planes: usize,
}

impl Picture {
    /// Allocates a `Picture` matching `fmt` with unaligned per-plane dimensions
    /// derived from [`vlc_fourcc_get_chroma_description`].
    pub fn new_from_format(fmt: &VideoFormat) -> VlcResult<Self> {
        let dsc = vlc_fourcc_get_chroma_description(fmt.i_chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported chroma {}", fmt.i_chroma))
        })?;
        let mut planes = Vec::with_capacity(dsc.plane_count);
        for i in 0..dsc.plane_count {
            let s = &dsc.p[i];
            let lines = (fmt.i_height as usize)
                .div_ceil(s.h.den as usize)
                .saturating_mul(s.h.num as usize);
            let pitch = (fmt.i_width as usize)
                .div_ceil(s.w.den as usize)
                .saturating_mul(s.w.num as usize)
                .saturating_mul(dsc.pixel_size);
            let vis_lines = (fmt.i_visible_height as usize)
                .div_ceil(s.h.den as usize)
                .saturating_mul(s.h.num as usize);
            let vis_pitch = (fmt.i_visible_width as usize)
                .div_ceil(s.w.den as usize)
                .saturating_mul(s.w.num as usize)
                .saturating_mul(dsc.pixel_size);

            let mut plane = Plane::new(lines, pitch, dsc.pixel_size)?;
            plane.i_visible_lines = vis_lines;
            plane.i_visible_pitch = vis_pitch;
            planes.push(plane);
        }
        Ok(Self {
            format: fmt.clone(),
            i_planes: planes.len(),
            p: planes,
        })
    }
}

/// Rational scaling factor for a single chroma plane.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlaneScale {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma description (`vlc_chroma_description_t`) for formats handled by `copy.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub p: [ChromaPlaneScale; 4],
    pub pixel_size: usize,
    pub pixel_bits: u32,
}

const fn planar_desc(n: usize, w_den: u32, h_den: u32, bits: u32) -> ChromaDescription {
    let one = VlcRational::new(1, 1);
    let sub = VlcRational::new(1, w_den);
    let sub_h = VlcRational::new(1, h_den);
    ChromaDescription {
        plane_count: n,
        p: [
            ChromaPlaneScale { w: one, h: one },
            ChromaPlaneScale { w: sub, h: sub_h },
            ChromaPlaneScale { w: sub, h: sub_h },
            ChromaPlaneScale { w: one, h: one },
        ],
        pixel_size: (bits as usize).div_ceil(8),
        pixel_bits: bits,
    }
}

const fn semiplanar_desc(w_den: u32, h_den: u32, bits: u32) -> ChromaDescription {
    let one = VlcRational::new(1, 1);
    ChromaDescription {
        plane_count: 2,
        p: [
            ChromaPlaneScale { w: one, h: one },
            ChromaPlaneScale {
                w: VlcRational::new(2, w_den),
                h: VlcRational::new(1, h_den),
            },
            ChromaPlaneScale { w: one, h: one },
            ChromaPlaneScale { w: one, h: one },
        ],
        pixel_size: (bits as usize).div_ceil(8),
        pixel_bits: bits,
    }
}

/// Returns the [`ChromaDescription`] for the YUV planar/semi-planar formats supported by `copy.c`.
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<ChromaDescription> {
    match fourcc {
        c if c == VLC_CODEC_I420 || c == VLC_CODEC_YV12 => Some(planar_desc(3, 2, 2, 8)),
        c if c == VLC_CODEC_I420_10L => Some(planar_desc(3, 2, 2, 10)),
        c if c == VLC_CODEC_I422 => Some(planar_desc(3, 2, 1, 8)),
        c if c == VLC_CODEC_I422_10L => Some(planar_desc(3, 2, 1, 10)),
        c if c == VLC_CODEC_I444 => Some(planar_desc(3, 1, 1, 8)),
        c if c == VLC_CODEC_I444_10L => Some(planar_desc(3, 1, 1, 10)),
        c if c == VLC_CODEC_NV12 || c == VLC_CODEC_NV21 => Some(semiplanar_desc(2, 2, 8)),
        c if c == VLC_CODEC_NV16 => Some(semiplanar_desc(2, 1, 8)),
        c if c == VLC_CODEC_NV24 => Some(semiplanar_desc(1, 1, 8)),
        c if c == VLC_CODEC_P010 => Some(semiplanar_desc(2, 2, 10)),
        c if c == VLC_CODEC_P210 => Some(semiplanar_desc(2, 1, 10)),
        c if c == VLC_CODEC_P410 => Some(semiplanar_desc(1, 1, 10)),
        _ => None,
    }
}

/// Initializes a [`CopyCache`] for lines of `width` bytes (`CopyInitCache`).
///
/// Matches upstream sizing: `max((width + 0x3f) & ~0x3f, 16384)`.
pub fn CopyInitCache(cache: &mut CopyCache, width: usize) -> VlcResult<()> {
    let aligned = width
        .checked_add(COPY_CACHE_ALIGNMENT - 1)
        .map(|v| v & !(COPY_CACHE_ALIGNMENT - 1))
        .ok_or_else(|| VlcError::InvalidArg("cache width overflow".into()))?;
    let size = aligned.max(COPY_CACHE_MIN_SIZE);
    cache.buffer = vec![0u8; size];
    cache.size = size;
    Ok(())
}

/// Releases the [`CopyCache`] buffer and resets its size to zero (`CopyCleanCache`).
pub fn CopyCleanCache(cache: &mut CopyCache) {
    cache.buffer.clear();
    cache.buffer.shrink_to_fit();
    cache.size = 0;
}

#[inline]
fn validate_bitshift(bitshift: i32) -> VlcResult<()> {
    if (-6..=6).contains(&bitshift) && bitshift % 2 == 0 {
        Ok(())
    } else {
        Err(VlcError::InvalidArg(format!(
            "bitshift must be an even integer in -6..=6, got {bitshift}"
        )))
    }
}

#[inline]
fn shift_sample(sample: u16, bitshift: i32) -> u16 {
    if bitshift > 0 {
        sample >> ((bitshift as u32) & 0xf)
    } else if bitshift < 0 {
        sample << (((-bitshift) as u32) & 0xf)
    } else {
        sample
    }
}

fn check_plane_bounds(
    buf_len: usize,
    pitch: usize,
    height: usize,
    row_bytes: usize,
    role: &str,
) -> VlcResult<()> {
    if height == 0 || pitch == 0 {
        return Err(VlcError::InvalidArg(format!(
            "{role}: height and pitch must be non-zero"
        )));
    }
    if row_bytes > pitch {
        return Err(VlcError::InvalidArg(format!(
            "{role}: row_bytes ({row_bytes}) exceeds pitch ({pitch})"
        )));
    }
    let last_offset = (height - 1)
        .checked_mul(pitch)
        .and_then(|o| o.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{role}: offset overflow")))?;
    if buf_len < last_offset {
        return Err(VlcError::InvalidArg(format!(
            "{role}: buffer too small ({buf_len} < {last_offset})"
        )));
    }
    Ok(())
}

/// Copies a single plane from `src` to `dst`, optionally shifting 16-bit LE samples (`CopyPlane`).
fn copy_plane(
    dst: &mut Plane,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 || src_pitch == 0 || dst.i_pitch == 0 {
        return Err(VlcError::InvalidArg(
            "copy_plane: height and pitches must be non-zero".into(),
        ));
    }
    let copy_pitch = src_pitch.min(dst.i_pitch);

    if bitshift != 0 {
        let sample_count = copy_pitch / 2;
        let row_bytes = sample_count * 2;
        check_plane_bounds(src.len(), src_pitch, height, row_bytes, "src")?;
        check_plane_bounds(dst.p_pixels.len(), dst.i_pitch, height, row_bytes, "dst")?;

        for y in 0..height {
            let src_off = y * src_pitch;
            let dst_off = y * dst.i_pitch;
            let src_row = &src[src_off..src_off + row_bytes];
            let dst_row = &mut dst.p_pixels[dst_off..dst_off + row_bytes];
            for (s, d) in src_row.chunks_exact(2).zip(dst_row.chunks_exact_mut(2)) {
                let val = u16::from_le_bytes([s[0], s[1]]);
                d.copy_from_slice(&shift_sample(val, bitshift).to_le_bytes());
            }
        }
        return Ok(());
    }

    if src_pitch == dst.i_pitch {
        let total = copy_pitch
            .checked_mul(height)
            .ok_or_else(|| VlcError::InvalidArg("copy_plane: size overflow".into()))?;
        if src.len() >= total && dst.p_pixels.len() >= total {
            dst.p_pixels[..total].copy_from_slice(&src[..total]);
            return Ok(());
        }
    }

    check_plane_bounds(src.len(), src_pitch, height, copy_pitch, "src")?;
    check_plane_bounds(dst.p_pixels.len(), dst.i_pitch, height, copy_pitch, "dst")?;
    for y in 0..height {
        let src_off = y * src_pitch;
        let dst_off = y * dst.i_pitch;
        dst.p_pixels[dst_off..dst_off + copy_pitch]
            .copy_from_slice(&src[src_off..src_off + copy_pitch]);
    }
    Ok(())
}

/// Splits an interleaved chroma plane (`src`) into planar U and V planes (`SplitPlanes` / `SplitPlanes16`).
fn split_planes(
    dst_u: &mut Plane,
    dst_v: &mut Plane,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    pixel_size: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 || src_pitch == 0 || dst_u.i_pitch == 0 || dst_v.i_pitch == 0 {
        return Err(VlcError::InvalidArg(
            "split_planes: height and pitches must be non-zero".into(),
        ));
    }
    if pixel_size != 1 && pixel_size != 2 {
        return Err(VlcError::InvalidArg(format!(
            "split_planes: unsupported pixel_size {pixel_size}"
        )));
    }

    let copy_elems = (src_pitch / (2 * pixel_size))
        .min(dst_u.i_pitch / pixel_size)
        .min(dst_v.i_pitch / pixel_size);
    let src_row_bytes = copy_elems * 2 * pixel_size;
    let dst_row_bytes = copy_elems * pixel_size;

    check_plane_bounds(src.len(), src_pitch, height, src_row_bytes, "src chroma")?;
    check_plane_bounds(
        dst_u.p_pixels.len(),
        dst_u.i_pitch,
        height,
        dst_row_bytes,
        "dst U",
    )?;
    check_plane_bounds(
        dst_v.p_pixels.len(),
        dst_v.i_pitch,
        height,
        dst_row_bytes,
        "dst V",
    )?;

    for y in 0..height {
        let src_row = &src[y * src_pitch..y * src_pitch + src_row_bytes];
        let u_row = &mut dst_u.p_pixels[y * dst_u.i_pitch..y * dst_u.i_pitch + dst_row_bytes];
        let v_row = &mut dst_v.p_pixels[y * dst_v.i_pitch..y * dst_v.i_pitch + dst_row_bytes];

        if pixel_size == 1 {
            for (x, pair) in src_row.chunks_exact(2).enumerate() {
                u_row[x] = pair[0];
                v_row[x] = pair[1];
            }
        } else {
            for (x, quad) in src_row.chunks_exact(4).enumerate() {
                let u = shift_sample(u16::from_le_bytes([quad[0], quad[1]]), bitshift);
                let v = shift_sample(u16::from_le_bytes([quad[2], quad[3]]), bitshift);
                u_row[2 * x..2 * x + 2].copy_from_slice(&u.to_le_bytes());
                v_row[2 * x..2 * x + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    Ok(())
}

/// Interleaves planar U and V planes into a semi-planar UV plane (`INTERLEAVE_UV*`).
fn interleave_planes(
    dst_uv: &mut Plane,
    src_u: &[u8],
    src_u_pitch: usize,
    src_v: &[u8],
    src_v_pitch: usize,
    copy_lines: usize,
    pixel_size: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if copy_lines == 0 || src_u_pitch == 0 || src_v_pitch == 0 || dst_uv.i_pitch == 0 {
        return Err(VlcError::InvalidArg(
            "interleave_planes: height and pitches must be non-zero".into(),
        ));
    }
    if pixel_size != 1 && pixel_size != 2 {
        return Err(VlcError::InvalidArg(format!(
            "interleave_planes: unsupported pixel_size {pixel_size}"
        )));
    }

    let copy_elems = (src_u_pitch / pixel_size)
        .min(src_v_pitch / pixel_size)
        .min(dst_uv.i_pitch / (2 * pixel_size));
    let src_row_bytes = copy_elems * pixel_size;
    let dst_row_bytes = copy_elems * 2 * pixel_size;

    check_plane_bounds(
        src_u.len(),
        src_u_pitch,
        copy_lines,
        src_row_bytes,
        "src U",
    )?;
    check_plane_bounds(
        src_v.len(),
        src_v_pitch,
        copy_lines,
        src_row_bytes,
        "src V",
    )?;
    check_plane_bounds(
        dst_uv.p_pixels.len(),
        dst_uv.i_pitch,
        copy_lines,
        dst_row_bytes,
        "dst UV",
    )?;

    for line in 0..copy_lines {
        let u_row = &src_u[line * src_u_pitch..line * src_u_pitch + src_row_bytes];
        let v_row = &src_v[line * src_v_pitch..line * src_v_pitch + src_row_bytes];
        let uv_row = &mut dst_uv.p_pixels[line * dst_uv.i_pitch..line * dst_uv.i_pitch + dst_row_bytes];

        if pixel_size == 1 {
            for col in 0..copy_elems {
                uv_row[2 * col] = u_row[col];
                uv_row[2 * col + 1] = v_row[col];
            }
        } else {
            for col in 0..copy_elems {
                let u = shift_sample(
                    u16::from_le_bytes([u_row[2 * col], u_row[2 * col + 1]]),
                    bitshift,
                );
                let v = shift_sample(
                    u16::from_le_bytes([v_row[2 * col], v_row[2 * col + 1]]),
                    bitshift,
                );
                uv_row[4 * col..4 * col + 2].copy_from_slice(&u.to_le_bytes());
                uv_row[4 * col + 2..4 * col + 4].copy_from_slice(&v.to_le_bytes());
            }
        }
    }
    Ok(())
}

fn copy_sp_to_p_impl(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    chroma_height: usize,
    pixel_size: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 || src_pitch[0] == 0 || src_pitch[1] == 0 {
        return Err(VlcError::InvalidArg(
            "copy_sp_to_p: height and source pitches must be non-zero".into(),
        ));
    }
    if dst.p.len() < 3 {
        return Err(VlcError::InvalidArg(
            "copy_sp_to_p: destination picture must have at least 3 planes".into(),
        ));
    }

    let (head, tail) = dst.p.split_at_mut(1);
    let (u_slice, v_slice) = tail.split_at_mut(1);
    copy_plane(&mut head[0], src[0], src_pitch[0], height, bitshift)?;
    split_planes(
        &mut u_slice[0],
        &mut v_slice[0],
        src[1],
        src_pitch[1],
        chroma_height,
        pixel_size,
        bitshift,
    )
}

fn copy_p_to_sp_impl(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    chroma_height: usize,
    pixel_size: usize,
    bitshift: i32,
) -> VlcResult<()> {
    if height == 0 || src_pitch[0] == 0 || src_pitch[1] == 0 || src_pitch[2] == 0 {
        return Err(VlcError::InvalidArg(
            "copy_p_to_sp: height and source pitches must be non-zero".into(),
        ));
    }
    if dst.p.len() < 2 {
        return Err(VlcError::InvalidArg(
            "copy_p_to_sp: destination picture must have at least 2 planes".into(),
        ));
    }

    let (head, tail) = dst.p.split_at_mut(1);
    copy_plane(&mut head[0], src[0], src_pitch[0], height, bitshift)?;
    interleave_planes(
        &mut tail[0],
        src[U_PLANE],
        src_pitch[U_PLANE],
        src[V_PLANE],
        src_pitch[V_PLANE],
        chroma_height,
        pixel_size,
        bitshift,
    )
}

/// Copies packed YUV/RGB plane data into plane 0 of `dst` (`CopyPacked`).
pub fn CopyPacked(
    dst: &mut Picture,
    src: &[u8],
    src_pitch: usize,
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    let dst_plane = dst
        .p
        .get_mut(0)
        .ok_or_else(|| VlcError::InvalidArg("CopyPacked: destination has no planes".into()))?;
    copy_plane(dst_plane, src, src_pitch, height, 0)
}

/// Copies 4:2:0 semi-planar planes from NV12/NV21 to NV12/NV21 (`Copy420_SP_to_SP`).
pub fn Copy420_SP_to_SP(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if height == 0 || src_pitch[0] == 0 || src_pitch[1] == 0 {
        return Err(VlcError::InvalidArg(
            "Copy420_SP_to_SP: height and pitches must be non-zero".into(),
        ));
    }
    if dst.p.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_SP_to_SP: destination must have at least 2 planes".into(),
        ));
    }
    let (head, tail) = dst.p.split_at_mut(1);
    copy_plane(&mut head[0], src[0], src_pitch[0], height, 0)?;
    copy_plane(&mut tail[0], src[1], src_pitch[1], height.div_ceil(2), 0)
}

/// Copies 4:2:0 planar planes from I420/YV12 to I420/YV12 (`Copy420_P_to_P`).
pub fn Copy420_P_to_P(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    if height == 0 || src_pitch[0] == 0 || src_pitch[1] == 0 || src_pitch[2] == 0 {
        return Err(VlcError::InvalidArg(
            "Copy420_P_to_P: height and pitches must be non-zero".into(),
        ));
    }
    if dst.p.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_P_to_P: destination must have at least 3 planes".into(),
        ));
    }
    let chroma_h = height.div_ceil(2);
    let (head, tail) = dst.p.split_at_mut(1);
    let (u_slice, v_slice) = tail.split_at_mut(1);
    copy_plane(&mut head[0], src[0], src_pitch[0], height, 0)?;
    copy_plane(&mut u_slice[0], src[1], src_pitch[1], chroma_h, 0)?;
    copy_plane(&mut v_slice[0], src[2], src_pitch[2], chroma_h, 0)
}

/// Copies 4:2:0 planar (I420/YV12) planes into semi-planar (NV12/NV21) (`Copy420_P_to_SP`).
pub fn Copy420_P_to_SP(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    copy_p_to_sp_impl(dst, src, src_pitch, height, height.div_ceil(2), 1, 0)
}

/// Copies 4:2:0 semi-planar (NV12/NV21) planes into planar (I420/YV12) (`Copy420_SP_to_P`).
pub fn Copy420_SP_to_P(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    copy_sp_to_p_impl(dst, src, src_pitch, height, height.div_ceil(2), 1, 0)
}

/// Copies 16-bit 4:2:0 planar (e.g. I420_10L) into semi-planar (P010) with bitshift (`Copy420_16_P_to_SP`).
pub fn Copy420_16_P_to_SP(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    copy_p_to_sp_impl(dst, src, src_pitch, height, height.div_ceil(2), 2, bitshift)
}

/// Copies 16-bit 4:2:0 semi-planar (P010) into planar (e.g. I420_10L) with bitshift (`Copy420_16_SP_to_P`).
pub fn Copy420_16_SP_to_P(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    copy_sp_to_p_impl(dst, src, src_pitch, height, height.div_ceil(2), 2, bitshift)
}

/// Copies 4:2:2 / 4:4:4 semi-planar (NV16/NV24) into planar (I422/I444) (`Copy422_444_SP_to_P`).
pub fn Copy422_444_SP_to_P(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    copy_sp_to_p_impl(dst, src, src_pitch, height, height, 1, 0)
}

/// Copies 16-bit 4:2:2 / 4:4:4 semi-planar (P210/P410) into planar (I422_10/I444_10) (`Copy422_444_16_SP_to_P`).
pub fn Copy422_444_16_SP_to_P(
    dst: &mut Picture,
    src: [&[u8]; 2],
    src_pitch: [usize; 2],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    copy_sp_to_p_impl(dst, src, src_pitch, height, height, 2, bitshift)
}

/// Copies 4:2:2 / 4:4:4 planar (I422/I444) into semi-planar (NV16/NV24) (`Copy422_444_P_to_SP`).
pub fn Copy422_444_P_to_SP(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    _cache: &CopyCache,
) -> VlcResult<()> {
    copy_p_to_sp_impl(dst, src, src_pitch, height, height, 1, 0)
}

/// Copies 16-bit 4:2:2 / 4:4:4 planar (I422_10/I444_10) into semi-planar (P210/P410) (`Copy422_444_16_P_to_SP`).
pub fn Copy422_444_16_P_to_SP(
    dst: &mut Picture,
    src: [&[u8]; 3],
    src_pitch: [usize; 3],
    height: usize,
    bitshift: i32,
    _cache: &CopyCache,
) -> VlcResult<()> {
    validate_bitshift(bitshift)?;
    copy_p_to_sp_impl(dst, src, src_pitch, height, height, 2, bitshift)
}

/// Updates internal plane offsets, pitches, and line counts for a contiguous buffer (`picture_UpdatePlanes`).
///
/// If `data` is non-empty, copies each plane's slice from `data` into `plane.p_pixels`.
/// If `data` is empty, updates plane layout metadata (`offset`, `i_pitch`, `i_lines`) only.
pub fn picture_UpdatePlanes(picture: &mut Picture, data: &[u8], pitch: usize) -> VlcResult<()> {
    if picture.i_planes == 0 || picture.p.len() < picture.i_planes {
        return Err(VlcError::InvalidArg(
            "picture_UpdatePlanes: picture has invalid plane count".into(),
        ));
    }

    let full_height = picture.format.i_height as usize;
    picture.p[0].offset = 0;
    picture.p[0].i_pitch = pitch;
    picture.p[0].i_lines = full_height;
    if picture.p[0].i_visible_pitch > picture.p[0].i_pitch
        || picture.p[0].i_visible_lines > picture.p[0].i_lines
    {
        return Err(VlcError::InvalidArg(
            "picture_UpdatePlanes: plane 0 visible dimensions exceed pitch/lines".into(),
        ));
    }

    let chroma = picture.format.i_chroma;
    if chroma == VLC_CODEC_NV12 || chroma == VLC_CODEC_NV21 || chroma == VLC_CODEC_P010 {
        for n in 1..picture.i_planes {
            let prev_end = picture.p[n - 1]
                .i_lines
                .checked_mul(picture.p[n - 1].i_pitch)
                .and_then(|sz| picture.p[n - 1].offset.checked_add(sz))
                .ok_or_else(|| VlcError::InvalidArg("picture_UpdatePlanes: offset overflow".into()))?;
            let p = &mut picture.p[n];
            p.offset = prev_end;
            p.i_pitch = pitch;
            p.i_lines = full_height / 2;
            if p.i_visible_pitch > p.i_pitch || p.i_visible_lines > p.i_lines {
                return Err(VlcError::InvalidArg(format!(
                    "picture_UpdatePlanes: plane {n} visible dimensions exceed pitch/lines"
                )));
            }
        }
    } else if chroma == VLC_CODEC_I420 || chroma == VLC_CODEC_YV12 {
        for n in 1..picture.i_planes {
            let prev_end = picture.p[n - 1]
                .i_lines
                .checked_mul(picture.p[n - 1].i_pitch)
                .and_then(|sz| picture.p[n - 1].offset.checked_add(sz))
                .ok_or_else(|| VlcError::InvalidArg("picture_UpdatePlanes: offset overflow".into()))?;
            let p = &mut picture.p[n];
            p.offset = prev_end;
            p.i_pitch = pitch / 2;
            p.i_lines = full_height / 2;
        }
    } else {
        return Err(VlcError::Unsupported(format!(
            "picture_UpdatePlanes: unsupported chroma {chroma}"
        )));
    }

    if !data.is_empty() {
        for n in 0..picture.i_planes {
            let p = &mut picture.p[n];
            let byte_len = p
                .i_lines
                .checked_mul(p.i_pitch)
                .ok_or_else(|| VlcError::InvalidArg("picture_UpdatePlanes: plane size overflow".into()))?;
            let end = p
                .offset
                .checked_add(byte_len)
                .ok_or_else(|| VlcError::InvalidArg("picture_UpdatePlanes: plane end overflow".into()))?;
            if data.len() < end {
                return Err(VlcError::InvalidArg(format!(
                    "picture_UpdatePlanes: buffer too small for plane {n} ({} < {end})",
                    data.len()
                )));
            }
            p.p_pixels = data[p.offset..end].to_vec();
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    enum ConvFn {
        Sp8(fn(&mut Picture, [&[u8]; 2], [usize; 2], usize, &CopyCache) -> VlcResult<()>),
        P8(fn(&mut Picture, [&[u8]; 3], [usize; 3], usize, &CopyCache) -> VlcResult<()>),
        Sp16(fn(&mut Picture, [&[u8]; 2], [usize; 2], usize, i32, &CopyCache) -> VlcResult<()>),
        P16(fn(&mut Picture, [&[u8]; 3], [usize; 3], usize, i32, &CopyCache) -> VlcResult<()>),
    }

    impl ConvFn {
        fn call(
            &self,
            dst: &mut Picture,
            src: &[&[u8]],
            pitch: &[usize],
            height: usize,
            bitshift: i32,
            cache: &CopyCache,
        ) -> VlcResult<()> {
            match *self {
                Self::Sp8(f) => f(dst, [src[0], src[1]], [pitch[0], pitch[1]], height, cache),
                Self::P8(f) => f(
                    dst,
                    [src[0], src[1], src[2]],
                    [pitch[0], pitch[1], pitch[2]],
                    height,
                    cache,
                ),
                Self::Sp16(f) => f(
                    dst,
                    [src[0], src[1]],
                    [pitch[0], pitch[1]],
                    height,
                    bitshift,
                    cache,
                ),
                Self::P16(f) => f(
                    dst,
                    [src[0], src[1], src[2]],
                    [pitch[0], pitch[1], pitch[2]],
                    height,
                    bitshift,
                    cache,
                ),
            }
        }
    }

    /// Port of upstream `pic_new_unaligned` from `COPY_TEST`.
    fn pic_new_unaligned(fmt: &VideoFormat) -> Picture {
        let dsc = vlc_fourcc_get_chroma_description(fmt.i_chroma).unwrap();
        let mut planes = Vec::with_capacity(dsc.plane_count);
        for i in 0..dsc.plane_count {
            let s = &dsc.p[i];
            let lines = (fmt.i_visible_height as usize)
                .div_ceil(s.h.den as usize)
                * (s.h.num as usize);
            let pitch = (fmt.i_visible_width as usize)
                .div_ceil(s.w.den as usize)
                * (s.w.num as usize)
                * dsc.pixel_size;
            let mut p = Plane::new(lines, pitch, dsc.pixel_size).unwrap();
            p.i_visible_lines = lines;
            p.i_visible_pitch = pitch;
            planes.push(p);
        }
        Picture {
            format: fmt.clone(),
            i_planes: planes.len(),
            p: planes,
        }
    }

    /// Port of upstream `piccheck` from `COPY_TEST`.
    fn piccheck(pic: &mut Picture, dsc: &ChromaDescription, init: bool) {
        assert!(pic.i_planes == 2 || pic.i_planes == 3);
        assert!(dsc.pixel_size == 1 || dsc.pixel_size == 2);

        if dsc.pixel_size == 1 {
            const COLORS_8_P: [u8; 3] = [0x42, 0xF1, 0x36];
            for i in 0..pic.i_planes {
                let plane = &mut pic.p[i];
                for y in 0..plane.i_visible_lines {
                    let row_start = y * plane.i_pitch;
                    if pic.i_planes == 2 && i == 1 {
                        let count = plane.i_visible_pitch / 2;
                        for x in 0..count {
                            let off = row_start + 2 * x;
                            if init {
                                plane.p_pixels[off] = COLORS_8_P[1];
                                plane.p_pixels[off + 1] = COLORS_8_P[2];
                            } else {
                                assert_eq!(
                                    &plane.p_pixels[off..off + 2],
                                    &[COLORS_8_P[1], COLORS_8_P[2]],
                                    "8-bit UV mismatch at plane {i} ({x}, {y})"
                                );
                            }
                        }
                    } else {
                        for x in 0..plane.i_visible_pitch {
                            let off = row_start + x;
                            if init {
                                plane.p_pixels[off] = COLORS_8_P[i];
                            } else {
                                assert_eq!(
                                    plane.p_pixels[off], COLORS_8_P[i],
                                    "8-bit P mismatch at plane {i} ({x}, {y})"
                                );
                            }
                        }
                    }
                }
            }
        } else {
            let mask = (1u16 << dsc.pixel_bits) - 1;
            let mut colors_16_p = [0x1042u16 & mask, 0xF114u16 & mask, 0x3645u16 & mask];
            match pic.format.i_chroma {
                c if c == VLC_CODEC_P010 || c == VLC_CODEC_P210 || c == VLC_CODEC_P410 => {
                    for c_val in &mut colors_16_p {
                        *c_val <<= 6;
                    }
                }
                c if c == VLC_CODEC_I420_10L
                    || c == VLC_CODEC_I422_10L
                    || c == VLC_CODEC_I444_10L => {}
                other => panic!("unexpected 16-bit chroma {other}"),
            }

            for i in 0..pic.i_planes {
                let plane = &mut pic.p[i];
                for y in 0..plane.i_visible_lines {
                    let row_start = y * plane.i_pitch;
                    if pic.i_planes == 2 && i == 1 {
                        let count = plane.i_visible_pitch / 4;
                        let u_bytes = colors_16_p[1].to_le_bytes();
                        let v_bytes = colors_16_p[2].to_le_bytes();
                        for x in 0..count {
                            let off = row_start + 4 * x;
                            if init {
                                plane.p_pixels[off..off + 2].copy_from_slice(&u_bytes);
                                plane.p_pixels[off + 2..off + 4].copy_from_slice(&v_bytes);
                            } else {
                                assert_eq!(
                                    &plane.p_pixels[off..off + 2],
                                    &u_bytes,
                                    "16-bit U mismatch at plane {i} ({x}, {y})"
                                );
                                assert_eq!(
                                    &plane.p_pixels[off + 2..off + 4],
                                    &v_bytes,
                                    "16-bit V mismatch at plane {i} ({x}, {y})"
                                );
                            }
                        }
                    } else {
                        let count = plane.i_visible_pitch / 2;
                        let p_bytes = colors_16_p[i].to_le_bytes();
                        for x in 0..count {
                            let off = row_start + 2 * x;
                            if init {
                                plane.p_pixels[off..off + 2].copy_from_slice(&p_bytes);
                            } else {
                                assert_eq!(
                                    &plane.p_pixels[off..off + 2],
                                    &p_bytes,
                                    "16-bit P mismatch at plane {i} ({x}, {y})"
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn cache_init_alignment_and_clean() {
        let mut cache = CopyCache::default();
        CopyInitCache(&mut cache, 100).unwrap();
        assert_eq!(cache.size, COPY_CACHE_MIN_SIZE);
        assert_eq!(cache.buffer.len(), COPY_CACHE_MIN_SIZE);

        CopyInitCache(&mut cache, 20_000).unwrap();
        assert_eq!(cache.size, (20_000 + 63) & !63);
        assert_eq!(cache.size, 20_032);
        assert_eq!(cache.buffer.len(), 20_032);

        CopyCleanCache(&mut cache);
        assert_eq!(cache.size, 0);
        assert!(cache.buffer.is_empty());
    }

    #[test]
    fn copy_packed_with_differing_pitches() {
        let cache = CopyCache::new(64).unwrap();
        let src_pitch = 6usize;
        let height = 3usize;
        let src = vec![
            1, 2, 3, 4, 99, 99,
            5, 6, 7, 8, 99, 99,
            9, 10, 11, 12, 99, 99,
        ];
        let mut dst = Picture {
            format: VideoFormat::default(),
            i_planes: 1,
            p: vec![Plane::new(3, 4, 1).unwrap()],
        };
        CopyPacked(&mut dst, &src, src_pitch, height, &cache).unwrap();
        assert_eq!(dst.p[0].p_pixels, vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
    }

    #[test]
    fn copy_upstream_chroma_conversion_matrix() {
        struct DstCase {
            chroma: VlcFourcc,
            bitshift: i32,
            run: ConvFn,
        }
        struct ConvCase {
            src_chroma: VlcFourcc,
            dsts: &'static [DstCase],
        }

        let convs: &[ConvCase] = &[
            ConvCase {
                src_chroma: VLC_CODEC_NV12,
                dsts: &[
                    DstCase {
                        chroma: VLC_CODEC_I420,
                        bitshift: 0,
                        run: ConvFn::Sp8(Copy420_SP_to_P),
                    },
                    DstCase {
                        chroma: VLC_CODEC_NV12,
                        bitshift: 0,
                        run: ConvFn::Sp8(Copy420_SP_to_SP),
                    },
                ],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I420,
                dsts: &[
                    DstCase {
                        chroma: VLC_CODEC_I420,
                        bitshift: 0,
                        run: ConvFn::P8(Copy420_P_to_P),
                    },
                    DstCase {
                        chroma: VLC_CODEC_NV12,
                        bitshift: 0,
                        run: ConvFn::P8(Copy420_P_to_SP),
                    },
                ],
            },
            ConvCase {
                src_chroma: VLC_CODEC_P010,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_I420_10L,
                    bitshift: 6,
                    run: ConvFn::Sp16(Copy420_16_SP_to_P),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I420_10L,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_P010,
                    bitshift: -6,
                    run: ConvFn::P16(Copy420_16_P_to_SP),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_NV16,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_I422,
                    bitshift: 0,
                    run: ConvFn::Sp8(Copy422_444_SP_to_P),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_NV24,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_I444,
                    bitshift: 0,
                    run: ConvFn::Sp8(Copy422_444_SP_to_P),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I422,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_NV16,
                    bitshift: 0,
                    run: ConvFn::P8(Copy422_444_P_to_SP),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I444,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_NV24,
                    bitshift: 0,
                    run: ConvFn::P8(Copy422_444_P_to_SP),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_P210,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_I422_10L,
                    bitshift: 6,
                    run: ConvFn::Sp16(Copy422_444_16_SP_to_P),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_P410,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_I444_10L,
                    bitshift: 6,
                    run: ConvFn::Sp16(Copy422_444_16_SP_to_P),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I422_10L,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_P210,
                    bitshift: -6,
                    run: ConvFn::P16(Copy422_444_16_P_to_SP),
                }],
            },
            ConvCase {
                src_chroma: VLC_CODEC_I444_10L,
                dsts: &[DstCase {
                    chroma: VLC_CODEC_P410,
                    bitshift: -6,
                    run: ConvFn::P16(Copy422_444_16_P_to_SP),
                }],
            },
        ];

        let sizes: &[(u32, u32, u32, u32)] = &[
            (1, 1, 1, 1),
            (3, 3, 3, 3),
            (65, 39, 65, 39),
            (128, 73, 120, 70),
        ];

        for conv in convs {
            let src_dsc = vlc_fourcc_get_chroma_description(conv.src_chroma).unwrap();
            for &(w, h, vw, vh) in sizes {
                let mut fmt = VideoFormat::setup(conv.src_chroma, w, h, vw, vh, 1, 1);
                let mut src = pic_new_unaligned(&fmt);
                piccheck(&mut src, &src_dsc, true);

                let cache = CopyCache::new((fmt.i_width as usize) * src_dsc.pixel_size).unwrap();

                for dst_case in conv.dsts {
                    let dst_dsc = vlc_fourcc_get_chroma_description(dst_case.chroma).unwrap();
                    fmt.i_chroma = dst_case.chroma;
                    let mut dst = Picture::new_from_format(&fmt).unwrap();

                    let mut src_planes = Vec::with_capacity(src.i_planes);
                    let mut src_pitches = Vec::with_capacity(src.i_planes);
                    for p in &src.p {
                        src_planes.push(p.p_pixels.as_slice());
                        src_pitches.push(p.i_pitch);
                    }

                    dst_case
                        .run
                        .call(
                            &mut dst,
                            &src_planes,
                            &src_pitches,
                            fmt.i_visible_height as usize,
                            dst_case.bitshift,
                            &cache,
                        )
                        .unwrap();
                    piccheck(&mut dst, &dst_dsc, false);
                }
            }
        }
    }

    #[test]
    fn picture_update_planes_and_error_cases() {
        let fmt_nv12 = VideoFormat::setup(VLC_CODEC_NV12, 16, 8, 16, 8, 1, 1);
        let mut pic_nv12 = Picture::new_from_format(&fmt_nv12).unwrap();
        let buf: Vec<u8> = (0..192u8).collect();
        picture_UpdatePlanes(&mut pic_nv12, &buf, 16).unwrap();
        assert_eq!(pic_nv12.p[0].offset, 0);
        assert_eq!(pic_nv12.p[0].i_pitch, 16);
        assert_eq!(pic_nv12.p[0].i_lines, 8);
        assert_eq!(pic_nv12.p[1].offset, 128);
        assert_eq!(pic_nv12.p[1].i_pitch, 16);
        assert_eq!(pic_nv12.p[1].i_lines, 4);
        assert_eq!(pic_nv12.p[1].p_pixels[0], 128);

        let fmt_i420 = VideoFormat::setup(VLC_CODEC_I420, 16, 8, 16, 8, 1, 1);
        let mut pic_i420 = Picture::new_from_format(&fmt_i420).unwrap();
        picture_UpdatePlanes(&mut pic_i420, &[], 16).unwrap();
        assert_eq!(pic_i420.p[1].offset, 128);
        assert_eq!(pic_i420.p[1].i_pitch, 8);
        assert_eq!(pic_i420.p[2].offset, 160);
        assert_eq!(pic_i420.p[2].i_pitch, 8);

        let mut pic_bad = pic_nv12.clone();
        pic_bad.format.i_chroma = VLC_CODEC_NV16;
        assert!(matches!(
            picture_UpdatePlanes(&mut pic_bad, &[], 16),
            Err(VlcError::Unsupported(_))
        ));

        let cache = CopyCache::default();
        let dummy = [0u8; 64];
        assert!(matches!(
            Copy420_16_P_to_SP(
                &mut pic_nv12,
                [&dummy, &dummy, &dummy],
                [16, 8, 8],
                4,
                3,
                &cache,
            ),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
