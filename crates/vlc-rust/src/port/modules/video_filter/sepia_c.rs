//! Pure-Rust port of `modules/video_filter/sepia.c` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/sepia.c`
//! - Copyright (C) 2010 VLC authors and VideoLAN
//! - Author: Branko Kokanovic <branko.kokanovic@gmail.com>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later compatible with MediaStrike's pure-Rust VLC port.
//!
//! Applies a warm sepia tone to planar I420, packed YUV 4:2:2 (UYVY, VYUY,
//! YUYV, YVYU), and packed RGB24/RGB32 video frames with runtime atomic
//! intensity control (`sepia-intensity`, range `0..=255`, default `120`).

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Configuration prefix for the sepia module (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "sepia-";

/// Full VLC config option name for intensity (`CFG_PREFIX "intensity"`).
pub const SEPIA_INTENSITY_OPTION: &str = "sepia-intensity";

/// Short option names accepted by `config_ChainParse` (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["intensity"];

/// Default sepia intensity (`120`).
pub const SEPIA_INTENSITY_DEFAULT: i32 = 120;

/// Minimum allowed sepia intensity (`0`).
pub const SEPIA_INTENSITY_MIN: i32 = 0;

/// Maximum allowed sepia intensity (`255`).
pub const SEPIA_INTENSITY_MAX: i32 = 255;

/// Module descriptor metadata matching `vlc_module_begin()` in `sepia.c`.
pub const SEPIA_DESCRIPTION: &str = "Sepia video filter";
pub const SEPIA_SHORTNAME: &str = "Sepia";
pub const SEPIA_HELP: &str = "Gives video a warmer tone by applying sepia effect";
pub const SEPIA_INTENSITY_TEXT: &str = "Sepia intensity";

/// Plane indices for planar YUV frames (`Y_PLANE`, `U_PLANE`, `V_PLANE`).
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;

/// Chroma FourCC constants from `vlc_fourcc.h` supported by `sepia.c`.
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Sepia pixel-processing backend selected for a chroma format.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SepiaMode {
    PlanarI420,
    PackedYuv,
    Rv,
}

/// Entry in the supported chroma dispatch table (`p_sepia_cfg[]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SepiaChromaEntry {
    pub chroma: VlcFourcc,
    pub mode: SepiaMode,
}

/// Supported input chromas and their sepia kernels (`p_sepia_cfg[]`).
pub const SEPIA_CFG: &[SepiaChromaEntry] = &[
    SepiaChromaEntry { chroma: VLC_CODEC_I420, mode: SepiaMode::PlanarI420 },
    SepiaChromaEntry { chroma: VLC_CODEC_RGB24, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_BGR24, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_BGRA, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_RGBA, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_ARGB, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_ABGR, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_BGRX, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_RGBX, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_XRGB, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_XBGR, mode: SepiaMode::Rv },
    SepiaChromaEntry { chroma: VLC_CODEC_UYVY, mode: SepiaMode::PackedYuv },
    SepiaChromaEntry { chroma: VLC_CODEC_VYUY, mode: SepiaMode::PackedYuv },
    SepiaChromaEntry { chroma: VLC_CODEC_YUYV, mode: SepiaMode::PackedYuv },
    SepiaChromaEntry { chroma: VLC_CODEC_YVYU, mode: SepiaMode::PackedYuv },
];

/// A single image plane (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a new zeroed plane with the given stride and visible dimensions.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> Self {
        Self {
            pixels: vec![0; pitch.saturating_mul(visible_lines)],
            pitch,
            visible_pitch,
            visible_lines,
        }
    }
}

/// Video picture buffer (`picture_t`) holding a chroma FourCC and its planes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a planar I420 picture for the given even dimensions.
    pub fn new_i420(width: usize, height: usize) -> Self {
        let uv_width = width / 2;
        let uv_height = height / 2;
        Self {
            chroma: VLC_CODEC_I420,
            planes: vec![
                Plane::new(width, width, height),
                Plane::new(uv_width, uv_width, uv_height),
                Plane::new(uv_width, uv_width, uv_height),
            ],
        }
    }

    /// Creates a single-plane packed picture (packed YUV 4:2:2, RGB24, or RV32).
    pub fn new_packed(chroma: VlcFourcc, width: usize, height: usize, bpp: usize) -> Self {
        let visible_pitch = width.saturating_mul(bpp);
        Self {
            chroma,
            planes: vec![Plane::new(visible_pitch, visible_pitch, height)],
        }
    }
}

/// Filter instance state mirroring `filter_sys_t` in `sepia.c`.
#[derive(Debug)]
pub struct SepiaFilter {
    chroma: VlcFourcc,
    mode: SepiaMode,
    intensity: AtomicI32,
}

impl SepiaFilter {
    /// Allocates and initializes a sepia filter for `chroma` (`Create`).
    ///
    /// Returns `VlcError::Generic` for unsupported chromas, matching `VLC_EGENERIC`.
    pub fn create(chroma: VlcFourcc, intensity: Option<i32>) -> VlcResult<Self> {
        let mode = lookup_sepia_mode(chroma).ok_or_else(|| {
            VlcError::Generic(format!("Unsupported input chroma ({chroma})"))
        })?;
        let initial = intensity
            .unwrap_or(SEPIA_INTENSITY_DEFAULT)
            .clamp(SEPIA_INTENSITY_MIN, SEPIA_INTENSITY_MAX);
        Ok(Self {
            chroma,
            mode,
            intensity: AtomicI32::new(initial),
        })
    }

    /// Returns the configured input chroma.
    pub fn chroma(&self) -> VlcFourcc {
        self.chroma
    }

    /// Returns the selected sepia processing mode.
    pub fn mode(&self) -> SepiaMode {
        self.mode
    }

    /// Atomically loads the current sepia intensity.
    pub fn intensity(&self) -> i32 {
        self.intensity.load(Ordering::SeqCst)
    }

    /// Atomically updates the sepia intensity, clamped to `0..=255`.
    pub fn set_intensity(&self, intensity: i32) {
        let clamped = intensity.clamp(SEPIA_INTENSITY_MIN, SEPIA_INTENSITY_MAX);
        self.intensity.store(clamped, Ordering::SeqCst);
    }

    /// Handles runtime variable updates (`FilterCallback`).
    pub fn filter_callback(&self, var_name: &str, new_val: &VlcValue) -> VlcResult<()> {
        if var_name != SEPIA_INTENSITY_OPTION && var_name != "intensity" {
            return Err(VlcError::NoVar);
        }
        match new_val {
            VlcValue::Int(v) => {
                let clamped = (*v).clamp(SEPIA_INTENSITY_MIN as i64, SEPIA_INTENSITY_MAX as i64) as i32;
                self.intensity.store(clamped, Ordering::SeqCst);
                Ok(())
            }
            _ => Err(VlcError::BadVar),
        }
    }

    /// Applies the sepia effect from `src` into `dst` (`Filter`).
    pub fn filter(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        if src.chroma != self.chroma {
            return Err(VlcError::InvalidArg(format!(
                "source chroma {} does not match filter chroma {}",
                src.chroma, self.chroma
            )));
        }
        if dst.chroma != self.chroma {
            return Err(VlcError::InvalidArg(format!(
                "destination chroma {} does not match filter chroma {}",
                dst.chroma, self.chroma
            )));
        }
        let intensity = self.intensity.load(Ordering::SeqCst);
        match self.mode {
            SepiaMode::PlanarI420 => planar_i420_sepia(src, dst, intensity),
            SepiaMode::PackedYuv => packed_yuv_sepia(src, dst, intensity),
            SepiaMode::Rv => rv_sepia(src, dst, intensity),
        }
    }
}

/// Looks up the sepia kernel mode for a given chroma FourCC.
pub fn lookup_sepia_mode(chroma: VlcFourcc) -> Option<SepiaMode> {
    SEPIA_CFG
        .iter()
        .find(|entry| entry.chroma == chroma)
        .map(|entry| entry.mode)
}

/// Clamps an `i32` into `[0, 255]` (`vlc_uint8` from `filter_picture.h`).
#[inline]
pub const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Returns `(y_offset, u_offset, v_offset)` within a 4-byte packed YUV 4:2:2 macropixel
/// (`GetPackedYuvOffsets` from `filter_picture.h`).
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<(usize, usize, usize)> {
    if chroma == VLC_CODEC_UYVY {
        Ok((1, 0, 2))
    } else if chroma == VLC_CODEC_VYUY {
        Ok((1, 2, 0))
    } else if chroma == VLC_CODEC_YUYV {
        Ok((0, 1, 3))
    } else if chroma == VLC_CODEC_YVYU {
        Ok((0, 3, 1))
    } else {
        Err(VlcError::Generic(format!("Unsupported packed YUV chroma: {chroma}")))
    }
}

/// Returns `(r_index, g_index, b_index, a_index)` for packed RGB chromas
/// (`GetPackedRgbIndexes` from `filter_picture.h`).
pub fn get_packed_rgb_indexes(
    chroma: VlcFourcc,
) -> VlcResult<(usize, usize, usize, Option<usize>)> {
    if chroma == VLC_CODEC_RGBA {
        Ok((0, 1, 2, Some(3)))
    } else if chroma == VLC_CODEC_ARGB {
        Ok((1, 2, 3, Some(0)))
    } else if chroma == VLC_CODEC_BGRA {
        Ok((2, 1, 0, Some(3)))
    } else if chroma == VLC_CODEC_ABGR {
        Ok((3, 2, 1, Some(0)))
    } else if chroma == VLC_CODEC_RGBX || chroma == VLC_CODEC_RGB24 {
        Ok((0, 1, 2, None))
    } else if chroma == VLC_CODEC_XRGB {
        Ok((1, 2, 3, None))
    } else if chroma == VLC_CODEC_BGRX || chroma == VLC_CODEC_BGR24 {
        Ok((2, 1, 0, None))
    } else if chroma == VLC_CODEC_XBGR {
        Ok((3, 2, 1, None))
    } else {
        Err(VlcError::Generic(format!("Unsupported packed RGB chroma: {chroma}")))
    }
}

/// Applies sepia to a planar I420 frame (`PlanarI420Sepia`).
///
/// Mirrors the scalar algorithm in `sepia.c` (and produces identical output to
/// `PlanarI420SepiaSSE`): iterates over 2x2 pixel blocks, computing
/// `y = y - (y >> 2) + (intensity >> 2)`, `u = 128 - intensity / 6`, and
/// `v = 128 + intensity / 14`.
pub fn planar_i420_sepia(src: &Picture, dst: &mut Picture, intensity: i32) -> VlcResult<()> {
    if src.planes.len() < 3 || dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "planar I420 pictures require at least 3 planes".to_owned(),
        ));
    }

    let filling_const_8u = vlc_uint8(128 - intensity / 6);
    let filling_const_8v = vlc_uint8(128 + intensity / 14);
    let intensity_quarter = intensity >> 2;

    let src_y = &src.planes[Y_PLANE];
    let (dst_y, rest_planes) = dst.planes.split_at_mut(1);
    let dst_y = &mut dst_y[0];
    let (dst_u, dst_v) = rest_planes.split_at_mut(1);
    let dst_u = &mut dst_u[0];
    let dst_v = &mut dst_v[0];

    let y_limit = src_y
        .visible_lines
        .min(dst_y.visible_lines)
        .saturating_sub(1);
    let x_limit = src_y
        .visible_pitch
        .min(dst_y.visible_pitch)
        .saturating_sub(1);

    for y in (0..y_limit).step_by(2) {
        let sy1 = y * src_y.pitch;
        let sy2 = (y + 1) * src_y.pitch;
        let dy1 = y * dst_y.pitch;
        let dy2 = (y + 1) * dst_y.pitch;
        let du = (y / 2) * dst_u.pitch;
        let dv = (y / 2) * dst_v.pitch;

        for x in (0..x_limit).step_by(2) {
            let s10 = *src_y.pixels.get(sy1 + x).ok_or_else(|| {
                VlcError::InvalidArg("I420 source Y plane out of bounds".to_owned())
            })?;
            let s11 = *src_y.pixels.get(sy1 + x + 1).ok_or_else(|| {
                VlcError::InvalidArg("I420 source Y plane out of bounds".to_owned())
            })?;
            let s20 = *src_y.pixels.get(sy2 + x).ok_or_else(|| {
                VlcError::InvalidArg("I420 source Y plane out of bounds".to_owned())
            })?;
            let s21 = *src_y.pixels.get(sy2 + x + 1).ok_or_else(|| {
                VlcError::InvalidArg("I420 source Y plane out of bounds".to_owned())
            })?;

            *dst_y.pixels.get_mut(dy1 + x).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination Y plane out of bounds".to_owned())
            })? = vlc_uint8((s10 as i32) - ((s10 as i32) >> 2) + intensity_quarter);
            *dst_y.pixels.get_mut(dy1 + x + 1).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination Y plane out of bounds".to_owned())
            })? = vlc_uint8((s11 as i32) - ((s11 as i32) >> 2) + intensity_quarter);
            *dst_y.pixels.get_mut(dy2 + x).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination Y plane out of bounds".to_owned())
            })? = vlc_uint8((s20 as i32) - ((s20 as i32) >> 2) + intensity_quarter);
            *dst_y.pixels.get_mut(dy2 + x + 1).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination Y plane out of bounds".to_owned())
            })? = vlc_uint8((s21 as i32) - ((s21 as i32) >> 2) + intensity_quarter);

            let uv_idx = x / 2;
            *dst_u.pixels.get_mut(du + uv_idx).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination U plane out of bounds".to_owned())
            })? = filling_const_8u;
            *dst_v.pixels.get_mut(dv + uv_idx).ok_or_else(|| {
                VlcError::InvalidArg("I420 destination V plane out of bounds".to_owned())
            })? = filling_const_8v;
        }
    }

    Ok(())
}

/// Applies sepia to a packed YUV 4:2:2 frame (`PackedYUVSepia`).
///
/// Supports `UYVY`, `VYUY`, `YUYV`, and `YVYU`.
pub fn packed_yuv_sepia(src: &Picture, dst: &mut Picture, intensity: i32) -> VlcResult<()> {
    if src.planes.is_empty() || dst.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "packed YUV pictures require at least 1 plane".to_owned(),
        ));
    }

    let (y_index, u_index, v_index) = get_packed_yuv_offsets(dst.chroma)?;
    let filling_const_8u = vlc_uint8(128 - intensity / 6);
    let filling_const_8v = vlc_uint8(128 + intensity / 14);
    let intensity_quarter = intensity >> 2;

    let src_plane = &src.planes[0];
    let dst_plane = &mut dst.planes[0];
    let visible_lines = src_plane.visible_lines.min(dst_plane.visible_lines);
    let visible_pitch = src_plane.visible_pitch.min(dst_plane.visible_pitch);

    for line in 0..visible_lines {
        let src_row_start = line * src_plane.pitch;
        let dst_row_start = line * dst_plane.pitch;

        let mut x = 0;
        while x + 4 <= visible_pitch {
            let s_base = src_row_start + x;
            let d_base = dst_row_start + x;

            let y0 = *src_plane.pixels.get(s_base + y_index).ok_or_else(|| {
                VlcError::InvalidArg("packed YUV source plane out of bounds".to_owned())
            })?;
            let y1 = *src_plane.pixels.get(s_base + y_index + 2).ok_or_else(|| {
                VlcError::InvalidArg("packed YUV source plane out of bounds".to_owned())
            })?;

            *dst_plane.pixels.get_mut(d_base + y_index).ok_or_else(|| {
                VlcError::InvalidArg("packed YUV destination plane out of bounds".to_owned())
            })? = vlc_uint8((y0 as i32) - ((y0 as i32) >> 2) + intensity_quarter);
            *dst_plane
                .pixels
                .get_mut(d_base + y_index + 2)
                .ok_or_else(|| {
                    VlcError::InvalidArg("packed YUV destination plane out of bounds".to_owned())
                })? = vlc_uint8((y1 as i32) - ((y1 as i32) >> 2) + intensity_quarter);
            *dst_plane.pixels.get_mut(d_base + u_index).ok_or_else(|| {
                VlcError::InvalidArg("packed YUV destination plane out of bounds".to_owned())
            })? = filling_const_8u;
            *dst_plane.pixels.get_mut(d_base + v_index).ok_or_else(|| {
                VlcError::InvalidArg("packed YUV destination plane out of bounds".to_owned())
            })? = filling_const_8v;

            x += 4;
        }
    }

    Ok(())
}

/// Applies sepia to a packed RV24/RV32 frame (`RVSepia`).
///
/// Supports `RGB24`, `BGR24`, `BGRA`, `RGBA`, `ARGB`, `ABGR`, `BGRX`,
/// `RGBX`, `XRGB`, and `XBGR`.
pub fn rv_sepia(src: &Picture, dst: &mut Picture, intensity: i32) -> VlcResult<()> {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);

    #[inline]
    fn fix(x: f64) -> i32 {
        (x * ((1 << SCALEBITS) as f64) + 0.5) as i32
    }

    if src.planes.is_empty() || dst.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "packed RGB pictures require at least 1 plane".to_owned(),
        ));
    }

    let is_rv32 = src.chroma != VLC_CODEC_RGB24 && src.chroma != VLC_CODEC_BGR24;
    let stride = if is_rv32 { 4 } else { 3 };
    let (r_index, g_index, b_index, a_index) = get_packed_rgb_indexes(dst.chroma)?;
    let extra_index = if is_rv32 {
        Some(a_index.unwrap_or_else(|| 6 - (r_index + g_index + b_index)))
    } else {
        None
    };

    // Match upstream C fixed-point precomputation and uint8_t truncation.
    let r_intensity = ((fix(1.40200 * 255.0 / 224.0) * (intensity * 14) + ONE_HALF) >> SCALEBITS) as u8;
    let g_intensity = ((-fix(0.34414 * 255.0 / 224.0) * (-intensity / 6)
        - fix(0.71414 * 255.0 / 224.0) * (intensity * 14)
        + ONE_HALF)
        >> SCALEBITS) as u8;
    let b_intensity = ((fix(1.77200 * 255.0 / 224.0) * (-intensity / 6) + ONE_HALF) >> SCALEBITS) as u8;
    let fix_y = fix(255.0 / 219.0);
    let intensity_quarter = intensity >> 2;

    let src_plane = &src.planes[0];
    let dst_plane = &mut dst.planes[0];
    let visible_lines = src_plane.visible_lines.min(dst_plane.visible_lines);
    let visible_pitch = src_plane.visible_pitch.min(dst_plane.visible_pitch);

    for line in 0..visible_lines {
        let src_row_start = line * src_plane.pitch;
        let dst_row_start = line * dst_plane.pitch;

        let mut x = 0;
        while x + stride <= visible_pitch {
            let s_base = src_row_start + x;
            let d_base = dst_row_start + x;

            let r = *src_plane.pixels.get(s_base + r_index).ok_or_else(|| {
                VlcError::InvalidArg("RV source plane out of bounds".to_owned())
            })? as i32;
            let g = *src_plane.pixels.get(s_base + g_index).ok_or_else(|| {
                VlcError::InvalidArg("RV source plane out of bounds".to_owned())
            })? as i32;
            let b = *src_plane.pixels.get(s_base + b_index).ok_or_else(|| {
                VlcError::InvalidArg("RV source plane out of bounds".to_owned())
            })? as i32;

            let luma = ((66 * r + 129 * g + 25 * b + 128) >> 8) * fix_y;
            let i_y = (luma - (luma >> 2) + intensity_quarter) as u8;

            *dst_plane.pixels.get_mut(d_base + r_index).ok_or_else(|| {
                VlcError::InvalidArg("RV destination plane out of bounds".to_owned())
            })? = vlc_uint8(i_y as i32 + r_intensity as i32);
            *dst_plane.pixels.get_mut(d_base + g_index).ok_or_else(|| {
                VlcError::InvalidArg("RV destination plane out of bounds".to_owned())
            })? = vlc_uint8(i_y as i32 + g_intensity as i32);
            *dst_plane.pixels.get_mut(d_base + b_index).ok_or_else(|| {
                VlcError::InvalidArg("RV destination plane out of bounds".to_owned())
            })? = vlc_uint8(i_y as i32 + b_intensity as i32);

            if let Some(a_idx) = extra_index {
                let alpha = *src_plane.pixels.get(s_base + a_idx).ok_or_else(|| {
                    VlcError::InvalidArg("RV source alpha out of bounds".to_owned())
                })?;
                *dst_plane.pixels.get_mut(d_base + a_idx).ok_or_else(|| {
                    VlcError::InvalidArg("RV destination alpha out of bounds".to_owned())
                })? = alpha;
            }

            x += stride;
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_rejects_unsupported_chroma_and_updates_intensity_callback() {
        let unsupported = VlcFourcc::from_bytes(*b"NV12");
        assert!(matches!(
            SepiaFilter::create(unsupported, None),
            Err(VlcError::Generic(_))
        ));

        let filter = SepiaFilter::create(VLC_CODEC_I420, None).expect("I420 is supported");
        assert_eq!(filter.mode(), SepiaMode::PlanarI420);
        assert_eq!(filter.intensity(), SEPIA_INTENSITY_DEFAULT);

        filter
            .filter_callback(SEPIA_INTENSITY_OPTION, &VlcValue::Int(200))
            .expect("valid int callback");
        assert_eq!(filter.intensity(), 200);

        assert_eq!(
            filter.filter_callback("sepia-intensity", &VlcValue::Float(1.5)),
            Err(VlcError::BadVar)
        );
        assert_eq!(
            filter.filter_callback("unknown", &VlcValue::Int(10)),
            Err(VlcError::NoVar)
        );
    }

    #[test]
    fn planar_i420_sepia_computes_expected_yuv() {
        let filter = SepiaFilter::create(VLC_CODEC_I420, Some(120)).unwrap();
        let mut src = Picture::new_i420(4, 2);
        src.planes[Y_PLANE].pixels.copy_from_slice(&[
            100, 200, 80, 40, // line 0
            120, 160, 0, 255, // line 1
        ]);
        let mut dst = Picture::new_i420(4, 2);

        filter.filter(&src, &mut dst).unwrap();

        // y' = y - (y >> 2) + (120 >> 2) = y - (y >> 2) + 30
        assert_eq!(
            dst.planes[Y_PLANE].pixels,
            vec![105, 180, 90, 60, 120, 150, 30, 222]
        );
        // u = 128 - 120 / 6 = 108, v = 128 + 120 / 14 = 136
        assert_eq!(dst.planes[U_PLANE].pixels, vec![108, 108]);
        assert_eq!(dst.planes[V_PLANE].pixels, vec![136, 136]);
    }

    #[test]
    fn packed_yuv_sepia_respects_channel_offsets() {
        let filter = SepiaFilter::create(VLC_CODEC_UYVY, Some(84)).unwrap();
        assert_eq!(filter.mode(), SepiaMode::PackedYuv);

        let mut src = Picture::new_packed(VLC_CODEC_UYVY, 2, 1, 2);
        // UYVY: [U, Y0, V, Y1]
        src.planes[0].pixels.copy_from_slice(&[50, 80, 200, 160]);
        let mut dst = Picture::new_packed(VLC_CODEC_UYVY, 2, 1, 2);

        filter.filter(&src, &mut dst).unwrap();

        // intensity = 84 => intensity>>2 = 21; u = 128 - 14 = 114; v = 128 + 6 = 134
        // Y0: 80 - 20 + 21 = 81; Y1: 160 - 40 + 21 = 141
        assert_eq!(dst.planes[0].pixels, vec![114, 81, 134, 141]);
    }

    #[test]
    fn rv_sepia_preserves_alpha_and_handles_rgb24_and_rgba() {
        let filter_rgba = SepiaFilter::create(VLC_CODEC_RGBA, Some(120)).unwrap();
        assert_eq!(filter_rgba.mode(), SepiaMode::Rv);

        let mut src_rgba = Picture::new_packed(VLC_CODEC_RGBA, 1, 1, 4);
        src_rgba.planes[0].pixels.copy_from_slice(&[100, 150, 200, 77]);
        let mut dst_rgba = Picture::new_packed(VLC_CODEC_RGBA, 1, 1, 4);

        filter_rgba.filter(&src_rgba, &mut dst_rgba).unwrap();
        assert_eq!(dst_rgba.planes[0].pixels[3], 77);

        let filter_rgb24 = SepiaFilter::create(VLC_CODEC_RGB24, Some(120)).unwrap();
        let mut src_rgb24 = Picture::new_packed(VLC_CODEC_RGB24, 1, 1, 3);
        src_rgb24.planes[0].pixels.copy_from_slice(&[100, 150, 200]);
        let mut dst_rgb24 = Picture::new_packed(VLC_CODEC_RGB24, 1, 1, 3);

        filter_rgb24.filter(&src_rgb24, &mut dst_rgb24).unwrap();
        assert_eq!(&dst_rgba.planes[0].pixels[..3], &dst_rgb24.planes[0].pixels[..3]);
    }
}
