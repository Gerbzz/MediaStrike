//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/neon/yuv_rgb.c`.
//!
//! ARM NEONv1 YUV to RGB32 (`XBGR`) and RGB565LE (`RV16`) chroma conversion
//! module, including chroma probe descriptors, filter capability validation,
//! and safe pure-Rust implementations of the NEON fixed-point conversion
//! kernels (`i420_rgb_neon`, `i420_rv16_neon`, `nv21_rgb_neon`, `nv12_rgb_neon`).
//!
//! Upstream provenance:
//! - Original file: `modules/isa/arm/neon/yuv_rgb.c`
//! - Copyright (C) 2011 Sébastien Toque, Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module description string (`N_("ARM NEON video chroma YUV->RGBA")`).
pub const MODULE_DESCRIPTION: &str = "ARM NEON video chroma YUV->RGBA";

/// Video converter module priority (`set_callback_video_converter(Open, 250)`).
pub const MODULE_PRIORITY: i32 = 250;

/// Chroma conversion probe cost reported by `ProbeChroma`.
pub const PROBE_COST: f32 = 0.75;

/// Plane index for luminance (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Plane index for U chrominance or interleaved UV (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Plane index for V chrominance (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Planar YUV 4:2:0 (`I420`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
/// Planar YVU 4:2:0 (`YV12`).
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
/// Semi-planar YUV 4:2:0 with interleaved UV (`NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
/// Semi-planar YUV 4:2:0 with interleaved VU (`NV21`).
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
/// Packed 16-bit RGB 5:6:5 little-endian (`RV16` / `VLC_CODEC_RGB565LE`).
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
/// Packed 32-bit RGBX/RGBA byte order `[R, G, B, X]` (`XBGR`).
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");

/// Fixed-point luminance coefficient scaled by 64 (from NEON `.S` kernels).
pub const NEON_COEF_Y: i32 = 74;
/// Fixed-point R-from-V coefficient scaled by 64.
pub const NEON_COEF_RV: i32 = 115;
/// Fixed-point G-from-U coefficient scaled by 64.
pub const NEON_COEF_GU: i32 = 14;
/// Fixed-point G-from-V coefficient scaled by 64.
pub const NEON_COEF_GV: i32 = 34;
/// Fixed-point B-from-U coefficient scaled by 64.
pub const NEON_COEF_BU: i32 = 135;

/// Fixed-point R offset (`-15872`) matching `i420_rgb.S` / `i420_rv16.S`.
pub const NEON_RC_OFFSET: i32 = -15_872;
/// Fixed-point G offset (`4992`) matching `i420_rgb.S` / `i420_rv16.S`.
pub const NEON_GC_OFFSET: i32 = 4_992;
/// Fixed-point B offset (`-18432`) matching `i420_rgb.S` / `i420_rv16.S`.
pub const NEON_BC_OFFSET: i32 = -18_432;

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    RightTop,
    LeftBottom,
    RightBottom,
}

/// Video format subset used by chroma filter negotiation (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub orientation: VideoOrientation,
}

impl VideoFormat {
    /// Creates a `VideoFormat` whose visible dimensions equal its coded dimensions.
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            orientation: VideoOrientation::TopLeft,
        }
    }
}

/// Single image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a packed output picture (`XBGR` = 4 Bpp, `RGB565LE` = 2 Bpp).
    pub fn new_packed(width: u32, height: u32, bytes_per_pixel: usize) -> Self {
        let pitch = (width as usize).saturating_mul(bytes_per_pixel);
        let size = pitch.saturating_mul(height as usize);
        Self {
            planes: vec![Plane {
                pixels: vec![0u8; size],
                pitch,
                pixel_pitch: bytes_per_pixel,
                visible_pitch: pitch,
                visible_lines: height as usize,
            }],
        }
    }
}

/// Entry registered by `ProbeChroma` (`vlc_chroma_conv_vec`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct ChromaConvEntry {
    pub cost: f32,
    pub from: VlcFourcc,
    pub to: VlcFourcc,
    pub indirect: bool,
}

/// Selected NEON chroma conversion operation (`filter->ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VideoConverterOp {
    I420Rgba,
    I420Rv16,
    Yv12Rgba,
    Nv21Rgba,
    Nv12Rgba,
}

/// Video filter state (`filter_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub ops: Option<VideoConverterOp>,
    pub last_debug_msg: Option<String>,
}

impl VideoFilter {
    /// Creates a new un-opened `VideoFilter` for `fmt_in` -> `fmt_out`.
    pub const fn new(fmt_in: VideoFormat, fmt_out: VideoFormat) -> Self {
        Self {
            fmt_in,
            fmt_out,
            ops: None,
            last_debug_msg: None,
        }
    }
}

/// Planar/semi-planar YUV input descriptor (`struct yuv_planes`).
#[derive(Debug, Copy, Clone)]
pub struct YuvPlanes<'a> {
    pub y: &'a [u8],
    pub u: &'a [u8],
    pub v: &'a [u8],
    /// Luminance pitch in bytes; planar UV pitch is `pitch / 2`, semi-planar is `pitch`.
    pub pitch: usize,
}

/// Packed RGB output descriptor (`struct yuv_pack`).
#[derive(Debug)]
pub struct YuvPackMut<'a> {
    pub yuv: &'a mut [u8],
    /// Packed output pitch in bytes (not pixels).
    pub pitch: usize,
}

/// Registers supported NEON chroma conversions (`ProbeChroma`).
pub fn probe_chroma(vec: &mut Vec<ChromaConvEntry>) {
    let entries = [
        (VLC_CODEC_I420, VLC_CODEC_RGB565LE),
        (VLC_CODEC_I420, VLC_CODEC_XBGR),
        (VLC_CODEC_YV12, VLC_CODEC_XBGR),
        (VLC_CODEC_NV21, VLC_CODEC_XBGR),
        (VLC_CODEC_NV12, VLC_CODEC_XBGR),
    ];
    for (from, to) in entries {
        vec.push(ChromaConvEntry {
            cost: PROBE_COST,
            from,
            to,
            indirect: false,
        });
    }
}

/// Validates input/output formats and opens the NEON chroma filter (`Open`).
///
/// `cpu_has_arm_neon` models `vlc_CPU_ARM_NEON()`. Passing `false` returns
/// `Err(VlcError::Generic(...))` matching upstream `VLC_EGENERIC`.
pub fn open(filter: &mut VideoFilter, cpu_has_arm_neon: bool) -> VlcResult<VideoConverterOp> {
    if !cpu_has_arm_neon {
        return Err(VlcError::Generic("ARM NEON CPU feature not available".to_owned()));
    }

    let in_v = &filter.fmt_in;
    let out_v = &filter.fmt_out;

    if ((in_v.width | in_v.height) & 1) != 0
        || in_v.width != out_v.width
        || in_v.height != out_v.height
        || in_v.orientation != out_v.orientation
    {
        return Err(VlcError::Generic(
            "incompatible video dimensions or orientation".to_owned(),
        ));
    }

    let op = match out_v.chroma {
        c if c == VLC_CODEC_RGB565LE => match in_v.chroma {
            in_c if in_c == VLC_CODEC_I420 => VideoConverterOp::I420Rv16,
            _ => {
                return Err(VlcError::Generic(format!(
                    "unsupported input chroma {} for RGB565LE",
                    in_v.chroma
                )));
            }
        },
        c if c == VLC_CODEC_XBGR => match in_v.chroma {
            in_c if in_c == VLC_CODEC_I420 => VideoConverterOp::I420Rgba,
            in_c if in_c == VLC_CODEC_YV12 => VideoConverterOp::Yv12Rgba,
            in_c if in_c == VLC_CODEC_NV21 => VideoConverterOp::Nv21Rgba,
            in_c if in_c == VLC_CODEC_NV12 => VideoConverterOp::Nv12Rgba,
            _ => {
                return Err(VlcError::Generic(format!(
                    "unsupported input chroma {} for XBGR",
                    in_v.chroma
                )));
            }
        },
        _ => {
            return Err(VlcError::Generic(format!(
                "unsupported output chroma {}",
                out_v.chroma
            )));
        }
    };

    filter.ops = Some(op);
    filter.last_debug_msg = Some(format!(
        "{}({}x{}) to {}({}x{})",
        in_v.chroma,
        in_v.visible_width,
        in_v.visible_height,
        out_v.chroma,
        out_v.visible_width,
        out_v.visible_height
    ));

    Ok(op)
}

/// Executes the opened filter's chroma conversion (`filter->ops->filter_video`).
pub fn filter_picture(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let op = filter
        .ops
        .ok_or_else(|| VlcError::Generic("filter is not opened".to_owned()))?;
    match op {
        VideoConverterOp::I420Rgba => i420_rgba(filter, src, dst),
        VideoConverterOp::I420Rv16 => i420_rv16(filter, src, dst),
        VideoConverterOp::Yv12Rgba => yv12_rgba(filter, src, dst),
        VideoConverterOp::Nv21Rgba => nv21_rgba(filter, src, dst),
        VideoConverterOp::Nv12Rgba => nv12_rgba(filter, src, dst),
    }
}

/// Filter callback `I420_RGBA`.
pub fn i420_rgba(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let (y, u, v, y_pitch) = planar_src_planes(src, false)?;
    let (out_buf, out_pitch) = packed_dst_plane(dst)?;
    let mut out = YuvPackMut {
        yuv: out_buf,
        pitch: out_pitch,
    };
    let input = YuvPlanes {
        y,
        u,
        v,
        pitch: y_pitch,
    };
    i420_rgb_neon(
        &mut out,
        &input,
        filter.fmt_in.visible_width,
        filter.fmt_in.visible_height,
    )
}

/// Filter callback `I420_RV16`.
pub fn i420_rv16(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let (y, u, v, y_pitch) = planar_src_planes(src, false)?;
    let (out_buf, out_pitch) = packed_dst_plane(dst)?;
    let mut out = YuvPackMut {
        yuv: out_buf,
        pitch: out_pitch,
    };
    let input = YuvPlanes {
        y,
        u,
        v,
        pitch: y_pitch,
    };
    i420_rv16_neon(
        &mut out,
        &input,
        filter.fmt_in.visible_width,
        filter.fmt_in.visible_height,
    )
}

/// Filter callback `YV12_RGBA` (swaps U and V planes for `i420_rgb_neon`).
pub fn yv12_rgba(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let (y, v_as_u, u_as_v, y_pitch) = planar_src_planes(src, true)?;
    let (out_buf, out_pitch) = packed_dst_plane(dst)?;
    let mut out = YuvPackMut {
        yuv: out_buf,
        pitch: out_pitch,
    };
    let input = YuvPlanes {
        y,
        u: v_as_u,
        v: u_as_v,
        pitch: y_pitch,
    };
    i420_rgb_neon(
        &mut out,
        &input,
        filter.fmt_in.visible_width,
        filter.fmt_in.visible_height,
    )
}

/// Filter callback `NV21_RGBA`.
pub fn nv21_rgba(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let (y, vu, v_opt, y_pitch) = semiplanar_src_planes(src)?;
    let (out_buf, out_pitch) = packed_dst_plane(dst)?;
    let mut out = YuvPackMut {
        yuv: out_buf,
        pitch: out_pitch,
    };
    let input = YuvPlanes {
        y,
        u: vu,
        v: v_opt,
        pitch: y_pitch,
    };
    nv21_rgb_neon(
        &mut out,
        &input,
        filter.fmt_in.visible_width,
        filter.fmt_in.visible_height,
    )
}

/// Filter callback `NV12_RGBA`.
pub fn nv12_rgba(filter: &VideoFilter, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
    let (y, uv, v_opt, y_pitch) = semiplanar_src_planes(src)?;
    let (out_buf, out_pitch) = packed_dst_plane(dst)?;
    let mut out = YuvPackMut {
        yuv: out_buf,
        pitch: out_pitch,
    };
    let input = YuvPlanes {
        y,
        u: uv,
        v: v_opt,
        pitch: y_pitch,
    };
    nv12_rgb_neon(
        &mut out,
        &input,
        filter.fmt_in.visible_width,
        filter.fmt_in.visible_height,
    )
}

/// Converts a single `(Y, U, V)` sample to `[R, G, B]` using the exact
/// fixed-point NEON arithmetic (`scale = 64`, `vqrshrun.s16 #6`).
#[inline]
pub const fn yuv_to_rgb_neon_pixel(y: u8, u: u8, v: u8) -> [u8; 3] {
    let lumi = (y as i32) * NEON_COEF_Y;
    let chro_r = NEON_RC_OFFSET + (v as i32) * NEON_COEF_RV;
    let chro_g = NEON_GC_OFFSET - ((u as i32) * NEON_COEF_GU + (v as i32) * NEON_COEF_GV);
    let chro_b = NEON_BC_OFFSET + (u as i32) * NEON_COEF_BU;

    let r = clamp_u8((lumi + chro_r + 32) >> 6);
    let g = clamp_u8((lumi + chro_g + 32) >> 6);
    let b = clamp_u8((lumi + chro_b + 32) >> 6);
    [r, g, b]
}

/// Packs 8-bit `[R, G, B]` into little-endian RGB565 bytes `[low, high]`.
#[inline]
pub const fn rgb888_to_rgb565le(r: u8, g: u8, b: u8) -> [u8; 2] {
    let high = (r & 0xF8) | (g >> 5);
    let low = ((g << 3) & 0xE0) | (b >> 3);
    [low, high]
}

/// Planar I420 to `XBGR` (`[R, G, B, 0xFF]`) conversion (`i420_rgb_neon`).
pub fn i420_rgb_neon(
    out: &mut YuvPackMut<'_>,
    input: &YuvPlanes<'_>,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let uv_pitch = input.pitch / 2;
    let cw = w.div_ceil(2);
    let ch = h.div_ceil(2);
    validate_plane(input.y, input.pitch, w, h, "Y")?;
    validate_plane(input.u, uv_pitch, cw, ch, "U")?;
    validate_plane(input.v, uv_pitch, cw, ch, "V")?;
    validate_plane(out.yuv, out.pitch, w.saturating_mul(4), h, "XBGR")?;

    for row in 0..h {
        let y_row = &input.y[row * input.pitch..];
        let uv_row = (row >> 1) * uv_pitch;
        let u_row = &input.u[uv_row..];
        let v_row = &input.v[uv_row..];
        let d_row = &mut out.yuv[row * out.pitch..row * out.pitch + w * 4];

        for col in 0..w {
            let [r, g, b] = yuv_to_rgb_neon_pixel(y_row[col], u_row[col >> 1], v_row[col >> 1]);
            let px = col * 4;
            d_row[px] = r;
            d_row[px + 1] = g;
            d_row[px + 2] = b;
            d_row[px + 3] = 0xFF;
        }
    }

    Ok(())
}

/// Planar I420 to `RGB565LE` conversion (`i420_rv16_neon`).
pub fn i420_rv16_neon(
    out: &mut YuvPackMut<'_>,
    input: &YuvPlanes<'_>,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let uv_pitch = input.pitch / 2;
    let cw = w.div_ceil(2);
    let ch = h.div_ceil(2);
    validate_plane(input.y, input.pitch, w, h, "Y")?;
    validate_plane(input.u, uv_pitch, cw, ch, "U")?;
    validate_plane(input.v, uv_pitch, cw, ch, "V")?;
    validate_plane(out.yuv, out.pitch, w.saturating_mul(2), h, "RV16")?;

    for row in 0..h {
        let y_row = &input.y[row * input.pitch..];
        let uv_row = (row >> 1) * uv_pitch;
        let u_row = &input.u[uv_row..];
        let v_row = &input.v[uv_row..];
        let d_row = &mut out.yuv[row * out.pitch..row * out.pitch + w * 2];

        for col in 0..w {
            let [r, g, b] = yuv_to_rgb_neon_pixel(y_row[col], u_row[col >> 1], v_row[col >> 1]);
            let [lo, hi] = rgb888_to_rgb565le(r, g, b);
            let px = col * 2;
            d_row[px] = lo;
            d_row[px + 1] = hi;
        }
    }

    Ok(())
}

/// Semi-planar NV21 (interleaved `V, U`) to `XBGR` conversion (`nv21_rgb_neon`).
pub fn nv21_rgb_neon(
    out: &mut YuvPackMut<'_>,
    input: &YuvPlanes<'_>,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    semiplanar_rgb_neon(out, input, width, height, true)
}

/// Semi-planar NV12 (interleaved `U, V`) to `XBGR` conversion (`nv12_rgb_neon`).
pub fn nv12_rgb_neon(
    out: &mut YuvPackMut<'_>,
    input: &YuvPlanes<'_>,
    width: u32,
    height: u32,
) -> VlcResult<()> {
    semiplanar_rgb_neon(out, input, width, height, false)
}

fn semiplanar_rgb_neon(
    out: &mut YuvPackMut<'_>,
    input: &YuvPlanes<'_>,
    width: u32,
    height: u32,
    vu_order: bool,
) -> VlcResult<()> {
    let w = width as usize;
    let h = height as usize;
    if w == 0 || h == 0 {
        return Ok(());
    }

    let cw_bytes = w.div_ceil(2).saturating_mul(2);
    let ch = h.div_ceil(2);
    validate_plane(input.y, input.pitch, w, h, "Y")?;
    validate_plane(input.u, input.pitch, cw_bytes, ch, "UV")?;
    validate_plane(out.yuv, out.pitch, w.saturating_mul(4), h, "XBGR")?;

    for row in 0..h {
        let y_row = &input.y[row * input.pitch..];
        let uv_row = &input.u[(row >> 1) * input.pitch..];
        let d_row = &mut out.yuv[row * out.pitch..row * out.pitch + w * 4];

        for col in 0..w {
            let pair = (col >> 1) * 2;
            let (u, v) = if vu_order {
                (uv_row[pair + 1], uv_row[pair])
            } else {
                (uv_row[pair], uv_row[pair + 1])
            };
            let [r, g, b] = yuv_to_rgb_neon_pixel(y_row[col], u, v);
            let px = col * 4;
            d_row[px] = r;
            d_row[px + 1] = g;
            d_row[px + 2] = b;
            d_row[px + 3] = 0xFF;
        }
    }

    Ok(())
}

#[inline]
const fn clamp_u8(v: i32) -> u8 {
    if v < 0 {
        0
    } else if v > 255 {
        255
    } else {
        v as u8
    }
}

fn validate_plane(
    buf: &[u8],
    pitch: usize,
    row_bytes: usize,
    rows: usize,
    name: &str,
) -> VlcResult<()> {
    if pitch < row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "{name} plane pitch ({pitch}) smaller than row width ({row_bytes})"
        )));
    }
    let required = (rows - 1)
        .checked_mul(pitch)
        .and_then(|off| off.checked_add(row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{name} plane dimensions overflow")))?;
    if buf.len() < required {
        return Err(VlcError::InvalidArg(format!(
            "{name} plane buffer too small: {} < {required}",
            buf.len()
        )));
    }
    Ok(())
}

fn planar_src_planes(src: &Picture, swap_uv: bool) -> VlcResult<(&[u8], &[u8], &[u8], usize)> {
    let y = src
        .planes
        .get(Y_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("missing Y plane".to_owned()))?;
    let u = src
        .planes
        .get(U_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("missing U plane".to_owned()))?;
    let v = src
        .planes
        .get(V_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("missing V plane".to_owned()))?;
    if swap_uv {
        Ok((&y.pixels, &v.pixels, &u.pixels, y.pitch))
    } else {
        Ok((&y.pixels, &u.pixels, &v.pixels, y.pitch))
    }
}

fn semiplanar_src_planes(src: &Picture) -> VlcResult<(&[u8], &[u8], &[u8], usize)> {
    let y = src
        .planes
        .get(Y_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("missing Y plane".to_owned()))?;
    let uv = src
        .planes
        .get(U_PLANE)
        .ok_or_else(|| VlcError::InvalidArg("missing UV plane".to_owned()))?;
    let v_opt = src
        .planes
        .get(V_PLANE)
        .map_or(&[][..], |p| p.pixels.as_slice());
    Ok((&y.pixels, &uv.pixels, v_opt, y.pitch))
}

fn packed_dst_plane(dst: &mut Picture) -> VlcResult<(&mut [u8], usize)> {
    let p = dst
        .planes
        .get_mut(0)
        .ok_or_else(|| VlcError::InvalidArg("missing destination plane".to_owned()))?;
    Ok((&mut p.pixels, p.pitch))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_probe_chroma_entries() {
        let mut vec = Vec::new();
        probe_chroma(&mut vec);
        assert_eq!(vec.len(), 5);
        assert!(vec.iter().all(|e| (e.cost - 0.75).abs() < f32::EPSILON && !e.indirect));
        assert_eq!(vec[0].from, VLC_CODEC_I420);
        assert_eq!(vec[0].to, VLC_CODEC_RGB565LE);
        assert_eq!(vec[1].from, VLC_CODEC_I420);
        assert_eq!(vec[1].to, VLC_CODEC_XBGR);
        assert_eq!(vec[2].from, VLC_CODEC_YV12);
        assert_eq!(vec[3].from, VLC_CODEC_NV21);
        assert_eq!(vec[4].from, VLC_CODEC_NV12);
    }

    #[test]
    fn test_open_validation_and_dispatch() {
        let fmt_in = VideoFormat::new(VLC_CODEC_I420, 16, 16);
        let fmt_out = VideoFormat::new(VLC_CODEC_XBGR, 16, 16);
        let mut filter = VideoFilter::new(fmt_in, fmt_out);

        // No NEON CPU support -> error
        assert!(open(&mut filter, false).is_err());
        assert!(filter.ops.is_none());

        // Valid NEON open
        let op = open(&mut filter, true).expect("open I420->XBGR");
        assert_eq!(op, VideoConverterOp::I420Rgba);
        assert_eq!(
            filter.last_debug_msg.as_deref(),
            Some("I420(16x16) to XBGR(16x16)")
        );

        // Odd dimension rejected
        let odd_in = VideoFormat::new(VLC_CODEC_I420, 15, 16);
        let mut odd_filter = VideoFilter::new(odd_in, VideoFormat::new(VLC_CODEC_XBGR, 15, 16));
        assert!(open(&mut odd_filter, true).is_err());

        // Orientation mismatch rejected
        let mut ori_out = VideoFormat::new(VLC_CODEC_XBGR, 16, 16);
        ori_out.orientation = VideoOrientation::BottomRight;
        let mut ori_filter = VideoFilter::new(fmt_in, ori_out);
        assert!(open(&mut ori_filter, true).is_err());

        // RGB565LE only supports I420
        let mut rv16_i420 = VideoFilter::new(fmt_in, VideoFormat::new(VLC_CODEC_RGB565LE, 16, 16));
        assert_eq!(open(&mut rv16_i420, true).unwrap(), VideoConverterOp::I420Rv16);
        let mut rv16_nv12 = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_NV12, 16, 16),
            VideoFormat::new(VLC_CODEC_RGB565LE, 16, 16),
        );
        assert!(open(&mut rv16_nv12, true).is_err());
    }

    #[test]
    fn test_i420_yv12_nv12_nv21_xbgr_consistency() {
        // 2x2 block with distinct U and V to verify plane/swap handling
        let y = [180u8, 180, 90, 90];
        let u = [40u8];
        let v = [210u8];

        let mut filter = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_I420, 2, 2),
            VideoFormat::new(VLC_CODEC_XBGR, 2, 2),
        );
        open(&mut filter, true).unwrap();

        let i420_pic = Picture {
            planes: vec![
                Plane {
                    pixels: y.to_vec(),
                    pitch: 2,
                    pixel_pitch: 1,
                    visible_pitch: 2,
                    visible_lines: 2,
                },
                Plane {
                    pixels: u.to_vec(),
                    pitch: 1,
                    pixel_pitch: 1,
                    visible_pitch: 1,
                    visible_lines: 1,
                },
                Plane {
                    pixels: v.to_vec(),
                    pitch: 1,
                    pixel_pitch: 1,
                    visible_pitch: 1,
                    visible_lines: 1,
                },
            ],
        };
        let mut dst_i420 = Picture::new_packed(2, 2, 4);
        filter_picture(&filter, &i420_pic, &mut dst_i420).unwrap();

        // YV12 has U and V planes swapped in Picture::planes[1..=2]
        let mut yv12_filter = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_YV12, 2, 2),
            VideoFormat::new(VLC_CODEC_XBGR, 2, 2),
        );
        open(&mut yv12_filter, true).unwrap();
        let yv12_pic = Picture {
            planes: vec![
                i420_pic.planes[0].clone(),
                i420_pic.planes[2].clone(),
                i420_pic.planes[1].clone(),
            ],
        };
        let mut dst_yv12 = Picture::new_packed(2, 2, 4);
        filter_picture(&yv12_filter, &yv12_pic, &mut dst_yv12).unwrap();
        assert_eq!(dst_i420.planes[0].pixels, dst_yv12.planes[0].pixels);

        // NV12 (interleaved U, V) and NV21 (interleaved V, U)
        let mut nv12_filter = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_NV12, 2, 2),
            VideoFormat::new(VLC_CODEC_XBGR, 2, 2),
        );
        open(&mut nv12_filter, true).unwrap();
        let nv12_pic = Picture {
            planes: vec![
                i420_pic.planes[0].clone(),
                Plane {
                    pixels: vec![u[0], v[0]],
                    pitch: 2,
                    pixel_pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 1,
                },
            ],
        };
        let mut dst_nv12 = Picture::new_packed(2, 2, 4);
        filter_picture(&nv12_filter, &nv12_pic, &mut dst_nv12).unwrap();
        assert_eq!(dst_i420.planes[0].pixels, dst_nv12.planes[0].pixels);

        let mut nv21_filter = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_NV21, 2, 2),
            VideoFormat::new(VLC_CODEC_XBGR, 2, 2),
        );
        open(&mut nv21_filter, true).unwrap();
        let nv21_pic = Picture {
            planes: vec![
                i420_pic.planes[0].clone(),
                Plane {
                    pixels: vec![v[0], u[0]],
                    pitch: 2,
                    pixel_pitch: 2,
                    visible_pitch: 2,
                    visible_lines: 1,
                },
            ],
        };
        let mut dst_nv21 = Picture::new_packed(2, 2, 4);
        filter_picture(&nv21_filter, &nv21_pic, &mut dst_nv21).unwrap();
        assert_eq!(dst_i420.planes[0].pixels, dst_nv21.planes[0].pixels);

        // Alpha byte is 0xFF for every pixel
        for chunk in dst_i420.planes[0].pixels.chunks_exact(4) {
            assert_eq!(chunk[3], 0xFF);
        }
    }

    #[test]
    fn test_i420_rv16_packing() {
        let mut filter = VideoFilter::new(
            VideoFormat::new(VLC_CODEC_I420, 2, 2),
            VideoFormat::new(VLC_CODEC_RGB565LE, 2, 2),
        );
        open(&mut filter, true).unwrap();

        let src = Picture {
            planes: vec![
                Plane {
                    pixels: vec![235, 16, 128, 63],
                    pitch: 2,
                    pixel_pitch: 1,
                    visible_pitch: 2,
                    visible_lines: 2,
                },
                Plane {
                    pixels: vec![128],
                    pitch: 1,
                    pixel_pitch: 1,
                    visible_pitch: 1,
                    visible_lines: 1,
                },
                Plane {
                    pixels: vec![128],
                    pitch: 1,
                    pixel_pitch: 1,
                    visible_pitch: 1,
                    visible_lines: 1,
                },
            ],
        };
        let mut dst = Picture::new_packed(2, 2, 2);
        filter_picture(&filter, &src, &mut dst).unwrap();

        let expected_0 = {
            let [r, g, b] = yuv_to_rgb_neon_pixel(235, 128, 128);
            rgb888_to_rgb565le(r, g, b)
        };
        assert_eq!(&dst.planes[0].pixels[0..2], &expected_0);
        assert_eq!(rgb888_to_rgb565le(0xFF, 0x00, 0x00), [0x00, 0xF8]);
        assert_eq!(rgb888_to_rgb565le(0x00, 0xFF, 0x00), [0xE0, 0x07]);
        assert_eq!(rgb888_to_rgb565le(0x00, 0x00, 0xFF), [0x1F, 0x00]);
    }
}
