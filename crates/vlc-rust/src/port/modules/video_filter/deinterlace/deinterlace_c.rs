//! Pure-Rust port of VLC's `modules/video_filter/deinterlace/deinterlace.c`.
//!
//! Upstream source: `videolan/vlc` — `modules/video_filter/deinterlace/deinterlace.c`
//! Copyright (C) 2000-2011 VLC authors and VideoLAN.
//! Licensed under GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use std::collections::HashMap;
use std::collections::VecDeque;

use crate::prelude::*;

// =============================================================================
// Module descriptor constants (`deinterlace.c` / `deinterlace.h` / `algo_phosphor.h`)
// =============================================================================

pub const MODE_TEXT: &str = "Deinterlace mode";
pub const SOUT_MODE_TEXT: &str = "Streaming deinterlace mode";
pub const SOUT_MODE_LONGTEXT: &str = "Deinterlace method to use for streaming.";
pub const FILTER_CFG_PREFIX: &str = "sout-deinterlace-";

pub const PHOSPHOR_CHROMA_TEXT: &str = "Phosphor chroma mode for 4:2:0 input";
pub const PHOSPHOR_CHROMA_LONGTEXT: &str = "\
Choose handling for colours in those output frames that fall across input frame boundaries. \n\
\n\
Latest: take chroma from new (bright) field only. Good for interlaced input, such as videos from a camcorder. \n\
\n\
AltLine: take chroma line 1 from top field, line 2 from bottom field, etc. \n\
Default, good for NTSC telecined input (anime DVDs, etc.). \n\
\n\
Blend: average input field chromas. May distort the colours of the new (bright) field, too. \n\
\n\
Upconvert: output in 4:2:2 format (independent chroma for each field). Best simulation, but requires more CPU and memory bandwidth.";

pub const PHOSPHOR_DIMMER_TEXT: &str = "Phosphor old field dimmer strength";
pub const PHOSPHOR_DIMMER_LONGTEXT: &str = "\
This controls the strength of the darkening filter that simulates CRT TV \
phosphor light decay for the old field in the Phosphor framerate doubler. \
Default: Low.";

/// Available deinterlace modes (`mode_list` in `deinterlace.h`).
pub const MODE_LIST: &[&str] = &[
    "discard",
    "blend",
    "mean",
    "bob",
    "linear",
    "x",
    "yadif",
    "yadif2x",
    "phosphor",
    "ivtc",
];

/// User labels for the available deinterlace modes (`mode_list_text` in `deinterlace.h`).
pub const MODE_LIST_TEXT: &[&str] = &[
    "Discard",
    "Blend",
    "Mean",
    "Bob",
    "Linear",
    "X",
    "Yadif",
    "Yadif (2x)",
    "Phosphor",
    "Film NTSC (IVTC)",
];

/// Available config options for the deinterlacer module (`ppsz_filter_options`).
pub const FILTER_OPTIONS: &[&str] = &["mode", "phosphor-chroma", "phosphor-dimmer"];

/// Valid Phosphor 4:2:0 chroma handling modes (`phosphor_chroma_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum PhosphorChroma {
    Latest = 1,
    #[default]
    AltLine = 2,
    Blend = 3,
    Upconvert = 4,
}

impl PhosphorChroma {
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            1 => Some(Self::Latest),
            2 => Some(Self::AltLine),
            3 => Some(Self::Blend),
            4 => Some(Self::Upconvert),
            _ => None,
        }
    }
}

pub const PHOSPHOR_CHROMA_LIST: &[i32] = &[
    PhosphorChroma::Latest as i32,
    PhosphorChroma::AltLine as i32,
    PhosphorChroma::Blend as i32,
    PhosphorChroma::Upconvert as i32,
];

pub const PHOSPHOR_CHROMA_LIST_TEXT: &[&str] = &["Latest", "AltLine", "Blend", "Upconvert"];

pub const PHOSPHOR_DIMMER_LIST: &[i32] = &[1, 2, 3, 4];
pub const PHOSPHOR_DIMMER_LIST_TEXT: &[&str] = &["Off", "Low", "Medium", "High"];

// =============================================================================
// Core FourCC and video/picture primitives used by `deinterlace.c`
// =============================================================================

pub const VLC_CODEC_YV12: VlcFourcc = VlcFourcc::from_bytes(*b"YV12");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I09L");
pub const VLC_CODEC_I420_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I09B");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I0AB");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I420_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I0CB");
pub const VLC_CODEC_I420_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I0FL");
pub const VLC_CODEC_I420_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I0FB");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I29L");
pub const VLC_CODEC_I422_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I29B");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I2AB");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I422_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I2CB");
pub const VLC_CODEC_I422_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I2FL");
pub const VLC_CODEC_I422_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I2FB");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_9L: VlcFourcc = VlcFourcc::from_bytes(*b"I49L");
pub const VLC_CODEC_I444_9B: VlcFourcc = VlcFourcc::from_bytes(*b"I49B");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_10B: VlcFourcc = VlcFourcc::from_bytes(*b"I4AB");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");
pub const VLC_CODEC_I444_12B: VlcFourcc = VlcFourcc::from_bytes(*b"I4CB");
pub const VLC_CODEC_I444_16L: VlcFourcc = VlcFourcc::from_bytes(*b"I4FL");
pub const VLC_CODEC_I444_16B: VlcFourcc = VlcFourcc::from_bytes(*b"I4FB");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_NV21: VlcFourcc = VlcFourcc::from_bytes(*b"NV21");
pub const VLC_CODEC_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"UYVY");
pub const VLC_CODEC_VYUY: VlcFourcc = VlcFourcc::from_bytes(*b"VYUY");
pub const VLC_CODEC_YUYV: VlcFourcc = VlcFourcc::from_bytes(*b"YUY2");
pub const VLC_CODEC_YVYU: VlcFourcc = VlcFourcc::from_bytes(*b"YVYU");

/// Plane sampling ratios (`vlc_chroma_description_t::p[i]`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PlaneChromaRatio {
    pub w: VlcRational,
    pub h: VlcRational,
}

/// Chroma layout description (`vlc_chroma_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcChromaDescription {
    pub plane_count: u32,
    pub p: [PlaneChromaRatio; 4],
    pub pixel_size: u32,
    pub pixel_bits: u32,
}

const fn ratio(num: u32, den: u32) -> VlcRational {
    VlcRational::new(num, den)
}

const PLANAR_420_8: VlcChromaDescription = VlcChromaDescription {
    plane_count: 3,
    p: [
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 2), h: ratio(1, 2) },
        PlaneChromaRatio { w: ratio(1, 2), h: ratio(1, 2) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const fn planar_420_16(bits: u32) -> VlcChromaDescription {
    VlcChromaDescription {
        plane_count: 3,
        p: PLANAR_420_8.p,
        pixel_size: 2,
        pixel_bits: bits,
    }
}

const PLANAR_422_8: VlcChromaDescription = VlcChromaDescription {
    plane_count: 3,
    p: [
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 2), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 2), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const fn planar_422_16(bits: u32) -> VlcChromaDescription {
    VlcChromaDescription {
        plane_count: 3,
        p: PLANAR_422_8.p,
        pixel_size: 2,
        pixel_bits: bits,
    }
}

const PLANAR_444_8: VlcChromaDescription = VlcChromaDescription {
    plane_count: 3,
    p: [
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const fn planar_444_16(bits: u32) -> VlcChromaDescription {
    VlcChromaDescription {
        plane_count: 3,
        p: PLANAR_444_8.p,
        pixel_size: 2,
        pixel_bits: bits,
    }
}

const SEMIPLANAR_420_8: VlcChromaDescription = VlcChromaDescription {
    plane_count: 2,
    p: [
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(1, 2), h: ratio(1, 2) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
    ],
    pixel_size: 1,
    pixel_bits: 8,
};

const PACKED_422_8: VlcChromaDescription = VlcChromaDescription {
    plane_count: 1,
    p: [
        PlaneChromaRatio { w: ratio(1, 1), h: ratio(1, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
        PlaneChromaRatio { w: ratio(0, 1), h: ratio(0, 1) },
    ],
    pixel_size: 2,
    pixel_bits: 16,
};

/// Mirrors `vlc_fourcc_GetChromaDescription()` for YUV chromas relevant to deinterlace.
pub fn vlc_fourcc_get_chroma_description(fourcc: VlcFourcc) -> Option<VlcChromaDescription> {
    if fourcc == VLC_CODEC_I420 || fourcc == VLC_CODEC_YV12 {
        Some(PLANAR_420_8)
    } else if fourcc == VLC_CODEC_I420_9L || fourcc == VLC_CODEC_I420_9B {
        Some(planar_420_16(9))
    } else if fourcc == VLC_CODEC_I420_10L || fourcc == VLC_CODEC_I420_10B {
        Some(planar_420_16(10))
    } else if fourcc == VLC_CODEC_I420_12L || fourcc == VLC_CODEC_I420_12B {
        Some(planar_420_16(12))
    } else if fourcc == VLC_CODEC_I420_16L || fourcc == VLC_CODEC_I420_16B {
        Some(planar_420_16(16))
    } else if fourcc == VLC_CODEC_I422 {
        Some(PLANAR_422_8)
    } else if fourcc == VLC_CODEC_I422_9L || fourcc == VLC_CODEC_I422_9B {
        Some(planar_422_16(9))
    } else if fourcc == VLC_CODEC_I422_10L || fourcc == VLC_CODEC_I422_10B {
        Some(planar_422_16(10))
    } else if fourcc == VLC_CODEC_I422_12L || fourcc == VLC_CODEC_I422_12B {
        Some(planar_422_16(12))
    } else if fourcc == VLC_CODEC_I422_16L || fourcc == VLC_CODEC_I422_16B {
        Some(planar_422_16(16))
    } else if fourcc == VLC_CODEC_I444 {
        Some(PLANAR_444_8)
    } else if fourcc == VLC_CODEC_I444_9L || fourcc == VLC_CODEC_I444_9B {
        Some(planar_444_16(9))
    } else if fourcc == VLC_CODEC_I444_10L || fourcc == VLC_CODEC_I444_10B {
        Some(planar_444_16(10))
    } else if fourcc == VLC_CODEC_I444_12L || fourcc == VLC_CODEC_I444_12B {
        Some(planar_444_16(12))
    } else if fourcc == VLC_CODEC_I444_16L || fourcc == VLC_CODEC_I444_16B {
        Some(planar_444_16(16))
    } else if fourcc == VLC_CODEC_NV12 || fourcc == VLC_CODEC_NV21 {
        Some(SEMIPLANAR_420_8)
    } else if fourcc == VLC_CODEC_YUYV
        || fourcc == VLC_CODEC_UYVY
        || fourcc == VLC_CODEC_YVYU
        || fourcc == VLC_CODEC_VYUY
    {
        Some(PACKED_422_8)
    } else {
        None
    }
}

/// Mirrors `vlc_fourcc_IsYUV()`.
pub fn vlc_fourcc_is_yuv(fourcc: VlcFourcc) -> bool {
    vlc_fourcc_get_chroma_description(fourcc).is_some()
}

/// Video format descriptor (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_x_offset: u32,
    pub i_y_offset: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            i_chroma: VLC_CODEC_I420,
            i_width: 0,
            i_height: 0,
            i_visible_width: 0,
            i_visible_height: 0,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 0,
            i_frame_rate_base: 1,
        }
    }
}

/// Mirrors `video_format_IsSameChroma()`.
pub fn video_format_is_same_chroma(f1: &VideoFormat, f2: &VideoFormat) -> bool {
    f1.i_chroma == f2.i_chroma
}

/// Picture plane buffer (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub i_lines: usize,
    pub i_pitch: usize,
    pub i_visible_lines: usize,
    pub i_visible_pitch: usize,
}

/// Video picture (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Picture {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub i_nb_fields: i32,
    pub b_top_field_first: bool,
    pub b_progressive: bool,
}

impl Picture {
    pub fn from_format(format: &VideoFormat) -> Self {
        let desc = vlc_fourcc_get_chroma_description(format.i_chroma);
        let mut planes = Vec::new();
        if let Some(d) = desc {
            for idx in 0..d.plane_count as usize {
                let ratio = d.p[idx];
                let w_den = ratio.w.den.max(1) as usize;
                let h_den = ratio.h.den.max(1) as usize;
                let line_bytes = (format.i_width as usize)
                    .saturating_mul(ratio.w.num as usize)
                    / w_den
                    * (d.pixel_size as usize);
                let lines = (format.i_height as usize)
                    .saturating_mul(ratio.h.num as usize)
                    / h_den;
                planes.push(PicturePlane {
                    pixels: vec![0u8; line_bytes.saturating_mul(lines)],
                    i_lines: lines,
                    i_pitch: line_bytes,
                    i_visible_lines: lines,
                    i_visible_pitch: line_bytes,
                });
            }
        }
        Self {
            format: format.clone(),
            planes,
            date: VLC_TICK_INVALID,
            i_nb_fields: 2,
            b_top_field_first: true,
            b_progressive: false,
        }
    }

    pub fn copy_properties_from(&mut self, src: &Picture) {
        self.date = src.date;
        self.i_nb_fields = src.i_nb_fields;
        self.b_top_field_first = src.b_top_field_first;
        self.b_progressive = src.b_progressive;
    }
}

/// Mouse event state (`vlc_mouse_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcMouse {
    pub i_x: i32,
    pub i_y: i32,
    pub i_pressed: i32,
    pub b_double_click: bool,
}

// =============================================================================
// Line-merging callbacks (`merge.h` / `merge.c` / `Probe`)
// =============================================================================

/// Signature matching `merge_cb`.
pub type MergeFn = fn(&mut [u8], &[u8], &[u8]);

/// Deinterlacing optimization callbacks (`struct deinterlace_functions`).
#[derive(Copy, Clone)]
pub struct DeinterlaceFunctions {
    /// Element-wise vector average: `[0]` for 8-bit, `[1]` for 16-bit.
    pub merges: [MergeFn; 2],
}

impl Default for DeinterlaceFunctions {
    fn default() -> Self {
        let mut funcs = Self {
            merges: [merge_8bit_generic, merge_16bit_generic],
        };
        probe(&mut funcs);
        funcs
    }
}

/// `Probe()` from `deinterlace.c`: registers generic 8-bit and 16-bit merge callbacks.
pub fn probe(funcs: &mut DeinterlaceFunctions) {
    funcs.merges[0] = merge_8bit_generic;
    funcs.merges[1] = merge_16bit_generic;
}

/// `Merge8BitGeneric`: rounded element-wise average `(s1 + s2 + 1) >> 1` for 8-bit samples.
pub fn merge_8bit_generic(dst: &mut [u8], s1: &[u8], s2: &[u8]) {
    let n = dst.len().min(s1.len()).min(s2.len());
    for i in 0..n {
        dst[i] = ((s1[i] as u16 + s2[i] as u16 + 1) >> 1) as u8;
    }
}

/// `Merge16BitGeneric`: rounded element-wise average `(s1 + s2 + 1) >> 1` for native-endian 16-bit samples.
pub fn merge_16bit_generic(dst: &mut [u8], s1: &[u8], s2: &[u8]) {
    let byte_len = dst.len().min(s1.len()).min(s2.len());
    let words = byte_len / 2;
    for w in 0..words {
        let off = w * 2;
        let a = u16::from_ne_bytes([s1[off], s1[off + 1]]);
        let b = u16::from_ne_bytes([s2[off], s2[off + 1]]);
        let avg = ((a as u32 + b as u32 + 1) >> 1) as u16;
        let bytes = avg.to_ne_bytes();
        dst[off] = bytes[0];
        dst[off + 1] = bytes[1];
    }
}

// =============================================================================
// Deinterlace context, algorithm tables & IVTC / Phosphor state
// =============================================================================

pub const METADATA_SIZE: usize = 3;
pub const HISTORY_SIZE: usize = 3;
pub const DEINTERLACE_DST_SIZE: usize = 3;
pub const CUSTOM_PTS: i32 = -1;

pub const IVTC_NUM_FIELD_PAIRS: usize = 7;
pub const IVTC_DETECTION_HISTORY_SIZE: usize = 3;
pub const IVTC_LATEST: usize = IVTC_DETECTION_HISTORY_SIZE - 1;

/// Metadata history entry (`metadata_history_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MetadataHistory {
    pub pi_date: VlcTick,
    pub pi_nb_fields: i32,
    pub pb_top_field_first: bool,
}

impl Default for MetadataHistory {
    fn default() -> Self {
        Self {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 2,
            pb_top_field_first: true,
        }
    }
}

/// Algorithm behaviour flags (`deinterlace_algo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DeinterlaceAlgo {
    pub b_double_rate: bool,
    pub b_use_frame_history: bool,
    pub b_custom_pts: bool,
    pub b_half_height: bool,
}

/// Algorithm-specific state for Phosphor (`phosphor_sys_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PhosphorSys {
    pub i_chroma_for_420: PhosphorChroma,
    pub i_dimmer_strength: i32,
}

/// Algorithm-specific state for IVTC (`ivtc_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct IvtcSys {
    pub i_mode: i32,
    pub i_old_mode: i32,
    pub i_cadence_pos: i32,
    pub i_tfd: i32,
    pub pi_scores: [i32; IVTC_NUM_FIELD_PAIRS],
    pub pi_motion: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_top_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_bot_rep: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_final_scores: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_s_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_s_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_raw: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_v_cadence_pos: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub pb_v_reliable: [bool; IVTC_DETECTION_HISTORY_SIZE],
    pub pi_cadence_pos_history: [i32; IVTC_DETECTION_HISTORY_SIZE],
    pub b_sequence_valid: bool,
    pub pb_all_progressives: [bool; IVTC_DETECTION_HISTORY_SIZE],
}

impl IvtcSys {
    /// Mirrors `IVTCClearState()`.
    pub fn clear(&mut self) {
        *self = Self::default();
        self.i_cadence_pos = -1;
        self.i_tfd = -1;
        self.pi_scores.fill(0);
        self.pi_motion.fill(0);
        self.pi_top_rep.fill(0);
        self.pi_bot_rep.fill(0);
        self.pi_final_scores.fill(0);
        self.pi_s_cadence_pos.fill(-1);
        self.pb_s_reliable.fill(false);
        self.pi_v_raw.fill(0);
        self.pi_v_cadence_pos.fill(-1);
        self.pb_v_reliable.fill(false);
        self.pi_cadence_pos_history.fill(-1);
        self.b_sequence_valid = false;
        self.pb_all_progressives.fill(false);
    }
}

/// Concrete deinterlace algorithm identifier.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DeinterlaceMethod {
    Discard,
    Bob,
    ProgressiveScan,
    Linear,
    Mean,
    Blend,
    Yadif,
    Yadif2x,
    X,
    Phosphor,
    Ivtc,
}

impl DeinterlaceMethod {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Discard => "discard",
            Self::Bob => "bob",
            Self::ProgressiveScan => "progressive-scan",
            Self::Linear => "linear",
            Self::Mean => "mean",
            Self::Blend => "blend",
            Self::Yadif => "yadif",
            Self::Yadif2x => "yadif2x",
            Self::X => "x",
            Self::Phosphor => "phosphor",
            Self::Ivtc => "ivtc",
        }
    }

    pub const fn is_ordered(self) -> bool {
        matches!(
            self,
            Self::Bob | Self::ProgressiveScan | Self::Linear | Self::Yadif2x | Self::Phosphor
        )
    }
}

/// Mode descriptor entry (`struct filter_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct FilterModeEntry {
    pub psz_mode: &'static str,
    pub method: DeinterlaceMethod,
    pub settings: DeinterlaceAlgo,
    pub can_pack: bool,
    pub b_high_bit_depth: bool,
}

/// Static mode table (`filter_mode[]` in `deinterlace.c`).
pub const FILTER_MODES: &[FilterModeEntry] = &[
    FilterModeEntry {
        psz_mode: "discard",
        method: DeinterlaceMethod::Discard,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: true,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "bob",
        method: DeinterlaceMethod::Bob,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "progressive-scan",
        method: DeinterlaceMethod::ProgressiveScan,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "linear",
        method: DeinterlaceMethod::Linear,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "mean",
        method: DeinterlaceMethod::Mean,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: true,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "blend",
        method: DeinterlaceMethod::Blend,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: true,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "yadif",
        method: DeinterlaceMethod::Yadif,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: true,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: false,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "yadif2x",
        method: DeinterlaceMethod::Yadif2x,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: true,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: false,
        b_high_bit_depth: true,
    },
    FilterModeEntry {
        psz_mode: "x",
        method: DeinterlaceMethod::X,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: false,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: false,
        b_high_bit_depth: false,
    },
    FilterModeEntry {
        psz_mode: "phosphor",
        method: DeinterlaceMethod::Phosphor,
        settings: DeinterlaceAlgo {
            b_double_rate: true,
            b_use_frame_history: true,
            b_custom_pts: false,
            b_half_height: false,
        },
        can_pack: false,
        b_high_bit_depth: false,
    },
    FilterModeEntry {
        psz_mode: "ivtc",
        method: DeinterlaceMethod::Ivtc,
        settings: DeinterlaceAlgo {
            b_double_rate: false,
            b_use_frame_history: true,
            b_custom_pts: true,
            b_half_height: false,
        },
        can_pack: false,
        b_high_bit_depth: false,
    },
];

/// Deinterlace runtime context (`struct deinterlace_ctx`).
#[derive(Debug, Clone)]
pub struct DeinterlaceContext {
    pub settings: DeinterlaceAlgo,
    pub meta: [MetadataHistory; METADATA_SIZE],
    pub i_frame_offset: i32,
    pub pp_history: VecDeque<Option<Picture>>,
    pub method: DeinterlaceMethod,
}

impl Default for DeinterlaceContext {
    fn default() -> Self {
        let mut ctx = Self {
            settings: DeinterlaceAlgo::default(),
            meta: [MetadataHistory::default(); METADATA_SIZE],
            i_frame_offset: 0,
            pp_history: VecDeque::from(vec![None; HISTORY_SIZE]),
            method: DeinterlaceMethod::Blend,
        };
        ctx.init();
        ctx
    }
}

impl DeinterlaceContext {
    /// Mirrors `InitDeinterlacingContext()`.
    pub fn init(&mut self) {
        self.settings = DeinterlaceAlgo::default();
        let default_meta = MetadataHistory {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 2,
            pb_top_field_first: true,
        };
        self.meta.fill(default_meta);
        self.i_frame_offset = 0;
        self.pp_history.clear();
        for _ in 0..HISTORY_SIZE {
            self.pp_history.push_back(None);
        }
    }

    /// Mirrors `FlushDeinterlacing()`.
    pub fn flush(&mut self) {
        let default_meta = MetadataHistory {
            pi_date: VLC_TICK_INVALID,
            pi_nb_fields: 2,
            pb_top_field_first: true,
        };
        self.meta.fill(default_meta);
        self.i_frame_offset = 0;
        self.pp_history.clear();
        for _ in 0..HISTORY_SIZE {
            self.pp_history.push_back(None);
        }
    }

    /// Mirrors `GetFieldDuration()`.
    pub fn get_field_duration(&self, fmt: &VideoFormat, pic: &Picture) -> VlcTick {
        let iend = METADATA_SIZE - 1;
        let mut first_valid = None;
        for (i, item) in self.meta.iter().enumerate().take(iend) {
            if item.pi_date != VLC_TICK_INVALID {
                first_valid = Some(i);
                break;
            }
        }
        if let Some(i) = first_valid {
            let mut fields_total: i64 = 0;
            for item in self.meta.iter().take(iend).skip(i) {
                fields_total += item.pi_nb_fields as i64;
            }
            if fields_total > 0 {
                return (pic.date - self.meta[i].pi_date) / fields_total;
            }
        } else if fmt.i_frame_rate > 0 {
            return (CLOCK_FREQ * fmt.i_frame_rate_base as i64) / fmt.i_frame_rate as i64;
        }
        0
    }

    /// Mirrors `GetDeinterlacingOutput()`.
    pub fn get_output_format(&self, src: &VideoFormat) -> VideoFormat {
        let mut dst = src.clone();
        if self.settings.b_half_height {
            dst.i_height /= 2;
            dst.i_visible_height /= 2;
            dst.i_y_offset /= 2;
            dst.i_sar_den *= 2;
        }
        if self.settings.b_double_rate {
            dst.i_frame_rate *= 2;
        }
        dst
    }
}

/// Top-level deinterlace subsystem state (`filter_sys_t` in `deinterlace.h`).
pub struct FilterSys {
    pub chroma: VlcChromaDescription,
    pub pf_merge: MergeFn,
    pub context: DeinterlaceContext,
    pub phosphor: PhosphorSys,
    pub ivtc: IvtcSys,
}

/// Module option map parsed via `config_ChainParse` / `var_Inherit*`.
#[derive(Debug, Clone, Default)]
pub struct DeinterlaceOptions {
    pub values: HashMap<String, VlcValue>,
}

impl DeinterlaceOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_mode(&mut self, mode: impl Into<String>) {
        self.values.insert(
            format!("{FILTER_CFG_PREFIX}mode"),
            VlcValue::String(mode.into()),
        );
    }

    pub fn set_phosphor_chroma(&mut self, mode: i64) {
        self.values.insert(
            format!("{FILTER_CFG_PREFIX}phosphor-chroma"),
            VlcValue::Int(mode),
        );
    }

    pub fn set_phosphor_dimmer(&mut self, strength: i64) {
        self.values.insert(
            format!("{FILTER_CFG_PREFIX}phosphor-dimmer"),
            VlcValue::Int(strength),
        );
    }

    /// Parses a VLC-style option chain (e.g. `mode=yadif,phosphor-chroma=2`).
    pub fn parse_chain(chain: &str) -> Self {
        let mut opts = Self::new();
        for token in chain.split([',', ':']).map(str::trim).filter(|s| !s.is_empty()) {
            if let Some((raw_k, raw_v)) = token.split_once('=') {
                let key = raw_k.trim();
                let val = raw_v.trim().trim_matches('"').trim_matches('\'');
                if !FILTER_OPTIONS.contains(&key) {
                    continue;
                }
                let prefixed = format!("{FILTER_CFG_PREFIX}{key}");
                match key {
                    "mode" => {
                        opts.values
                            .insert(prefixed, VlcValue::String(val.to_string()));
                    }
                    "phosphor-chroma" | "phosphor-dimmer" => {
                        if let Ok(parsed) = val.parse::<i64>() {
                            opts.values.insert(prefixed, VlcValue::Int(parsed));
                        }
                    }
                    _ => {}
                }
            }
        }
        opts
    }

    pub fn inherit_string(&self, name: &str) -> Option<&str> {
        match self.values.get(name) {
            Some(VlcValue::String(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    pub fn get_integer(&self, name: &str) -> Option<i64> {
        match self.values.get(name) {
            Some(VlcValue::Int(v)) => Some(*v),
            _ => None,
        }
    }
}

/// Deinterlace video filter instance (`filter_t` + `filter_sys_t`).
pub struct DeinterlaceFilter {
    pub fmt_in: VideoFormat,
    pub fmt_out: VideoFormat,
    pub out_codec: VlcFourcc,
    pub b_allow_fmt_out_change: bool,
    pub sys: FilterSys,
    pub debug_logs: Vec<String>,
    pub error_logs: Vec<String>,
}

impl DeinterlaceFilter {
    /// Mirrors `Open(filter_t *p_filter)` from `deinterlace.c`.
    pub fn open(
        fmt_in: VideoFormat,
        b_allow_fmt_out_change: bool,
        options: &DeinterlaceOptions,
    ) -> VlcResult<Self> {
        let fourcc = fmt_in.i_chroma;
        let chroma = match vlc_fourcc_get_chroma_description(fourcc) {
            Some(desc) if desc.pixel_size <= 2 => desc,
            _ => {
                return Err(VlcError::Unsupported(format!(
                    "unsupported chroma {fourcc}"
                )));
            }
        };

        let mut pixel_size = chroma.pixel_size;
        let mut packed = false;
        if chroma.plane_count != 3 {
            packed = true;
            if fourcc == VLC_CODEC_YUYV
                || fourcc == VLC_CODEC_UYVY
                || fourcc == VLC_CODEC_YVYU
                || fourcc == VLC_CODEC_VYUY
                || fourcc == VLC_CODEC_NV12
                || fourcc == VLC_CODEC_NV21
            {
                pixel_size = 1;
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported chroma {fourcc}"
                )));
            }
        }
        debug_assert!(vlc_fourcc_is_yuv(fourcc));

        let mut funcs = DeinterlaceFunctions::default();
        probe(&mut funcs);
        let merge_idx = (pixel_size.trailing_zeros() as usize).min(1);

        let mut sys = FilterSys {
            chroma,
            pf_merge: funcs.merges[merge_idx],
            context: DeinterlaceContext::default(),
            phosphor: PhosphorSys::default(),
            ivtc: IvtcSys::default(),
        };
        sys.context.init();

        let mut debug_logs = Vec::new();
        let mut error_logs = Vec::new();

        // VLC module default for `sout-deinterlace-mode` is `"blend"`.
        let psz_mode = options
            .inherit_string(&format!("{FILTER_CFG_PREFIX}mode"))
            .unwrap_or("blend");

        set_filter_method(
            &mut sys,
            Some(psz_mode),
            packed,
            &mut debug_logs,
            &mut error_logs,
        )?;

        sys.ivtc.clear();

        let mut fmt = sys.context.get_output_format(&fmt_in);

        if psz_mode == "phosphor" && sys.context.method == DeinterlaceMethod::Phosphor {
            let raw_c420 = options
                .get_integer(&format!("{FILTER_CFG_PREFIX}phosphor-chroma"))
                .unwrap_or(0) as i32;
            let c420 = match PhosphorChroma::from_i32(raw_c420) {
                Some(valid) => valid,
                None => {
                    debug_logs.push(
                        "Phosphor 4:2:0 input chroma mode not set or out of range (valid: 1, 2, 3 or 4), using default"
                            .to_string(),
                    );
                    PhosphorChroma::AltLine
                }
            };
            debug_logs.push(format!(
                "using Phosphor 4:2:0 input chroma mode {}",
                c420 as i32
            ));
            sys.phosphor.i_chroma_for_420 = c420;

            let mut i_dimmer = options
                .get_integer(&format!("{FILTER_CFG_PREFIX}phosphor-dimmer"))
                .unwrap_or(0) as i32;
            if !(1..=4).contains(&i_dimmer) {
                debug_logs.push(
                    "Phosphor dimmer strength not set or out of range (valid: 1, 2, 3 or 4), using default"
                        .to_string(),
                );
                i_dimmer = 2; // low
            }
            debug_logs.push(format!("using Phosphor dimmer strength {i_dimmer}"));
            sys.phosphor.i_dimmer_strength = i_dimmer - 1;

            if 2 * chroma.p[1].h.num == chroma.p[1].h.den
                && 2 * chroma.p[2].h.num == chroma.p[2].h.den
                && c420 == PhosphorChroma::Upconvert
            {
                fmt.i_chroma = VLC_CODEC_I422;
            }
        }

        if !b_allow_fmt_out_change
            && (!video_format_is_same_chroma(&fmt, &fmt_in) || fmt.i_height != fmt_in.i_height)
        {
            return Err(VlcError::Generic(
                "output format change disallowed by caller".to_string(),
            ));
        }

        let out_codec = fmt.i_chroma;
        debug_logs.push("deinterlacing".to_string());

        Ok(Self {
            fmt_in,
            fmt_out: fmt,
            out_codec,
            b_allow_fmt_out_change,
            sys,
            debug_logs,
            error_logs,
        })
    }

    /// Mirrors `GetOutputFormat()`.
    pub fn get_output_format(&self, src: &VideoFormat) -> VideoFormat {
        self.sys.context.get_output_format(src)
    }

    /// Mirrors `AllocPicture()`.
    pub fn alloc_picture(&self) -> Picture {
        Picture::from_format(&self.fmt_out)
    }

    /// Mirrors `Deinterlace()` / `DoDeinterlacing()`.
    pub fn deinterlace(&mut self, pic: Picture) -> Vec<Picture> {
        let mut out_pics: Vec<Picture> = Vec::with_capacity(DEINTERLACE_DST_SIZE);

        let mut dst0 = self.alloc_picture();
        dst0.copy_properties_from(&pic);
        out_pics.push(dst0);

        if self.sys.context.settings.b_use_frame_history {
            if self.sys.context.pp_history.len() >= HISTORY_SIZE {
                self.sys.context.pp_history.pop_front();
            }
            self.sys.context.pp_history.push_back(Some(pic.clone()));
        }

        for i in 1..METADATA_SIZE {
            self.sys.context.meta[i - 1] = self.sys.context.meta[i];
        }
        self.sys.context.meta[METADATA_SIZE - 1] = MetadataHistory {
            pi_date: pic.date,
            pi_nb_fields: pic.i_nb_fields,
            pb_top_field_first: pic.b_top_field_first,
        };

        let i_frame_offset = self.sys.context.i_frame_offset;
        let (b_top_field_first, i_nb_fields) = if i_frame_offset != CUSTOM_PTS {
            let idx = (METADATA_SIZE as i32 - 1 - i_frame_offset)
                .clamp(0, (METADATA_SIZE - 1) as i32) as usize;
            (
                self.sys.context.meta[idx].pb_top_field_first,
                self.sys.context.meta[idx].pi_nb_fields,
            )
        } else {
            debug_assert!(!self.sys.context.settings.b_double_rate);
            (pic.b_top_field_first, pic.i_nb_fields)
        };

        let mut double_rate_alloc_end = 0usize;
        if self.sys.context.settings.b_double_rate {
            let clamped_fields = i_nb_fields.max(1) as usize;
            double_rate_alloc_end = if clamped_fields > DEINTERLACE_DST_SIZE {
                self.error_logs.push(format!(
                    "Framerate doubler: output buffer too small; fields = {i_nb_fields}, buffer size = {DEINTERLACE_DST_SIZE}. Dropping the remaining fields."
                ));
                DEINTERLACE_DST_SIZE
            } else {
                clamped_fields
            };
            for _ in 1..double_rate_alloc_end {
                let mut extra = self.alloc_picture();
                extra.copy_properties_from(&pic);
                out_pics.push(extra);
            }
        }

        if !self.sys.context.settings.b_double_rate {
            if !self.render_single_pic(&mut out_pics[0], &pic) {
                return Vec::new();
            }
        } else {
            let tff = b_top_field_first;
            if !self.render_ordered(&mut out_pics[0], &pic, 0, (!tff) as i32) {
                return Vec::new();
            }
            if out_pics.len() > 1 {
                let _ = self.render_ordered(&mut out_pics[1], &pic, 1, tff as i32);
            }
            if out_pics.len() > 2 {
                let _ = self.render_ordered(&mut out_pics[2], &pic, 2, (!tff) as i32);
            }
        }

        if self.sys.context.settings.b_custom_pts {
            debug_assert!(self.sys.context.settings.b_use_frame_history);
            let h0 = self
                .sys
                .context
                .pp_history
                .front()
                .and_then(|p| p.as_ref())
                .is_some();
            let h1 = self
                .sys
                .context
                .pp_history
                .get(1)
                .and_then(|p| p.as_ref())
                .is_some();
            if h0 || h1 {
                self.sys.context.i_frame_offset = CUSTOM_PTS;
            }
        }

        if i_frame_offset != CUSTOM_PTS {
            let idx = (METADATA_SIZE as i32 - 1 - i_frame_offset)
                .clamp(0, (METADATA_SIZE - 1) as i32) as usize;
            let base_pts = self.sys.context.meta[idx].pi_date;
            out_pics[0].date = base_pts;

            if self.sys.context.settings.b_double_rate {
                let field_dur = self.sys.context.get_field_duration(&self.fmt_out, &pic);
                for (i, dst) in out_pics
                    .iter_mut()
                    .enumerate()
                    .take(double_rate_alloc_end)
                    .skip(1)
                {
                    dst.date = if base_pts != VLC_TICK_INVALID {
                        base_pts + (i as i64) * field_dur
                    } else {
                        VLC_TICK_INVALID
                    };
                }
            }
        }

        for dst in &mut out_pics {
            dst.b_progressive = true;
            dst.i_nb_fields = 2;
        }

        out_pics
    }

    /// Mirrors `Flush()`.
    pub fn flush(&mut self) {
        self.sys.context.flush();
        self.sys.ivtc.clear();
    }

    /// Mirrors `Mouse()`: doubles vertical coordinate when half-height mode is active.
    pub fn mouse(&self, mouse: &mut VlcMouse, _old: Option<&VlcMouse>) -> VlcResult<()> {
        if self.sys.context.settings.b_half_height {
            mouse.i_y *= 2;
        }
        Ok(())
    }

    /// Mirrors `Close()`.
    pub fn close(mut self) {
        self.flush();
    }

    fn render_single_pic(&mut self, dst: &mut Picture, src: &Picture) -> bool {
        let merge = self.sys.pf_merge;
        match self.sys.context.method {
            DeinterlaceMethod::Discard => {
                render_discard(dst, src);
                true
            }
            DeinterlaceMethod::Mean => {
                render_mean(dst, src, merge);
                true
            }
            DeinterlaceMethod::Blend | DeinterlaceMethod::X | DeinterlaceMethod::Yadif => {
                render_blend(dst, src, merge);
                true
            }
            DeinterlaceMethod::Ivtc => {
                // In IVTC mode, keep every non-dropped frame using progressive composition.
                self.sys.ivtc.i_cadence_pos = (self.sys.ivtc.i_cadence_pos + 1) % 5;
                if self.sys.ivtc.i_cadence_pos == 3 && self.sys.ivtc.b_sequence_valid {
                    return false;
                }
                render_blend(dst, src, merge);
                true
            }
            _ => {
                render_blend(dst, src, merge);
                true
            }
        }
    }

    fn render_ordered(
        &self,
        dst: &mut Picture,
        src: &Picture,
        _order: i32,
        i_field: i32,
    ) -> bool {
        let merge = self.sys.pf_merge;
        match self.sys.context.method {
            DeinterlaceMethod::Bob | DeinterlaceMethod::ProgressiveScan => {
                render_bob(dst, src, i_field);
                true
            }
            DeinterlaceMethod::Linear
            | DeinterlaceMethod::Yadif2x
            | DeinterlaceMethod::Phosphor => {
                render_linear(dst, src, i_field, merge);
                true
            }
            _ => {
                render_bob(dst, src, i_field);
                true
            }
        }
    }
}

/// Mirrors `SetFilterMethod()` from `deinterlace.c`.
pub fn set_filter_method(
    sys: &mut FilterSys,
    mode: Option<&str>,
    pack: bool,
    debug_logs: &mut Vec<String>,
    error_logs: &mut Vec<String>,
) -> VlcResult<()> {
    let resolved = match mode {
        None | Some("auto") => "x",
        Some(m) => m,
    };

    for entry in FILTER_MODES {
        if resolved == entry.psz_mode {
            if pack && !entry.can_pack {
                error_logs.push(format!(
                    "unknown or incompatible deinterlace mode \"{resolved}\" for packed format"
                ));
                return set_filter_method(sys, Some("blend"), pack, debug_logs, error_logs);
            }
            if sys.chroma.pixel_size > 1 && !entry.b_high_bit_depth {
                error_logs.push(format!(
                    "unknown or incompatible deinterlace mode \"{resolved}\" for high depth format"
                ));
                return set_filter_method(sys, Some("blend"), pack, debug_logs, error_logs);
            }

            debug_logs.push(format!("using {resolved} deinterlace method"));
            sys.context.settings = entry.settings;
            sys.context.method = entry.method;
            return Ok(());
        }
    }

    Err(VlcError::Generic(format!(
        "unknown deinterlace mode \"{resolved}\""
    )))
}

// =============================================================================
// Safe line-based deinterlace plane kernels
// =============================================================================

fn render_discard(dst: &mut Picture, src: &Picture) {
    for (dp, sp) in dst.planes.iter_mut().zip(src.planes.iter()) {
        let copy_bytes = dp.i_visible_pitch.min(sp.i_visible_pitch);
        for y in 0..dp.i_visible_lines {
            let src_y = y * 2;
            if src_y >= sp.i_lines {
                break;
            }
            let s_off = src_y * sp.i_pitch;
            let d_off = y * dp.i_pitch;
            dp.pixels[d_off..d_off + copy_bytes]
                .copy_from_slice(&sp.pixels[s_off..s_off + copy_bytes]);
        }
    }
}

fn render_mean(dst: &mut Picture, src: &Picture, merge: MergeFn) {
    for (dp, sp) in dst.planes.iter_mut().zip(src.planes.iter()) {
        let copy_bytes = dp.i_visible_pitch.min(sp.i_visible_pitch);
        for y in 0..dp.i_visible_lines {
            let s_y0 = y * 2;
            let s_y1 = s_y0 + 1;
            let d_off = y * dp.i_pitch;
            if s_y1 < sp.i_lines {
                let s0 = s_y0 * sp.i_pitch;
                let s1 = s_y1 * sp.i_pitch;
                merge(
                    &mut dp.pixels[d_off..d_off + copy_bytes],
                    &sp.pixels[s0..s0 + copy_bytes],
                    &sp.pixels[s1..s1 + copy_bytes],
                );
            } else if s_y0 < sp.i_lines {
                let s0 = s_y0 * sp.i_pitch;
                dp.pixels[d_off..d_off + copy_bytes]
                    .copy_from_slice(&sp.pixels[s0..s0 + copy_bytes]);
            }
        }
    }
}

fn render_blend(dst: &mut Picture, src: &Picture, merge: MergeFn) {
    for (dp, sp) in dst.planes.iter_mut().zip(src.planes.iter()) {
        let lines = dp.i_visible_lines.min(sp.i_visible_lines);
        let copy_bytes = dp.i_visible_pitch.min(sp.i_visible_pitch);
        if lines == 0 || copy_bytes == 0 {
            continue;
        }
        dp.pixels[..copy_bytes].copy_from_slice(&sp.pixels[..copy_bytes]);
        for y in 1..lines {
            let d_off = y * dp.i_pitch;
            let s_cur = y * sp.i_pitch;
            let s_prev = (y - 1) * sp.i_pitch;
            merge(
                &mut dp.pixels[d_off..d_off + copy_bytes],
                &sp.pixels[s_prev..s_prev + copy_bytes],
                &sp.pixels[s_cur..s_cur + copy_bytes],
            );
        }
    }
}

fn render_bob(dst: &mut Picture, src: &Picture, field: i32) {
    let field_offset = if field != 0 { 1 } else { 0 };
    for (dp, sp) in dst.planes.iter_mut().zip(src.planes.iter()) {
        let lines = dp.i_visible_lines.min(sp.i_visible_lines);
        let copy_bytes = dp.i_visible_pitch.min(sp.i_visible_pitch);
        for y in 0..lines {
            let src_y = ((y & !1) + field_offset).min(sp.i_lines.saturating_sub(1));
            let d_off = y * dp.i_pitch;
            let s_off = src_y * sp.i_pitch;
            dp.pixels[d_off..d_off + copy_bytes]
                .copy_from_slice(&sp.pixels[s_off..s_off + copy_bytes]);
        }
    }
}

fn render_linear(dst: &mut Picture, src: &Picture, field: i32, merge: MergeFn) {
    let field_offset = if field != 0 { 1 } else { 0 };
    for (dp, sp) in dst.planes.iter_mut().zip(src.planes.iter()) {
        let lines = dp.i_visible_lines.min(sp.i_visible_lines);
        let copy_bytes = dp.i_visible_pitch.min(sp.i_visible_pitch);
        for y in 0..lines {
            let d_off = y * dp.i_pitch;
            if (y & 1) == field_offset {
                let s_off = y * sp.i_pitch;
                dp.pixels[d_off..d_off + copy_bytes]
                    .copy_from_slice(&sp.pixels[s_off..s_off + copy_bytes]);
            } else {
                let prev_y = y.saturating_sub(1);
                let next_y = (y + 1).min(sp.i_lines.saturating_sub(1));
                let s0 = prev_y * sp.i_pitch;
                let s1 = next_y * sp.i_pitch;
                merge(
                    &mut dp.pixels[d_off..d_off + copy_bytes],
                    &sp.pixels[s0..s0 + copy_bytes],
                    &sp.pixels[s1..s1 + copy_bytes],
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_format(fourcc: VlcFourcc, width: u32, height: u32) -> VideoFormat {
        VideoFormat {
            i_chroma: fourcc,
            i_width: width,
            i_height: height,
            i_visible_width: width,
            i_visible_height: height,
            i_x_offset: 0,
            i_y_offset: 0,
            i_sar_num: 1,
            i_sar_den: 1,
            i_frame_rate: 30000,
            i_frame_rate_base: 1001,
        }
    }

    #[test]
    fn open_packed_and_high_depth_fallback_to_blend() {
        // Packed YUYV with non-packable mode "yadif" falls back to "blend"
        let mut opts = DeinterlaceOptions::new();
        opts.set_mode("yadif");
        let f_packed =
            DeinterlaceFilter::open(test_format(VLC_CODEC_YUYV, 16, 16), true, &opts)
                .expect("packed YUYV should open via blend fallback");
        assert_eq!(f_packed.sys.context.method, DeinterlaceMethod::Blend);
        assert!(!f_packed.error_logs.is_empty());

        // High bit-depth I420_10L with non-high-bit-depth mode "x" falls back to "blend"
        opts.set_mode("x");
        let f_10bit =
            DeinterlaceFilter::open(test_format(VLC_CODEC_I420_10L, 16, 16), true, &opts)
                .expect("10-bit I420 should open via blend fallback");
        assert_eq!(f_10bit.sys.context.method, DeinterlaceMethod::Blend);
        assert_eq!(f_10bit.fmt_out.i_chroma, VLC_CODEC_I420_10L);
    }

    #[test]
    fn open_phosphor_upconvert_changes_420_to_i422_and_respects_fmt_guard() {
        let mut opts = DeinterlaceOptions::new();
        opts.set_mode("phosphor");
        opts.set_phosphor_chroma(PhosphorChroma::Upconvert as i64);
        opts.set_phosphor_dimmer(3);

        let fmt_in = test_format(VLC_CODEC_I420, 16, 16);
        let f = DeinterlaceFilter::open(fmt_in.clone(), true, &opts)
            .expect("phosphor upconvert should open when format change is allowed");
        assert_eq!(f.fmt_out.i_chroma, VLC_CODEC_I422);
        assert_eq!(f.out_codec, VLC_CODEC_I422);
        assert_eq!(f.fmt_out.i_frame_rate, 60000);
        assert_eq!(f.sys.phosphor.i_chroma_for_420, PhosphorChroma::Upconvert);
        assert_eq!(f.sys.phosphor.i_dimmer_strength, 2);

        // Disallowing fmt_out change must fail for I420 -> I422
        let err = DeinterlaceFilter::open(fmt_in, false, &opts);
        assert!(err.is_err());
    }

    #[test]
    fn half_height_mouse_scaling_and_output_geometry() {
        let opts = DeinterlaceOptions::parse_chain("mode=discard");
        let fmt_in = test_format(VLC_CODEC_I420, 32, 24);
        let f = DeinterlaceFilter::open(fmt_in, true, &opts)
            .expect("discard mode should open");
        assert_eq!(f.fmt_out.i_height, 12);
        assert_eq!(f.fmt_out.i_visible_height, 12);
        assert_eq!(f.fmt_out.i_sar_den, 2);

        let mut mouse = VlcMouse {
            i_x: 10,
            i_y: 5,
            i_pressed: 1,
            b_double_click: false,
        };
        f.mouse(&mut mouse, None).unwrap();
        assert_eq!(mouse.i_x, 10);
        assert_eq!(mouse.i_y, 10);
    }

    #[test]
    fn merge_8bit_and_16bit_and_bob_double_rate_pts() {
        let mut dst8 = [0u8; 4];
        merge_8bit_generic(&mut dst8, &[0, 1, 10, 254], &[0, 2, 11, 255]);
        assert_eq!(dst8, [0, 2, 11, 255]);

        let s1: Vec<u8> = [100u16, 1000u16].iter().flat_map(|v| v.to_ne_bytes()).collect();
        let s2: Vec<u8> = [101u16, 2000u16].iter().flat_map(|v| v.to_ne_bytes()).collect();
        let mut dst16 = [0u8; 4];
        merge_16bit_generic(&mut dst16, &s1, &s2);
        let out0 = u16::from_ne_bytes([dst16[0], dst16[1]]);
        let out1 = u16::from_ne_bytes([dst16[2], dst16[3]]);
        assert_eq!((out0, out1), (101, 1500));

        let mut opts = DeinterlaceOptions::new();
        opts.set_mode("bob");
        let mut f = DeinterlaceFilter::open(test_format(VLC_CODEC_I420, 8, 8), true, &opts)
            .expect("bob should open");
        let mut pic = Picture::from_format(&f.fmt_in);
        pic.date = VLC_TICK_0 + 100_000;
        pic.i_nb_fields = 2;
        let out = f.deinterlace(pic);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].date, VLC_TICK_0 + 100_000);
        assert!(out[1].date > out[0].date);
        assert!(out[0].b_progressive && out[1].b_progressive);
    }
}
