//! Pure-Rust port of `videolan/vlc` `modules/video_filter/adjust.c`
//! (Contrast/Hue/Saturation/Brightness/Gamma video filter plugin).
//!
//! # Upstream Provenance
//! - File: `modules/video_filter/adjust.c` (plus its companion executive helpers
//!   from `modules/video_filter/adjust_sat_hue.c` and chroma layout helpers from
//!   `modules/video_filter/filter_picture.h` so this module is 100% self-contained)
//! - Copyright (C) 2000-2011 VLC authors and VideoLAN
//! - Authors: Simon Latapie, Antoine Cellerier, Martin Briza
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::atomic::{AtomicU32, Ordering};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module descriptor constants & option metadata
// ---------------------------------------------------------------------------

pub const CONT_TEXT: &str = "Image contrast (0-2)";
pub const CONT_LONGTEXT: &str = "Set the image contrast, between 0 and 2. Defaults to 1.";
pub const HUE_TEXT: &str = "Image hue (-180..180)";
pub const HUE_LONGTEXT: &str = "Set the image hue, between -180 and 180. Defaults to 0.";
pub const SAT_TEXT: &str = "Image saturation (0-3)";
pub const SAT_LONGTEXT: &str = "Set the image saturation, between 0 and 3. Defaults to 1.";
pub const LUM_TEXT: &str = "Image brightness (0-2)";
pub const LUM_LONGTEXT: &str = "Set the image brightness, between 0 and 2. Defaults to 1.";
pub const GAMMA_TEXT: &str = "Image gamma (0-10)";
pub const GAMMA_LONGTEXT: &str = "Set the image gamma, between 0.01 and 10. Defaults to 1.";

pub const MODULE_DESCRIPTION: &str = "Image properties filter";
pub const MODULE_SHORTNAME: &str = "Image adjust";
pub const MODULE_SHORTCUT: &str = "adjust";

pub const FILTER_OPTIONS: [&str; 5] = ["contrast", "brightness", "hue", "saturation", "gamma"];
pub const OBSOLETE_OPTIONS: [&str; 1] = ["brightness-threshold"];

/// Option range specification mirroring `add_float_with_range(...)` in `adjust.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AdjustOptionSpec {
    pub name: &'static str,
    pub default: f32,
    pub min: f32,
    pub max: f32,
    pub text: &'static str,
    pub longtext: &'static str,
    pub change_safe: bool,
}

pub const ADJUST_OPTION_SPECS: [AdjustOptionSpec; 5] = [
    AdjustOptionSpec {
        name: "contrast",
        default: 1.0,
        min: 0.0,
        max: 2.0,
        text: CONT_TEXT,
        longtext: CONT_LONGTEXT,
        change_safe: true,
    },
    AdjustOptionSpec {
        name: "brightness",
        default: 1.0,
        min: 0.0,
        max: 2.0,
        text: LUM_TEXT,
        longtext: LUM_LONGTEXT,
        change_safe: true,
    },
    AdjustOptionSpec {
        name: "hue",
        default: 0.0,
        min: -180.0,
        max: 180.0,
        text: HUE_TEXT,
        longtext: HUE_LONGTEXT,
        change_safe: true,
    },
    AdjustOptionSpec {
        name: "saturation",
        default: 1.0,
        min: 0.0,
        max: 3.0,
        text: SAT_TEXT,
        longtext: SAT_LONGTEXT,
        change_safe: true,
    },
    AdjustOptionSpec {
        name: "gamma",
        default: 1.0,
        min: 0.01,
        max: 10.0,
        text: GAMMA_TEXT,
        longtext: GAMMA_LONGTEXT,
        change_safe: true,
    },
];

// ---------------------------------------------------------------------------
// Chroma FourCC constants (from `include/vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");

pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

// ---------------------------------------------------------------------------
// Picture, Plane, and VideoFormat models (from `vlc_es.h` & `vlc_picture.h`)
// ---------------------------------------------------------------------------

/// Video frame format descriptor (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar: VlcRational,
}

impl VideoFormat {
    pub fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
        }
    }

    /// Mirrors `video_format_IsSameChroma`.
    pub fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma == other.chroma
    }
}

/// Description of a single planar graphic field (`plane_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub lines: usize,
    pub pitch: usize,
    pub pixel_pitch: usize,
    pub visible_lines: usize,
    pub visible_pitch: usize,
}

impl Plane {
    pub fn new(lines: usize, pitch: usize, pixel_pitch: usize) -> Self {
        Self {
            pixels: vec![0u8; lines.saturating_mul(pitch)],
            lines,
            pitch,
            pixel_pitch,
            visible_lines: lines,
            visible_pitch: pitch,
        }
    }

    /// Allocates an empty destination plane with identical geometry.
    pub fn allocate_like(&self) -> Self {
        Self {
            pixels: vec![0u8; self.pixels.len()],
            lines: self.lines,
            pitch: self.pitch,
            pixel_pitch: self.pixel_pitch,
            visible_lines: self.visible_lines,
            visible_pitch: self.visible_pitch,
        }
    }
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
    pub date: VlcTick,
    pub b_force: bool,
    pub b_still: bool,
    pub b_progressive: bool,
    pub b_top_field_first: bool,
    pub b_multiview_left_eye: bool,
    pub i_nb_fields: u32,
}

impl Picture {
    /// Allocates a picture with the given format and plane descriptors.
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self {
            format,
            planes,
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: true,
            b_top_field_first: false,
            b_multiview_left_eye: true,
            i_nb_fields: 2,
        }
    }

    /// Allocates a zeroed output picture matching `self`'s format and plane layout.
    pub fn allocate_like(&self) -> Self {
        Self {
            format: self.format.clone(),
            planes: self.planes.iter().map(Plane::allocate_like).collect(),
            date: VLC_TICK_INVALID,
            b_force: false,
            b_still: false,
            b_progressive: true,
            b_top_field_first: false,
            b_multiview_left_eye: true,
            i_nb_fields: 2,
        }
    }

    /// Copies dynamic/management picture properties (`picture_CopyProperties`).
    pub fn copy_properties(&mut self, src: &Self) {
        self.date = src.date;
        self.b_force = src.b_force;
        self.b_still = src.b_still;
        self.b_progressive = src.b_progressive;
        self.b_top_field_first = src.b_top_field_first;
        self.b_multiview_left_eye = src.b_multiview_left_eye;
        self.i_nb_fields = src.i_nb_fields;
    }
}

/// Mirrors `CopyInfoAndRelease(p_outpic, p_pic)` from `filter_picture.h`.
pub fn copy_info_and_release(mut out_pic: Picture, in_pic: Picture) -> Picture {
    out_pic.copy_properties(&in_pic);
    out_pic
}

// ---------------------------------------------------------------------------
// Low-level helpers (`VLC_CLIP`, `clip_uint8_vlc`, `GetPackedYuvOffsets`)
// ---------------------------------------------------------------------------

#[inline]
pub fn vlc_clip_i32(v: i32, min: i32, max: i32) -> i32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

#[inline]
pub fn clip_uint8_vlc(a: i32) -> u8 {
    if a < 0 {
        0
    } else if a > 255 {
        255
    } else {
        a as u8
    }
}

#[inline]
fn clip_f32_to_i32(v: f32, min: i32, max: i32) -> i32 {
    let min_f = min as f32;
    let max_f = max as f32;
    if v < min_f {
        min
    } else if v > max_f {
        max
    } else {
        v as i32
    }
}

/// Returns `(y_offset, u_offset, v_offset)` within each 4-byte packed 4:2:2 macropixel.
/// Mirrors `GetPackedYuvOffsets` in `filter_picture.h`.
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<(usize, usize, usize)> {
    match chroma {
        VLC_CODEC_UYVY => Ok((1, 0, 2)),
        VLC_CODEC_VYUY => Ok((1, 2, 0)),
        VLC_CODEC_YUYV => Ok((0, 1, 3)),
        VLC_CODEC_YVYU => Ok((0, 3, 1)),
        _ => Err(VlcError::Unsupported(format!(
            "Unsupported input chroma ({chroma})"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Atomic float & variable callback (`_Atomic float`, `FloatCallback`)
// ---------------------------------------------------------------------------

/// Lock-free atomic `f32` backed by `AtomicU32` (mirrors C11 `_Atomic float`).
#[derive(Debug)]
pub struct AtomicF32(AtomicU32);

impl AtomicF32 {
    pub fn new(val: f32) -> Self {
        Self(AtomicU32::new(val.to_bits()))
    }

    #[inline]
    pub fn load_relaxed(&self) -> f32 {
        f32::from_bits(self.0.load(Ordering::Relaxed))
    }

    #[inline]
    pub fn store_relaxed(&self, val: f32) {
        self.0.store(val.to_bits(), Ordering::Relaxed);
    }
}

/// Variable update callback mirroring `FloatCallback`.
pub fn float_callback(
    atom: &AtomicF32,
    _varname: &str,
    _oldval: &VlcValue,
    newval: &VlcValue,
) -> VlcResult<()> {
    match *newval {
        VlcValue::Float(v) => {
            atom.store_relaxed(v);
            Ok(())
        }
        _ => Err(VlcError::BadVar),
    }
}

// ---------------------------------------------------------------------------
// Saturation/Hue executive functions (from `adjust_sat_hue.c`)
// ---------------------------------------------------------------------------

pub type SatHueFn = fn(&Picture, &mut Picture, i32, i32, i32, i32, i32) -> VlcResult<()>;

#[inline]
fn validate_planar_uv(pic: &Picture, out_pic: &Picture) -> VlcResult<()> {
    if pic.planes.len() <= V_PLANE || out_pic.planes.len() <= V_PLANE {
        return Err(VlcError::InvalidArg(
            "Planar YUV picture requires at least 3 planes (Y, U, V)".into(),
        ));
    }
    Ok(())
}

#[inline]
fn planar_uv_step_8(
    u: u8,
    v: u8,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
    clip: bool,
) -> (u8, u8) {
    let iu = u as i32;
    let iv = v as i32;
    let u_val = (((((iu * i_cos + iv * i_sin - i_x) + 128) >> 8) * i_sat + 128) >> 8) + 128;
    let v_val = (((((iv * i_cos - iu * i_sin - i_y) + 128) >> 8) * i_sat + 128) >> 8) + 128;
    if clip {
        (clip_uint8_vlc(u_val), clip_uint8_vlc(v_val))
    } else {
        (u_val as u8, v_val as u8)
    }
}

#[inline]
fn planar_uv_step_bpp(
    u: u16,
    v: u16,
    bpp: u32,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
    clip: bool,
) -> (u16, u16) {
    let i_range = 1i32 << bpp;
    let i_max = i_range - 1;
    let i_mid = i_range >> 1;
    let iu = u as i32;
    let iv = v as i32;
    let u_val =
        (((((iu * i_cos + iv * i_sin - i_x) + i_mid) >> bpp) * i_sat + i_mid) >> bpp) + i_mid;
    let v_val =
        (((((iv * i_cos - iu * i_sin - i_y) + i_mid) >> bpp) * i_sat + i_mid) >> bpp) + i_mid;
    if clip {
        (
            vlc_clip_i32(u_val, 0, i_max) as u16,
            vlc_clip_i32(v_val, 0, i_max) as u16,
        )
    } else {
        (u_val as u16, v_val as u16)
    }
}

fn planar_sat_hue_8_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
    clip: bool,
) -> VlcResult<()> {
    validate_planar_uv(pic, out_pic)?;
    let in_u = &pic.planes[U_PLANE];
    let in_v = &pic.planes[V_PLANE];
    let (out_left, out_right) = out_pic.planes.split_at_mut(V_PLANE);
    let out_u = &mut out_left[U_PLANE];
    let out_v = &mut out_right[0];

    let vis_lines = in_u
        .visible_lines
        .min(in_v.visible_lines)
        .min(out_u.visible_lines)
        .min(out_v.visible_lines);
    let vis_pitch = in_u
        .visible_pitch
        .min(in_v.visible_pitch)
        .min(out_u.visible_pitch)
        .min(out_v.visible_pitch);

    for line in 0..vis_lines {
        let in_u_off = line * in_u.pitch;
        let in_v_off = line * in_v.pitch;
        let out_u_off = line * out_u.pitch;
        let out_v_off = line * out_v.pitch;

        let u_src = in_u
            .pixels
            .get(in_u_off..in_u_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("U plane input out of bounds".into()))?;
        let v_src = in_v
            .pixels
            .get(in_v_off..in_v_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("V plane input out of bounds".into()))?;
        let u_dst = out_u
            .pixels
            .get_mut(out_u_off..out_u_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("U plane output out of bounds".into()))?;
        let v_dst = out_v
            .pixels
            .get_mut(out_v_off..out_v_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("V plane output out of bounds".into()))?;

        for col in 0..vis_pitch {
            let (nu, nv) =
                planar_uv_step_8(u_src[col], v_src[col], i_sin, i_cos, i_sat, i_x, i_y, clip);
            u_dst[col] = nu;
            v_dst[col] = nv;
        }
    }
    Ok(())
}

fn planar_sat_hue_16_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
    clip: bool,
) -> VlcResult<()> {
    validate_planar_uv(pic, out_pic)?;
    let bpp = match pic.format.chroma {
        VLC_CODEC_I420_10L | VLC_CODEC_I420_10B | VLC_CODEC_I444_10L | VLC_CODEC_I444_10B => 10u32,
        VLC_CODEC_I420_9L | VLC_CODEC_I420_9B | VLC_CODEC_I444_9L | VLC_CODEC_I444_9B => 9u32,
        other => {
            return Err(VlcError::Unsupported(format!(
                "Unsupported 16-bit planar chroma ({other})"
            )));
        }
    };

    let in_u = &pic.planes[U_PLANE];
    let in_v = &pic.planes[V_PLANE];
    let (out_left, out_right) = out_pic.planes.split_at_mut(V_PLANE);
    let out_u = &mut out_left[U_PLANE];
    let out_v = &mut out_right[0];

    let vis_lines = in_u
        .visible_lines
        .min(in_v.visible_lines)
        .min(out_u.visible_lines)
        .min(out_v.visible_lines);
    let vis_bytes = in_u
        .visible_pitch
        .min(in_v.visible_pitch)
        .min(out_u.visible_pitch)
        .min(out_v.visible_pitch);
    let vis_samples = vis_bytes / 2;

    for line in 0..vis_lines {
        let in_u_off = line * in_u.pitch;
        let in_v_off = line * in_v.pitch;
        let out_u_off = line * out_u.pitch;
        let out_v_off = line * out_v.pitch;

        let u_src = in_u
            .pixels
            .get(in_u_off..in_u_off + vis_samples * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit U plane input out of bounds".into()))?;
        let v_src = in_v
            .pixels
            .get(in_v_off..in_v_off + vis_samples * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit V plane input out of bounds".into()))?;
        let u_dst = out_u
            .pixels
            .get_mut(out_u_off..out_u_off + vis_samples * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit U plane output out of bounds".into()))?;
        let v_dst = out_v
            .pixels
            .get_mut(out_v_off..out_v_off + vis_samples * 2)
            .ok_or_else(|| VlcError::InvalidArg("16-bit V plane output out of bounds".into()))?;

        for col in 0..vis_samples {
            let idx = col * 2;
            let u = u16::from_ne_bytes([u_src[idx], u_src[idx + 1]]);
            let v = u16::from_ne_bytes([v_src[idx], v_src[idx + 1]]);
            let (nu, nv) =
                planar_uv_step_bpp(u, v, bpp, i_sin, i_cos, i_sat, i_x, i_y, clip);
            let ub = nu.to_ne_bytes();
            let vb = nv.to_ne_bytes();
            u_dst[idx] = ub[0];
            u_dst[idx + 1] = ub[1];
            v_dst[idx] = vb[0];
            v_dst[idx + 1] = vb[1];
        }
    }
    Ok(())
}

fn packed_sat_hue_impl(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
    clip: bool,
) -> VlcResult<()> {
    if pic.planes.is_empty() || out_pic.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "Packed YUV picture requires at least 1 plane".into(),
        ));
    }
    let (_y_offset, u_offset, v_offset) = get_packed_yuv_offsets(pic.format.chroma)?;

    let in_plane = &pic.planes[0];
    let out_plane = &mut out_pic.planes[0];
    let vis_lines = in_plane.visible_lines.min(out_plane.visible_lines);
    let vis_pitch = in_plane.visible_pitch.min(out_plane.visible_pitch);

    for line in 0..vis_lines {
        let in_off = line * in_plane.pitch;
        let out_off = line * out_plane.pitch;
        let src = in_plane
            .pixels
            .get(in_off..in_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("Packed plane input out of bounds".into()))?;
        let dst = out_plane
            .pixels
            .get_mut(out_off..out_off + vis_pitch)
            .ok_or_else(|| VlcError::InvalidArg("Packed plane output out of bounds".into()))?;

        let mut base = 0usize;
        while base + 3 < vis_pitch {
            let u = src[base + u_offset];
            let v = src[base + v_offset];
            let (nu, nv) = planar_uv_step_8(u, v, i_sin, i_cos, i_sat, i_x, i_y, clip);
            dst[base + u_offset] = nu;
            dst[base + v_offset] = nv;
            base += 4;
        }
    }

    Ok(())
}

/// 8-bit planar U/V saturation & hue adjustment with clipping (`planar_sat_hue_clip_C`).
pub fn planar_sat_hue_clip_c(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, true)
}

/// 8-bit planar U/V saturation & hue adjustment without clipping (`planar_sat_hue_C`).
pub fn planar_sat_hue_c(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_8_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, false)
}

/// 9/10-bit planar U/V saturation & hue adjustment with clipping (`planar_sat_hue_clip_C_16`).
pub fn planar_sat_hue_clip_c_16(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, true)
}

/// 9/10-bit planar U/V saturation & hue adjustment without clipping (`planar_sat_hue_C_16`).
pub fn planar_sat_hue_c_16(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    planar_sat_hue_16_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, false)
}

/// Packed 4:2:2 U/V saturation & hue adjustment with clipping (`packed_sat_hue_clip_C`).
pub fn packed_sat_hue_clip_c(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, true)
}

/// Packed 4:2:2 U/V saturation & hue adjustment without clipping (`packed_sat_hue_C`).
pub fn packed_sat_hue_c(
    pic: &Picture,
    out_pic: &mut Picture,
    i_sin: i32,
    i_cos: i32,
    i_sat: i32,
    i_x: i32,
    i_y: i32,
) -> VlcResult<()> {
    packed_sat_hue_impl(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y, false)
}

// ---------------------------------------------------------------------------
// Filter configuration & state (`filter_sys_t`, `Create`, `Destroy`, `Filter*`)
// ---------------------------------------------------------------------------

/// Processing mode selected from input chroma in `Create`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AdjustMode {
    Planar8,
    Planar9,
    Planar10,
    Packed422,
}

/// Configuration values parsed during `Create` (`config_ChainParse` / `var_CreateGetFloatCommand`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AdjustConfig {
    pub contrast: f32,
    pub brightness: f32,
    pub hue: f32,
    pub saturation: f32,
    pub gamma: f32,
}

impl Default for AdjustConfig {
    fn default() -> Self {
        Self {
            contrast: 1.0,
            brightness: 1.0,
            hue: 0.0,
            saturation: 1.0,
            gamma: 1.0,
        }
    }
}

impl AdjustConfig {
    /// Parses `key=value` / option pairs matching `ppsz_filter_options`.
    pub fn from_options<'a>(options: impl IntoIterator<Item = (&'a str, f32)>) -> Self {
        let mut cfg = Self::default();
        for (name, val) in options {
            match name {
                "contrast" => cfg.contrast = val.clamp(0.0, 2.0),
                "brightness" => cfg.brightness = val.clamp(0.0, 2.0),
                "hue" => cfg.hue = val.clamp(-180.0, 180.0),
                "saturation" => cfg.saturation = val.clamp(0.0, 3.0),
                "gamma" => cfg.gamma = val.clamp(0.01, 10.0),
                _ => {}
            }
        }
        cfg
    }
}

/// Filter internal state mirroring `filter_sys_t` in `modules/video_filter/adjust.c`.
#[derive(Debug)]
pub struct AdjustFilter {
    pub f_contrast: AtomicF32,
    pub f_brightness: AtomicF32,
    pub f_hue: AtomicF32,
    pub f_saturation: AtomicF32,
    pub f_gamma: AtomicF32,
    pub chroma: VlcFourcc,
    pub mode: AdjustMode,
    pub pf_process_sat_hue: SatHueFn,
    pub pf_process_sat_hue_clip: SatHueFn,
}

impl AdjustFilter {
    /// Allocates and configures the adjust video filter (`Create`).
    pub fn create(
        fmt_in: &VideoFormat,
        fmt_out: &VideoFormat,
        config: &AdjustConfig,
    ) -> VlcResult<Self> {
        if !fmt_in.is_same_chroma(fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".into(),
            ));
        }

        let (mode, pf_process_sat_hue_clip, pf_process_sat_hue): (AdjustMode, SatHueFn, SatHueFn) =
            match fmt_in.chroma {
                VLC_CODEC_I420
                | VLC_CODEC_YV12
                | VLC_CODEC_I411
                | VLC_CODEC_I410
                | VLC_CODEC_I444
                | VLC_CODEC_YUVA
                | VLC_CODEC_I422 => (
                    AdjustMode::Planar8,
                    planar_sat_hue_clip_c,
                    planar_sat_hue_c,
                ),
                VLC_CODEC_I420_10L
                | VLC_CODEC_I420_10B
                | VLC_CODEC_I444_10L
                | VLC_CODEC_I444_10B => (
                    AdjustMode::Planar10,
                    planar_sat_hue_clip_c_16,
                    planar_sat_hue_c_16,
                ),
                VLC_CODEC_I420_9L
                | VLC_CODEC_I420_9B
                | VLC_CODEC_I444_9L
                | VLC_CODEC_I444_9B => (
                    AdjustMode::Planar9,
                    planar_sat_hue_clip_c_16,
                    planar_sat_hue_c_16,
                ),
                VLC_CODEC_UYVY | VLC_CODEC_YUYV | VLC_CODEC_YVYU => (
                    AdjustMode::Packed422,
                    packed_sat_hue_clip_c,
                    packed_sat_hue_c,
                ),
                other => {
                    return Err(VlcError::Generic(format!(
                        "Unsupported input chroma ({other})"
                    )));
                }
            };

        Ok(Self {
            f_contrast: AtomicF32::new(config.contrast),
            f_brightness: AtomicF32::new(config.brightness),
            f_hue: AtomicF32::new(config.hue),
            f_saturation: AtomicF32::new(config.saturation),
            f_gamma: AtomicF32::new(config.gamma),
            chroma: fmt_in.chroma,
            mode,
            pf_process_sat_hue,
            pf_process_sat_hue_clip,
        })
    }

    /// Updates a live filter parameter via `FloatCallback`.
    pub fn set_parameter(&self, varname: &str, newval: &VlcValue) -> VlcResult<()> {
        let dummy_old = VlcValue::Void;
        match varname {
            "contrast" => float_callback(&self.f_contrast, varname, &dummy_old, newval),
            "brightness" => float_callback(&self.f_brightness, varname, &dummy_old, newval),
            "hue" => float_callback(&self.f_hue, varname, &dummy_old, newval),
            "saturation" => float_callback(&self.f_saturation, varname, &dummy_old, newval),
            "gamma" => float_callback(&self.f_gamma, varname, &dummy_old, newval),
            _ => Err(VlcError::NoVar),
        }
    }

    /// Reads a live filter parameter atomically.
    pub fn get_parameter(&self, varname: &str) -> VlcResult<f32> {
        match varname {
            "contrast" => Ok(self.f_contrast.load_relaxed()),
            "brightness" => Ok(self.f_brightness.load_relaxed()),
            "hue" => Ok(self.f_hue.load_relaxed()),
            "saturation" => Ok(self.f_saturation.load_relaxed()),
            "gamma" => Ok(self.f_gamma.load_relaxed()),
            _ => Err(VlcError::NoVar),
        }
    }

    /// Mirrors `Destroy(filter_t *p_filter)`.
    pub fn destroy(self) {}

    /// Runs the filter on a Planar YUV picture (`FilterPlanar`).
    pub fn filter_planar(&self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if pic.planes.is_empty() || out_pic.planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "Planar YUV picture requires Y plane".into(),
            ));
        }

        let mut pi_luma = [0i32; 1024];
        let mut pi_gamma = [0i32; 1024];

        let (b_16bit, f_range) = match pic.format.chroma {
            VLC_CODEC_I420_10L | VLC_CODEC_I420_10B | VLC_CODEC_I444_10L | VLC_CODEC_I444_10B => {
                (true, 1024.0f32)
            }
            VLC_CODEC_I420_9L | VLC_CODEC_I420_9B | VLC_CODEC_I444_9L | VLC_CODEC_I444_9B => {
                (true, 512.0f32)
            }
            _ => (false, 256.0f32),
        };

        let f_max = f_range - 1.0f32;
        let i_max = f_max as i32;
        let i_range = f_range as i32;
        let i_size = i_range as usize;
        let i_mid = i_range >> 1;

        let i_cont = (self.f_contrast.load_relaxed() * f_max).round() as i32;
        let mut i_lum = ((self.f_brightness.load_relaxed() - 1.0f32) * f_max).round() as i32;
        let f_hue = self.f_hue.load_relaxed() * (std::f32::consts::PI / 180.0f32);
        let i_sat = (self.f_saturation.load_relaxed() * f_range) as i32;
        let f_gamma = 1.0f32 / self.f_gamma.load_relaxed();

        i_lum += i_mid - i_cont / 2;

        for i in 0..i_size {
            pi_gamma[i] = clip_f32_to_i32((i as f32 / f_max).powf(f_gamma) * f_max, 0, i_max);
        }
        for i in 0..i_size {
            let idx = vlc_clip_i32(i_lum + i_cont * (i as i32) / i_range, 0, i_max) as usize;
            pi_luma[i] = pi_gamma[idx];
        }

        // Do the Y plane
        {
            let in_y = &pic.planes[Y_PLANE];
            let out_y = &mut out_pic.planes[Y_PLANE];
            let vis_lines = in_y.visible_lines.min(out_y.visible_lines);
            let vis_pitch = in_y.visible_pitch.min(out_y.visible_pitch);

            if b_16bit {
                let vis_samples = vis_pitch / 2;
                let max_idx = i_size - 1;
                for line in 0..vis_lines {
                    let in_off = line * in_y.pitch;
                    let out_off = line * out_y.pitch;
                    let src = in_y
                        .pixels
                        .get(in_off..in_off + vis_samples * 2)
                        .ok_or_else(|| {
                            VlcError::InvalidArg("16-bit Y plane input out of bounds".into())
                        })?;
                    let dst = out_y
                        .pixels
                        .get_mut(out_off..out_off + vis_samples * 2)
                        .ok_or_else(|| {
                            VlcError::InvalidArg("16-bit Y plane output out of bounds".into())
                        })?;

                    for col in 0..vis_samples {
                        let idx = col * 2;
                        let sample = u16::from_ne_bytes([src[idx], src[idx + 1]]) as usize;
                        let mapped = pi_luma[sample.min(max_idx)] as u16;
                        let bytes = mapped.to_ne_bytes();
                        dst[idx] = bytes[0];
                        dst[idx + 1] = bytes[1];
                    }
                }
            } else {
                for line in 0..vis_lines {
                    let in_off = line * in_y.pitch;
                    let out_off = line * out_y.pitch;
                    let src = in_y
                        .pixels
                        .get(in_off..in_off + vis_pitch)
                        .ok_or_else(|| {
                            VlcError::InvalidArg("Y plane input out of bounds".into())
                        })?;
                    let dst = out_y
                        .pixels
                        .get_mut(out_off..out_off + vis_pitch)
                        .ok_or_else(|| {
                            VlcError::InvalidArg("Y plane output out of bounds".into())
                        })?;

                    let chunks = vis_pitch / 8;
                    for c in 0..chunks {
                        let b = c * 8;
                        dst[b] = pi_luma[src[b] as usize] as u8;
                        dst[b + 1] = pi_luma[src[b + 1] as usize] as u8;
                        dst[b + 2] = pi_luma[src[b + 2] as usize] as u8;
                        dst[b + 3] = pi_luma[src[b + 3] as usize] as u8;
                        dst[b + 4] = pi_luma[src[b + 4] as usize] as u8;
                        dst[b + 5] = pi_luma[src[b + 5] as usize] as u8;
                        dst[b + 6] = pi_luma[src[b + 6] as usize] as u8;
                        dst[b + 7] = pi_luma[src[b + 7] as usize] as u8;
                    }
                    for col in (chunks * 8)..vis_pitch {
                        dst[col] = pi_luma[src[col] as usize] as u8;
                    }
                }
            }
        }

        // Do the U and V planes
        let i_sin = (f_hue.sin() * f_max) as i32;
        let i_cos = (f_hue.cos() * f_max) as i32;
        let i_x = ((f_hue.cos() + f_hue.sin()) * f_range * (i_mid as f32)) as i32;
        let i_y = ((f_hue.cos() - f_hue.sin()) * f_range * (i_mid as f32)) as i32;

        if i_sat > i_range {
            (self.pf_process_sat_hue_clip)(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y)
        } else {
            (self.pf_process_sat_hue)(pic, out_pic, i_sin, i_cos, i_sat, i_x, i_y)
        }
    }

    /// Runs the filter on a Packed YUV 4:2:2 picture (`FilterPacked`).
    pub fn filter_packed(&self, pic: Picture) -> VlcResult<Picture> {
        if pic.planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "Packed YUV picture requires at least 1 plane".into(),
            ));
        }

        let (i_y_offset, _i_u_offset, _i_v_offset) = get_packed_yuv_offsets(pic.format.chroma)?;

        let mut out_pic = pic.allocate_like();
        let mut pi_luma = [0i32; 256];
        let mut pi_gamma = [0i32; 256];

        let i_cont = (self.f_contrast.load_relaxed() * 255.0f32) as i32;
        let mut i_lum = ((self.f_brightness.load_relaxed() - 1.0f32) * 255.0f32) as i32;
        let f_hue = (self.f_hue.load_relaxed() as f64) * (std::f64::consts::PI / 180.0);
        let i_sat = (self.f_saturation.load_relaxed() * 256.0f32) as i32;
        let f_gamma = 1.0 / (self.f_gamma.load_relaxed() as f64);

        i_lum += 128 - i_cont / 2;

        for i in 0..256 {
            pi_gamma[i] = clip_uint8_vlc(((i as f64 / 255.0).powf(f_gamma) * 255.0) as i32) as i32;
        }
        for i in 0..256 {
            pi_luma[i] = pi_gamma[clip_uint8_vlc(i_lum + i_cont * (i as i32) / 256) as usize];
        }

        // Do the Y plane
        {
            let in_plane = &pic.planes[0];
            let out_plane = &mut out_pic.planes[0];
            let vis_lines = in_plane.visible_lines.min(out_plane.visible_lines);
            let vis_pitch = in_plane.visible_pitch.min(out_plane.visible_pitch);

            for line in 0..vis_lines {
                let in_off = line * in_plane.pitch;
                let out_off = line * out_plane.pitch;
                let src = in_plane
                    .pixels
                    .get(in_off..in_off + vis_pitch)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("Packed Y plane input out of bounds".into())
                    })?;
                let dst = out_plane
                    .pixels
                    .get_mut(out_off..out_off + vis_pitch)
                    .ok_or_else(|| {
                        VlcError::InvalidArg("Packed Y plane output out of bounds".into())
                    })?;

                let mut pos = i_y_offset;
                while pos < vis_pitch {
                    dst[pos] = pi_luma[src[pos] as usize] as u8;
                    pos += 2;
                }
            }
        }

        // Do the U and V planes
        let i_sin = (f_hue.sin() * 256.0) as i32;
        let i_cos = (f_hue.cos() * 256.0) as i32;
        let i_x = ((f_hue.cos() + f_hue.sin()) * 32768.0) as i32;
        let i_y = ((f_hue.cos() - f_hue.sin()) * 32768.0) as i32;

        if i_sat > 256 {
            (self.pf_process_sat_hue_clip)(&pic, &mut out_pic, i_sin, i_cos, i_sat, i_x, i_y)?;
        } else {
            (self.pf_process_sat_hue)(&pic, &mut out_pic, i_sin, i_cos, i_sat, i_x, i_y)?;
        }

        Ok(copy_info_and_release(out_pic, pic))
    }

    /// Unified video filter entrypoint matching `ops->filter_video`.
    pub fn filter_video(&self, pic: Picture) -> VlcResult<Picture> {
        match self.mode {
            AdjustMode::Planar8 | AdjustMode::Planar9 | AdjustMode::Planar10 => {
                let mut out_pic = pic.allocate_like();
                self.filter_planar(&pic, &mut out_pic)?;
                Ok(copy_info_and_release(out_pic, pic))
            }
            AdjustMode::Packed422 => self.filter_packed(pic),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_i420_picture(w: usize, h: usize, y_fill: u8, u_fill: u8, v_fill: u8) -> Picture {
        let fmt = VideoFormat::new(VLC_CODEC_I420, w as u32, h as u32);
        let mut py = Plane::new(h, w, 1);
        py.pixels.fill(y_fill);
        let mut pu = Plane::new(h / 2, w / 2, 1);
        pu.pixels.fill(u_fill);
        let mut pv = Plane::new(h / 2, w / 2, 1);
        pv.pixels.fill(v_fill);
        let mut pic = Picture::new(fmt, vec![py, pu, pv]);
        pic.date = vlc_tick_from_ms(42);
        pic.b_progressive = false;
        pic.i_nb_fields = 3;
        pic
    }

    #[test]
    fn create_validates_chroma_and_updates_atomics() {
        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 16, 16);
        let fmt_yuy2 = VideoFormat::new(VLC_CODEC_YUYV, 16, 16);
        let fmt_rgb = VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16);

        assert!(AdjustFilter::create(&fmt_i420, &fmt_yuy2, &AdjustConfig::default()).is_err());
        assert!(AdjustFilter::create(&fmt_rgb, &fmt_rgb, &AdjustConfig::default()).is_err());

        let cfg = AdjustConfig::from_options([
            ("contrast", 1.5),
            ("brightness", 1.2),
            ("hue", 45.0),
            ("saturation", 2.0),
            ("gamma", 1.0),
        ]);
        let filter = AdjustFilter::create(&fmt_i420, &fmt_i420, &cfg).expect("I420 supported");
        assert_eq!(filter.mode, AdjustMode::Planar8);
        assert_eq!(filter.get_parameter("contrast").unwrap(), 1.5);

        filter
            .set_parameter("hue", &VlcValue::Float(-90.0))
            .expect("valid float update");
        assert_eq!(filter.get_parameter("hue").unwrap(), -90.0);
        assert!(matches!(
            filter.set_parameter("hue", &VlcValue::Int(10)),
            Err(VlcError::BadVar)
        ));
    }

    #[test]
    fn filter_planar_8bit_identity_and_adjustments() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 16, 4);
        let filter = AdjustFilter::create(&fmt, &fmt, &AdjustConfig::default()).unwrap();

        let pic = make_i420_picture(16, 4, 128, 128, 128);
        let out = filter.filter_video(pic).unwrap();
        assert_eq!(out.date, vlc_tick_from_ms(42));
        assert!(!out.b_progressive);
        assert_eq!(out.i_nb_fields, 3);
        assert!(out.planes[Y_PLANE].pixels.iter().all(|&p| p == 128));
        assert!(out.planes[U_PLANE].pixels.iter().all(|&p| p == 128));
        assert!(out.planes[V_PLANE].pixels.iter().all(|&p| p == 128));

        // Double brightness + high saturation clipping path
        filter
            .set_parameter("brightness", &VlcValue::Float(2.0))
            .unwrap();
        filter
            .set_parameter("saturation", &VlcValue::Float(2.5))
            .unwrap();
        let pic2 = make_i420_picture(16, 4, 100, 200, 50);
        let out2 = filter.filter_video(pic2).unwrap();
        assert!(out2.planes[Y_PLANE].pixels.iter().all(|&p| p == 255));
        assert!(out2.planes[U_PLANE].pixels.iter().all(|&p| p == 255));
        assert!(out2.planes[V_PLANE].pixels.iter().all(|&p| p == 0));
    }

    #[test]
    fn filter_planar_10bit_and_9bit_processing() {
        for (chroma, mid) in [(VLC_CODEC_I420_10L, 512u16), (VLC_CODEC_I420_9L, 256u16)] {
            let fmt = VideoFormat::new(chroma, 8, 4);
            let cfg = AdjustConfig {
                contrast: 1.0,
                brightness: 1.0,
                hue: 0.0,
                saturation: 1.5,
                gamma: 1.0,
            };
            let filter = AdjustFilter::create(&fmt, &fmt, &cfg).unwrap();

            let mut py = Plane::new(4, 16, 2);
            let mut pu = Plane::new(2, 8, 2);
            let mut pv = Plane::new(2, 8, 2);
            for chunk in py.pixels.chunks_exact_mut(2) {
                chunk.copy_from_slice(&mid.to_ne_bytes());
            }
            for chunk in pu.pixels.chunks_exact_mut(2) {
                chunk.copy_from_slice(&(mid + 100).to_ne_bytes());
            }
            for chunk in pv.pixels.chunks_exact_mut(2) {
                chunk.copy_from_slice(&(mid - 100).to_ne_bytes());
            }

            let pic = Picture::new(fmt, vec![py, pu, pv]);
            let out = filter.filter_video(pic).unwrap();
            let y0 = u16::from_ne_bytes([out.planes[Y_PLANE].pixels[0], out.planes[Y_PLANE].pixels[1]]);
            let u0 = u16::from_ne_bytes([out.planes[U_PLANE].pixels[0], out.planes[U_PLANE].pixels[1]]);
            let v0 = u16::from_ne_bytes([out.planes[V_PLANE].pixels[0], out.planes[V_PLANE].pixels[1]]);
            assert_eq!(y0, mid);
            assert!(u0 > mid + 130);
            assert!(v0 < mid - 130);
        }
    }

    #[test]
    fn filter_packed_422_yuyv_and_uyvy() {
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_UYVY).unwrap(), (1, 0, 2));
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_YUYV).unwrap(), (0, 1, 3));
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_YVYU).unwrap(), (0, 3, 1));
        assert!(get_packed_yuv_offsets(VLC_CODEC_I420).is_err());

        let fmt = VideoFormat::new(VLC_CODEC_YUYV, 8, 2);
        let cfg = AdjustConfig {
            contrast: 1.0,
            brightness: 1.0,
            hue: 0.0,
            saturation: 0.0, // Desaturate to neutral chroma (128)
            gamma: 1.0,
        };
        let filter = AdjustFilter::create(&fmt, &fmt, &cfg).unwrap();
        assert_eq!(filter.mode, AdjustMode::Packed422);

        let mut plane = Plane::new(2, 16, 2);
        for macro_px in plane.pixels.chunks_exact_mut(4) {
            macro_px.copy_from_slice(&[128, 200, 128, 50]); // Y0, U, Y1, V
        }
        let pic = Picture::new(fmt, vec![plane]);
        let out = filter.filter_video(pic).unwrap();
        for macro_px in out.planes[0].pixels.chunks_exact(4) {
            assert_eq!(macro_px, &[128, 128, 128, 128]);
        }
    }
}
