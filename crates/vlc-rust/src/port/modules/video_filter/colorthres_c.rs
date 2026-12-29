//! Pure-Rust port of `videolan/vlc` `modules/video_filter/colorthres.c`.
//!
//! Thresholds color based on similarity to a reference color in YUV space:
//! pixels whose chrominance is sufficiently saturated and close in hue/angle
//! to the reference color retain their `(U, V)` values, while all other pixels
//! are desaturated to neutral gray (`U = 0x80`, `V = 0x80`) with `Y` preserved.
//!
//! # Upstream Provenance
//! - Source: `modules/video_filter/colorthres.c` (and shared helpers from
//!   `modules/video_filter/filter_picture.h`)
//! - Copyright (C) 2000-2009 VLC authors and VideoLAN
//! - Authors: Sigmund Augdal, Antoine Cellerier
//! - License: LGPL-2.1-or-later

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering};

use crate::prelude::*;

/// Configuration prefix for all color-threshold module variables (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "colorthres-";

/// Module description (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Color threshold filter";
/// Module short name (`set_shortname`).
pub const MODULE_SHORTNAME: &str = "Color threshold";
/// Color option label (`COLOR_TEXT`).
pub const COLOR_TEXT: &str = "Color";
/// Color option detailed help (`COLOR_LONGTEXT`).
pub const COLOR_LONGTEXT: &str = "Colors similar to this will be kept, others will be \
    grayscaled. This must be an hexadecimal (like HTML colors). The first two \
    chars are for red, then green, then blue. #000000 = black, #FF0000 = red, \
    #00FF00 = green, #FFFF00 = yellow (red + green), #FFFFFF = white";
/// Module help text (`COLOR_HELP`).
pub const COLOR_HELP: &str = "Select one color in the video";

/// Default target RGB color (`0x00FF0000`, Red).
pub const DEFAULT_COLOR: u32 = 0x00FF_0000;
/// Default saturation threshold (`colorthres-saturationthres`).
pub const DEFAULT_SATURATION_THRES: i32 = 20;
/// Default similarity threshold (`colorthres-similaritythres`).
pub const DEFAULT_SIMILARITY_THRES: i32 = 15;

/// Preset RGB color values (`pi_color_values`).
pub const PI_COLOR_VALUES: [u32; 6] = [
    0x00FF_0000,
    0x00FF_00FF,
    0x00FF_FF00,
    0x0000_FF00,
    0x0000_00FF,
    0x0000_FFFF,
];

/// Human-readable descriptions for [`PI_COLOR_VALUES`] (`ppsz_color_descriptions`).
pub const PPSZ_COLOR_DESCRIPTIONS: [&str; 6] =
    ["Red", "Fuchsia", "Yellow", "Lime", "Blue", "Aqua"];

/// Module option names parsed by `config_ChainParse` (`ppsz_filter_options`).
pub const PPSZ_FILTER_OPTIONS: [&str; 3] = ["color", "saturationthres", "similaritythres"];

/// Plane indices matching VLC's `Y_PLANE`, `U_PLANE`, `V_PLANE`, `A_PLANE`.
pub const Y_PLANE: usize = 0;
pub const U_PLANE: usize = 1;
pub const V_PLANE: usize = 2;
pub const A_PLANE: usize = 3;

/// Neutral chroma value in 8-bit unsigned YUV (`0x80`).
pub const NEUTRAL_CHROMA: u8 = 0x80;

// Planar YUV FourCCs (`CASE_PLANAR_YUV`).
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I410: VlcFourcc = VlcFourcc::from_bytes(*b"I410");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_YUVA: VlcFourcc = VlcFourcc::from_bytes(*b"YUVA");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");

// Packed YUV 4:2:2 FourCCs (`CASE_PACKED_YUV_422` & `GetPackedYuvOffsets`).
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Supported chroma layout families for `colorthres`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ChromaKind {
    /// Planar 8-bit YUV (`I420`, `YV12`, `I411`, `I410`, `I444`, `YUVA`, `I422`).
    PlanarYuv,
    /// Packed 4:2:2 YUV (`UYVY`, `YUYV`, `YVYU`).
    PackedYuv422,
}

/// Classifies a `VlcFourcc` into the supported filter layout, if any.
pub const fn classify_chroma(chroma: VlcFourcc) -> Option<ChromaKind> {
    match chroma.0 {
        x if x == VLC_CODEC_I420.0
            || x == VLC_CODEC_YV12.0
            || x == VLC_CODEC_I411.0
            || x == VLC_CODEC_I410.0
            || x == VLC_CODEC_I444.0
            || x == VLC_CODEC_YUVA.0
            || x == VLC_CODEC_I422.0 =>
        {
            Some(ChromaKind::PlanarYuv)
        }
        x if x == VLC_CODEC_UYVY.0 || x == VLC_CODEC_YUYV.0 || x == VLC_CODEC_YVYU.0 => {
            Some(ChromaKind::PackedYuv422)
        }
        _ => None,
    }
}

/// Returns `(y_offset, u_offset, v_offset)` within a 4-byte packed YUV 4:2:2 macropixel
/// (ports `GetPackedYuvOffsets` from `filter_picture.h`).
pub fn get_packed_yuv_offsets(chroma: VlcFourcc) -> VlcResult<(usize, usize, usize)> {
    match chroma.0 {
        x if x == VLC_CODEC_UYVY.0 => Ok((1, 0, 2)),
        x if x == VLC_CODEC_VYUY.0 => Ok((1, 2, 0)),
        x if x == VLC_CODEC_YUYV.0 => Ok((0, 1, 3)),
        x if x == VLC_CODEC_YVYU.0 => Ok((0, 3, 1)),
        _ => Err(VlcError::Unsupported(
            "unsupported packed YUV chroma".to_string(),
        )),
    }
}

/// Video format subset used by `colorthres` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: usize,
    pub height: usize,
}

impl VideoFormat {
    /// Creates a new `VideoFormat`.
    pub const fn new(chroma: VlcFourcc, width: usize, height: usize) -> Self {
        Self {
            chroma,
            width,
            height,
        }
    }

    /// Ports `video_format_IsSameChroma`.
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }
}

/// Image plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Allocates a zeroed plane with the specified visible dimensions and row pitch.
    pub fn new(visible_pitch: usize, visible_lines: usize, pitch: usize) -> VlcResult<Self> {
        if pitch < visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({pitch}) is smaller than visible_pitch ({visible_pitch})"
            )));
        }
        let len = pitch
            .checked_mul(visible_lines)
            .ok_or_else(|| VlcError::InvalidArg("plane byte size overflow".to_string()))?;
        Ok(Self {
            pixels: vec![0; len],
            pitch,
            visible_pitch,
            visible_lines,
        })
    }

    /// Copies visible pixel rows from `src` into `self` (`plane_CopyPixels`).
    pub fn copy_pixels_from(&mut self, src: &Self) -> VlcResult<()> {
        let lines = self.visible_lines.min(src.visible_lines);
        let row_bytes = self.visible_pitch.min(src.visible_pitch);
        for y in 0..lines {
            let src_start = y
                .checked_mul(src.pitch)
                .ok_or_else(|| VlcError::InvalidArg("source plane offset overflow".to_string()))?;
            let src_end = src_start
                .checked_add(row_bytes)
                .ok_or_else(|| VlcError::InvalidArg("source plane end overflow".to_string()))?;
            let dst_start = y
                .checked_mul(self.pitch)
                .ok_or_else(|| VlcError::InvalidArg("dest plane offset overflow".to_string()))?;
            let dst_end = dst_start
                .checked_add(row_bytes)
                .ok_or_else(|| VlcError::InvalidArg("dest plane end overflow".to_string()))?;

            if src_end > src.pixels.len() || dst_end > self.pixels.len() {
                return Err(VlcError::InvalidArg(
                    "plane buffer smaller than visible dimensions".to_string(),
                ));
            }
            self.pixels[dst_start..dst_end].copy_from_slice(&src.pixels[src_start..src_end]);
        }
        Ok(())
    }

    fn validate_visible_bounds(&self) -> VlcResult<()> {
        if self.pitch < self.visible_pitch {
            return Err(VlcError::InvalidArg(format!(
                "plane pitch ({}) < visible_pitch ({})",
                self.pitch, self.visible_pitch
            )));
        }
        if self.visible_lines > 0 {
            let last_row_end = (self.visible_lines - 1)
                .checked_mul(self.pitch)
                .and_then(|off| off.checked_add(self.visible_pitch))
                .ok_or_else(|| VlcError::InvalidArg("plane size overflow".to_string()))?;
            if last_row_end > self.pixels.len() {
                return Err(VlcError::InvalidArg(
                    "plane pixel buffer truncated for visible dimensions".to_string(),
                ));
            }
        }
        Ok(())
    }
}

/// Video picture buffer (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub planes: Vec<Plane>,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub length: VlcTick,
    pub flags: u32,
    pub meta: VlcMeta,
}

impl Picture {
    /// Allocates an unpopulated picture matching the geometry of `template`.
    pub fn allocate_like(template: &Self) -> VlcResult<Self> {
        let mut planes = Vec::with_capacity(template.planes.len());
        for p in &template.planes {
            planes.push(Plane::new(p.visible_pitch, p.visible_lines, p.pitch)?);
        }
        Ok(Self {
            planes,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            meta: VlcMeta::default(),
        })
    }

    /// Allocates a picture with standard plane dimensions for `chroma` and `width x height`.
    pub fn new_for_chroma(chroma: VlcFourcc, width: usize, height: usize) -> VlcResult<Self> {
        let planes = match chroma.0 {
            x if x == VLC_CODEC_I420.0 || x == VLC_CODEC_YV12.0 => {
                let cw = width.div_ceil(2);
                let ch = height.div_ceil(2);
                vec![
                    Plane::new(width, height, width)?,
                    Plane::new(cw, ch, cw)?,
                    Plane::new(cw, ch, cw)?,
                ]
            }
            x if x == VLC_CODEC_I422.0 => {
                let cw = width.div_ceil(2);
                vec![
                    Plane::new(width, height, width)?,
                    Plane::new(cw, height, cw)?,
                    Plane::new(cw, height, cw)?,
                ]
            }
            x if x == VLC_CODEC_I411.0 => {
                let cw = width.div_ceil(4);
                vec![
                    Plane::new(width, height, width)?,
                    Plane::new(cw, height, cw)?,
                    Plane::new(cw, height, cw)?,
                ]
            }
            x if x == VLC_CODEC_I410.0 => {
                let cw = width.div_ceil(4);
                let ch = height.div_ceil(4);
                vec![
                    Plane::new(width, height, width)?,
                    Plane::new(cw, ch, cw)?,
                    Plane::new(cw, ch, cw)?,
                ]
            }
            x if x == VLC_CODEC_I444.0 => vec![
                Plane::new(width, height, width)?,
                Plane::new(width, height, width)?,
                Plane::new(width, height, width)?,
            ],
            x if x == VLC_CODEC_YUVA.0 => vec![
                Plane::new(width, height, width)?,
                Plane::new(width, height, width)?,
                Plane::new(width, height, width)?,
                Plane::new(width, height, width)?,
            ],
            x if x == VLC_CODEC_UYVY.0
                || x == VLC_CODEC_VYUY.0
                || x == VLC_CODEC_YUYV.0
                || x == VLC_CODEC_YVYU.0 =>
            {
                let row_bytes = width
                    .checked_mul(2)
                    .ok_or_else(|| VlcError::InvalidArg("packed row size overflow".to_string()))?;
                vec![Plane::new(row_bytes, height, row_bytes)?]
            }
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported chroma: {chroma}"
                )));
            }
        };

        Ok(Self {
            planes,
            pts: VLC_TICK_INVALID,
            dts: VLC_TICK_INVALID,
            length: 0,
            flags: 0,
            meta: VlcMeta::default(),
        })
    }

    /// Copies timing, flags, and metadata from `src` (`picture_CopyProperties` / `CopyInfoAndRelease`).
    pub fn copy_properties_from(&mut self, src: &Self) {
        self.pts = src.pts;
        self.dts = src.dts;
        self.length = src.length;
        self.flags = src.flags;
        self.meta = src.meta.clone();
    }
}

/// Configuration options for [`ColorThresFilter`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ColorThresConfig {
    pub color: u32,
    pub saturation_thres: i32,
    pub similarity_thres: i32,
}

impl Default for ColorThresConfig {
    fn default() -> Self {
        Self {
            color: DEFAULT_COLOR,
            saturation_thres: DEFAULT_SATURATION_THRES,
            similarity_thres: DEFAULT_SIMILARITY_THRES,
        }
    }
}

impl ColorThresConfig {
    /// Parses module options (`config_ChainParse`) from key/value pairs,
    /// accepting both prefixed (`"colorthres-color"`) and bare (`"color"`) names.
    pub fn from_options(options: &[(&str, VlcValue)]) -> Self {
        let mut cfg = Self::default();
        for (name, val) in options {
            let key = name.strip_prefix(CFG_PREFIX).unwrap_or(name);
            if let VlcValue::Int(v) = val {
                match key {
                    "color" => cfg.color = *v as u32,
                    "saturationthres" => cfg.saturation_thres = *v as i32,
                    "similaritythres" => cfg.similarity_thres = *v as i32,
                    _ => {}
                }
            }
        }
        cfg
    }
}

/// Reference chroma vector in signed `(U - 128, V - 128)` space (`GetReference`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ColorReference {
    pub ref_u: i32,
    pub ref_v: i32,
    pub ref_length: i32,
}

/// Computes the signed UV reference vector and truncated integer vector length
/// from a packed `0x00RRGGBB` color value (ports `GetReference`).
pub fn get_reference(color: u32) -> ColorReference {
    let i_red = ((color & 0xFF_0000) >> 16) as i32;
    let i_green = ((color & 0x00_FF00) >> 8) as i32;
    let i_blue = (color & 0x00_00FF) as i32;

    let i_u = (((-38 * i_red - 74 * i_green + 112 * i_blue + 128) >> 8) as i8) as i32 + 128;
    let i_v = (((112 * i_red - 94 * i_green - 18 * i_blue + 128) >> 8) as i8) as i32 + 128;

    let ref_u = i_u - 0x80;
    let ref_v = i_v - 0x80;
    let ref_length = ((ref_u * ref_u + ref_v * ref_v) as f64).sqrt() as i32;

    ColorReference {
        ref_u,
        ref_v,
        ref_length,
    }
}

/// Returns `true` when `(u, v)` (centered at 0, i.e. `byte - 0x80`) exceeds `sat_thres`
/// and lies within `sim_thres` of `reference` (ports `IsSimilar`).
pub fn is_similar(
    u: i32,
    v: i32,
    reference: ColorReference,
    sat_thres: i32,
    sim_thres: i32,
) -> bool {
    let length = ((u * u + v * v) as f64).sqrt() as i32;

    let diff_u = (reference.ref_u as i64) * (length as i64) - (u as i64) * (reference.ref_length as i64);
    let diff_v = (reference.ref_v as i64) * (length as i64) - (v as i64) * (reference.ref_length as i64);
    let diff_len2 = (diff_u as i128) * (diff_u as i128) + (diff_v as i128) * (diff_v as i128);
    let prod = (length as i128) * (reference.ref_length as i128);
    let thres = prod * prod;

    length > sat_thres && (diff_len2 * (sim_thres as i128) < thres)
}

/// Atomic runtime filter parameters (`filter_sys_t`).
#[derive(Debug)]
pub struct FilterSys {
    pub sim_thres: AtomicI32,
    pub sat_thres: AtomicI32,
    pub color: AtomicI32,
}

impl FilterSys {
    /// Creates a new `FilterSys` initialized from `config`.
    pub fn new(config: ColorThresConfig) -> Self {
        Self {
            sim_thres: AtomicI32::new(config.similarity_thres),
            sat_thres: AtomicI32::new(config.saturation_thres),
            color: AtomicI32::new(config.color as i32),
        }
    }

    /// Snapshots `(color, saturation_thres, similarity_thres)` atomically.
    pub fn snapshot(&self) -> (u32, i32, i32) {
        let color = self.color.load(Ordering::SeqCst) as u32;
        let sat = self.sat_thres.load(Ordering::SeqCst);
        let sim = self.sim_thres.load(Ordering::SeqCst);
        (color, sat, sim)
    }
}

/// Color-threshold video filter (`colorthres.c`).
#[derive(Debug, Clone)]
pub struct ColorThresFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub mode: ChromaKind,
    sys: Arc<FilterSys>,
}

impl ColorThresFilter {
    /// Validates formats and initializes the filter (`Create`).
    pub fn create(
        fmt_in: VideoFormat,
        fmt_out: VideoFormat,
        config: ColorThresConfig,
    ) -> VlcResult<Self> {
        let mode = classify_chroma(fmt_in.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported input chroma ({})", fmt_in.chroma))
        })?;

        if !fmt_in.is_same_chroma(&fmt_out) {
            return Err(VlcError::Generic(
                "Input and output chromas don't match".to_string(),
            ));
        }

        Ok(Self {
            fmt_in,
            fmt_out,
            mode,
            sys: Arc::new(FilterSys::new(config)),
        })
    }

    /// Returns a shared handle to the atomic filter parameters.
    pub fn sys(&self) -> &Arc<FilterSys> {
        &self.sys
    }

    /// Handles dynamic variable updates (`FilterCallback`).
    pub fn filter_callback(
        &self,
        var_name: &str,
        _oldval: VlcValue,
        newval: VlcValue,
    ) -> VlcResult<()> {
        let VlcValue::Int(val) = newval else {
            return Err(VlcError::BadVar);
        };
        let val_i32 = val as i32;

        if var_name == "colorthres-color" {
            self.sys.color.store(val_i32, Ordering::SeqCst);
            Ok(())
        } else if var_name == "colorthres-similaritythres" {
            self.sys.sim_thres.store(val_i32, Ordering::SeqCst);
            Ok(())
        } else if var_name == "colorthres-saturationthres" {
            self.sys.sat_thres.store(val_i32, Ordering::SeqCst);
            Ok(())
        } else {
            Err(VlcError::NoVar)
        }
    }

    /// Applies the planar YUV color threshold filter (`Filter` + `VIDEO_FILTER_WRAPPER_CLOSE`).
    pub fn filter_planar(&self, pic: &Picture, outpic: &mut Picture) -> VlcResult<()> {
        if self.mode != ChromaKind::PlanarYuv {
            return Err(VlcError::Generic(
                "filter_planar called on non-planar filter".to_string(),
            ));
        }
        if pic.planes.len() <= V_PLANE || outpic.planes.len() <= V_PLANE {
            return Err(VlcError::InvalidArg(
                "planar YUV picture requires at least 3 planes".to_string(),
            ));
        }

        let (color, sat_thres, sim_thres) = self.sys.snapshot();
        let reference = get_reference(color);

        // Copy the Y plane (`plane_CopyPixels`).
        outpic.planes[Y_PLANE].copy_pixels_from(&pic.planes[Y_PLANE])?;

        // Validate U and V plane bounds before processing.
        pic.planes[U_PLANE].validate_visible_bounds()?;
        pic.planes[V_PLANE].validate_visible_bounds()?;
        outpic.planes[U_PLANE].validate_visible_bounds()?;
        outpic.planes[V_PLANE].validate_visible_bounds()?;

        let lines = pic.planes[U_PLANE]
            .visible_lines
            .min(pic.planes[V_PLANE].visible_lines)
            .min(outpic.planes[U_PLANE].visible_lines)
            .min(outpic.planes[V_PLANE].visible_lines);
        let cols = pic.planes[U_PLANE]
            .visible_pitch
            .min(pic.planes[V_PLANE].visible_pitch)
            .min(outpic.planes[U_PLANE].visible_pitch)
            .min(outpic.planes[V_PLANE].visible_pitch);

        let src_u_pitch = pic.planes[U_PLANE].pitch;
        let src_v_pitch = pic.planes[V_PLANE].pitch;
        let dst_u_pitch = outpic.planes[U_PLANE].pitch;
        let dst_v_pitch = outpic.planes[V_PLANE].pitch;

        let src_u_pixels = &pic.planes[U_PLANE].pixels;
        let src_v_pixels = &pic.planes[V_PLANE].pixels;

        let (dst_u_plane, dst_v_plane) = {
            let (first, rest) = outpic.planes.split_at_mut(V_PLANE);
            (&mut first[U_PLANE].pixels, &mut rest[0].pixels)
        };

        for y in 0..lines {
            let su_row = &src_u_pixels[y * src_u_pitch..y * src_u_pitch + cols];
            let sv_row = &src_v_pixels[y * src_v_pitch..y * src_v_pitch + cols];
            let du_row = &mut dst_u_plane[y * dst_u_pitch..y * dst_u_pitch + cols];
            let dv_row = &mut dst_v_plane[y * dst_v_pitch..y * dst_v_pitch + cols];

            for x in 0..cols {
                let u_val = su_row[x];
                let v_val = sv_row[x];
                if is_similar(
                    u_val as i32 - 0x80,
                    v_val as i32 - 0x80,
                    reference,
                    sat_thres,
                    sim_thres,
                ) {
                    du_row[x] = u_val;
                    dv_row[x] = v_val;
                } else {
                    du_row[x] = NEUTRAL_CHROMA;
                    dv_row[x] = NEUTRAL_CHROMA;
                }
            }
        }

        outpic.copy_properties_from(pic);
        Ok(())
    }

    /// Applies the packed YUV 4:2:2 color threshold filter (`FilterPacked`).
    pub fn filter_packed(&self, pic: Picture) -> VlcResult<Picture> {
        if self.mode != ChromaKind::PackedYuv422 {
            return Err(VlcError::Generic(
                "filter_packed called on non-packed filter".to_string(),
            ));
        }
        if pic.planes.is_empty() {
            return Err(VlcError::InvalidArg(
                "packed YUV picture requires at least 1 plane".to_string(),
            ));
        }

        let (y_off, u_off, v_off) = get_packed_yuv_offsets(self.fmt_in.chroma)?;
        let (color, sat_thres, sim_thres) = self.sys.snapshot();
        let reference = get_reference(color);

        pic.planes[0].validate_visible_bounds()?;
        let mut outpic = Picture::allocate_like(&pic)?;

        let src_plane = &pic.planes[0];
        let dst_plane = &mut outpic.planes[0];
        let lines = src_plane.visible_lines;
        let macropixels = src_plane.visible_pitch / 4;
        let src_pitch = src_plane.pitch;
        let dst_pitch = dst_plane.pitch;

        for y in 0..lines {
            let src_row = &src_plane.pixels[y * src_pitch..y * src_pitch + macropixels * 4];
            let dst_row = &mut dst_plane.pixels[y * dst_pitch..y * dst_pitch + macropixels * 4];

            for x in 0..macropixels {
                let base = x * 4;
                dst_row[base + y_off] = src_row[base + y_off];
                dst_row[base + y_off + 2] = src_row[base + y_off + 2];

                let u_val = src_row[base + u_off];
                let v_val = src_row[base + v_off];
                if is_similar(
                    u_val as i32 - 0x80,
                    v_val as i32 - 0x80,
                    reference,
                    sat_thres,
                    sim_thres,
                ) {
                    dst_row[base + u_off] = u_val;
                    dst_row[base + v_off] = v_val;
                } else {
                    dst_row[base + u_off] = NEUTRAL_CHROMA;
                    dst_row[base + v_off] = NEUTRAL_CHROMA;
                }
            }
        }

        outpic.copy_properties_from(&pic);
        Ok(outpic)
    }

    /// Dispatches filtering according to the configured chroma mode (`p_filter->ops`).
    pub fn filter_picture(&self, pic: Picture) -> VlcResult<Picture> {
        match self.mode {
            ChromaKind::PlanarYuv => {
                let mut outpic = Picture::allocate_like(&pic)?;
                self.filter_planar(&pic, &mut outpic)?;
                Ok(outpic)
            }
            ChromaKind::PackedYuv422 => self.filter_packed(pic),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_create_validation() {
        assert_eq!(PI_COLOR_VALUES.len(), PPSZ_COLOR_DESCRIPTIONS.len());
        assert_eq!(PPSZ_FILTER_OPTIONS, ["color", "saturationthres", "similaritythres"]);
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_UYVY), Ok((1, 0, 2)));
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_YUYV), Ok((0, 1, 3)));
        assert_eq!(get_packed_yuv_offsets(VLC_CODEC_YVYU), Ok((0, 3, 1)));
        assert!(get_packed_yuv_offsets(VLC_CODEC_I420).is_err());

        // Unsupported chroma must fail.
        let bad = ColorThresFilter::create(
            VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16),
            VideoFormat::new(VlcFourcc::from_bytes(*b"RGBA"), 16, 16),
            ColorThresConfig::default(),
        );
        assert!(matches!(bad, Err(VlcError::Unsupported(_))));

        // Mismatched input/output chroma must fail.
        let mismatch = ColorThresFilter::create(
            VideoFormat::new(VLC_CODEC_I420, 16, 16),
            VideoFormat::new(VLC_CODEC_YV12, 16, 16),
            ColorThresConfig::default(),
        );
        assert!(matches!(mismatch, Err(VlcError::Generic(_))));
    }

    #[test]
    fn reference_vector_and_similarity_threshold() {
        let red_ref = get_reference(0x00FF_0000);
        assert_eq!(red_ref.ref_u, -38);
        assert_eq!(red_ref.ref_v, 112);
        assert_eq!(red_ref.ref_length, 118);

        // Exact reference chroma is similar when length > saturation threshold.
        assert!(is_similar(
            red_ref.ref_u,
            red_ref.ref_v,
            red_ref,
            DEFAULT_SATURATION_THRES,
            DEFAULT_SIMILARITY_THRES,
        ));

        // Low-saturation pixel near neutral gray is rejected by saturation threshold.
        assert!(!is_similar(
            -3,
            9,
            red_ref,
            DEFAULT_SATURATION_THRES,
            DEFAULT_SIMILARITY_THRES,
        ));

        // Strongly blue chroma is not similar to red.
        let blue_ref = get_reference(0x0000_00FF);
        assert!(!is_similar(
            blue_ref.ref_u,
            blue_ref.ref_v,
            red_ref,
            DEFAULT_SATURATION_THRES,
            DEFAULT_SIMILARITY_THRES,
        ));
    }

    #[test]
    fn planar_i420_filter_and_dynamic_callback() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 4, 2);
        let cfg = ColorThresConfig::from_options(&[
            ("colorthres-color", VlcValue::Int(0x00FF_0000)),
            ("saturationthres", VlcValue::Int(20)),
            ("similaritythres", VlcValue::Int(15)),
        ]);
        let filter = ColorThresFilter::create(fmt, fmt, cfg).unwrap();

        let red = get_reference(0x00FF_0000);
        let blue = get_reference(0x0000_00FF);

        let mut pic = Picture::new_for_chroma(VLC_CODEC_I420, 4, 2).unwrap();
        pic.pts = vlc_tick_from_ms(40);
        pic.planes[Y_PLANE].pixels = vec![100, 110, 120, 130, 140, 150, 160, 170];
        // Two 2x2 chroma blocks: pixel 0 is red, pixel 1 is blue.
        pic.planes[U_PLANE].pixels = vec![(red.ref_u + 0x80) as u8, (blue.ref_u + 0x80) as u8];
        pic.planes[V_PLANE].pixels = vec![(red.ref_v + 0x80) as u8, (blue.ref_v + 0x80) as u8];

        let out_red = filter.filter_picture(pic.clone()).unwrap();
        assert_eq!(out_red.pts, vlc_tick_from_ms(40));
        assert_eq!(out_red.planes[Y_PLANE].pixels, pic.planes[Y_PLANE].pixels);
        // Red kept, blue desaturated to 0x80.
        assert_eq!(
            out_red.planes[U_PLANE].pixels,
            vec![(red.ref_u + 0x80) as u8, NEUTRAL_CHROMA]
        );
        assert_eq!(
            out_red.planes[V_PLANE].pixels,
            vec![(red.ref_v + 0x80) as u8, NEUTRAL_CHROMA]
        );

        // Dynamically switch target color to blue via FilterCallback.
        filter
            .filter_callback(
                "colorthres-color",
                VlcValue::Int(0x00FF_0000),
                VlcValue::Int(0x0000_00FF),
            )
            .unwrap();
        let out_blue = filter.filter_picture(pic).unwrap();
        assert_eq!(
            out_blue.planes[U_PLANE].pixels,
            vec![NEUTRAL_CHROMA, (blue.ref_u + 0x80) as u8]
        );
        assert_eq!(
            out_blue.planes[V_PLANE].pixels,
            vec![NEUTRAL_CHROMA, (blue.ref_v + 0x80) as u8]
        );
    }

    #[test]
    fn packed_yuv422_filter_preserves_luma_and_metadata() {
        let fmt = VideoFormat::new(VLC_CODEC_YUYV, 4, 1);
        let filter = ColorThresFilter::create(fmt, fmt, ColorThresConfig::default()).unwrap();

        let red = get_reference(0x00FF_0000);
        let green = get_reference(0x0000_FF00);
        let red_u = (red.ref_u + 0x80) as u8;
        let red_v = (red.ref_v + 0x80) as u8;
        let green_u = (green.ref_u + 0x80) as u8;
        let green_v = (green.ref_v + 0x80) as u8;

        let mut pic = Picture::new_for_chroma(VLC_CODEC_YUYV, 4, 1).unwrap();
        pic.pts = vlc_tick_from_ms(120);
        pic.meta.set("filter", "colorthres");
        // YUYV layout: [Y0, U, Y1, V] per 2-pixel macropixel.
        pic.planes[0].pixels = vec![
            50, red_u, 60, red_v, // Macropixel 0: red (kept)
            70, green_u, 80, green_v, // Macropixel 1: green (grayscaled)
        ];

        let out = filter.filter_picture(pic).unwrap();
        assert_eq!(out.pts, vlc_tick_from_ms(120));
        assert_eq!(out.meta.get("filter"), Some("colorthres"));
        assert_eq!(
            out.planes[0].pixels,
            vec![
                50,
                red_u,
                60,
                red_v,
                70,
                NEUTRAL_CHROMA,
                80,
                NEUTRAL_CHROMA,
            ]
        );
    }
}
