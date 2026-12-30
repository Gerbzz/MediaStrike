//! Pure-Rust port of VideoLAN VLC `modules/codec/videotoolbox/decoder.c`
//! (VideoToolbox hardware/accelerated video decoder).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/codec/videotoolbox/decoder.c`
//! - Original copyright: Copyright © 2014-2015 VideoLabs SAS (Felix Paul Kühne)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};

// ---------------------------------------------------------------------------
// Module Constants & Option Descriptors
// ---------------------------------------------------------------------------

/// Maximum restart attempts for a failing VideoToolbox session (`VT_RESTART_MAX`).
pub const VT_RESTART_MAX: usize = 1;

/// Maximum SEI NAL units collected per access unit (`VT_MAX_SEI_COUNT`).
pub const VT_MAX_SEI_COUNT: usize = 16;

/// Fallback frame-rate numerator (`DEFAULT_FRAME_RATE_NUM`).
pub const DEFAULT_FRAME_RATE_NUM: u32 = 30_000;

/// Fallback frame-rate denominator (`DEFAULT_FRAME_RATE_DEN`).
pub const DEFAULT_FRAME_RATE_DEN: u32 = 1_001;

/// Maximum picture slots tracked by the DPB (`DPB_MAX_PICS`).
pub const DPB_MAX_PICS: u8 = 16;

/// Module capability score (`set_capability("video decoder", 800)`).
pub const VT_DECODER_CAPABILITY_PRIORITY: i32 = 800;

pub const VT_OPTION_HW_DECODER_ONLY: &str = "videotoolbox-hw-decoder-only";
pub const VT_OPTION_CVPX_CHROMA: &str = "videotoolbox-cvpx-chroma";
pub const VT_VAR_FAILED: &str = "videotoolbox-failed";

pub const VT_REQUIRE_HW_DEC: &str = "Use Hardware decoders only";
pub const VT_FORCE_CVPX_CHROMA: &str = "Force the VideoToolbox output chroma";
pub const VT_FORCE_CVPX_CHROMA_LONG: &str =
    "Force the VideoToolbox decoder to output CVPixelBuffers in the specified pixel format instead of the default. By default, the best chroma is chosen by the VideoToolbox decoder.";

pub const CHROMA_LIST_VALUES: &[&str] = &["", "BGRA", "y420", "420f", "420v", "2vuy"];
pub const CHROMA_LIST_NAMES: &[&str] = &[
    "Auto",
    "BGRA 8-bit",
    "Y'CbCr 8-bit 4:2:0 (Planar)",
    "Y'CbCr 8-bit 4:2:0 (Bi-Planar, Full Range)",
    "Y'CbCr 8-bit 4:2:0 (Bi-Planar)",
    "Y'CbCr 8-bit 4:2:2",
];

// ---------------------------------------------------------------------------
// FourCCs, OSStatus, CoreVideo Pixel Formats & CoreMedia Codec Types
// ---------------------------------------------------------------------------

/// CoreFoundation / CoreVideo OSType (big-endian 32-bit FourCC).
pub type OsType = u32;

/// Apple `OSStatus` error code (`0 == noErr`).
pub type OsStatus = i32;

/// Construct a big-endian `OsType` from 4 ASCII bytes (matching CoreMedia/CoreVideo `'abcd'`).
pub const fn ostype_from_bytes(b: [u8; 4]) -> OsType {
    u32::from_be_bytes(b)
}

/// Format an `OsType` as a 4-byte ASCII array (matching `htonl` + `%4.4s` in `decoder.c`).
pub const fn ostype_to_bytes(v: OsType) -> [u8; 4] {
    v.to_be_bytes()
}

/// Parse a 4-character string into an `OsType` (`memcpy` + `ntohl` in `OpenDecoder`).
pub fn parse_cvpx_chroma_option(s: &str) -> VlcResult<Option<OsType>> {
    if s.is_empty() {
        return Ok(None);
    }
    let bytes = s.as_bytes();
    if bytes.len() != 4 {
        return Err(VlcError::InvalidArg(
            "invalid videotoolbox-cvpx-chroma option".to_string(),
        ));
    }
    Ok(Some(ostype_from_bytes([
        bytes[0], bytes[1], bytes[2], bytes[3],
    ])))
}

// CoreMedia Video Codec Types (`CMVideoCodecType`)
pub const K_CM_VIDEO_CODEC_TYPE_H264: OsType = ostype_from_bytes(*b"avc1");
pub const K_CM_VIDEO_CODEC_TYPE_HEVC: OsType = ostype_from_bytes(*b"hvc1");
pub const K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC: OsType = ostype_from_bytes(*b"dvh1");
pub const K_CM_VIDEO_CODEC_TYPE_MPEG4_VIDEO: OsType = ostype_from_bytes(*b"mp4v");
pub const K_CM_VIDEO_CODEC_TYPE_VP9: OsType = ostype_from_bytes(*b"vp09");
pub const K_CM_VIDEO_CODEC_TYPE_AV1: OsType = ostype_from_bytes(*b"av01");
pub const K_CM_VIDEO_CODEC_TYPE_H263: OsType = ostype_from_bytes(*b"h263");
pub const K_CM_VIDEO_CODEC_TYPE_DVCNTSC: OsType = ostype_from_bytes(*b"dvc ");
pub const K_CM_VIDEO_CODEC_TYPE_DVCPAL: OsType = ostype_from_bytes(*b"dvcp");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444: OsType = ostype_from_bytes(*b"ap4h");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444_XQ: OsType = ostype_from_bytes(*b"ap4x");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_HQ: OsType = ostype_from_bytes(*b"apch");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422: OsType = ostype_from_bytes(*b"apcn");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_LT: OsType = ostype_from_bytes(*b"apcs");
pub const K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_PROXY: OsType = ostype_from_bytes(*b"apco");

// CoreVideo Pixel Format Types (`kCVPixelFormatType_*`)
pub const K_CV_PIXEL_FORMAT_TYPE_32_BGRA: OsType = ostype_from_bytes(*b"BGRA");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8: OsType = ostype_from_bytes(*b"2vuy");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_YUV2: OsType = ostype_from_bytes(*b"yuv2");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR: OsType = ostype_from_bytes(*b"y420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"420v");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"420f");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"x420");
pub const K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"xf20");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"svuy");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"sv2f");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"444v");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"444f");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"x422");
pub const K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"xf22");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE: OsType =
    ostype_from_bytes(*b"x444");
pub const K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_FULL_RANGE: OsType =
    ostype_from_bytes(*b"xf44");

// VLC Codec FourCCs referenced by `decoder.c`
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");
pub const VLC_CODEC_VP9: VlcFourcc = VlcFourcc::from_bytes(*b"VP90");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_PRORES: VlcFourcc = VlcFourcc::from_bytes(*b"apcn");
pub const VLC_CODEC_H263: VlcFourcc = VlcFourcc::from_bytes(*b"h263");
pub const VLC_CODEC_DV: VlcFourcc = VlcFourcc::from_bytes(*b"dv  ");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_CVPX_UYVY: VlcFourcc = VlcFourcc::from_bytes(*b"CVPY");
pub const VLC_CODEC_CVPX_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"CVPN");
pub const VLC_CODEC_CVPX_NV16: VlcFourcc = VlcFourcc::from_bytes(*b"CVP6");
pub const VLC_CODEC_CVPX_NV24: VlcFourcc = VlcFourcc::from_bytes(*b"CVP4");
pub const VLC_CODEC_CVPX_P010: VlcFourcc = VlcFourcc::from_bytes(*b"CVP0");
pub const VLC_CODEC_CVPX_P210: VlcFourcc = VlcFourcc::from_bytes(*b"CVP2");
pub const VLC_CODEC_CVPX_P410: VlcFourcc = VlcFourcc::from_bytes(*b"CVPX");
pub const VLC_CODEC_CVPX_I420: VlcFourcc = VlcFourcc::from_bytes(*b"CVPI");
pub const VLC_CODEC_CVPX_BGRA: VlcFourcc = VlcFourcc::from_bytes(*b"CVPB");

// VLC Block Flags
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 6;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 10;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 1 << 11;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 1 << 12;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 1 << 13;
pub const BLOCK_FLAG_INTERLACED_MASK: u32 =
    BLOCK_FLAG_TOP_FIELD_FIRST | BLOCK_FLAG_BOTTOM_FIELD_FIRST | BLOCK_FLAG_SINGLE_FIELD;

// Codec Profile Constants
pub const PROFILE_H264_BASELINE: u8 = 66;
pub const PROFILE_H264_MAIN: u8 = 77;
pub const PROFILE_H264_HIGH: u8 = 100;
pub const PROFILE_H264_HIGH_10: u8 = 110;
pub const PROFILE_MPEG4_SIMPLE: i32 = 0;

// VideoToolbox OSStatus constants (`VTErrors.h` + legacy `MacErrors.h`)
pub const NO_ERR: OsStatus = 0;
pub const K_VT_PROPERTY_NOT_SUPPORTED_ERR: OsStatus = -12900;
pub const K_VT_PROPERTY_READ_ONLY_ERR: OsStatus = -12901;
pub const K_VT_PARAMETER_ERR: OsStatus = -12902;
pub const K_VT_INVALID_SESSION_ERR: OsStatus = -12903;
pub const K_VT_ALLOCATION_FAILED_ERR: OsStatus = -12904;
pub const K_VT_PIXEL_TRANSFER_NOT_SUPPORTED_ERR: OsStatus = -12905;
pub const K_VT_COULD_NOT_FIND_VIDEO_DECODER_ERR: OsStatus = -12906;
pub const K_VT_COULD_NOT_CREATE_INSTANCE_ERR: OsStatus = -12907;
pub const K_VT_COULD_NOT_FIND_VIDEO_ENCODER_ERR: OsStatus = -12908;
pub const K_VT_VIDEO_DECODER_BAD_DATA_ERR: OsStatus = -12909;
pub const K_VT_VIDEO_DECODER_UNSUPPORTED_DATA_FORMAT_ERR: OsStatus = -12910;
pub const K_VT_VIDEO_DECODER_MALFUNCTION_ERR: OsStatus = -12911;
pub const K_VT_VIDEO_ENCODER_MALFUNCTION_ERR: OsStatus = -12912;
pub const K_VT_VIDEO_DECODER_NOT_AVAILABLE_NOW_ERR: OsStatus = -12913;
pub const K_VT_IMAGE_ROTATION_NOT_SUPPORTED_ERR: OsStatus = -12914;
pub const K_VT_VIDEO_ENCODER_NOT_AVAILABLE_NOW_ERR: OsStatus = -12915;
pub const K_VT_FORMAT_DESCRIPTION_CHANGE_NOT_SUPPORTED_ERR: OsStatus = -12916;
pub const K_VT_INSUFFICIENT_SOURCE_COLOR_DATA_ERR: OsStatus = -12917;
pub const K_VT_COULD_NOT_CREATE_COLOR_CORRECTION_DATA_ERR: OsStatus = -12918;
pub const K_VT_COLOR_SYNC_TRANSFORM_CONVERT_FAILED_ERR: OsStatus = -12919;
pub const K_VT_VIDEO_DECODER_AUTHORIZATION_ERR: OsStatus = -12210;
pub const K_VT_VIDEO_ENCODER_AUTHORIZATION_ERR: OsStatus = -12211;
pub const K_VT_COLOR_CORRECTION_PIXEL_TRANSFER_FAILED_ERR: OsStatus = -12212;
pub const K_VT_MULTI_PASS_STORAGE_IDENTIFIER_MISMATCH_ERR: OsStatus = -12213;
pub const K_VT_MULTI_PASS_STORAGE_INVALID_ERR: OsStatus = -12214;
pub const K_VT_FRAME_SILO_INVALID_TIME_STAMP_ERR: OsStatus = -12215;
pub const K_VT_FRAME_SILO_INVALID_TIME_RANGE_ERR: OsStatus = -12216;
pub const K_VT_COULD_NOT_FIND_TEMPORAL_FILTER_ERR: OsStatus = -12217;
pub const K_VT_PIXEL_TRANSFER_NOT_PERMITTED_ERR: OsStatus = -12218;
pub const K_VT_COLOR_CORRECTION_IMAGE_ROTATION_FAILED_ERR: OsStatus = -12219;
pub const K_VT_VIDEO_DECODER_REFERENCE_MISSING_ERR: OsStatus = -17694;
pub const LEGACY_CODEC_ERR: OsStatus = -8960;
pub const LEGACY_NO_CODEC_ERR: OsStatus = -8961;
pub const LEGACY_CODEC_BAD_DATA_ERR: OsStatus = -8969;
pub const LEGACY_CODEC_EXTENSION_NOT_FOUND_ERR: OsStatus = -8971;
pub const LEGACY_CODEC_OPEN_ERR: OsStatus = -8973;

/// VideoToolbox decode frame & info flags.
pub const K_VT_DECODE_FRAME_ENABLE_ASYNCHRONOUS_DECOMPRESSION: u32 = 1 << 0;
pub const K_VT_DECODE_INFO_FRAME_DROPPED: u32 = 1 << 1;

// ---------------------------------------------------------------------------
// State Machine Enums
// ---------------------------------------------------------------------------

/// VideoToolbox session status (`enum vtsession_status`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VtSessionStatus {
    #[default]
    Ok,
    Restart,
    RestartChroma,
    Abort,
    VoutFailure,
}

/// Bitstream synchronization state (`sync_state`, `start_sync_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i8)]
pub enum BitstreamSyncState {
    #[default]
    WaitingRap = -2,
    DiscardLeading = -1,
    Synced = 0,
}

/// Decoder lifecycle state (`decoder_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DecoderState {
    #[default]
    WaitingRap = 0,
    Started = 1,
}

/// Return value from `DecodeBlock` (`VLCDEC_SUCCESS` / `VLCDEC_RELOAD`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeResult {
    Success,
    Reload,
}

// ---------------------------------------------------------------------------
// Colorimetry, HDR, Dolby Vision, Video Format & Picture Types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
    SmpteSt2084,
    Hlg,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DoviMetadata {
    pub profile: u8,
    pub rpu_present: bool,
    pub bl_signal_compatibility_id: u8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplayMetadata {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
    pub chroma_location: ChromaLocation,
    pub dovi: DoviMetadata,
    pub mastering: MasteringDisplayMetadata,
    pub lighting: ContentLightLevel,
}

impl VideoFormat {
    /// Port of `video_format_AdjustColorSpace` defaults when fields are undefined.
    pub fn adjust_color_space(&mut self) {
        if self.primaries == ColorPrimaries::Undef {
            self.primaries = if self.visible_height > 576 {
                ColorPrimaries::Bt709
            } else {
                ColorPrimaries::Bt601_625
            };
        }
        if self.transfer == TransferFunc::Undef {
            self.transfer = match self.primaries {
                ColorPrimaries::Bt2020 => TransferFunc::Bt709,
                _ => TransferFunc::Bt709,
            };
        }
        if self.space == ColorSpace::Undef {
            self.space = if self.visible_height > 576 {
                ColorSpace::Bt709
            } else {
                ColorSpace::Bt601
            };
        }
        if self.color_range == ColorRange::Undef {
            self.color_range = ColorRange::Limited;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
    pub has_vpx_alpha: bool,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            codec: VlcFourcc::default(),
            original_fourcc: VlcFourcc::default(),
            profile: -1,
            level: 0,
            extra: Vec::new(),
            video: VideoFormat::default(),
            has_vpx_alpha: false,
        }
    }
}

/// Output picture (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoPicture {
    pub date: VlcTick,
    pub force: bool,
    pub still: bool,
    pub progressive: bool,
    pub nb_fields: u8,
    pub top_field_first: bool,
    pub mastering: MasteringDisplayMetadata,
    pub lighting: ContentLightLevel,
    pub pixel_format: OsType,
    pub planar: bool,
}

/// Reorder and pacing metadata (`frame_info_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FrameInfo {
    pub picture: Option<VideoPicture>,
    pub poc: i32,
    pub foc: i32,
    pub pts: VlcTick,
    pub dts: VlcTick,
    pub field_rate_num: u32,
    pub field_rate_den: u32,
    pub flush: bool,
    pub eos: bool,
    pub keyframe: bool,
    pub leading: bool,
    pub field: bool,
    pub progressive: bool,
    pub top_field_first: bool,
    pub output_needed: bool,
    pub no_output_of_prior_pics: bool,
    pub no_rasl_output: bool,
    pub num_ts: u8,
    pub max_pics_buffering: u8,
    pub max_num_reorder: u8,
    pub max_latency_pics: u8,
    pub latency: u8,
    pub length: VlcTick,
    pub mastering: MasteringDisplayMetadata,
    pub lighting: ContentLightLevel,
}

// ---------------------------------------------------------------------------
// Date Counter (`date_t`), DPB (`dpb_s`), and Picture Pacer (`pic_pacer`)
// ---------------------------------------------------------------------------

/// Rational timestamp interpolator (`date_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VtDate {
    pub date: VlcTick,
    pub i_divider_num: u32,
    pub i_divider_den: u32,
    pub i_remainder: u32,
}

impl VtDate {
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.i_divider_num = num;
        self.i_divider_den = den;
        self.i_remainder = 0;
    }

    pub fn set(&mut self, new_date: VlcTick) {
        self.date = new_date;
        self.i_remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn change(&mut self, num: u32, den: u32) {
        self.i_divider_num = num;
        self.i_divider_den = den;
        self.i_remainder = 0;
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.i_divider_num == 0 {
            return self.date;
        }
        let num = u64::from(count) * u64::from(CLOCK_FREQ as u64) * u64::from(self.i_divider_den)
            + u64::from(self.i_remainder);
        let div = u64::from(self.i_divider_num);
        self.date = self.date.saturating_add((num / div) as i64);
        self.i_remainder = (num % div) as u32;
        self.date
    }
}

/// Decoded Picture Buffer (`struct dpb_s`).
#[derive(Debug, Clone, Default)]
pub struct DpbState {
    pub entries: Vec<FrameInfo>,
    pub stored_fields: u8,
    pub need_output_size: u8,
    pub max_pics: u8,
    pub fields_per_buffer: u8,
    pub strict_reorder: bool,
    pub invalid_pic_reorder_max: bool,
    pub poc_based_reorder: bool,
}

impl DpbState {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            stored_fields: 0,
            need_output_size: 0,
            max_pics: 4,
            fields_per_buffer: 1,
            strict_reorder: false,
            invalid_pic_reorder_max: false,
            poc_based_reorder: false,
        }
    }

    pub fn size(&self) -> u8 {
        if self.fields_per_buffer <= 1 {
            self.entries.len() as u8
        } else {
            let f = self.stored_fields as usize;
            let per = self.fields_per_buffer as usize;
            f.div_ceil(per) as u8
        }
    }

    pub fn insert(&mut self, info: FrameInfo) {
        let fields = if info.field { 1 } else { 2 };
        self.stored_fields = self.stored_fields.saturating_add(fields);
        if info.output_needed {
            self.need_output_size = self.need_output_size.saturating_add(1);
        }
        let insert_idx = if self.poc_based_reorder {
            self.entries
                .iter()
                .position(|e| e.foc > info.foc)
                .unwrap_or(self.entries.len())
        } else {
            self.entries
                .iter()
                .position(|e| {
                    e.pts != VLC_TICK_INVALID && info.pts != VLC_TICK_INVALID && e.pts > info.pts
                })
                .unwrap_or(self.entries.len())
        };
        self.entries.insert(insert_idx, info);
    }

    pub fn output_frame(&mut self, pts: &mut VtDate, idx: usize) -> Option<VideoPicture> {
        let entry = self.entries.get_mut(idx)?;
        let mut pic = entry.picture.take()?;
        if pic.date == VLC_TICK_INVALID {
            if entry.pts != VLC_TICK_INVALID {
                pts.set(entry.pts);
                pic.date = entry.pts;
            } else {
                pts.change(entry.field_rate_num, entry.field_rate_den);
                pic.date = pts.get();
            }
        } else {
            pts.set(pic.date);
        }
        if entry.num_ts > 0 {
            pts.increment(u32::from(entry.num_ts));
        }
        Some(pic)
    }

    pub fn remove_slot(&mut self, idx: usize) -> Option<FrameInfo> {
        if idx >= self.entries.len() {
            return None;
        }
        let entry = self.entries.remove(idx);
        let fields = if entry.field { 1 } else { 2 };
        self.stored_fields = self.stored_fields.saturating_sub(fields);
        if entry.output_needed {
            self.need_output_size = self.need_output_size.saturating_sub(1);
        }
        Some(entry)
    }

    pub fn output_and_removal(&mut self, pts: &mut VtDate, incoming: &FrameInfo) -> Vec<VideoPicture> {
        let mut out = Vec::new();
        if incoming.flush {
            while !self.entries.is_empty() {
                let should_drop = incoming.no_output_of_prior_pics;
                if !should_drop {
                    if let Some(pic) = self.output_frame(pts, 0) {
                        out.push(pic);
                    }
                }
                self.remove_slot(0);
            }
            return out;
        }

        let limit = self.max_pics.max(1);
        while self.size() >= limit && !self.entries.is_empty() {
            if self.entries[0].output_needed {
                if let Some(pic) = self.output_frame(pts, 0) {
                    out.push(pic);
                }
            }
            self.remove_slot(0);
        }
        out
    }

    pub fn drain(&mut self, pts: &mut VtDate, flush: bool) -> Vec<VideoPicture> {
        let mut out = Vec::new();
        while !self.entries.is_empty() {
            let pic = self.output_frame(pts, 0);
            if !flush {
                if let Some(p) = pic {
                    out.push(p);
                }
            }
            self.remove_slot(0);
        }
        out
    }
}

/// Picture allocation pacer (`struct pic_pacer`) preventing VideoToolbox CVPX OOM.
#[derive(Debug, Clone, Default)]
pub struct PicPacer {
    pub nb_fields_out: u8,
    pub allocated_fields_max: u8,
    pub allocated_fields_next: u8,
    pub queued_fields_for_decode: u8,
}

impl PicPacer {
    pub fn init(&mut self) {
        self.nb_fields_out = 0;
        self.allocated_fields_max = 6;
        self.allocated_fields_next = 0;
        self.queued_fields_for_decode = 0;
    }

    pub fn update_max_buffering(&mut self, max_pics: u8) {
        self.allocated_fields_max = max_pics.saturating_mul(2).saturating_add(4);
    }

    pub fn can_allocate_slot(&self, is_field: bool) -> bool {
        let needed = if is_field { 1 } else { 2 };
        self.nb_fields_out.saturating_add(needed) <= self.allocated_fields_max
    }

    pub fn account_scheduled_decode(&mut self, is_field: bool) {
        let fields = if is_field { 1 } else { 2 };
        self.queued_fields_for_decode = self.queued_fields_for_decode.saturating_add(fields);
    }

    pub fn account_finished_decode(&mut self, is_field: bool) {
        let fields = if is_field { 1 } else { 2 };
        self.queued_fields_for_decode = self.queued_fields_for_decode.saturating_sub(fields);
    }

    pub fn account_allocation(&mut self, is_field: bool) {
        let fields = if is_field { 1 } else { 2 };
        self.nb_fields_out = self.nb_fields_out.saturating_add(fields);
    }

    pub fn account_deallocation(&mut self, is_field: bool) {
        let fields = if is_field { 1 } else { 2 };
        self.nb_fields_out = self.nb_fields_out.saturating_sub(fields);
    }
}

// ---------------------------------------------------------------------------
// Device Capability Profile & Platform Queries
// ---------------------------------------------------------------------------

/// Hardware & OS capability descriptors used by `CodecPrecheck`, `GetBestChroma`,
/// `CodecSupportedH264`, and `InitHEVC` / `InitVP9`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCapabilities {
    pub is_ios: bool,
    pub has_metal_device: bool,
    pub is_arm64: bool,
    pub supports_advanced_levels: bool,
    pub hw_supported_codecs: Vec<OsType>,
}

impl Default for DeviceCapabilities {
    fn default() -> Self {
        Self {
            is_ios: false,
            has_metal_device: true,
            is_arm64: true,
            supports_advanced_levels: true,
            hw_supported_codecs: vec![
                K_CM_VIDEO_CODEC_TYPE_H264,
                K_CM_VIDEO_CODEC_TYPE_HEVC,
                K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC,
                K_CM_VIDEO_CODEC_TYPE_VP9,
                K_CM_VIDEO_CODEC_TYPE_AV1,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_HQ,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_LT,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_PROXY,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444,
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444_XQ,
            ],
        }
    }
}

impl DeviceCapabilities {
    pub fn supports_hardware_decode(&self, codec: OsType) -> bool {
        self.hw_supported_codecs.contains(&codec)
    }

    pub fn supports_420_10bit_rendering(&self) -> bool {
        if self.is_ios {
            self.has_metal_device
        } else {
            true
        }
    }

    pub fn supports_advanced_profiles(&self) -> bool {
        self.is_ios && self.is_arm64
    }

    pub fn supports_advanced_levels(&self) -> bool {
        if self.is_ios {
            self.is_arm64 && self.supports_advanced_levels
        } else {
            true
        }
    }
}

// ---------------------------------------------------------------------------
// CoreFoundation-style Dictionaries & ESDS Builder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum CfValue {
    Bool(bool),
    Int32(i32),
    Float32(f32),
    Str(String),
    Data(Vec<u8>),
    Dict(BTreeMap<String, CfValue>),
}

/// Session description dictionary (`CreateSessionDescriptionFormat`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionDescriptionDict {
    pub entries: BTreeMap<String, CfValue>,
}

/// Pixel buffer attributes dictionary (`destinationPixelBufferAttributes`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PixelBufferAttributes {
    pub entries: BTreeMap<String, CfValue>,
}

/// Helper matching `vlc_ureduce`.
pub fn vlc_ureduce(num: u64, den: u64, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    let mut a = num;
    let mut b = den;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let mut rn = num / a;
    let mut rd = den / a;
    if max > 0 && (rn > max || rd > max) {
        let scale = rn.max(rd);
        rn = (rn * max) / scale;
        rd = (rd * max) / scale;
        if rd == 0 {
            rd = 1;
        }
    }
    (rn as u32, rd as u32)
}

/// Port of `bo_add_mp4_tag_descr`.
pub fn bo_add_mp4_tag_descr(out: &mut Vec<u8>, tag: u8, size: u32) {
    out.push(tag);
    for i in (1..=3).rev() {
        out.push((((size >> (7 * i)) & 0x7F) as u8) | 0x80);
    }
    out.push((size & 0x7F) as u8);
}

/// Port of `ESDSExtradataInfoCreate`.
pub fn esds_extradata_info_create(buf: &[u8]) -> BTreeMap<String, CfValue> {
    let i_buf_size = buf.len() as u32;
    let full_size = 3 + 5 + 13 + 5 + i_buf_size + 3;
    let config_size = 13 + 5 + i_buf_size;

    let mut bo = Vec::with_capacity(32 + buf.len());
    bo.push(0); // Version
    bo.extend_from_slice(&[0, 0, 0]); // Flags

    // Elementary stream description tag
    bo_add_mp4_tag_descr(&mut bo, 0x03, full_size);
    bo.extend_from_slice(&0u16.to_be_bytes()); // esid
    bo.push(0); // stream priority (0-3)

    // Decoder configuration description tag
    bo_add_mp4_tag_descr(&mut bo, 0x04, config_size);
    bo.push(32); // object type identification (32 == MPEG4)
    bo.push(0x11); // stream type
    bo.extend_from_slice(&[0, 0, 0]); // buffer size
    bo.extend_from_slice(&0u32.to_be_bytes()); // max bitrate
    bo.extend_from_slice(&0u32.to_be_bytes()); // avg bitrate

    // Decoder specific description tag
    bo_add_mp4_tag_descr(&mut bo, 0x05, i_buf_size);
    bo.extend_from_slice(buf);

    // Sync layer configuration description tag
    bo.push(0x06);
    bo.push(0x01);
    bo.push(0x02); // no SL

    extradata_info_create("esds", &bo)
}

/// Port of `ExtradataInfoCreate`.
pub fn extradata_info_create(name: &str, data: &[u8]) -> BTreeMap<String, CfValue> {
    let mut dict = BTreeMap::new();
    dict.insert(name.to_string(), CfValue::Data(data.to_vec()));
    dict
}

/// Port of `GetBestChroma`.
pub fn get_best_chroma(
    caps: &DeviceCapabilities,
    chroma_format: u8,
    depth_luma: u8,
    depth_chroma: u8,
) -> OsType {
    if chroma_format == 1 {
        // YUV 4:2:0
        if depth_luma == 8 && depth_chroma == 8 {
            return K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE;
        }
        if depth_luma == 10 && depth_chroma == 10 {
            if caps.supports_hardware_decode(K_CM_VIDEO_CODEC_TYPE_HEVC)
                && caps.supports_420_10bit_rendering()
            {
                return K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE;
            }
            return K_CV_PIXEL_FORMAT_TYPE_32_BGRA;
        }
        if depth_luma > 10 && depth_chroma > 10 {
            return K_CV_PIXEL_FORMAT_TYPE_32_BGRA;
        }
    }
    0
}

// ---------------------------------------------------------------------------
// Codec-Specific Contexts & Parsing Helpers
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
pub struct HxxxHelperState {
    pub nal_length_size: u8,
    pub chroma_format: u8,
    pub depth_luma: u8,
    pub depth_chroma: u8,
    pub profile: u8,
    pub level: u8,
    pub has_config: bool,
    pub has_new_config: bool,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub offset_x: u32,
    pub offset_y: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub field_rate_num: u32,
    pub field_rate_den: u32,
    pub max_num_reorder: u8,
    pub max_latency_pics: u8,
    pub max_pics_buffering: u8,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
    pub extradata: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct VtH264Context {
    pub hh: HxxxHelperState,
    pub prev_poc_msb: i32,
    pub prev_poc_lsb: i32,
    pub extra_has_config: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VtHevcContext {
    pub hh: HxxxHelperState,
    pub poc_tid0: i32,
    pub extra_has_config: bool,
    pub is_dovi: bool,
}

#[derive(Debug, Clone)]
pub struct VtMpeg4Context {
    pub profile: i32,
    pub late_start: bool,
}

impl Default for VtMpeg4Context {
    fn default() -> Self {
        Self {
            profile: -1,
            late_start: true,
        }
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct Vp9UncompressedHeader {
    pub frame_type: u8, // 0 = keyframe, 1 = non-keyframe
    pub intra_only: bool,
    pub show_frame: bool,
    pub bit_depth: u8,
    pub profile: u8,
    pub frame_width_minus1: u32,
    pub frame_height_minus1: u32,
    pub render_width_minus1: u32,
    pub render_height_minus1: u32,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

pub const VP9_DECODER_CONFIG_SIZE: usize = 12;

#[derive(Debug, Clone, Default)]
pub struct VtVp9Context {
    pub vp9_header: Vp9UncompressedHeader,
    pub repacker_buffer: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct Av1SequenceHeader {
    pub profile: i32,
    pub level: i32,
    pub tier: i32,
    pub chroma_codec: VlcFourcc,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

#[derive(Debug, Clone, Default)]
pub struct VtAv1Context {
    pub seq: Option<Av1SequenceHeader>,
    pub cc_buffer: Vec<u8>,
    pub cc_608_channels: u32,
    pub cc_708_channels: u64,
    pub cc_reorder: bool,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ProResInterlaceMode {
    #[default]
    Progressive = 0,
    InterlacedTff = 1,
    InterlacedBff = 2,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ProResChromaFormat {
    #[default]
    Chroma422 = 2,
    Chroma444 = 3,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq, Default)]
pub struct ProResFrameHeader {
    pub width: u32,
    pub height: u32,
    pub chroma_format: ProResChromaFormat,
    pub interlace_mode: ProResInterlaceMode,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

/// Parse a ProRes frame header (`icpf` container + frame header) from `data`.
pub fn parse_prores_frame_header(data: &[u8]) -> Option<ProResFrameHeader> {
    if data.len() < 28 {
        return None;
    }
    // Check `icpf` atom at offset 4..8
    if &data[4..8] != b"icpf" {
        return None;
    }
    let header_size = u16::from_be_bytes([data[8], data[9]]) as usize;
    if header_size < 20 || data.len() < 8 + header_size {
        return None;
    }
    let payload = &data[8..];
    let width = u16::from_be_bytes([payload[8], payload[9]]) as u32;
    let height = u16::from_be_bytes([payload[10], payload[11]]) as u32;
    if width == 0 || height == 0 {
        return None;
    }
    let flags = payload[12];
    let chroma_bits = (flags >> 6) & 0x03;
    let chroma_format = if chroma_bits == 3 {
        ProResChromaFormat::Chroma444
    } else {
        ProResChromaFormat::Chroma422
    };
    let interlace_bits = (flags >> 2) & 0x03;
    let interlace_mode = match interlace_bits {
        1 => ProResInterlaceMode::InterlacedTff,
        2 => ProResInterlaceMode::InterlacedBff,
        _ => ProResInterlaceMode::Progressive,
    };
    let primaries_code = payload[14];
    let transfer_code = payload[15];
    let matrix_code = payload[16];
    let primaries = match primaries_code {
        1 => ColorPrimaries::Bt709,
        5 => ColorPrimaries::Bt601_625,
        6 => ColorPrimaries::Bt601_525,
        9 => ColorPrimaries::Bt2020,
        11 | 12 => ColorPrimaries::DciP3,
        _ => ColorPrimaries::Undef,
    };
    let transfer = match transfer_code {
        1 | 6 => TransferFunc::Bt709,
        8 => TransferFunc::Linear,
        13 => TransferFunc::Srgb,
        16 => TransferFunc::SmpteSt2084,
        18 => TransferFunc::Hlg,
        _ => TransferFunc::Undef,
    };
    let space = match matrix_code {
        1 => ColorSpace::Bt709,
        5 | 6 => ColorSpace::Bt601,
        9 => ColorSpace::Bt2020,
        _ => ColorSpace::Undef,
    };
    Some(ProResFrameHeader {
        width,
        height,
        chroma_format,
        interlace_mode,
        primaries,
        transfer,
        space,
        color_range: ColorRange::Limited,
    })
}

/// Active codec backend state stored inside `DecoderSys`.
#[derive(Debug, Clone)]
pub enum CodecContext {
    H264(VtH264Context),
    Hevc(VtHevcContext),
    Mpeg4(VtMpeg4Context),
    Vp9(VtVp9Context),
    Av1(VtAv1Context),
    ProRes(ProResFrameHeader),
    None,
}

// ---------------------------------------------------------------------------
// VideoToolbox Session Abstraction (Pure-Rust Safe Backend Trait)
// ---------------------------------------------------------------------------

/// Decoded output descriptor returned by a VideoToolbox backend implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VtDecodedBuffer {
    pub pts: VlcTick,
    pub pixel_format: OsType,
    pub planar: bool,
    pub data_size: usize,
    pub chroma_location: ChromaLocation,
    pub dropped: bool,
}

/// Safe abstraction over Apple VideoToolbox `VTDecompressionSession` operations.
pub trait VideoToolboxSessionOps {
    fn create_session(
        &mut self,
        codec: OsType,
        width: u32,
        height: u32,
        decoder_cfg: &SessionDescriptionDict,
        pixel_attrs: &PixelBufferAttributes,
    ) -> OsStatus;

    fn can_accept_format_description(
        &self,
        codec: OsType,
        width: u32,
        height: u32,
        decoder_cfg: &SessionDescriptionDict,
    ) -> bool;

    fn decode_frame(
        &mut self,
        sample_data: &[u8],
        pts: VlcTick,
        dts: VlcTick,
        flags: u32,
        frame_info: FrameInfo,
    ) -> (OsStatus, Option<(u32, VtDecodedBuffer, FrameInfo)>);

    fn wait_for_asynchronous_frames(&mut self);
    fn invalidate_session(&mut self);
}

/// Deterministic pure-Rust loopback backend for testing and headless simulation.
#[derive(Debug, Clone, Default)]
pub struct LoopbackVtBackend {
    pub active: bool,
    pub codec: OsType,
    pub width: u32,
    pub height: u32,
    pub requested_cvpx: OsType,
    pub force_status: Option<OsStatus>,
    pub dropped_next: bool,
    pub accept_format_changes: bool,
}

impl LoopbackVtBackend {
    pub fn new() -> Self {
        Self {
            accept_format_changes: false,
            ..Default::default()
        }
    }
}

impl VideoToolboxSessionOps for LoopbackVtBackend {
    fn create_session(
        &mut self,
        codec: OsType,
        width: u32,
        height: u32,
        _decoder_cfg: &SessionDescriptionDict,
        pixel_attrs: &PixelBufferAttributes,
    ) -> OsStatus {
        if let Some(err) = self.force_status {
            return err;
        }
        self.active = true;
        self.codec = codec;
        self.width = width;
        self.height = height;
        self.requested_cvpx = match pixel_attrs.entries.get("PixelFormatType") {
            Some(CfValue::Int32(v)) => *v as OsType,
            _ => K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE,
        };
        NO_ERR
    }

    fn can_accept_format_description(
        &self,
        codec: OsType,
        width: u32,
        height: u32,
        _decoder_cfg: &SessionDescriptionDict,
    ) -> bool {
        self.active && self.accept_format_changes && self.codec == codec && self.width == width && self.height == height
    }

    fn decode_frame(
        &mut self,
        sample_data: &[u8],
        pts: VlcTick,
        _dts: VlcTick,
        _flags: u32,
        frame_info: FrameInfo,
    ) -> (OsStatus, Option<(u32, VtDecodedBuffer, FrameInfo)>) {
        if let Some(err) = self.force_status {
            return (err, None);
        }
        if !self.active {
            return (K_VT_INVALID_SESSION_ERR, None);
        }
        let pixfmt = if self.requested_cvpx == 0 {
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
        } else {
            self.requested_cvpx
        };
        let planar = !matches!(
            pixfmt,
            K_CV_PIXEL_FORMAT_TYPE_32_BGRA
                | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8
                | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_YUV2
        );
        let info_flags = if self.dropped_next {
            self.dropped_next = false;
            K_VT_DECODE_INFO_FRAME_DROPPED
        } else {
            0
        };
        let buf = VtDecodedBuffer {
            pts,
            pixel_format: pixfmt,
            planar,
            data_size: sample_data.len().max(1),
            chroma_location: ChromaLocation::Left,
            dropped: (info_flags & K_VT_DECODE_INFO_FRAME_DROPPED) != 0,
        };
        (NO_ERR, Some((info_flags, buf, frame_info)))
    }

    fn wait_for_asynchronous_frames(&mut self) {}

    fn invalidate_session(&mut self) {
        self.active = false;
    }
}

// ---------------------------------------------------------------------------
// Decoder Core State (`decoder_sys_t`) & VideoToolboxDecoder
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct DecoderSharedState {
    pub discard_decoder_output: bool,
    pub dpb: DpbState,
    pub format_propagated: bool,
    pub vtsession_status: VtSessionStatus,
    pub cvpx_format: OsType,
    pub cvpx_format_forced: bool,
    pub cvpx_format_fallback: bool,
    pub pts: VtDate,
}

impl Default for DecoderSharedState {
    fn default() -> Self {
        Self {
            discard_decoder_output: false,
            dpb: DpbState::new(),
            format_propagated: false,
            vtsession_status: VtSessionStatus::Ok,
            cvpx_format: 0,
            cvpx_format_forced: false,
            cvpx_format_fallback: false,
            pts: VtDate::default(),
        }
    }
}

/// Complete pure-Rust state & operations for `modules/codec/videotoolbox/decoder.c`.
pub struct VideoToolboxDecoder<B: VideoToolboxSessionOps> {
    pub fmt_in: EsFormat,
    pub fmt_out_codec: VlcFourcc,
    pub fmt_out_video: VideoFormat,
    pub codec: OsType,
    pub codec_ctx: CodecContext,
    pub sync_state: BitstreamSyncState,
    pub start_sync_state: BitstreamSyncState,
    pub decoder_state: DecoderState,
    pub session_active: bool,
    pub has_video_format_description: bool,
    pub shared: Arc<Mutex<DecoderSharedState>>,
    pub pacer: PicPacer,
    pub caps: DeviceCapabilities,
    pub hw_decoder_only: bool,
    pub videotoolbox_failed: bool,
    pub vout_accepts_output: bool,
    pub output_queue: VecDeque<VideoPicture>,
    pub cc_queue: VecDeque<VlcFrame>,
    pub logs: Vec<String>,
    pub backend: B,
}

impl<B: VideoToolboxSessionOps> VideoToolboxDecoder<B> {
    /// Port of `CodecPrecheck`.
    pub fn codec_precheck(
        fmt_in: &EsFormat,
        caps: &DeviceCapabilities,
        hw_decoder_only: bool,
    ) -> Option<OsType> {
        match fmt_in.codec {
            c if c == VLC_CODEC_H264 => Some(K_CM_VIDEO_CODEC_TYPE_H264),
            c if c == VLC_CODEC_HEVC => {
                if hw_decoder_only && !caps.supports_hardware_decode(K_CM_VIDEO_CODEC_TYPE_HEVC) {
                    return None;
                }
                if fmt_in.video.dovi.profile == 5
                    && fmt_in.video.dovi.rpu_present
                    && caps.supports_hardware_decode(K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC)
                {
                    return Some(K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC);
                }
                Some(K_CM_VIDEO_CODEC_TYPE_HEVC)
            }
            c if c == VLC_CODEC_MP4V => Some(K_CM_VIDEO_CODEC_TYPE_MPEG4_VIDEO),
            c if c == VLC_CODEC_VP9 => Some(K_CM_VIDEO_CODEC_TYPE_VP9),
            c if c == VLC_CODEC_AV1 => {
                if !caps.supports_hardware_decode(K_CM_VIDEO_CODEC_TYPE_AV1) {
                    return None;
                }
                Some(K_CM_VIDEO_CODEC_TYPE_AV1)
            }
            c if c == VLC_CODEC_PRORES => {
                let codec = match fmt_in.original_fourcc.to_bytes() {
                    [b'a', b'p', b'4', b'c'] | [b'a', b'p', b'4', b'h'] => {
                        K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444
                    }
                    [b'a', b'p', b'4', b'x'] => K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444_XQ,
                    [b'a', b'p', b'c', b'h'] => K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_HQ,
                    [b'a', b'p', b'c', b's'] => K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_LT,
                    [b'a', b'p', b'c', b'o'] => K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_PROXY,
                    _ => K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422,
                };
                if hw_decoder_only && !caps.supports_hardware_decode(codec) {
                    return None;
                }
                Some(codec)
            }
            c if c == VLC_CODEC_H263 && !caps.is_ios => Some(K_CM_VIDEO_CODEC_TYPE_H263),
            c if c == VLC_CODEC_DV && !caps.is_ios => match fmt_in.original_fourcc.to_bytes() {
                [b'd', b'v', b'c', b' '] | [b'd', b'v', b' ', b' '] => {
                    Some(K_CM_VIDEO_CODEC_TYPE_DVCNTSC)
                }
                [b'd', b'v', b's', b'd']
                | [b'd', b'v', b'c', b'p']
                | [b'D', b'V', b'S', b'D'] => Some(K_CM_VIDEO_CODEC_TYPE_DVCPAL),
                _ => None,
            },
            _ => None,
        }
    }

    /// Port of `OpenDecoder`.
    pub fn open(
        fmt_in: EsFormat,
        caps: DeviceCapabilities,
        hw_decoder_only: bool,
        cvpx_chroma_option: &str,
        backend: B,
    ) -> VlcResult<Self> {
        let codec = Self::codec_precheck(&fmt_in, &caps, hw_decoder_only).ok_or_else(|| {
            VlcError::Unsupported(format!("unsupported codec {}", fmt_in.codec))
        })?;

        let parsed_chroma = parse_cvpx_chroma_option(cvpx_chroma_option)?;

        let mut shared = DecoderSharedState::default();
        shared.dpb.max_pics = 4;
        shared.dpb.fields_per_buffer = 1;
        shared.pts.init(fmt_in.video.frame_rate, fmt_in.video.frame_rate_base);

        if let Some(ch) = parsed_chroma {
            shared.cvpx_format = ch;
            shared.cvpx_format_forced = true;
        }

        let mut fmt_out_video = fmt_in.video.clone();
        fmt_out_video.dovi = DoviMetadata::default();
        if fmt_out_video.sar_num == 0 || fmt_out_video.sar_den == 0 {
            fmt_out_video.sar_num = 1;
            fmt_out_video.sar_den = 1;
        }

        let mut pacer = PicPacer::default();
        pacer.init();

        let (codec_ctx, start_sync_state, strict_reorder, poc_based, fields_per_buffer) =
            match codec {
                K_CM_VIDEO_CODEC_TYPE_H264 => {
                    let mut hh = HxxxHelperState {
                        nal_length_size: 4,
                        chroma_format: 1,
                        depth_luma: 8,
                        depth_chroma: 8,
                        profile: PROFILE_H264_HIGH,
                        level: 40,
                        has_config: !fmt_in.extra.is_empty(),
                        extradata: fmt_in.extra.clone(),
                        width: fmt_in.video.width,
                        height: fmt_in.video.height,
                        visible_width: fmt_in.video.visible_width,
                        visible_height: fmt_in.video.visible_height,
                        sar_num: fmt_in.video.sar_num,
                        sar_den: fmt_in.video.sar_den,
                        ..Default::default()
                    };
                    if fmt_in.video.width > 0 {
                        hh.has_config = true;
                    }
                    let extra_has_config = hh.has_config;
                    (
                        CodecContext::H264(VtH264Context {
                            hh,
                            prev_poc_msb: 0,
                            prev_poc_lsb: 0,
                            extra_has_config,
                        }),
                        BitstreamSyncState::WaitingRap,
                        false,
                        true,
                        2,
                    )
                }
                K_CM_VIDEO_CODEC_TYPE_HEVC | K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC => {
                    let has_extra = !fmt_in.extra.is_empty();
                    let fmt = &fmt_in.video;
                    let is_dovi = codec == K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC
                        || (fmt.dovi.profile == 8
                            && fmt.dovi.rpu_present
                            && (fmt.dovi.bl_signal_compatibility_id == 1
                                || fmt.dovi.bl_signal_compatibility_id == 4)
                            && caps.supports_hardware_decode(
                                K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC,
                            ));
                    let hh = HxxxHelperState {
                        nal_length_size: 4,
                        chroma_format: 1,
                        depth_luma: 8,
                        depth_chroma: 8,
                        has_config: has_extra,
                        extradata: fmt_in.extra.clone(),
                        width: fmt_in.video.width,
                        height: fmt_in.video.height,
                        visible_width: fmt_in.video.visible_width,
                        visible_height: fmt_in.video.visible_height,
                        sar_num: fmt_in.video.sar_num,
                        sar_den: fmt_in.video.sar_den,
                        ..Default::default()
                    };
                    (
                        CodecContext::Hevc(VtHevcContext {
                            hh,
                            poc_tid0: 0,
                            extra_has_config: has_extra,
                            is_dovi,
                        }),
                        BitstreamSyncState::WaitingRap,
                        true,
                        true,
                        1,
                    )
                }
                K_CM_VIDEO_CODEC_TYPE_VP9 => {
                    if !caps.supports_hardware_decode(K_CM_VIDEO_CODEC_TYPE_VP9) {
                        return Err(VlcError::Unsupported(
                            "VP9 hardware decode not supported".to_string(),
                        ));
                    }
                    (
                        CodecContext::Vp9(VtVp9Context::default()),
                        BitstreamSyncState::WaitingRap,
                        true,
                        false,
                        1,
                    )
                }
                K_CM_VIDEO_CODEC_TYPE_MPEG4_VIDEO => {
                    let profile = fmt_in.profile;
                    (
                        CodecContext::Mpeg4(VtMpeg4Context {
                            profile,
                            late_start: profile == -1,
                        }),
                        BitstreamSyncState::WaitingRap,
                        false,
                        false,
                        1,
                    )
                }
                K_CM_VIDEO_CODEC_TYPE_AV1 => (
                    CodecContext::Av1(VtAv1Context::default()),
                    BitstreamSyncState::WaitingRap,
                    true,
                    false,
                    1,
                ),
                K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_PROXY
                | K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_LT
                | K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422
                | K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_HQ
                | K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444
                | K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_4444_XQ => (
                    CodecContext::ProRes(ProResFrameHeader::default()),
                    BitstreamSyncState::Synced,
                    true,
                    false,
                    1,
                ),
                _ => (
                    CodecContext::None,
                    BitstreamSyncState::WaitingRap,
                    false,
                    false,
                    1,
                ),
            };

        shared.dpb.strict_reorder = strict_reorder;
        shared.dpb.poc_based_reorder = poc_based;
        shared.dpb.fields_per_buffer = fields_per_buffer;

        let mut dec = Self {
            fmt_in,
            fmt_out_codec: VlcFourcc::default(),
            fmt_out_video,
            codec,
            codec_ctx,
            sync_state: start_sync_state,
            start_sync_state,
            decoder_state: DecoderState::WaitingRap,
            session_active: false,
            has_video_format_description: false,
            shared: Arc::new(Mutex::new(shared)),
            pacer,
            caps,
            hw_decoder_only,
            videotoolbox_failed: false,
            vout_accepts_output: true,
            output_queue: VecDeque::new(),
            cc_queue: VecDeque::new(),
            logs: Vec::new(),
            backend,
        };

        if !dec.codec_supported() {
            return Err(VlcError::Unsupported(
                "codec profile/level not supported on this device".to_string(),
            ));
        }

        dec.start_videotoolbox()?;
        if let Ok(mut guard) = dec.shared.lock() {
            guard.pts.set(VLC_TICK_INVALID);
        }
        Ok(dec)
    }

    /// Port of `HandleVTStatus`.
    pub fn handle_vt_status(
        status: OsStatus,
        out_status: Option<&mut VtSessionStatus>,
        logs: &mut Vec<String>,
    ) -> VlcResult<()> {
        if status == NO_ERR {
            return Ok(());
        }

        let name = match status {
            K_VT_PROPERTY_NOT_SUPPORTED_ERR => "kVTPropertyNotSupportedErr",
            K_VT_PROPERTY_READ_ONLY_ERR => "kVTPropertyReadOnlyErr",
            K_VT_PARAMETER_ERR => "kVTParameterErr",
            K_VT_INVALID_SESSION_ERR => "kVTInvalidSessionErr",
            K_VT_ALLOCATION_FAILED_ERR => "kVTAllocationFailedErr",
            K_VT_PIXEL_TRANSFER_NOT_SUPPORTED_ERR => "kVTPixelTransferNotSupportedErr",
            K_VT_COULD_NOT_FIND_VIDEO_DECODER_ERR => "kVTCouldNotFindVideoDecoderErr",
            K_VT_COULD_NOT_CREATE_INSTANCE_ERR => "kVTCouldNotCreateInstanceErr",
            K_VT_COULD_NOT_FIND_VIDEO_ENCODER_ERR => "kVTCouldNotFindVideoEncoderErr",
            K_VT_VIDEO_DECODER_BAD_DATA_ERR => "kVTVideoDecoderBadDataErr",
            K_VT_VIDEO_DECODER_UNSUPPORTED_DATA_FORMAT_ERR => {
                "kVTVideoDecoderUnsupportedDataFormatErr"
            }
            K_VT_VIDEO_DECODER_MALFUNCTION_ERR => "kVTVideoDecoderMalfunctionErr",
            K_VT_VIDEO_ENCODER_MALFUNCTION_ERR => "kVTVideoEncoderMalfunctionErr",
            K_VT_VIDEO_DECODER_NOT_AVAILABLE_NOW_ERR => "kVTVideoDecoderNotAvailableNowErr",
            K_VT_IMAGE_ROTATION_NOT_SUPPORTED_ERR => "kVTImageRotationNotSupportedErr",
            K_VT_VIDEO_ENCODER_NOT_AVAILABLE_NOW_ERR => "kVTVideoEncoderNotAvailableNowErr",
            K_VT_FORMAT_DESCRIPTION_CHANGE_NOT_SUPPORTED_ERR => {
                "kVTFormatDescriptionChangeNotSupportedErr"
            }
            K_VT_INSUFFICIENT_SOURCE_COLOR_DATA_ERR => "kVTInsufficientSourceColorDataErr",
            K_VT_COULD_NOT_CREATE_COLOR_CORRECTION_DATA_ERR => {
                "kVTCouldNotCreateColorCorrectionDataErr"
            }
            K_VT_COLOR_SYNC_TRANSFORM_CONVERT_FAILED_ERR => {
                "kVTColorSyncTransformConvertFailedErr"
            }
            K_VT_VIDEO_DECODER_AUTHORIZATION_ERR => "kVTVideoDecoderAuthorizationErr",
            K_VT_VIDEO_ENCODER_AUTHORIZATION_ERR => "kVTVideoEncoderAuthorizationErr",
            K_VT_COLOR_CORRECTION_PIXEL_TRANSFER_FAILED_ERR => {
                "kVTColorCorrectionPixelTransferFailedErr"
            }
            K_VT_MULTI_PASS_STORAGE_IDENTIFIER_MISMATCH_ERR => {
                "kVTMultiPassStorageIdentifierMismatchErr"
            }
            K_VT_MULTI_PASS_STORAGE_INVALID_ERR => "kVTMultiPassStorageInvalidErr",
            K_VT_FRAME_SILO_INVALID_TIME_STAMP_ERR => "kVTFrameSiloInvalidTimeStampErr",
            K_VT_FRAME_SILO_INVALID_TIME_RANGE_ERR => "kVTFrameSiloInvalidTimeRangeErr",
            K_VT_COULD_NOT_FIND_TEMPORAL_FILTER_ERR => "kVTCouldNotFindTemporalFilterErr",
            K_VT_PIXEL_TRANSFER_NOT_PERMITTED_ERR => "kVTPixelTransferNotPermittedErr",
            K_VT_COLOR_CORRECTION_IMAGE_ROTATION_FAILED_ERR => {
                "kVTColorCorrectionImageRotationFailedErr"
            }
            K_VT_VIDEO_DECODER_REFERENCE_MISSING_ERR => "kVTVideoDecoderReferenceMissingErr",
            LEGACY_CODEC_ERR => "codecErr",
            LEGACY_NO_CODEC_ERR => "noCodecErr",
            LEGACY_CODEC_BAD_DATA_ERR => "codecBadDataErr",
            LEGACY_CODEC_EXTENSION_NOT_FOUND_ERR => "codecExtensionNotFoundErr",
            LEGACY_CODEC_OPEN_ERR => "codecOpenErr",
            _ => {
                logs.push(format!("unknown vt session error ({status})"));
                ""
            }
        };
        if !name.is_empty() {
            logs.push(format!("vt session error: '{name}'"));
        }

        if let Some(vt_status) = out_status {
            *vt_status = match status {
                K_VT_PIXEL_TRANSFER_NOT_SUPPORTED_ERR | K_VT_PIXEL_TRANSFER_NOT_PERMITTED_ERR => {
                    VtSessionStatus::RestartChroma
                }
                LEGACY_CODEC_ERR
                | K_VT_VIDEO_DECODER_MALFUNCTION_ERR
                | K_VT_INVALID_SESSION_ERR
                | K_VT_VIDEO_DECODER_BAD_DATA_ERR
                | LEGACY_CODEC_BAD_DATA_ERR => VtSessionStatus::Restart,
                K_VT_VIDEO_DECODER_REFERENCE_MISSING_ERR => VtSessionStatus::Ok,
                _ => VtSessionStatus::Abort,
            };
        }

        Err(VlcError::Generic(format!("VideoToolbox OSStatus {status}")))
    }

    /// Port of `CodecSupported*` callbacks.
    pub fn codec_supported(&mut self) -> bool {
        match &self.codec_ctx {
            CodecContext::H264(ctx) => {
                if !ctx.hh.has_config {
                    return true;
                }
                match ctx.hh.profile {
                    PROFILE_H264_BASELINE | PROFILE_H264_MAIN | PROFILE_H264_HIGH => {}
                    PROFILE_H264_HIGH_10 => {
                        if !self.caps.supports_advanced_profiles() {
                            self.logs
                                .push("current device doesn't support H264 10bits".to_string());
                            return false;
                        }
                    }
                    other => {
                        self.logs.push(format!("unknown H264 profile {other:x}"));
                        return false;
                    }
                }
                if ctx.hh.level > 52
                    || (ctx.hh.level > 42 && !self.caps.supports_advanced_levels())
                {
                    self.logs.push(format!(
                        "current device doesn't support this H264 level: {:x}",
                        ctx.hh.level
                    ));
                    return false;
                }
                if let Ok(mut shared) = self.shared.lock() {
                    if shared.cvpx_format == 0 && !shared.cvpx_format_forced {
                        shared.cvpx_format = get_best_chroma(
                            &self.caps,
                            ctx.hh.chroma_format,
                            ctx.hh.depth_luma,
                            ctx.hh.depth_chroma,
                        );
                    }
                }
                true
            }
            CodecContext::Hevc(ctx) => {
                if let Ok(mut shared) = self.shared.lock() {
                    if shared.cvpx_format == 0 && !shared.cvpx_format_forced {
                        shared.cvpx_format = get_best_chroma(
                            &self.caps,
                            ctx.hh.chroma_format,
                            ctx.hh.depth_luma,
                            ctx.hh.depth_chroma,
                        );
                    }
                }
                true
            }
            CodecContext::Mpeg4(ctx) => ctx.late_start || ctx.profile == PROFILE_MPEG4_SIMPLE,
            CodecContext::Vp9(_) => self.fmt_in.profile == 0 || self.fmt_in.profile == 2,
            CodecContext::Av1(ctx) => {
                if self.fmt_in.extra.len() <= 4 {
                    return false;
                }
                match &ctx.seq {
                    Some(seq) => seq.profile == 0 && seq.level <= 16,
                    None => false,
                }
            }
            CodecContext::ProRes(_) | CodecContext::None => true,
        }
    }

    fn late_start(&self) -> bool {
        match &self.codec_ctx {
            CodecContext::H264(ctx) => !ctx.hh.has_config,
            CodecContext::Hevc(ctx) => !ctx.extra_has_config && !ctx.hh.has_config,
            CodecContext::Mpeg4(ctx) => ctx.late_start,
            CodecContext::Vp9(ctx) => {
                self.fmt_in.extra.is_empty() && ctx.vp9_header.bit_depth == 0
            }
            CodecContext::ProRes(hdr) => hdr.width == 0,
            CodecContext::Av1(_) | CodecContext::None => false,
        }
    }

    /// Port of `ConfigureVout` and codec-specific `ConfigureVout*`.
    pub fn configure_vout(&mut self) -> VlcResult<()> {
        self.fmt_out_codec = VlcFourcc::default();

        match &self.codec_ctx {
            CodecContext::H264(ctx) => {
                Self::configure_vout_hxxx(
                    &self.fmt_in,
                    &mut self.fmt_out_video,
                    &ctx.hh,
                    ctx.extra_has_config,
                )?;
            }
            CodecContext::Hevc(ctx) => {
                Self::configure_vout_hxxx(
                    &self.fmt_in,
                    &mut self.fmt_out_video,
                    &ctx.hh,
                    ctx.extra_has_config,
                )?;
                if ctx.is_dovi {
                    self.fmt_out_video.dovi = self.fmt_in.video.dovi;
                }
                if self.codec == K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC {
                    self.fmt_out_video.primaries = ColorPrimaries::Bt2020;
                    self.fmt_out_video.transfer = TransferFunc::SmpteSt2084;
                    self.fmt_out_video.space = ColorSpace::Bt2020;
                }
            }
            CodecContext::Vp9(ctx) => {
                let h = &ctx.vp9_header;
                if self.fmt_in.video.primaries == ColorPrimaries::Undef {
                    self.fmt_out_video.primaries = h.primaries;
                    self.fmt_out_video.transfer = h.transfer;
                    self.fmt_out_video.space = h.space;
                    self.fmt_out_video.color_range = h.color_range;
                }
                if self.fmt_in.video.visible_width == 0 || self.fmt_in.video.visible_height == 0 {
                    self.fmt_out_video.visible_width = h.frame_width_minus1 + 1;
                    self.fmt_out_video.visible_height = h.frame_height_minus1 + 1;
                }
                if self.fmt_in.video.sar_num == 0 || self.fmt_in.video.sar_den == 0 {
                    let (sn, sd) = vlc_ureduce(
                        u64::from(h.render_width_minus1 + 1) * u64::from(h.frame_height_minus1 + 1),
                        u64::from(h.render_height_minus1 + 1) * u64::from(h.frame_width_minus1 + 1),
                        0,
                    );
                    self.fmt_out_video.sar_num = sn;
                    self.fmt_out_video.sar_den = sd;
                }
            }
            CodecContext::Av1(ctx) => {
                if let Some(seq) = &ctx.seq {
                    if self.fmt_in.video.primaries == ColorPrimaries::Undef {
                        self.fmt_out_video.primaries = seq.primaries;
                        self.fmt_out_video.transfer = seq.transfer;
                        self.fmt_out_video.space = seq.space;
                        self.fmt_out_video.color_range = seq.color_range;
                    }
                    if let Ok(mut shared) = self.shared.lock() {
                        if shared.cvpx_format == 0 && !shared.cvpx_format_forced {
                            if seq.chroma_codec == VLC_CODEC_I420 {
                                shared.cvpx_format = get_best_chroma(&self.caps, 1, 8, 8);
                            } else if seq.chroma_codec == VLC_CODEC_I420_10L {
                                shared.cvpx_format = get_best_chroma(&self.caps, 1, 10, 10);
                            }
                        }
                    }
                }
            }
            CodecContext::ProRes(hdr) => {
                let in_fmt = &self.fmt_in.video;
                if in_fmt.primaries == ColorPrimaries::Undef {
                    self.fmt_out_video.primaries = hdr.primaries;
                }
                if in_fmt.transfer == TransferFunc::Undef {
                    self.fmt_out_video.transfer = hdr.transfer;
                }
                if in_fmt.space == ColorSpace::Undef {
                    self.fmt_out_video.space = hdr.space;
                }
                if in_fmt.color_range == ColorRange::Undef {
                    self.fmt_out_video.color_range = hdr.color_range;
                }
                if in_fmt.visible_width == 0 || in_fmt.visible_height == 0 {
                    self.fmt_out_video.visible_width = hdr.width;
                    self.fmt_out_video.width = hdr.width;
                    self.fmt_out_video.visible_height = hdr.height;
                    self.fmt_out_video.height = hdr.height;
                }
                if let Ok(mut shared) = self.shared.lock() {
                    if !shared.cvpx_format_forced {
                        shared.cvpx_format = if hdr.chroma_format == ProResChromaFormat::Chroma444
                        {
                            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
                        } else {
                            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
                        };
                    }
                }
            }
            CodecContext::Mpeg4(_) | CodecContext::None => {}
        }

        if self.fmt_out_video.visible_width == 0 || self.fmt_out_video.visible_height == 0 {
            self.fmt_out_video.visible_width = self.fmt_out_video.width;
            self.fmt_out_video.visible_height = self.fmt_out_video.height;
        }
        self.fmt_out_video.width = self.fmt_out_video.x_offset + self.fmt_out_video.visible_width;
        self.fmt_out_video.height = self.fmt_out_video.y_offset + self.fmt_out_video.visible_height;

        Ok(())
    }

    fn configure_vout_hxxx(
        fmt_in: &EsFormat,
        fmt_out: &mut VideoFormat,
        hh: &HxxxHelperState,
        extra_has_config: bool,
    ) -> VlcResult<()> {
        if fmt_in.video.primaries == ColorPrimaries::Undef && hh.primaries != ColorPrimaries::Undef
        {
            fmt_out.primaries = hh.primaries;
            fmt_out.transfer = hh.transfer;
            fmt_out.space = hh.space;
            fmt_out.color_range = hh.color_range;
        }
        if !extra_has_config
            || fmt_in.video.visible_width == 0
            || fmt_in.video.visible_height == 0
        {
            if hh.visible_width > 0 && hh.visible_height > 0 {
                fmt_out.x_offset = hh.offset_x;
                fmt_out.y_offset = hh.offset_y;
                fmt_out.visible_width = hh.visible_width;
                fmt_out.visible_height = hh.visible_height;
            } else if fmt_out.visible_width == 0 || fmt_out.visible_height == 0 {
                return Err(VlcError::Generic(
                    "missing picture dimensions for H26x vout configuration".to_string(),
                ));
            }
        }
        if (fmt_in.video.sar_num == 0 || fmt_in.video.sar_den == 0)
            && hh.sar_num > 0
            && hh.sar_den > 0
        {
            fmt_out.sar_num = hh.sar_num;
            fmt_out.sar_den = hh.sar_den;
        }
        Ok(())
    }

    /// Port of `CopyDecoderExtradata*`.
    pub fn copy_decoder_extradata(&self) -> Option<BTreeMap<String, CfValue>> {
        match &self.codec_ctx {
            CodecContext::H264(ctx) => {
                if ctx.extra_has_config && ctx.hh.nal_length_size > 0 && !self.fmt_in.extra.is_empty()
                {
                    Some(extradata_info_create("avcC", &self.fmt_in.extra))
                } else if ctx.hh.has_config && !ctx.hh.extradata.is_empty() {
                    Some(extradata_info_create("avcC", &ctx.hh.extradata))
                } else {
                    None
                }
            }
            CodecContext::Hevc(ctx) => {
                let base = if ctx.extra_has_config
                    && ctx.hh.nal_length_size > 0
                    && !self.fmt_in.extra.is_empty()
                {
                    Some(extradata_info_create("hvcC", &self.fmt_in.extra))
                } else if ctx.hh.has_config && !ctx.hh.extradata.is_empty() {
                    Some(extradata_info_create("hvcC", &ctx.hh.extradata))
                } else {
                    None
                };
                if let (Some(mut atoms), true) = (base, ctx.is_dovi) {
                    let mut dovi_bytes = Vec::with_capacity(4);
                    dovi_bytes.push(self.fmt_in.video.dovi.profile);
                    dovi_bytes.push(u8::from(self.fmt_in.video.dovi.rpu_present));
                    dovi_bytes.push(self.fmt_in.video.dovi.bl_signal_compatibility_id);
                    atoms.insert("dvcC".to_string(), CfValue::Data(dovi_bytes));
                    Some(atoms)
                } else {
                    None
                }
            }
            CodecContext::Mpeg4(_) => {
                if !self.fmt_in.extra.is_empty() {
                    Some(esds_extradata_info_create(&self.fmt_in.extra))
                } else {
                    None
                }
            }
            CodecContext::Vp9(_) => {
                if !self.fmt_in.extra.is_empty() {
                    Some(extradata_info_create("vpcC", &self.fmt_in.extra))
                } else {
                    let dcr = [0u8; VP9_DECODER_CONFIG_SIZE];
                    Some(extradata_info_create("vpcC", &dcr))
                }
            }
            CodecContext::Av1(_) => Some(extradata_info_create("av1C", &self.fmt_in.extra)),
            CodecContext::ProRes(_) | CodecContext::None => None,
        }
    }

    /// Port of `SetDecoderColorProperties` + `CreateSessionDescriptionFormat`.
    pub fn create_session_description_format(
        &mut self,
        sar_num: u32,
        sar_den: u32,
    ) -> SessionDescriptionDict {
        let mut dict = SessionDescriptionDict::default();
        if let Some(extradata) = self.copy_decoder_extradata() {
            dict.entries.insert(
                "SampleDescriptionExtensionAtoms".to_string(),
                CfValue::Dict(extradata),
            );
        }
        dict.entries.insert(
            "ChromaLocationBottomField".to_string(),
            CfValue::Str("Left".to_string()),
        );
        dict.entries.insert(
            "ChromaLocationTopField".to_string(),
            CfValue::Str("Left".to_string()),
        );

        if sar_num > 0 && sar_den > 0 {
            let mut par = BTreeMap::new();
            par.insert("HorizontalSpacing".to_string(), CfValue::Int32(sar_num as i32));
            par.insert("VerticalSpacing".to_string(), CfValue::Int32(sar_den as i32));
            dict.entries
                .insert("PixelAspectRatio".to_string(), CfValue::Dict(par));
        }

        self.fmt_out_video.adjust_color_space();

        let matrix = match self.fmt_out_video.space {
            ColorSpace::Bt601 => Some("ITU_R_601_4"),
            ColorSpace::Bt709 => Some("ITU_R_709_2"),
            ColorSpace::Bt2020 => Some("ITU_R_2020"),
            ColorSpace::Undef => None,
        };
        if let Some(m) = matrix {
            dict.entries
                .insert("YCbCrMatrix".to_string(), CfValue::Str(m.to_string()));
        }

        let primaries = match self.fmt_out_video.primaries {
            ColorPrimaries::Bt601_525 => Some("SMPTE_C"),
            ColorPrimaries::Bt601_625 => Some("EBU_3213"),
            ColorPrimaries::Bt709 => Some("ITU_R_709_2"),
            ColorPrimaries::Bt2020 => Some("ITU_R_2020"),
            ColorPrimaries::DciP3 => Some("P3_D65"),
            ColorPrimaries::Undef => None,
        };
        if let Some(p) = primaries {
            dict.entries
                .insert("ColorPrimaries".to_string(), CfValue::Str(p.to_string()));
        }

        let transfer = match self.fmt_out_video.transfer {
            TransferFunc::Linear => Some("Linear"),
            TransferFunc::Srgb | TransferFunc::Bt709 => Some("ITU_R_709_2"),
            TransferFunc::SmpteSt2084 => Some("SMPTE_ST_2084_PQ"),
            TransferFunc::Hlg => Some("ITU_R_2100_HLG"),
            TransferFunc::Undef => None,
        };
        if let Some(t) = transfer {
            dict.entries
                .insert("TransferFunction".to_string(), CfValue::Str(t.to_string()));
        }
        if self.fmt_out_video.transfer == TransferFunc::Srgb {
            dict.entries
                .insert("GammaLevel".to_string(), CfValue::Float32(2.2));
        }

        if !self.caps.is_ios {
            dict.entries.insert(
                "EnableHardwareAcceleratedVideoDecoder".to_string(),
                CfValue::Bool(true),
            );
            if self.hw_decoder_only {
                dict.entries.insert(
                    "RequireHardwareAcceleratedVideoDecoder".to_string(),
                    CfValue::Bool(true),
                );
            }
        }

        dict
    }

    /// Port of `StartVideoToolbox`.
    pub fn start_videotoolbox(&mut self) -> VlcResult<()> {
        if self.late_start() {
            debug_assert!(!self.session_active);
            return Ok(());
        }

        self.configure_vout()?;

        let decoder_cfg = self.create_session_description_format(
            self.fmt_out_video.sar_num,
            self.fmt_out_video.sar_den,
        );
        self.has_video_format_description = true;

        let mut pixel_attrs = PixelBufferAttributes::default();
        pixel_attrs
            .entries
            .insert("MetalCompatibility".to_string(), CfValue::Bool(true));
        if !self.caps.is_ios {
            pixel_attrs.entries.insert(
                "IOSurfaceOpenGLTextureCompatibility".to_string(),
                CfValue::Bool(true),
            );
        } else {
            pixel_attrs
                .entries
                .insert("OpenGLESCompatibility".to_string(), CfValue::Bool(true));
        }
        pixel_attrs.entries.insert(
            "Width".to_string(),
            CfValue::Int32(self.fmt_out_video.width as i32),
        );
        pixel_attrs.entries.insert(
            "Height".to_string(),
            CfValue::Int32(self.fmt_out_video.height as i32),
        );

        let cvpx = self.shared.lock().map(|s| s.cvpx_format).unwrap_or(0);
        if cvpx != 0 {
            let fourcc = ostype_to_bytes(cvpx);
            self.logs.push(format!(
                "forcing output chroma (kCVPixelFormatType): {}{}{}{}",
                fourcc[0] as char, fourcc[1] as char, fourcc[2] as char, fourcc[3] as char
            ));
            pixel_attrs
                .entries
                .insert("PixelFormatType".to_string(), CfValue::Int32(cvpx as i32));
        }
        pixel_attrs
            .entries
            .insert("BytesPerRowAlignment".to_string(), CfValue::Int32(16));

        let status = self.backend.create_session(
            self.codec,
            self.fmt_out_video.width,
            self.fmt_out_video.height,
            &decoder_cfg,
            &pixel_attrs,
        );
        Self::handle_vt_status(status, None, &mut self.logs)?;
        self.session_active = true;
        Ok(())
    }

    /// Port of `StopVideoToolbox`.
    pub fn stop_videotoolbox(&mut self) {
        if self.session_active {
            self.drain(true);
            self.backend.invalidate_session();
            self.session_active = false;
            if let Ok(mut shared) = self.shared.lock() {
                shared.format_propagated = false;
            }
            self.fmt_out_codec = VlcFourcc::default();
        }
        self.has_video_format_description = false;
        self.sync_state = self.start_sync_state;
        self.decoder_state = DecoderState::WaitingRap;
    }

    /// Port of `RequestFlush`.
    pub fn request_flush(&mut self) {
        self.drain(true);
        if let Ok(mut shared) = self.shared.lock() {
            shared.pts.set(VLC_TICK_INVALID);
        }
        match &mut self.codec_ctx {
            CodecContext::H264(ctx) => {
                ctx.prev_poc_msb = 0;
                ctx.prev_poc_lsb = 0;
            }
            CodecContext::Hevc(ctx) => {
                ctx.poc_tid0 = 0;
            }
            _ => {}
        }
    }

    /// Port of `Drain` + `DrainDPBLocked`.
    pub fn drain(&mut self, flush: bool) {
        if let Ok(mut shared) = self.shared.lock() {
            shared.discard_decoder_output = flush;
        }
        if self.session_active && self.decoder_state == DecoderState::Started {
            self.backend.wait_for_asynchronous_frames();
        }
        if let Ok(mut shared) = self.shared.lock() {
            let mut pts = shared.pts;
            let pics = shared.dpb.drain(&mut pts, flush);
            shared.pts = pts;
            for pic in pics {
                self.output_queue.push_back(pic);
            }
            shared.discard_decoder_output = false;
        }
        self.sync_state = self.start_sync_state;
    }

    /// Port of `UpdateHDRMetadata`.
    pub fn update_hdr_metadata(&mut self, info: &FrameInfo) -> bool {
        let fmt = &mut self.fmt_out_video;
        let mut changed = false;
        if info.mastering.max_luminance != 0 {
            if fmt.mastering.max_luminance != info.mastering.max_luminance
                || fmt.mastering.min_luminance != info.mastering.min_luminance
            {
                self.logs.push(format!(
                    "mastering display: max {:.4} min {:.4} cd/m2",
                    info.mastering.max_luminance as f32 / 10_000.0,
                    info.mastering.min_luminance as f32 / 10_000.0
                ));
                changed = true;
            }
            fmt.mastering = info.mastering;
        }
        if info.lighting.max_cll != 0 || info.lighting.max_fall != 0 {
            if fmt.lighting.max_cll != info.lighting.max_cll
                || fmt.lighting.max_fall != info.lighting.max_fall
            {
                self.logs.push(format!(
                    "content light level: MaxCLL {} MaxFALL {}",
                    info.lighting.max_cll, info.lighting.max_fall
                ));
                changed = true;
            }
            fmt.lighting = info.lighting;
        }
        changed
    }

    /// Port of `UpdateVideoFormat`.
    pub fn update_video_format(&mut self, buf: &VtDecodedBuffer) -> VlcResult<()> {
        if self.fmt_out_video.chroma_location == ChromaLocation::Undef
            && buf.chroma_location != ChromaLocation::Undef
        {
            self.fmt_out_video.chroma_location = buf.chroma_location;
        }

        let mapped_codec = match buf.pixel_format {
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8 | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_YUV2 => {
                debug_assert!(!buf.planar);
                VLC_CODEC_CVPX_UYVY
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_NV16
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_NV24
            }
            K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_422_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_P210
            }
            K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_444_YP_CB_CR_10_BI_PLANAR_FULL_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_P410
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_FULL_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_NV12
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_FULL_RANGE
            | K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_P010
            }
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR => {
                debug_assert!(buf.planar);
                VLC_CODEC_CVPX_I420
            }
            K_CV_PIXEL_FORMAT_TYPE_32_BGRA => {
                debug_assert!(!buf.planar);
                VLC_CODEC_CVPX_BGRA
            }
            _ => {
                if let Ok(mut shared) = self.shared.lock() {
                    shared.vtsession_status = VtSessionStatus::Abort;
                }
                return Err(VlcError::Unsupported(format!(
                    "unsupported CVPixelBuffer pixel format 0x{:08x}",
                    buf.pixel_format
                )));
            }
        };

        self.fmt_out_codec = mapped_codec;

        if !self.vout_accepts_output {
            if let Ok(mut shared) = self.shared.lock() {
                match mapped_codec {
                    c if c == VLC_CODEC_CVPX_NV16
                        || c == VLC_CODEC_CVPX_NV24
                        || c == VLC_CODEC_CVPX_P210
                        || c == VLC_CODEC_CVPX_P410 =>
                    {
                        if shared.cvpx_format != 0 && !shared.cvpx_format_forced {
                            self.logs.push(format!(
                                "vout can't handle the {mapped_codec} chroma, restarting with a fallback chroma"
                            ));
                            shared.cvpx_format = get_best_chroma(&self.caps, 1, 10, 10);
                            shared.cvpx_format_forced = true;
                            shared.cvpx_format_fallback = true;
                            shared.vtsession_status = VtSessionStatus::Restart;
                        } else {
                            self.logs.push(format!(
                                "vout can't handle the {mapped_codec} chroma, falling back to software decoding"
                            ));
                            shared.vtsession_status = VtSessionStatus::Abort;
                        }
                    }
                    _ => {
                        shared.vtsession_status = if shared.cvpx_format_fallback {
                            VtSessionStatus::Abort
                        } else {
                            VtSessionStatus::VoutFailure
                        };
                    }
                }
            }
            return Err(VlcError::Generic("decoder_UpdateVideoOutput failed".to_string()));
        }

        Ok(())
    }

    /// Port of `ProcessBlock*` callbacks.
    fn process_block(&mut self, block: VlcFrame) -> (Option<VlcFrame>, bool) {
        match &mut self.codec_ctx {
            CodecContext::H264(ctx) => {
                let changed = ctx.hh.has_new_config;
                if changed {
                    ctx.hh.has_new_config = false;
                    ctx.extra_has_config = false;
                }
                (Some(block), changed)
            }
            CodecContext::Hevc(ctx) => {
                let changed = ctx.hh.has_new_config;
                if changed {
                    ctx.hh.has_new_config = false;
                    ctx.extra_has_config = false;
                }
                (Some(block), changed)
            }
            CodecContext::Mpeg4(ctx) => {
                if ctx.late_start {
                    if ctx.profile == -1 {
                        ctx.profile = PROFILE_MPEG4_SIMPLE;
                    }
                    ctx.late_start = false;
                }
                (Some(block), false)
            }
            CodecContext::ProRes(prev) => {
                if let Some(hdr) = parse_prores_frame_header(&block.data) {
                    let changed = hdr.width != prev.width
                        || hdr.height != prev.height
                        || hdr.chroma_format != prev.chroma_format;
                    *prev = hdr;
                    (Some(block), changed)
                } else {
                    (None, false)
                }
            }
            CodecContext::Vp9(_) | CodecContext::Av1(_) | CodecContext::None => (Some(block), false),
        }
    }

    /// Port of `CreateReorderInfo` and codec-specific `FillReorderInfo*`.
    fn create_reorder_info(&mut self, block: &VlcFrame) -> FrameInfo {
        let mut info = FrameInfo {
            output_needed: true,
            pts: block.pts,
            dts: block.dts,
            length: block.length,
            eos: (block.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0,
            ..Default::default()
        };

        match &mut self.codec_ctx {
            CodecContext::ProRes(hdr) => {
                info.keyframe = true;
                info.flush = true;
                info.field = false;
                info.progressive = hdr.interlace_mode == ProResInterlaceMode::Progressive;
                info.top_field_first = hdr.interlace_mode == ProResInterlaceMode::InterlacedTff;
                info.num_ts = 2;
            }
            CodecContext::H264(ctx) => {
                // Detect IDR slice (NAL type 5) in length-prefixed AVCC buffer if present.
                let is_idr = detect_h264_idr(&block.data, ctx.hh.nal_length_size);
                info.keyframe = is_idr;
                info.flush = is_idr;
                info.num_ts = 2;
                info.progressive = (block.flags & BLOCK_FLAG_INTERLACED_MASK) == 0;
                info.field = (block.flags & BLOCK_FLAG_SINGLE_FIELD) != 0;
                info.top_field_first = (block.flags & BLOCK_FLAG_TOP_FIELD_FIRST) != 0;
                info.max_num_reorder = ctx.hh.max_num_reorder;
                info.max_pics_buffering = ctx.hh.max_pics_buffering;
                if ctx.hh.field_rate_num > 0 && ctx.hh.field_rate_den > 0 {
                    info.field_rate_num = ctx.hh.field_rate_num;
                    info.field_rate_den = ctx.hh.field_rate_den;
                }
            }
            CodecContext::Hevc(ctx) => {
                let (is_irap, is_rasl) = detect_hevc_irap_or_rasl(&block.data, ctx.hh.nal_length_size);
                info.keyframe = is_irap;
                info.leading = is_rasl;
                info.flush = is_irap;
                if is_rasl && self.sync_state == BitstreamSyncState::DiscardLeading {
                    info.output_needed = false;
                }
                info.num_ts = 2;
                info.progressive = (block.flags & BLOCK_FLAG_INTERLACED_MASK) == 0;
                info.field = (block.flags & BLOCK_FLAG_SINGLE_FIELD) != 0;
                info.max_num_reorder = ctx.hh.max_num_reorder;
                info.max_latency_pics = ctx.hh.max_latency_pics;
                info.max_pics_buffering = ctx.hh.max_pics_buffering;
                if ctx.hh.field_rate_num > 0 && ctx.hh.field_rate_den > 0 {
                    info.field_rate_num = ctx.hh.field_rate_num * 2;
                    info.field_rate_den = ctx.hh.field_rate_den;
                }
            }
            CodecContext::Av1(_) => {
                info.num_ts = 2;
                info.field = false;
                info.progressive = true;
                info.keyframe = true;
            }
            _ => {
                info.num_ts = 2;
                info.progressive = true;
                info.field = false;
                info.keyframe = true;
            }
        }

        if self.fmt_in.video.frame_rate > 0 && self.fmt_in.video.frame_rate_base > 0 {
            info.field_rate_num = self.fmt_in.video.frame_rate * 2;
            info.field_rate_den = self.fmt_in.video.frame_rate_base;
        } else if info.field_rate_num == 0 || info.field_rate_den == 0 {
            info.field_rate_num = DEFAULT_FRAME_RATE_NUM * 2;
            info.field_rate_den = DEFAULT_FRAME_RATE_DEN;
        }

        info
    }

    fn need_restart(&self) -> bool {
        match &self.codec_ctx {
            CodecContext::ProRes(_) => true,
            CodecContext::H264(ctx) => {
                if !self.session_active {
                    return true;
                }
                if ctx.hh.offset_x != self.fmt_out_video.x_offset
                    || ctx.hh.offset_y != self.fmt_out_video.y_offset
                    || (ctx.hh.visible_width > 0
                        && ctx.hh.visible_width != self.fmt_out_video.visible_width)
                    || (ctx.hh.visible_height > 0
                        && ctx.hh.visible_height != self.fmt_out_video.visible_height)
                {
                    return true;
                }
                false
            }
            CodecContext::Hevc(ctx) => {
                if !self.session_active {
                    return true;
                }
                ctx.hh.offset_x != self.fmt_out_video.x_offset
                    || ctx.hh.offset_y != self.fmt_out_video.y_offset
                    || (ctx.hh.visible_width > 0
                        && ctx.hh.visible_width != self.fmt_out_video.visible_width)
                    || (ctx.hh.visible_height > 0
                        && ctx.hh.visible_height != self.fmt_out_video.visible_height)
            }
            _ => false,
        }
    }

    /// Port of `OnDecodedFrame`.
    fn on_decoded_frame(&mut self, info: FrameInfo) {
        if let Ok(mut shared) = self.shared.lock() {
            if !shared.dpb.invalid_pic_reorder_max
                && info.max_pics_buffering != shared.dpb.max_pics
                && info.max_pics_buffering > 0
            {
                shared.dpb.max_pics = info.max_pics_buffering;
                self.pacer.update_max_buffering(shared.dpb.max_pics);
            }

            if !shared.dpb.strict_reorder
                && !info.flush
                && shared.dpb.size() == shared.dpb.max_pics
                && shared.dpb.size() > 0
                && shared.dpb.max_pics < DPB_MAX_PICS
            {
                let raise = if shared.dpb.poc_based_reorder {
                    shared
                        .dpb
                        .entries
                        .first()
                        .is_some_and(|e| e.foc > info.foc)
                } else {
                    info.pts > VLC_TICK_INVALID
                        && shared
                            .dpb
                            .entries
                            .first()
                            .is_some_and(|e| e.pts > info.pts)
                };
                if raise {
                    shared.dpb.invalid_pic_reorder_max = true;
                    shared.dpb.max_pics = shared.dpb.max_pics.saturating_add(1);
                    self.pacer.update_max_buffering(shared.dpb.max_pics);
                    self.logs
                        .push(format!("Raising max DPB to {}", shared.dpb.max_pics));
                }
            }

            let mut pts = shared.pts;
            let pics = shared.dpb.output_and_removal(&mut pts, &info);
            shared.pts = pts;
            for pic in pics {
                self.output_queue.push_back(pic);
            }
            shared.dpb.insert(info);
        }
    }

    /// Port of `DecoderCallback`.
    pub fn decoder_callback(
        &mut self,
        status: OsStatus,
        info_flags: u32,
        image_buffer: Option<&VtDecodedBuffer>,
        mut info: FrameInfo,
    ) {
        let is_field = info.field;
        let discard = self
            .shared
            .lock()
            .map(|s| s.discard_decoder_output)
            .unwrap_or(false);
        if discard {
            self.pacer.account_finished_decode(is_field);
            return;
        }

        let b_hdr_changed = self.update_hdr_metadata(&info);

        let mut cb_status = VtSessionStatus::Ok;
        if Self::handle_vt_status(status, Some(&mut cb_status), &mut self.logs).is_err() {
            if let Ok(mut shared) = self.shared.lock() {
                if shared.vtsession_status != VtSessionStatus::Abort {
                    shared.vtsession_status = cb_status;
                }
            }
            self.pacer.account_finished_decode(is_field);
            return;
        }

        let Some(buf) = image_buffer else {
            if (info_flags & K_VT_DECODE_INFO_FRAME_DROPPED) != K_VT_DECODE_INFO_FRAME_DROPPED {
                self.logs.push(
                    "critical: null imageBuffer for a non-dropped frame with valid status"
                        .to_string(),
                );
                if let Ok(mut shared) = self.shared.lock() {
                    shared.vtsession_status = VtSessionStatus::Abort;
                }
            } else {
                self.logs.push("decoder dropped frame".to_string());
            }
            self.pacer.account_finished_decode(is_field);
            return;
        };

        let cur_status = self
            .shared
            .lock()
            .map(|s| s.vtsession_status)
            .unwrap_or(VtSessionStatus::Ok);
        if cur_status == VtSessionStatus::Abort {
            self.pacer.account_finished_decode(is_field);
            return;
        }

        let format_propagated = self
            .shared
            .lock()
            .map(|s| s.format_propagated)
            .unwrap_or(false);
        if !format_propagated {
            if cur_status == VtSessionStatus::Restart {
                self.pacer.account_finished_decode(is_field);
                return;
            }
            let ok = self.update_video_format(buf).is_ok();
            if let Ok(mut shared) = self.shared.lock() {
                shared.format_propagated = ok;
            }
            if !ok {
                self.pacer.account_finished_decode(is_field);
                return;
            }
        } else if b_hdr_changed && !self.vout_accepts_output {
            if let Ok(mut shared) = self.shared.lock() {
                shared.vtsession_status = VtSessionStatus::VoutFailure;
            }
            self.pacer.account_finished_decode(is_field);
            return;
        }

        if (info_flags & K_VT_DECODE_INFO_FRAME_DROPPED) != 0 {
            self.logs.push("decoder dropped frame".to_string());
        }
        if buf.pts == VLC_TICK_INVALID || buf.data_size == 0 {
            self.pacer.account_finished_decode(is_field);
            return;
        }

        let mut pic = VideoPicture {
            date: buf.pts,
            force: info.eos,
            still: info.eos,
            progressive: info.progressive,
            nb_fields: if info.progressive { 0 } else { info.num_ts },
            top_field_first: !info.progressive && info.top_field_first,
            mastering: self.fmt_out_video.mastering,
            lighting: self.fmt_out_video.lighting,
            pixel_format: buf.pixel_format,
            planar: buf.planar,
        };
        self.pacer.account_allocation(info.field);

        let discard_now = self
            .shared
            .lock()
            .map(|s| s.discard_decoder_output)
            .unwrap_or(false);
        if discard_now {
            self.pacer.account_deallocation(info.field);
            drop(pic);
        } else {
            pic.mastering = self.fmt_out_video.mastering;
            pic.lighting = self.fmt_out_video.lighting;
            info.picture = Some(pic);
        }

        self.on_decoded_frame(info);
        self.pacer.account_finished_decode(is_field);
    }

    /// Port of `DecodeBlock`.
    pub fn decode_block(&mut self, block: Option<VlcFrame>) -> DecodeResult {
        let Some(block) = block else {
            self.drain(false);
            return DecodeResult::Success;
        };

        if (block.flags & BLOCK_FLAG_INTERLACED_MASK) != 0 {
            if self.caps.is_ios {
                self.logs
                    .push("VT decoder doesn't handle deinterlacing on iOS, aborting...".to_string());
                if let Ok(mut shared) = self.shared.lock() {
                    shared.vtsession_status = VtSessionStatus::Abort;
                }
            } else {
                let need_restart_interlaced = if let Ok(mut shared) = self.shared.lock() {
                    if !shared.cvpx_format_forced
                        && shared.cvpx_format
                            == K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
                    {
                        shared.cvpx_format = K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_PLANAR;
                        self.logs
                            .push("Interlaced content: forcing VT to output I420".to_string());
                        self.session_active && shared.vtsession_status == VtSessionStatus::Ok
                    } else {
                        false
                    }
                } else {
                    false
                };
                if need_restart_interlaced {
                    self.logs
                        .push("restarting vt session (color changed)".to_string());
                    self.drain(false);
                    self.stop_videotoolbox();
                }
            }
        }

        let restart_action = if let Ok(mut shared) = self.shared.lock() {
            if shared.vtsession_status == VtSessionStatus::Restart
                || shared.vtsession_status == VtSessionStatus::RestartChroma
            {
                let do_restart = if shared.vtsession_status == VtSessionStatus::RestartChroma {
                    if shared.cvpx_format == 0 && shared.cvpx_format_forced {
                        false
                    } else {
                        shared.cvpx_format = 0;
                        shared.cvpx_format_forced = true;
                        true
                    }
                } else {
                    true
                };
                if !do_restart {
                    self.logs.push("too many vt failure...".to_string());
                    shared.vtsession_status = VtSessionStatus::Abort;
                }
                do_restart
            } else {
                false
            }
        } else {
            false
        };

        if restart_action {
            self.logs
                .push("restarting vt session (dec callback failed)".to_string());
            self.stop_videotoolbox();
            if let Ok(mut shared) = self.shared.lock() {
                shared.vtsession_status = VtSessionStatus::Ok;
            }
        }

        let status_now = self
            .shared
            .lock()
            .map(|s| s.vtsession_status)
            .unwrap_or(VtSessionStatus::Ok);
        match status_now {
            VtSessionStatus::Abort => {
                self.logs.push("decoder failure, Abort.".to_string());
                self.videotoolbox_failed = true;
                return DecodeResult::Reload;
            }
            VtSessionStatus::VoutFailure => {
                return DecodeResult::Reload;
            }
            _ => {}
        }

        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            if self.sync_state == BitstreamSyncState::Synced {
                self.drain(false);
                if let Ok(mut shared) = self.shared.lock() {
                    shared.pts.set(VLC_TICK_INVALID);
                }
            }
            return DecodeResult::Success;
        }

        let (maybe_block, config_changed) = self.process_block(block);
        let Some(block) = maybe_block else {
            return DecodeResult::Success;
        };

        let info = self.create_reorder_info(&block);

        if !self.session_active || (config_changed && info.flush) {
            if self.session_active && self.need_restart() {
                self.drain(false);
                self.stop_videotoolbox();
            }
            if !self.session_active {
                let ok = self.codec_supported() && self.start_videotoolbox().is_ok();
                if !ok {
                    if let Ok(mut shared) = self.shared.lock() {
                        shared.vtsession_status = VtSessionStatus::Abort;
                    }
                }
            }
            if !self.session_active {
                return DecodeResult::Success;
            }
        }

        match self.sync_state {
            BitstreamSyncState::WaitingRap => {
                if !info.keyframe {
                    self.logs
                        .push(format!("discarding non recovery frame {}", info.pts));
                    return DecodeResult::Success;
                }
                self.sync_state = BitstreamSyncState::DiscardLeading;
            }
            BitstreamSyncState::DiscardLeading => {
                if info.leading {
                    self.logs
                        .push(format!("discarding skipped leading frame {}", info.pts));
                    return DecodeResult::Success;
                }
                self.sync_state = BitstreamSyncState::Synced;
            }
            BitstreamSyncState::Synced => {}
        }

        let poc_based = self
            .shared
            .lock()
            .map(|s| s.dpb.poc_based_reorder)
            .unwrap_or(false);
        let pts = if !poc_based && block.pts == VLC_TICK_INVALID {
            block.dts
        } else {
            block.pts
        };

        let is_field = info.field;
        let is_eos = (block.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0;
        let info_pts = info.pts;

        let (status, maybe_cb) = self.backend.decode_frame(
            &block.data,
            pts,
            block.dts,
            K_VT_DECODE_FRAME_ENABLE_ASYNCHRONOUS_DECOMPRESSION,
            info,
        );

        let mut next_status = VtSessionStatus::Ok;
        if Self::handle_vt_status(status, Some(&mut next_status), &mut self.logs).is_ok() {
            self.pacer.account_scheduled_decode(is_field);
            if self.decoder_state != DecoderState::Started {
                self.logs
                    .push(format!("session accepted first frame {info_pts}"));
                self.decoder_state = DecoderState::Started;
            }
            if let Some((info_flags, buf, cb_info)) = maybe_cb {
                self.decoder_callback(NO_ERR, info_flags, Some(&buf), cb_info);
            }
            if is_eos {
                self.drain(false);
            }
        } else {
            self.logs.push(format!(
                "session rejected frame {info_pts} with status {status}"
            ));
            self.sync_state = self.start_sync_state;
            if let Ok(mut shared) = self.shared.lock() {
                shared.vtsession_status = next_status;
            }
        }

        DecodeResult::Success
    }

    /// Port of `CloseDecoder`.
    pub fn close(mut self) {
        self.stop_videotoolbox();
    }
}

/// Port of `OpenDecDevice` (`vlc_decoder_device`).
pub const VLC_DECODER_DEVICE_VIDEOTOOLBOX: u32 = 0x5654_4258; // "VTBX"

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DecoderDevice {
    pub device_type: u32,
}

pub fn open_dec_device() -> DecoderDevice {
    DecoderDevice {
        device_type: VLC_DECODER_DEVICE_VIDEOTOOLBOX,
    }
}

// ---------------------------------------------------------------------------
// Minimal NAL Unit Scanners (AVCC / HVCC length-prefixed framing)
// ---------------------------------------------------------------------------

fn detect_h264_idr(data: &[u8], nal_length_size: u8) -> bool {
    let len_size = nal_length_size as usize;
    if len_size == 0 || len_size > 4 || data.len() <= len_size {
        return false;
    }
    let mut off = 0usize;
    while off + len_size <= data.len() {
        let mut nal_len = 0usize;
        for b in &data[off..off + len_size] {
            nal_len = (nal_len << 8) | (*b as usize);
        }
        off += len_size;
        if nal_len == 0 || off + nal_len > data.len() {
            break;
        }
        let nal_type = data[off] & 0x1F;
        if nal_type == 5 {
            return true;
        }
        off += nal_len;
    }
    false
}

fn detect_hevc_irap_or_rasl(data: &[u8], nal_length_size: u8) -> (bool, bool) {
    let len_size = nal_length_size as usize;
    if len_size == 0 || len_size > 4 || data.len() <= len_size {
        return (false, false);
    }
    let mut off = 0usize;
    while off + len_size <= data.len() {
        let mut nal_len = 0usize;
        for b in &data[off..off + len_size] {
            nal_len = (nal_len << 8) | (*b as usize);
        }
        off += len_size;
        if nal_len == 0 || off + nal_len > data.len() {
            break;
        }
        let nal_type = (data[off] >> 1) & 0x3F;
        // HEVC VCL NAL types 0..=23; BLA_W_LP(16)..=RSV_IRAP_VCL23(23), RASL_N(8)/RASL_R(9)
        if nal_type <= 23 {
            let is_irap = (16..=23).contains(&nal_type);
            let is_rasl = nal_type == 8 || nal_type == 9;
            return (is_irap, is_rasl);
        }
        off += nal_len;
    }
    (false, false)
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_codec_precheck_and_chroma_selection() {
        let caps = DeviceCapabilities::default();
        let mut fmt = EsFormat {
            codec: VLC_CODEC_PRORES,
            original_fourcc: VlcFourcc::from_bytes(*b"apch"),
            ..Default::default()
        };
        assert_eq!(
            VideoToolboxDecoder::<LoopbackVtBackend>::codec_precheck(&fmt, &caps, true),
            Some(K_CM_VIDEO_CODEC_TYPE_APPLE_PRO_RES_422_HQ)
        );

        fmt.codec = VLC_CODEC_HEVC;
        fmt.video.dovi = DoviMetadata {
            profile: 5,
            rpu_present: true,
            bl_signal_compatibility_id: 0,
        };
        assert_eq!(
            VideoToolboxDecoder::<LoopbackVtBackend>::codec_precheck(&fmt, &caps, true),
            Some(K_CM_VIDEO_CODEC_TYPE_DOLBY_VISION_HEVC)
        );

        // 8-bit 4:2:0 -> 420v; 10-bit 4:2:0 on macOS -> x420; 10-bit on iOS without Metal -> BGRA
        assert_eq!(
            get_best_chroma(&caps, 1, 8, 8),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_8_BI_PLANAR_VIDEO_RANGE
        );
        assert_eq!(
            get_best_chroma(&caps, 1, 10, 10),
            K_CV_PIXEL_FORMAT_TYPE_420_YP_CB_CR_10_BI_PLANAR_VIDEO_RANGE
        );
        let ios_no_metal = DeviceCapabilities {
            is_ios: true,
            has_metal_device: false,
            ..Default::default()
        };
        assert_eq!(
            get_best_chroma(&ios_no_metal, 1, 10, 10),
            K_CV_PIXEL_FORMAT_TYPE_32_BGRA
        );
    }

    #[test]
    fn test_esds_extradata_and_vt_status_mapping() {
        let dict = esds_extradata_info_create(&[0x11, 0x90]);
        let Some(CfValue::Data(esds)) = dict.get("esds") else {
            panic!("expected esds byte buffer");
        };
        // 4 bytes version/flags + 5 bytes tag 0x03 + 3 bytes ESID/prio + 5 bytes tag 0x04 +
        // 13 bytes DecConfig + 5 bytes tag 0x05 + 2 bytes payload + 3 bytes tag 0x06 = 40 bytes
        assert_eq!(esds.len(), 40);
        assert_eq!(esds[4], 0x03);
        assert_eq!(esds[12], 0x04);
        assert_eq!(esds[30], 0x05);
        assert_eq!(&esds[35..37], &[0x11, 0x90]);
        assert_eq!(&esds[37..40], &[0x06, 0x01, 0x02]);

        let mut logs = Vec::new();
        let mut status = VtSessionStatus::Ok;
        assert!(VideoToolboxDecoder::<LoopbackVtBackend>::handle_vt_status(
            K_VT_PIXEL_TRANSFER_NOT_SUPPORTED_ERR,
            Some(&mut status),
            &mut logs
        )
        .is_err());
        assert_eq!(status, VtSessionStatus::RestartChroma);

        assert!(VideoToolboxDecoder::<LoopbackVtBackend>::handle_vt_status(
            K_VT_VIDEO_DECODER_BAD_DATA_ERR,
            Some(&mut status),
            &mut logs
        )
        .is_err());
        assert_eq!(status, VtSessionStatus::Restart);

        assert!(VideoToolboxDecoder::<LoopbackVtBackend>::handle_vt_status(
            K_VT_VIDEO_DECODER_REFERENCE_MISSING_ERR,
            Some(&mut status),
            &mut logs
        )
        .is_err());
        assert_eq!(status, VtSessionStatus::Ok);
    }

    #[test]
    fn test_h264_decode_sync_and_drain_lifecycle() {
        let mut fmt_in = EsFormat {
            codec: VLC_CODEC_H264,
            extra: vec![1, 100, 0, 40],
            ..Default::default()
        };
        fmt_in.video.width = 1920;
        fmt_in.video.height = 1080;
        fmt_in.video.visible_width = 1920;
        fmt_in.video.visible_height = 1080;
        fmt_in.video.frame_rate = 30000;
        fmt_in.video.frame_rate_base = 1001;

        let mut dec = VideoToolboxDecoder::open(
            fmt_in,
            DeviceCapabilities::default(),
            true,
            "",
            LoopbackVtBackend::new(),
        )
        .expect("decoder should open");

        assert!(dec.session_active);
        assert_eq!(dec.sync_state, BitstreamSyncState::WaitingRap);

        // Non-IDR frame (NAL type 1) is discarded while WaitingRap
        let mut non_idr = VlcFrame::new(vec![0, 0, 0, 4, 0x41, 0x9A, 0x01, 0x02]);
        non_idr.pts = vlc_tick_from_ms(33);
        assert_eq!(dec.decode_block(Some(non_idr)), DecodeResult::Success);
        assert_eq!(dec.sync_state, BitstreamSyncState::WaitingRap);
        assert!(dec.output_queue.is_empty());

        // IDR frame (NAL type 5) transitions WaitingRap -> DiscardLeading
        let mut idr = VlcFrame::new(vec![0, 0, 0, 4, 0x65, 0x88, 0x84, 0x21]);
        idr.pts = vlc_tick_from_ms(66);
        assert_eq!(dec.decode_block(Some(idr)), DecodeResult::Success);
        assert_eq!(dec.sync_state, BitstreamSyncState::DiscardLeading);
        assert_eq!(dec.decoder_state, DecoderState::Started);

        // Subsequent non-leading frame transitions DiscardLeading -> Synced
        let mut p_frame = VlcFrame::new(vec![0, 0, 0, 4, 0x41, 0x9A, 0x03, 0x04]);
        p_frame.pts = vlc_tick_from_ms(100);
        assert_eq!(dec.decode_block(Some(p_frame)), DecodeResult::Success);
        assert_eq!(dec.sync_state, BitstreamSyncState::Synced);

        // Drain outputs remaining DPB frames
        assert_eq!(dec.decode_block(None), DecodeResult::Success);
        assert_eq!(dec.output_queue.len(), 2);
        assert_eq!(dec.fmt_out_codec, VLC_CODEC_CVPX_NV12);
    }

    #[test]
    fn test_invalid_cvpx_chroma_and_ureduce() {
        assert!(parse_cvpx_chroma_option("BAD").is_err());
        assert_eq!(
            parse_cvpx_chroma_option("BGRA").unwrap(),
            Some(K_CV_PIXEL_FORMAT_TYPE_32_BGRA)
        );
        assert_eq!(vlc_ureduce(1920 * 1080, 1440 * 1080, 0), (4, 3));
    }
}
