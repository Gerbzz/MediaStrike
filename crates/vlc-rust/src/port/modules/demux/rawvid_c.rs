//! Pure-Rust port of `videolan/vlc` `modules/demux/rawvid.c` (Raw Video & YUV4MPEG2 demuxer).
//!
//! Upstream source: `modules/demux/rawvid.c`
//! Copyright (C) 2007 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>,
//!          Antoine Cellerier <dionoea at videolan d.t org>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::io::{Cursor, Read, Seek, SeekFrom};

use crate::prelude::*;

// ============================================================================
// Module descriptor metadata & option keys
// ============================================================================

pub const MODULE_SHORTNAME: &str = "Raw Video";
pub const MODULE_DESCRIPTION: &str = "Raw video demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 10;
pub const MODULE_SHORTCUT: &str = "rawvideo";

pub const OPT_FPS: &str = "rawvid-fps";
pub const OPT_WIDTH: &str = "rawvid-width";
pub const OPT_HEIGHT: &str = "rawvid-height";
pub const OPT_CHROMA: &str = "rawvid-chroma";
pub const OPT_ASPECT_RATIO: &str = "rawvid-aspect-ratio";

pub const FPS_TEXT: &str = "Frames per Second";
pub const FPS_LONGTEXT: &str = "This is the desired frame rate when playing raw video streams. In the form 30000/1001 or 29.97";

pub const WIDTH_TEXT: &str = "Width";
pub const WIDTH_LONGTEXT: &str = "This specifies the width in pixels of the raw video stream.";

pub const HEIGHT_TEXT: &str = "Height";
pub const HEIGHT_LONGTEXT: &str = "This specifies the height in pixels of the raw video stream.";

pub const CHROMA_TEXT: &str = "Force chroma (Use carefully)";
pub const CHROMA_LONGTEXT: &str = "Force chroma. This is a four character string.";

pub const ASPECT_RATIO_TEXT: &str = "Aspect ratio";
pub const ASPECT_RATIO_LONGTEXT: &str = "Aspect ratio (4:3, 16:9). Default assumes square pixels.";

/// Magic signature at the start of YUV4MPEG2 (`*.y4m`) streams.
pub const Y4M_MAGIC: &[u8; 9] = b"YUV4MPEG2";
/// Frame marker at the start of each YUV4MPEG2 frame header.
pub const Y4M_FRAME_MAGIC: &[u8; 5] = b"FRAME";

// ============================================================================
// FourCC codec constants
// ============================================================================

pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_J420: VlcFourcc = VlcFourcc::from_bytes(*b"J420");
pub const VLC_CODEC_J422: VlcFourcc = VlcFourcc::from_bytes(*b"J422");
pub const VLC_CODEC_J444: VlcFourcc = VlcFourcc::from_bytes(*b"J444");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_RGB15: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB16: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB32: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBA: VlcFourcc = VlcFourcc::from_bytes(*b"RGBA");
pub const VLC_CODEC_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"BGRA");
pub const VLC_CODEC_ARGB: VlcFourcc = VlcFourcc::from_bytes(*b"ARGB");
pub const VLC_CODEC_ABGR: VlcFourcc = VlcFourcc::from_bytes(*b"ABGR");

// ============================================================================
// Extension Presets (`p_presets`)
// ============================================================================

/// File extension preset matching `struct preset_t` in `rawvid.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Preset {
    pub ext: &'static str,
    pub width: i32,
    pub height: i32,
    pub fps_num: u32,
    pub fps_den: u32,
    pub ar_num: u32,
    pub ar_den: u32,
    pub chroma: VlcFourcc,
}

/// Built-in raw video extension presets (`p_presets`).
pub const PRESETS: &[Preset] = &[
    Preset {
        ext: "sqcif",
        width: 128,
        height: 96,
        fps_num: 30000,
        fps_den: 1001,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
    Preset {
        ext: "qcif",
        width: 176,
        height: 144,
        fps_num: 30000,
        fps_den: 1001,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
    Preset {
        ext: "cif",
        width: 352,
        height: 288,
        fps_num: 30000,
        fps_den: 1001,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
    Preset {
        ext: "4cif",
        width: 704,
        height: 576,
        fps_num: 30000,
        fps_den: 1001,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
    Preset {
        ext: "16cif",
        width: 1408,
        height: 1152,
        fps_num: 30000,
        fps_den: 1001,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
    Preset {
        ext: "yuv",
        width: 176,
        height: 144,
        fps_num: 25,
        fps_den: 1,
        ar_num: 4,
        ar_den: 3,
        chroma: VLC_CODEC_YV12,
    },
];

/// Case-insensitive extension lookup against `PRESETS`.
pub fn find_preset_by_ext(ext: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|p| p.ext.eq_ignore_ascii_case(ext))
}

/// Extract extension from `filepath` and match against `PRESETS`.
pub fn find_preset_by_path(filepath: &str) -> Option<&'static Preset> {
    let dot_pos = filepath.rfind('.')?;
    let ext = &filepath[dot_pos + 1..];
    find_preset_by_ext(ext)
}

// ============================================================================
// Chroma description & frame size calculation
// ============================================================================

/// Subsampling ratio for one plane axis (`w` or `h` in `vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PlaneRatio {
    pub num: u32,
    pub den: u32,
}

impl PlaneRatio {
    pub const fn new(num: u32, den: u32) -> Self {
        Self { num, den }
    }
}

/// Plane layout entry in `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaPlane {
    pub w: PlaneRatio,
    pub h: PlaneRatio,
}

impl ChromaPlane {
    pub const fn new(w_num: u32, w_den: u32, h_num: u32, h_den: u32) -> Self {
        Self {
            w: PlaneRatio::new(w_num, w_den),
            h: PlaneRatio::new(h_num, h_den),
        }
    }
}

/// Chroma layout descriptor mirroring `vlc_chroma_description_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChromaDescription {
    pub plane_count: usize,
    pub planes: [ChromaPlane; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
}

const DUMMY_PLANE: ChromaPlane = ChromaPlane::new(0, 1, 0, 1);

const PLANAR_420_8: ChromaDescription = ChromaDescription {
    plane_count: 3,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        ChromaPlane::new(1, 2, 1, 2),
        ChromaPlane::new(1, 2, 1, 2),
        DUMMY_PLANE,
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const PLANAR_422_8: ChromaDescription = ChromaDescription {
    plane_count: 3,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        ChromaPlane::new(1, 2, 1, 1),
        ChromaPlane::new(1, 2, 1, 1),
        DUMMY_PLANE,
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const PLANAR_444_8: ChromaDescription = ChromaDescription {
    plane_count: 3,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        ChromaPlane::new(1, 1, 1, 1),
        ChromaPlane::new(1, 1, 1, 1),
        DUMMY_PLANE,
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const SEMIPLANAR_420_8: ChromaDescription = ChromaDescription {
    plane_count: 2,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        ChromaPlane::new(2, 2, 1, 2),
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const PACKED_GREY_8: ChromaDescription = ChromaDescription {
    plane_count: 1,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        DUMMY_PLANE,
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const PACKED_422_8: ChromaDescription = ChromaDescription {
    plane_count: 1,
    planes: [
        ChromaPlane::new(2, 2, 1, 1),
        DUMMY_PLANE,
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 2,
    pixel_bits: 16,
};

const PACKED_RGB_16: ChromaDescription = ChromaDescription {
    plane_count: 1,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        DUMMY_PLANE,
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 2,
    pixel_bits: 16,
};

const PACKED_RGB_24: ChromaDescription = ChromaDescription {
    plane_count: 1,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        DUMMY_PLANE,
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 3,
    pixel_bits: 24,
};

const PACKED_RGB_32: ChromaDescription = ChromaDescription {
    plane_count: 1,
    planes: [
        ChromaPlane::new(1, 1, 1, 1),
        DUMMY_PLANE,
        DUMMY_PLANE,
        DUMMY_PLANE,
    ],
    pixel_size: 4,
    pixel_bits: 32,
};

/// Pure-Rust equivalent of `vlc_fourcc_GetChromaDescription`.
pub fn get_chroma_description(chroma: VlcFourcc) -> Option<&'static ChromaDescription> {
    match chroma {
        c if c == VLC_CODEC_YV12 || c == VLC_CODEC_I420 || c == VLC_CODEC_J420 => {
            Some(&PLANAR_420_8)
        }
        c if c == VLC_CODEC_I422 || c == VLC_CODEC_J422 => Some(&PLANAR_422_8),
        c if c == VLC_CODEC_I444 || c == VLC_CODEC_J444 => Some(&PLANAR_444_8),
        c if c == VLC_CODEC_NV12 || c == VLC_CODEC_NV21 => Some(&SEMIPLANAR_420_8),
        c if c == VLC_CODEC_GREY => Some(&PACKED_GREY_8),
        c if c == VLC_CODEC_YUYV
            || c == VLC_CODEC_UYVY
            || c == VLC_CODEC_YVYU
            || c == VLC_CODEC_VYUY =>
        {
            Some(&PACKED_422_8)
        }
        c if c == VLC_CODEC_RGB15 || c == VLC_CODEC_RGB16 => Some(&PACKED_RGB_16),
        c if c == VLC_CODEC_RGB24 => Some(&PACKED_RGB_24),
        c if c == VLC_CODEC_RGB32
            || c == VLC_CODEC_RGBA
            || c == VLC_CODEC_BGRA
            || c == VLC_CODEC_ARGB
            || c == VLC_CODEC_ABGR =>
        {
            Some(&PACKED_RGB_32)
        }
        _ => None,
    }
}

/// Computes raw frame byte size from `width`, `height`, and `ChromaDescription`
/// using the exact rounding formula from `rawvid.c`.
pub fn compute_frame_size(
    width: u32,
    height: u32,
    dsc: &ChromaDescription,
) -> VlcResult<usize> {
    if dsc.plane_count == 0 {
        return Err(VlcError::Unsupported("chroma has 0 planes".to_string()));
    }
    let mut frame_size: usize = 0;
    for plane in &dsc.planes[..dsc.plane_count] {
        if plane.w.den == 0 || plane.h.den == 0 {
            return Err(VlcError::InvalidArg("zero plane denominator".to_string()));
        }
        let pitch = width
            .checked_add(plane.w.den - 1)
            .map(|v| v / plane.w.den)
            .and_then(|v| v.checked_mul(plane.w.num))
            .and_then(|v| v.checked_mul(dsc.pixel_size))
            .ok_or_else(|| VlcError::InvalidArg("pitch overflow".to_string()))?;
        let lines = height
            .checked_add(plane.h.den - 1)
            .map(|v| v / plane.h.den)
            .and_then(|v| v.checked_mul(plane.h.num))
            .ok_or_else(|| VlcError::InvalidArg("lines overflow".to_string()))?;
        let plane_bytes = (pitch as usize)
            .checked_mul(lines as usize)
            .ok_or_else(|| VlcError::InvalidArg("plane size overflow".to_string()))?;
        frame_size = frame_size
            .checked_add(plane_bytes)
            .ok_or_else(|| VlcError::InvalidArg("frame size overflow".to_string()))?;
    }
    Ok(frame_size)
}

// ============================================================================
// Video / ES Format & Date Clock (`date_t` / `vlc_ureduce`)
// ============================================================================

/// Video format subset matching `video_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

impl VideoFormat {
    pub fn setup(
        chroma: VlcFourcc,
        width: u32,
        height: u32,
        visible_width: u32,
        visible_height: u32,
        sar_num: u32,
        sar_den: u32,
    ) -> Self {
        let (r_sar_num, r_sar_den) = vlc_ureduce(sar_num as u64, sar_den as u64, 0);
        Self {
            chroma,
            width,
            height,
            visible_width,
            visible_height,
            sar_num: r_sar_num,
            sar_den: r_sar_den,
            frame_rate: 0,
            frame_rate_base: 1,
        }
    }
}

/// Elementary stream format subset matching `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl EsFormat {
    pub fn new_video(chroma: VlcFourcc, video: VideoFormat) -> Self {
        Self {
            category: EsCategory::Video,
            codec: chroma,
            video,
        }
    }
}

/// Precision frame-clock matching VLC `date_t` (no cumulative drift).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateT {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateT {
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let total = (count as u128) * (self.divider_den as u128) * (CLOCK_FREQ as u128)
            + (self.remainder as u128);
        let div = self.divider_num as u128;
        let delta = (total / div) as i64;
        self.remainder = (total % div) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

/// Rational reduction mirroring VLC's `vlc_ureduce`.
///
/// Reduces `num / den` by GCD; if `max > 0`, clamps numerator and denominator
/// to `<= max` using continued fractions.
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }

    let g = gcd_u64(num, den);
    let mut n = num / g;
    let mut d = den / g;

    if max > 0 && (n > max || d > max) {
        let mut p0: u64 = 0;
        let mut p1: u64 = 1;
        let mut q0: u64 = 1;
        let mut q1: u64 = 0;
        let mut a_num = n;
        let mut a_den = d;

        while a_den != 0 {
            let a = a_num / a_den;
            let p2 = p0.saturating_add(a.saturating_mul(p1));
            let q2 = q0.saturating_add(a.saturating_mul(q1));
            if p2 > max || q2 > max {
                let mut k = u64::MAX;
                if p1 > 0 && max >= p0 {
                    k = k.min((max - p0) / p1);
                }
                if q1 > 0 && max >= q0 {
                    k = k.min((max - q0) / q1);
                }
                if k > 0 && k != u64::MAX {
                    let cand_p = p0 + k * p1;
                    let cand_q = q0 + k * q1;
                    if cand_p <= max && cand_q <= max && cand_q > 0 {
                        p1 = cand_p;
                        q1 = cand_q;
                    }
                }
                break;
            }
            p0 = p1;
            p1 = p2;
            q0 = q1;
            q1 = q2;
            let rem = a_num % a_den;
            a_num = a_den;
            a_den = rem;
        }
        n = p1;
        d = q1;
    }

    (
        n.min(u32::MAX as u64) as u32,
        d.min(u32::MAX as u64) as u32,
    )
}

const fn gcd_u64(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    if a == 0 { 1 } else { a }
}

// ============================================================================
// Rational & YUV4MPEG2 Header Parsing
// ============================================================================

/// Parses unsigned rational strings matching VLC `var_InheritURational`
/// (supports `"30000/1001"`, `"4:3"`, `"29.97"`, `"25"`).
pub fn parse_urational(input: &str) -> VlcResult<(u32, u32)> {
    let s = input.trim();
    if s.is_empty() {
        return Err(VlcError::InvalidArg("empty rational string".to_string()));
    }

    if let Some((left, right)) = s.split_once('/').or_else(|| s.split_once(':')) {
        let num: u64 = left
            .trim()
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid numerator in '{s}'")))?;
        let den: u64 = right
            .trim()
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid denominator in '{s}'")))?;
        if den == 0 {
            return Err(VlcError::InvalidArg("zero denominator".to_string()));
        }
        return Ok(vlc_ureduce(num, den, 0));
    }

    if let Some((whole, frac)) = s.split_once('.') {
        if whole.starts_with('-') || frac.contains('-') {
            return Err(VlcError::InvalidArg(format!("negative rational '{s}'")));
        }
        let w: u64 = if whole.is_empty() {
            0
        } else {
            whole
                .parse()
                .map_err(|_| VlcError::InvalidArg(format!("invalid integer part in '{s}'")))?
        };
        let frac_trimmed = frac.trim_end_matches('0');
        if frac_trimmed.is_empty() {
            return Ok(vlc_ureduce(w, 1, 0));
        }
        let f_val: u64 = frac_trimmed
            .parse()
            .map_err(|_| VlcError::InvalidArg(format!("invalid fractional part in '{s}'")))?;
        let pow10 = 10_u64
            .checked_pow(frac_trimmed.len() as u32)
            .ok_or_else(|| VlcError::InvalidArg("fractional precision overflow".to_string()))?;
        let num = w
            .checked_mul(pow10)
            .and_then(|v| v.checked_add(f_val))
            .ok_or_else(|| VlcError::InvalidArg("rational overflow".to_string()))?;
        return Ok(vlc_ureduce(num, pow10, 0));
    }

    let num: u64 = s
        .parse()
        .map_err(|_| VlcError::InvalidArg(format!("invalid rational '{s}'")))?;
    Ok(vlc_ureduce(num, 1, 0))
}

/// Parsed fields from a `YUV4MPEG2` stream header line.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Y4mHeader {
    pub width: Option<i32>,
    pub height: Option<i32>,
    pub fps: Option<(u32, u32)>,
    pub sar: Option<(u32, u32)>,
    pub chroma: Option<VlcFourcc>,
    pub unknown_chroma: Option<String>,
}

const Y4M_CHROMA_FORMATS: &[(&str, VlcFourcc)] = &[
    ("420jpeg", VLC_CODEC_I420),
    ("420paldv", VLC_CODEC_I420),
    ("420", VLC_CODEC_I420),
    ("422", VLC_CODEC_I422),
    ("444", VLC_CODEC_I444),
    ("mono", VLC_CODEC_GREY),
];

/// Parses a `YUV4MPEG2 ...` line matching `rawvid.c`'s `READ_FRAC` + `" C"` logic.
pub fn parse_y4m_header(line: &str) -> VlcResult<Y4mHeader> {
    let trimmed = line.trim_end_matches(['\r', '\n']);
    if !trimmed.starts_with("YUV4MPEG2") {
        return Err(VlcError::InvalidArg("missing YUV4MPEG2 header".to_string()));
    }

    let rest = &trimmed[9..];
    let mut header = Y4mHeader {
        width: None,
        height: None,
        fps: None,
        sar: None,
        chroma: None,
        unknown_chroma: None,
    };

    for token in rest.split(' ') {
        if token.is_empty() {
            continue;
        }
        let mut chars = token.chars();
        let Some(tag) = chars.next() else {
            continue;
        };
        let payload = chars.as_str();
        match tag {
            'W' => {
                let (num, _) = parse_y4m_frac_i32(payload);
                header.width = Some(num);
            }
            'H' => {
                let (num, _) = parse_y4m_frac_i32(payload);
                header.height = Some(num);
            }
            'F' => {
                let (num, den) = parse_y4m_frac_i32(payload);
                header.fps = Some((num.max(0) as u32, den.max(0) as u32));
            }
            'A' => {
                let (num, den) = parse_y4m_frac_i32(payload);
                if den != 0 {
                    header.sar = Some((num.max(0) as u32, den.max(0) as u32));
                }
            }
            'C' => {
                if let Some(&(_, fcc)) = Y4M_CHROMA_FORMATS
                    .iter()
                    .find(|&&(prefix, _)| payload.starts_with(prefix))
                {
                    header.chroma = Some(fcc);
                } else {
                    header.unknown_chroma = Some(payload.to_string());
                }
            }
            _ => {}
        }
    }

    Ok(header)
}

fn parse_y4m_frac_i32(payload: &str) -> (i32, i32) {
    if let Some((num_s, den_s)) = payload.split_once(':') {
        (c_atoi(num_s), c_atoi(den_s))
    } else {
        (c_atoi(payload), 1)
    }
}

fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let mut chars = s.char_indices();
    let mut sign: i64 = 1;
    let mut start_idx = 0;

    if let Some((_, first)) = chars.next() {
        if first == '-' {
            sign = -1;
            start_idx = 1;
        } else if first == '+' {
            start_idx = 1;
        }
    }

    let mut acc: i64 = 0;
    for ch in s[start_idx..].chars() {
        if let Some(d) = ch.to_digit(10) {
            acc = acc.saturating_mul(10).saturating_add(d as i64);
        } else {
            break;
        }
    }
    (acc * sign).clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

// ============================================================================
// Demuxer configuration, stream trait, and state machine
// ============================================================================

/// Configuration options mirroring `rawvid-*` module variables and `obj.force`.
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct RawVidConfig {
    pub filepath: Option<String>,
    pub force: bool,
    pub fps: Option<String>,
    pub width: i32,
    pub height: i32,
    pub chroma: Option<String>,
    pub aspect_ratio: Option<String>,
}

/// Abstract stream interface mirroring `vlc_stream_*` operations used by `rawvid.c`.
pub trait RawVidStream {
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    fn read_line(&mut self) -> VlcResult<Option<String>>;
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>>;
    fn tell(&mut self) -> u64;
    fn size(&mut self) -> Option<u64>;
    fn can_seek(&self) -> bool;
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
}

/// In-memory / `Read + Seek` stream adapter implementing `RawVidStream`.
pub struct CursorStream<R> {
    inner: R,
    seekable: bool,
    total_size: Option<u64>,
}

impl<R: Read + Seek> CursorStream<R> {
    pub fn new(mut inner: R) -> Self {
        let cur = inner.stream_position().unwrap_or(0);
        let end = inner.seek(SeekFrom::End(0)).ok();
        let _ = inner.seek(SeekFrom::Start(cur));
        Self {
            inner,
            seekable: end.is_some(),
            total_size: end,
        }
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl CursorStream<Cursor<Vec<u8>>> {
    pub fn from_vec(bytes: Vec<u8>) -> Self {
        let len = bytes.len() as u64;
        Self {
            inner: Cursor::new(bytes),
            seekable: true,
            total_size: Some(len),
        }
    }
}

impl<'a> CursorStream<Cursor<&'a [u8]>> {
    pub fn from_slice(bytes: &'a [u8]) -> Self {
        let len = bytes.len() as u64;
        Self {
            inner: Cursor::new(bytes),
            seekable: true,
            total_size: Some(len),
        }
    }
}

impl<R: Read + Seek> RawVidStream for CursorStream<R> {
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let pos = self
            .inner
            .stream_position()
            .map_err(|e| VlcError::Io(e.to_string()))?;
        let mut total = 0;
        while total < buf.len() {
            match self.inner.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) => {
                    let _ = self.inner.seek(SeekFrom::Start(pos));
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        Ok(total)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let mut total = 0;
        while total < buf.len() {
            match self.inner.read(&mut buf[total..]) {
                Ok(0) => break,
                Ok(n) => total += n,
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }
        Ok(total)
    }

    fn read_line(&mut self) -> VlcResult<Option<String>> {
        let mut line = Vec::new();
        let mut byte = [0u8; 1];
        loop {
            match self.inner.read(&mut byte) {
                Ok(0) => {
                    if line.is_empty() {
                        return Ok(None);
                    }
                    break;
                }
                Ok(_) => {
                    line.push(byte[0]);
                    if byte[0] == b'\n' {
                        break;
                    }
                }
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }
        Ok(Some(String::from_utf8_lossy(&line).into_owned()))
    }

    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        let mut buf = vec![0u8; size];
        let n = self.read(&mut buf)?;
        if n < size {
            return Ok(None);
        }
        Ok(Some(VlcFrame::new(buf)))
    }

    fn tell(&mut self) -> u64 {
        self.inner.stream_position().unwrap_or(0)
    }

    fn size(&mut self) -> Option<u64> {
        self.total_size
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        self.inner
            .seek(SeekFrom::Start(offset))
            .map(|_| ())
            .map_err(|e| VlcError::Io(e.to_string()))
    }
}

/// Output from a single `Demux` step.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxPacket {
    Frame { pcr: VlcTick, frame: VlcFrame },
    Eof { pcr: VlcTick },
}

/// Control queries matching `demux_vaControlHelper` in `Control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetFps,
}

/// Result value from `RawVidDemuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlValue {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Fps(f64),
    Ack,
}

/// Demuxer state mirroring `demux_sys_t` in `modules/demux/rawvid.c`.
#[derive(Debug, Clone)]
pub struct RawVidDemuxer {
    frame_size: usize,
    fmt_video: EsFormat,
    pcr: DateT,
    b_y4m: bool,
}

impl RawVidDemuxer {
    /// Opens and validates a raw video or YUV4MPEG2 stream (`Open` in `rawvid.c`).
    pub fn open<S: RawVidStream>(stream: &mut S, config: &RawVidConfig) -> VlcResult<Self> {
        let mut peek_buf = [0u8; 9];
        let peeked = stream.peek(&mut peek_buf)?;
        let b_y4m = peeked == 9 && &peek_buf == Y4M_MAGIC;

        let mut preset: Option<&'static Preset> = None;
        if !b_y4m && !config.force {
            let filepath = config
                .filepath
                .as_deref()
                .ok_or_else(|| VlcError::NotFound("no filepath and not YUV4MPEG2".to_string()))?;
            preset = Some(find_preset_by_path(filepath).ok_or_else(|| {
                VlcError::Unsupported(format!("unrecognized raw video extension: {filepath}"))
            })?);
        }

        let mut width: i32 = -1;
        let mut height: i32 = -1;
        let mut fps_num: u32 = 0;
        let mut fps_den: u32 = 1;
        let mut sar_num: u32 = 1;
        let mut sar_den: u32 = 1;
        let mut chroma = VlcFourcc(0);

        if let Some(p) = preset {
            width = p.width;
            height = p.height;
            fps_num = p.fps_num;
            fps_den = p.fps_den;
            sar_num = p.ar_num * (p.height as u32);
            sar_den = p.ar_den * (p.width as u32);
            chroma = p.chroma;
        }

        if b_y4m {
            let line = stream
                .read_line()?
                .ok_or_else(|| VlcError::Generic("unexpected EOF reading YUV4MPEG2 header".to_string()))?;
            let y4m = parse_y4m_header(&line)?;
            if let Some(w) = y4m.width {
                width = w;
            }
            if let Some(h) = y4m.height {
                height = h;
            }
            if let Some((fn_, fd)) = y4m.fps {
                fps_num = fn_;
                fps_den = fd;
            }
            if let Some((sn, sd)) = y4m.sar {
                sar_num = sn;
                sar_den = sd;
            } else {
                sar_num = 1;
                sar_den = 1;
            }
            if let Some(c) = y4m.chroma {
                chroma = c;
            }
        }

        if config.width != 0 {
            width = config.width;
        }
        if config.height != 0 {
            height = config.height;
        }

        if let Some(ref chroma_str) = config.chroma {
            if !chroma_str.is_empty() {
                let bytes = chroma_str.as_bytes();
                if bytes.len() != 4 {
                    return Err(VlcError::InvalidArg(format!(
                        "Invalid fourcc format/chroma specification {chroma_str} expecting four characters eg, UYVY"
                    )));
                }
                chroma = VlcFourcc::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            }
        }

        if let Some(ref fps_str) = config.fps {
            if !fps_str.trim().is_empty() {
                match parse_urational(fps_str) {
                    Ok((n, d)) => {
                        fps_num = n;
                        fps_den = d;
                    }
                    Err(_) => {
                        fps_num = 0;
                        fps_den = 1;
                    }
                }
            }
        }

        if let Some(ref ar_str) = config.aspect_ratio {
            if !ar_str.trim().is_empty() {
                match parse_urational(ar_str) {
                    Ok((n, d)) => {
                        sar_num = n;
                        sar_den = d;
                    }
                    Err(_) => {
                        sar_num = 1;
                        sar_den = 1;
                    }
                }
            }
        }

        if width <= 0 || height <= 0 {
            return Err(VlcError::InvalidArg(
                "width and height must be strictly positive.".to_string(),
            ));
        }
        if fps_num == 0 || fps_den == 0 {
            return Err(VlcError::InvalidArg(
                "invalid or no framerate specified.".to_string(),
            ));
        }
        if chroma == VlcFourcc(0) {
            return Err(VlcError::InvalidArg(
                "invalid or no chroma specified.".to_string(),
            ));
        }

        if sar_num == 0 || sar_den == 0 {
            sar_num = 1;
            sar_den = 1;
        }

        let u_width = width as u32;
        let u_height = height as u32;

        let mut video =
            VideoFormat::setup(chroma, u_width, u_height, u_width, u_height, sar_num, sar_den);
        let (frame_rate, frame_rate_base) = vlc_ureduce(fps_num as u64, fps_den as u64, 0);
        video.frame_rate = frame_rate;
        video.frame_rate_base = frame_rate_base;

        let mut pcr = DateT::new(frame_rate, frame_rate_base);
        pcr.set(VLC_TICK_0);

        let dsc = get_chroma_description(video.chroma)
            .ok_or_else(|| VlcError::Unsupported(format!("Unsupported chroma {}", video.chroma)))?;
        let frame_size = compute_frame_size(u_width, u_height, dsc)?;

        let fmt_video = EsFormat::new_video(chroma, video);

        Ok(Self {
            frame_size,
            fmt_video,
            pcr,
            b_y4m,
        })
    }

    /// Reads and outputs the next video frame (`Demux` in `rawvid.c`).
    pub fn demux<S: RawVidStream>(&mut self, stream: &mut S) -> VlcResult<DemuxPacket> {
        let i_pcr = self.pcr.get();

        if self.b_y4m {
            let mut magic = [0u8; 5];
            if stream.read(&mut magic)? != 5 {
                return Ok(DemuxPacket::Eof { pcr: i_pcr });
            }
            let mut b = [0u8; 1];
            loop {
                if stream.read(&mut b)? < 1 {
                    return Ok(DemuxPacket::Eof { pcr: i_pcr });
                }
                if b[0] == 0x0a {
                    break;
                }
            }
        }

        let Some(mut frame) = stream.read_block(self.frame_size)? else {
            return Ok(DemuxPacket::Eof { pcr: i_pcr });
        };

        frame.dts = i_pcr;
        frame.pts = i_pcr;
        self.pcr.increment(1);

        Ok(DemuxPacket::Frame { pcr: i_pcr, frame })
    }

    /// Handles demux control queries (`Control` / `demux_vaControlHelper` in `rawvid.c`).
    pub fn control<S: RawVidStream>(
        &mut self,
        stream: &mut S,
        query: DemuxQuery,
    ) -> VlcResult<DemuxControlValue> {
        let bps = self.bitrate_bps();

        match query {
            DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(stream.can_seek())),
            DemuxQuery::GetPosition => {
                let pos = match stream.size() {
                    Some(sz) if sz > 0 => (stream.tell() as f64) / (sz as f64),
                    _ => 0.0,
                };
                Ok(DemuxControlValue::Position(pos.clamp(0.0, 1.0)))
            }
            DemuxQuery::SetPosition(pos) => {
                if !stream.can_seek() {
                    return Err(VlcError::Unsupported("stream is not seekable".to_string()));
                }
                let sz = stream
                    .size()
                    .ok_or_else(|| VlcError::Unsupported("unknown stream size".to_string()))?;
                let clamped = pos.clamp(0.0, 1.0);
                let raw_offset = (sz as f64 * clamped) as u64;
                let align = self.frame_size.max(1) as u64;
                let aligned = (raw_offset / align) * align;
                stream.seek(aligned)?;
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::GetLength => {
                if bps <= 0 {
                    return Ok(DemuxControlValue::Tick(VLC_TICK_INVALID));
                }
                let Some(sz) = stream.size() else {
                    return Ok(DemuxControlValue::Tick(VLC_TICK_INVALID));
                };
                let ticks = ((sz as i128) * 8 * (CLOCK_FREQ as i128)) / (bps as i128);
                Ok(DemuxControlValue::Tick(ticks as VlcTick))
            }
            DemuxQuery::GetTime => {
                if bps <= 0 {
                    return Ok(DemuxControlValue::Tick(VLC_TICK_INVALID));
                }
                let ticks = ((stream.tell() as i128) * 8 * (CLOCK_FREQ as i128)) / (bps as i128);
                Ok(DemuxControlValue::Tick(ticks as VlcTick))
            }
            DemuxQuery::SetTime(time) => {
                if !stream.can_seek() || bps <= 0 {
                    return Err(VlcError::Unsupported("cannot seek by time".to_string()));
                }
                let time_nonneg = time.max(0) as i128;
                let byte_pos = (time_nonneg * (bps as i128)) / (8 * (CLOCK_FREQ as i128));
                let align = self.frame_size.max(1) as i128;
                let aligned = ((byte_pos / align) * align) as u64;
                stream.seek(aligned)?;
                Ok(DemuxControlValue::Ack)
            }
            DemuxQuery::GetFps => {
                let fps = if self.pcr.divider_den == 0 {
                    0.0
                } else {
                    self.pcr.divider_num as f64 / self.pcr.divider_den as f64
                };
                Ok(DemuxControlValue::Fps(fps))
            }
        }
    }

    pub const fn frame_size(&self) -> usize {
        self.frame_size
    }

    pub const fn video_format(&self) -> &EsFormat {
        &self.fmt_video
    }

    pub const fn is_y4m(&self) -> bool {
        self.b_y4m
    }

    pub const fn pcr(&self) -> &DateT {
        &self.pcr
    }

    /// Computes bitrate in bits/sec using 64-bit arithmetic
    /// (`8LL * frame_size * divider_num / divider_den`).
    pub const fn bitrate_bps(&self) -> i64 {
        if self.pcr.divider_den == 0 {
            return 0;
        }
        (8_i128 * (self.frame_size as i128) * (self.pcr.divider_num as i128)
            / (self.pcr.divider_den as i128)) as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_preset_lookup_and_frame_sizes() {
        let qcif = find_preset_by_path("clip.QCIF").expect("qcif preset");
        assert_eq!(qcif.width, 176);
        assert_eq!(qcif.height, 144);
        assert_eq!(qcif.chroma, VLC_CODEC_YV12);

        let dsc = get_chroma_description(VLC_CODEC_I420).unwrap();
        let sz_qcif = compute_frame_size(176, 144, dsc).unwrap();
        assert_eq!(sz_qcif, 176 * 144 * 3 / 2);

        // Odd dimensions round up chroma planes per (w + den - 1) / den.
        let sz_odd = compute_frame_size(3, 3, dsc).unwrap();
        assert_eq!(sz_odd, 9 + 4 + 4);
    }

    #[test]
    fn test_y4m_header_parse_and_demux_roundtrip() {
        let mut data = b"YUV4MPEG2 W4 H2 F30000:1001 Ip A4:3 C420mpeg2\n".to_vec();
        // Frame 1: 4x2 I420 = 8 + 2 + 2 = 12 bytes
        data.extend_from_slice(b"FRAME\n");
        data.extend_from_slice(&[1u8; 12]);
        // Frame 2 with optional frame parameters before newline
        data.extend_from_slice(b"FRAME Xmeta=1\n");
        data.extend_from_slice(&[2u8; 12]);

        let mut stream = CursorStream::from_vec(data);
        let mut demuxer = RawVidDemuxer::open(&mut stream, &RawVidConfig::default()).unwrap();

        assert!(demuxer.is_y4m());
        assert_eq!(demuxer.frame_size(), 12);
        assert_eq!(demuxer.video_format().video.chroma, VLC_CODEC_I420);
        assert_eq!(demuxer.video_format().video.frame_rate, 30000);
        assert_eq!(demuxer.video_format().video.frame_rate_base, 1001);
        assert_eq!(demuxer.video_format().video.sar_num, 4);
        assert_eq!(demuxer.video_format().video.sar_den, 3);

        match demuxer.demux(&mut stream).unwrap() {
            DemuxPacket::Frame { pcr, frame } => {
                assert_eq!(pcr, VLC_TICK_0);
                assert_eq!(frame.pts, VLC_TICK_0);
                assert_eq!(frame.data, vec![1u8; 12]);
            }
            DemuxPacket::Eof { .. } => panic!("expected frame 1"),
        }

        match demuxer.demux(&mut stream).unwrap() {
            DemuxPacket::Frame { pcr, frame } => {
                assert_eq!(pcr, VLC_TICK_0 + 33_366);
                assert_eq!(frame.data, vec![2u8; 12]);
            }
            DemuxPacket::Eof { .. } => panic!("expected frame 2"),
        }

        assert!(matches!(
            demuxer.demux(&mut stream).unwrap(),
            DemuxPacket::Eof { .. }
        ));
    }

    #[test]
    fn test_raw_preset_overrides_and_64bit_bitrate() {
        // Verify 1080p50 4:4:4 bitrate exceeds i32::MAX (see rawvid.c line 435).
        let cfg = RawVidConfig {
            filepath: Some("test.cif".to_string()),
            force: false,
            fps: Some("50".to_string()),
            width: 1920,
            height: 1080,
            chroma: Some("I444".to_string()),
            aspect_ratio: Some("16:9".to_string()),
        };
        let frame_bytes = 1920 * 1080 * 3;
        let mut stream = CursorStream::from_vec(vec![0u8; frame_bytes]);
        let mut demuxer = RawVidDemuxer::open(&mut stream, &cfg).unwrap();

        assert!(!demuxer.is_y4m());
        assert_eq!(demuxer.frame_size(), frame_bytes);
        assert_eq!(
            demuxer.bitrate_bps(),
            8_i64 * (frame_bytes as i64) * 50
        );
        assert!(demuxer.bitrate_bps() > i32::MAX as i64);

        let len = demuxer.control(&mut stream, DemuxQuery::GetLength).unwrap();
        assert_eq!(len, DemuxControlValue::Tick(vlc_tick_from_ms(20)));
    }

    #[test]
    fn test_date_t_drift_free_and_rational_parse() {
        let mut pcr = DateT::new(30000, 1001);
        pcr.set(VLC_TICK_0);
        for _ in 0..3 {
            pcr.increment(1);
        }
        assert_eq!(pcr.get(), VLC_TICK_0 + 100_100);
        assert_eq!(pcr.remainder, 0);

        assert_eq!(parse_urational("29.97").unwrap(), (2997, 100));
        assert_eq!(parse_urational("30000/1001").unwrap(), (30000, 1001));
        assert_eq!(parse_urational("16:9").unwrap(), (16, 9));
        assert!(parse_urational("1/0").is_err());
    }
}
