//! Pure-Rust port of `videolan/vlc` `modules/video_filter/posterize.c`.
//!
//! Original C module:
//! - Copyright (C) 2010 VLC authors and VideoLAN
//! - Authors: Branko Kokanovic <branko.kokanovic@gmail.com>
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Posterizes video frames by lowering color depth to a configurable `level`
//! (number of output colors is the cube of `level`, valid range `2..=256`).
//! Supports planar YUV (I420, YV12, I411, I410, I444, YUVA), packed 4:2:2 YUV
//! (UYVY, YUYV, YVYU, and VYUY), 24-bit RGB/BGR, and 32-bit packed RGB/BGR/RGBA.

use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Configuration prefix used for posterize filter options (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "posterize-";

/// Option name for posterize level (`ppsz_filter_options`).
pub const OPTION_LEVEL: &str = "level";

/// Full variable/config name for posterize level (`CFG_PREFIX "level"`).
pub const CFG_LEVEL: &str = "posterize-level";

/// List of filter options (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &[OPTION_LEVEL];

/// Default posterize level (`add_integer_with_range` default = 6).
pub const POSTERIZE_DEFAULT_LEVEL: i32 = 6;

/// Minimum allowed posterize level (`add_integer_with_range` min = 2).
pub const POSTERIZE_MIN_LEVEL: i32 = 2;

/// Maximum allowed posterize level (`add_integer_with_range` max = 256).
pub const POSTERIZE_MAX_LEVEL: i32 = 256;

/// Module description strings from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Posterize video filter";
pub const MODULE_SHORTNAME: &str = "Posterize";
pub const MODULE_HELP: &str = "Posterize video by lowering the number of colors";
pub const POSTERIZE_LEVEL_TEXT: &str = "Posterize level";
pub const POSTERIZE_LEVEL_LONGTEXT: &str =
    "Posterize level (number of colors is cube of this value)";

/// Plane indices matching `include/vlc_picture.h`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

// FourCC codec constants matching `include/vlc_fourcc.h`.
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");

pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_BGR24: VlcFourcc = VlcFourcc::from_bytes(*b"BGR3");

pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBX: VlcFourcc = VlcFourcc::from_bytes(*b"RGBX");
pub const VLC_CODEC_BGRX: VlcFourcc = VlcFourcc::from_bytes(*b"BGRX");
pub const VLC_CODEC_XBGR: VlcFourcc = VlcFourcc::from_bytes(*b"XBGR");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

/// Classification of chromas supported by `posterize.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PosterizeChromaKind {
    /// `CASE_PLANAR_YUV_SQUARE`: I420, YV12, I411, I410, I444, YUVA.
    PlanarYuvSquare,
    /// `CASE_PACKED_YUV_422`: UYVY, YUYV, YVYU (plus VYUY in `PackedYUVPosterize`).
    PackedYuv422,
    /// `VLC_CODEC_RGB24` / `VLC_CODEC_BGR24`.
    Rgb24,
    /// `CASE_PACKED_RGB32`: RGBX, XRGB, BGRX, XBGR, RGBA, ARGB, BGRA, ABGR.
    PackedRgb32,
}

/// Returns the posterize chroma category for `chroma`, or `None` if unsupported.
///
/// Mirrors the `switch` statements in `Create` and `Filter` (including `CASE_PLANAR_YUV_SQUARE`,
/// `CASE_PACKED_YUV_422`, `RGB24`/`BGR24`, and `CASE_PACKED_RGB32`).
pub const fn classify_chroma(chroma: VlcFourcc) -> Option<PosterizeChromaKind> {
    match chroma {
        VLC_CODEC_I420
        | VLC_CODEC_YV12
        | VLC_CODEC_I411
        | VLC_CODEC_I410
        | VLC_CODEC_I444
        | VLC_CODEC_YUVA => Some(PosterizeChromaKind::PlanarYuvSquare),

        VLC_CODEC_UYVY | VLC_CODEC_YUYV | VLC_CODEC_YVYU => {
            Some(PosterizeChromaKind::PackedYuv422)
        }

        VLC_CODEC_RGB24 | VLC_CODEC_BGR24 => Some(PosterizeChromaKind::Rgb24),

        VLC_CODEC_RGBX
        | VLC_CODEC_XRGB
        | VLC_CODEC_BGRX
        | VLC_CODEC_XBGR
        | VLC_CODEC_RGBA
        | VLC_CODEC_ARGB
        | VLC_CODEC_BGRA
        | VLC_CODEC_ABGR => Some(PosterizeChromaKind::PackedRgb32),

        _ => None,
    }
}

/// Minimal `video_format_t` representation needed by `posterize.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
}

impl VideoFormat {
    pub const fn new(chroma: VlcFourcc, width: u32, height: u32) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }

    /// Equivalent to `video_format_IsSameChroma`.
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }
}

/// Minimal `plane_t` representation needed by `posterize.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a plane with explicit dimensions and zero-initialized buffer.
    pub fn new(pitch: usize, visible_pitch: usize, visible_lines: usize) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let len = pitch.checked_mul(visible_lines).ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Wraps an existing pixel buffer into a `Plane`, validating its length.
    pub fn from_vec(
        pixels: Vec<u8>,
        pitch: usize,
        visible_pitch: usize,
        visible_lines: usize,
    ) -> VlcResult<Self> {
        if visible_pitch > pitch {
            return Err(VlcError::InvalidArg(format!(
                "visible_pitch ({visible_pitch}) exceeds pitch ({pitch})"
            )));
        }
        let required = required_plane_bytes(pitch, visible_pitch, visible_lines)?;
        if pixels.len() < required {
            return Err(VlcError::InvalidArg(format!(
                "plane buffer too small: got {} bytes, need at least {required}",
                pixels.len()
            )));
        }
        Ok(Self {
            pixels,
            pitch,
            visible_pitch,
            visible_lines,
        })
    }
}

fn required_plane_bytes(
    pitch: usize,
    visible_pitch: usize,
    visible_lines: usize,
) -> VlcResult<usize> {
    if visible_lines == 0 || visible_pitch == 0 {
        return Ok(0);
    }
    let last_line_offset = (visible_lines - 1)
        .checked_mul(pitch)
        .ok_or(VlcError::InvalidArg("plane stride overflow".to_string()))?;
    last_line_offset
        .checked_add(visible_pitch)
        .ok_or(VlcError::InvalidArg("plane size overflow".to_string()))
}

/// Minimal `picture_t` representation needed by `posterize.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    pub fn new(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self { format, planes }
    }
}

/// Filter private state (`filter_sys_t`), holding the atomic posterization level.
#[derive(Debug)]
pub struct PosterizeFilterSys {
    i_level: AtomicI32,
}

impl PosterizeFilterSys {
    pub fn new(level: i32) -> Self {
        Self {
            i_level: AtomicI32::new(clamp_level(level)),
        }
    }

    pub fn level(&self) -> i32 {
        self.i_level.load(Ordering::Relaxed)
    }

    pub fn store_level(&self, level: i32) {
        self.i_level.store(clamp_level(level), Ordering::Relaxed);
    }
}

/// Clamps `level` into the module's configured integer range (`2..=256`).
#[inline]
pub const fn clamp_level(level: i32) -> i32 {
    if level < POSTERIZE_MIN_LEVEL {
        POSTERIZE_MIN_LEVEL
    } else if level > POSTERIZE_MAX_LEVEL {
        POSTERIZE_MAX_LEVEL
    } else {
        level
    }
}

/// Posterize filter instance (`filter_t` + `filter_sys_t`).
#[derive(Debug)]
pub struct PosterizeFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    sys: PosterizeFilterSys,
}

impl PosterizeFilter {
    /// Port of `Create( filter_t *p_filter )`.
    ///
    /// Validates that `fmt_in.chroma` is supported, `fmt_in` and `fmt_out` share the
    /// same chroma, and initializes the atomic level from `initial_level` (if `None`,
    /// uses `POSTERIZE_DEFAULT_LEVEL`).
    pub fn create(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        initial_level: Option<i32>,
    ) -> VlcResult<Self> {
        if classify_chroma(fmt_in.chroma).is_none() {
            return Err(VlcError::Generic(format!(
                "Unsupported input chroma ({})",
                fmt_in.chroma
            )));
        }

        if !fmt_in.is_same_chroma(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }

        let level = initial_level.unwrap_or(POSTERIZE_DEFAULT_LEVEL);
        Ok(Self {
            fmt_in,
            fmt_out,
            sys: PosterizeFilterSys::new(level),
        })
    }

    /// Returns the current posterization level.
    pub fn level(&self) -> i32 {
        self.sys.level()
    }

    /// Updates the posterization level (clamped to `2..=256`).
    pub fn set_level(&self, level: i32) {
        self.sys.store_level(level);
    }

    /// Port of `FilterCallback( vlc_object_t *, char const *psz_var, vlc_value_t oldval, vlc_value_t newval, void *p_data )`.
    pub fn filter_callback(
        &self,
        var_name: &str,
        _old_val: VlcValue,
        new_val: VlcValue,
    ) -> VlcResult<()> {
        if var_name == CFG_LEVEL {
            if let VlcValue::Int(val) = new_val {
                let clamped = val.clamp(POSTERIZE_MIN_LEVEL as i64, POSTERIZE_MAX_LEVEL as i64);
                self.sys.store_level(clamped as i32);
            } else {
                return Err(VlcError::BadVar);
            }
        }
        Ok(())
    }

    /// Port of `Filter( filter_t *p_filter, picture_t *p_pic, picture_t *p_outpic )`.
    pub fn filter(&self, pic: &Picture, out_pic: &mut Picture) -> VlcResult<()> {
        if !pic.format.is_same_chroma(&out_pic.format) {
            return Err(VlcError::Generic(
                "Input and output picture chromas don't match".to_string(),
            ));
        }

        let level = self.sys.level();
        match classify_chroma(pic.format.chroma) {
            Some(PosterizeChromaKind::Rgb24) => rv_posterize(pic, out_pic, false, level),
            Some(PosterizeChromaKind::PackedRgb32) => rv_posterize(pic, out_pic, true, level),
            Some(PosterizeChromaKind::PlanarYuvSquare) => planar_yuv_posterize(pic, out_pic, level),
            Some(PosterizeChromaKind::PackedYuv422) => packed_yuv_posterize(pic, out_pic, level),
            None => Err(VlcError::Unsupported(format!(
                "Unsupported picture chroma ({})",
                pic.format.chroma
            ))),
        }
    }

    /// Port of `Destroy( filter_t *p_filter )`.
    pub fn destroy(self) {}
}

/// Port of `POSTERIZE_PIXEL(x, level)` macro from `posterize.c`:
/// `(((( x * level ) >> 8 ) * 255 ) / ( level - 1 ))`.
///
/// For `level <= 1`, safely returns `x` clamped to `0..=255` without dividing by zero.
#[inline]
pub const fn posterize_pixel(x: i32, level: i32) -> u8 {
    if level <= 1 {
        if x < 0 {
            return 0;
        } else if x > 255 {
            return 255;
        } else {
            return x as u8;
        }
    }
    let q = ((x * level) >> 8) * 255 / (level - 1);
    if q < 0 {
        0
    } else if q > 255 {
        255
    } else {
        q as u8
    }
}

/// Port of `vlc_uint8(int v)` from `modules/video_filter/filter_picture.h`.
#[inline]
const fn vlc_uint8(v: i32) -> u8 {
    if v > 255 {
        255
    } else if v < 0 {
        0
    } else {
        v as u8
    }
}

/// Port of `yuv_to_rgb` from `modules/video_filter/filter_picture.h`.
///
/// Uses `SCALEBITS = 10`, `ONE_HALF = 512`, and `FIX(c) = (int)(c * 1024 + 0.5)`:
/// - `FIX(1.40200 * 255.0 / 224.0) = 1634`
/// - `FIX(0.34414 * 255.0 / 224.0) = 401`
/// - `FIX(0.71414 * 255.0 / 224.0) = 832`
/// - `FIX(1.77200 * 255.0 / 224.0) = 2066`
/// - `FIX(255.0 / 219.0) = 1192`
#[inline]
pub const fn yuv_to_rgb(y1: u8, u1: u8, v1: u8) -> (i32, i32, i32) {
    const SCALEBITS: i32 = 10;
    const ONE_HALF: i32 = 1 << (SCALEBITS - 1);
    const FIX_R_CR: i32 = 1634;
    const FIX_G_CB: i32 = 401;
    const FIX_G_CR: i32 = 832;
    const FIX_B_CB: i32 = 2066;
    const FIX_Y: i32 = 1192;

    let cb = u1 as i32 - 128;
    let cr = v1 as i32 - 128;
    let r_add = FIX_R_CR * cr + ONE_HALF;
    let g_add = -FIX_G_CB * cb - FIX_G_CR * cr + ONE_HALF;
    let b_add = FIX_B_CB * cb + ONE_HALF;
    let y = (y1 as i32 - 16) * FIX_Y;

    (
        vlc_uint8((y + r_add) >> SCALEBITS) as i32,
        vlc_uint8((y + g_add) >> SCALEBITS) as i32,
        vlc_uint8((y + b_add) >> SCALEBITS) as i32,
    )
}

/// Port of `YuvPosterization` from `posterize.c`.
///
/// Converts `(y1, y2, u, v)` into RGB, posterizes each RGB channel using `posterize_pixel`,
/// and converts the quantized RGB triples back to YUV `(posterized_y1, posterized_y2, posterized_u, posterized_v)`.
///
/// Note: upstream `posterize.c` line 402 passes `y1` when computing `(r2, g2, b2)`; this
/// port preserves that exact upstream behavior for bit-identical output.
#[inline]
pub fn yuv_posterization(y1: u8, y2: u8, u: u8, v: u8, level: i32) -> (u8, u8, u8, u8) {
    let (r1, g1, b1) = yuv_to_rgb(y1, u, v);
    let (r2, g2, b2) = yuv_to_rgb(y1, u, v);
    let y_avg = ((y1 as i32 + y2 as i32) / 2) as u8;
    let (r3, g3, b3) = yuv_to_rgb(y_avg, u, v);

    let r1 = posterize_pixel(r1, level) as i32;
    let g1 = posterize_pixel(g1, level) as i32;
    let b1 = posterize_pixel(b1, level) as i32;

    let r2 = posterize_pixel(r2, level) as i32;
    let g2 = posterize_pixel(g2, level) as i32;
    let b2 = posterize_pixel(b2, level) as i32;

    let r3 = posterize_pixel(r3, level) as i32;
    let g3 = posterize_pixel(g3, level) as i32;
    let b3 = posterize_pixel(b3, level) as i32;

    let post_y1 = (((66 * r1 + 129 * g1 + 25 * b1 + 128) >> 8) + 16).clamp(0, 255) as u8;
    let post_y2 = (((66 * r2 + 129 * g2 + 25 * b2 + 128) >> 8) + 16).clamp(0, 255) as u8;
    let post_u = (((-38 * r3 - 74 * g3 + 112 * b3 + 128) >> 8) + 128).clamp(0, 255) as u8;
    let post_v = (((112 * r3 - 94 * g3 - 18 * b3 + 128) >> 8) + 128).clamp(0, 255) as u8;

    (post_y1, post_y2, post_u, post_v)
}

/// Port of `PlanarYUVPosterize( picture_t *p_pic, picture_t *p_outpic, int i_level )`.
pub fn planar_yuv_posterize(pic: &Picture, out_pic: &mut Picture, level: i32) -> VlcResult<()> {
    if pic.planes.len() <= V_PLANE || out_pic.planes.len() <= V_PLANE {
        return Err(VlcError::InvalidArg(
            "planar YUV picture requires at least 3 planes (Y, U, V)".to_string(),
        ));
    }

    let (in_y, rest_in) = pic.planes.split_at(1);
    let in_y = &in_y[0];
    let in_u = &rest_in[U_PLANE - 1];
    let in_v = &rest_in[V_PLANE - 1];

    let (out_y_slice, rest_out) = out_pic.planes.split_at_mut(1);
    let out_y = &mut out_y_slice[0];
    let (out_u_slice, out_v_slice) = rest_out.split_at_mut(1);
    let out_u = &mut out_u_slice[0];
    let out_v = &mut out_v_slice[0];

    let lines = in_y.visible_lines.min(out_y.visible_lines);
    let vis_y = in_y.visible_pitch.min(out_y.visible_pitch);
    let pairs = vis_y / 2;

    if lines == 0 || pairs == 0 {
        return Ok(());
    }

    let req_in_y = required_plane_bytes(in_y.pitch, pairs * 2, lines)?;
    let req_out_y = required_plane_bytes(out_y.pitch, pairs * 2, lines)?;
    let uv_lines = (lines - 1) / 2 + 1;
    let req_in_u = required_plane_bytes(in_u.pitch, pairs, uv_lines)?;
    let req_in_v = required_plane_bytes(in_v.pitch, pairs, uv_lines)?;
    let req_out_u = required_plane_bytes(out_u.pitch, pairs, uv_lines)?;
    let req_out_v = required_plane_bytes(out_v.pitch, pairs, uv_lines)?;

    if in_y.pixels.len() < req_in_y
        || out_y.pixels.len() < req_out_y
        || in_u.pixels.len() < req_in_u
        || in_v.pixels.len() < req_in_v
        || out_u.pixels.len() < req_out_u
        || out_v.pixels.len() < req_out_v
    {
        return Err(VlcError::InvalidArg(
            "planar YUV plane buffer smaller than visible dimensions".to_string(),
        ));
    }

    for line in 0..lines {
        let y_in_base = line * in_y.pitch;
        let y_out_base = line * out_y.pitch;
        let uv_line = line / 2;
        let u_in_base = uv_line * in_u.pitch;
        let v_in_base = uv_line * in_v.pitch;
        let u_out_base = uv_line * out_u.pitch;
        let v_out_base = uv_line * out_v.pitch;

        for idx in 0..pairs {
            let y1 = in_y.pixels[y_in_base + idx * 2];
            let y2 = in_y.pixels[y_in_base + idx * 2 + 1];
            let u = in_u.pixels[u_in_base + idx];
            let v = in_v.pixels[v_in_base + idx];

            let (py1, py2, pu, pv) = yuv_posterization(y1, y2, u, v, level);

            out_y.pixels[y_out_base + idx * 2] = py1;
            out_y.pixels[y_out_base + idx * 2 + 1] = py2;
            out_u.pixels[u_out_base + idx] = pu;
            out_v.pixels[v_out_base + idx] = pv;
        }
    }

    Ok(())
}

/// Port of `PackedYUVPosterize( picture_t *p_pic, picture_t *p_outpic, int i_level )`.
pub fn packed_yuv_posterize(pic: &Picture, out_pic: &mut Picture, level: i32) -> VlcResult<()> {
    if pic.planes.is_empty() || out_pic.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "packed YUV picture requires at least 1 plane".to_string(),
        ));
    }

    let chroma = pic.format.chroma;
    if chroma != VLC_CODEC_UYVY
        && chroma != VLC_CODEC_VYUY
        && chroma != VLC_CODEC_YUYV
        && chroma != VLC_CODEC_YVYU
    {
        return Err(VlcError::Unsupported(format!(
            "unsupported packed YUV chroma ({chroma})"
        )));
    }

    let in_plane = &pic.planes[0];
    let out_plane = &mut out_pic.planes[0];

    let lines = in_plane.visible_lines.min(out_plane.visible_lines);
    let vis_bytes = (in_plane.visible_pitch.min(out_plane.visible_pitch) / 4) * 4;
    if lines == 0 || vis_bytes == 0 {
        return Ok(());
    }

    let req_in = required_plane_bytes(in_plane.pitch, vis_bytes, lines)?;
    let req_out = required_plane_bytes(out_plane.pitch, vis_bytes, lines)?;
    if in_plane.pixels.len() < req_in || out_plane.pixels.len() < req_out {
        return Err(VlcError::InvalidArg(
            "packed YUV plane buffer smaller than visible dimensions".to_string(),
        ));
    }

    for line in 0..lines {
        let in_row = &in_plane.pixels[line * in_plane.pitch..line * in_plane.pitch + vis_bytes];
        let out_row =
            &mut out_plane.pixels[line * out_plane.pitch..line * out_plane.pitch + vis_bytes];

        for (in_px, out_px) in in_row.chunks_exact(4).zip(out_row.chunks_exact_mut(4)) {
            let (y1, y2, u, v) = match chroma {
                VLC_CODEC_UYVY => (in_px[1], in_px[3], in_px[0], in_px[2]),
                VLC_CODEC_VYUY => (in_px[1], in_px[3], in_px[2], in_px[0]),
                VLC_CODEC_YUYV => (in_px[0], in_px[2], in_px[1], in_px[3]),
                VLC_CODEC_YVYU => (in_px[0], in_px[2], in_px[3], in_px[1]),
                _ => unreachable!(),
            };

            let (py1, py2, pu, pv) = yuv_posterization(y1, y2, u, v, level);

            match chroma {
                VLC_CODEC_UYVY => {
                    out_px[0] = pu;
                    out_px[1] = py1;
                    out_px[2] = pv;
                    out_px[3] = py2;
                }
                VLC_CODEC_VYUY => {
                    out_px[0] = pv;
                    out_px[1] = py1;
                    out_px[2] = pu;
                    out_px[3] = py2;
                }
                VLC_CODEC_YUYV => {
                    out_px[0] = py1;
                    out_px[1] = pu;
                    out_px[2] = py2;
                    out_px[3] = pv;
                }
                VLC_CODEC_YVYU => {
                    out_px[0] = py1;
                    out_px[1] = pv;
                    out_px[2] = py2;
                    out_px[3] = pu;
                }
                _ => unreachable!(),
            }
        }
    }

    Ok(())
}

/// Port of `RVPosterize( picture_t *p_pic, picture_t *p_outpic, bool rv32, int level )`.
pub fn rv_posterize(
    pic: &Picture,
    out_pic: &mut Picture,
    rv32: bool,
    level: i32,
) -> VlcResult<()> {
    if pic.planes.is_empty() || out_pic.planes.is_empty() {
        return Err(VlcError::InvalidArg(
            "RGB picture requires at least 1 plane".to_string(),
        ));
    }

    let in_plane = &pic.planes[0];
    let out_plane = &mut out_pic.planes[0];

    let step = if rv32 { 4 } else { 3 };
    let lines = in_plane.visible_lines.min(out_plane.visible_lines);
    let vis_bytes = (in_plane.visible_pitch.min(out_plane.visible_pitch) / step) * step;
    if lines == 0 || vis_bytes == 0 {
        return Ok(());
    }

    let req_in = required_plane_bytes(in_plane.pitch, vis_bytes, lines)?;
    let req_out = required_plane_bytes(out_plane.pitch, vis_bytes, lines)?;
    if in_plane.pixels.len() < req_in || out_plane.pixels.len() < req_out {
        return Err(VlcError::InvalidArg(
            "RGB plane buffer smaller than visible dimensions".to_string(),
        ));
    }

    for line in 0..lines {
        let in_row = &in_plane.pixels[line * in_plane.pitch..line * in_plane.pitch + vis_bytes];
        let out_row =
            &mut out_plane.pixels[line * out_plane.pitch..line * out_plane.pitch + vis_bytes];

        for (in_px, out_px) in in_row.chunks_exact(step).zip(out_row.chunks_exact_mut(step)) {
            out_px[0] = posterize_pixel(in_px[0] as i32, level);
            out_px[1] = posterize_pixel(in_px[1] as i32, level);
            out_px[2] = posterize_pixel(in_px[2] as i32, level);
            if rv32 {
                out_px[3] = posterize_pixel(in_px[3] as i32, level);
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_posterize_pixel_formula_and_bounds() {
        assert_eq!(posterize_pixel(0, 2), 0);
        assert_eq!(posterize_pixel(127, 2), 0);
        assert_eq!(posterize_pixel(128, 2), 255);
        assert_eq!(posterize_pixel(255, 2), 255);

        assert_eq!(posterize_pixel(0, 6), 0);
        assert_eq!(posterize_pixel(255, 6), 255);
        assert_eq!(posterize_pixel(100, 6), 102);

        // At max level (256), every 8-bit value maps identically to itself.
        for v in 0..=255 {
            assert_eq!(posterize_pixel(v, 256), v as u8);
        }

        // Guard against level <= 1 without panic.
        assert_eq!(posterize_pixel(42, 1), 42);
        assert_eq!(posterize_pixel(-5, 0), 0);
    }

    #[test]
    fn test_create_validation_and_callback() {
        let fmt_i420 = VideoFormat::new(VLC_CODEC_I420, 4, 2);
        let fmt_rgb24 = VideoFormat::new(VLC_CODEC_RGB24, 4, 2);
        let fmt_bad = VideoFormat::new(VlcFourcc::from_bytes(*b"BADF"), 4, 2);

        assert!(PosterizeFilter::create(fmt_bad, fmt_bad, None).is_err());
        assert!(PosterizeFilter::create(fmt_i420, fmt_rgb24, None).is_err());

        let filter = PosterizeFilter::create(fmt_i420, fmt_i420, None).expect("create filter");
        assert_eq!(filter.level(), POSTERIZE_DEFAULT_LEVEL);

        filter
            .filter_callback(CFG_LEVEL, VlcValue::Int(6), VlcValue::Int(4))
            .expect("callback");
        assert_eq!(filter.level(), 4);

        // Unrelated variable name leaves level unchanged.
        filter
            .filter_callback("other-var", VlcValue::Int(4), VlcValue::Int(10))
            .expect("unrelated callback");
        assert_eq!(filter.level(), 4);

        // Out-of-range values clamp to 2..=256.
        filter
            .filter_callback(CFG_LEVEL, VlcValue::Int(4), VlcValue::Int(999))
            .expect("clamped callback");
        assert_eq!(filter.level(), POSTERIZE_MAX_LEVEL);
    }

    #[test]
    fn test_rv_posterize_24_and_32() {
        let fmt24 = VideoFormat::new(VLC_CODEC_RGB24, 2, 1);
        let filter24 = PosterizeFilter::create(fmt24, fmt24, Some(2)).expect("rgb24 filter");
        let in_plane24 = Plane::from_vec(vec![10, 200, 128, 127, 255, 0, 99, 99], 8, 6, 1)
            .expect("in plane 24");
        let out_plane24 = Plane::new(8, 6, 1).expect("out plane 24");
        let pic24 = Picture::new(fmt24, vec![in_plane24]);
        let mut out24 = Picture::new(fmt24, vec![out_plane24]);
        filter24.filter(&pic24, &mut out24).expect("filter rgb24");
        assert_eq!(&out24.planes[0].pixels[..6], &[0, 255, 255, 0, 255, 0]);

        let fmt32 = VideoFormat::new(VLC_CODEC_RGBA, 1, 1);
        let filter32 = PosterizeFilter::create(fmt32, fmt32, Some(2)).expect("rgba filter");
        let pic32 = Picture::new(
            fmt32,
            vec![Plane::from_vec(vec![50, 200, 127, 255], 4, 4, 1).unwrap()],
        );
        let mut out32 = Picture::new(fmt32, vec![Plane::new(4, 4, 1).unwrap()]);
        filter32.filter(&pic32, &mut out32).expect("filter rgba");
        assert_eq!(out32.planes[0].pixels, vec![0, 255, 0, 255]);
    }

    #[test]
    fn test_packed_yuv_422_posterize() {
        for chroma in [VLC_CODEC_UYVY, VLC_CODEC_YUYV, VLC_CODEC_YVYU] {
            let fmt = VideoFormat::new(chroma, 2, 1);
            let filter = PosterizeFilter::create(fmt, fmt, Some(2)).expect("packed yuv filter");
            let input = vec![16, 128, 235, 128];
            let pic = Picture::new(
                fmt,
                vec![Plane::from_vec(input.clone(), 4, 4, 1).unwrap()],
            );
            let mut out = Picture::new(fmt, vec![Plane::new(4, 4, 1).unwrap()]);
            filter.filter(&pic, &mut out).expect("filter packed yuv");
            assert_eq!(out.planes[0].pixels.len(), 4);
        }
    }

    #[test]
    fn test_planar_yuv_posterize() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 2, 2);
        let filter = PosterizeFilter::create(fmt, fmt, Some(4)).expect("i420 filter");

        let y_in = Plane::from_vec(vec![16, 235, 120, 200], 2, 2, 2).unwrap();
        let u_in = Plane::from_vec(vec![128], 1, 1, 1).unwrap();
        let v_in = Plane::from_vec(vec![128], 1, 1, 1).unwrap();
        let pic = Picture::new(fmt, vec![y_in, u_in, v_in]);

        let y_out = Plane::new(2, 2, 2).unwrap();
        let u_out = Plane::new(1, 1, 1).unwrap();
        let v_out = Plane::new(1, 1, 1).unwrap();
        let mut out = Picture::new(fmt, vec![y_out, u_out, v_out]);

        filter.filter(&pic, &mut out).expect("filter i420");

        let (ey0, ey1, _, _) = yuv_posterization(16, 235, 128, 128, 4);
        let (ey2, ey3, eu1, ev1) = yuv_posterization(120, 200, 128, 128, 4);
        assert_eq!(out.planes[Y_PLANE].pixels, vec![ey0, ey1, ey2, ey3]);
        assert_eq!(out.planes[U_PLANE].pixels[0], eu1);
        assert_eq!(out.planes[V_PLANE].pixels[0], ev1);
    }
}
