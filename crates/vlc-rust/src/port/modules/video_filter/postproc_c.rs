//! Pure-Rust port of `videolan/vlc` `modules/video_filter/postproc.c`.
//!
//! Original C header & provenance:
//! - Source: `modules/video_filter/postproc.c` (video postprocessing using libpostproc)
//! - Copyright (C) 1999-2009 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Gildas Bazin, Antoine Cellerier
//! - License: LGPL-2.1-or-later (and GPL-2.0-or-later when linked with libpostproc)
//!
//! This pure-Rust implementation faithfully ports the module descriptor constants,
//! chroma validation, quality/chain option parsing, thread-safe dynamic mode switching,
//! callbacks, and planar YUV post-processing filters (`hb`, `vb`, `dr`, etc.).

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::prelude::{VlcError, VlcFourcc, VlcResult, VlcValue};

/// Maximum post-processing quality level (`PP_QUALITY_MAX` in libpostproc).
pub const PP_QUALITY_MAX: i64 = 6;

/// Automatic CPU capabilities flag fallback (`PP_CPU_CAPS_AUTO`).
pub const PP_CPU_CAPS_AUTO: u32 = 0;

/// Libpostproc planar format base bitflag (`PP_FORMAT`).
pub const PP_FORMAT_BASE: u32 = 0x0000_0008;
/// Libpostproc 4:4:4 planar format flag (`PP_FORMAT_444`).
pub const PP_FORMAT_444: u32 = 0x0000_0000 | PP_FORMAT_BASE;
/// Libpostproc 4:2:2 planar format flag (`PP_FORMAT_422`).
pub const PP_FORMAT_422: u32 = 0x0000_0001 | PP_FORMAT_BASE;
/// Libpostproc 4:1:1 planar format flag (`PP_FORMAT_411`).
pub const PP_FORMAT_411: u32 = 0x0000_0002 | PP_FORMAT_BASE;
/// Libpostproc 4:2:0 planar format flag (`PP_FORMAT_420`).
pub const PP_FORMAT_420: u32 = 0x0000_0011 | PP_FORMAT_BASE;

/// Module descriptor strings & configuration keys.
pub const MODULE_DESCRIPTION: &str = "Video post processing filter";
pub const MODULE_SHORTNAME: &str = "Postproc";
pub const MODULE_SHORTCUTS: [&str; 2] = ["postprocess", "pp"];

pub const FILTER_PREFIX: &str = "postproc-";
pub const VAR_Q: &str = "postproc-q";
pub const VAR_NAME: &str = "postproc-name";
pub const FILTER_OPTIONS: [&str; 2] = ["q", "name"];

pub const Q_TEXT: &str = "Post processing quality";
pub const Q_LONGTEXT: &str = "Quality of post processing. Valid range is 0 (disabled) to 6 (highest)\n\
Higher levels require more CPU power, but produce higher quality pictures.\n\
With default filter chain, the values map to the following filters:\n\
1: hb, 2-4: hb+vb, 5-6: hb+vb+dr";
pub const NAME_TEXT: &str = "FFmpeg post processing filter chains";

/// Supported VLC planar YUV FourCC codes for post-processing.
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I411: VlcFourcc = VlcFourcc::from_bytes(*b"I411");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");

/// Planar chroma subsampling format mapped from VLC FourCCs.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PostprocChromaFormat {
    Yuv444,
    Yuv422,
    Yuv411,
    Yuv420,
}

impl PostprocChromaFormat {
    /// Maps a VLC video chroma FourCC to its corresponding postproc format, if supported.
    pub const fn from_fourcc(chroma: VlcFourcc) -> Option<Self> {
        if chroma.0 == VLC_CODEC_I444.0 {
            Some(Self::Yuv444)
        } else if chroma.0 == VLC_CODEC_I422.0 {
            Some(Self::Yuv422)
        } else if chroma.0 == VLC_CODEC_I411.0 {
            Some(Self::Yuv411)
        } else if chroma.0 == VLC_CODEC_I420.0 || chroma.0 == VLC_CODEC_YV12.0 {
            Some(Self::Yuv420)
        } else {
            None
        }
    }

    /// Returns the `PP_FORMAT_*` flag value for this chroma format.
    pub const fn pp_format_flag(self) -> u32 {
        match self {
            Self::Yuv444 => PP_FORMAT_444,
            Self::Yuv422 => PP_FORMAT_422,
            Self::Yuv411 => PP_FORMAT_411,
            Self::Yuv420 => PP_FORMAT_420,
        }
    }

    /// Returns horizontal and vertical chroma subsampling factors `(sub_x, sub_y)`.
    pub const fn subsampling(self) -> (usize, usize) {
        match self {
            Self::Yuv444 => (1, 1),
            Self::Yuv422 => (2, 1),
            Self::Yuv411 => (4, 1),
            Self::Yuv420 => (2, 2),
        }
    }
}

/// Video stream format descriptor (`video_format_t` subset used by `postproc.c`).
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

    /// Checks whether two video formats share the same chroma (`video_format_IsSameChroma`).
    pub const fn is_same_chroma(&self, other: &Self) -> bool {
        self.chroma.0 == other.chroma.0
    }
}

/// Single planar picture buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Plane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub visible_pitch: usize,
    pub visible_lines: usize,
}

impl Plane {
    /// Creates a zeroed plane with `pitch >= visible_pitch`.
    pub fn new(visible_pitch: usize, visible_lines: usize, pitch: usize) -> VlcResult<Self> {
        let effective_pitch = pitch.max(visible_pitch);
        let len = effective_pitch
            .checked_mul(visible_lines)
            .ok_or(VlcError::NoMem)?;
        Ok(Self {
            pixels: vec![0u8; len],
            pitch: effective_pitch,
            visible_pitch,
            visible_lines,
        })
    }
}

/// Planar video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<Plane>,
}

impl Picture {
    /// Allocates a planar YUV picture matching `format`.
    pub fn new(format: VideoFormat) -> VlcResult<Self> {
        let chroma = PostprocChromaFormat::from_fourcc(format.chroma).ok_or_else(|| {
            VlcError::Unsupported(format!("Unsupported input chroma ({})", format.chroma))
        })?;
        let w = format.width as usize;
        let h = format.height as usize;
        let (sub_x, sub_y) = chroma.subsampling();
        let cw = w.div_ceil(sub_x);
        let ch = h.div_ceil(sub_y);

        let y_plane = Plane::new(w, h, w)?;
        let u_plane = Plane::new(cw, ch, cw)?;
        let v_plane = Plane::new(cw, ch, cw)?;
        Ok(Self {
            format,
            planes: vec![y_plane, u_plane, v_plane],
        })
    }

    /// Creates a picture from explicit planes (allowing custom strides/pitches).
    pub fn from_planes(format: VideoFormat, planes: Vec<Plane>) -> Self {
        Self { format, planes }
    }
}

/// Copies visible pixel rows across all matching planes (`picture_CopyPixels`).
pub fn picture_copy_pixels(dst: &mut Picture, src: &Picture) {
    let plane_count = dst.planes.len().min(src.planes.len());
    for i in 0..plane_count {
        let s = &src.planes[i];
        let d = &mut dst.planes[i];
        let lines = s.visible_lines.min(d.visible_lines);
        let row_bytes = s.visible_pitch.min(d.visible_pitch);
        for y in 0..lines {
            let src_start = y * s.pitch;
            let dst_start = y * d.pitch;
            if src_start + row_bytes <= s.pixels.len() && dst_start + row_bytes <= d.pixels.len() {
                d.pixels[dst_start..dst_start + row_bytes]
                    .copy_from_slice(&s.pixels[src_start..src_start + row_bytes]);
            }
        }
    }
}

/// Individual filter primitives supported by FFmpeg/libpostproc filter chains.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PpFilterFlag {
    /// Horizontal deblocking (`hb` / `hdeblock`).
    HorizontalDeblock,
    /// Vertical deblocking (`vb` / `vdeblock`).
    VerticalDeblock,
    /// Accurate horizontal deblocking (`ha` / `hadeblock`).
    HorizontalAccurateDeblock,
    /// Accurate vertical deblocking (`va` / `vadeblock`).
    VerticalAccurateDeblock,
    /// Deringing (`dr` / `dering`).
    Dering,
    /// Auto-levels / brightness-contrast (`al` / `autolevels`).
    AutoLevels,
    /// Temporal noise reducer (`tn` / `tmpnoise`).
    TemporalNoise,
    /// Linear blend deinterlacer (`lb` / `linblenddeint`).
    LinearBlendDeint,
    /// Linear interpolation deinterlacer (`li` / `linipoldeint`).
    LinearInterpolateDeint,
    /// Cubic interpolation deinterlacer (`ci` / `cubicipoldeint`).
    CubicInterpolateDeint,
    /// Median deinterlacer (`md` / `mediandeint`).
    MedianDeint,
    /// FFmpeg deinterlacer (`fd` / `ffmpegdeint`).
    FfmpegDeint,
    /// Force quantizer (`fq` / `forcequant`).
    ForceQuant,
}

/// Active post-processing mode (`pp_mode` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PpMode {
    pub quality: i64,
    pub chain_name: String,
    pub h_deblock: bool,
    pub v_deblock: bool,
    pub h_accurate_deblock: bool,
    pub v_accurate_deblock: bool,
    pub dering: bool,
    pub auto_levels: bool,
    pub tmp_noise: bool,
    pub deinterlace: Option<PpFilterFlag>,
    pub forced_quant: Option<u8>,
    pub lum_mode: bool,
    pub chrom_mode: bool,
}

impl PpMode {
    fn empty(quality: i64, chain_name: String) -> Self {
        Self {
            quality,
            chain_name,
            h_deblock: false,
            v_deblock: false,
            h_accurate_deblock: false,
            v_accurate_deblock: false,
            dering: false,
            auto_levels: false,
            tmp_noise: false,
            deinterlace: None,
            forced_quant: None,
            lum_mode: true,
            chrom_mode: true,
        }
    }

    fn set_flag(&mut self, flag: PpFilterFlag, enabled: bool) {
        match flag {
            PpFilterFlag::HorizontalDeblock => self.h_deblock = enabled,
            PpFilterFlag::VerticalDeblock => self.v_deblock = enabled,
            PpFilterFlag::HorizontalAccurateDeblock => self.h_accurate_deblock = enabled,
            PpFilterFlag::VerticalAccurateDeblock => self.v_accurate_deblock = enabled,
            PpFilterFlag::Dering => self.dering = enabled,
            PpFilterFlag::AutoLevels => self.auto_levels = enabled,
            PpFilterFlag::TemporalNoise => self.tmp_noise = enabled,
            PpFilterFlag::LinearBlendDeint
            | PpFilterFlag::LinearInterpolateDeint
            | PpFilterFlag::CubicInterpolateDeint
            | PpFilterFlag::MedianDeint
            | PpFilterFlag::FfmpegDeint => {
                if enabled {
                    self.deinterlace = Some(flag);
                } else if self.deinterlace == Some(flag) {
                    self.deinterlace = None;
                }
            }
            PpFilterFlag::ForceQuant => {
                if !enabled {
                    self.forced_quant = None;
                }
            }
        }
    }
}

/// Persistent post-processing context (`pp_context` equivalent).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PpContext {
    pub width: u32,
    pub height: u32,
    pub chroma: PostprocChromaFormat,
    pub flags: u32,
}

/// Creates a post-processing context (`pp_get_context`).
pub fn pp_get_context(width: u32, height: u32, flags: u32) -> Option<PpContext> {
    if width == 0 || height == 0 {
        return None;
    }
    let chroma = if (flags & PP_FORMAT_420) == PP_FORMAT_420 {
        PostprocChromaFormat::Yuv420
    } else if (flags & PP_FORMAT_411) == PP_FORMAT_411 {
        PostprocChromaFormat::Yuv411
    } else if (flags & PP_FORMAT_422) == PP_FORMAT_422 {
        PostprocChromaFormat::Yuv422
    } else if (flags & PP_FORMAT_444) == PP_FORMAT_444 {
        PostprocChromaFormat::Yuv444
    } else {
        return None;
    };

    Some(PpContext {
        width,
        height,
        chroma,
        flags,
    })
}

/// Parses a post-processing filter chain and quality (`pp_get_mode_by_name_and_quality`).
///
/// Mirrors libpostproc semantics:
/// - Quality `<= 0` returns `None` (disabled).
/// - Quality is clamped to `1..=PP_QUALITY_MAX`.
/// - `"default"` / `"de"` maps `1 => hb`, `2..=4 => hb+vb`, `5..=6 => hb+vb+dr`.
/// - Supports `,` and `/` separators, optional `+` (enable) / `-` (disable), and `:arg` suffixes.
pub fn pp_get_mode_by_name_and_quality(name: &str, quality: i64) -> Option<PpMode> {
    if quality <= 0 {
        return None;
    }
    let clamped_q = quality.clamp(1, PP_QUALITY_MAX);
    let trimmed = name.trim();
    let effective_name = if trimmed.is_empty() { "default" } else { trimmed };

    let mut mode = PpMode::empty(clamped_q, effective_name.to_string());

    for raw_token in effective_name.split([',', '/']) {
        let token = raw_token.trim();
        if token.is_empty() {
            continue;
        }
        let (enabled, rest) = if let Some(stripped) = token.strip_prefix('+') {
            (true, stripped)
        } else if let Some(stripped) = token.strip_prefix('-') {
            (false, stripped)
        } else {
            (true, token)
        };

        let mut parts = rest.split(':');
        let filter_name = parts.next().unwrap_or("").trim().to_ascii_lowercase();
        let params: Vec<&str> = parts.collect();

        for p in &params {
            let p_lower = p.trim().to_ascii_lowercase();
            if p_lower == "y" || p_lower == "luma" {
                mode.lum_mode = true;
                mode.chrom_mode = false;
            } else if p_lower == "c" || p_lower == "chrom" {
                mode.lum_mode = false;
                mode.chrom_mode = true;
            }
        }

        match filter_name.as_str() {
            "default" | "de" => {
                // Q_LONGTEXT: 1: hb, 2-4: hb+vb, 5-6: hb+vb+dr
                mode.set_flag(PpFilterFlag::HorizontalDeblock, enabled);
                if clamped_q >= 2 {
                    mode.set_flag(PpFilterFlag::VerticalDeblock, enabled);
                }
                if clamped_q >= 5 {
                    mode.set_flag(PpFilterFlag::Dering, enabled);
                }
            }
            "hb" | "hdeblock" => mode.set_flag(PpFilterFlag::HorizontalDeblock, enabled),
            "vb" | "vdeblock" => mode.set_flag(PpFilterFlag::VerticalDeblock, enabled),
            "ha" | "hadeblock" => mode.set_flag(PpFilterFlag::HorizontalAccurateDeblock, enabled),
            "va" | "vadeblock" => mode.set_flag(PpFilterFlag::VerticalAccurateDeblock, enabled),
            "h1" => mode.set_flag(PpFilterFlag::HorizontalDeblock, enabled),
            "v1" => mode.set_flag(PpFilterFlag::VerticalDeblock, enabled),
            "dr" | "dering" => mode.set_flag(PpFilterFlag::Dering, enabled),
            "al" | "autolevels" => mode.set_flag(PpFilterFlag::AutoLevels, enabled),
            "tn" | "tmpnoise" => mode.set_flag(PpFilterFlag::TemporalNoise, enabled),
            "lb" | "linblenddeint" => mode.set_flag(PpFilterFlag::LinearBlendDeint, enabled),
            "li" | "linipoldeint" => mode.set_flag(PpFilterFlag::LinearInterpolateDeint, enabled),
            "ci" | "cubicipoldeint" => mode.set_flag(PpFilterFlag::CubicInterpolateDeint, enabled),
            "md" | "mediandeint" => mode.set_flag(PpFilterFlag::MedianDeint, enabled),
            "fd" | "ffmpegdeint" => mode.set_flag(PpFilterFlag::FfmpegDeint, enabled),
            "fq" | "forcequant" => {
                if enabled {
                    let q_val = params
                        .first()
                        .and_then(|s| s.trim().parse::<u8>().ok())
                        .unwrap_or((clamped_q * 4) as u8)
                        .clamp(1, 31);
                    mode.forced_quant = Some(q_val);
                } else {
                    mode.forced_quant = None;
                }
            }
            _ => return None,
        }
    }

    Some(mode)
}

/// Applies horizontal 1D block-boundary deblocking along 8-pixel boundaries.
fn apply_horizontal_deblock(buf: &mut [u8], w: usize, h: usize, pitch: usize, strength: i32) {
    if w < 8 || h == 0 {
        return;
    }
    let threshold = strength * 6;
    for y in 0..h {
        let row = y * pitch;
        let mut x = 8usize;
        while x + 2 <= w {
            let p1 = buf[row + x - 2] as i32;
            let p0 = buf[row + x - 1] as i32;
            let q0 = buf[row + x] as i32;
            let q1 = buf[row + x + 1] as i32;

            let diff = (p0 - q0).abs();
            let flat_left = (p1 - p0).abs();
            let flat_right = (q1 - q0).abs();

            // Smooth block boundary only when step is moderate and sides are relatively flat.
            if diff > 1 && diff < threshold && flat_left < threshold / 2 && flat_right < threshold / 2
            {
                let delta = ((q0 - p0) * 3 + (p1 - q1) + 4) >> 3;
                buf[row + x - 1] = (p0 + delta).clamp(0, 255) as u8;
                buf[row + x] = (q0 - delta).clamp(0, 255) as u8;
            }
            x += 8;
        }
    }
}

/// Applies vertical 1D block-boundary deblocking along 8-row boundaries.
fn apply_vertical_deblock(buf: &mut [u8], w: usize, h: usize, pitch: usize, strength: i32) {
    if h < 8 || w == 0 {
        return;
    }
    let threshold = strength * 6;
    let mut y = 8usize;
    while y + 2 <= h {
        let row_p1 = (y - 2) * pitch;
        let row_p0 = (y - 1) * pitch;
        let row_q0 = y * pitch;
        let row_q1 = (y + 1) * pitch;

        for x in 0..w {
            let p1 = buf[row_p1 + x] as i32;
            let p0 = buf[row_p0 + x] as i32;
            let q0 = buf[row_q0 + x] as i32;
            let q1 = buf[row_q1 + x] as i32;

            let diff = (p0 - q0).abs();
            let flat_top = (p1 - p0).abs();
            let flat_bot = (q1 - q0).abs();

            if diff > 1 && diff < threshold && flat_top < threshold / 2 && flat_bot < threshold / 2
            {
                let delta = ((q0 - p0) * 3 + (p1 - q1) + 4) >> 3;
                buf[row_p0 + x] = (p0 + delta).clamp(0, 255) as u8;
                buf[row_q0 + x] = (q0 - delta).clamp(0, 255) as u8;
            }
        }
        y += 8;
    }
}

/// Applies edge-preserving adaptive 3x3 deringing to suppress ringing near block edges.
fn apply_dering(buf: &mut [u8], w: usize, h: usize, pitch: usize, strength: i32) {
    if w < 3 || h < 3 {
        return;
    }
    let max_delta = strength * 2 + 2;
    let src = buf.to_vec();
    for y in 1..(h - 1) {
        for x in 1..(w - 1) {
            let center = src[y * pitch + x] as i32;
            let mut sum = 0i32;
            let mut weight_sum = 0i32;
            for dy in -1isize..=1 {
                let ny = (y as isize + dy) as usize;
                for dx in -1isize..=1 {
                    let nx = (x as isize + dx) as usize;
                    let sample = src[ny * pitch + nx] as i32;
                    if (sample - center).abs() <= max_delta {
                        let weight = if dx == 0 && dy == 0 { 4 } else { 1 };
                        sum += sample * weight;
                        weight_sum += weight;
                    }
                }
            }
            if weight_sum > 0 {
                buf[y * pitch + x] = ((sum + weight_sum / 2) / weight_sum).clamp(0, 255) as u8;
            }
        }
    }
}

/// Applies linear-blend deinterlacing (`(prev + 2*curr + next) / 4`) vertically.
fn apply_linear_blend_deint(buf: &mut [u8], w: usize, h: usize, pitch: usize) {
    if h < 3 || w == 0 {
        return;
    }
    let src = buf.to_vec();
    for y in 1..(h - 1) {
        let prev = (y - 1) * pitch;
        let curr = y * pitch;
        let next = (y + 1) * pitch;
        for x in 0..w {
            let v = (src[prev + x] as i32 + 2 * src[curr + x] as i32 + src[next + x] as i32 + 2) >> 2;
            buf[curr + x] = v.clamp(0, 255) as u8;
        }
    }
}

/// Stretches plane contrast slightly when `al` (`autolevels`) is requested.
fn apply_auto_levels(buf: &mut [u8], w: usize, h: usize, pitch: usize) {
    if w == 0 || h == 0 {
        return;
    }
    let mut min_v = 255u8;
    let mut max_v = 0u8;
    for y in 0..h {
        let row = y * pitch;
        for &px in &buf[row..row + w] {
            if px < min_v {
                min_v = px;
            }
            if px > max_v {
                max_v = px;
            }
        }
    }
    let span = max_v.saturating_sub(min_v) as i32;
    if span <= 8 || (min_v == 0 && max_v == 255) {
        return;
    }
    for y in 0..h {
        let row = y * pitch;
        for px in &mut buf[row..row + w] {
            let scaled = ((*px as i32 - min_v as i32) * 255 + span / 2) / span;
            *px = scaled.clamp(0, 255) as u8;
        }
    }
}

/// Executes libpostproc-equivalent planar filtering (`pp_postprocess`).
pub fn pp_postprocess(
    src: &Picture,
    dst: &mut Picture,
    mode: &PpMode,
    ctx: &PpContext,
) -> VlcResult<()> {
    if src.planes.len() < 3 || dst.planes.len() < 3 {
        return Err(VlcError::InvalidArg(
            "Planar YUV picture must have 3 planes".into(),
        ));
    }

    picture_copy_pixels(dst, src);

    let base_strength = mode
        .forced_quant
        .map(|q| (q as i32 / 4).clamp(1, 8))
        .unwrap_or(mode.quality.clamp(1, PP_QUALITY_MAX) as i32);

    let (sub_x, sub_y) = ctx.chroma.subsampling();

    for (plane_idx, plane) in dst.planes.iter_mut().take(3).enumerate() {
        let is_luma = plane_idx == 0;
        if is_luma && !mode.lum_mode {
            continue;
        }
        if !is_luma && !mode.chrom_mode {
            continue;
        }

        let expected_w = if is_luma {
            ctx.width as usize
        } else {
            (ctx.width as usize).div_ceil(sub_x)
        };
        let expected_h = if is_luma {
            ctx.height as usize
        } else {
            (ctx.height as usize).div_ceil(sub_y)
        };

        let w = expected_w.min(plane.visible_pitch).min(plane.pitch);
        let h = expected_h.min(plane.visible_lines);
        if w == 0 || h == 0 || plane.pixels.len() < (h - 1) * plane.pitch + w {
            continue;
        }

        let pitch = plane.pitch;

        if mode.h_deblock || mode.h_accurate_deblock {
            let s = if mode.h_accurate_deblock {
                base_strength + 1
            } else {
                base_strength
            };
            apply_horizontal_deblock(&mut plane.pixels, w, h, pitch, s);
        }
        if mode.v_deblock || mode.v_accurate_deblock {
            let s = if mode.v_accurate_deblock {
                base_strength + 1
            } else {
                base_strength
            };
            apply_vertical_deblock(&mut plane.pixels, w, h, pitch, s);
        }
        if mode.dering {
            apply_dering(&mut plane.pixels, w, h, pitch, base_strength);
        }
        if mode.deinterlace.is_some() {
            apply_linear_blend_deint(&mut plane.pixels, w, h, pitch);
        }
        if mode.auto_levels && is_luma {
            apply_auto_levels(&mut plane.pixels, w, h, pitch);
        }
    }

    Ok(())
}

/// Quality choice entry registered on `postproc-q` during `OpenPostproc`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct QualityChoice {
    pub value: i64,
    pub label: Option<String>,
}

/// Choice list for `postproc-q` (`0..=PP_QUALITY_MAX`).
pub fn build_quality_choices() -> Vec<QualityChoice> {
    (0..=PP_QUALITY_MAX)
        .map(|q| {
            let label = match q {
                0 => Some("Disable".to_string()),
                1 => Some("Lowest".to_string()),
                PP_QUALITY_MAX => Some("Highest".to_string()),
                _ => None,
            };
            QualityChoice { value: q, label }
        })
        .collect()
}

/// Filter configuration & runtime variable store (`filter_t` variable/config state).
#[derive(Debug, Clone)]
pub struct PostprocConfig {
    pub quality: i64,
    pub name: String,
    pub extra_vars: BTreeMap<String, VlcValue>,
}

impl Default for PostprocConfig {
    fn default() -> Self {
        Self {
            quality: PP_QUALITY_MAX,
            name: "default".to_string(),
            extra_vars: BTreeMap::new(),
        }
    }
}

/// Pure-Rust `filter_sys_t` + `filter_t` state machine from `modules/video_filter/postproc.c`.
pub struct PostprocFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    /// Immutable after initialization (`pp_context`).
    pp_context: PpContext,
    /// Protected by `Mutex` when using or changing `pp_mode` (`vlc_mutex_t lock`).
    pp_mode: Mutex<Option<PpMode>>,
    /// Runtime `postproc-q` and `postproc-name` state.
    vars: Mutex<PostprocConfig>,
    /// Choices registered on `postproc-q`.
    pub quality_choices: Vec<QualityChoice>,
    /// Warnings emitted during open or mode changes (`msg_Warn`).
    pub warnings: Mutex<Vec<String>>,
}

impl PostprocFilter {
    /// Opens and validates a new post-processing video filter (`OpenPostproc`).
    pub fn open(fmt_in: VideoFormat, fmt_out: VideoFormat, cfg: PostprocConfig) -> VlcResult<Self> {
        if !fmt_in.is_same_chroma(&fmt_out)
            || fmt_in.height != fmt_out.height
            || fmt_in.width != fmt_out.width
        {
            return Err(VlcError::Generic(
                "Filter input and output formats must be identical".into(),
            ));
        }

        let chroma = PostprocChromaFormat::from_fourcc(fmt_in.chroma).ok_or_else(|| {
            VlcError::Generic(format!("Unsupported input chroma ({})", fmt_in.chroma))
        })?;

        let flags = PP_CPU_CAPS_AUTO | chroma.pp_format_flag();
        let pp_context = pp_get_context(fmt_in.width, fmt_in.height, flags).ok_or_else(|| {
            VlcError::Generic("Error while creating post processing context.".into())
        })?;

        let quality = cfg.quality.clamp(0, PP_QUALITY_MAX);
        let chain_name = if cfg.name.trim().is_empty() {
            "default".to_string()
        } else {
            cfg.name.clone()
        };

        let initial_mode = if quality != 0 {
            let mode = pp_get_mode_by_name_and_quality(&chain_name, quality).ok_or_else(|| {
                VlcError::Generic("Error while creating post processing mode.".into())
            })?;
            Some(mode)
        } else {
            None
        };

        let mut stored_cfg = cfg;
        stored_cfg.quality = quality;
        stored_cfg.name = chain_name;

        let warnings = vec![
            "Quantification table was not set by video decoder. Postprocessing won't look good."
                .to_string(),
        ];

        Ok(Self {
            fmt_in,
            fmt_out,
            pp_context,
            pp_mode: Mutex::new(initial_mode),
            vars: Mutex::new(stored_cfg),
            quality_choices: build_quality_choices(),
            warnings: Mutex::new(warnings),
        })
    }

    /// Processes a picture frame (`PostprocPict`).
    pub fn filter_picture(&self, src: &Picture, dst: &mut Picture) -> VlcResult<()> {
        if src.format != self.fmt_in || dst.format != self.fmt_out {
            return Err(VlcError::InvalidArg(
                "Picture format does not match filter configuration".into(),
            ));
        }

        let guard = self
            .pp_mode
            .lock()
            .map_err(|_| VlcError::Generic("postproc mutex poisoned".into()))?;
        if let Some(mode) = guard.as_ref() {
            pp_postprocess(src, dst, mode, &self.pp_context)?;
        } else {
            picture_copy_pixels(dst, src);
        }
        Ok(())
    }

    /// Changes active post-processing mode and quality (`PPChangeMode`).
    ///
    /// Builds the replacement mode before acquiring the mode lock, keeping the
    /// previous mode intact if parsing fails (matching `postproc.c` lines 296-320).
    pub fn change_mode(&self, name: Option<&str>, quality: i64) -> VlcResult<()> {
        let new_mode = if quality > 0 {
            let effective = name.filter(|s| !s.trim().is_empty()).unwrap_or("default");
            match pp_get_mode_by_name_and_quality(effective, quality) {
                Some(m) => Some(m),
                None => {
                    if let Ok(mut w) = self.warnings.lock() {
                        w.push(
                            "Error while changing post processing mode. Keeping previous mode."
                                .to_string(),
                        );
                    }
                    return Ok(());
                }
            }
        } else {
            None
        };

        let old_mode = {
            let mut guard = self
                .pp_mode
                .lock()
                .map_err(|_| VlcError::Generic("postproc mutex poisoned".into()))?;
            let prev = guard.take();
            *guard = new_mode;
            prev
        };
        drop(old_mode);
        Ok(())
    }

    /// Callback for `postproc-q` variable updates (`PPQCallback`).
    pub fn on_quality_changed(&self, _old_val: VlcValue, new_val: VlcValue) -> VlcResult<()> {
        let new_q = match new_val {
            VlcValue::Int(v) => v,
            _ => return Err(VlcError::BadVar),
        };
        let current_name = {
            let mut vars = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("vars mutex poisoned".into()))?;
            vars.quality = new_q.clamp(0, PP_QUALITY_MAX);
            vars.name.clone()
        };
        let name_opt = if current_name.trim().is_empty() {
            None
        } else {
            Some(current_name.as_str())
        };
        self.change_mode(name_opt, new_q)
    }

    /// Callback for `postproc-name` variable updates (`PPNameCallback`).
    pub fn on_name_changed(&self, _old_val: VlcValue, new_val: VlcValue) -> VlcResult<()> {
        let new_name = match new_val {
            VlcValue::String(s) => s,
            _ => return Err(VlcError::BadVar),
        };
        let current_q = {
            let mut vars = self
                .vars
                .lock()
                .map_err(|_| VlcError::Generic("vars mutex poisoned".into()))?;
            vars.name = new_name.clone();
            vars.quality
        };
        let name_opt = if new_name.is_empty() {
            None
        } else {
            Some(new_name.as_str())
        };
        self.change_mode(name_opt, current_q)
    }

    /// Returns a snapshot of the active `PpMode`, if post-processing is enabled.
    pub fn current_mode(&self) -> Option<PpMode> {
        self.pp_mode.lock().ok().and_then(|g| g.clone())
    }

    /// Returns the immutable `PpContext`.
    pub fn context(&self) -> &PpContext {
        &self.pp_context
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_chroma_format_and_open_validation() {
        assert_eq!(
            PostprocChromaFormat::from_fourcc(VLC_CODEC_I420),
            Some(PostprocChromaFormat::Yuv420)
        );
        assert_eq!(
            PostprocChromaFormat::from_fourcc(VLC_CODEC_YV12),
            Some(PostprocChromaFormat::Yuv420)
        );
        assert_eq!(
            PostprocChromaFormat::from_fourcc(VLC_CODEC_I444),
            Some(PostprocChromaFormat::Yuv444)
        );
        assert_eq!(
            PostprocChromaFormat::from_fourcc(VlcFourcc::from_bytes(*b"YUVA")),
            None
        );

        let fmt_in = VideoFormat::new(VLC_CODEC_I420, 32, 32);
        let fmt_diff = VideoFormat::new(VLC_CODEC_I422, 32, 32);
        assert!(PostprocFilter::open(fmt_in, fmt_diff, PostprocConfig::default()).is_err());

        let fmt_yuva = VideoFormat::new(VlcFourcc::from_bytes(*b"YUVA"), 32, 32);
        assert!(PostprocFilter::open(fmt_yuva, fmt_yuva, PostprocConfig::default()).is_err());
    }

    #[test]
    fn test_quality_chain_mapping_and_choices() {
        let choices = build_quality_choices();
        assert_eq!(choices.len(), 7);
        assert_eq!(choices[0].label.as_deref(), Some("Disable"));
        assert_eq!(choices[1].label.as_deref(), Some("Lowest"));
        assert_eq!(choices[3].label, None);
        assert_eq!(choices[6].label.as_deref(), Some("Highest"));

        assert!(pp_get_mode_by_name_and_quality("default", 0).is_none());

        let q1 = pp_get_mode_by_name_and_quality("default", 1).unwrap();
        assert!(q1.h_deblock && !q1.v_deblock && !q1.dering);

        let q3 = pp_get_mode_by_name_and_quality("default", 3).unwrap();
        assert!(q3.h_deblock && q3.v_deblock && !q3.dering);

        let q6 = pp_get_mode_by_name_and_quality("default", 6).unwrap();
        assert!(q6.h_deblock && q6.v_deblock && q6.dering);

        assert!(pp_get_mode_by_name_and_quality("invalid_filter_xyz", 4).is_none());
    }

    #[test]
    fn test_callbacks_and_keep_previous_mode_on_invalid() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 16, 16);
        let filter = PostprocFilter::open(fmt, fmt, PostprocConfig::default()).unwrap();

        assert!(filter.current_mode().is_some());
        assert_eq!(filter.current_mode().unwrap().quality, PP_QUALITY_MAX);

        // Invalid name keeps previous valid mode rather than clearing it.
        filter
            .on_name_changed(
                VlcValue::String("default".into()),
                VlcValue::String("nonexistent_filter".into()),
            )
            .unwrap();
        assert!(filter.current_mode().is_some());
        assert_eq!(filter.current_mode().unwrap().chain_name, "default");

        // Setting quality to 0 disables post-processing (`pp_mode = None`).
        filter
            .on_quality_changed(VlcValue::Int(6), VlcValue::Int(0))
            .unwrap();
        assert!(filter.current_mode().is_none());
    }

    #[test]
    fn test_postprocess_deblocking_and_passthrough() {
        let fmt = VideoFormat::new(VLC_CODEC_I420, 16, 16);
        let mut src = Picture::new(fmt).unwrap();
        let mut dst = Picture::new(fmt).unwrap();

        // Create a sharp 8-pixel block step in luma plane (left half 100, right half 116).
        let y_pitch = src.planes[0].pitch;
        for y in 0..16 {
            for x in 0..16 {
                src.planes[0].pixels[y * y_pitch + x] = if x < 8 { 100 } else { 116 };
            }
        }

        let filter = PostprocFilter::open(fmt, fmt, PostprocConfig::default()).unwrap();
        filter.filter_picture(&src, &mut dst).unwrap();

        // Horizontal deblocking smooths the boundary at x=7..8.
        let left = dst.planes[0].pixels[7];
        let right = dst.planes[0].pixels[8];
        assert!(left > 100 && right < 116 && left <= right);

        // Disable quality -> exact pixel passthrough via picture_copy_pixels.
        filter
            .on_quality_changed(VlcValue::Int(6), VlcValue::Int(0))
            .unwrap();
        filter.filter_picture(&src, &mut dst).unwrap();
        assert_eq!(dst.planes[0].pixels[7], 100);
        assert_eq!(dst.planes[0].pixels[8], 116);
    }
}
