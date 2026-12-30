//! Pure-Rust port of `videolan/vlc` `modules/codec/omxil/mediacodec.c`
//! (with matching declarations from `modules/codec/omxil/mediacodec.h`).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/omxil/mediacodec.c`
//! - Copyright (C) 2012 Martin Storsjo
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module ports the Android MediaCodec decoder state machine, codec MIME
//! and profile mapping, colorimetry conversion, CSD/extradata parsing (H.264,
//! HEVC, VC-1, WMV3, MPEG-2), timestamp FIFO, picture-context reference pool,
//! audio channel extraction, and synchronized input/output queue orchestration
//! into 100% self-contained safe Rust.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use crate::prelude::*;

// ============================================================================
// Constants & Configuration Keys
// ============================================================================

/// Private shift used by VLC `BLOCK_FLAG_PRIVATE_SHIFT` (bit 16).
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 16;
/// Codec-specific configuration data flag (`BLOCK_FLAG_CSD`).
pub const BLOCK_FLAG_CSD: u32 = 0x01 << BLOCK_FLAG_PRIVATE_SHIFT;

/// Standard VLC block flags referenced by `mediacodec.c`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0002;
pub const BLOCK_FLAG_PREROLL: u32 = 0x0200;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x0400;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x0800;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x1000;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

/// Internal decode flags (`DECODE_FLAG_*`).
pub const DECODE_FLAG_RESTART: u32 = 0x01;
pub const DECODE_FLAG_DRAIN: u32 = 0x02;

/// Maximum number of in-flight picture contexts (`MAX_PIC`).
pub const MAX_PIC: usize = 64;
/// Maximum number of Codec Specific Data buffers (`MAX_CSD_COUNT`).
pub const MAX_CSD_COUNT: usize = 3;
/// Capacity of the video PTS/DTS fallback FIFO (`timestamp_FifoNew(32)`).
pub const TIMESTAMP_FIFO_CAPACITY: usize = 32;
/// Maximum AImageReader image count (`max_images = 32`).
pub const AIMAGE_READER_MAX_IMAGES: i32 = 32;
/// Drain wait timeout in microseconds (`INT64_C(3000000)`).
pub const DRAIN_TIMEOUT_US: i64 = 3_000_000;

/// TI OMX color format requiring `crop_top / 2` slice-height adjustment.
pub const OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR: i32 = 0x7F00_0100;

/// `mc_api` status codes from `mediacodec.h`.
pub const MC_API_ERROR: i32 = -1;
pub const MC_API_INFO_TRYAGAIN: i32 = -11;
pub const MC_API_INFO_OUTPUT_FORMAT_CHANGED: i32 = -12;
pub const MC_API_INFO_OUTPUT_BUFFERS_CHANGED: i32 = -13;

/// MediaCodec / OMX quirks bitmask (`mediacodec.h`).
pub const MC_API_NO_QUIRKS: u32 = 0;
pub const MC_API_QUIRKS_NEED_CSD: u32 = 0x1;
pub const MC_API_VIDEO_QUIRKS_IGNORE_PADDING: u32 = 0x2;
pub const MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED: u32 = 0x4;
pub const MC_API_AUDIO_QUIRKS_NEED_CHANNELS: u32 = 0x8;
pub const MC_API_VIDEO_QUIRKS_ADAPTIVE: u32 = 0x1000;
pub const MC_API_VIDEO_QUIRKS_IGNORE_SIZE: u32 = 0x2000;

/// Module configuration keys (`CFG_PREFIX = "mediacodec-"`).
pub const CFG_PREFIX: &str = "mediacodec-";
pub const CFG_MEDIACODEC_ENABLE: &str = "mediacodec";
pub const CFG_MEDIACODEC_DR: &str = "mediacodec-dr";
pub const CFG_MEDIACODEC_AUDIO: &str = "mediacodec-audio";
pub const CFG_MEDIACODEC_TUNNELED_PLAYBACK: &str = "mediacodec-tunneled-playback";
pub const CFG_LOW_DELAY: &str = "low-delay";
pub const VAR_MEDIACODEC_FAILED: &str = "mediacodec-failed";

/// VC-1 initialization sequence header start code (`00 00 01 0F`).
pub const VC1_SEQ_START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0x0f];
/// VC-1 start code 3-byte prefix (`00 00 01`).
pub const VC1_START_CODE_PREFIX: [u8; 3] = [0x00, 0x00, 0x01];
/// VC-1 frame start code (`00 00 01 0D`).
pub const VC1_FRAME_START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0x0d];
/// MPEG-2 sequence header start code byte (`0xB3`).
pub const MPEG2_SEQUENCE_HEADER_STARTCODE: u8 = 0xB3;

/// MPEG-2 DVD aspect ratio table (`mpeg2_aspect[16][2]`).
pub const MPEG2_ASPECT: [(i32, i32); 16] = [
    (0, 0),   // reserved
    (0, 0),   // DAR = 0:0 -> SAR = 1:1
    (4, 3),
    (16, 9),
    (221, 100),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
    (0, 0),
];

// ============================================================================
// Codec FourCC Constants
// ============================================================================

pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_WMV3: VlcFourcc = VlcFourcc::from_bytes(*b"WMV3");
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"WVC1");
pub const VLC_CODEC_VP8: VlcFourcc = VlcFourcc::from_bytes(*b"VP80");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_APV: VlcFourcc = VlcFourcc::from_bytes(*b"apv1");
pub const VLC_CODEC_ANDROID_OPAQUE: VlcFourcc = VlcFourcc::from_bytes(*b"ANOP");

pub const VLC_CODEC_AMR_NB: VlcFourcc = VlcFourcc::from_bytes(*b"samr");
pub const VLC_CODEC_AMR_WB: VlcFourcc = VlcFourcc::from_bytes(*b"sawb");
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");
pub const VLC_CODEC_MP4A: VlcFourcc = VlcFourcc::from_bytes(*b"mp4a");
pub const VLC_CODEC_QCELP: VlcFourcc = VlcFourcc::from_bytes(*b"Qclp");
pub const VLC_CODEC_VORBIS: VlcFourcc = VlcFourcc::from_bytes(*b"vorb");
pub const VLC_CODEC_OPUS: VlcFourcc = VlcFourcc::from_bytes(*b"Opus");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_FLAC: VlcFourcc = VlcFourcc::from_bytes(*b"flac");
pub const VLC_CODEC_GSM: VlcFourcc = VlcFourcc::from_bytes(*b"gsm ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_ALAC: VlcFourcc = VlcFourcc::from_bytes(*b"alac");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

// ============================================================================
// Audio Channel Bitmasks (`vlc_aout.h` & Android AudioFormat order)
// ============================================================================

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
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x1_0000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x2_0000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x4_0000;

/// Maximum number of output audio channels in VLC (`AOUT_CHAN_MAX` = 9, while
/// Android `pi_audio_order_src` carries 15 channel positions).
pub const AOUT_CHAN_MAX: usize = 16;

/// Android `AudioFormat` channel bit order (`pi_audio_order_src`).
pub const PI_AUDIO_ORDER_SRC: [u32; 15] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

/// VLC canonical output channel order (`pi_vlc_chan_order_wg4`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; 9] = [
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

// ============================================================================
// Colorimetry Enums & Conversions
// ============================================================================

/// MediaCodec color range (`enum mc_media_format_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum McColorRange {
    #[default]
    Unspecified = 0x0,
    Full = 0x1,
    Limited = 0x2,
}

/// MediaCodec color standard (`enum mc_media_format_color_standard_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum McColorStandard {
    #[default]
    Unspecified = 0x0,
    Bt709 = 0x1,
    Bt601_625 = 0x2,
    Bt601_625Unadjusted = 0x3,
    Bt601_525 = 0x4,
    Bt601_525_240M = 0x5,
    Bt2020Nc = 0x6,
    Bt2020 = 0x7,
    Bt470M = 0x8,
    Film = 0x9,
}

/// MediaCodec color transfer (`enum mc_media_format_color_transfer_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum McColorTransfer {
    #[default]
    Unspecified = 0x0,
    Linear = 0x1,
    Srgb = 0x2,
    Bt709 = 0x3,
    Gamma22 = 0x4,
    Gamma28 = 0x5,
    St2084 = 0x6,
    Hlg = 0x7,
}

/// VLC `video_color_range_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// VLC `video_color_primaries_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    Bt470M,
    DciP3,
}

/// VLC `video_color_space_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Smpte240,
    Bt2020,
}

/// VLC `video_transfer_func_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    SmpteSt2084,
    Hlg,
    Bt709,
    Srgb,
}

/// VLC `video_orientation_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    Normal,
    Rotated90,
    Rotated180,
    Rotated270,
    HFlipped,
    VFlipped,
    Transposed,
    AntiTransposed,
}

/// VLC `video_projection_mode_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// MediaCodec color metadata (`struct mc_video_color_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct McVideoColorInfo {
    pub range: McColorRange,
    pub standard: McColorStandard,
    pub transfer: McColorTransfer,
}

pub const fn vlc_to_mc_color_range(vlc_range: VideoColorRange) -> McColorRange {
    match vlc_range {
        VideoColorRange::Full => McColorRange::Full,
        VideoColorRange::Limited => McColorRange::Limited,
        VideoColorRange::Undef => McColorRange::Unspecified,
    }
}

pub const fn mc_to_vlc_color_range(mc_range: McColorRange) -> VideoColorRange {
    match mc_range {
        McColorRange::Full => VideoColorRange::Full,
        McColorRange::Limited => VideoColorRange::Limited,
        McColorRange::Unspecified => VideoColorRange::Undef,
    }
}

pub const fn vlc_to_mc_color_standard(
    vlc_primaries: VideoColorPrimaries,
    vlc_colorspace: VideoColorSpace,
) -> McColorStandard {
    match vlc_primaries {
        VideoColorPrimaries::Bt601_525 => match vlc_colorspace {
            VideoColorSpace::Bt601 => McColorStandard::Bt601_525,
            VideoColorSpace::Smpte240 => McColorStandard::Bt601_525_240M,
            _ => McColorStandard::Unspecified,
        },
        VideoColorPrimaries::Bt601_625 => match vlc_colorspace {
            VideoColorSpace::Bt601 => McColorStandard::Bt601_625,
            _ => McColorStandard::Unspecified,
        },
        VideoColorPrimaries::Bt709 => match vlc_colorspace {
            VideoColorSpace::Bt709 => McColorStandard::Bt709,
            _ => McColorStandard::Unspecified,
        },
        VideoColorPrimaries::Bt2020 => match vlc_colorspace {
            VideoColorSpace::Bt2020 => McColorStandard::Bt2020,
            _ => McColorStandard::Unspecified,
        },
        VideoColorPrimaries::Bt470M
        | VideoColorPrimaries::DciP3
        | VideoColorPrimaries::Undef => McColorStandard::Unspecified,
    }
}

pub const fn mc_to_vlc_primaries(mc_standard: McColorStandard) -> VideoColorPrimaries {
    match mc_standard {
        McColorStandard::Bt709 => VideoColorPrimaries::Bt709,
        McColorStandard::Bt601_625 | McColorStandard::Bt601_625Unadjusted => {
            VideoColorPrimaries::Bt601_625
        }
        McColorStandard::Bt601_525 | McColorStandard::Bt601_525_240M => {
            VideoColorPrimaries::Bt601_525
        }
        McColorStandard::Bt2020 => VideoColorPrimaries::Bt2020,
        McColorStandard::Bt470M => VideoColorPrimaries::Bt470M,
        McColorStandard::Film => VideoColorPrimaries::DciP3,
        McColorStandard::Unspecified | McColorStandard::Bt2020Nc => VideoColorPrimaries::Undef,
    }
}

pub const fn mc_to_vlc_color_space(mc_standard: McColorStandard) -> VideoColorSpace {
    match mc_standard {
        McColorStandard::Bt709 => VideoColorSpace::Bt709,
        McColorStandard::Bt601_625 | McColorStandard::Bt601_525 => VideoColorSpace::Bt601,
        McColorStandard::Bt601_525_240M => VideoColorSpace::Smpte240,
        McColorStandard::Bt2020 => VideoColorSpace::Bt2020,
        McColorStandard::Bt601_625Unadjusted
        | McColorStandard::Bt470M
        | McColorStandard::Film
        | McColorStandard::Unspecified
        | McColorStandard::Bt2020Nc => VideoColorSpace::Undef,
    }
}

pub const fn vlc_to_mc_color_transfer(vlc_transfer: VideoTransferFunc) -> McColorTransfer {
    match vlc_transfer {
        VideoTransferFunc::Linear => McColorTransfer::Linear,
        VideoTransferFunc::SmpteSt2084 => McColorTransfer::St2084,
        VideoTransferFunc::Hlg => McColorTransfer::Hlg,
        VideoTransferFunc::Bt709 => McColorTransfer::Bt709,
        VideoTransferFunc::Srgb => McColorTransfer::Srgb,
        VideoTransferFunc::Undef => McColorTransfer::Unspecified,
    }
}

pub const fn mc_to_vlc_color_transfer(mc_transfer: McColorTransfer) -> VideoTransferFunc {
    match mc_transfer {
        McColorTransfer::Linear => VideoTransferFunc::Linear,
        McColorTransfer::Srgb => VideoTransferFunc::Srgb,
        McColorTransfer::Bt709 => VideoTransferFunc::Bt709,
        McColorTransfer::St2084 => VideoTransferFunc::SmpteSt2084,
        McColorTransfer::Hlg => VideoTransferFunc::Hlg,
        McColorTransfer::Unspecified
        | McColorTransfer::Gamma22
        | McColorTransfer::Gamma28 => VideoTransferFunc::Undef,
    }
}

// ============================================================================
// Video / Audio Format Descriptors & Helpers
// ============================================================================

/// Video format subset mirrored from VLC `video_format_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub orientation: VideoOrientation,
    pub projection_mode: ProjectionMode,
    pub primaries: VideoColorPrimaries,
    pub space: VideoColorSpace,
    pub transfer: VideoTransferFunc,
    pub color_range: VideoColorRange,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            x_offset: 0,
            y_offset: 0,
            sar_num: 1,
            sar_den: 1,
            orientation: VideoOrientation::Normal,
            projection_mode: ProjectionMode::Rectangular,
            primaries: VideoColorPrimaries::Undef,
            space: VideoColorSpace::Undef,
            transfer: VideoTransferFunc::Undef,
            color_range: VideoColorRange::Undef,
        }
    }
}

impl VideoFormat {
    /// Mirrors `video_format_TransformTo` for resetting orientation to `Normal`
    /// when hardware rotation is performed by MediaCodec.
    pub fn transform_to(&mut self, target: VideoOrientation) {
        if self.orientation == target {
            return;
        }
        let swaps_axes = matches!(
            (self.orientation, target),
            (
                VideoOrientation::Rotated90
                    | VideoOrientation::Rotated270
                    | VideoOrientation::Transposed
                    | VideoOrientation::AntiTransposed,
                VideoOrientation::Normal
                    | VideoOrientation::Rotated180
                    | VideoOrientation::HFlipped
                    | VideoOrientation::VFlipped
            ) | (
                VideoOrientation::Normal
                    | VideoOrientation::Rotated180
                    | VideoOrientation::HFlipped
                    | VideoOrientation::VFlipped,
                VideoOrientation::Rotated90
                    | VideoOrientation::Rotated270
                    | VideoOrientation::Transposed
                    | VideoOrientation::AntiTransposed
            )
        );
        if swaps_axes {
            std::mem::swap(&mut self.width, &mut self.height);
            std::mem::swap(&mut self.visible_width, &mut self.visible_height);
            std::mem::swap(&mut self.x_offset, &mut self.y_offset);
            std::mem::swap(&mut self.sar_num, &mut self.sar_den);
        }
        self.orientation = target;
    }
}

/// Audio format subset mirrored from VLC `audio_format_t`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u16,
    pub physical_channels: u32,
    pub bitspersample: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc(0),
            rate: 0,
            channels: 0,
            physical_channels: 0,
            bitspersample: 16,
            bytes_per_frame: 0,
            frame_length: 1,
        }
    }
}

impl AudioFormat {
    /// Mirrors `aout_FormatPrepare`: computes `bitspersample` and `bytes_per_frame`
    /// for S16N PCM output.
    pub fn prepare(&mut self) {
        if self.format == VLC_CODEC_S16N {
            self.bitspersample = 16;
            self.frame_length = 1;
            self.bytes_per_frame = u32::from(self.channels) * 2;
        } else if self.bitspersample > 0 && self.channels > 0 {
            self.frame_length = 1;
            self.bytes_per_frame = u32::from(self.channels) * u32::from(self.bitspersample / 8);
        }
    }
}

/// Elementary stream format mirrored from VLC `es_format_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
    pub has_vpx_alpha: bool,
    pub video: VideoFormat,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Unknown,
            codec: VlcFourcc(0),
            profile: -1,
            extra: Vec::new(),
            has_vpx_alpha: false,
            video: VideoFormat::default(),
            audio: AudioFormat::default(),
        }
    }
}

// ============================================================================
// Timestamp FIFO (`vlc_timestamp_helper.h`) & Date Arithmetic (`date_t`)
// ============================================================================

/// Fixed-capacity ring buffer matching `timestamp_fifo_t`.
#[derive(Debug, Clone)]
pub struct TimestampFifo {
    buf: VecDeque<VlcTick>,
    capacity: usize,
}

impl TimestampFifo {
    pub fn new(capacity: usize) -> VlcResult<Self> {
        if capacity == 0 {
            return Err(VlcError::InvalidArg("timestamp fifo capacity must be > 0".into()));
        }
        Ok(Self {
            buf: VecDeque::with_capacity(capacity),
            capacity,
        })
    }

    pub fn put(&mut self, ts: VlcTick) {
        if self.buf.len() == self.capacity {
            self.buf.pop_front();
        }
        self.buf.push_back(ts);
    }

    pub fn get(&mut self) -> VlcTick {
        self.buf.pop_front().unwrap_or(VLC_TICK_INVALID)
    }

    pub fn empty(&mut self) {
        self.buf.clear();
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}

/// Rational sample-clock date tracker matching VLC `date_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcDate {
    date: VlcTick,
    divider_num: u32,
    divider_den: u32,
    remainder: u32,
}

impl Default for VlcDate {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 0,
            divider_den: 0,
            remainder: 0,
        }
    }
}

impl VlcDate {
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

    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the clock by `nb_samples` ticks of `divider_den / divider_num` seconds.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return self.date;
        }
        let num = u128::from(nb_samples)
            * u128::from(self.divider_den)
            * (CLOCK_FREQ as u128)
            + u128::from(self.remainder);
        let den = u128::from(self.divider_num);
        let delta = (num / den) as i64;
        self.remainder = (num % den) as u32;
        self.date = self.date.saturating_add(delta);
        self.date
    }
}

// ============================================================================
// Picture Contexts & Video Surface Abstractions
// ============================================================================

/// Reference-counted Android Surface picture context (`struct asurface_picture_ctx`).
#[derive(Debug)]
pub struct ASurfacePictureCtx {
    pub refs: AtomicUsize,
    pub index: AtomicI32,
    pub active: AtomicBool,
}

impl ASurfacePictureCtx {
    pub fn new() -> Self {
        Self {
            refs: AtomicUsize::new(0),
            index: AtomicI32::new(-1),
            active: AtomicBool::new(false),
        }
    }

    /// Atomically claims a slot with `refs == 0` and `index == -1`.
    pub fn try_acquire(&self, buffer_index: i32) -> bool {
        if self
            .refs
            .compare_exchange(0, 1, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return false;
        }
        if self
            .index
            .compare_exchange(-1, buffer_index, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
        {
            self.active.store(true, Ordering::Release);
            true
        } else {
            self.refs.store(0, Ordering::Release);
            false
        }
    }

    pub fn hold(&self) {
        self.refs.fetch_add(1, Ordering::Relaxed);
    }

    /// Releases the underlying MediaCodec output index at most once.
    /// Returns `Some(index)` if the buffer should be released to `mc_api`.
    pub fn release_index(&self) -> Option<i32> {
        let index = self.index.swap(-1, Ordering::AcqRel);
        if index >= 0 {
            self.active.store(false, Ordering::Release);
            Some(index)
        } else {
            None
        }
    }

    /// Decrements reference count; returns `Some(index)` if this was the last ref
    /// and the buffer index was still held.
    pub fn destroy(&self) -> Option<i32> {
        if self.refs.fetch_sub(1, Ordering::AcqRel) == 1 {
            self.release_index()
        } else {
            None
        }
    }
}

impl Default for ASurfacePictureCtx {
    fn default() -> Self {
        Self::new()
    }
}

/// Decoded video picture produced by `Video_ProcessOutput`.
#[derive(Debug, Clone, PartialEq)]
pub struct DecodedPicture {
    pub date: VlcTick,
    pub progressive: bool,
    pub format: VideoFormat,
    /// Slot index inside `apic_ctxs` when using Surface direct rendering.
    pub surface_ctx_slot: Option<usize>,
    /// MediaCodec buffer index attached to this picture (if direct rendered).
    pub buffer_index: Option<i32>,
    /// Decoded pixel bytes when not using direct rendering.
    pub planes: Vec<u8>,
}

/// Decoded audio or video output item queued from `OutThread`.
#[derive(Debug, Clone, PartialEq)]
pub enum DecodedOutput {
    Video(DecodedPicture),
    Audio(VlcFrame),
}

// ============================================================================
// MediaCodec API Abstraction (`mc_api`, `mc_api_out`, `mc_api_args`)
// ============================================================================

/// Output item returned by `McApi::get_out`.
#[derive(Debug, Clone, PartialEq)]
pub enum McApiOutPayload {
    Buffer {
        index: i32,
        ts: VlcTick,
        data: Option<Vec<u8>>,
    },
    VideoFormat {
        width: u32,
        height: u32,
        stride: u32,
        slice_height: u32,
        pixel_format: i32,
        crop_left: i32,
        crop_top: i32,
        crop_right: i32,
        crop_bottom: i32,
        color: McVideoColorInfo,
    },
    AudioFormat {
        channel_count: i32,
        channel_mask: i32,
        sample_rate: i32,
    },
}

/// Output descriptor (`struct mc_api_out`).
#[derive(Debug, Clone, PartialEq)]
pub struct McApiOut {
    pub eos: bool,
    pub payload: McApiOutPayload,
}

/// Initialization arguments (`union mc_api_args`).
#[derive(Debug, Clone, PartialEq)]
pub enum McApiArgs {
    Video {
        has_surface: bool,
        width: i32,
        height: i32,
        angle: i32,
        tunneled_playback: bool,
        adaptive_playback: bool,
        low_latency: bool,
        color: McVideoColorInfo,
    },
    Audio {
        sample_rate: i32,
        channel_count: i32,
    },
}

/// Metadata & capability flags populated by `McApi::prepare`.
#[derive(Debug, Clone, Default)]
pub struct McApiInfo {
    pub mime: &'static str,
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub quirks: u32,
    pub name: String,
    pub support_rotation: bool,
    pub started: bool,
    pub direct_rendering: bool,
}

/// Pure-Rust trait mirroring `struct mc_api` from `mediacodec.h`.
pub trait McApi: Send {
    fn info(&self) -> &McApiInfo;
    fn info_mut(&mut self) -> &mut McApiInfo;

    fn prepare(&mut self, profile: i32, hardware_only: bool) -> i32;
    fn configure_decoder(&mut self, args: &McApiArgs) -> i32;
    fn start(&mut self) -> i32;
    fn stop(&mut self) -> i32;
    fn flush(&mut self) -> i32;
    fn clean(&mut self);

    fn dequeue_in(&mut self, timeout_us: VlcTick) -> i32;
    fn dequeue_out(&mut self, timeout_us: VlcTick) -> i32;
    fn queue_in(&mut self, index: i32, data: &[u8], ts: VlcTick, config: bool) -> i32;
    fn get_out(&mut self, index: i32) -> Result<Option<McApiOut>, i32>;
    fn release_out(&mut self, index: i32, render: bool) -> i32;
    fn release_out_ts(&mut self, index: i32, ts_ns: i64) -> i32;
}

// ============================================================================
// H.264 / HEVC Helper Abstraction (`hxxx_helper`)
// ============================================================================

/// Abstraction over VLC's `hxxx_helper` for H.264/HEVC extradata and Annex-B/AVCC
/// parameter set tracking.
pub trait HxxxHelper: Send {
    fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()>;
    fn has_config(&self) -> bool;
    fn has_new_config(&self) -> bool;
    fn process_frame(&mut self, frame: VlcFrame) -> Option<VlcFrame>;
    fn extradata_chain(&self) -> Vec<VlcFrame>;
    fn extradata_block(&self) -> Option<VlcFrame>;
    fn current_picture_size(&self) -> Option<(u32, u32, u32, u32, u32, u32)>;
}

/// Default pass-through `HxxxHelper` storing raw extradata as config.
#[derive(Debug, Default)]
pub struct BasicHxxxHelper {
    extra: Vec<u8>,
    has_cfg: bool,
    new_cfg: bool,
    width: u32,
    height: u32,
}

impl BasicHxxxHelper {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            extra: Vec::new(),
            has_cfg: false,
            new_cfg: false,
            width,
            height,
        }
    }
}

impl HxxxHelper for BasicHxxxHelper {
    fn set_extra(&mut self, extra: &[u8]) -> VlcResult<()> {
        self.extra = extra.to_vec();
        self.has_cfg = !extra.is_empty();
        self.new_cfg = false;
        Ok(())
    }

    fn has_config(&self) -> bool {
        self.has_cfg
    }

    fn has_new_config(&self) -> bool {
        self.new_cfg
    }

    fn process_frame(&mut self, frame: VlcFrame) -> Option<VlcFrame> {
        Some(frame)
    }

    fn extradata_chain(&self) -> Vec<VlcFrame> {
        if self.extra.is_empty() {
            Vec::new()
        } else {
            vec![VlcFrame::new(self.extra.clone()), VlcFrame::new(Vec::new())]
        }
    }

    fn extradata_block(&self) -> Option<VlcFrame> {
        if self.extra.is_empty() {
            None
        } else {
            Some(VlcFrame::new(self.extra.clone()))
        }
    }

    fn current_picture_size(&self) -> Option<(u32, u32, u32, u32, u32, u32)> {
        if self.width > 0 && self.height > 0 {
            Some((0, 0, self.width, self.height, self.width, self.height))
        } else {
            None
        }
    }
}

// ============================================================================
// Codec MIME Mapping & Extradata / Stream Parsers
// ============================================================================

/// Maps a VLC video FourCC codec to its Android MediaCodec MIME string.
pub fn mime_for_video_codec(codec: VlcFourcc, has_vpx_alpha: bool) -> VlcResult<&'static str> {
    if codec == VLC_CODEC_HEVC {
        Ok("video/hevc")
    } else if codec == VLC_CODEC_H264 {
        Ok("video/avc")
    } else if codec == VLC_CODEC_AV1 {
        Ok("video/av01")
    } else if codec == VLC_CODEC_H263 {
        Ok("video/3gpp")
    } else if codec == VLC_CODEC_MP4V {
        Ok("video/mp4v-es")
    } else if codec == VLC_CODEC_MPGV || codec == VLC_CODEC_MP2V {
        Ok("video/mpeg2")
    } else if codec == VLC_CODEC_WMV3 {
        Ok("video/x-ms-wmv")
    } else if codec == VLC_CODEC_VC1 {
        Ok("video/wvc1")
    } else if codec == VLC_CODEC_VP8 {
        if has_vpx_alpha {
            return Err(VlcError::Unsupported("VP8 alpha extradata unsupported".into()));
        }
        Ok("video/x-vnd.on2.vp8")
    } else if codec == VLC_CODEC_VP9 {
        if has_vpx_alpha {
            return Err(VlcError::Unsupported("VP9 alpha extradata unsupported".into()));
        }
        Ok("video/x-vnd.on2.vp9")
    } else if codec == VLC_CODEC_APV {
        Ok("video/avp")
    } else {
        Err(VlcError::Generic(format!("codec {codec} not supported")))
    }
}

/// Maps a VLC audio FourCC codec to its Android MediaCodec MIME string.
pub fn mime_for_audio_codec(codec: VlcFourcc) -> VlcResult<&'static str> {
    if codec == VLC_CODEC_AMR_NB {
        Ok("audio/3gpp")
    } else if codec == VLC_CODEC_AMR_WB {
        Ok("audio/amr-wb")
    } else if codec == VLC_CODEC_MPGA || codec == VLC_CODEC_MP3 {
        Ok("audio/mpeg")
    } else if codec == VLC_CODEC_MP2 {
        Ok("audio/mpeg-L2")
    } else if codec == VLC_CODEC_MP4A {
        Ok("audio/mp4a-latm")
    } else if codec == VLC_CODEC_QCELP {
        Ok("audio/qcelp")
    } else if codec == VLC_CODEC_VORBIS {
        Ok("audio/vorbis")
    } else if codec == VLC_CODEC_OPUS {
        Ok("audio/opus")
    } else if codec == VLC_CODEC_ALAW {
        Ok("audio/g711-alaw")
    } else if codec == VLC_CODEC_MULAW {
        Ok("audio/g711-mlaw")
    } else if codec == VLC_CODEC_FLAC {
        Ok("audio/flac")
    } else if codec == VLC_CODEC_GSM {
        Ok("audio/gsm")
    } else if codec == VLC_CODEC_A52 {
        Ok("audio/ac3")
    } else if codec == VLC_CODEC_EAC3 {
        Ok("audio/eac3")
    } else if codec == VLC_CODEC_ALAC {
        Ok("audio/alac")
    } else if codec == VLC_CODEC_DTS {
        Ok("audio/vnd.dts")
    } else {
        Err(VlcError::Generic(format!("codec {codec} not supported")))
    }
}

/// Extracts VC-1 sequence header CSD starting at `0x00 0x00 0x01 0x0f`.
/// Matches `ParseVideoExtraVc1`.
pub fn parse_video_extra_vc1(extra: &[u8]) -> VlcResult<Vec<u8>> {
    if extra.len() < 4 {
        return Err(VlcError::Generic("VC-1 extradata too short".into()));
    }
    let limit = extra.len() - 4;
    let mut offset = 0;
    while offset < limit {
        if extra[offset..offset + 4] == VC1_SEQ_START_CODE {
            break;
        }
        offset += 1;
    }
    if offset >= limit {
        return Err(VlcError::Generic("VC-1 sequence header start code not found".into()));
    }
    Ok(extra[offset..].to_vec())
}

/// Builds the 36-byte WMV3 initialization CSD (`ParseVideoExtraWmv3`).
pub fn parse_video_extra_wmv3(extra: &[u8], width: u32, height: u32) -> VlcResult<[u8; 36]> {
    if extra.len() < 4 {
        return Err(VlcError::Generic("WMV3 extradata too short".into()));
    }
    let mut data: [u8; 36] = [
        0x8e, 0x01, 0x00, 0xc5, // Fixed bytes values
        0x04, 0x00, 0x00, 0x00, // Same
        0x00, 0x00, 0x00, 0x00, // extradata emplacement
        0x00, 0x00, 0x00, 0x00, // height emplacement (little endian)
        0x00, 0x00, 0x00, 0x00, // width emplacement (little endian)
        0x0c, 0x00, 0x00, 0x00, // Fixed byte pattern
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
        0x00, 0x00, 0x00, 0x00,
    ];
    data[8..12].copy_from_slice(&extra[..4]);
    data[12..16].copy_from_slice(&height.to_le_bytes());
    data[16..20].copy_from_slice(&width.to_le_bytes());
    Ok(data)
}

/// Prepends the VC-1 frame start code `00 00 01 0D` if the frame does not already
/// start with `00 00 01` (`VideoVC1_OnNewBlock`).
pub fn ensure_vc1_frame_start_code(frame: &mut VlcFrame) {
    if frame.data.len() >= 4 && frame.data[..3] == VC1_START_CODE_PREFIX {
        return;
    }
    let mut prefixed = Vec::with_capacity(4 + frame.data.len());
    prefixed.extend_from_slice(&VC1_FRAME_START_CODE);
    prefixed.extend_from_slice(&frame.data);
    frame.data = prefixed;
}

/// Parses the MPEG-2 sequence header DAR (`VideoMPEG2_OnNewBlock`).
/// Returns `Ok(Some((num, den)))` when a sequence header updates DAR,
/// `Ok(None)` when the packet is not a sequence header or too short,
/// or `Err(())` if an invalid DAR code (>= 16) is encountered.
pub fn parse_mpeg2_dar(data: &[u8]) -> Result<Option<(i32, i32)>, ()> {
    if data.len() <= 7 {
        return Ok(None);
    }
    if data[3] == MPEG2_SEQUENCE_HEADER_STARTCODE {
        let code = usize::from(data[7] >> 4);
        if code >= MPEG2_ASPECT.len() {
            return Err(());
        }
        return Ok(Some(MPEG2_ASPECT[code]));
    }
    Ok(None)
}

/// Computes `aout_CheckChannelExtraction` mapping from `PI_AUDIO_ORDER_SRC[..channels]`
/// into VLC's canonical WG4 channel layout.
/// Returns `(needs_extraction, dst_layout, dst_channels, extraction_map)`.
pub fn aout_check_channel_extraction(src_channels: usize) -> (bool, u32, usize, [i32; AOUT_CHAN_MAX]) {
    let mut extraction = [-1i32; AOUT_CHAN_MAX];
    let count = src_channels.min(PI_AUDIO_ORDER_SRC.len());
    let mut src_layout = 0u32;
    for &ch in &PI_AUDIO_ORDER_SRC[..count] {
        src_layout |= ch;
    }

    let mut dst_order = Vec::with_capacity(count);
    for &wg4_ch in &PI_VLC_CHAN_ORDER_WG4 {
        if (src_layout & wg4_ch) != 0 {
            dst_order.push(wg4_ch);
        }
    }

    let dst_channels = dst_order.len().min(AOUT_CHAN_MAX);
    let mut dst_layout = 0u32;
    let mut needs_extract = dst_channels != count;

    for (src_idx, &src_ch) in PI_AUDIO_ORDER_SRC[..count].iter().enumerate() {
        if let Some(dst_idx) = dst_order[..dst_channels].iter().position(|&c| c == src_ch) {
            if src_idx < AOUT_CHAN_MAX {
                extraction[src_idx] = dst_idx as i32;
            }
            dst_layout |= src_ch;
            if src_idx != dst_idx {
                needs_extract = true;
            }
        }
    }

    (needs_extract, dst_layout, dst_channels, extraction)
}

/// Extracts and reorders S16N interleaved audio samples according to `extraction`
/// (`aout_ChannelExtract`).
pub fn aout_channel_extract_s16n(
    dst_channels: usize,
    src: &[u8],
    src_channels: usize,
    nb_samples: usize,
    extraction: &[i32; AOUT_CHAN_MAX],
) -> Vec<u8> {
    let mut out = vec![0u8; nb_samples * dst_channels * 2];
    let src_stride = src_channels * 2;
    let dst_stride = dst_channels * 2;
    for sample_idx in 0..nb_samples {
        let s_base = sample_idx * src_stride;
        let d_base = sample_idx * dst_stride;
        for (src_ch, &dst_ch) in extraction.iter().take(src_channels).enumerate() {
            if dst_ch >= 0 && (dst_ch as usize) < dst_channels {
                let s_off = s_base + src_ch * 2;
                let d_off = d_base + (dst_ch as usize) * 2;
                if s_off + 2 <= src.len() && d_off + 2 <= out.len() {
                    out[d_off] = src[s_off];
                    out[d_off + 1] = src[s_off + 1];
                }
            }
        }
    }
    out
}

/// Maps OMX/Android pixel formats to VLC chroma FourCC (`GetVlcChromaFormat`).
pub fn vlc_chroma_from_mc_pixel_format(pixel_format: i32) -> Option<VlcFourcc> {
    match pixel_format {
        19 => Some(VlcFourcc::from_bytes(*b"I420")), // OMX_COLOR_FormatYUV420Planar
        20 => Some(VlcFourcc::from_bytes(*b"YV12")), // OMX_COLOR_FormatYUV420PackedPlanar
        21 | OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR | 0x7FA3_0C00 | 0x7FA3_0C03 => {
            Some(VlcFourcc::from_bytes(*b"NV12")) // SemiPlanar / QCOM NV12
        }
        0x7F00_0789 => Some(VlcFourcc::from_bytes(*b"I420")), // COLOR_FormatYUV420Flexible
        _ => None,
    }
}

/// Returns `(planes_count, chroma_div)` for a VLC chroma FourCC (`GetVlcChromaSizes`).
pub fn vlc_chroma_sizes(
    chroma: VlcFourcc,
    width: u32,
    height: u32,
) -> Option<(usize, usize, u32)> {
    let bytes = chroma.to_bytes();
    match &bytes {
        b"I420" | b"YV12" => {
            let y_size = (width as usize) * (height as usize);
            Some((y_size + y_size / 2, y_size, 2))
        }
        b"NV12" | b"NV21" => {
            let y_size = (width as usize) * (height as usize);
            Some((y_size + y_size / 2, y_size, 2))
        }
        _ => None,
    }
}

/// Copies a decoded OMX planar/semi-planar frame into a tightly packed VLC picture buffer.
pub fn copy_omx_picture(
    pixel_format: i32,
    width: u32,
    height: u32,
    slice_height: u32,
    stride: u32,
    src: &[u8],
    chroma_div: u32,
) -> Vec<u8> {
    let w = width as usize;
    let h = height as usize;
    let st = (stride.max(width)) as usize;
    let sh = (slice_height.max(height)) as usize;
    let div = chroma_div.max(1) as usize;
    let chroma_h = h / div;
    let chroma_w = w; // For NV12 interleaved UV or planar U+V

    let mut dst = Vec::with_capacity(w * h + (w * h) / div);
    for row in 0..h {
        let start = row * st;
        let end = start + w;
        if end <= src.len() {
            dst.extend_from_slice(&src[start..end]);
        } else {
            dst.resize(dst.len() + w, 0);
        }
    }

    let chroma_base = st * sh;
    let is_planar = pixel_format == 19 || pixel_format == 20 || pixel_format == 0x7F00_0789;
    if is_planar {
        let c_stride = st / 2;
        let c_w = w / 2;
        let c_sh = sh / 2;
        // U plane
        for row in 0..chroma_h {
            let start = chroma_base + row * c_stride;
            let end = start + c_w;
            if end <= src.len() {
                dst.extend_from_slice(&src[start..end]);
            } else {
                dst.resize(dst.len() + c_w, 128);
            }
        }
        // V plane
        let v_base = chroma_base + c_stride * c_sh;
        for row in 0..chroma_h {
            let start = v_base + row * c_stride;
            let end = start + c_w;
            if end <= src.len() {
                dst.extend_from_slice(&src[start..end]);
            } else {
                dst.resize(dst.len() + c_w, 128);
            }
        }
    } else {
        // Semi-planar UV interleaved
        for row in 0..chroma_h {
            let start = chroma_base + row * st;
            let end = start + chroma_w;
            if end <= src.len() {
                dst.extend_from_slice(&src[start..end]);
            } else {
                dst.resize(dst.len() + chroma_w, 128);
            }
        }
    }
    dst
}

// ============================================================================
// Decoder Configuration & Return Codes
// ============================================================================

/// Decoder module configuration options (`var_InheritBool`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaCodecConfig {
    pub enable: bool,
    pub direct_rendering: bool,
    pub audio: bool,
    pub tunneled_playback: bool,
    pub low_delay: bool,
    pub hardware_only: bool,
    pub has_awindow_device: bool,
    pub can_set_video_layout: bool,
    pub can_use_surfacetexture: bool,
    pub use_air: bool,
}

impl Default for MediaCodecConfig {
    fn default() -> Self {
        Self {
            enable: true,
            direct_rendering: true,
            audio: false,
            tunneled_playback: false,
            low_delay: false,
            hardware_only: false,
            has_awindow_device: true,
            can_set_video_layout: true,
            can_use_surfacetexture: true,
            use_air: false,
        }
    }
}

/// Return codes matching `VLCDEC_SUCCESS`, `VLCDEC_RELOAD`, `VLCDEC_ECRITICAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Reload,
    Critical,
}

/// Video-specific callback strategy (`pf_on_new_block`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum BlockHandlerKind {
    VideoDefault,
    VideoHxxx,
    VideoMpeg2,
    VideoVc1,
    Audio,
}

// ============================================================================
// Internal Decoder Sub-States
// ============================================================================

struct VideoSubState {
    apic_ctxs: Vec<Arc<ASurfacePictureCtx>>,
    has_surface: bool,
    has_surfacetexture: bool,
    angle: i32,
    input_offset_x: u32,
    input_offset_y: u32,
    input_width: u32,
    input_height: u32,
    input_visible_width: u32,
    input_visible_height: u32,
    stride: u32,
    slice_height: u32,
    pixel_format: i32,
    hxxx: Option<Box<dyn HxxxHelper>>,
    timestamp_fifo: TimestampFifo,
    mpeg_dar_num: i32,
    mpeg_dar_den: i32,
    use_air: bool,
    air_waiting_count: u32,
}

impl VideoSubState {
    fn new(use_air: bool) -> VlcResult<Self> {
        let mut apic_ctxs = Vec::with_capacity(MAX_PIC);
        for _ in 0..MAX_PIC {
            apic_ctxs.push(Arc::new(ASurfacePictureCtx::new()));
        }
        Ok(Self {
            apic_ctxs,
            has_surface: false,
            has_surfacetexture: false,
            angle: 0,
            input_offset_x: 0,
            input_offset_y: 0,
            input_width: 0,
            input_height: 0,
            input_visible_width: 0,
            input_visible_height: 0,
            stride: 0,
            slice_height: 0,
            pixel_format: 0,
            hxxx: None,
            timestamp_fifo: TimestampFifo::new(TIMESTAMP_FIFO_CAPACITY)?,
            mpeg_dar_num: 0,
            mpeg_dar_den: 0,
            use_air,
            air_waiting_count: 0,
        })
    }
}

struct AudioSubState {
    end_date: VlcDate,
    channels: i32,
    extract: bool,
    extraction: [i32; AOUT_CHAN_MAX],
}

impl Default for AudioSubState {
    fn default() -> Self {
        Self {
            end_date: VlcDate::default(),
            channels: 0,
            extract: false,
            extraction: [-1; AOUT_CHAN_MAX],
        }
    }
}

struct DecoderInner {
    api: Box<dyn McApi>,
    csd: Vec<VlcFrame>,
    csd_send: usize,
    has_format: bool,
    preroll_end: VlcTick,
    flush_out: bool,
    output_ready: bool,
    input_dequeued: bool,
    aborted: bool,
    drained: bool,
    adaptive: bool,
    decoder_dead: bool,
    decode_flags: u32,
    cat: EsCategory,
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    handler: BlockHandlerKind,
    video: Option<VideoSubState>,
    audio: Option<AudioSubState>,
    output_queue: VecDeque<DecodedOutput>,
    failed_flag: bool,
}

/// Thread-safe Android MediaCodec decoder instance (`decoder_sys_t`).
pub struct MediaCodecDecoder {
    inner: Mutex<DecoderInner>,
    cond: Condvar,
    dec_cond: Condvar,
    air_cond: Condvar,
    config: MediaCodecConfig,
}

impl MediaCodecDecoder {
    /// Opens and configures a MediaCodec decoder instance (`OpenDecoder` / `OpenDecoderHwNdk`).
    pub fn open(
        fmt_in: EsFormat,
        config: MediaCodecConfig,
        mut api: Box<dyn McApi>,
        hxxx_override: Option<Box<dyn HxxxHelper>>,
    ) -> VlcResult<Self> {
        if !config.enable {
            return Err(VlcError::Generic("mediacodec disabled".into()));
        }

        if fmt_in.cat != EsCategory::Video
            && (fmt_in.cat != EsCategory::Audio || !config.audio)
        {
            return Err(VlcError::Generic("unsupported ES category".into()));
        }

        if config.hardware_only && fmt_in.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Generic("hardware-only NDK restricted to AV1".into()));
        }

        let mut profile = fmt_in.profile;
        let mime = if fmt_in.cat == EsCategory::Video {
            if fmt_in.video.width == 0 || fmt_in.video.height == 0 {
                return Err(VlcError::InvalidArg("video dimensions must be non-zero".into()));
            }
            if fmt_in.codec == VLC_CODEC_MP4V || fmt_in.codec == VLC_CODEC_VC1 {
                profile = -1;
            }
            mime_for_video_codec(fmt_in.codec, fmt_in.has_vpx_alpha)?
        } else {
            mime_for_audio_codec(fmt_in.codec)?
        };

        {
            let info = api.info_mut();
            info.codec = fmt_in.codec;
            info.cat = fmt_in.cat;
            info.mime = mime;
        }

        if api.prepare(profile, config.hardware_only) != 0 {
            if mime == "video/wvc1" && fmt_in.codec == VLC_CODEC_VC1 {
                api.info_mut().mime = "video/x-ms-wmv";
                if api.prepare(profile, config.hardware_only) != 0 {
                    api.clean();
                    return Err(VlcError::Generic("MediaCodec prepare failed for VC-1 fallback".into()));
                }
            } else {
                api.clean();
                return Err(VlcError::Generic("MediaCodec prepare failed".into()));
            }
        }

        let mut fmt_out = EsFormat {
            cat: fmt_in.cat,
            codec: fmt_in.codec,
            ..EsFormat::default()
        };

        let mut video_state = None;
        let mut audio_state = None;
        let handler;

        if fmt_in.cat == EsCategory::Video {
            let mut vs = VideoSubState::new(config.use_air)?;
            if fmt_in.codec == VLC_CODEC_H264 || fmt_in.codec == VLC_CODEC_HEVC {
                vs.hxxx = Some(match hxxx_override {
                    Some(h) => h,
                    None => Box::new(BasicHxxxHelper::new(
                        fmt_in.video.width,
                        fmt_in.video.height,
                    )),
                });
            }

            if config.direct_rendering {
                if !config.has_awindow_device {
                    api.clean();
                    return Err(VlcError::Generic("Could not find an AWINDOW decoder device".into()));
                }
                fmt_out.codec = VLC_CODEC_ANDROID_OPAQUE;
                fmt_out.video = fmt_in.video.clone();
                if fmt_out.video.sar_num * fmt_out.video.sar_den == 0 {
                    fmt_out.video.sar_num = 1;
                    fmt_out.video.sar_den = 1;
                }
                vs.input_width = fmt_out.video.width;
                vs.input_visible_width = fmt_out.video.width;
                vs.input_height = fmt_out.video.height;
                vs.input_visible_height = fmt_out.video.height;
                fmt_out.video.visible_width = fmt_out.video.width;
                fmt_out.video.visible_height = fmt_out.video.height;

                let need_gpu_transform = fmt_out.video.projection_mode
                    != ProjectionMode::Rectangular
                    || (!api.info().support_rotation
                        && fmt_out.video.orientation != VideoOrientation::Normal)
                    || !config.can_set_video_layout;
                vs.has_surfacetexture =
                    !config.use_air && need_gpu_transform && config.can_use_surfacetexture;
                vs.has_surface = true;

                if api.info().support_rotation && !vs.has_surfacetexture {
                    vs.angle = match fmt_in.video.orientation {
                        VideoOrientation::Rotated90 => 90,
                        VideoOrientation::Rotated180 => 180,
                        VideoOrientation::Rotated270 => 270,
                        _ => 0,
                    };
                } else {
                    vs.angle = 0;
                }
            } else {
                fmt_out.video.width = fmt_in.video.width;
                fmt_out.video.height = fmt_in.video.height;
            }

            handler = BlockHandlerKind::VideoDefault;
            video_state = Some(vs);
        } else {
            let channels = i32::from(fmt_in.audio.channels);
            if (api.info().quirks & MC_API_AUDIO_QUIRKS_NEED_CHANNELS) != 0 && channels == 0 {
                api.clean();
                return Err(VlcError::Generic("codec needs a valid channel count".into()));
            }
            fmt_out.audio = fmt_in.audio.clone();
            handler = BlockHandlerKind::Audio;
            audio_state = Some(AudioSubState {
                channels,
                ..AudioSubState::default()
            });
        }

        let mut inner = DecoderInner {
            api,
            csd: Vec::new(),
            csd_send: 0,
            has_format: false,
            preroll_end: VLC_TICK_INVALID,
            flush_out: false,
            output_ready: false,
            input_dequeued: false,
            aborted: false,
            drained: false,
            adaptive: false,
            decoder_dead: false,
            decode_flags: 0,
            cat: fmt_in.cat,
            fmt_in,
            fmt_out,
            handler,
            video: video_state,
            audio: audio_state,
            output_queue: VecDeque::new(),
            failed_flag: false,
        };

        if let Err(err) = Self::parse_extra(&mut inner) {
            inner.api.clean();
            return Err(err);
        }

        let quirks = inner.api.info().quirks;
        if (quirks & MC_API_QUIRKS_NEED_CSD) != 0 && inner.csd.is_empty() && !inner.adaptive {
            if inner.fmt_in.codec != VLC_CODEC_H264 && inner.fmt_in.codec != VLC_CODEC_HEVC {
                inner.api.clean();
                return Err(VlcError::Generic(format!(
                    "No CSD found for {}",
                    inner.fmt_in.codec
                )));
            }
        }

        if Self::start_mediacodec_locked(&mut inner, &config) != 0 {
            Self::stop_mediacodec_locked(&mut inner);
            inner.api.clean();
            return Err(VlcError::Generic("StartMediaCodec failed".into()));
        }

        Ok(Self {
            inner: Mutex::new(inner),
            cond: Condvar::new(),
            dec_cond: Condvar::new(),
            air_cond: Condvar::new(),
            config,
        })
    }

    fn csd_init(inner: &mut DecoderInner, mut blocks: Vec<VlcFrame>) {
        inner.csd.clear();
        for mut b in blocks.drain(..blocks.len().min(MAX_CSD_COUNT)) {
            b.flags = BLOCK_FLAG_CSD;
            inner.csd.push(b);
        }
        inner.csd_send = 0;
    }

    fn csd_dup(inner: &mut DecoderInner, data: &[u8]) {
        Self::csd_init(inner, vec![VlcFrame::new(data.to_vec())]);
    }

    fn hxxx_init_size(inner: &mut DecoderInner) -> bool {
        let Some(vs) = inner.video.as_mut() else {
            return false;
        };
        let Some(hh) = vs.hxxx.as_ref() else {
            return false;
        };
        if let Some((ox, oy, w, h, vw, vh)) = hh.current_picture_size() {
            let changed = w != vs.input_width
                || h != vs.input_height
                || vw != vs.input_visible_width
                || vh != vs.input_visible_height;
            vs.input_offset_x = ox;
            vs.input_offset_y = oy;
            vs.input_width = w;
            vs.input_height = h;
            vs.input_visible_width = vw;
            vs.input_visible_height = vh;
            changed
        } else {
            false
        }
    }

    fn h264_set_csd(inner: &mut DecoderInner) -> bool {
        let chain = inner
            .video
            .as_ref()
            .and_then(|vs| vs.hxxx.as_ref())
            .map(|hh| hh.extradata_chain())
            .unwrap_or_default();
        if chain.len() >= 2 {
            Self::csd_init(inner, chain.into_iter().take(2).collect());
        }
        Self::hxxx_init_size(inner)
    }

    fn hevc_set_csd(inner: &mut DecoderInner) -> bool {
        let block = inner
            .video
            .as_ref()
            .and_then(|vs| vs.hxxx.as_ref())
            .and_then(|hh| hh.extradata_block());
        if let Some(b) = block {
            Self::csd_init(inner, vec![b]);
        }
        Self::hxxx_init_size(inner)
    }

    fn parse_extra(inner: &mut DecoderInner) -> VlcResult<()> {
        let codec = inner.fmt_in.codec;
        let extra = inner.fmt_in.extra.clone();

        if codec == VLC_CODEC_H264 {
            let (has_cfg, res) = {
                let vs = inner
                    .video
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing video state".into()))?;
                let hh = vs
                    .hxxx
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing hxxx helper".into()))?;
                let r = hh.set_extra(&extra);
                (hh.has_config(), r)
            };
            res?;
            if (inner.api.info().quirks & MC_API_VIDEO_QUIRKS_ADAPTIVE) != 0 {
                inner.adaptive = true;
            }
            inner.handler = BlockHandlerKind::VideoHxxx;
            if has_cfg {
                Self::h264_set_csd(inner);
            }
            return Ok(());
        } else if codec == VLC_CODEC_HEVC {
            let (has_cfg, res) = {
                let vs = inner
                    .video
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing video state".into()))?;
                let hh = vs
                    .hxxx
                    .as_mut()
                    .ok_or_else(|| VlcError::Generic("missing hxxx helper".into()))?;
                let r = hh.set_extra(&extra);
                (hh.has_config(), r)
            };
            res?;
            if (inner.api.info().quirks & MC_API_VIDEO_QUIRKS_ADAPTIVE) != 0 {
                inner.adaptive = true;
            }
            inner.handler = BlockHandlerKind::VideoHxxx;
            if has_cfg {
                Self::hevc_set_csd(inner);
            }
            return Ok(());
        } else if codec == VLC_CODEC_WMV3 {
            let csd = parse_video_extra_wmv3(
                &extra,
                inner.fmt_in.video.width,
                inner.fmt_in.video.height,
            )?;
            Self::csd_dup(inner, &csd);
            return Ok(());
        } else if codec == VLC_CODEC_VC1 {
            let csd = parse_video_extra_vc1(&extra)?;
            inner.handler = BlockHandlerKind::VideoVc1;
            Self::csd_dup(inner, &csd);
            return Ok(());
        } else if codec == VLC_CODEC_MP4V {
            if extra.is_empty() && (inner.api.info().quirks & MC_API_VIDEO_QUIRKS_ADAPTIVE) != 0 {
                inner.adaptive = true;
            }
        } else if codec == VLC_CODEC_MPGV || codec == VLC_CODEC_MP2V {
            inner.handler = BlockHandlerKind::VideoMpeg2;
        }

        if !extra.is_empty() {
            Self::csd_dup(inner, &extra);
        }
        Ok(())
    }

    fn start_mediacodec_locked(inner: &mut DecoderInner, config: &MediaCodecConfig) -> i32 {
        let args = if inner.cat == EsCategory::Video {
            let vs = inner.video.as_ref().expect("video state");
            McApiArgs::Video {
                has_surface: vs.has_surface,
                width: inner.fmt_out.video.width as i32,
                height: inner.fmt_out.video.height as i32,
                angle: vs.angle,
                tunneled_playback: vs.has_surface && config.tunneled_playback,
                adaptive_playback: inner.adaptive,
                low_latency: config.low_delay,
                color: McVideoColorInfo {
                    range: vlc_to_mc_color_range(inner.fmt_out.video.color_range),
                    standard: vlc_to_mc_color_standard(
                        inner.fmt_out.video.primaries,
                        inner.fmt_out.video.space,
                    ),
                    transfer: vlc_to_mc_color_transfer(inner.fmt_out.video.transfer),
                },
            }
        } else {
            let aud = inner.audio.as_mut().expect("audio state");
            aud.end_date.set(VLC_TICK_INVALID);
            McApiArgs::Audio {
                sample_rate: inner.fmt_in.audio.rate as i32,
                channel_count: aud.channels,
            }
        };

        if inner.api.configure_decoder(&args) != 0 {
            return MC_API_ERROR;
        }
        inner.api.start()
    }

    fn release_all_picture_contexts_locked(inner: &mut DecoderInner) {
        let Some(vs) = inner.video.as_ref() else {
            return;
        };
        if !vs.has_surface || vs.use_air {
            return;
        }
        for ctx in &vs.apic_ctxs {
            if let Some(index) = ctx.release_index() {
                inner.api.release_out(index, false);
            }
        }
    }

    fn stop_mediacodec_locked(inner: &mut DecoderInner) {
        if inner.cat == EsCategory::Video {
            Self::release_all_picture_contexts_locked(inner);
        }
        inner.api.stop();
    }

    fn abort_decoder_locked(&self, inner: &mut DecoderInner) {
        if !inner.aborted {
            inner.aborted = true;
            self.cond.notify_all();
            if inner.cat == EsCategory::Video
                && inner.video.as_ref().is_some_and(|v| v.use_air)
            {
                self.air_cond.notify_one();
            }
        }
    }

    /// Releases a picture context slot by index (`AndroidPictureContextRelease` /
    /// `ASurfacePictureContextDestroy`).
    pub fn release_picture_context(&self, slot: usize, render: bool) -> bool {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;
        let index = inner
            .video
            .as_ref()
            .and_then(|vs| vs.apic_ctxs.get(slot))
            .and_then(|ctx| ctx.release_index());
        if let Some(idx) = index {
            inner.api.release_out(idx, render);
            true
        } else {
            false
        }
    }

    /// Renders a picture context slot at a target timestamp (`PictureContextRenderPicTs`).
    pub fn render_picture_context_ts(&self, slot: usize, ts: VlcTick) -> bool {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;
        let index = inner
            .video
            .as_ref()
            .and_then(|vs| vs.apic_ctxs.get(slot))
            .and_then(|ctx| ctx.release_index());
        if let Some(idx) = index {
            inner.api.release_out_ts(idx, ts.saturating_mul(1000));
            true
        } else {
            false
        }
    }

    fn on_new_block_locked(
        inner: &mut DecoderInner,
        mut frame: VlcFrame,
    ) -> Result<Option<VlcFrame>, ()> {
        match inner.handler {
            BlockHandlerKind::VideoDefault => {
                let ts = if frame.pts != VLC_TICK_INVALID {
                    VLC_TICK_INVALID
                } else {
                    frame.dts
                };
                if let Some(vs) = inner.video.as_mut() {
                    vs.timestamp_fifo.put(ts);
                }
                Ok(Some(frame))
            }
            BlockHandlerKind::VideoHxxx => {
                let processed = inner
                    .video
                    .as_mut()
                    .and_then(|vs| vs.hxxx.as_mut())
                    .and_then(|hh| hh.process_frame(frame));
                let Some(f) = processed else {
                    return Ok(None);
                };

                let check_new_cfg = !inner.adaptive
                    && inner
                        .video
                        .as_ref()
                        .and_then(|vs| vs.hxxx.as_ref())
                        .is_some_and(|hh| hh.has_new_config());
                if check_new_cfg {
                    let has_cfg = inner
                        .video
                        .as_ref()
                        .and_then(|vs| vs.hxxx.as_ref())
                        .is_some_and(|hh| hh.has_config());
                    if !has_cfg {
                        return Err(());
                    }
                    let size_changed = if inner.fmt_in.codec == VLC_CODEC_H264 {
                        Self::h264_set_csd(inner)
                    } else {
                        Self::hevc_set_csd(inner)
                    };
                    if size_changed || !inner.api.info().started {
                        inner.decode_flags |= DECODE_FLAG_RESTART;
                    } else {
                        inner.decode_flags |= DECODE_FLAG_DRAIN;
                    }
                }

                let ts = if f.pts != VLC_TICK_INVALID {
                    VLC_TICK_INVALID
                } else {
                    f.dts
                };
                if let Some(vs) = inner.video.as_mut() {
                    vs.timestamp_fifo.put(ts);
                }
                Ok(Some(f))
            }
            BlockHandlerKind::VideoMpeg2 => {
                if let Some((num, den)) = parse_mpeg2_dar(&frame.data)? {
                    if let Some(vs) = inner.video.as_mut() {
                        vs.mpeg_dar_num = num;
                        vs.mpeg_dar_den = den;
                    }
                }
                Ok(Some(frame))
            }
            BlockHandlerKind::VideoVc1 => {
                ensure_vc1_frame_start_code(&mut frame);
                let ts = if frame.pts != VLC_TICK_INVALID {
                    VLC_TICK_INVALID
                } else {
                    frame.dts
                };
                if let Some(vs) = inner.video.as_mut() {
                    vs.timestamp_fifo.put(ts);
                }
                Ok(Some(frame))
            }
            BlockHandlerKind::Audio => {
                let aud = inner.audio.as_mut().expect("audio state");
                if aud.end_date.get() == VLC_TICK_INVALID {
                    if frame.pts == VLC_TICK_INVALID {
                        return Ok(None);
                    }
                    aud.end_date.set(frame.pts);
                }
                Ok(Some(frame))
            }
        }
    }

    fn on_flush_locked(&self, inner: &mut DecoderInner) {
        if inner.cat == EsCategory::Video {
            if let Some(vs) = inner.video.as_mut() {
                vs.timestamp_fifo.empty();
            }
            Self::release_all_picture_contexts_locked(inner);
            // Note: In a real async AImageReader bridge, `air_waiting_count`
            // drains via `AImageReader_OnImageAvailable`.
        } else if let Some(aud) = inner.audio.as_mut() {
            aud.end_date.set(VLC_TICK_INVALID);
        }
    }

    fn get_next_block(inner: &mut DecoderInner, in_block: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if inner.csd_send < inner.csd.len() {
            let idx = inner.csd_send;
            inner.csd_send += 1;
            Some(inner.csd[idx].clone())
        } else {
            in_block.take()
        }
    }

    fn queue_block_locked(
        &self,
        inner: &mut DecoderInner,
        mut in_block: Option<VlcFrame>,
        drain: bool,
    ) -> VlcResult<()> {
        if !inner.api.info().started {
            return Err(VlcError::Generic("MediaCodec not started".into()));
        }
        let quirks = inner.api.info().quirks;
        if (quirks & MC_API_QUIRKS_NEED_CSD) != 0 && inner.csd.is_empty() && !inner.adaptive {
            return Err(VlcError::Generic("waiting for CSDs".into()));
        }

        loop {
            let next_block = if drain {
                if inner.csd_send < inner.csd.len() {
                    let idx = inner.csd_send;
                    inner.csd_send += 1;
                    Some(inner.csd[idx].clone())
                } else {
                    None
                }
            } else {
                match Self::get_next_block(inner, &mut in_block) {
                    Some(b) => Some(b),
                    None => break,
                }
            };

            let index = inner.api.dequeue_in(-1);
            if inner.aborted {
                return Err(VlcError::Generic("decoder aborted".into()));
            }
            inner.input_dequeued = true;

            if index < 0 {
                self.abort_decoder_locked(inner);
                return Err(VlcError::Generic("dequeue_in failed".into()));
            }

            let mut config = false;
            let mut ts = VLC_TICK_INVALID;
            let mut data: &[u8] = &[];
            let mut flags = 0u32;
            let mut has_block = false;

            if let Some(ref b) = next_block {
                has_block = true;
                flags = b.flags;
                config = (flags & BLOCK_FLAG_CSD) != 0;
                if !config {
                    ts = if b.pts != VLC_TICK_INVALID {
                        b.pts
                    } else {
                        b.dts
                    };
                }
                data = &b.data;
            }

            if inner.api.queue_in(index, data, ts, config) == 0 {
                if !config && has_block {
                    if (flags & BLOCK_FLAG_PREROLL) != 0 {
                        inner.preroll_end = ts;
                    }
                    inner.output_ready = true;
                    self.cond.notify_all();
                }
                if drain && !has_block {
                    break;
                }
            } else {
                self.abort_decoder_locked(inner);
                return Err(VlcError::Generic("queue_in failed".into()));
            }
        }

        Ok(())
    }

    fn decode_flush_locked(&self, inner: &mut DecoderInner) {
        let had_input = inner.input_dequeued;

        inner.input_dequeued = false;
        inner.flush_out = true;
        inner.preroll_end = 0;
        inner.output_ready = false;
        inner.csd_send = 0;

        self.on_flush_locked(inner);

        if had_input && inner.api.flush() != 0 {
            self.abort_decoder_locked(inner);
            return;
        }

        self.cond.notify_all();
    }

    /// Flushes queued input/output buffers (`DecodeFlush`).
    pub fn flush(&self) {
        let mut inner = self.inner.lock().unwrap();
        self.decode_flush_locked(&mut inner);
        // Synchronous flush acknowledgement when driven single-threaded or without a
        // separate OutThread running; if an external OutThread is running it also
        // clears `flush_out`.
        inner.flush_out = false;
        self.dec_cond.notify_all();
    }

    /// Processes a single output event from `McApi` (`Video_ProcessOutput` /
    /// `Audio_ProcessOutput`).
    fn process_output_locked(
        inner: &mut DecoderInner,
        out: McApiOut,
    ) -> Result<Option<DecodedOutput>, ()> {
        if inner.cat == EsCategory::Video {
            Self::video_process_output_locked(inner, out)
        } else {
            Self::audio_process_output_locked(inner, out)
        }
    }

    fn video_process_output_locked(
        inner: &mut DecoderInner,
        out: McApiOut,
    ) -> Result<Option<DecodedOutput>, ()> {
        match out.payload {
            McApiOutPayload::Buffer { index, ts, data } => {
                if !inner.has_format {
                    if let Some(vs) = inner.video.as_mut() {
                        vs.timestamp_fifo.get();
                    }
                    let _ = inner.api.release_out(index, false);
                    return Ok(None);
                }

                if ts <= inner.preroll_end {
                    if let Some(vs) = inner.video.as_mut() {
                        vs.timestamp_fifo.get();
                    }
                    let _ = inner.api.release_out(index, false);
                    return Ok(None);
                }

                let direct_rendering = inner.api.info().direct_rendering;
                if !direct_rendering && data.is_none() {
                    if let Some(vs) = inner.video.as_mut() {
                        vs.timestamp_fifo.get();
                    }
                    let _ = inner.api.release_out(index, false);
                    return Ok(None);
                }

                let vs = inner.video.as_mut().expect("video state");
                let forced_ts = vs.timestamp_fifo.get();
                let date = if forced_ts == VLC_TICK_INVALID {
                    ts
                } else {
                    forced_ts
                };

                if direct_rendering {
                    if vs.use_air {
                        vs.air_waiting_count += 1;
                        inner.api.release_out(index, !inner.aborted);
                        return Ok(None);
                    }
                    let slot = vs
                        .apic_ctxs
                        .iter()
                        .position(|c| c.try_acquire(index))
                        .ok_or(())?;
                    Ok(Some(DecodedOutput::Video(DecodedPicture {
                        date,
                        progressive: true,
                        format: inner.fmt_out.video.clone(),
                        surface_ctx_slot: Some(slot),
                        buffer_index: Some(index),
                        planes: Vec::new(),
                    })))
                } else {
                    let Some((_total, _y_size, chroma_div)) = vlc_chroma_sizes(
                        inner.fmt_out.codec,
                        inner.fmt_out.video.width,
                        inner.fmt_out.video.height,
                    ) else {
                        inner.api.release_out(index, false);
                        return Err(());
                    };
                    let raw = data.unwrap_or_default();
                    let planes = copy_omx_picture(
                        vs.pixel_format,
                        inner.fmt_out.video.width,
                        inner.fmt_out.video.height,
                        vs.slice_height,
                        vs.stride,
                        &raw,
                        chroma_div,
                    );
                    if inner.api.release_out(index, false) != 0 {
                        return Err(());
                    }
                    Ok(Some(DecodedOutput::Video(DecodedPicture {
                        date,
                        progressive: true,
                        format: inner.fmt_out.video.clone(),
                        surface_ctx_slot: None,
                        buffer_index: None,
                        planes,
                    })))
                }
            }
            McApiOutPayload::VideoFormat {
                width,
                height,
                stride,
                slice_height,
                pixel_format,
                crop_left,
                crop_top,
                crop_right,
                crop_bottom,
                color,
            } => {
                let direct_rendering = inner.api.info().direct_rendering;
                let quirks = inner.api.info().quirks;

                if !direct_rendering {
                    let Some(chroma) = vlc_chroma_from_mc_pixel_format(pixel_format) else {
                        return Err(());
                    };
                    inner.fmt_out.codec = chroma;
                }

                if inner.fmt_out.video.primaries == VideoColorPrimaries::Undef {
                    inner.fmt_out.video.primaries = mc_to_vlc_primaries(color.standard);
                }
                if inner.fmt_out.video.space == VideoColorSpace::Undef {
                    inner.fmt_out.video.space = mc_to_vlc_color_space(color.standard);
                }
                if inner.fmt_out.video.transfer == VideoTransferFunc::Undef {
                    inner.fmt_out.video.transfer = mc_to_vlc_color_transfer(color.transfer);
                }
                if inner.fmt_out.video.color_range == VideoColorRange::Undef {
                    inner.fmt_out.video.color_range = mc_to_vlc_color_range(color.range);
                }

                let mut valid_crop = crop_left >= 0
                    && crop_top >= 0
                    && crop_right >= crop_left
                    && crop_bottom >= crop_top
                    && crop_right < i32::MAX
                    && crop_bottom < i32::MAX
                    && (crop_right as u32) < width
                    && (crop_bottom as u32) < height;

                let (mut i_width, mut i_height) = if valid_crop {
                    (
                        (crop_right + 1 - crop_left) as u32,
                        (crop_bottom + 1 - crop_top) as u32,
                    )
                } else {
                    (width, height)
                };

                if i_width <= 1 || i_height <= 1 {
                    i_width = width;
                    i_height = height;
                    valid_crop = false;
                }

                let vs = inner.video.as_mut().expect("video state");
                vs.pixel_format = pixel_format;

                if (quirks & MC_API_VIDEO_QUIRKS_IGNORE_SIZE) == 0 {
                    inner.fmt_out.video.visible_width = i_width;
                    inner.fmt_out.video.width = i_width;
                    inner.fmt_out.video.visible_height = i_height;
                    inner.fmt_out.video.height = i_height;
                    inner.fmt_out.video.x_offset = if valid_crop { crop_left as u32 } else { 0 };
                    inner.fmt_out.video.y_offset = if valid_crop { crop_top as u32 } else { 0 };
                } else {
                    inner.fmt_out.video.visible_width = vs.input_visible_width;
                    inner.fmt_out.video.width = vs.input_width;
                    inner.fmt_out.video.visible_height = vs.input_visible_height;
                    inner.fmt_out.video.height = vs.input_height;
                }

                vs.stride = if stride == 0 { width } else { stride };
                vs.slice_height = if slice_height == 0 { height } else { slice_height };

                if vs.pixel_format == OMX_TI_COLOR_FORMAT_YUV420_PACKED_SEMI_PLANAR && valid_crop {
                    let crop_adj = (crop_top as u32) / 2;
                    if crop_adj < vs.slice_height {
                        vs.slice_height -= crop_adj;
                    }
                }
                if (quirks & MC_API_VIDEO_QUIRKS_IGNORE_PADDING) != 0 {
                    vs.slice_height = 0;
                    vs.stride = inner.fmt_out.video.width;
                }

                if (inner.fmt_in.codec == VLC_CODEC_MPGV || inner.fmt_in.codec == VLC_CODEC_MP2V)
                    && (vs.mpeg_dar_num * vs.mpeg_dar_den != 0)
                {
                    inner.fmt_out.video.sar_num = (vs.mpeg_dar_num.max(0) as u32)
                        .saturating_mul(inner.fmt_out.video.height);
                    inner.fmt_out.video.sar_den = (vs.mpeg_dar_den.max(0) as u32)
                        .saturating_mul(inner.fmt_out.video.width);
                }

                inner.fmt_out.video.orientation = inner.fmt_in.video.orientation;
                if vs.angle != 0 {
                    inner
                        .fmt_out
                        .video
                        .transform_to(VideoOrientation::Normal);
                }

                inner.has_format = true;
                Ok(None)
            }
            McApiOutPayload::AudioFormat { .. } => Err(()),
        }
    }

    fn audio_process_output_locked(
        inner: &mut DecoderInner,
        out: McApiOut,
    ) -> Result<Option<DecodedOutput>, ()> {
        match out.payload {
            McApiOutPayload::Buffer { index, ts, data } => {
                let Some(raw) = data else {
                    let _ = inner.api.release_out(index, false);
                    return Ok(None);
                };
                if !inner.has_format {
                    let _ = inner.api.release_out(index, false);
                    return Ok(None);
                }

                let bytes_per_frame = inner.fmt_out.audio.bytes_per_frame.max(1) as usize;
                let nb_samples = (raw.len() / bytes_per_frame) as u32;
                let aud = inner.audio.as_mut().expect("audio state");

                let pcm = if aud.extract {
                    aout_channel_extract_s16n(
                        usize::from(inner.fmt_out.audio.channels),
                        &raw,
                        aud.channels as usize,
                        nb_samples as usize,
                        &aud.extraction,
                    )
                } else {
                    raw
                };

                if ts != 0 && ts != aud.end_date.get() {
                    aud.end_date.set(ts);
                }
                let pts = aud.end_date.get();
                let length = aud.end_date.increment(nb_samples).saturating_sub(pts);

                if inner.api.release_out(index, false) != 0 {
                    return Err(());
                }

                let mut frame = VlcFrame::new(pcm);
                frame.nb_samples = nb_samples;
                frame.pts = pts;
                frame.length = length;
                Ok(Some(DecodedOutput::Audio(frame)))
            }
            McApiOutPayload::AudioFormat {
                channel_count,
                channel_mask: _,
                sample_rate,
            } => {
                if channel_count <= 0
                    || channel_count > PI_AUDIO_ORDER_SRC.len() as i32
                    || sample_rate <= 0
                {
                    return Err(());
                }

                inner.fmt_out.codec = VLC_CODEC_S16N;
                inner.fmt_out.audio.format = VLC_CODEC_S16N;
                inner.fmt_out.audio.rate = sample_rate as u32;

                let aud = inner.audio.as_mut().expect("audio state");
                aud.end_date.init(sample_rate as u32, 1);
                aud.channels = channel_count;

                let (extract, layout_dst, channels_dst, extraction) =
                    aout_check_channel_extraction(channel_count as usize);
                aud.extract = extract;
                aud.extraction = extraction;

                inner.fmt_out.audio.channels = channels_dst as u16;
                inner.fmt_out.audio.physical_channels = layout_dst;
                inner.fmt_out.audio.prepare();
                inner.has_format = true;
                Ok(None)
            }
            McApiOutPayload::VideoFormat { .. } => Err(()),
        }
    }

    /// Runs one step of `OutThread` (`dequeue_out` -> `get_out` -> `pf_process_output`).
    /// Returns `Ok(true)` if output processing should continue, `Ok(false)` on abort/EOS stop.
    pub fn poll_output_once(&self, timeout_us: VlcTick) -> VlcResult<bool> {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;
        if inner.aborted {
            return Ok(false);
        }
        if inner.flush_out {
            inner.flush_out = false;
            self.dec_cond.notify_all();
            return Ok(true);
        }
        if !inner.output_ready {
            return Ok(true);
        }

        let index = inner.api.dequeue_out(timeout_us);
        if index == MC_API_INFO_TRYAGAIN {
            return Ok(true);
        }
        if inner.flush_out || inner.decoder_dead {
            if index >= 0 {
                let _ = inner.api.release_out(index, false);
            }
            if index != MC_API_INFO_OUTPUT_FORMAT_CHANGED
                && index != MC_API_INFO_OUTPUT_BUFFERS_CHANGED
            {
                return Ok(true);
            }
        }
        if index == MC_API_ERROR {
            self.abort_decoder_locked(inner);
            self.dec_cond.notify_one();
            return Err(VlcError::Generic("dequeueOutputBuffer error".into()));
        }

        if index >= 0
            || index == MC_API_INFO_OUTPUT_FORMAT_CHANGED
            || index == MC_API_INFO_OUTPUT_BUFFERS_CHANGED
        {
            match inner.api.get_out(index) {
                Ok(Some(out)) => {
                    let eos = out.eos;
                    match Self::process_output_locked(inner, out) {
                        Ok(Some(item)) => inner.output_queue.push_back(item),
                        Ok(None) => {}
                        Err(()) if !eos => {
                            self.abort_decoder_locked(inner);
                            self.dec_cond.notify_one();
                            return Err(VlcError::Generic("process_output failed".into()));
                        }
                        Err(()) => {}
                    }
                    if eos {
                        inner.drained = true;
                        self.dec_cond.notify_one();
                    }
                }
                Ok(None) => {}
                Err(_) => {
                    self.abort_decoder_locked(inner);
                    self.dec_cond.notify_one();
                    return Err(VlcError::Generic("get_out failed".into()));
                }
            }
        }
        Ok(true)
    }

    /// Drains all currently available output items from `McApi` into `output_queue`.
    pub fn drain_available_outputs(&self) -> VlcResult<Vec<DecodedOutput>> {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;
        if inner.aborted || !inner.output_ready {
            return Ok(inner.output_queue.drain(..).collect());
        }

        for _ in 0..MAX_PIC {
            if inner.flush_out {
                inner.flush_out = false;
                self.dec_cond.notify_all();
                break;
            }
            let index = inner.api.dequeue_out(0);
            if index == MC_API_INFO_TRYAGAIN {
                break;
            }
            if index == MC_API_ERROR {
                self.abort_decoder_locked(inner);
                return Err(VlcError::Generic("dequeueOutputBuffer failed".into()));
            }
            if index >= 0
                || index == MC_API_INFO_OUTPUT_FORMAT_CHANGED
                || index == MC_API_INFO_OUTPUT_BUFFERS_CHANGED
            {
                match inner.api.get_out(index) {
                    Ok(Some(out)) => {
                        let eos = out.eos;
                        match Self::process_output_locked(inner, out) {
                            Ok(Some(item)) => inner.output_queue.push_back(item),
                            Ok(None) => {}
                            Err(()) if !eos => {
                                self.abort_decoder_locked(inner);
                                return Err(VlcError::Generic("process_output failed".into()));
                            }
                            Err(()) => {}
                        }
                        if eos {
                            inner.drained = true;
                            self.dec_cond.notify_one();
                            break;
                        }
                    }
                    Ok(None) => {}
                    Err(_) => {
                        self.abort_decoder_locked(inner);
                        return Err(VlcError::Generic("get_out failed".into()));
                    }
                }
            } else {
                break;
            }
        }

        Ok(inner.output_queue.drain(..).collect())
    }

    /// Decodes a single input frame or drains on `None` (`DecodeBlock`).
    pub fn decode_block(&self, frame: Option<VlcFrame>) -> DecodeStatus {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;

        if inner.aborted {
            return if inner.has_format {
                DecodeStatus::Critical
            } else {
                inner.failed_flag = true;
                DecodeStatus::Reload
            };
        }

        let Some(in_frame) = frame else {
            if inner.output_ready {
                let _ = self.queue_block_locked(inner, None, true);
                inner.drained = false;
            }
            return if inner.aborted && inner.has_format {
                DecodeStatus::Critical
            } else {
                DecodeStatus::Success
            };
        };

        if (in_frame.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
            if inner.output_ready {
                let _ = self.queue_block_locked(inner, None, true);
            }
            self.decode_flush_locked(inner);
            inner.flush_out = false;
            if inner.aborted || (in_frame.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return if inner.aborted && inner.has_format {
                    DecodeStatus::Critical
                } else {
                    DecodeStatus::Success
                };
            }
        }

        if (in_frame.flags & BLOCK_FLAG_INTERLACED_MASK) != 0
            && (inner.api.info().quirks & MC_API_VIDEO_QUIRKS_SUPPORT_INTERLACED) == 0
        {
            inner.failed_flag = true;
            return DecodeStatus::Reload;
        }

        let parsed = match Self::on_new_block_locked(inner, in_frame) {
            Ok(Some(f)) => f,
            Ok(None) => {
                return if inner.aborted && inner.has_format {
                    DecodeStatus::Critical
                } else {
                    DecodeStatus::Success
                };
            }
            Err(()) => {
                self.abort_decoder_locked(inner);
                return if inner.aborted && inner.has_format {
                    DecodeStatus::Critical
                } else {
                    DecodeStatus::Success
                };
            }
        };

        if (inner.decode_flags & (DECODE_FLAG_DRAIN | DECODE_FLAG_RESTART)) != 0 {
            let restart = (inner.decode_flags & DECODE_FLAG_RESTART) != 0;
            inner.decode_flags = 0;

            if inner.output_ready {
                let _ = self.queue_block_locked(inner, None, true);
            }
            self.decode_flush_locked(inner);
            inner.flush_out = false;
            if inner.aborted {
                return if inner.has_format {
                    DecodeStatus::Critical
                } else {
                    DecodeStatus::Success
                };
            }

            if restart {
                Self::stop_mediacodec_locked(inner);
                if Self::start_mediacodec_locked(inner, &self.config) != 0 {
                    self.abort_decoder_locked(inner);
                    return if inner.aborted && inner.has_format {
                        DecodeStatus::Critical
                    } else {
                        DecodeStatus::Success
                    };
                }
            }
        }

        if inner.api.info().started {
            let _ = self.queue_block_locked(inner, Some(parsed), false);
        }

        if inner.aborted && inner.has_format {
            DecodeStatus::Critical
        } else {
            DecodeStatus::Success
        }
    }

    /// Waits on `dec_cond` up to `timeout` for drain completion (`vlc_cond_timedwait`).
    pub fn wait_drained(&self, timeout: Duration) -> bool {
        let mut inner = self.inner.lock().unwrap();
        let deadline = Instant::now() + timeout;
        while !inner.aborted && !inner.drained {
            let Some(rem) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let (guard, wait_res) = self.dec_cond.wait_timeout(inner, rem).unwrap();
            inner = guard;
            if wait_res.timed_out() {
                break;
            }
        }
        let was_drained = inner.drained;
        if !was_drained {
            self.abort_decoder_locked(&mut inner);
        }
        inner.drained = false;
        was_drained
    }

    /// Returns a snapshot of the current output format.
    pub fn output_format(&self) -> EsFormat {
        self.inner.lock().unwrap().fmt_out.clone()
    }

    /// Returns the parsed HXXX input picture offsets `(x, y)` if in video mode.
    pub fn input_offsets(&self) -> Option<(u32, u32)> {
        self.inner
            .lock()
            .unwrap()
            .video
            .as_ref()
            .map(|vs| (vs.input_offset_x, vs.input_offset_y))
    }

    /// Returns the number of frames currently pending AImageReader acquisition.
    pub fn air_waiting_count(&self) -> u32 {
        self.inner
            .lock()
            .unwrap()
            .video
            .as_ref()
            .map(|vs| vs.air_waiting_count)
            .unwrap_or(0)
    }

    /// Returns whether `mediacodec-failed` was set on the decoder object.
    pub fn is_failed(&self) -> bool {
        self.inner.lock().unwrap().failed_flag
    }

    /// Closes and cleans up the decoder (`CloseDecoder` / `CleanDecoder`).
    pub fn close(&self) {
        let mut guard = self.inner.lock().unwrap();
        let inner = &mut *guard;
        inner.decoder_dead = true;
        self.decode_flush_locked(inner);
        inner.flush_out = false;
        self.abort_decoder_locked(inner);
        Self::stop_mediacodec_locked(inner);
        inner.csd.clear();
        inner.api.clean();
        if let Some(vs) = inner.video.as_mut() {
            vs.timestamp_fifo.empty();
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    struct MockMcApi {
        info: McApiInfo,
        queued_in: Vec<(i32, Vec<u8>, VlcTick, bool)>,
        out_events: VecDeque<(i32, McApiOut)>,
        released: Vec<(i32, bool)>,
        flushed: usize,
        stopped: usize,
        cleaned: bool,
    }

    impl MockMcApi {
        fn new(quirks: u32, direct_rendering: bool) -> Self {
            Self {
                info: McApiInfo {
                    quirks,
                    direct_rendering,
                    support_rotation: true,
                    ..McApiInfo::default()
                },
                queued_in: Vec::new(),
                out_events: VecDeque::new(),
                released: Vec::new(),
                flushed: 0,
                stopped: 0,
                cleaned: false,
            }
        }
    }

    impl McApi for MockMcApi {
        fn info(&self) -> &McApiInfo {
            &self.info
        }

        fn info_mut(&mut self) -> &mut McApiInfo {
            &mut self.info
        }

        fn prepare(&mut self, _profile: i32, _hardware_only: bool) -> i32 {
            0
        }

        fn configure_decoder(&mut self, _args: &McApiArgs) -> i32 {
            0
        }

        fn start(&mut self) -> i32 {
            self.info.started = true;
            0
        }

        fn stop(&mut self) -> i32 {
            self.info.started = false;
            self.stopped += 1;
            0
        }

        fn flush(&mut self) -> i32 {
            self.flushed += 1;
            0
        }

        fn clean(&mut self) {
            self.cleaned = true;
        }

        fn dequeue_in(&mut self, _timeout_us: VlcTick) -> i32 {
            0
        }

        fn dequeue_out(&mut self, _timeout_us: VlcTick) -> i32 {
            if let Some((idx, _)) = self.out_events.front() {
                *idx
            } else {
                MC_API_INFO_TRYAGAIN
            }
        }

        fn queue_in(&mut self, index: i32, data: &[u8], ts: VlcTick, config: bool) -> i32 {
            self.queued_in.push((index, data.to_vec(), ts, config));
            0
        }

        fn get_out(&mut self, _index: i32) -> Result<Option<McApiOut>, i32> {
            Ok(self.out_events.pop_front().map(|(_, out)| out))
        }

        fn release_out(&mut self, index: i32, render: bool) -> i32 {
            self.released.push((index, render));
            0
        }

        fn release_out_ts(&mut self, index: i32, _ts_ns: i64) -> i32 {
            self.released.push((index, true));
            0
        }
    }

    #[test]
    fn colorimetry_roundtrips_match_vlc_mediacodec() {
        assert_eq!(
            vlc_to_mc_color_range(VideoColorRange::Full),
            McColorRange::Full
        );
        assert_eq!(
            mc_to_vlc_color_range(McColorRange::Limited),
            VideoColorRange::Limited
        );

        assert_eq!(
            vlc_to_mc_color_standard(VideoColorPrimaries::Bt601_525, VideoColorSpace::Smpte240),
            McColorStandard::Bt601_525_240M
        );
        assert_eq!(
            mc_to_vlc_primaries(McColorStandard::Film),
            VideoColorPrimaries::DciP3
        );
        assert_eq!(
            mc_to_vlc_color_space(McColorStandard::Bt601_625Unadjusted),
            VideoColorSpace::Undef
        );
        assert_eq!(
            mc_to_vlc_color_transfer(vlc_to_mc_color_transfer(VideoTransferFunc::SmpteSt2084)),
            VideoTransferFunc::SmpteSt2084
        );
    }

    #[test]
    fn vc1_wmv3_and_mpeg2_parsers_work_accurately() {
        let vc1_raw = [0xaa, 0xbb, 0x00, 0x00, 0x01, 0x0f, 0x11, 0x22, 0x33];
        let vc1_csd = parse_video_extra_vc1(&vc1_raw).unwrap();
        assert_eq!(vc1_csd, vec![0x00, 0x00, 0x01, 0x0f, 0x11, 0x22, 0x33]);

        let mut vc1_frame = VlcFrame::new(vec![0xde, 0xad, 0xbe, 0xef]);
        ensure_vc1_frame_start_code(&mut vc1_frame);
        assert_eq!(
            vc1_frame.data,
            vec![0x00, 0x00, 0x01, 0x0d, 0xde, 0xad, 0xbe, 0xef]
        );

        let wmv3 = parse_video_extra_wmv3(&[0x12, 0x34, 0x56, 0x78], 1280, 720).unwrap();
        assert_eq!(&wmv3[0..4], &[0x8e, 0x01, 0x00, 0xc5]);
        assert_eq!(&wmv3[8..12], &[0x12, 0x34, 0x56, 0x78]);
        assert_eq!(u32::from_le_bytes(wmv3[12..16].try_into().unwrap()), 720);
        assert_eq!(u32::from_le_bytes(wmv3[16..20].try_into().unwrap()), 1280);

        let mpeg2_hdr = [0x00, 0x00, 0x01, 0xB3, 0x50, 0x02, 0xd0, 0x34];
        assert_eq!(parse_mpeg2_dar(&mpeg2_hdr), Ok(Some((16, 9))));
    }

    #[test]
    fn video_decoder_config_crop_rotation_and_surface_lifecycle() {
        let mut fmt = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            extra: vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42],
            ..EsFormat::default()
        };
        fmt.video.width = 1920;
        fmt.video.height = 1080;
        fmt.video.orientation = VideoOrientation::Rotated90;

        let mut mock = MockMcApi::new(MC_API_NO_QUIRKS, true);
        mock.out_events.push_back((
            MC_API_INFO_OUTPUT_FORMAT_CHANGED,
            McApiOut {
                eos: false,
                payload: McApiOutPayload::VideoFormat {
                    width: 1920,
                    height: 1088,
                    stride: 1920,
                    slice_height: 1088,
                    pixel_format: 21,
                    crop_left: 0,
                    crop_top: 0,
                    crop_right: 1919,
                    crop_bottom: 1079,
                    color: McVideoColorInfo {
                        range: McColorRange::Limited,
                        standard: McColorStandard::Bt709,
                        transfer: McColorTransfer::Bt709,
                    },
                },
            },
        ));
        mock.out_events.push_back((
            3,
            McApiOut {
                eos: false,
                payload: McApiOutPayload::Buffer {
                    index: 3,
                    ts: 120_000,
                    data: None,
                },
            },
        ));

        let dec = MediaCodecDecoder::open(
            fmt,
            MediaCodecConfig::default(),
            Box::new(mock),
            None,
        )
        .unwrap();

        let mut frame = VlcFrame::new(vec![0x00, 0x00, 0x00, 0x01, 0x65]);
        frame.pts = 120_000;
        assert_eq!(dec.decode_block(Some(frame)), DecodeStatus::Success);

        let outputs = dec.drain_available_outputs().unwrap();
        assert_eq!(outputs.len(), 1);
        let DecodedOutput::Video(pic) = &outputs[0] else {
            panic!("expected decoded video picture");
        };
        assert_eq!(pic.date, 120_000);
        assert_eq!(pic.format.width, 1080);
        assert_eq!(pic.format.height, 1920);
        assert_eq!(pic.format.orientation, VideoOrientation::Normal);
        assert_eq!(pic.format.color_range, VideoColorRange::Limited);
        assert!(dec.release_picture_context(pic.surface_ctx_slot.unwrap(), true));

        // Interlaced frame without support triggers Reload and sets mediacodec-failed.
        let mut interlaced = VlcFrame::new(vec![0x01, 0x02]);
        interlaced.flags = BLOCK_FLAG_TOP_FIELD_FIRST;
        assert_eq!(dec.decode_block(Some(interlaced)), DecodeStatus::Reload);
        assert!(dec.is_failed());

        dec.close();
    }

    #[test]
    fn audio_channel_extraction_and_date_increment() {
        let mut fmt = EsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP4A,
            ..EsFormat::default()
        };
        fmt.audio.rate = 48_000;
        fmt.audio.channels = 3;

        let mut mock = MockMcApi::new(MC_API_AUDIO_QUIRKS_NEED_CHANNELS, false);
        mock.out_events.push_back((
            MC_API_INFO_OUTPUT_FORMAT_CHANGED,
            McApiOut {
                eos: false,
                payload: McApiOutPayload::AudioFormat {
                    channel_count: 3, // Android order: L, R, C -> VLC WG4: L, R, C
                    channel_mask: 0x07,
                    sample_rate: 48_000,
                },
            },
        ));
        // 2 frames * 3 channels * 2 bytes = 12 bytes
        let pcm_in: Vec<u8> = [1i16, 2, 3, 4, 5, 6]
            .iter()
            .flat_map(|s| s.to_le_bytes())
            .collect();
        mock.out_events.push_back((
            1,
            McApiOut {
                eos: true,
                payload: McApiOutPayload::Buffer {
                    index: 1,
                    ts: 1_000_000,
                    data: Some(pcm_in.clone()),
                },
            },
        ));

        let mut cfg = MediaCodecConfig::default();
        cfg.audio = true;
        let dec = MediaCodecDecoder::open(fmt, cfg, Box::new(mock), None).unwrap();

        let mut in_blk = VlcFrame::new(vec![0xde, 0xad]);
        in_blk.pts = 1_000_000;
        assert_eq!(dec.decode_block(Some(in_blk)), DecodeStatus::Success);

        let outputs = dec.drain_available_outputs().unwrap();
        assert_eq!(outputs.len(), 1);
        let DecodedOutput::Audio(out_blk) = &outputs[0] else {
            panic!("expected decoded audio frame");
        };
        assert_eq!(out_blk.nb_samples, 2);
        assert_eq!(out_blk.pts, 1_000_000);
        assert_eq!(out_blk.length, 41); // floor(2 * 1_000_000 / 48_000)
        assert_eq!(out_blk.data, pcm_in);
        dec.close();
    }
}
