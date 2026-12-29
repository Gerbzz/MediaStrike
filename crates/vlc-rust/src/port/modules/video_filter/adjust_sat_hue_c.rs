//! Hue and saturation adjustment routines for the VLC `adjust` video filter.
//!
//! Pure-Rust port of `videolan/vlc` upstream file:
//! `modules/video_filter/adjust_sat_hue.c` (with declarations from `adjust_sat_hue.h`).
//!
//! Original C authors: Simon Latapie, Antoine Cellerier, Martin Briza.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `videolan/vlc`.

use crate::prelude::*;

/// Plane index for luma (Y).
pub const Y_PLANE: usize = 0;
/// Plane index for chroma blue-difference (U / Cb).
pub const U_PLANE: usize = 1;
/// Plane index for chroma red-difference (V / Cr).
pub const V_PLANE: usize = 2;
/// Plane index for alpha (A).
pub const A_PLANE: usize = 3;

// Planar 8-bit YUV FourCCs (`CASE_PLANAR_YUV`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

// Planar 10-bit YUV FourCCs (`CASE_PLANAR_YUV10`).
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");

// Planar 9-bit YUV FourCCs (`CASE_PLANAR_YUV9`).
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");

// Packed 4:2:2 YUV FourCCs (`GetPackedYuvOffsets`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Mirror of `I_RANGE(i_bpp)` = `1 << i_bpp`.
pub const fn i_range(bpp: u32) -> i32 {
    1_i32 << bpp
}

/// Mirror of `I_MAX(i_bpp)` = `I_RANGE(i_bpp) - 1`.
pub const fn i_max(bpp: u32) -> i32 {
    i_range(bpp) - 1
}

/// Mirror of `I_MID(i_bpp)` = `I_RANGE(i_bpp) >> 1`.
pub const fn i_mid(bpp: u32) -> i32 {
    i_range(bpp) >> 1
}

/// Clip `v` into the inclusive range `[min, max]` (`VLC_CLIP`).
pub const fn vlc_clip(v: i32, min: i32, max: i32) -> i32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Clip a signed 32-bit integer into `0..=255` (`clip_uint8_vlc`).
pub const fn clip_uint8_vlc(a: i32) -> u8 {
    if (a & !255) != 0 {
        if a < 0 { 0 } else { 255 }
    } else {
        a as u8
    }
}

/// Description of a planar graphic field (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    /// Creates a tightly-packed plane buffer for the given line count and byte pitch.
    pub fn new(lines: usize, pitch: usize, visible_lines: usize, visible_pitch: usize) -> Self {
        Self {
            pixels: vec![0; lines.saturating_mul(pitch)],
            lines,
            pitch,
            pixel_pitch: 1,
            visible_lines,
            visible_pitch,
        }
    }
}

/// Minimal video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

/// Fixed-point parameters passed to the hue/saturation adjustment kernels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SatHueParams {
    pub sin: i32,
    pub cos: i32,
    pub sat: i32,
    pub x: i32,
    pub y: i32,
}

/// Byte offsets of Y, U, and V components within a 4-byte packed YUV 4:2:2 macropixel.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackedYuvOffsets {
    pub y_offset: usize,
    pub u_offset: usize,
    pub v_offset: usize,
}

/// Returns the byte offsets for packed 4:2:2 YUV chromas (`GetPackedYuvOffsets`).
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<PackedYuvOffsets> {
    if chroma == VLC_CODEC_UYVY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 0,
            v_offset: 2,
        })
    } else if chroma == VLC_CODEC_VYUY {
        Ok(PackedYuvOffsets {
            y_offset: 1,
            u_offset: 2,
            v_offset: 0,
        })
    } else if chroma == VLC_CODEC_YUYV {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 1,
            v_offset: 3,
        })
    } else if chroma == VLC_CODEC_YVYU {
        Ok(PackedYuvOffsets {
            y_offset: 0,
            u_offset: 3,
            v_offset: 1,
        })
    } else {
        Err(VlcError::Generic(format!(
            "unsupported packed YUV chroma: {chroma}"
        )))
    }
}

/// Returns the bit depth (9 or 10) for high-bit-depth planar YUV chromas.
pub fn planar_bpp_16(chroma: VlcFourcc) -> VlcResult<u32> {
    if chroma == VLC_CODEC_I420_10L
        || chroma == VLC_CODEC_I420_10B
        || chroma == VLC_CODEC_I444_10L
        || chroma == VLC_CODEC_I444_10B
    {
        Ok(10)
    } else if chroma == VLC_CODEC_I420_9L
        || chroma == VLC_CODEC_I420_9B
        || chroma == VLC_CODEC_I444_9L
        || chroma == VLC_CODEC_I444_9B
    {
        Ok(9)
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported 16-bit planar YUV chroma: {chroma}"
        )))
    }
}

#[inline]
fn adjust_uv_sample(u: i32, v: i32, params: SatHueParams, bpp: u32) -> (i32, i32) {
    let mid = i64::from(i_mid(bpp));
    let u = i64::from(u);
    let v = i64::from(v);
    let cos = i64::from(params.cos);
    let sin = i64::from(params.sin);
    let sat = i64::from(params.sat);
    let x = i64::from(params.x);
    let y = i64::from(params.y);

    let out_u = (((((u * cos + v * sin - x) + mid) >> bpp) * sat + mid) >> bpp) + mid;
    let out_v = (((((v * cos - u * sin - y) + mid) >> bpp) * sat + mid) >> bpp) + mid;
    (out_u as i32, out_v as i32)
}

#[inline]
fn transform_uv_u8(u: u8, v: u8, params: SatHueParams, clip: bool) -> (u8, u8) {
    let (out_u, out_v) = adjust_uv_sample(i32::from(u), i32::from(v), params, 8);
    if clip {
        (clip_uint8_vlc(out_u), clip_uint8_vlc(out_v))
    } else {
        (out_u as u8, out_v as u8)
    }
}

#[inline]
fn transform_uv_u16(u: u16, v: u16, params: SatHueParams, bpp: u32, clip: bool) -> (u16, u16) {
    let (out_u, out_v) = adjust_uv_sample(i32::from(u), i32::from(v), params, bpp);
    if clip {
        let max = i_max(bpp);
        (vlc_clip(out_u, 0, max) as u16, vlc_clip(out_v, 0, max) as u16)
    } else {
        (out_u as u16, out_v as u16)
    }
}

fn validate_plane_span(
    plane: &Plane,
    visible_lines: usize,
    required_row_bytes: usize,
    label: &str,
) -> VlcResult<()> {
    if plane.pitch < required_row_bytes {
        return Err(VlcError::InvalidArg(format!(
            "{label} pitch ({}) smaller than visible row bytes ({required_row_bytes})",
            plane.pitch
        )));
    }
    let min_len = (visible_lines - 1)
        .checked_mul(plane.pitch)
        .and_then(|base| base.checked_add(required_row_bytes))
        .ok_or_else(|| VlcError::InvalidArg(format!("{label} dimensions overflow")))?;
    if plane.pixels.len() < min_len {
        return Err(VlcError::InvalidArg(format!(
            "{label} buffer too small: len {}, need at least {min_len}",
            plane.pixels.len()
        )));
    }
    Ok(())
}

fn planar_sat_hue_8_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    if pic.planes.len() <= V_PLANE || out_pic.planes.len() <= V_PLANE {
        return Err(VlcError::InvalidArg(
            "planar picture must contain at least Y, U, and V planes".to_owned(),
        ));
    }

    let visible_lines = pic.planes[U_PLANE].visible_lines;
    let visible_pitch = pic.planes[U_PLANE].visible_pitch;
    if visible_lines == 0 || visible_pitch == 0 {
        return Ok(());
    }

    validate_plane_span(&pic.planes[U_PLANE], visible_lines, visible_pitch, "src U")?;
    validate_plane_span(&pic.planes[V_PLANE], visible_lines, visible_pitch, "src V")?;
    validate_plane_span(&out_pic.planes[U_PLANE], visible_lines, visible_pitch, "dst U")?;
    validate_plane_span(&out_pic.planes[V_PLANE], visible_lines, visible_pitch, "dst V")?;

    let in_u_pitch = pic.planes[U_PLANE].pitch;
    let in_v_pitch = pic.planes[V_PLANE].pitch;
    let out_u_pitch = out_pic.planes[U_PLANE].pitch;
    let out_v_pitch = out_pic.planes[V_PLANE].pitch;

    let in_u_buf = &pic.planes[U_PLANE].pixels;
    let in_v_buf = &pic.planes[V_PLANE].pixels;

    let (out_u_slice, out_v_slice) = {
        let (head, tail) = out_pic.planes.split_at_mut(V_PLANE);
        (&mut head[U_PLANE].pixels, &mut tail[0].pixels)
    };

    for line in 0..visible_lines {
        let in_u_row = &in_u_buf[line * in_u_pitch..line * in_u_pitch + visible_pitch];
        let in_v_row = &in_v_buf[line * in_v_pitch..line * in_v_pitch + visible_pitch];
        let out_u_row = &mut out_u_slice[line * out_u_pitch..line * out_u_pitch + visible_pitch];
        let out_v_row = &mut out_v_slice[line * out_v_pitch..line * out_v_pitch + visible_pitch];

        let mut in_u_chunks = in_u_row.chunks_exact(8);
        let mut in_v_chunks = in_v_row.chunks_exact(8);
        let mut out_u_chunks = out_u_row.chunks_exact_mut(8);
        let mut out_v_chunks = out_v_row.chunks_exact_mut(8);

        for (((iu, iv), ou), ov) in (&mut in_u_chunks)
            .zip(&mut in_v_chunks)
            .zip(&mut out_u_chunks)
            .zip(&mut out_v_chunks)
        {
            for k in 0..8 {
                let (u_val, v_val) = transform_uv_u8(iu[k], iv[k], params, clip);
                ou[k] = u_val;
                ov[k] = v_val;
            }
        }

        for (((&iu, &iv), ou), ov) in in_u_chunks
            .remainder()
            .iter()
            .zip(in_v_chunks.remainder().iter())
            .zip(out_u_chunks.into_remainder().iter_mut())
            .zip(out_v_chunks.into_remainder().iter_mut())
        {
            let (u_val, v_val) = transform_uv_u8(iu, iv, params, clip);
            *ou = u_val;
            *ov = v_val;
        }
    }

    Ok(())
}

fn planar_sat_hue_16_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    let bpp = planar_bpp_16(pic.format.chroma)?;

    if pic.planes.len() <= V_PLANE || out_pic.planes.len() <= V_PLANE {
        return Err(VlcError::InvalidArg(
            "planar picture must contain at least Y, U, and V planes".to_owned(),
        ));
    }

    let visible_lines = pic.planes[U_PLANE].visible_lines;
    let visible_samples = pic.planes[U_PLANE].visible_pitch >> 1;
    let visible_bytes = visible_samples * 2;
    if visible_lines == 0 || visible_bytes == 0 {
        return Ok(());
    }

    validate_plane_span(&pic.planes[U_PLANE], visible_lines, visible_bytes, "src U")?;
    validate_plane_span(&pic.planes[V_PLANE], visible_lines, visible_bytes, "src V")?;
    validate_plane_span(&out_pic.planes[U_PLANE], visible_lines, visible_bytes, "dst U")?;
    validate_plane_span(&out_pic.planes[V_PLANE], visible_lines, visible_bytes, "dst V")?;

    let in_u_stride = (pic.planes[U_PLANE].pitch >> 1) * 2;
    let in_v_stride = (pic.planes[V_PLANE].pitch >> 1) * 2;
    let out_u_stride = (out_pic.planes[U_PLANE].pitch >> 1) * 2;
    let out_v_stride = (out_pic.planes[V_PLANE].pitch >> 1) * 2;

    let in_u_buf = &pic.planes[U_PLANE].pixels;
    let in_v_buf = &pic.planes[V_PLANE].pixels;

    let (out_u_slice, out_v_slice) = {
        let (head, tail) = out_pic.planes.split_at_mut(V_PLANE);
        (&mut head[U_PLANE].pixels, &mut tail[0].pixels)
    };

    for line in 0..visible_lines {
        let in_u_row = &in_u_buf[line * in_u_stride..line * in_u_stride + visible_bytes];
        let in_v_row = &in_v_buf[line * in_v_stride..line * in_v_stride + visible_bytes];
        let out_u_row = &mut out_u_slice[line * out_u_stride..line * out_u_stride + visible_bytes];
        let out_v_row = &mut out_v_slice[line * out_v_stride..line * out_v_stride + visible_bytes];

        let mut in_u_chunks = in_u_row.chunks_exact(16);
        let mut in_v_chunks = in_v_row.chunks_exact(16);
        let mut out_u_chunks = out_u_row.chunks_exact_mut(16);
        let mut out_v_chunks = out_v_row.chunks_exact_mut(16);

        for (((iu, iv), ou), ov) in (&mut in_u_chunks)
            .zip(&mut in_v_chunks)
            .zip(&mut out_u_chunks)
            .zip(&mut out_v_chunks)
        {
            for k in 0..8 {
                let b = k * 2;
                let u_in = u16::from_ne_bytes([iu[b], iu[b + 1]]);
                let v_in = u16::from_ne_bytes([iv[b], iv[b + 1]]);
                let (u_out, v_out) = transform_uv_u16(u_in, v_in, params, bpp, clip);
                let ub = u_out.to_ne_bytes();
                let vb = v_out.to_ne_bytes();
                ou[b] = ub[0];
                ou[b + 1] = ub[1];
                ov[b] = vb[0];
                ov[b + 1] = vb[1];
            }
        }

        for (((iu, iv), ou), ov) in in_u_chunks
            .remainder()
            .chunks_exact(2)
            .zip(in_v_chunks.remainder().chunks_exact(2))
            .zip(out_u_chunks.into_remainder().chunks_exact_mut(2))
            .zip(out_v_chunks.into_remainder().chunks_exact_mut(2))
        {
            let u_in = u16::from_ne_bytes([iu[0], iu[1]]);
            let v_in = u16::from_ne_bytes([iv[0], iv[1]]);
            let (u_out, v_out) = transform_uv_u16(u_in, v_in, params, bpp, clip);
            let ub = u_out.to_ne_bytes();
            let vb = v_out.to_ne_bytes();
            ou[0] = ub[0];
            ou[1] = ub[1];
            ov[0] = vb[0];
            ov[1] = vb[1];
        }
    }

    Ok(())
}

fn packed_sat_hue_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    let offsets = get_packed_yuv_offsets(pic.format.chroma)?;

    if pic.planes.is_empty() || out_pic.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "packed picture must contain at least one plane".to_owned(),
        ));
    }

    let in_plane = &pic.planes[0];
    let out_plane = &mut out_pic.planes[0];

    let visible_lines = in_plane.visible_lines;
    let visible_pitch = in_plane.visible_pitch;
    if visible_lines == 0 || visible_pitch == 0 {
        return Ok(());
    }

    let max_uv_offset = offsets.u_offset.max(offsets.v_offset);
    let macropixels = visible_pitch / 4;
    let required_bytes = if macropixels == 0 {
        0
    } else {
        (macropixels - 1) * 4 + max_uv_offset + 1
    };
    if required_bytes == 0 {
        return Ok(());
    }

    validate_plane_span(in_plane, visible_lines, required_bytes, "src packed")?;
    validate_plane_span(out_plane, visible_lines, required_bytes, "dst packed")?;

    let in_pitch = in_plane.pitch;
    let out_pitch = out_plane.pitch;
    let row_bytes = macropixels * 4;

    for line in 0..visible_lines {
        let in_row = &in_plane.pixels[line * in_pitch..line * in_pitch + row_bytes];
        let out_row = &mut out_plane.pixels[line * out_pitch..line * out_pitch + row_bytes];

        let mut in_chunks = in_row.chunks_exact(32);
        let mut out_chunks = out_row.chunks_exact_mut(32);

        for (ic, oc) in (&mut in_chunks).zip(&mut out_chunks) {
            for k in 0..8 {
                let base = k * 4;
                let (u_val, v_val) = transform_uv_u8(
                    ic[base + offsets.u_offset],
                    ic[base + offsets.v_offset],
                    params,
                    clip,
                );
                oc[base + offsets.u_offset] = u_val;
                oc[base + offsets.v_offset] = v_val;
            }
        }

        for (ic, oc) in in_chunks
            .remainder()
            .chunks_exact(4)
            .zip(out_chunks.into_remainder().chunks_exact_mut(4))
        {
            let (u_val, v_val) =
                transform_uv_u8(ic[offsets.u_offset], ic[offsets.v_offset], params, clip);
            oc[offsets.u_offset] = u_val;
            oc[offsets.v_offset] = v_val;
        }
    }

    Ok(())
}

/// Hue/saturation adjustment for 8-bit planar YUV formats with clipping (`i_sat > 256`).
///
/// Port of `planar_sat_hue_clip_C`.
pub fn planar_sat_hue_clip_c(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, true)
}

/// Hue/saturation adjustment for 8-bit planar YUV formats without clipping (`i_sat <= 256`).
///
/// Port of `planar_sat_hue_C`.
pub fn planar_sat_hue_c(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, false)
}

/// Hue/saturation adjustment for 9-bit / 10-bit planar YUV formats with clipping.
///
/// Port of `planar_sat_hue_clip_C_16`.
pub fn planar_sat_hue_clip_c_16(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, true)
}

/// Hue/saturation adjustment for 9-bit / 10-bit planar YUV formats without clipping.
///
/// Port of `planar_sat_hue_C_16`.
pub fn planar_sat_hue_c_16(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, false)
}

/// Hue/saturation adjustment for packed 4:2:2 YUV formats with clipping (`i_sat > 256`).
///
/// Port of `packed_sat_hue_clip_C`.
pub fn packed_sat_hue_clip_c(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, true)
}

/// Hue/saturation adjustment for packed 4:2:2 YUV formats without clipping (`i_sat <= 256`).
///
/// Port of `packed_sat_hue_C`.
pub fn packed_sat_hue_c(
    pic: &Picture,
    out_pic: &mut Picture,
    sin: i32,
    cos: i32,
    sat: i32,
    x: i32,
    y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(pic, out_pic, SatHueParams { sin, cos, sat, x, y }, false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_planar_pic(chroma: VlcFourcc, lines: usize, pitch: usize, vis_pitch: usize) -> Picture {
        Picture {
            format: VideoFormat {
                chroma,
                width: vis_pitch as u32,
                height: lines as u32,
            },
            planes: vec![
                Plane::new(lines, pitch, lines, vis_pitch),
                Plane::new(lines, pitch, lines, vis_pitch),
                Plane::new(lines, pitch, lines, vis_pitch),
            ],
        }
    }

    #[test]
    fn constants_and_clipping_match_vlc() {
        assert_eq!(i_range(8), 256);
        assert_eq!(i_max(8), 255);
        assert_eq!(i_mid(8), 128);
        assert_eq!(i_range(10), 1024);
        assert_eq!(i_max(10), 1023);
        assert_eq!(i_mid(10), 512);

        assert_eq!(clip_uint8_vlc(-42), 0);
        assert_eq!(clip_uint8_vlc(0), 0);
        assert_eq!(clip_uint8_vlc(128), 128);
        assert_eq!(clip_uint8_vlc(255), 255);
        assert_eq!(clip_uint8_vlc(999), 255);

        assert_eq!(vlc_clip(-5, 0, 1023), 0);
        assert_eq!(vlc_clip(512, 0, 1023), 512);
        assert_eq!(vlc_clip(2000, 0, 1023), 1023);
    }

    #[test]
    fn planar_8bit_identity_zero_sat_and_clip() {
        let mut src = make_planar_pic(VLC_CODEC_I420, 2, 12, 10);
        let mut dst = make_planar_pic(VLC_CODEC_I420, 2, 12, 10);

        for row in 0..2 {
            for col in 0..10 {
                let idx = row * 12 + col;
                src.planes[U_PLANE].pixels[idx] = (20 + row * 30 + col * 17) as u8;
                src.planes[V_PLANE].pixels[idx] = (200 - row * 25 - col * 11) as u8;
            }
        }

        // Identity: hue = 0 (sin=0, cos=256), sat = 256, x = 32768, y = 32768.
        planar_sat_hue_c(&src, &mut dst, 0, 256, 256, 32768, 32768).unwrap();
        for row in 0..2 {
            for col in 0..10 {
                let idx = row * 12 + col;
                assert_eq!(dst.planes[U_PLANE].pixels[idx], src.planes[U_PLANE].pixels[idx]);
                assert_eq!(dst.planes[V_PLANE].pixels[idx], src.planes[V_PLANE].pixels[idx]);
            }
        }

        // Zero saturation collapses all chroma to neutral 128.
        planar_sat_hue_c(&src, &mut dst, 0, 256, 0, 32768, 32768).unwrap();
        for row in 0..2 {
            for col in 0..10 {
                let idx = row * 12 + col;
                assert_eq!(dst.planes[U_PLANE].pixels[idx], 128);
                assert_eq!(dst.planes[V_PLANE].pixels[idx], 128);
            }
        }

        // High saturation clips to [0, 255].
        planar_sat_hue_clip_c(&src, &mut dst, 0, 256, 1024, 32768, 32768).unwrap();
        assert_eq!(dst.planes[U_PLANE].pixels[0], 0);
        assert_eq!(dst.planes[V_PLANE].pixels[0], 255);
    }

    #[test]
    fn planar_16bit_10bit_and_9bit_identity_and_clip() {
        let mut src = make_planar_pic(VLC_CODEC_I420_10L, 1, 20, 18);
        let mut dst = make_planar_pic(VLC_CODEC_I420_10L, 1, 20, 18);

        for col in 0..9 {
            let u_val = (100 + col * 90) as u16;
            let v_val = (900 - col * 80) as u16;
            let ub = u_val.to_ne_bytes();
            let vb = v_val.to_ne_bytes();
            src.planes[U_PLANE].pixels[col * 2..col * 2 + 2].copy_from_slice(&ub);
            src.planes[V_PLANE].pixels[col * 2..col * 2 + 2].copy_from_slice(&vb);
        }

        // 10-bit identity: sin=0, cos=1024, sat=1024, x=524288, y=524288.
        planar_sat_hue_c_16(&src, &mut dst, 0, 1024, 1024, 524_288, 524_288).unwrap();
        assert_eq!(
            &dst.planes[U_PLANE].pixels[..18],
            &src.planes[U_PLANE].pixels[..18]
        );
        assert_eq!(
            &dst.planes[V_PLANE].pixels[..18],
            &src.planes[V_PLANE].pixels[..18]
        );

        // 9-bit clipping clamps to [0, 511].
        src.format.chroma = VLC_CODEC_I444_9L;
        planar_sat_hue_clip_c_16(&src, &mut dst, 0, 512, 2048, 131_072, 131_072).unwrap();
        let clipped_u = u16::from_ne_bytes([dst.planes[U_PLANE].pixels[0], dst.planes[U_PLANE].pixels[1]]);
        let clipped_v = u16::from_ne_bytes([dst.planes[V_PLANE].pixels[0], dst.planes[V_PLANE].pixels[1]]);
        assert_eq!(clipped_u, 0);
        assert_eq!(clipped_v, 511);

        // Unsupported chroma returns error cleanly.
        src.format.chroma = VLC_CODEC_I420;
        assert!(planar_sat_hue_c_16(&src, &mut dst, 0, 1024, 1024, 524_288, 524_288).is_err());
    }

    #[test]
    fn packed_yuv_offsets_hue_rotation_and_luma_preservation() {
        let uyvy = get_packed_yuv_offsets(VLC_CODEC_UYVY).unwrap();
        assert_eq!(
            uyvy,
            PackedYuvOffsets {
                y_offset: 1,
                u_offset: 0,
                v_offset: 2
            }
        );
        assert!(get_packed_yuv_offsets(VLC_CODEC_I420).is_err());

        // 9 macropixels (36 bytes visible, 40 bytes pitch) to exercise 8-at-a-time + tail.
        let mut src = Picture {
            format: VideoFormat {
                chroma: VLC_CODEC_YUYV,
                width: 18,
                height: 1,
            },
            planes: vec![Plane::new(1, 40, 1, 36)],
        };
        let mut dst = src.clone();

        for m in 0..9 {
            let base = m * 4;
            src.planes[0].pixels[base] = (16 + m * 10) as u8; // Y0
            src.planes[0].pixels[base + 1] = 200; // U
            src.planes[0].pixels[base + 2] = (20 + m * 10) as u8; // Y1
            src.planes[0].pixels[base + 3] = 128; // V
            // Pre-populate Y in dst with different values to verify packed_sat_hue_c preserves Y.
            dst.planes[0].pixels[base] = 77;
            dst.planes[0].pixels[base + 2] = 88;
        }

        // 90-degree hue rotation: sin = 256, cos = 0, sat = 256,
        // x = (0 + 256) * 128 = 32768, y = (0 - 256) * 128 = -32768.
        packed_sat_hue_clip_c(&src, &mut dst, 256, 0, 256, 32768, -32768).unwrap();
        for m in 0..9 {
            let base = m * 4;
            assert_eq!(dst.planes[0].pixels[base], 77);
            assert_eq!(dst.planes[0].pixels[base + 2], 88);
            assert_eq!(dst.planes[0].pixels[base + 1], 128);
            assert_eq!(dst.planes[0].pixels[base + 3], 56);
        }
    }
}
