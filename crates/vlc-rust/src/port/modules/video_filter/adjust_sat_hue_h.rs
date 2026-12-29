//! Pure-Rust port of `modules/video_filter/adjust_sat_hue.h` from `videolan/vlc`.
//!
//! Upstream provenance:
//! - File: `modules/video_filter/adjust_sat_hue.h` (VideoLAN VLC)
//! - Copyright (C) 2011 VideoLAN
//! - Authors: Simon Latapie, Antoine Cellerier, Martin Briza
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).
//!
//! Declares and implements the safe pure-Rust hue/saturation processing routines
//! for 8-bit planar YUV, 9/10-bit planar YUV (16-bit container), and 8-bit packed
//! 4:2:2 YUV formats.

use crate::prelude::*;

/// Luma plane index (`Y_PLANE`).
pub const Y_PLANE: usize = 0;
/// Blue-difference chroma plane index (`U_PLANE`).
pub const U_PLANE: usize = 1;
/// Red-difference chroma plane index (`V_PLANE`).
pub const V_PLANE: usize = 2;

/// Unity saturation scale factor for 8-bit formats (`1 << 8`).
pub const SAT_UNIT_8BIT: i32 = 256;
/// Unity saturation scale factor for 9-bit formats (`1 << 9`).
pub const SAT_UNIT_9BIT: i32 = 512;
/// Unity saturation scale factor for 10-bit formats (`1 << 10`).
pub const SAT_UNIT_10BIT: i32 = 1024;

// Planar 8-bit YUV FourCCs
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

// Planar 9-bit YUV FourCCs (`CASE_PLANAR_YUV9`)
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");

// Planar 10-bit YUV FourCCs (`CASE_PLANAR_YUV10`)
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");

// Packed 4:2:2 YUV FourCCs (`GetPackedYuvOffsets`)
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Single image plane descriptor (`plane_t` equivalent for safe Rust).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Plane {
    /// Raw pixel buffer for this plane.
    pub pixels: Vec<u8>,
    /// Total byte stride between consecutive lines (`i_pitch`).
    pub pitch: usize,
    /// Visible byte width per line (`i_visible_pitch`).
    pub visible_pitch: usize,
    /// Number of visible lines (`i_visible_lines`).
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane buffer after validating stride geometry.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let len = pitch.checked_mul(visible_lines).ok_or_else(|| {
            VlcError::InvalidArg("plane byte size overflow".to_string())
        })?;
        Ok(Self {
            pixels: vec![0; len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Validates that the backing pixel slice covers `visible_lines` rows of `visible_pitch`.
    fn validate(&self, label: &str) -> VlcResult<()> {
        if self.visible_pitch > self.pitch {
            return Err(VlcError::InvalidArg(format!(
                "{label}: visible_pitch ({}) exceeds pitch ({})",
                self.visible_pitch, self.pitch
            )));
        }
        if self.visible_lines == 0 || self.visible_pitch == 0 {
            return Ok(());
        }
        let last_row_offset = (self.visible_lines - 1)
            .checked_mul(self.pitch)
            .and_then(|off| off.checked_add(self.visible_pitch))
            .ok_or_else(|| VlcError::InvalidArg(format!("{label}: plane geometry overflow")))?;
        if self.pixels.len() < last_row_offset {
            return Err(VlcError::InvalidArg(format!(
                "{label}: pixel buffer length ({}) smaller than required ({last_row_offset})",
                self.pixels.len()
            )));
        }
        Ok(())
    }
}

/// Picture buffer (`picture_t` equivalent for safe Rust).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Picture {
    /// Pixel format FourCC (`format.i_chroma`).
    pub chroma: VlcFourcc,
    /// Plane array (`Y_PLANE`, `U_PLANE`, `V_PLANE`, ...).
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Creates a new `Picture` from a chroma FourCC and its planes.
    pub fn new(chroma: VlcFourcc, planes: Vec<Plane>) -> Self {
        Self { chroma, planes }
    }
}

/// Fixed-point hue and saturation adjustment parameters.
///
/// Mirrors the uniform parameter tuple `(i_sin, i_cos, i_sat, i_x, i_y)`
/// documented in `adjust_sat_hue.h`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Default)]
pub struct SatHueParams {
    /// Fixed-point sine of hue rotation angle (`i_sin`).
    pub sin: i32,
    /// Fixed-point cosine of hue rotation angle (`i_cos`).
    pub cos: i32,
    /// Fixed-point saturation multiplier (`i_sat`).
    pub sat: i32,
    /// Precomputed U-axis chroma centering/offset term (`i_x`).
    pub x: i32,
    /// Precomputed V-axis chroma centering/offset term (`i_y`).
    pub y: i32,
}

impl SatHueParams {
    /// Constructs raw fixed-point parameters directly.
    pub const fn new(sin: i32, cos: i32, sat: i32, x: i32, y: i32) -> Self {
        Self {
            sin,
            cos,
            sat,
            x,
            y,
        }
    }

    /// Builds fixed-point parameters for a hue angle (degrees) and saturation
    /// multiplier (`1.0` = neutral) at `bpp` bits per component (`8`, `9`, or `10`).
    pub fn from_hue_sat(hue_deg: f64, saturation: f64, bpp: u8) -> VlcResult<Self> {
        if !(8..=10).contains(&bpp) {
            return Err(VlcError::InvalidArg(format!(
                "unsupported bit depth {bpp}; expected 8, 9, or 10"
            )));
        }
        if !hue_deg.is_finite() || !saturation.is_finite() {
            return Err(VlcError::InvalidArg(
                "hue_deg and saturation must be finite".to_string(),
            ));
        }
        let range = (1_i32 << bpp) as f64;
        let mid = 1_i32 << (bpp - 1);
        let rad = hue_deg.to_radians();
        let i_sin = (rad.sin() * range).round() as i32;
        let i_cos = (rad.cos() * range).round() as i32;
        let i_sat = (saturation * range).round() as i32;
        let i_x = mid * (i_cos + i_sin);
        let i_y = mid * (i_cos - i_sin);
        Ok(Self {
            sin: i_sin,
            cos: i_cos,
            sat: i_sat,
            x: i_x,
            y: i_y,
        })
    }
}

/// Unified function signature shared by all saturation/hue executive routines.
pub type SatHueFn = fn(&Picture, &mut Picture, i32, i32, i32, i32, i32) -> VlcResult<()>;

/// Enumeration of executive hue/saturation filter variants declared in `adjust_sat_hue.h`.
#[derive(Debug, Copy, Clone, PartialEq, Eq, Hash)]
pub enum SatHueVariant {
    /// Planar 8-bit format with clipping (`i_sat > 256`).
    PlanarClip8,
    /// Planar 8-bit format without clipping (`i_sat <= 256`).
    Planar8,
    /// Planar 9/10-bit format with clipping (`i_sat > {512, 1024}`).
    PlanarClip16,
    /// Planar 9/10-bit format without clipping (`i_sat <= {512, 1024}`).
    Planar16,
    /// Packed 4:2:2 8-bit format with clipping (`i_sat > 256`).
    PackedClip8,
    /// Packed 4:2:2 8-bit format without clipping (`i_sat <= 256`).
    Packed8,
}

impl SatHueVariant {
    /// Selects the appropriate kernel variant for `chroma` and `i_sat`.
    pub fn select(chroma: VlcFourcc, i_sat: i32) -> VlcResult<Self> {
        if is_planar_yuv_8(chroma) {
            Ok(if i_sat > SAT_UNIT_8BIT {
                Self::PlanarClip8
            } else {
                Self::Planar8
            })
        } else if let Some((bpp, _)) = planar_yuv_16_spec(chroma) {
            let threshold = 1_i32 << bpp;
            Ok(if i_sat > threshold {
                Self::PlanarClip16
            } else {
                Self::Planar16
            })
        } else if packed_yuv_uv_offsets(chroma).is_ok() {
            Ok(if i_sat > SAT_UNIT_8BIT {
                Self::PackedClip8
            } else {
                Self::Packed8
            })
        } else {
            Err(VlcError::Unsupported(format!(
                "unsupported chroma format {chroma} for sat/hue filter"
            )))
        }
    }

    /// Returns the function pointer corresponding to this variant.
    pub const fn as_fn(self) -> SatHueFn {
        match self {
            Self::PlanarClip8 => planar_sat_hue_clip_c,
            Self::Planar8 => planar_sat_hue_c,
            Self::PlanarClip16 => planar_sat_hue_clip_c_16,
            Self::Planar16 => planar_sat_hue_c_16,
            Self::PackedClip8 => packed_sat_hue_clip_c,
            Self::Packed8 => packed_sat_hue_c,
        }
    }

    /// Executes this kernel variant on `pic` into `outpic`.
    pub fn run(self, pic: &Picture, outpic: &mut Picture, params: SatHueParams) -> VlcResult<()> {
        (self.as_fn())(
            pic,
            outpic,
            params.sin,
            params.cos,
            params.sat,
            params.x,
            params.y,
        )
    }
}

/// Returns `true` for 8-bit planar YUV chromas (`CASE_PLANAR_YUV`).
pub const fn is_planar_yuv_8(chroma: VlcFourcc) -> bool {
    matches!(
        chroma,
        VLC_CODEC_I420
            | VLC_CODEC_YV12
            | VLC_CODEC_I411
            | VLC_CODEC_I410
            | VLC_CODEC_I422
            | VLC_CODEC_I444
            | VLC_CODEC_YUVA
    )
}

/// Returns `(bpp, is_big_endian)` for 9-bit and 10-bit planar YUV chromas.
pub const fn planar_yuv_16_spec(chroma: VlcFourcc) -> Option<(u8, bool)> {
    match chroma {
        VLC_CODEC_I420_10L | VLC_CODEC_I444_10L => Some((10, false)),
        VLC_CODEC_I420_10B | VLC_CODEC_I444_10B => Some((10, true)),
        VLC_CODEC_I420_9L | VLC_CODEC_I444_9L => Some((9, false)),
        VLC_CODEC_I420_9B | VLC_CODEC_I444_9B => Some((9, true)),
        _ => None,
    }
}

/// Returns `(u_offset, v_offset)` byte offsets within a 4-byte packed 4:2:2 macropixel.
pub fn packed_yuv_uv_offsets(chroma: VlcFourcc) -> VlcResult<(usize, usize)> {
    match chroma {
        VLC_CODEC_UYVY => Ok((0, 2)),
        VLC_CODEC_VYUY => Ok((2, 0)),
        VLC_CODEC_YUYV => Ok((1, 3)),
        VLC_CODEC_YVYU => Ok((3, 1)),
        _ => Err(VlcError::Unsupported(
            "unsupported packed YUV chroma format".to_string(),
        )),
    }
}

#[inline]
fn adjust_uv_sample(u: i32, v: i32, params: SatHueParams, bpp: u8, clip: bool) -> (i32, i32) {
    let mid = 1_i64 << (bpp - 1);
    let max = (1_i64 << bpp) - 1;
    let u64 = i64::from(u);
    let v64 = i64::from(v);
    let sin = i64::from(params.sin);
    let cos = i64::from(params.cos);
    let sat = i64::from(params.sat);
    let x = i64::from(params.x);
    let y = i64::from(params.y);

    let rot_u = ((u64 * cos + v64 * sin - x) + mid) >> bpp;
    let rot_v = ((v64 * cos - u64 * sin - y) + mid) >> bpp;

    let mut out_u = ((rot_u * sat + mid) >> bpp) + mid;
    let mut out_v = ((rot_v * sat + mid) >> bpp) + mid;

    if clip {
        out_u = out_u.clamp(0, max);
        out_v = out_v.clamp(0, max);
    }

    (out_u as i32, out_v as i32)
}

fn validate_planar_pair<'a>(
    pic: &'a Picture,
    outpic: &'a mut Picture,
) -> VlcResult<(&'a Plane, &'a Plane, &'a mut Plane, &'a mut Plane)> {
    if pic.planes.len() <= V_PLANE || outpic.planes.len() <= V_PLANE {
        return Err(VlcError::InvalidArg(
            "planar picture must contain at least Y, U, and V planes".to_string(),
        ));
    }

    let in_u = &pic.planes[U_PLANE];
    let in_v = &pic.planes[V_PLANE];
    in_u.validate("input U plane")?;
    in_v.validate("input V plane")?;

    let (out_u_slice, out_v_slice) = outpic.planes.split_at_mut(V_PLANE);
    let out_u = &mut out_u_slice[U_PLANE];
    let out_v = &mut out_v_slice[0];
    out_u.validate("output U plane")?;
    out_v.validate("output V plane")?;

    if in_u.visible_lines != in_v.visible_lines
        || in_u.visible_pitch != in_v.visible_pitch
        || out_u.visible_lines < in_u.visible_lines
        || out_u.visible_pitch < in_u.visible_pitch
        || out_v.visible_lines < in_u.visible_lines
        || out_v.visible_pitch < in_u.visible_pitch
    {
        return Err(VlcError::InvalidArg(
            "input and output U/V plane visible dimensions do not match".to_string(),
        ));
    }

    Ok((in_u, in_v, out_u, out_v))
}

fn planar_sat_hue_8_impl(
    pic: &Picture,
    outpic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    let (in_u, in_v, out_u, out_v) = validate_planar_pair(pic, outpic)?;
    let lines = in_u.visible_lines;
    let width = in_u.visible_pitch;

    for line in 0..lines {
        let in_u_row = &in_u.pixels[line * in_u.pitch..line * in_u.pitch + width];
        let in_v_row = &in_v.pixels[line * in_v.pitch..line * in_v.pitch + width];
        let out_u_row = &mut out_u.pixels[line * out_u.pitch..line * out_u.pitch + width];
        let out_v_row = &mut out_v.pixels[line * out_v.pitch..line * out_v.pitch + width];

        for col in 0..width {
            let (u, v) = adjust_uv_sample(
                i32::from(in_u_row[col]),
                i32::from(in_v_row[col]),
                params,
                8,
                clip,
            );
            out_u_row[col] = u as u8;
            out_v_row[col] = v as u8;
        }
    }

    Ok(())
}

fn planar_sat_hue_16_impl(
    pic: &Picture,
    outpic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    let (bpp, big_endian) = planar_yuv_16_spec(pic.chroma).ok_or_else(|| {
        VlcError::Unsupported(format!(
            "unsupported 16-bit planar chroma format {}",
            pic.chroma
        ))
    })?;

    let (in_u, in_v, out_u, out_v) = validate_planar_pair(pic, outpic)?;
    if in_u.visible_pitch % 2 != 0
        || in_u.pitch % 2 != 0
        || in_v.pitch % 2 != 0
        || out_u.pitch % 2 != 0
        || out_v.pitch % 2 != 0
    {
        return Err(VlcError::InvalidArg(
            "16-bit planar pitches must be even byte counts".to_string(),
        ));
    }

    let lines = in_u.visible_lines;
    let width_bytes = in_u.visible_pitch;

    for line in 0..lines {
        let in_u_row = &in_u.pixels[line * in_u.pitch..line * in_u.pitch + width_bytes];
        let in_v_row = &in_v.pixels[line * in_v.pitch..line * in_v.pitch + width_bytes];
        let out_u_row = &mut out_u.pixels[line * out_u.pitch..line * out_u.pitch + width_bytes];
        let out_v_row = &mut out_v.pixels[line * out_v.pitch..line * out_v.pitch + width_bytes];

        for byte_col in (0..width_bytes).step_by(2) {
            let u_in = if big_endian {
                u16::from_be_bytes([in_u_row[byte_col], in_u_row[byte_col + 1]])
            } else {
                u16::from_le_bytes([in_u_row[byte_col], in_u_row[byte_col + 1]])
            };
            let v_in = if big_endian {
                u16::from_be_bytes([in_v_row[byte_col], in_v_row[byte_col + 1]])
            } else {
                u16::from_le_bytes([in_v_row[byte_col], in_v_row[byte_col + 1]])
            };

            let (u_adj, v_adj) =
                adjust_uv_sample(i32::from(u_in), i32::from(v_in), params, bpp, clip);
            let u_bytes = if big_endian {
                (u_adj as u16).to_be_bytes()
            } else {
                (u_adj as u16).to_le_bytes()
            };
            let v_bytes = if big_endian {
                (v_adj as u16).to_be_bytes()
            } else {
                (v_adj as u16).to_le_bytes()
            };

            out_u_row[byte_col..byte_col + 2].copy_from_slice(&u_bytes);
            out_v_row[byte_col..byte_col + 2].copy_from_slice(&v_bytes);
        }
    }

    Ok(())
}

fn packed_sat_hue_impl(
    pic: &Picture,
    outpic: &mut Picture,
    params: SatHueParams,
    clip: bool,
) -> VlcResult<()> {
    let (u_offset, v_offset) = packed_yuv_uv_offsets(pic.chroma)?;

    let in_plane = pic.planes.first().ok_or_else(|| {
        VlcError::InvalidArg("packed picture missing primary plane".to_string())
    })?;
    let out_plane = outpic.planes.first_mut().ok_or_else(|| {
        VlcError::InvalidArg("packed output picture missing primary plane".to_string())
    })?;

    in_plane.validate("packed input plane")?;
    out_plane.validate("packed output plane")?;

    if out_plane.visible_lines < in_plane.visible_lines
        || out_plane.visible_pitch < in_plane.visible_pitch
    {
        return Err(VlcError::InvalidArg(
            "packed output plane smaller than input plane".to_string(),
        ));
    }
    if in_plane.visible_pitch % 4 != 0 {
        return Err(VlcError::InvalidArg(
            "packed 4:2:2 visible_pitch must be a multiple of 4 bytes".to_string(),
        ));
    }

    let lines = in_plane.visible_lines;
    let width = in_plane.visible_pitch;

    for line in 0..lines {
        let in_row = &in_plane.pixels[line * in_plane.pitch..line * in_plane.pitch + width];
        let out_row =
            &mut out_plane.pixels[line * out_plane.pitch..line * out_plane.pitch + width];

        for col in (0..width).step_by(4) {
            let (u, v) = adjust_uv_sample(
                i32::from(in_row[col + u_offset]),
                i32::from(in_row[col + v_offset]),
                params,
                8,
                clip,
            );
            out_row[col + u_offset] = u as u8;
            out_row[col + v_offset] = v as u8;
        }
    }

    Ok(())
}

/// Basic routine for 8-bit planar YUV formats when `i_sat > 256` (clips output).
pub fn planar_sat_hue_clip_c(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(pic, outpic, SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y), true)
}

/// Basic routine for 8-bit planar YUV formats when `i_sat <= 256` (no clipping).
pub fn planar_sat_hue_c(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(
        pic,
        outpic,
        SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y),
        false,
    )
}

/// Basic routine for `{9,10}`-bit planar YUV formats when `i_sat > {512,1024}` (clips output).
pub fn planar_sat_hue_clip_c_16(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(pic, outpic, SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y), true)
}

/// Basic routine for `{9,10}`-bit planar YUV formats when `i_sat <= {512,1024}` (no clipping).
pub fn planar_sat_hue_c_16(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(
        pic,
        outpic,
        SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y),
        false,
    )
}

/// Basic routine for packed 4:2:2 YUV formats when `i_sat > 256` (clips output).
pub fn packed_sat_hue_clip_c(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(pic, outpic, SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y), true)
}

/// Basic routine for packed 4:2:2 YUV formats when `i_sat <= 256` (no clipping).
pub fn packed_sat_hue_c(
    pic: &Picture,
    outpic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(
        pic,
        outpic,
        SatHueParams::new(i_sin, i_cos, i_sat, i_x, i_y),
        false,
    )
}

// Upstream C-name aliases for callers matching `adjust_sat_hue.h` verbatim.
#[allow(non_snake_case)]
pub use packed_sat_hue_c as packed_sat_hue_C;
#[allow(non_snake_case)]
pub use packed_sat_hue_clip_c as packed_sat_hue_clip_C;
#[allow(non_snake_case)]
pub use planar_sat_hue_c as planar_sat_hue_C;
#[allow(non_snake_case)]
pub use planar_sat_hue_c_16 as planar_sat_hue_C_16;
#[allow(non_snake_case)]
pub use planar_sat_hue_clip_c as planar_sat_hue_clip_C;
#[allow(non_snake_case)]
pub use planar_sat_hue_clip_c_16 as planar_sat_hue_clip_C_16;

#[cfg(test)]
mod tests {
    use super::*;

    fn make_planar_8(chroma: VlcFourcc, u_vals: &[u8], v_vals: &[u8]) -> Picture {
        let mut u_plane = Plane::new(u_vals.len() + 2, u_vals.len(), 1).unwrap();
        u_plane.pixels[..u_vals.len()].copy_from_slice(u_vals);
        let mut v_plane = Plane::new(v_vals.len() + 2, v_vals.len(), 1).unwrap();
        v_plane.pixels[..v_vals.len()].copy_from_slice(v_vals);
        let y_plane = Plane::new(u_vals.len() * 2, u_vals.len() * 2, 2).unwrap();
        Picture::new(chroma, vec![y_plane, u_plane, v_plane])
    }

    #[test]
    fn planar_8bit_identity_and_clipping() {
        let src = make_planar_8(VLC_CODEC_I420, &[64, 128, 220], &[32, 128, 240]);
        let mut dst = make_planar_8(VLC_CODEC_I420, &[0, 0, 0], &[0, 0, 0]);

        let id = SatHueParams::from_hue_sat(0.0, 1.0, 8).unwrap();
        assert_eq!(SatHueVariant::select(src.chroma, id.sat), Ok(SatHueVariant::Planar8));
        SatHueVariant::Planar8.run(&src, &mut dst, id).unwrap();
        assert_eq!(&dst.planes[U_PLANE].pixels[..3], &[64, 128, 220]);
        assert_eq!(&dst.planes[V_PLANE].pixels[..3], &[32, 128, 240]);

        // High saturation clips to [0, 255] while preserving neutral midpoint 128.
        let boost = SatHueParams::from_hue_sat(0.0, 4.0, 8).unwrap();
        assert_eq!(
            SatHueVariant::select(src.chroma, boost.sat),
            Ok(SatHueVariant::PlanarClip8)
        );
        SatHueVariant::PlanarClip8.run(&src, &mut dst, boost).unwrap();
        assert_eq!(&dst.planes[U_PLANE].pixels[..3], &[0, 128, 255]);
        assert_eq!(&dst.planes[V_PLANE].pixels[..3], &[0, 128, 255]);
    }

    #[test]
    fn planar_10bit_rotation_and_clipping() {
        let u_samples = [512_u16, 700, 100];
        let v_samples = [512_u16, 512, 900];
        let mut u_plane = Plane::new(6, 6, 1).unwrap();
        let mut v_plane = Plane::new(6, 6, 1).unwrap();
        for (i, (&u, &v)) in u_samples.iter().zip(v_samples.iter()).enumerate() {
            u_plane.pixels[i * 2..i * 2 + 2].copy_from_slice(&u.to_le_bytes());
            v_plane.pixels[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
        }
        let y_plane = Plane::new(12, 12, 2).unwrap();
        let src = Picture::new(VLC_CODEC_I420_10L, vec![y_plane.clone(), u_plane, v_plane]);
        let mut dst = Picture::new(
            VLC_CODEC_I420_10L,
            vec![
                y_plane,
                Plane::new(6, 6, 1).unwrap(),
                Plane::new(6, 6, 1).unwrap(),
            ],
        );

        let params = SatHueParams::from_hue_sat(90.0, 2.0, 10).unwrap();
        assert_eq!(
            SatHueVariant::select(src.chroma, params.sat),
            Ok(SatHueVariant::PlanarClip16)
        );
        planar_sat_hue_clip_c_16(
            &src, &mut dst, params.sin, params.cos, params.sat, params.x, params.y,
        )
        .unwrap();

        let read_u16 = |p: &Plane, idx: usize| -> u16 {
            u16::from_le_bytes([p.pixels[idx * 2], p.pixels[idx * 2 + 1]])
        };
        assert_eq!(read_u16(&dst.planes[U_PLANE], 0), 512);
        assert_eq!(read_u16(&dst.planes[V_PLANE], 0), 512);
        // +90 deg maps +U (700 -> +188) onto -V (512 - 2*188 = 136).
        assert_eq!(read_u16(&dst.planes[U_PLANE], 1), 512);
        assert_eq!(read_u16(&dst.planes[V_PLANE], 1), 136);
        // Extreme +V clipped at 10-bit max (1023) on U.
        assert_eq!(read_u16(&dst.planes[U_PLANE], 2), 1023);
        assert_eq!(read_u16(&dst.planes[V_PLANE], 2), 1023);
    }

    #[test]
    fn packed_yuv_preserves_luma_and_desaturates() {
        // YUY2 layout: [Y0, U, Y1, V]
        let mut in_plane = Plane::new(8, 8, 1).unwrap();
        in_plane.pixels.copy_from_slice(&[10, 200, 20, 40, 200, 60, 240, 220]);
        let src = Picture::new(VLC_CODEC_YUYV, vec![in_plane]);

        let mut out_plane = Plane::new(8, 8, 1).unwrap();
        out_plane.pixels.copy_from_slice(&[10, 0, 20, 0, 200, 0, 240, 0]);
        let mut dst = Picture::new(VLC_CODEC_YUYV, vec![out_plane]);

        let zero_sat = SatHueParams::from_hue_sat(0.0, 0.0, 8).unwrap();
        assert_eq!(
            SatHueVariant::select(src.chroma, zero_sat.sat),
            Ok(SatHueVariant::Packed8)
        );
        packed_sat_hue_c(
            &src, &mut dst, zero_sat.sin, zero_sat.cos, zero_sat.sat, zero_sat.x, zero_sat.y,
        )
        .unwrap();

        assert_eq!(dst.planes[0].pixels, vec![10, 128, 20, 128, 200, 128, 240, 128]);
    }

    #[test]
    fn rejects_unsupported_chroma_and_bad_geometry() {
        let unsupported = Picture::new(VlcFourcc::from_bytes(*b"RGBA"), vec![]);
        assert!(SatHueVariant::select(unsupported.chroma, 256).is_err());

        let mut bad_dst = Picture::new(VLC_CODEC_UYVY, vec![Plane::new(4, 4, 1).unwrap()]);
        let bad_src = Picture::new(
            VLC_CODEC_UYVY,
            vec![Plane {
                pixels: vec![0; 6],
                pitch: 6,
                visible_pitch: 6,
                visible_lines: 1,
            }],
        );
        assert!(packed_sat_hue_c(&bad_src, &mut bad_dst, 0, 256, 256, 32768, 32768).is_err());
    }
}
