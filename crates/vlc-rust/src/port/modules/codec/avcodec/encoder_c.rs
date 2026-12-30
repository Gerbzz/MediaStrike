//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/encoder.c`.
//!
//! Video and audio encoder using the libavcodec-style encoder abstraction.
//!
//! # Provenance
//! - Upstream file: `modules/codec/avcodec/encoder.c` (videolan/vlc)
//! - Original copyright: (C) 1999-2004 VLC authors and VideoLAN;
//!   FFmpeg Project Developers (mpeg4_default matrices).
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex};

use crate::prelude::*;

/// Hurry-up mode 1 threshold: force P-frames when within 450 ms of PTS.
pub const HURRY_UP_GUARD1: VlcTick = vlc_tick_from_ms(450);
/// Hurry-up mode 2 threshold: disable trellis when within 300 ms of PTS.
pub const HURRY_UP_GUARD2: VlcTick = vlc_tick_from_ms(300);
/// Hurry-up mode 3 threshold: force simple MB decision & disable trellis when within 100 ms of PTS.
pub const HURRY_UP_GUARD3: VlcTick = vlc_tick_from_ms(100);

/// Configuration option prefix (`ENC_CFG_PREFIX`).
pub const ENC_CFG_PREFIX: &str = "sout-avcodec-";

/// Default audio buffer alignment passed to `avcodec_fill_audio_frame`.
pub const DEFAULT_ALIGN: usize = 0;

/// Fallback audio buffer frame size (`AV_INPUT_BUFFER_MIN_SIZE`) when `frame_size <= 1`.
pub const AV_INPUT_BUFFER_MIN_SIZE: usize = 16384;

/// FFmpeg quantizer-to-lambda scale factor (`FF_QP2LAMBDA`).
pub const FF_QP2LAMBDA: i32 = 118;

/// Sentinel timestamp for unset AV PTS/DTS (`AV_NOPTS_VALUE`).
pub const AV_NOPTS_VALUE: i64 = i64::MIN;

/// Maximum number of audio channels in VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// All recognized encoder configuration option names (`ppsz_enc_options`).
pub const ENC_OPTIONS: &[&str] = &[
    "keyint",
    "bframes",
    "vt",
    "qmin",
    "qmax",
    "codec",
    "hq",
    "rc-buffer-size",
    "rc-buffer-aggressivity",
    "pre-me",
    "hurry-up",
    "interlace",
    "interlace-me",
    "i-quant-factor",
    "noise-reduction",
    "mpeg4-matrix",
    "trellis",
    "qscale",
    "strict",
    "lumi-masking",
    "dark-masking",
    "p-masking",
    "border-masking",
    "aac-profile",
    "options",
];

/// MPEG audio supported bitrates in kbps (`mpa_bitrate_tab[2][15]`).
/// Row 0: MPEG-1 (44.1 / 48 / 32 kHz); Row 1: MPEG-2 (22.05 / 24 / 16 kHz).
pub const MPA_BITRATE_TAB: [[u16; 15]; 2] = [
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
];

/// MPEG audio supported sampling rates in Hz (`mpa_freq_tab[6]`).
pub const MPA_FREQ_TAB: [u32; 6] = [44100, 48000, 32000, 22050, 24000, 16000];

/// Default MPEG-4 intra quantization matrix (`mpeg4_default_intra_matrix[64]`).
pub const MPEG4_DEFAULT_INTRA_MATRIX: [u16; 64] = [
    8, 17, 18, 19, 21, 23, 25, 27,
    17, 18, 19, 21, 23, 25, 27, 28,
    20, 21, 22, 23, 24, 26, 28, 30,
    21, 22, 23, 24, 26, 28, 30, 32,
    22, 23, 24, 26, 28, 30, 32, 35,
    23, 24, 26, 28, 30, 32, 35, 38,
    25, 26, 28, 30, 32, 35, 38, 41,
    27, 28, 30, 32, 35, 38, 41, 45,
];

/// Default MPEG-4 non-intra quantization matrix (`mpeg4_default_non_intra_matrix[64]`).
pub const MPEG4_DEFAULT_NON_INTRA_MATRIX: [u16; 64] = [
    16, 17, 18, 19, 20, 21, 22, 23,
    17, 18, 19, 20, 21, 22, 23, 24,
    18, 19, 20, 21, 22, 23, 24, 25,
    19, 20, 21, 22, 23, 24, 26, 27,
    20, 21, 22, 23, 25, 26, 27, 28,
    21, 22, 23, 24, 26, 27, 28, 30,
    22, 23, 24, 26, 27, 28, 30, 31,
    23, 24, 25, 27, 28, 30, 31, 33,
];

// VLC `AOUT_CHAN_*` bitmasks.
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 0x4000;
pub const AOUT_CHAN_TOP_CENTER: u32 = 0x8000;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x10000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x20000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x40000;

pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_2_1: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_STEREO | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_4_1: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_1: u32 =
    AOUT_CHANS_STEREO | AOUT_CHAN_CENTER | AOUT_CHAN_LFE | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_7_0: u32 =
    AOUT_CHANS_4_0 | AOUT_CHAN_CENTER | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_7_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_8_1: u32 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

// Libavutil `AV_CH_*` channel bitmasks.
pub const AV_CH_FRONT_LEFT: u64 = 0x0000_0001;
pub const AV_CH_FRONT_RIGHT: u64 = 0x0000_0002;
pub const AV_CH_FRONT_CENTER: u64 = 0x0000_0004;
pub const AV_CH_LOW_FREQUENCY: u64 = 0x0000_0008;
pub const AV_CH_BACK_LEFT: u64 = 0x0000_0010;
pub const AV_CH_BACK_RIGHT: u64 = 0x0000_0020;
pub const AV_CH_FRONT_LEFT_OF_CENTER: u64 = 0x0000_0040;
pub const AV_CH_FRONT_RIGHT_OF_CENTER: u64 = 0x0000_0080;
pub const AV_CH_BACK_CENTER: u64 = 0x0000_0100;
pub const AV_CH_SIDE_LEFT: u64 = 0x0000_0200;
pub const AV_CH_SIDE_RIGHT: u64 = 0x0000_0400;
pub const AV_CH_TOP_CENTER: u64 = 0x0000_0800;
pub const AV_CH_TOP_FRONT_LEFT: u64 = 0x0000_1000;
pub const AV_CH_TOP_FRONT_CENTER: u64 = 0x0000_2000;
pub const AV_CH_TOP_FRONT_RIGHT: u64 = 0x0000_4000;
pub const AV_CH_TOP_BACK_LEFT: u64 = 0x0000_8000;
pub const AV_CH_TOP_BACK_CENTER: u64 = 0x0001_0000;
pub const AV_CH_TOP_BACK_RIGHT: u64 = 0x0002_0000;
pub const AV_CH_STEREO_LEFT: u64 = 0x2000_0000;
pub const AV_CH_STEREO_RIGHT: u64 = 0x4000_0000;

pub const AV_CH_LAYOUT_MONO: u64 = AV_CH_FRONT_CENTER;
pub const AV_CH_LAYOUT_STEREO: u64 = AV_CH_FRONT_LEFT | AV_CH_FRONT_RIGHT;
pub const AV_CH_LAYOUT_2POINT1: u64 = AV_CH_LAYOUT_STEREO | AV_CH_LOW_FREQUENCY;
pub const AV_CH_LAYOUT_4POINT0: u64 =
    AV_CH_LAYOUT_STEREO | AV_CH_FRONT_CENTER | AV_CH_BACK_CENTER;
pub const AV_CH_LAYOUT_4POINT1: u64 = AV_CH_LAYOUT_4POINT0 | AV_CH_LOW_FREQUENCY;
pub const AV_CH_LAYOUT_5POINT1_BACK: u64 =
    AV_CH_LAYOUT_STEREO | AV_CH_FRONT_CENTER | AV_CH_LOW_FREQUENCY | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT;
pub const AV_CH_LAYOUT_7POINT0: u64 =
    AV_CH_LAYOUT_STEREO | AV_CH_FRONT_CENTER | AV_CH_BACK_LEFT | AV_CH_BACK_RIGHT | AV_CH_SIDE_LEFT | AV_CH_SIDE_RIGHT;
pub const AV_CH_LAYOUT_7POINT1: u64 = AV_CH_LAYOUT_7POINT0 | AV_CH_LOW_FREQUENCY;
pub const AV_CH_LAYOUT_OCTAGONAL: u64 =
    AV_CH_LAYOUT_7POINT0 | AV_CH_BACK_CENTER;

/// Legacy channel count to `(vlc_mask, av_mask)` mapping (`channel_mask[][2]`).
pub const CHANNEL_MASK: [(u32, u64); 10] = [
    (0, 0),
    (AOUT_CHANS_MONO, AV_CH_LAYOUT_MONO),
    (AOUT_CHANS_STEREO, AV_CH_LAYOUT_STEREO),
    (AOUT_CHANS_2_1, AV_CH_LAYOUT_2POINT1),
    (AOUT_CHANS_4_0, AV_CH_LAYOUT_4POINT0),
    (AOUT_CHANS_4_1, AV_CH_LAYOUT_4POINT1),
    (AOUT_CHANS_5_1, AV_CH_LAYOUT_5POINT1_BACK),
    (AOUT_CHANS_7_0, AV_CH_LAYOUT_7POINT0),
    (AOUT_CHANS_7_1, AV_CH_LAYOUT_7POINT1),
    (AOUT_CHANS_8_1, AV_CH_LAYOUT_OCTAGONAL),
];

/// Mapping between libavcodec channel bits and VLC channel bits (`pi_channels_map`).
pub const PI_CHANNELS_MAP: &[(u64, u32)] = &[
    (AV_CH_FRONT_LEFT, AOUT_CHAN_LEFT),
    (AV_CH_FRONT_RIGHT, AOUT_CHAN_RIGHT),
    (AV_CH_FRONT_CENTER, AOUT_CHAN_CENTER),
    (AV_CH_LOW_FREQUENCY, AOUT_CHAN_LFE),
    (AV_CH_BACK_LEFT, AOUT_CHAN_REARLEFT),
    (AV_CH_BACK_RIGHT, AOUT_CHAN_REARRIGHT),
    (AV_CH_FRONT_LEFT_OF_CENTER, AOUT_CHAN_FRONT_LEFT_CENTER),
    (AV_CH_FRONT_RIGHT_OF_CENTER, AOUT_CHAN_FRONT_RIGHT_CENTER),
    (AV_CH_BACK_CENTER, AOUT_CHAN_REARCENTER),
    (AV_CH_SIDE_LEFT, AOUT_CHAN_MIDDLELEFT),
    (AV_CH_SIDE_RIGHT, AOUT_CHAN_MIDDLERIGHT),
    (AV_CH_TOP_CENTER, AOUT_CHAN_TOP_CENTER),
    (AV_CH_TOP_FRONT_LEFT, AOUT_CHAN_TOP_FRONT_LEFT),
    (AV_CH_TOP_FRONT_CENTER, AOUT_CHAN_TOP_FRONT_CENTER),
    (AV_CH_TOP_FRONT_RIGHT, AOUT_CHAN_TOP_FRONT_RIGHT),
    (AV_CH_TOP_BACK_LEFT, 0),
    (AV_CH_TOP_BACK_CENTER, 0),
    (AV_CH_TOP_BACK_RIGHT, 0),
    (AV_CH_STEREO_LEFT, 0),
    (AV_CH_STEREO_RIGHT, 0),
];

/// Canonical VLC physical channel order (`pi_vlc_chan_order_wg4`).
pub const VLC_CHAN_ORDER_WG4: &[u32] = &[
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
];

// Common VLC fourcc constants referenced by `encoder.c`.
pub const VLC_CODEC_MP1V: VlcFourcc = VlcFourcc::from_bytes(*b"mp1v");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_TIFF: VlcFourcc = VlcFourcc::from_bytes(*b"tiff");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");

// VLC block flags (`BLOCK_FLAG_*`).
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 2;
pub const BLOCK_FLAG_TYPE_P: u32 = 1 << 3;
pub const BLOCK_FLAG_TYPE_B: u32 = 1 << 4;
pub const BLOCK_FLAG_TYPE_PB: u32 = 1 << 5;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;

// AVPacket flags (`AV_PKT_FLAG_*`).
pub const AV_PKT_FLAG_KEY: u32 = 0x0001;
pub const AV_PKT_FLAG_CORRUPT: u32 = 0x0002;

// AVFrame flags (`AV_FRAME_FLAG_*`).
pub const AV_FRAME_FLAG_INTERLACED: u32 = 1 << 2;
pub const AV_FRAME_FLAG_TOP_FIELD_FIRST: u32 = 1 << 3;

// AVCodecContext flags (`AV_CODEC_FLAG_*`).
pub const AV_CODEC_FLAG_QSCALE: u32 = 1 << 1;
pub const AV_CODEC_FLAG_GLOBAL_HEADER: u32 = 1 << 22;
pub const AV_CODEC_FLAG_LOW_DELAY: u32 = 1 << 19;
pub const AV_CODEC_FLAG_INTERLACED_DCT: u32 = 1 << 18;
pub const AV_CODEC_FLAG_INTERLACED_ME: u32 = 1 << 29;

// AVCodec capabilities (`AV_CODEC_CAP_*`).
pub const AV_CODEC_CAP_SMALL_LAST_FRAME: u32 = 1 << 6;

// Comparison function (`FF_CMP_CHROMA`).
pub const FF_CMP_CHROMA: i32 = 256;

/// Signed rational number (`AVRational`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AvRational {
    pub num: i32,
    pub den: i32,
}

impl Default for AvRational {
    fn default() -> Self {
        Self { num: 0, den: 1 }
    }
}

impl AvRational {
    pub const fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }

    pub const VLC_TIME_BASE_Q: Self = Self {
        num: 1,
        den: CLOCK_FREQ as i32,
    };
}

/// Greatest common divisor for `i64`.
fn gcd_i64(mut a: i64, mut b: i64) -> i64 {
    a = a.saturating_abs();
    b = b.saturating_abs();
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// Port of `av_reduce`: reduces `(num, den)` so neither exceeds `max`.
pub fn av_reduce(num: i64, den: i64, max: i64) -> (i32, i32, bool) {
    if den == 0 {
        return (if num == 0 { 0 } else if num > 0 { 1 } else { -1 }, 0, num == 0);
    }
    let sign = if (num < 0) ^ (den < 0) { -1i64 } else { 1i64 };
    let mut a = num.saturating_abs();
    let mut b = den.saturating_abs();
    let g = gcd_i64(a, b);
    if g > 1 {
        a /= g;
        b /= g;
    }
    if a <= max && b <= max {
        return ((sign * a) as i32, b as i32, true);
    }
    // Continued-fraction approximation when exceeding `max`.
    let mut p0 = 0i64;
    let mut p1 = 1i64;
    let mut q0 = 1i64;
    let mut q1 = 0i64;
    let mut rem_a = a;
    let mut rem_b = b;
    while rem_b != 0 {
        let k = rem_a / rem_b;
        let next_p = p0.saturating_add(k.saturating_mul(p1));
        let next_q = q0.saturating_add(k.saturating_mul(q1));
        if next_p > max || next_q > max {
            break;
        }
        p0 = p1;
        p1 = next_p;
        q0 = q1;
        q1 = next_q;
        let tmp = rem_a % rem_b;
        rem_a = rem_b;
        rem_b = tmp;
    }
    ((sign * p1) as i32, q1 as i32, false)
}

/// Port of `av_rescale_q` using `i128` intermediates with nearest-even rounding.
pub fn av_rescale_q(a: i64, bq: AvRational, cq: AvRational) -> i64 {
    if a == AV_NOPTS_VALUE {
        return AV_NOPTS_VALUE;
    }
    let b = (bq.num as i128) * (cq.den as i128);
    let c = (cq.num as i128) * (bq.den as i128);
    if c == 0 {
        return if a >= 0 { i64::MAX } else { i64::MIN + 1 };
    }
    let prod = (a as i128) * b;
    let abs_c = c.abs();
    let half = abs_c / 2;
    let rounded = if (prod >= 0) == (c > 0) {
        (prod.abs() + half) / abs_c
    } else {
        -((prod.abs() + half) / abs_c)
    };
    rounded.clamp((i64::MIN + 1) as i128, i64::MAX as i128) as i64
}

/// Port of `FROM_AVSCALE(x, scale)`.
pub fn from_avscale(x: i64, scale: AvRational) -> i64 {
    av_rescale_q(x, scale, AvRational::VLC_TIME_BASE_Q)
}

/// Port of `TO_AVSCALE(x, scale)`.
pub fn to_avscale(x: i64, scale: AvRational) -> i64 {
    av_rescale_q(x, AvRational::VLC_TIME_BASE_Q, scale)
}

/// Port of `FROM_AV_TS(x)` (`AV_TIME_BASE == CLOCK_FREQ`).
pub const fn from_av_ts(x: i64) -> VlcTick {
    if x == AV_NOPTS_VALUE {
        VLC_TICK_INVALID
    } else {
        x.saturating_add(VLC_TICK_0)
    }
}

/// Port of `TO_AV_TS(x)`.
pub const fn to_av_ts(x: VlcTick) -> i64 {
    if x == VLC_TICK_INVALID {
        AV_NOPTS_VALUE
    } else {
        x.saturating_sub(VLC_TICK_0)
    }
}

/// Port of `av_find_nearest_q_idx(q, q_list)`.
pub fn av_find_nearest_q_idx(q: AvRational, q_list: &[AvRational]) -> usize {
    let mut nearest_index = 0;
    let mut best_diff = f64::INFINITY;
    let q_val = if q.den == 0 {
        f64::INFINITY
    } else {
        q.num as f64 / q.den as f64
    };
    for (idx, item) in q_list.iter().enumerate() {
        if item.num == 0 && item.den == 0 {
            break;
        }
        let item_val = if item.den == 0 {
            f64::INFINITY
        } else {
            item.num as f64 / item.den as f64
        };
        let diff = (q_val - item_val).abs();
        if diff < best_diff {
            best_diff = diff;
            nearest_index = idx;
        }
    }
    nearest_index
}

/// Media type (`enum AVMediaType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvMediaType {
    #[default]
    Unknown,
    Video,
    Audio,
    Subtitle,
}

/// Supported libavcodec codec identifiers (`enum AVCodecID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    RawVideo,
    Mpeg1Video,
    Mpeg2Video,
    Mpeg4,
    Flv1,
    H261,
    Ljpeg,
    Mjpeg,
    H263,
    H263p,
    MsMpeg4V1,
    MsMpeg4V2,
    MsMpeg4V3,
    Wmv1,
    Wmv2,
    Rv10,
    Rv20,
    Svq3,
    H264,
    Vp8,
    Tiff,
    Mp2,
    Mp3,
    Aac,
    Flac,
    Custom(u32),
}

impl AvCodecId {
    /// Returns `true` for codecs that abort libavcodec if `thread_count > 1`.
    pub const fn requires_single_thread(self) -> bool {
        matches!(
            self,
            Self::Flv1
                | Self::H261
                | Self::Ljpeg
                | Self::Mjpeg
                | Self::H263
                | Self::H263p
                | Self::MsMpeg4V1
                | Self::MsMpeg4V2
                | Self::MsMpeg4V3
                | Self::Wmv1
                | Self::Wmv2
                | Self::Rv10
                | Self::Rv20
                | Self::Svq3
        )
    }
}

/// Pixel format (`enum AVPixelFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Yuv420p,
    Nv12,
    Rgb24,
    Custom(i32),
}

impl AvPixelFormat {
    pub const VLC_PREFERRED: &[Self] = &[Self::Yuv420p, Self::Nv12, Self::Rgb24];

    pub const fn to_vlc_chroma(self) -> VlcFourcc {
        match self {
            Self::Yuv420p => VLC_CODEC_I420,
            Self::Nv12 => VLC_CODEC_NV12,
            Self::Rgb24 => VLC_CODEC_RGB24,
            Self::None | Self::Custom(_) => VLC_CODEC_I420,
        }
    }

    pub fn from_vlc_chroma(fourcc: VlcFourcc) -> Option<(Self, bool)> {
        if fourcc == VLC_CODEC_I420 {
            Some((Self::Yuv420p, false))
        } else if fourcc == VLC_CODEC_NV12 {
            Some((Self::Nv12, false))
        } else if fourcc == VLC_CODEC_RGB24 {
            Some((Self::Rgb24, false))
        } else {
            None
        }
    }
}

/// Audio sample format (`enum AVSampleFormat`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvSampleFormat {
    #[default]
    None,
    U8,
    S16,
    S32,
    Flt,
    Dbl,
    U8p,
    S16p,
    S32p,
    Fltp,
    Dblp,
}

impl AvSampleFormat {
    pub const fn is_planar(self) -> bool {
        matches!(
            self,
            Self::U8p | Self::S16p | Self::S32p | Self::Fltp | Self::Dblp
        )
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::U8 => "u8",
            Self::S16 => "s16",
            Self::S32 => "s32",
            Self::Flt => "flt",
            Self::Dbl => "dbl",
            Self::U8p => "u8p",
            Self::S16p => "s16p",
            Self::S32p => "s32p",
            Self::Fltp => "fltp",
            Self::Dblp => "dblp",
        }
    }

    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::None => 0,
            Self::U8 | Self::U8p => 1,
            Self::S16 | Self::S16p => 2,
            Self::S32 | Self::S32p | Self::Flt | Self::Fltp => 4,
            Self::Dbl | Self::Dblp => 8,
        }
    }

    /// Maps libavutil sample format to VLC audio fourcc (`GetVlcAudioFormat`).
    pub const fn to_vlc_audio_format(self) -> VlcFourcc {
        match self {
            Self::U8 | Self::U8p => VLC_CODEC_U8,
            Self::S16 | Self::S16p => VLC_CODEC_S16N,
            Self::S32 | Self::S32p => VLC_CODEC_S32N,
            Self::Flt | Self::Fltp => VLC_CODEC_FL32,
            Self::Dbl | Self::Dblp => VLC_CODEC_FL64,
            Self::None => VlcFourcc(0),
        }
    }
}

/// Bits per sample for a VLC audio codec (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(codec: VlcFourcc) -> u32 {
    if codec.0 == VLC_CODEC_U8.0 {
        8
    } else if codec.0 == VLC_CODEC_S16N.0 {
        16
    } else if codec.0 == VLC_CODEC_S32N.0 || codec.0 == VLC_CODEC_FL32.0 {
        32
    } else if codec.0 == VLC_CODEC_FL64.0 {
        64
    } else {
        0
    }
}

/// Macroblock decision mode (`FF_MB_DECISION_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum MbDecision {
    Simple = 0,
    Bits = 1,
    #[default]
    Rd = 2,
}

impl MbDecision {
    pub fn parse(s: &str) -> Self {
        match s {
            "bits" => Self::Bits,
            "simple" => Self::Simple,
            _ => Self::Rd,
        }
    }
}

/// AAC profile identifiers (`AVPROFILE(AAC_*)` / `FF_PROFILE_AAC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AacProfile {
    Main = 0,
    #[default]
    Low = 1,
    Ssr = 2,
    Ltp = 3,
    He = 4,
    HeV2 = 28,
    Ld = 22,
    Eld = 38,
}

impl AacProfile {
    /// Parses `aac-profile` string matching `strncmp` logic in `encoder.c`.
    pub fn parse(s: &str) -> (Self, bool) {
        if s.starts_with("main") {
            (Self::Main, true)
        } else if s.starts_with("low") {
            (Self::Low, true)
        } else if s.starts_with("ssr") {
            (Self::Ssr, true)
        } else if s.starts_with("ltp") {
            (Self::Ltp, true)
        } else if s.starts_with("hev2") {
            (Self::HeV2, true)
        } else if s.starts_with("hev1") {
            (Self::He, true)
        } else if s.starts_with("ld") {
            (Self::Ld, true)
        } else if s.starts_with("eld") {
            (Self::Eld, true)
        } else {
            (Self::Low, false)
        }
    }
}

/// Picture frame type (`enum AVPictureType`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AvPictureType {
    #[default]
    None = 0,
    I = 1,
    P = 2,
    B = 3,
    S = 4,
    Si = 5,
    Sp = 6,
    Bi = 7,
}

impl AvPictureType {
    pub const fn from_u8(val: u8) -> Self {
        match val {
            1 => Self::I,
            2 => Self::P,
            3 => Self::B,
            4 => Self::S,
            5 => Self::Si,
            6 => Self::Sp,
            7 => Self::Bi,
            _ => Self::None,
        }
    }
}

/// Color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
}

/// Color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    Fcc1953,
}

/// Chroma sample location (`video_chroma_location_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ChromaLocation {
    #[default]
    Undef,
    Left,
    Center,
    TopLeft,
    TopCenter,
    BottomLeft,
    BottomCenter,
}

/// Libavutil color range (`enum AVColorRange`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorRange {
    #[default]
    Unspecified,
    Mpeg,
    Jpeg,
}

/// Libavutil color space (`enum AVColorSpace`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorSpace {
    #[default]
    Unspecified,
    Bt709,
    Bt470Bg,
    Bt2020Cl,
}

/// Libavutil color transfer (`enum AVColorTransferCharacteristic`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorTrc {
    #[default]
    Unspecified,
    Linear,
    Gamma22,
    Gamma28,
    Bt709,
    SmpteSt2084,
    Smpte240M,
}

/// Libavutil color primaries (`enum AVColorPrimaries`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvColorPrimaries {
    #[default]
    Unspecified,
    Smpte170M,
    Bt470Bg,
    Bt709,
    Bt2020,
    Bt470M,
}

/// Libavutil chroma location (`enum AVChromaLocation`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvChromaLocation {
    #[default]
    Unspecified,
    Left,
    Center,
    TopLeft,
    Top,
    BottomLeft,
    Bottom,
}

/// Video elementary stream format (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub color_range: ColorRange,
    pub space: ColorSpace,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
    pub chroma_location: ChromaLocation,
}

/// Audio elementary stream format (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub physical_channels: u32,
    pub bitspersample: u32,
    pub frame_length: u32,
    pub blockalign: u32,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub video: VideoFormat,
    pub audio: AudioFormat,
    pub extra: Vec<u8>,
}

/// Maps VLC video color settings onto `AvCodecContext` (`set_video_color_settings`).
pub fn set_video_color_settings(fmt: &VideoFormat, ctx: &mut AvCodecContext) {
    ctx.color_range = match fmt.color_range {
        ColorRange::Full => AvColorRange::Jpeg,
        // Note: upstream C falls through from COLOR_RANGE_LIMITED to COLOR_RANGE_UNDEF break;
        // we explicitly map Limited -> Mpeg and Undef leaves it as-is.
        ColorRange::Limited => AvColorRange::Mpeg,
        ColorRange::Undef => ctx.color_range,
    };

    ctx.colorspace = match fmt.space {
        ColorSpace::Bt709 => AvColorSpace::Bt709,
        ColorSpace::Bt601 => AvColorSpace::Bt470Bg,
        ColorSpace::Bt2020 => AvColorSpace::Bt2020Cl,
        ColorSpace::Undef => AvColorSpace::Unspecified,
    };

    ctx.color_trc = match fmt.transfer {
        TransferFunc::Linear => AvColorTrc::Linear,
        TransferFunc::Srgb | TransferFunc::Bt470M => AvColorTrc::Gamma22,
        TransferFunc::Bt470Bg => AvColorTrc::Gamma28,
        TransferFunc::Bt709 => AvColorTrc::Bt709,
        TransferFunc::SmpteSt2084 => AvColorTrc::SmpteSt2084,
        TransferFunc::Smpte240 => AvColorTrc::Smpte240M,
        TransferFunc::Undef => AvColorTrc::Unspecified,
    };

    ctx.color_primaries = match fmt.primaries {
        ColorPrimaries::Bt601_525 => AvColorPrimaries::Smpte170M,
        ColorPrimaries::Bt601_625 => AvColorPrimaries::Bt470Bg,
        ColorPrimaries::Bt709 => AvColorPrimaries::Bt709,
        ColorPrimaries::Bt2020 => AvColorPrimaries::Bt2020,
        ColorPrimaries::Fcc1953 => AvColorPrimaries::Bt470M,
        ColorPrimaries::Undef => AvColorPrimaries::Unspecified,
    };

    ctx.chroma_sample_location = match fmt.chroma_location {
        ChromaLocation::Left => AvChromaLocation::Left,
        ChromaLocation::Center => AvChromaLocation::Center,
        ChromaLocation::TopLeft => AvChromaLocation::TopLeft,
        ChromaLocation::TopCenter => AvChromaLocation::Top,
        ChromaLocation::BottomLeft => AvChromaLocation::BottomLeft,
        ChromaLocation::BottomCenter => AvChromaLocation::Bottom,
        ChromaLocation::Undef => AvChromaLocation::Unspecified,
    };
}

/// VLC `date_t` fractional sample-clock accumulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = (nb_samples as u64)
            * (self.divider_den as u64)
            * (CLOCK_FREQ as u64)
            + (self.remainder as u64);
        let den = self.divider_num as u64;
        self.date = self.date.saturating_add((num / den) as i64);
        self.remainder = (num % den) as u32;
        self.date
    }

    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let num = (nb_samples as u64)
            * (self.divider_den as u64)
            * (CLOCK_FREQ as u64);
        let den = self.divider_num as u64;
        let rem = (num % den) as u32;
        let mut ticks = (num / den) as i64;
        if rem > self.remainder {
            ticks += 1;
            self.remainder = (self.remainder as u64 + den - rem as u64) as u32;
        } else {
            self.remainder -= rem;
        }
        self.date = self.date.saturating_sub(ticks);
        self.date
    }
}

/// Safe Rust equivalent of `struct thread_context_t` for multithreaded slice dispatch.
pub struct ThreadContext {
    pub lock: Mutex<ThreadWorkState>,
    pub cond: Condvar,
}

#[derive(Debug, Default)]
pub struct ThreadWorkState {
    pub work: bool,
    pub done: bool,
    pub ret: i32,
}

impl Default for ThreadContext {
    fn default() -> Self {
        Self::new()
    }
}

impl ThreadContext {
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(ThreadWorkState::default()),
            cond: Condvar::new(),
        }
    }

    /// Submits a work item and runs the slice function safely.
    pub fn execute<F>(&self, f: F) -> i32
    where
        F: FnOnce() -> i32,
    {
        if let Ok(mut guard) = self.lock.lock() {
            guard.work = true;
            guard.done = false;
        }
        let ret = f();
        if let Ok(mut guard) = self.lock.lock() {
            guard.ret = ret;
            guard.work = false;
            guard.done = true;
            self.cond.notify_all();
        }
        ret
    }
}

/// A plane of a decoded/input video `picture_t`.
#[derive(Debug, Clone, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

/// Video frame input (`picture_t`).
#[derive(Debug, Clone, Default)]
pub struct Picture {
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub nb_fields: i32,
    pub progressive: bool,
    pub top_field_first: bool,
}

/// Frame passed into the underlying avcodec encoder (`AVFrame`).
#[derive(Debug, Clone, Default)]
pub struct AvFrame {
    pub data: Vec<Vec<u8>>,
    pub linesize: Vec<usize>,
    pub pict_type: AvPictureType,
    pub repeat_pict: i32,
    pub flags: u32,
    pub pixel_format: AvPixelFormat,
    pub sample_format: AvSampleFormat,
    pub width: u32,
    pub height: u32,
    pub nb_samples: usize,
    pub channel_layout: u64,
    pub channels: u32,
    pub pts: i64,
    pub quality: i32,
}

impl AvFrame {
    pub fn unref(&mut self) {
        self.data.clear();
        self.linesize.clear();
        self.pict_type = AvPictureType::None;
        self.repeat_pict = 0;
        self.flags = 0;
        self.nb_samples = 0;
        self.pts = AV_NOPTS_VALUE;
        self.quality = 0;
    }
}

/// Encoded packet emitted by avcodec (`AVPacket`).
#[derive(Debug, Clone, Default)]
pub struct AvPacket {
    pub data: Vec<u8>,
    pub flags: u32,
    pub pts: i64,
    pub dts: i64,
    pub duration: i64,
    pub quality_stats_pict_type: Option<u8>,
}

impl AvPacket {
    pub fn is_totally_empty(&self) -> bool {
        self.data.is_empty()
            && self.flags == 0
            && self.pts == AV_NOPTS_VALUE
            && self.dts == AV_NOPTS_VALUE
    }
}

/// Key-value dictionary for libavcodec options (`AVDictionary`).
pub type AvDictionary = BTreeMap<String, String>;

/// Static descriptor for a libavcodec encoder (`AVCodec`).
#[derive(Debug, Clone, Default)]
pub struct AvCodecDescriptor {
    pub id: AvCodecId,
    pub name: String,
    pub capabilities: u32,
    pub supported_framerates: Vec<AvRational>,
    pub pix_fmts: Vec<AvPixelFormat>,
    pub sample_fmts: Vec<AvSampleFormat>,
}

/// Codec context mirroring `AVCodecContext`.
#[derive(Debug, Clone, Default)]
pub struct AvCodecContext {
    pub codec_id: AvCodecId,
    pub codec_type: AvMediaType,
    pub thread_type: i32,
    pub thread_count: usize,
    pub debug: i32,
    pub coded_width: u32,
    pub coded_height: u32,
    pub width: u32,
    pub height: u32,
    pub time_base: AvRational,
    pub sample_aspect_ratio: AvRational,
    pub pix_fmt: AvPixelFormat,
    pub sample_fmt: AvSampleFormat,
    pub sample_rate: u32,
    pub channels: u32,
    pub channel_layout: u64,
    pub frame_size: usize,
    pub block_align: u32,
    pub bit_rate: u32,
    pub bit_rate_tolerance: i32,
    pub rc_max_rate: u32,
    pub rc_min_rate: u32,
    pub rc_buffer_size: i32,
    pub rc_initial_buffer_occupancy: i32,
    pub gop_size: i32,
    pub max_b_frames: i32,
    pub flags: u32,
    pub qblur: f32,
    pub qcompress: f32,
    pub b_quant_offset: f32,
    pub b_quant_factor: f32,
    pub i_quant_offset: f32,
    pub i_quant_factor: f32,
    pub lumi_masking: f32,
    pub dark_masking: f32,
    pub p_masking: f32,
    pub me_pre_cmp: i32,
    pub trellis: i32,
    pub qmin: i32,
    pub qmax: i32,
    pub mb_lmin: i32,
    pub mb_lmax: i32,
    pub max_qdiff: i32,
    pub mb_decision: MbDecision,
    pub global_quality: i32,
    pub strict_std_compliance: i32,
    pub profile: i32,
    pub intra_matrix: Option<[u16; 64]>,
    pub inter_matrix: Option<[u16; 64]>,
    pub extradata: Vec<u8>,
    pub color_range: AvColorRange,
    pub colorspace: AvColorSpace,
    pub color_trc: AvColorTrc,
    pub color_primaries: AvColorPrimaries,
    pub chroma_sample_location: AvChromaLocation,
}

/// Configuration variables parsed from `ENC_CFG_PREFIX` (`sout-avcodec-*`).
#[derive(Debug, Clone)]
pub struct EncoderConfig {
    pub avcodec_debug: i32,
    pub codec: String,
    pub keyint: i32,
    pub bframes: i32,
    pub vt: i32,
    pub qmin: i32,
    pub qmax: i32,
    pub hq: String,
    pub rc_buffer_size: i32,
    pub rc_buffer_aggressivity: f32,
    pub pre_me: bool,
    pub hurry_up: bool,
    pub interlace: bool,
    pub interlace_me: bool,
    pub i_quant_factor: f32,
    pub noise_reduction: i32,
    pub mpeg4_matrix: bool,
    pub trellis: bool,
    pub qscale: f32,
    pub strict: i32,
    pub lumi_masking: f32,
    pub dark_masking: f32,
    pub p_masking: f32,
    pub border_masking: f32,
    pub aac_profile: String,
    pub options: String,
}

impl Default for EncoderConfig {
    fn default() -> Self {
        Self {
            avcodec_debug: 0,
            codec: String::new(),
            keyint: 0,
            bframes: 0,
            vt: 0,
            qmin: 0,
            qmax: 0,
            hq: "rd".to_string(),
            rc_buffer_size: 0,
            rc_buffer_aggressivity: 1.0,
            pre_me: false,
            hurry_up: false,
            interlace: false,
            interlace_me: false,
            i_quant_factor: 0.0,
            noise_reduction: 0,
            mpeg4_matrix: false,
            trellis: false,
            qscale: 0.0,
            strict: 0,
            lumi_masking: 0.0,
            dark_masking: 0.0,
            p_masking: 0.0,
            border_masking: 0.0,
            aac_profile: "low".to_string(),
            options: String::new(),
        }
    }
}

impl EncoderConfig {
    /// Populates `EncoderConfig` from a VLC configuration map using `ENC_CFG_PREFIX`.
    pub fn from_vars(vars: &BTreeMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();
        let get_int = |key: &str, default: i32| -> i32 {
            match vars.get(key) {
                Some(VlcValue::Int(v)) => *v as i32,
                _ => default,
            }
        };
        let get_float = |key: &str, default: f32| -> f32 {
            match vars.get(key) {
                Some(VlcValue::Float(v)) => *v,
                _ => default,
            }
        };
        let get_bool = |key: &str, default: bool| -> bool {
            match vars.get(key) {
                Some(VlcValue::Bool(v)) => *v,
                _ => default,
            }
        };
        let get_str = |key: &str, default: &str| -> String {
            match vars.get(key) {
                Some(VlcValue::String(s)) => s.clone(),
                _ => default.to_string(),
            }
        };

        cfg.avcodec_debug = get_int("avcodec-debug", 0);
        cfg.codec = get_str(&format!("{ENC_CFG_PREFIX}codec"), "");
        cfg.keyint = get_int(&format!("{ENC_CFG_PREFIX}keyint"), 0);
        cfg.bframes = get_int(&format!("{ENC_CFG_PREFIX}bframes"), 0);
        cfg.vt = get_int(&format!("{ENC_CFG_PREFIX}vt"), 0);
        cfg.qmin = get_int(&format!("{ENC_CFG_PREFIX}qmin"), 0);
        cfg.qmax = get_int(&format!("{ENC_CFG_PREFIX}qmax"), 0);
        cfg.hq = get_str(&format!("{ENC_CFG_PREFIX}hq"), "rd");
        cfg.rc_buffer_size = get_int(&format!("{ENC_CFG_PREFIX}rc-buffer-size"), 0);
        cfg.rc_buffer_aggressivity =
            get_float(&format!("{ENC_CFG_PREFIX}rc-buffer-aggressivity"), 1.0);
        cfg.pre_me = get_bool(&format!("{ENC_CFG_PREFIX}pre-me"), false);
        cfg.hurry_up = get_bool(&format!("{ENC_CFG_PREFIX}hurry-up"), false);
        cfg.interlace = get_bool(&format!("{ENC_CFG_PREFIX}interlace"), false);
        cfg.interlace_me = get_bool(&format!("{ENC_CFG_PREFIX}interlace-me"), false);
        cfg.i_quant_factor = get_float(&format!("{ENC_CFG_PREFIX}i-quant-factor"), 0.0);
        cfg.noise_reduction = get_int(&format!("{ENC_CFG_PREFIX}noise-reduction"), 0);
        cfg.mpeg4_matrix = get_bool(&format!("{ENC_CFG_PREFIX}mpeg4-matrix"), false);
        cfg.trellis = get_bool(&format!("{ENC_CFG_PREFIX}trellis"), false);
        cfg.qscale = get_float(&format!("{ENC_CFG_PREFIX}qscale"), 0.0);
        cfg.strict = get_int(&format!("{ENC_CFG_PREFIX}strict"), 0);
        cfg.lumi_masking = get_float(&format!("{ENC_CFG_PREFIX}lumi-masking"), 0.0);
        cfg.dark_masking = get_float(&format!("{ENC_CFG_PREFIX}dark-masking"), 0.0);
        cfg.p_masking = get_float(&format!("{ENC_CFG_PREFIX}p-masking"), 0.0);
        cfg.border_masking = get_float(&format!("{ENC_CFG_PREFIX}border-masking"), 0.0);
        cfg.aac_profile = get_str(&format!("{ENC_CFG_PREFIX}aac-profile"), "low");
        cfg.options = get_str(&format!("{ENC_CFG_PREFIX}options"), "");
        cfg
    }
}

/// Parses `{opt=val,opt2=val2}` option strings into `AvDictionary` (`vlc_av_get_options`).
pub fn parse_av_options(opts: &str, dict: &mut AvDictionary) {
    let trimmed = opts.trim();
    let inner = trimmed
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
        .unwrap_or(trimmed);
    for pair in inner.split(',') {
        let pair = pair.trim();
        if pair.is_empty() {
            continue;
        }
        if let Some((k, v)) = pair.split_once('=') {
            dict.insert(k.trim().to_string(), v.trim().to_string());
        } else {
            dict.insert(pair.to_string(), String::new());
        }
    }
}

/// Adds an integer option to an `AvDictionary` (`add_av_option_int`).
pub fn add_av_option_int(dict: &mut AvDictionary, name: &str, value: i32) {
    dict.insert(name.to_string(), value.to_string());
}

/// Adds a float option to an `AvDictionary` (`add_av_option_float`).
pub fn add_av_option_float(dict: &mut AvDictionary, name: &str, value: f32) {
    dict.insert(name.to_string(), format!("{value:.6}"));
}

/// Maps VLC `fmt_out` to `(AvCodecId, human_name)` (`GetFfmpegCodec`).
pub fn get_ffmpeg_codec(fmt: &EsFormat) -> Option<(AvCodecId, &'static str)> {
    if fmt.codec == VLC_CODEC_MP1V {
        Some((AvCodecId::Mpeg1Video, "MPEG-1 video"))
    } else if fmt.codec == VLC_CODEC_MP2V || fmt.codec == VLC_CODEC_MPGV {
        Some((AvCodecId::Mpeg2Video, "MPEG-2 video"))
    } else if fmt.codec == VLC_CODEC_MP4V {
        Some((AvCodecId::Mpeg4, "MPEG-4 video"))
    } else if fmt.codec == VLC_CODEC_H264 {
        Some((AvCodecId::H264, "H264 - MPEG-4 AVC (part 10)"))
    } else if fmt.codec == VLC_CODEC_VP8 {
        Some((AvCodecId::Vp8, "Google/On2's VP8 Video"))
    } else if fmt.codec == VLC_CODEC_TIFF {
        Some((AvCodecId::Tiff, "TIFF Image"))
    } else if fmt.codec == VLC_CODEC_MP2 {
        Some((AvCodecId::Mp2, "MPEG Audio layer 2"))
    } else if fmt.codec == VLC_CODEC_MP3 {
        Some((AvCodecId::Mp3, "MPEG Audio layer 3"))
    } else if fmt.codec == VLC_CODEC_MP4A {
        Some((AvCodecId::Aac, "MPEG AAC Audio"))
    } else if fmt.codec == VLC_CODEC_FLAC {
        Some((AvCodecId::Flac, "FLAC (Free Lossless Audio Codec)"))
    } else {
        None
    }
}

/// Maps `AvPixelFormat` + channel count + frame size to buffer byte size
/// (`av_samples_get_buffer_size`).
pub fn av_samples_get_buffer_size(
    channels: usize,
    nb_samples: usize,
    sample_fmt: AvSampleFormat,
) -> usize {
    channels
        .saturating_mul(nb_samples)
        .saturating_mul(sample_fmt.bytes_per_sample())
}

/// Computes VLC channel reorder table (`aout_CheckChannelReorder`).
/// Returns the number of channels to reorder (`0` if identity/no-op).
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: &[u32],
    mask: u32,
    reorder_table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    reorder_table.fill(0);
    let mut channels = 0usize;
    let mut chans_in_buf = [0u32; AOUT_CHAN_MAX];

    let in_slice: &[u32] = match chans_in {
        Some(slice) => slice,
        None => {
            let mut n = 0usize;
            for &chan in VLC_CHAN_ORDER_WG4 {
                if (mask & chan) != 0 && n < AOUT_CHAN_MAX {
                    chans_in_buf[n] = chan;
                    n += 1;
                }
            }
            &chans_in_buf[..n]
        }
    };

    for (i, &c_in) in in_slice.iter().enumerate() {
        if c_in == 0 || i >= AOUT_CHAN_MAX {
            break;
        }
        channels += 1;
        for (j, &c_out) in chans_out.iter().enumerate() {
            if c_out == 0 {
                break;
            }
            if c_in == c_out {
                reorder_table[i] = j as u8;
                break;
            }
        }
    }

    let mut needs_reorder = false;
    for (i, &mapped) in reorder_table.iter().enumerate().take(channels) {
        if mapped as usize != i {
            needs_reorder = true;
            break;
        }
    }
    if needs_reorder {
        channels as u8
    } else {
        0
    }
}

/// Reorders interleaved audio samples in place according to `reorder_table` (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: usize,
    reorder_table: &[u8; AOUT_CHAN_MAX],
    codec: VlcFourcc,
) {
    let bps = (aout_bits_per_sample(codec) / 8) as usize;
    if bps == 0 || channels == 0 || channels > AOUT_CHAN_MAX {
        return;
    }
    let frame_bytes = channels * bps;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        for ch in 0..channels {
            let dst_ch = reorder_table[ch] as usize;
            if dst_ch < channels {
                let src = &frame[ch * bps..(ch + 1) * bps];
                tmp[dst_ch * bps..(dst_ch + 1) * bps].copy_from_slice(src);
            }
        }
        frame.copy_from_slice(&tmp[..frame_bytes]);
    }
}

/// Deinterleaves packed PCM samples into planar layout (`aout_Deinterleave`).
pub fn aout_deinterleave(
    dst: &mut [u8],
    src: &[u8],
    samples: usize,
    channels: usize,
    codec: VlcFourcc,
) {
    let bps = (aout_bits_per_sample(codec) / 8) as usize;
    if bps == 0 || channels == 0 || samples == 0 {
        return;
    }
    let plane_bytes = samples * bps;
    if dst.len() < plane_bytes * channels || src.len() < plane_bytes * channels {
        return;
    }
    for s in 0..samples {
        for ch in 0..channels {
            let src_off = (s * channels + ch) * bps;
            let dst_off = ch * plane_bytes + s * bps;
            dst[dst_off..dst_off + bps].copy_from_slice(&src[src_off..src_off + bps]);
        }
    }
}

/// Wraps raw FLAC streaminfo extradata in a FLAC `fLaC` metadata block header.
pub fn build_flac_extradata(raw_extradata: &[u8]) -> Vec<u8> {
    let sz = raw_extradata.len();
    let mut out = Vec::with_capacity(8 + sz);
    out.extend_from_slice(b"fLaC");
    out.push(0x80); // streaminfo block, last metadata block before audio
    out.push(((sz >> 16) & 0xff) as u8);
    out.push(((sz >> 8) & 0xff) as u8);
    out.push((sz & 0xff) as u8);
    out.extend_from_slice(raw_extradata);
    out
}

/// Probes and sets `context.time_base` and updates `fmt_in`/`fmt_out` frame rate
/// (`probe_video_frame_rate`).
pub fn probe_video_frame_rate(
    fmt_in: &mut EsFormat,
    fmt_out: &mut EsFormat,
    context: &mut AvCodecContext,
    codec: &AvCodecDescriptor,
) {
    context.time_base.num = if fmt_in.video.frame_rate_base != 0 {
        fmt_in.video.frame_rate_base as i32
    } else {
        1
    };

    // MP4V doesn't like CLOCK_FREQ denominator in time_base, so use 1/25 as default for that.
    if fmt_in.video.frame_rate_base != 0 {
        context.time_base.den = fmt_in.video.frame_rate as i32;
    } else if fmt_out.codec == VLC_CODEC_MP4V {
        context.time_base.den = 25;
    } else {
        context.time_base.den = CLOCK_FREQ as i32;
    }

    if !codec.supported_framerates.is_empty() {
        let target = AvRational::new(context.time_base.den, context.time_base.num);
        let idx = av_find_nearest_q_idx(target, &codec.supported_framerates);
        let chosen = codec.supported_framerates[idx];
        context.time_base.num = if chosen.den != 0 { chosen.den } else { 1 };
        context.time_base.den = if chosen.den != 0 {
            chosen.num
        } else {
            CLOCK_FREQ as i32
        };

        if context.time_base.den > 0 && (context.time_base.den as i64) < CLOCK_FREQ {
            let num = context.time_base.num as u32;
            let den = context.time_base.den as u32;
            fmt_out.video.frame_rate_base = num;
            fmt_in.video.frame_rate_base = num;
            fmt_out.video.frame_rate = den;
            fmt_in.video.frame_rate = den;
        }
    }
}

/// Wraps an `AvPacket` into a VLC `VlcFrame` (`vlc_av_packet_Wrap`).
pub fn vlc_av_packet_wrap(packet: &AvPacket, context: &AvCodecContext) -> Option<VlcFrame> {
    if packet.is_totally_empty() {
        return None;
    }

    let mut frame = VlcFrame::new(packet.data.clone());
    frame.nb_samples = 0;
    frame.length = from_avscale(packet.duration, context.time_base);

    if (packet.flags & AV_PKT_FLAG_CORRUPT) != 0 {
        frame.flags |= BLOCK_FLAG_CORRUPTED;
    }
    if (packet.flags & AV_PKT_FLAG_KEY) != 0 {
        frame.flags |= BLOCK_FLAG_TYPE_I;
    }
    frame.pts = VLC_TICK_0.saturating_add(from_avscale(packet.pts, context.time_base));
    frame.dts = VLC_TICK_0.saturating_add(from_avscale(packet.dts, context.time_base));

    if let Some(pict_byte) = packet.quality_stats_pict_type {
        match AvPictureType::from_u8(pict_byte) {
            AvPictureType::I | AvPictureType::Si => frame.flags |= BLOCK_FLAG_TYPE_I,
            AvPictureType::P | AvPictureType::Sp => frame.flags |= BLOCK_FLAG_TYPE_P,
            AvPictureType::B | AvPictureType::Bi => frame.flags |= BLOCK_FLAG_TYPE_B,
            _ => frame.flags |= BLOCK_FLAG_TYPE_PB,
        }
    }

    Some(frame)
}

/// Trait abstracting the libavcodec backend operations required by the encoder.
pub trait AvCodecBackend {
    fn find_encoder_by_name(&self, name: &str) -> Option<AvCodecDescriptor>;
    fn find_encoder(&self, id: AvCodecId) -> Option<AvCodecDescriptor>;
    fn open_encoder(
        &mut self,
        ctx: &mut AvCodecContext,
        codec: &AvCodecDescriptor,
        options: &mut AvDictionary,
    ) -> VlcResult<()>;
    fn send_frame(&mut self, ctx: &AvCodecContext, frame: Option<&AvFrame>) -> VlcResult<()>;
    fn receive_packet(&mut self, ctx: &AvCodecContext) -> VlcResult<Option<AvPacket>>;
    fn cpu_count(&self) -> usize {
        1
    }
    fn tick_now(&self) -> VlcTick {
        VLC_TICK_0
    }
}

/// Built-in deterministic in-memory backend for pure-Rust encoder execution and testing.
#[derive(Debug, Default)]
pub struct PureAvCodecBackend {
    pub codecs: Vec<AvCodecDescriptor>,
    pub queue: VecDeque<AvPacket>,
    pub opened: bool,
    pub fail_open_first: bool,
    pub now: VlcTick,
    pub cpus: usize,
}

impl PureAvCodecBackend {
    pub fn new() -> Self {
        Self {
            codecs: Vec::new(),
            queue: VecDeque::new(),
            opened: false,
            fail_open_first: false,
            now: VLC_TICK_0,
            cpus: 4,
        }
    }
}

impl AvCodecBackend for PureAvCodecBackend {
    fn find_encoder_by_name(&self, name: &str) -> Option<AvCodecDescriptor> {
        self.codecs.iter().find(|c| c.name == name).cloned()
    }

    fn find_encoder(&self, id: AvCodecId) -> Option<AvCodecDescriptor> {
        self.codecs.iter().find(|c| c.id == id).cloned()
    }

    fn open_encoder(
        &mut self,
        ctx: &mut AvCodecContext,
        codec: &AvCodecDescriptor,
        options: &mut AvDictionary,
    ) -> VlcResult<()> {
        if self.fail_open_first {
            self.fail_open_first = false;
            return Err(VlcError::Generic("simulated initial open failure".into()));
        }
        ctx.codec_id = codec.id;
        if ctx.codec_type == AvMediaType::Audio && ctx.frame_size == 0 {
            ctx.frame_size = 1024;
        }
        options.remove("lmin");
        options.remove("lmax");
        options.remove("qsquish");
        options.remove("rc_buffer_aggressivity");
        options.remove("noise_reduction");
        options.remove("border_mask");
        options.remove("mepre");
        self.opened = true;
        Ok(())
    }

    fn send_frame(&mut self, _ctx: &AvCodecContext, frame: Option<&AvFrame>) -> VlcResult<()> {
        if let Some(f) = frame {
            let payload = f
                .data
                .first()
                .cloned()
                .unwrap_or_else(|| vec![0u8; f.nb_samples.max(1)]);
            let pkt = AvPacket {
                data: payload,
                flags: if f.pict_type == AvPictureType::I {
                    AV_PKT_FLAG_KEY
                } else {
                    0
                },
                pts: f.pts,
                dts: f.pts,
                duration: if f.nb_samples > 0 {
                    f.nb_samples as i64
                } else {
                    1
                },
                quality_stats_pict_type: None,
            };
            self.queue.push_back(pkt);
        }
        Ok(())
    }

    fn receive_packet(&mut self, _ctx: &AvCodecContext) -> VlcResult<Option<AvPacket>> {
        Ok(self.queue.pop_front())
    }

    fn cpu_count(&self) -> usize {
        self.cpus.max(1)
    }

    fn tick_now(&self) -> VlcTick {
        self.now
    }
}

/// Pure-Rust port of `encoder_sys_t`.
#[derive(Debug, Clone)]
pub struct EncoderSys {
    pub codec: AvCodecDescriptor,
    pub context: AvCodecContext,

    /* Common buffer mainly for audio */
    pub buffer: Vec<u8>,
    pub buffer_out: usize,
    pub interleave_buf: Vec<u8>,

    /* Video properties */
    pub last_ref_pts: VlcTick,
    pub buggy_pts_detect: VlcTick,
    pub last_pts: VlcTick,
    pub inited: bool,

    /* Audio properties */
    pub sample_bytes: usize,
    pub frame_size: usize,
    pub samples_delay: usize,
    pub planar: bool,
    pub variable: bool,
    pub pts: VlcTick,
    pub buffer_date: DateState,

    /* Multichannel (>2) channel reordering */
    pub channels_to_reorder: u8,
    pub reorder_layout: [u8; AOUT_CHAN_MAX],

    /* Encoding settings */
    pub key_int: i32,
    pub b_frames: i32,
    pub vtolerance: i32,
    pub qmin: i32,
    pub qmax: i32,
    pub hq: MbDecision,
    pub rc_buffer_size: i32,
    pub rc_buffer_aggressivity: f32,
    pub pre_me: bool,
    pub hurry_up: bool,
    pub interlace: bool,
    pub interlace_me: bool,
    pub i_quant_factor: f32,
    pub mpeg4_matrix: bool,
    pub trellis: bool,
    pub quality: i32,
    pub lumi_masking: f32,
    pub dark_masking: f32,
    pub p_masking: f32,
    pub border_masking: f32,
    pub aac_profile: AacProfile,

    pub frame: AvFrame,
}

/// Top-level encoder descriptor (`encoder_t` + `encoder_sys_t`).
#[derive(Debug, Clone)]
pub struct AvEncoder {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub threads: usize,
    pub sys: EncoderSys,
    pub diagnostics: Vec<String>,
}

/// Pure-Rust port of `InitVideoEnc`.
pub fn init_video_enc<B: AvCodecBackend>(
    fmt_in: &mut EsFormat,
    fmt_out: &mut EsFormat,
    threads: usize,
    cfg: &EncoderConfig,
    backend: &mut B,
) -> VlcResult<AvEncoder> {
    let mut diagnostics = Vec::new();
    let mut threads = threads;

    let (codec_id, namecodec) = match fmt_out.cat {
        EsCategory::Video => {
            if fmt_out.codec == VLC_CODEC_MP1V {
                (AvCodecId::Mpeg1Video, "MPEG-1 video")
            } else if let Some(pair) = get_ffmpeg_codec(fmt_out) {
                pair
            } else if AvPixelFormat::from_vlc_chroma(fmt_out.codec).is_some() {
                (AvCodecId::RawVideo, "Raw video")
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported video output codec {}",
                    fmt_out.codec
                )));
            }
        }
        EsCategory::Audio => {
            if let Some(pair) = get_ffmpeg_codec(fmt_out) {
                pair
            } else {
                return Err(VlcError::Unsupported(format!(
                    "unsupported audio output codec {}",
                    fmt_out.codec
                )));
            }
        }
        _ => {
            return Err(VlcError::Unsupported(
                "subtitle/unknown encoding is not supported".into(),
            ));
        }
    };

    let codec = if !cfg.codec.is_empty() {
        let found = backend.find_encoder_by_name(&cfg.codec).ok_or_else(|| {
            VlcError::NotFound(format!("Encoder `{}' not found", cfg.codec))
        })?;
        if found.id != codec_id {
            return Err(VlcError::Unsupported(format!(
                "Encoder `{}' can't handle {}",
                cfg.codec, fmt_out.codec
            )));
        }
        found
    } else {
        backend.find_encoder(codec_id).ok_or_else(|| {
            VlcError::NotFound(format!("cannot find encoder {namecodec}"))
        })?
    };

    let mut context = AvCodecContext {
        codec_id: codec.id,
        thread_type: 0,
        debug: cfg.avcodec_debug,
        strict_std_compliance: cfg.strict,
        ..AvCodecContext::default()
    };

    let quality = if cfg.qscale < 0.01 || cfg.qscale > 255.0 {
        0
    } else {
        (FF_QP2LAMBDA as f32 * cfg.qscale).round() as i32
    };

    let hq = MbDecision::parse(&cfg.hq);
    let (aac_profile, aac_valid) = AacProfile::parse(&cfg.aac_profile);
    if !cfg.aac_profile.is_empty() && !aac_valid {
        diagnostics.push("unknown AAC profile requested, setting it to low".into());
    }

    let mut sys = EncoderSys {
        codec: codec.clone(),
        context: AvCodecContext::default(),
        buffer: Vec::new(),
        buffer_out: 0,
        interleave_buf: Vec::new(),
        last_ref_pts: VLC_TICK_INVALID,
        buggy_pts_detect: VLC_TICK_INVALID,
        last_pts: VLC_TICK_INVALID,
        inited: false,
        sample_bytes: 0,
        frame_size: 0,
        samples_delay: 0,
        planar: false,
        variable: false,
        pts: VLC_TICK_INVALID,
        buffer_date: DateState::default(),
        channels_to_reorder: 0,
        reorder_layout: [0; AOUT_CHAN_MAX],
        key_int: cfg.keyint,
        b_frames: cfg.bframes,
        vtolerance: cfg.vt.saturating_mul(1000),
        qmin: cfg.qmin,
        qmax: cfg.qmax,
        hq,
        rc_buffer_size: cfg.rc_buffer_size,
        rc_buffer_aggressivity: cfg.rc_buffer_aggressivity,
        pre_me: cfg.pre_me,
        hurry_up: cfg.hurry_up,
        interlace: cfg.interlace,
        interlace_me: cfg.interlace_me,
        i_quant_factor: cfg.i_quant_factor,
        mpeg4_matrix: cfg.mpeg4_matrix,
        trellis: cfg.trellis,
        quality,
        lumi_masking: cfg.lumi_masking,
        dark_masking: cfg.dark_masking,
        p_masking: cfg.p_masking,
        border_masking: cfg.border_masking,
        aac_profile,
        frame: AvFrame::default(),
    };

    let mut options = AvDictionary::new();

    if fmt_in.cat == EsCategory::Video {
        if fmt_in.video.visible_width == 0 || fmt_in.video.visible_height == 0 {
            return Err(VlcError::InvalidArg(format!(
                "invalid size {}x{}",
                fmt_in.video.visible_width, fmt_in.video.visible_height
            )));
        }

        context.codec_type = AvMediaType::Video;
        context.coded_width = fmt_in.video.width;
        context.coded_height = fmt_in.video.height;
        context.width = fmt_in.video.visible_width;
        context.height = fmt_in.video.visible_height;

        probe_video_frame_rate(fmt_in, fmt_out, &mut context, &codec);
        set_video_color_settings(&fmt_in.video, &mut context);

        /* Defaults from ffmpeg.c */
        context.qblur = 0.5;
        context.qcompress = 0.5;
        context.b_quant_offset = 1.25;
        context.b_quant_factor = 1.25;
        context.i_quant_offset = 0.0;
        context.i_quant_factor = -0.8;

        context.lumi_masking = sys.lumi_masking;
        context.dark_masking = sys.dark_masking;
        context.p_masking = sys.p_masking;
        add_av_option_float(&mut options, "border_mask", sys.border_masking);

        if sys.key_int > 0 {
            context.gop_size = sys.key_int;
        }
        context.max_b_frames = sys.b_frames.max(0);
        if context.max_b_frames == 0
            && (fmt_out.codec == VLC_CODEC_MPGV || fmt_out.codec == VLC_CODEC_MP2V)
        {
            context.flags |= AV_CODEC_FLAG_LOW_DELAY;
        }

        let (sar_num, sar_den, _) = av_reduce(
            fmt_in.video.sar_num as i64,
            fmt_in.video.sar_den as i64,
            1 << 30,
        );
        context.sample_aspect_ratio = AvRational::new(sar_num, sar_den);

        fmt_in.codec = VLC_CODEC_I420;
        fmt_in.video.chroma = VLC_CODEC_I420;

        if fmt_out.codec == VLC_CODEC_TIFF {
            fmt_in.codec = VLC_CODEC_RGB24;
            fmt_in.video.chroma = VLC_CODEC_RGB24;
        }

        context.pix_fmt = AvPixelFormat::from_vlc_chroma(fmt_in.video.chroma)
            .map(|(p, _)| p)
            .unwrap_or(AvPixelFormat::Yuv420p);

        if !codec.pix_fmts.is_empty() {
            let mut chosen = codec.pix_fmts[0];
            'outer: for &cand in &codec.pix_fmts {
                for &pref in AvPixelFormat::VLC_PREFERRED {
                    if cand == pref {
                        chosen = cand;
                        break 'outer;
                    }
                }
            }
            context.pix_fmt = chosen;
            let vlc_chroma = chosen.to_vlc_chroma();
            fmt_in.video.chroma = vlc_chroma;
            fmt_in.codec = vlc_chroma;
        }

        if sys.i_quant_factor != 0.0 {
            context.i_quant_factor = sys.i_quant_factor;
        }

        add_av_option_int(&mut options, "noise_reduction", cfg.noise_reduction);

        if sys.mpeg4_matrix {
            context.intra_matrix = Some(MPEG4_DEFAULT_INTRA_MATRIX);
            context.inter_matrix = Some(MPEG4_DEFAULT_NON_INTRA_MATRIX);
        }

        if sys.pre_me {
            add_av_option_int(&mut options, "mepre", 1);
            context.me_pre_cmp = FF_CMP_CHROMA;
        }

        if sys.interlace {
            if context.height <= 280 {
                if context.height != 16 || context.width != 16 {
                    diagnostics.push(format!(
                        "disabling interlaced video because height={} <= 280",
                        context.height
                    ));
                }
            } else {
                context.flags |= AV_CODEC_FLAG_INTERLACED_DCT;
                if sys.interlace_me {
                    context.flags |= AV_CODEC_FLAG_INTERLACED_ME;
                }
            }
        }

        context.trellis = if sys.trellis { 1 } else { 0 };

        if sys.qmin > 0 && sys.qmin == sys.qmax {
            context.flags |= AV_CODEC_FLAG_QSCALE;
        }

        if codec_id.requires_single_thread() {
            threads = 1;
        }

        if sys.vtolerance > 0 {
            context.bit_rate_tolerance = sys.vtolerance;
        }

        if fmt_out.bitrate > 0 && sys.qmax == 0 && sys.qmin == 0 {
            sys.qmax = 51;
            sys.qmin = 3;
        }

        if sys.qmin > 0 {
            context.qmin = sys.qmin;
            context.mb_lmin = sys.qmin * FF_QP2LAMBDA;
            add_av_option_int(&mut options, "lmin", context.mb_lmin);
        }
        if sys.qmax > 0 {
            context.qmax = sys.qmax;
            context.mb_lmax = sys.qmax * FF_QP2LAMBDA;
            add_av_option_int(&mut options, "lmax", context.mb_lmax);
        }
        context.max_qdiff = 3;
        context.mb_decision = sys.hq;

        if sys.quality != 0 && fmt_out.bitrate == 0 {
            context.flags |= AV_CODEC_FLAG_QSCALE;
            context.global_quality = sys.quality;
        } else {
            options.insert("qsquish".into(), "1.0".into());
            if sys.rc_buffer_size == 0 {
                sys.rc_buffer_size = (fmt_out.bitrate as i32).saturating_mul(8) / 2;
            }
            context.rc_max_rate = fmt_out.bitrate;
            context.rc_min_rate = fmt_out.bitrate;
            context.rc_buffer_size = sys.rc_buffer_size;
            context.rc_initial_buffer_occupancy = sys.rc_buffer_size.saturating_mul(3) / 4;
            add_av_option_float(
                &mut options,
                "rc_buffer_aggressivity",
                sys.rc_buffer_aggressivity,
            );
        }
    } else if fmt_in.cat == EsCategory::Audio {
        context.codec_type = AvMediaType::Audio;
        context.sample_fmt = codec
            .sample_fmts
            .first()
            .copied()
            .unwrap_or(AvSampleFormat::S16);

        if context.sample_fmt.to_vlc_audio_format() != fmt_in.codec && !codec.sample_fmts.is_empty()
        {
            for &sf in &codec.sample_fmts {
                if sf != AvSampleFormat::None && sf.to_vlc_audio_format() == fmt_in.codec {
                    context.sample_fmt = sf;
                    break;
                }
            }
        }

        sys.planar = context.sample_fmt.is_planar();
        if sys.planar && !codec.sample_fmts.is_empty() {
            for &sf in &codec.sample_fmts {
                if sf != AvSampleFormat::None && !sf.is_planar() {
                    context.sample_fmt = sf;
                    break;
                }
            }
        }
        fmt_in.codec = context.sample_fmt.to_vlc_audio_format();
        sys.planar = context.sample_fmt.is_planar();

        context.sample_rate = fmt_out.audio.rate;
        sys.buffer_date.init(fmt_out.audio.rate, 1);
        context.time_base = AvRational::new(1, context.sample_rate as i32);

        sys.channels_to_reorder = 0;
        let ch_count = fmt_out.audio.channels as usize;
        context.channels = fmt_out.audio.channels;
        context.channel_layout = CHANNEL_MASK
            .get(ch_count)
            .map(|&(_, av_mask)| av_mask)
            .unwrap_or(0);

        let mut pi_order_dst = [0u32; AOUT_CHAN_MAX + 1];
        let mut order_mask = 0u32;
        let mut channels_src = 0usize;
        for &(lavc_ch, vlc_ch) in PI_CHANNELS_MAP {
            if (context.channel_layout & lavc_ch) != 0 && channels_src < AOUT_CHAN_MAX {
                pi_order_dst[channels_src] = vlc_ch;
                channels_src += 1;
                order_mask |= vlc_ch;
            }
        }
        if channels_src != ch_count {
            diagnostics.push("Channel layout not understood".into());
        }
        sys.channels_to_reorder =
            aout_check_channel_reorder(None, &pi_order_dst, order_mask, &mut sys.reorder_layout);

        if fmt_out.codec == VLC_CODEC_MP4A {
            context.profile = sys.aac_profile as i32;
        }
    }

    context.bit_rate = fmt_out.bitrate;

    if codec_id == AvCodecId::Vp8 {
        context.bit_rate_tolerance = (fmt_out.bitrate as i32)
            .saturating_mul(2)
            .max(sys.vtolerance)
            .max(0);
        if cfg.keyint == 0 {
            context.gop_size = 120;
        }
        if fmt_out.video.visible_height >= 720 {
            if cfg.qmin == 0 {
                context.qmin = 10;
                context.mb_lmin = 10 * FF_QP2LAMBDA;
                add_av_option_int(&mut options, "lmin", context.mb_lmin);
            }
            if cfg.qmax == 0 {
                context.qmax = 42;
                context.mb_lmax = 42 * FF_QP2LAMBDA;
                add_av_option_int(&mut options, "lmax", context.mb_lmax);
            }
        } else if cfg.qmin == 0 {
            context.qmin = 1;
            context.mb_lmin = FF_QP2LAMBDA;
            add_av_option_int(&mut options, "lmin", context.mb_lmin);
        }
    }

    if codec_id == AvCodecId::RawVideo {
        fmt_in.video.chroma = fmt_out.codec;
        fmt_in.codec = fmt_out.codec;
        if let Some((pf, uv_flipped)) = AvPixelFormat::from_vlc_chroma(fmt_in.video.chroma) {
            context.pix_fmt = pf;
            if uv_flipped {
                diagnostics.push(format!(
                    "VLC chroma needs UV planes swapping {}",
                    fmt_in.video.chroma
                ));
            }
        }
    }

    context.extradata.clear();
    context.flags |= AV_CODEC_FLAG_GLOBAL_HEADER;

    context.thread_count = if threads >= 1 {
        threads
    } else {
        backend.cpu_count()
    };

    if !cfg.options.is_empty() {
        parse_av_options(&cfg.options, &mut options);
    }

    let open_res = backend.open_encoder(&mut context, &codec, &mut options);
    for unknown_key in options.keys() {
        diagnostics.push(format!("Unknown option \"{unknown_key}\""));
    }

    if let Err(err) = open_res {
        if fmt_in.cat != EsCategory::Audio
            || (fmt_out.audio.channels <= 2
                && codec_id != AvCodecId::Mp2
                && codec_id != AvCodecId::Mp3)
        {
            return Err(err);
        }

        if fmt_out.audio.channels > 2 {
            context.channels = 2;
            context.channel_layout = CHANNEL_MASK[2].1;
            fmt_in.audio.channels = 2;
            fmt_out.audio.channels = 2;
            fmt_in.audio.physical_channels = AOUT_CHANS_STEREO;
            fmt_out.audio.physical_channels = AOUT_CHANS_STEREO;
            sys.channels_to_reorder = 0;
            diagnostics.push("stereo mode selected (codec limitation)".into());
        }

        if codec_id == AvCodecId::Mp2 || codec_id == AvCodecId::Mp3 {
            let mut freq_idx = MPA_FREQ_TAB
                .iter()
                .position(|&f| f == fmt_out.audio.rate)
                .unwrap_or(MPA_FREQ_TAB.len());
            if freq_idx == MPA_FREQ_TAB.len() {
                diagnostics.push(format!(
                    "MPEG audio doesn't support frequency={}",
                    fmt_out.audio.rate
                ));
                context.sample_rate = 44100;
                fmt_in.audio.rate = 44100;
                fmt_out.audio.rate = 44100;
                freq_idx = 0;
            }

            let row = freq_idx / 3;
            let bitrate_kbps = (fmt_out.bitrate / 1000) as u16;
            let mut br_idx = 1usize;
            while br_idx < 14 {
                if bitrate_kbps <= MPA_BITRATE_TAB[row][br_idx] {
                    break;
                }
                br_idx += 1;
            }
            let target_kbps = MPA_BITRATE_TAB[row][br_idx];
            if bitrate_kbps != target_kbps {
                let target_bps = (target_kbps as u32) * 1000;
                diagnostics.push(format!(
                    "MPEG audio doesn't support bitrate={}, using {}",
                    fmt_out.bitrate, target_bps
                ));
                fmt_out.bitrate = target_bps;
                context.bit_rate = target_bps;
            }
        }

        backend.open_encoder(&mut context, &codec, &mut options)?;
    }

    if codec_id == AvCodecId::Flac {
        fmt_out.extra = build_flac_extradata(&context.extradata);
    } else {
        fmt_out.extra = context.extradata.clone();
    }

    context.flags &= !AV_CODEC_FLAG_GLOBAL_HEADER;

    if fmt_in.cat == EsCategory::Audio {
        fmt_in.codec = context.sample_fmt.to_vlc_audio_format();
        fmt_in.audio.bitspersample = aout_bits_per_sample(fmt_in.codec);
        sys.sample_bytes = (fmt_in.audio.bitspersample / 8) as usize;
        sys.frame_size = if context.frame_size > 1 {
            context.frame_size
        } else {
            AV_INPUT_BUFFER_MIN_SIZE
        };
        sys.buffer_out = av_samples_get_buffer_size(
            fmt_out.audio.channels as usize,
            sys.frame_size,
            context.sample_fmt,
        );
        sys.buffer = vec![0u8; sys.buffer_out];
        fmt_out.audio.frame_length = context.frame_size as u32;
        fmt_out.audio.blockalign = context.block_align;
        fmt_out.audio.bitspersample = aout_bits_per_sample(fmt_out.codec);
        sys.variable = context.frame_size == 0;

        if sys.planar {
            sys.interleave_buf = vec![0u8; sys.buffer_out];
        }
    }

    sys.context = context;

    Ok(AvEncoder {
        fmt_in: fmt_in.clone(),
        fmt_out: fmt_out.clone(),
        threads,
        sys,
        diagnostics,
    })
}

/// Applies hurry-up quality tradeoffs to the frame & codec context (`check_hurry_up`).
pub fn check_hurry_up(sys: &mut EncoderSys, frame: &mut AvFrame, current_date: VlcTick) {
    let frame_pts = from_av_ts(frame.pts);
    if current_date.saturating_add(HURRY_UP_GUARD3) > frame_pts {
        sys.context.mb_decision = MbDecision::Simple;
        sys.context.trellis = 0;
    } else {
        sys.context.mb_decision = sys.hq;
        if current_date.saturating_add(HURRY_UP_GUARD2) > frame_pts {
            sys.context.trellis = 0;
        } else {
            sys.context.trellis = if sys.trellis { 1 } else { 0 };
        }
    }

    if current_date.saturating_add(HURRY_UP_GUARD1) > frame_pts {
        frame.pict_type = AvPictureType::P;
    }
}

/// Sends a frame (or `None` to flush) and receives one packet (`encode_avframe`).
pub fn encode_avframe<B: AvCodecBackend>(
    sys: &EncoderSys,
    frame: Option<&AvFrame>,
    backend: &mut B,
) -> Option<VlcFrame> {
    if backend.send_frame(&sys.context, frame).is_err() && frame.is_some() {
        return None;
    }
    let pkt = backend.receive_packet(&sys.context).ok().flatten()?;
    vlc_av_packet_wrap(&pkt, &sys.context)
}

/// Encodes one video picture or flushes when `pict` is `None` (`EncodeVideo`).
pub fn encode_video<B: AvCodecBackend>(
    enc: &mut AvEncoder,
    pict: Option<&Picture>,
    backend: &mut B,
) -> Option<VlcFrame> {
    let mut has_frame = false;
    if let Some(p_pict) = pict {
        let sys = &mut enc.sys;
        sys.frame.unref();

        for plane in &p_pict.planes {
            sys.frame.data.push(plane.pixels.clone());
            sys.frame.linesize.push(plane.pitch);
        }

        sys.frame.pict_type = AvPictureType::None;
        sys.frame.repeat_pict = p_pict.nb_fields - 2;
        if p_pict.progressive {
            sys.frame.flags &= !AV_FRAME_FLAG_INTERLACED;
        } else {
            sys.frame.flags |= AV_FRAME_FLAG_INTERLACED;
        }
        if p_pict.top_field_first {
            sys.frame.flags |= AV_FRAME_FLAG_TOP_FIELD_FIRST;
        } else {
            sys.frame.flags &= !AV_FRAME_FLAG_TOP_FIELD_FIRST;
        }

        sys.frame.pixel_format = sys.context.pix_fmt;
        sys.frame.width = sys.context.width;
        sys.frame.height = sys.context.height;

        sys.frame.pts = if p_pict.date != VLC_TICK_INVALID {
            to_avscale(p_pict.date - VLC_TICK_0, sys.context.time_base)
        } else {
            AV_NOPTS_VALUE
        };

        if sys.hurry_up && sys.frame.pts != AV_NOPTS_VALUE {
            let now = backend.tick_now();
            let mut frame_tmp = sys.frame.clone();
            check_hurry_up(sys, &mut frame_tmp, now);
            sys.frame = frame_tmp;
        }

        if sys.frame.pts != AV_NOPTS_VALUE {
            let av_pts = from_av_ts(sys.frame.pts);
            if sys.last_pts != VLC_TICK_INVALID && sys.last_pts == av_pts {
                enc.diagnostics.push(format!(
                    "almost fed libavcodec with two frames with the same PTS ({})",
                    sys.frame.pts
                ));
                return None;
            } else if sys.last_pts != VLC_TICK_INVALID && sys.last_pts > av_pts {
                enc.diagnostics.push(format!(
                    "almost fed libavcodec with a frame in the past (current: {}, last: {})",
                    sys.frame.pts, sys.last_pts
                ));
                return None;
            } else {
                sys.last_pts = av_pts;
            }
        }

        sys.frame.quality = sys.quality;
        has_frame = true;
    }

    let frame_ref = if has_frame {
        Some(&enc.sys.frame)
    } else {
        None
    };
    encode_avframe(&enc.sys, frame_ref, backend)
}

/// Fills remaining audio delay buffer samples and encodes (`handle_delay_buffer`).
fn handle_delay_buffer<B: AvCodecBackend>(
    enc: &mut AvEncoder,
    buffer_delay: usize,
    mut aout_buf: Option<&mut VlcFrame>,
    aout_offset: &mut usize,
    leftover_samples: usize,
    backend: &mut B,
) -> Option<VlcFrame> {
    let channels = enc.fmt_out.audio.channels as usize;
    let leftover = leftover_samples * channels * enc.sys.sample_bytes;

    enc.sys.frame.unref();
    enc.sys.frame.sample_format = enc.sys.context.sample_fmt;
    enc.sys.frame.nb_samples = leftover_samples + enc.sys.samples_delay;
    enc.sys.frame.channel_layout = enc.sys.context.channel_layout;
    enc.sys.frame.channels = enc.sys.context.channels;

    let buf_date = enc.sys.buffer_date.get();
    if buf_date != VLC_TICK_INVALID {
        let pts = buf_date - VLC_TICK_0;
        enc.sys.frame.pts = to_avscale(pts, enc.sys.context.time_base);
        enc.sys
            .buffer_date
            .increment(enc.sys.frame.nb_samples as u32);
    } else {
        enc.sys.frame.pts = AV_NOPTS_VALUE;
    }

    if let Some(buf) = aout_buf.as_deref_mut() {
        buf.nb_samples = buf.nb_samples.saturating_sub(leftover_samples as u32);
        let src_end = (*aout_offset + leftover).min(buf.data.len());
        let copy_len = src_end.saturating_sub(*aout_offset);
        if buffer_delay + copy_len <= enc.sys.buffer.len() {
            enc.sys.buffer[buffer_delay..buffer_delay + copy_len]
                .copy_from_slice(&buf.data[*aout_offset..src_end]);
        }
        if enc.sys.planar {
            let mut interleave = std::mem::take(&mut enc.sys.interleave_buf);
            aout_deinterleave(
                &mut interleave,
                &enc.sys.buffer,
                enc.sys.frame_size,
                channels,
                enc.fmt_in.codec,
            );
            enc.sys.interleave_buf = interleave;
        }
        *aout_offset += copy_len;
        buf.pts = enc.sys.buffer_date.get();
    }

    if (leftover + buffer_delay) < enc.sys.buffer_out
        && (enc.sys.codec.capabilities & AV_CODEC_CAP_SMALL_LAST_FRAME) == 0
    {
        let start = leftover + buffer_delay;
        let end = enc.sys.buffer_out.min(enc.sys.buffer.len());
        if start < end {
            enc.sys.buffer[start..end].fill(0);
        }
    }

    let frame_payload = if enc.sys.planar {
        enc.sys.interleave_buf[..enc.sys.buffer_out.min(enc.sys.interleave_buf.len())].to_vec()
    } else {
        enc.sys.buffer[..enc.sys.buffer_out.min(enc.sys.buffer.len())].to_vec()
    };
    enc.sys.frame.data = vec![frame_payload];
    enc.sys.frame.linesize = vec![enc.sys.buffer_out];
    enc.sys.samples_delay = 0;

    encode_avframe(&enc.sys, Some(&enc.sys.frame), backend)
}

/// Encodes one audio buffer or flushes when `aout_buf` is `None` (`EncodeAudio`).
/// Returns the chain of encoded packets.
pub fn encode_audio<B: AvCodecBackend>(
    enc: &mut AvEncoder,
    mut aout_buf: Option<VlcFrame>,
    backend: &mut B,
) -> Vec<VlcFrame> {
    let mut chain = Vec::new();
    let channels = enc.fmt_out.audio.channels as usize;
    let samples_left = aout_buf.as_ref().map(|b| b.nb_samples as usize).unwrap_or(0);
    let mut buffer_delay = enc.sys.samples_delay * enc.sys.sample_bytes * channels;

    let leftover_samples = samples_left.min(
        enc.sys
            .frame_size
            .saturating_sub(enc.sys.samples_delay),
    );

    if let Some(buf) = aout_buf.as_mut() {
        if buf.pts != VLC_TICK_INVALID {
            enc.sys.buffer_date.set(buf.pts);
            if enc.sys.samples_delay > 0 {
                enc.sys
                    .buffer_date
                    .decrement(enc.sys.samples_delay as u32);
            }
        }
        if enc.sys.channels_to_reorder > 0 {
            aout_channel_reorder(
                &mut buf.data,
                enc.sys.channels_to_reorder as usize,
                &enc.sys.reorder_layout,
                enc.fmt_in.codec,
            );
        }
    }

    let mut aout_offset = 0usize;

    let should_flush_delay = buffer_delay > 0
        && match aout_buf.as_ref() {
            Some(buf) => {
                leftover_samples <= buf.nb_samples as usize
                    && (leftover_samples + enc.sys.samples_delay) >= enc.sys.frame_size
            }
            None => true,
        };

    if should_flush_delay {
        let Some(blk) = handle_delay_buffer(
            enc,
            buffer_delay,
            aout_buf.as_mut(),
            &mut aout_offset,
            leftover_samples,
            backend,
        ) else {
            return chain;
        };
        chain.push(blk);
        buffer_delay = 0;
    }

    let Some(mut buf) = aout_buf else {
        enc.diagnostics.push("Flushing..".into());
        while let Some(blk) = encode_avframe(&enc.sys, None, backend) {
            chain.push(blk);
        }
        return chain;
    };

    while (enc.sys.frame_size > 0 && buf.nb_samples as usize >= enc.sys.frame_size)
        || (enc.sys.variable && buf.nb_samples > 0)
    {
        enc.sys.frame.unref();
        enc.sys.frame.nb_samples = if enc.sys.variable {
            buf.nb_samples as usize
        } else {
            enc.sys.frame_size
        };
        enc.sys.frame.sample_format = enc.sys.context.sample_fmt;
        enc.sys.frame.channel_layout = enc.sys.context.channel_layout;
        enc.sys.frame.channels = enc.sys.context.channels;

        let buf_date = enc.sys.buffer_date.get();
        if buf_date != VLC_TICK_INVALID {
            enc.sys.frame.pts = to_avscale(buf_date - VLC_TICK_0, enc.sys.context.time_base);
        } else {
            enc.sys.frame.pts = AV_NOPTS_VALUE;
        }

        let in_bytes = enc.sys.frame.nb_samples * channels * enc.sys.sample_bytes;
        let src_end = (aout_offset + in_bytes).min(buf.data.len());
        let avail = src_end.saturating_sub(aout_offset);

        if enc.sys.planar {
            let mut buffer = std::mem::take(&mut enc.sys.buffer);
            aout_deinterleave(
                &mut buffer,
                &buf.data[aout_offset..src_end],
                enc.sys.frame.nb_samples,
                channels,
                enc.fmt_in.codec,
            );
            enc.sys.buffer = buffer;
        } else if avail <= enc.sys.buffer.len() {
            enc.sys.buffer[..avail].copy_from_slice(&buf.data[aout_offset..src_end]);
        }

        let payload_len = enc.sys.buffer_out.min(enc.sys.buffer.len());
        enc.sys.frame.data = vec![enc.sys.buffer[..payload_len].to_vec()];
        enc.sys.frame.linesize = vec![enc.sys.buffer_out];

        aout_offset += avail;
        buf.nb_samples = buf
            .nb_samples
            .saturating_sub(enc.sys.frame.nb_samples as u32);
        if enc.sys.buffer_date.get() != VLC_TICK_INVALID {
            enc.sys
                .buffer_date
                .increment(enc.sys.frame.nb_samples as u32);
        }

        if let Some(blk) = encode_avframe(&enc.sys, Some(&enc.sys.frame), backend) {
            chain.push(blk);
        }
    }

    if buf.nb_samples > 0 {
        let rem_bytes = buf.nb_samples as usize * enc.sys.sample_bytes * channels;
        let src_end = (aout_offset + rem_bytes).min(buf.data.len());
        let copy_len = src_end.saturating_sub(aout_offset);
        if buffer_delay + copy_len <= enc.sys.buffer.len() {
            enc.sys.buffer[buffer_delay..buffer_delay + copy_len]
                .copy_from_slice(&buf.data[aout_offset..src_end]);
        }
        enc.sys.samples_delay += buf.nb_samples as usize;
    }

    chain
}

/// Releases encoder state (`EndVideoEnc`).
pub fn end_video_enc(enc: AvEncoder) {
    drop(enc);
}

/// Shared wrapper alias if needed by callers expecting `Arc<ThreadContext>`.
pub type SharedThreadContext = Arc<ThreadContext>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_constants_and_tables() {
        assert_eq!(HURRY_UP_GUARD1, 450_000);
        assert_eq!(HURRY_UP_GUARD2, 300_000);
        assert_eq!(HURRY_UP_GUARD3, 100_000);
        assert_eq!(MPA_FREQ_TAB[0], 44100);
        assert_eq!(MPA_BITRATE_TAB[0][14], 384);
        assert_eq!(MPA_BITRATE_TAB[1][14], 160);
        assert_eq!(MPEG4_DEFAULT_INTRA_MATRIX[0], 8);
        assert_eq!(MPEG4_DEFAULT_NON_INTRA_MATRIX[63], 33);
        assert!(AvCodecId::Mjpeg.requires_single_thread());
        assert!(!AvCodecId::H264.requires_single_thread());
    }

    #[test]
    fn test_aac_profile_and_flac_extradata() {
        assert_eq!(AacProfile::parse("hev2"), (AacProfile::HeV2, true));
        assert_eq!(AacProfile::parse("hev1"), (AacProfile::He, true));
        assert_eq!(AacProfile::parse("unknown"), (AacProfile::Low, false));

        let extra = build_flac_extradata(&[0x12, 0x34, 0x56]);
        assert_eq!(&extra[0..4], b"fLaC");
        assert_eq!(extra[4], 0x80);
        assert_eq!(&extra[5..8], &[0, 0, 3]);
        assert_eq!(&extra[8..], &[0x12, 0x34, 0x56]);
    }

    #[test]
    fn test_video_init_and_pts_monotonicity() {
        let mut backend = PureAvCodecBackend::new();
        backend.codecs.push(AvCodecDescriptor {
            id: AvCodecId::Mpeg4,
            name: "mpeg4".into(),
            capabilities: 0,
            supported_framerates: vec![AvRational::new(25, 1), AvRational::new(30, 1)],
            pix_fmts: vec![AvPixelFormat::Yuv420p],
            sample_fmts: vec![],
        });

        let mut fmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_I420,
            video: VideoFormat {
                width: 640,
                height: 480,
                visible_width: 640,
                visible_height: 480,
                sar_num: 1,
                sar_den: 1,
                ..VideoFormat::default()
            },
            ..EsFormat::default()
        };
        let mut fmt_out = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_MP4V,
            bitrate: 1_000_000,
            ..EsFormat::default()
        };

        let mut enc =
            init_video_enc(&mut fmt_in, &mut fmt_out, 0, &EncoderConfig::default(), &mut backend)
                .expect("video init should succeed");
        assert_eq!(enc.sys.context.time_base, AvRational::new(1, 25));

        let mut pict = Picture {
            planes: vec![PicturePlane {
                pixels: vec![0xaa; 16],
                pitch: 16,
            }],
            date: VLC_TICK_0 + vlc_tick_from_ms(40),
            nb_fields: 2,
            progressive: true,
            top_field_first: false,
        };
        let f1 = encode_video(&mut enc, Some(&pict), &mut backend);
        assert!(f1.is_some());

        // Duplicate PTS must be rejected.
        let dup = encode_video(&mut enc, Some(&pict), &mut backend);
        assert!(dup.is_none());

        // Past PTS must be rejected.
        pict.date = VLC_TICK_0;
        let past = encode_video(&mut enc, Some(&pict), &mut backend);
        assert!(past.is_none());

        end_video_enc(enc);
    }

    #[test]
    fn test_audio_delay_buffer_and_mp3_fallback() {
        let mut backend = PureAvCodecBackend::new();
        backend.fail_open_first = true;
        backend.codecs.push(AvCodecDescriptor {
            id: AvCodecId::Mp3,
            name: "libmp3lame".into(),
            capabilities: 0,
            supported_framerates: vec![],
            pix_fmts: vec![],
            sample_fmts: vec![AvSampleFormat::S16p, AvSampleFormat::S16],
        });

        let mut fmt_in = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_S16N,
            audio: AudioFormat {
                rate: 11025,
                channels: 4,
                ..AudioFormat::default()
            },
            ..EsFormat::default()
        };
        let mut fmt_out = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP3,
            bitrate: 127_000,
            audio: AudioFormat {
                rate: 11025,
                channels: 4,
                ..AudioFormat::default()
            },
            ..EsFormat::default()
        };

        let mut enc =
            init_video_enc(&mut fmt_in, &mut fmt_out, 1, &EncoderConfig::default(), &mut backend)
                .expect("MP3 fallback retry should succeed");

        assert_eq!(enc.fmt_out.audio.channels, 2);
        assert_eq!(enc.fmt_out.audio.rate, 44100);
        assert_eq!(enc.fmt_out.bitrate, 128_000);
        assert!(!enc.sys.planar);
        assert_eq!(enc.sys.frame_size, 1024);

        // Feed half a frame (512 samples) -> buffered in delay buffer, no packet yet.
        let mut half = VlcFrame::new(vec![1u8; 512 * 2 * 2]);
        half.nb_samples = 512;
        half.pts = VLC_TICK_0;
        let out1 = encode_audio(&mut enc, Some(half), &mut backend);
        assert!(out1.is_empty());
        assert_eq!(enc.sys.samples_delay, 512);

        // Flush -> pads remaining 512 samples and emits one packet.
        let out2 = encode_audio(&mut enc, None, &mut backend);
        assert_eq!(out2.len(), 1);
        assert_eq!(enc.sys.samples_delay, 0);
    }

    #[test]
    fn test_packet_wrap_and_hurry_up() {
        let ctx = AvCodecContext {
            time_base: AvRational::new(1, 1000),
            mb_decision: MbDecision::Rd,
            trellis: 1,
            ..AvCodecContext::default()
        };
        let pkt = AvPacket {
            data: vec![1, 2, 3],
            flags: AV_PKT_FLAG_KEY | AV_PKT_FLAG_CORRUPT,
            pts: 50,
            dts: 40,
            duration: 20,
            quality_stats_pict_type: Some(AvPictureType::B as u8),
        };
        let wrapped = vlc_av_packet_wrap(&pkt, &ctx).unwrap();
        assert_eq!(wrapped.pts, VLC_TICK_0 + 50_000);
        assert_eq!(wrapped.dts, VLC_TICK_0 + 40_000);
        assert_eq!(wrapped.length, 20_000);
        assert_ne!(wrapped.flags & BLOCK_FLAG_TYPE_I, 0);
        assert_ne!(wrapped.flags & BLOCK_FLAG_CORRUPTED, 0);
        assert_ne!(wrapped.flags & BLOCK_FLAG_TYPE_B, 0);

        let mut sys = EncoderSys {
            codec: AvCodecDescriptor::default(),
            context: ctx.clone(),
            buffer: Vec::new(),
            buffer_out: 0,
            interleave_buf: Vec::new(),
            last_ref_pts: VLC_TICK_INVALID,
            buggy_pts_detect: VLC_TICK_INVALID,
            last_pts: VLC_TICK_INVALID,
            inited: true,
            sample_bytes: 0,
            frame_size: 0,
            samples_delay: 0,
            planar: false,
            variable: false,
            pts: VLC_TICK_INVALID,
            buffer_date: DateState::default(),
            channels_to_reorder: 0,
            reorder_layout: [0; AOUT_CHAN_MAX],
            key_int: 0,
            b_frames: 0,
            vtolerance: 0,
            qmin: 0,
            qmax: 0,
            hq: MbDecision::Rd,
            rc_buffer_size: 0,
            rc_buffer_aggressivity: 1.0,
            pre_me: false,
            hurry_up: true,
            interlace: false,
            interlace_me: false,
            i_quant_factor: 0.0,
            mpeg4_matrix: false,
            trellis: true,
            quality: 0,
            lumi_masking: 0.0,
            dark_masking: 0.0,
            p_masking: 0.0,
            border_masking: 0.0,
            aac_profile: AacProfile::Low,
            frame: AvFrame::default(),
        };
        let mut av_frame = AvFrame {
            pts: to_av_ts(VLC_TICK_0 + vlc_tick_from_ms(50)),
            ..AvFrame::default()
        };
        check_hurry_up(&mut sys, &mut av_frame, VLC_TICK_0);
        assert_eq!(sys.context.mb_decision, MbDecision::Simple);
        assert_eq!(sys.context.trellis, 0);
        assert_eq!(av_frame.pict_type, AvPictureType::P);
    }
}
