//! Pure-Rust port of `videolan/vlc` `modules/video_chroma/i420_nv12.c`.
//!
//! Planar YUV 4:2:0 (`I420`, `YV12`, `I420_10L`) <-> Semi-Planar 4:2:0 (`NV12`, `P010`)
//! chroma converter and chroma probe registration.
//!
//! Upstream provenance:
//! - File: `modules/video_chroma/i420_nv12.c` (with helper semantics from `copy.h`/`copy.c`)
//! - Copyright (C) 2016 VLC authors and VideoLAN
//! - Authors: Steve Lhomme <robux4@videolabs.io>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#![allow(dead_code)]

use crate::prelude::*;

/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "YUV planar to semiplanar conversions";

/// Video converter capability priority from `set_callback_video_converter(Create, 160)`.
pub const VIDEO_CONVERTER_PRIORITY: i32 = 160;

/// Chroma probe capability priority from `set_callback_chroma_conv_probe(ProbeChroma)`.
pub const CHROMA_PROBE_PRIORITY: i32 = 100;

/// Conversion cost factor (`COPY_COST` in `copy.h`: `1.0` for scalar CPU path, `0.75` for SSE2).
pub const COPY_COST: f32 = 1.0;

/// Y plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// U plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// V plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Planar YUV 4:2:0 (`VLC_CODEC_I420`, `'I','4','2','0'`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YVU 4:2:0 (`VLC_CODEC_YV12`, `'Y','V','1','2'`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Semi-planar Y/UV 4:2:0 (`VLC_CODEC_NV12`, `'N','V','1','2'`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// 10-bit little-endian planar YUV 4:2:0 (`VLC_CODEC_I420_10L`, `'I','0','A','L'`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
/// 10-bit little-endian semi-planar Y/UV 4:2:0 in upper 10 bits (`VLC_CODEC_P010`, `'P','0','1','0'`).
pub const VLC_CODEC_P010: VlcFourcc = VlcFourcc::from_bytes(*b"P010");

/// Video picture orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight = 1,
    BottomLeft = 2,
    BottomRight = 3,
    LeftTop = 4,
    LeftBottom = 5,
    RightTop = 6,
    RightBottom = 7,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Creates a `VideoFormat` with visible dimensions equal to full dimensions and zero offsets.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            i_chroma: chroma,
            i_width: width,
            i_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            i_visible_width: width,
            i_visible_height: height,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub i_pitch: usize,
    pub i_lines: usize,
    pub i_visible_pitch: usize,
    pub i_visible_lines: usize,
}

impl Plane {
    /// Allocates a zero-initialized plane buffer with `lines * pitch` bytes.
    pub fn new(pitch: usize, lines: usize) -> Self {
        Self {
            pixels: vec![0u8; pitch.saturating_mul(lines)],
            i_pitch: pitch,
            i_lines: lines,
            i_visible_pitch: pitch,
            i_visible_lines: lines,
        }
    }
}

/// Video frame container (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a picture with standard packed plane pitches for supported 4:2:0 chromas.
    pub fn allocate(format: VideoFormat) -> VlcResult<Self> {
        let w = format.i_width as usize;
        let h = format.i_height as usize;
        let cw = w.div_ceil(2);
        let ch = h.div_ceil(2);

        let planes = if format.i_chroma == VLC_CODEC_I420 || format.i_chroma == VLC_CODEC_YV12 {
            vec![Plane::new(w, h), Plane::new(cw, ch), Plane::new(cw, ch)]
        } else if format.i_chroma == VLC_CODEC_NV12 {
            vec![Plane::new(w, h), Plane::new(cw * 2, ch)]
        } else if format.i_chroma == VLC_CODEC_I420_10L {
            vec![
                Plane::new(w * 2, h),
                Plane::new(cw * 2, ch),
                Plane::new(cw * 2, ch),
            ]
        } else if format.i_chroma == VLC_CODEC_P010 {
            vec![Plane::new(w * 2, h), Plane::new(cw * 4, ch)]
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported 4:2:0 chroma {}",
                format.i_chroma
            )));
        };

        Ok(Self { format, planes })
    }

    /// Mirrors `picture_SwapUV`: swaps `U_PLANE` and `V_PLANE` descriptors.
    pub fn swap_uv(&mut self) {
        if self.planes.len() > V_PLANE {
            self.planes.swap(U_PLANE, V_PLANE);
        }
    }
}

/// Mirrors `picture_SwapUV(picture_t *)`.
pub fn picture_swap_uv(picture: &mut Picture) {
    picture.swap_uv();
}

/// Line-copy staging cache (`copy_cache_t` in `copy.h`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct CopyCache {
    pub buffer: Vec<u8>,
    pub size: usize,
}

/// Initializes a `CopyCache` for `width` bytes (`CopyInitCache` in `copy.c`).
pub fn copy_init_cache(cache: &mut CopyCache, width: u32) -> VlcResult<()> {
    let aligned = (width as usize).saturating_add(0x3f) & !0x3f;
    let size = aligned.max(16_384);
    let mut buf = Vec::new();
    buf.try_reserve_exact(size).map_err(|_| VlcError::NoMem)?;
    buf.resize(size, 0);
    cache.buffer = buf;
    cache.size = size;
    Ok(())
}

/// Releases `CopyCache` storage (`CopyCleanCache` in `copy.c`).
pub fn copy_clean_cache(cache: &mut CopyCache) {
    cache.buffer.clear();
    cache.buffer.shrink_to_fit();
    cache.size = 0;
}

/// Filter private state (`filter_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct FilterSys {
    pub cache: CopyCache,
}

/// Selected chroma conversion kernel (`filter_t::ops` in `i420_nv12.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromaConversionOp {
    /// Planar I420 -> Semi-planar NV12 (`I420_NV12_ops`).
    I420ToNv12,
    /// Planar YV12 -> Semi-planar NV12 (`YV12_NV12_ops`).
    Yv12ToNv12,
    /// Semi-planar NV12 -> Planar I420 (`NV12_I420_ops`).
    Nv12ToI420,
    /// Semi-planar NV12 -> Planar YV12 (`NV12_YV12_ops`).
    Nv12ToYv12,
    /// 10-bit planar I420_10L -> 10-bit semi-planar P010 (`I42010B_P010_ops`).
    I42010bToP010,
    /// 10-bit semi-planar P010 -> 10-bit planar I420_10L (`P010_I42010B_ops`).
    P010ToI42010b,
}

/// Chroma conversion filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug, Clone)]
pub struct I420Nv12Filter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub op: ChromaConversionOp,
    pub sys: FilterSys,
}

impl I420Nv12Filter {
    /// Ports `Create(filter_t *p_filter)`: validates formats, picks conversion op, and initializes cache.
    pub fn create(fmt_in: VideoFormat, fmt_out: VideoFormat) -> VlcResult<Self> {
        // Video must be even, because 4:2:0 is subsampled by 2 in both directions.
        if (fmt_in.i_width & 1) != 0 || (fmt_in.i_height & 1) != 0 {
            return Err(VlcError::InvalidArg(
                "4:2:0 video width and height must be even".to_string(),
            ));
        }

        // Resizing and orientation changes are not supported.
        let in_end_x = u64::from(fmt_in.i_x_offset) + u64::from(fmt_in.i_visible_width);
        let out_end_x = u64::from(fmt_out.i_x_offset) + u64::from(fmt_out.i_visible_width);
        let in_end_y = u64::from(fmt_in.i_y_offset) + u64::from(fmt_in.i_visible_height);
        let out_end_y = u64::from(fmt_out.i_y_offset) + u64::from(fmt_out.i_visible_height);

        if in_end_x != out_end_x || in_end_y != out_end_y || fmt_in.orientation != fmt_out.orientation
        {
            return Err(VlcError::Unsupported(
                "resizing and orientation conversion are not supported".to_string(),
            ));
        }

        let infcc = fmt_in.i_chroma;
        let outfcc = fmt_out.i_chroma;
        let (op, pixel_bytes): (ChromaConversionOp, u32) = if infcc == VLC_CODEC_I420 {
            if outfcc != VLC_CODEC_NV12 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported conversion {infcc} -> {outfcc}"
                )));
            }
            (ChromaConversionOp::I420ToNv12, 1)
        } else if infcc == VLC_CODEC_YV12 {
            if outfcc != VLC_CODEC_NV12 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported conversion {infcc} -> {outfcc}"
                )));
            }
            (ChromaConversionOp::Yv12ToNv12, 1)
        } else if infcc == VLC_CODEC_NV12 {
            if outfcc == VLC_CODEC_I420 {
                (ChromaConversionOp::Nv12ToI420, 1)
            } else if outfcc == VLC_CODEC_YV12 {
                (ChromaConversionOp::Nv12ToYv12, 1)
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported conversion {infcc} -> {outfcc}"
                )));
            }
        } else if infcc == VLC_CODEC_I420_10L {
            if outfcc != VLC_CODEC_P010 {
                return Err(VlcError::Unsupported(format!(
                    "unsupported conversion {infcc} -> {outfcc}"
                )));
            }
            (ChromaConversionOp::I42010bToP010, 2)
        } else if infcc == VLC_CODEC_P010 {
            if outfcc != VLC_CODEC_I420_10L {
                return Err(VlcError::Unsupported(format!(
                    "unsupported conversion {infcc} -> {outfcc}"
                )));
            }
            (ChromaConversionOp::P010ToI42010b, 2)
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported input chroma {infcc}"
            )));
        };

        let cache_width = fmt_in
            .i_x_offset
            .checked_add(fmt_in.i_visible_width)
            .and_then(|w| w.checked_mul(pixel_bytes))
            .ok_or_else(|| VlcError::InvalidArg("cache width overflow".to_string()))?;

        let mut sys = FilterSys::default();
        copy_init_cache(&mut sys.cache, cache_width)?;

        Ok(Self {
            fmt_in,
            fmt_out,
            op,
            sys,
        })
    }

    /// Ports `Delete(filter_t *p_filter)`: cleans the internal copy cache.
    pub fn delete(&mut self) {
        copy_clean_cache(&mut self.sys.cache);
    }

    /// Executes the configured chroma conversion from `src` into `dst`.
    pub fn filter(&mut self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        match self.op {
            ChromaConversionOp::I420ToNv12 => self.i420_nv12(src, dst),
            ChromaConversionOp::Yv12ToNv12 => self.yv12_nv12(src, dst),
            ChromaConversionOp::Nv12ToI420 => self.nv12_i420(src, dst),
            ChromaConversionOp::Nv12ToYv12 => self.nv12_yv12(src, dst),
            ChromaConversionOp::I42010bToP010 => self.i42010b_p010(src, dst),
            ChromaConversionOp::P010ToI42010b => self.p010_i42010b(src, dst),
        }
    }

    /// Ports `I420_NV12`: planar I420 (Y:U:V) -> semi-planar NV12 (Y:UV).
    pub fn i420_nv12(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_p_to_sp_planes(src, dst, Y_PLANE, U_PLANE, V_PLANE)
    }

    /// Ports `YV12_NV12`: planar YV12 (Y:V:U) -> semi-planar NV12 (Y:UV).
    ///
    /// Upstream calls `picture_SwapUV(p_src)` before `I420_NV12`; here we read `V_PLANE` as U
    /// and `U_PLANE` as V so `src` does not have to be mutated.
    pub fn yv12_nv12(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_p_to_sp_planes(src, dst, Y_PLANE, V_PLANE, U_PLANE)
    }

    /// Ports `NV12_I420`: semi-planar NV12 (Y:UV) -> planar I420 (Y:U:V).
    pub fn nv12_i420(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_sp_to_p_planes(src, dst, U_PLANE, V_PLANE)
    }

    /// Ports `NV12_YV12`: semi-planar NV12 (Y:UV) -> planar YV12 (Y:V:U).
    pub fn nv12_yv12(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_sp_to_p_planes(src, dst, V_PLANE, U_PLANE)
    }

    /// Ports `I42010B_P010`: 10-bit planar I420_10L -> 10-bit semi-planar P010 (`bitshift = -6`).
    pub fn i42010b_p010(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_16_p_to_sp(src, dst, -6)
    }

    /// Ports `P010_I42010B`: 10-bit semi-planar P010 -> 10-bit planar I420_10L (`bitshift = 6`).
    pub fn p010_i42010b(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        copy_420_16_sp_to_p(src, dst, 6)
    }
}

/// Entry registered by chroma probe callbacks (`struct vlc_chroma_conv_entry`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost_factor: f32,
    pub in_chroma: VlcFourcc,
    pub out_chroma: VlcFourcc,
}

/// Helper mirroring `vlc_chroma_conv_add`.
pub fn vlc_chroma_conv_add(
    vec: &mut Vec<ChromaConvEntry>,
    cost_factor: f32,
    in_chroma: VlcFourcc,
    out_chroma: VlcFourcc,
    twoway: bool,
) {
    vec.push(ChromaConvEntry {
        cost_factor,
        in_chroma,
        out_chroma,
    });
    if twoway {
        vec.push(ChromaConvEntry {
            cost_factor,
            in_chroma: out_chroma,
            out_chroma: in_chroma,
        });
    }
}

/// Ports `ProbeChroma(vlc_chroma_conv_vec *vec)`.
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    vlc_chroma_conv_add(vec, COPY_COST, VLC_CODEC_I420, VLC_CODEC_NV12, true);
    vlc_chroma_conv_add(vec, COPY_COST, VLC_CODEC_YV12, VLC_CODEC_NV12, true);
    vlc_chroma_conv_add(vec, COPY_COST, VLC_CODEC_I420_10L, VLC_CODEC_P010, true);
}

fn validate_plane_bounds(plane: &Plane, lines: usize, row_bytes: usize, label: &str) -> VlcResult<()> {
    if lines == 0 || row_bytes == 0 {
        return Ok(());
    }
    if row_bytes > plane.i_pitch {
        return Err(VlcError::InvalidArg(format!(
            "{label}: row_bytes ({row_bytes}) exceeds pitch ({})",
            plane.i_pitch
        )));
    }
    let required = (lines - 1)
        .checked_mul(plane.i_pitch)
        .and_then(|off| off.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label}: buffer offset overflow")))?;
    if plane.pixels.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "{label}: plane buffer too small ({} < {required})",
            plane.pixels.len()
        )));
    }
    Ok(())
}

fn copy_plane_bytes(
    dst: &mut Plane,
    src: &Plane,
    height: usize,
    bitshift: i32,
) -> VlcResult<()> {
    let copy_pitch = src.i_pitch.min(dst.i_pitch);
    validate_plane_bounds(src, height, copy_pitch, "src plane")?;
    validate_plane_bounds(dst, height, copy_pitch, "dst plane")?;

    if height == 0 || copy_pitch == 0 {
        return Ok(());
    }

    if bitshift != 0 {
        let sample_count = copy_pitch / 2;
        let shift = bitshift.unsigned_abs() & 0xf;
        for y in 0..height {
            let s_off = y * src.i_pitch;
            let d_off = y * dst.i_pitch;
            for x in 0..sample_count {
                let s_idx = s_off + x * 2;
                let d_idx = d_off + x * 2;
                let val = u16::from_le_bytes([src.pixels[s_idx], src.pixels[s_idx + 1]]);
                let shifted = if bitshift > 0 {
                    val >> shift
                } else {
                    val << shift
                };
                let bytes = shifted.to_le_bytes();
                dst.pixels[d_idx] = bytes[0];
                dst.pixels[d_idx + 1] = bytes[1];
            }
        }
    } else if src.i_pitch == dst.i_pitch {
        let total = copy_pitch * height;
        dst.pixels[..total].copy_from_slice(&src.pixels[..total]);
    } else {
        for y in 0..height {
            let s_off = y * src.i_pitch;
            let d_off = y * dst.i_pitch;
            dst.pixels[d_off..d_off + copy_pitch]
                .copy_from_slice(&src.pixels[s_off..s_off + copy_pitch]);
        }
    }
    Ok(())
}

fn copy_420_p_to_sp_planes(
    src: &Picture,
    dst: &mut Picture,
    y_idx: usize,
    u_idx: usize,
    v_idx: usize,
) -> VlcResult<()> {
    if src.planes.len() < 3 || dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_P_to_SP requires 3 source planes and 2 destination planes".to_string(),
        ));
    }

    dst.format.i_x_offset = src.format.i_x_offset;
    dst.format.i_y_offset = src.format.i_y_offset;

    let height = (src.format.i_y_offset as usize).saturating_add(src.format.i_visible_height as usize);
    copy_plane_bytes(&mut dst.planes[0], &src.planes[y_idx], height, 0)?;

    let copy_lines = height.div_ceil(2);
    let copy_pitch = src.planes[u_idx]
        .i_pitch
        .min(src.planes[v_idx].i_pitch)
        .min(dst.planes[1].i_pitch / 2);

    validate_plane_bounds(&src.planes[u_idx], copy_lines, copy_pitch, "src U plane")?;
    validate_plane_bounds(&src.planes[v_idx], copy_lines, copy_pitch, "src V plane")?;
    validate_plane_bounds(&dst.planes[1], copy_lines, copy_pitch * 2, "dst UV plane")?;

    let src_u = &src.planes[u_idx];
    let src_v = &src.planes[v_idx];
    let dst_uv = &mut dst.planes[1];

    for line in 0..copy_lines {
        let u_off = line * src_u.i_pitch;
        let v_off = line * src_v.i_pitch;
        let uv_off = line * dst_uv.i_pitch;
        for col in 0..copy_pitch {
            dst_uv.pixels[uv_off + 2 * col] = src_u.pixels[u_off + col];
            dst_uv.pixels[uv_off + 2 * col + 1] = src_v.pixels[v_off + col];
        }
    }

    Ok(())
}

fn copy_420_sp_to_p_planes(
    src: &Picture,
    dst: &mut Picture,
    dst_u_idx: usize,
    dst_v_idx: usize,
) -> VlcResult<()> {
    if src.planes.len() < 2 || dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_SP_to_P requires 2 source planes and 3 destination planes".to_string(),
        ));
    }

    dst.format.i_x_offset = src.format.i_x_offset;
    dst.format.i_y_offset = src.format.i_y_offset;

    let height = (src.format.i_y_offset as usize).saturating_add(src.format.i_visible_height as usize);
    copy_plane_bytes(&mut dst.planes[0], &src.planes[0], height, 0)?;

    let copy_lines = height.div_ceil(2);
    let copy_pitch = (src.planes[1].i_pitch / 2)
        .min(dst.planes[dst_u_idx].i_pitch)
        .min(dst.planes[dst_v_idx].i_pitch);

    validate_plane_bounds(&src.planes[1], copy_lines, copy_pitch * 2, "src UV plane")?;
    validate_plane_bounds(&dst.planes[dst_u_idx], copy_lines, copy_pitch, "dst U plane")?;
    validate_plane_bounds(&dst.planes[dst_v_idx], copy_lines, copy_pitch, "dst V plane")?;

    let src_uv = &src.planes[1];
    let (dst_u_slice, dst_v_slice) = {
        let (first, second) = dst.planes.split_at_mut(dst_u_idx.max(dst_v_idx));
        if dst_u_idx < dst_v_idx {
            (&mut first[dst_u_idx], &mut second[0])
        } else {
            (&mut second[0], &mut first[dst_v_idx])
        }
    };

    for line in 0..copy_lines {
        let uv_off = line * src_uv.i_pitch;
        let u_off = line * dst_u_slice.i_pitch;
        let v_off = line * dst_v_slice.i_pitch;
        for col in 0..copy_pitch {
            dst_u_slice.pixels[u_off + col] = src_uv.pixels[uv_off + 2 * col];
            dst_v_slice.pixels[v_off + col] = src_uv.pixels[uv_off + 2 * col + 1];
        }
    }

    Ok(())
}

fn copy_420_16_p_to_sp(src: &Picture, dst: &mut Picture, bitshift: i32) -> VlcResult<()> {
    if !(-6..=6).contains(&bitshift) || (bitshift % 2) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid 16-bit bitshift {bitshift}"
        )));
    }
    if src.planes.len() < 3 || dst.planes.len() < 2 {
        return Err(VlcError::InvalidArg(
            "Copy420_16_P_to_SP requires 3 source planes and 2 destination planes".to_string(),
        ));
    }

    dst.format.i_x_offset = src.format.i_x_offset;
    dst.format.i_y_offset = src.format.i_y_offset;

    let height = (src.format.i_y_offset as usize).saturating_add(src.format.i_visible_height as usize);
    copy_plane_bytes(&mut dst.planes[0], &src.planes[0], height, bitshift)?;

    let copy_lines = height.div_ceil(2);
    let copy_samples = (src.planes[U_PLANE].i_pitch / 2)
        .min(src.planes[V_PLANE].i_pitch / 2)
        .min(dst.planes[1].i_pitch / 4);

    validate_plane_bounds(&src.planes[U_PLANE], copy_lines, copy_samples * 2, "src U16 plane")?;
    validate_plane_bounds(&src.planes[V_PLANE], copy_lines, copy_samples * 2, "src V16 plane")?;
    validate_plane_bounds(&dst.planes[1], copy_lines, copy_samples * 4, "dst UV16 plane")?;

    let shift = bitshift.unsigned_abs() & 0xf;
    let src_u = &src.planes[U_PLANE];
    let src_v = &src.planes[V_PLANE];
    let dst_uv = &mut dst.planes[1];

    for line in 0..copy_lines {
        let u_off = line * src_u.i_pitch;
        let v_off = line * src_v.i_pitch;
        let uv_off = line * dst_uv.i_pitch;
        for col in 0..copy_samples {
            let u_idx = u_off + col * 2;
            let v_idx = v_off + col * 2;
            let uv_idx = uv_off + col * 4;

            let u_val = u16::from_le_bytes([src_u.pixels[u_idx], src_u.pixels[u_idx + 1]]);
            let v_val = u16::from_le_bytes([src_v.pixels[v_idx], src_v.pixels[v_idx + 1]]);
            let (u_out, v_out) = if bitshift == 0 {
                (u_val, v_val)
            } else if bitshift > 0 {
                (u_val >> shift, v_val >> shift)
            } else {
                (u_val << shift, v_val << shift)
            };
            let ub = u_out.to_le_bytes();
            let vb = v_out.to_le_bytes();
            dst_uv.pixels[uv_idx] = ub[0];
            dst_uv.pixels[uv_idx + 1] = ub[1];
            dst_uv.pixels[uv_idx + 2] = vb[0];
            dst_uv.pixels[uv_idx + 3] = vb[1];
        }
    }

    Ok(())
}

fn copy_420_16_sp_to_p(src: &Picture, dst: &mut Picture, bitshift: i32) -> VlcResult<()> {
    if !(-6..=6).contains(&bitshift) || (bitshift % 2) != 0 {
        return Err(VlcError::InvalidArg(format!(
            "invalid 16-bit bitshift {bitshift}"
        )));
    }
    if src.planes.len() < 2 || dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Copy420_16_SP_to_P requires 2 source planes and 3 destination planes".to_string(),
        ));
    }

    dst.format.i_x_offset = src.format.i_x_offset;
    dst.format.i_y_offset = src.format.i_y_offset;

    let height = (src.format.i_y_offset as usize).saturating_add(src.format.i_visible_height as usize);
    copy_plane_bytes(&mut dst.planes[0], &src.planes[0], height, bitshift)?;

    let copy_lines = height.div_ceil(2);
    let copy_samples = (src.planes[1].i_pitch / 4)
        .min(dst.planes[U_PLANE].i_pitch / 2)
        .min(dst.planes[V_PLANE].i_pitch / 2);

    validate_plane_bounds(&src.planes[1], copy_lines, copy_samples * 4, "src UV16 plane")?;
    validate_plane_bounds(&dst.planes[U_PLANE], copy_lines, copy_samples * 2, "dst U16 plane")?;
    validate_plane_bounds(&dst.planes[V_PLANE], copy_lines, copy_samples * 2, "dst V16 plane")?;

    let shift = bitshift.unsigned_abs() & 0xf;
    let src_uv = &src.planes[1];
    let (head, tail) = dst.planes.split_at_mut(V_PLANE);
    let dst_u = &mut head[U_PLANE];
    let dst_v = &mut tail[0];

    for line in 0..copy_lines {
        let uv_off = line * src_uv.i_pitch;
        let u_off = line * dst_u.i_pitch;
        let v_off = line * dst_v.i_pitch;
        for col in 0..copy_samples {
            let uv_idx = uv_off + col * 4;
            let u_idx = u_off + col * 2;
            let v_idx = v_off + col * 2;

            let u_val = u16::from_le_bytes([src_uv.pixels[uv_idx], src_uv.pixels[uv_idx + 1]]);
            let v_val = u16::from_le_bytes([src_uv.pixels[uv_idx + 2], src_uv.pixels[uv_idx + 3]]);
            let (u_out, v_out) = if bitshift == 0 {
                (u_val, v_val)
            } else if bitshift > 0 {
                (u_val >> shift, v_val >> shift)
            } else {
                (u_val << shift, v_val << shift)
            };
            let ub = u_out.to_le_bytes();
            let vb = v_out.to_le_bytes();
            dst_u.pixels[u_idx] = ub[0];
            dst_u.pixels[u_idx + 1] = ub[1];
            dst_v.pixels[v_idx] = vb[0];
            dst_v.pixels[v_idx + 1] = vb[1];
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_validation_and_dispatch() {
        // Odd dimensions must be rejected.
        let odd_in = VideoFormat::new(VLC_CODEC_I420, 5, 4);
        let odd_out = VideoFormat::new(VLC_CODEC_NV12, 5, 4);
        assert!(I420Nv12Filter::create(odd_in, odd_out).is_err());

        // Resizing or orientation mismatch must be rejected.
        let in_fmt = VideoFormat::new(VLC_CODEC_I420, 4, 4);
        let mut out_resized = VideoFormat::new(VLC_CODEC_NV12, 8, 4);
        out_resized.i_visible_width = 8;
        assert!(I420Nv12Filter::create(in_fmt, out_resized).is_err());

        let mut out_rot = VideoFormat::new(VLC_CODEC_NV12, 4, 4);
        out_rot.orientation = VideoOrientation::RightTop;
        assert!(I420Nv12Filter::create(in_fmt, out_rot).is_err());

        // Valid dispatch pairs.
        let f1 = I420Nv12Filter::create(in_fmt, VideoFormat::new(VLC_CODEC_NV12, 4, 4)).unwrap();
        assert_eq!(f1.op, ChromaConversionOp::I420ToNv12);
        assert!(f1.sys.cache.size >= 16_384);

        let f2 = I420Nv12Filter::create(
            VideoFormat::new(VLC_CODEC_I420_10L, 4, 4),
            VideoFormat::new(VLC_CODEC_P010, 4, 4),
        )
        .unwrap();
        assert_eq!(f2.op, ChromaConversionOp::I42010bToP010);
    }

    #[test]
    fn i420_nv12_and_yv12_nv12_roundtrip() {
        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 4, 2);
        let fmt_nv12 = VideoFormat::new(VLC_CODEC_NV12, 4, 2);
        let fmt_yv12 = VideoFormat::new(VLC_CODEC_YV12, 4, 2);

        let mut src = Picture::allocate(fmt_i420).unwrap();
        src.planes[Y_PLANE].pixels = vec![10, 20, 30, 40, 50, 60, 70, 80];
        src.planes[U_PLANE].pixels = vec![101, 102];
        src.planes[V_PLANE].pixels = vec![201, 202];

        let mut nv12 = Picture::allocate(fmt_nv12).unwrap();
        let mut to_nv12 = I420Nv12Filter::create(fmt_i420, fmt_nv12).unwrap();
        to_nv12.filter(&src, &mut nv12).unwrap();
        assert_eq!(nv12.planes[0].pixels, vec![10, 20, 30, 40, 50, 60, 70, 80]);
        assert_eq!(nv12.planes[1].pixels, vec![101, 201, 102, 202]);

        let mut back_yv12 = Picture::allocate(fmt_yv12).unwrap();
        let mut to_yv12 = I420Nv12Filter::create(fmt_nv12, fmt_yv12).unwrap();
        to_yv12.filter(&nv12, &mut back_yv12).unwrap();
        // YV12 has V in plane 1 and U in plane 2.
        assert_eq!(back_yv12.planes[0].pixels, src.planes[Y_PLANE].pixels);
        assert_eq!(back_yv12.planes[1].pixels, vec![201, 202]);
        assert_eq!(back_yv12.planes[2].pixels, vec![101, 102]);

        // YV12 -> NV12 recovers the original NV12 UV order.
        let mut nv12_from_yv12 = Picture::allocate(fmt_nv12).unwrap();
        let mut yv12_to_nv12 = I420Nv12Filter::create(fmt_yv12, fmt_nv12).unwrap();
        yv12_to_nv12.filter(&back_yv12, &mut nv12_from_yv12).unwrap();
        assert_eq!(nv12_from_yv12.planes[1].pixels, nv12.planes[1].pixels);
    }

    #[test]
    fn i420_10l_p010_roundtrip_bitshift() {
        let fmt_10l = VideoFormat::new(VLC_CODEC_I420_10L, 2, 2);
        let fmt_p010 = VideoFormat::new(VLC_CODEC_P010, 2, 2);

        let mut src = Picture::allocate(fmt_10l).unwrap();
        let y_vals: [u16; 4] = [0x0001, 0x0155, 0x02AA, 0x03FF];
        for (i, v) in y_vals.iter().enumerate() {
            let b = v.to_le_bytes();
            src.planes[Y_PLANE].pixels[2 * i] = b[0];
            src.planes[Y_PLANE].pixels[2 * i + 1] = b[1];
        }
        src.planes[U_PLANE].pixels = 0x0123u16.to_le_bytes().to_vec();
        src.planes[V_PLANE].pixels = 0x0345u16.to_le_bytes().to_vec();

        let mut p010 = Picture::allocate(fmt_p010).unwrap();
        let mut enc = I420Nv12Filter::create(fmt_10l, fmt_p010).unwrap();
        enc.filter(&src, &mut p010).unwrap();

        // P010 stores 10-bit samples shifted left by 6 bits.
        assert_eq!(
            u16::from_le_bytes([p010.planes[0].pixels[6], p010.planes[0].pixels[7]]),
            0x03FFu16 << 6
        );
        assert_eq!(
            u16::from_le_bytes([p010.planes[1].pixels[0], p010.planes[1].pixels[1]]),
            0x0123u16 << 6
        );
        assert_eq!(
            u16::from_le_bytes([p010.planes[1].pixels[2], p010.planes[1].pixels[3]]),
            0x0345u16 << 6
        );

        let mut roundtrip = Picture::allocate(fmt_10l).unwrap();
        let mut dec = I420Nv12Filter::create(fmt_p010, fmt_10l).unwrap();
        dec.filter(&p010, &mut roundtrip).unwrap();
        assert_eq!(roundtrip.planes[Y_PLANE].pixels, src.planes[Y_PLANE].pixels);
        assert_eq!(roundtrip.planes[U_PLANE].pixels, src.planes[U_PLANE].pixels);
        assert_eq!(roundtrip.planes[V_PLANE].pixels, src.planes[V_PLANE].pixels);
    }

    #[test]
    fn probe_chroma_registers_all_six_paths() {
        let mut entries = Vec::new();
        probe_chroma(&mut entries);
        assert_eq!(entries.len(), 6);
        assert_eq!(
            entries[0],
            ChromaConvEntry {
                cost_factor: COPY_COST,
                in_chroma: VLC_CODEC_I420,
                out_chroma: VLC_CODEC_NV12,
            }
        );
        assert_eq!(
            entries[1],
            ChromaConvEntry {
                cost_factor: COPY_COST,
                in_chroma: VLC_CODEC_NV12,
                out_chroma: VLC_CODEC_I420,
            }
        );
        assert_eq!(
            entries[5],
            ChromaConvEntry {
                cost_factor: COPY_COST,
                in_chroma: VLC_CODEC_P010,
                out_chroma: VLC_CODEC_I420_10L,
            }
        );
    }
}
