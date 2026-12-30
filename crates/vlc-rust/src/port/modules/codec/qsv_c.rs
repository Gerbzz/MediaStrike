//! Pure-Rust port of `videolan/vlc` `modules/codec/qsv.c` (Intel QuickSync Video encoder).
//!
//! Upstream source: `modules/codec/qsv.c` (Copyright (C) 2013 VideoLabs, Julien 'Lta' BALLET).
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later), consistent with `videolan/vlc`.

use std::collections::VecDeque;

use crate::prelude::*;

/// Module configuration prefix (`SOUT_CFG_PREFIX`).
pub const SOUT_CFG_PREFIX: &str = "sout-qsv-";

/// Default wait timeout on sync operation in milliseconds (`QSV_SYNCPOINT_WAIT`).
pub const QSV_SYNCPOINT_WAIT_MS: u32 = 1000;

/// Encoder input synchronization busy-wait sleep duration (`QSV_BUSYWAIT_TIME = VLC_HARD_MIN_SLEEP`).
pub const QSV_BUSYWAIT_TIME: VlcTick = vlc_tick_from_ms(10);

/// Default bitrate in kbps when none is configured (`QSV_BITRATE_DEFAULT`).
pub const QSV_BITRATE_DEFAULT: u16 = 842;

/// Number of surfaces allocated in the internal input picture pool (`picture_pool_NewFromFormat(..., 18)`).
pub const QSV_INPUT_POOL_SIZE: usize = 18;

/// VLC FourCC for H.264 / AVC (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// VLC FourCC for MPEG-1/2 Video (`VLC_CODEC_MPGV`).
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
/// VLC FourCC for NV12 chroma (`VLC_CODEC_NV12`).
pub const VLC_CODEC_NV12: VlcFourcc = VlcFourcc::from_bytes(*b"NV12");

/// VLC block flag for I/IDR keyframe (`BLOCK_FLAG_TYPE_I`).
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
/// VLC block flag for P-frame (`BLOCK_FLAG_TYPE_P`).
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
/// VLC block flag for B-frame (`BLOCK_FLAG_TYPE_B`).
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
/// VLC block flag for P/B fallback (`BLOCK_FLAG_TYPE_PB`).
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;

/// Intel Media SDK / oneVPL FourCC for NV12 (`MFX_FOURCC_NV12`).
pub const MFX_FOURCC_NV12: u32 = u32::from_le_bytes(*b"NV12");
/// Intel Media SDK / oneVPL CodecId for H.264/AVC (`MFX_CODEC_AVC`).
pub const MFX_CODEC_AVC: u32 = u32::from_le_bytes(*b"AVC ");
/// Intel Media SDK / oneVPL CodecId for MPEG-2 (`MFX_CODEC_MPEG2`).
pub const MFX_CODEC_MPEG2: u32 = u32::from_le_bytes(*b"MPG2");

/// Chroma format YUV 4:2:0 (`MFX_CHROMAFORMAT_YUV420`).
pub const MFX_CHROMAFORMAT_YUV420: u16 = 1;

/// Picture structure flags (`MFX_PICSTRUCT_*`).
pub const MFX_PICSTRUCT_UNKNOWN: u16 = 0;
pub const MFX_PICSTRUCT_PROGRESSIVE: u16 = 1;
pub const MFX_PICSTRUCT_FIELD_TFF: u16 = 2;
pub const MFX_PICSTRUCT_FIELD_BFF: u16 = 4;

/// IO Pattern flags (`MFX_IOPATTERN_*`).
pub const MFX_IOPATTERN_IN_SYSTEM_MEMORY: u16 = 0x02;
pub const MFX_IOPATTERN_OUT_SYSTEM_MEMORY: u16 = 0x20;

/// Implementation flags (`MFX_IMPL_*`).
pub const MFX_IMPL_SOFTWARE: u32 = 0x0001;
pub const MFX_IMPL_HARDWARE: u32 = 0x0002;
pub const MFX_IMPL_AUTO_ANY: u32 = 0x0003;

/// Coding option state (`MFX_CODINGOPTION_ON`).
pub const MFX_CODINGOPTION_OFF: u16 = 0x20;
pub const MFX_CODINGOPTION_ON: u16 = 0x10;

/// Extended buffer IDs (`MFX_EXTBUFF_*`).
pub const MFX_EXTBUFF_CODING_OPTION: u32 = u32::from_le_bytes(*b"CDOP");
pub const MFX_EXTBUFF_CODING_OPTION2: u32 = u32::from_le_bytes(*b"CDO2");
pub const MFX_EXTBUFF_CODING_OPTION_SPSPPS: u32 = u32::from_le_bytes(*b"COSP");

/// Frame type bitmask flags (`MFX_FRAMETYPE_*`).
pub const MFX_FRAMETYPE_UNKNOWN: u16 = 0x0000;
pub const MFX_FRAMETYPE_I: u16 = 0x0001;
pub const MFX_FRAMETYPE_P: u16 = 0x0002;
pub const MFX_FRAMETYPE_B: u16 = 0x0004;
pub const MFX_FRAMETYPE_S: u16 = 0x0008;
pub const MFX_FRAMETYPE_REF: u16 = 0x0010;
pub const MFX_FRAMETYPE_IDR: u16 = 0x0040;

/// Codec profile constants (`MFX_PROFILE_*`).
pub const MFX_PROFILE_UNKNOWN: u16 = 0;
pub const MFX_PROFILE_AVC_BASELINE: u16 = 66;
pub const MFX_PROFILE_AVC_MAIN: u16 = 77;
pub const MFX_PROFILE_AVC_EXTENDED: u16 = 88;
pub const MFX_PROFILE_AVC_HIGH: u16 = 100;
pub const MFX_PROFILE_AVC_CONSTRAINED_BASELINE: u16 = MFX_PROFILE_AVC_BASELINE | 0x0100;
pub const MFX_PROFILE_MPEG2_SIMPLE: u16 = 80;
pub const MFX_PROFILE_MPEG2_MAIN: u16 = 64;
pub const MFX_PROFILE_MPEG2_HIGH: u16 = 16;

/// Codec level constants (`MFX_LEVEL_*`).
pub const MFX_LEVEL_UNKNOWN: u16 = 0;
pub const MFX_LEVEL_AVC_1: u16 = 10;
pub const MFX_LEVEL_AVC_1B: u16 = 9;
pub const MFX_LEVEL_AVC_12: u16 = 12;
pub const MFX_LEVEL_AVC_13: u16 = 13;
pub const MFX_LEVEL_AVC_2: u16 = 20;
pub const MFX_LEVEL_AVC_21: u16 = 21;
pub const MFX_LEVEL_AVC_22: u16 = 22;
pub const MFX_LEVEL_AVC_3: u16 = 30;
pub const MFX_LEVEL_AVC_31: u16 = 31;
pub const MFX_LEVEL_AVC_32: u16 = 32;
pub const MFX_LEVEL_AVC_4: u16 = 40;
pub const MFX_LEVEL_AVC_41: u16 = 41;
pub const MFX_LEVEL_AVC_42: u16 = 42;
pub const MFX_LEVEL_AVC_5: u16 = 50;
pub const MFX_LEVEL_AVC_51: u16 = 51;
pub const MFX_LEVEL_AVC_52: u16 = 52;
pub const MFX_LEVEL_MPEG2_LOW: u16 = 10;
pub const MFX_LEVEL_MPEG2_MAIN: u16 = 8;
pub const MFX_LEVEL_MPEG2_HIGH1440: u16 = 6;
pub const MFX_LEVEL_MPEG2_HIGH: u16 = 4;

/// Target usage constants (`MFX_TARGETUSAGE_*`).
pub const MFX_TARGETUSAGE_UNKNOWN: u16 = 0;
pub const MFX_TARGETUSAGE_BEST_QUALITY: u16 = 1;
pub const MFX_TARGETUSAGE_BALANCED: u16 = 4;
pub const MFX_TARGETUSAGE_BEST_SPEED: u16 = 7;

/// Rate control constants (`MFX_RATECONTROL_*`).
pub const MFX_RATECONTROL_CBR: u16 = 1;
pub const MFX_RATECONTROL_VBR: u16 = 2;
pub const MFX_RATECONTROL_CQP: u16 = 3;
pub const MFX_RATECONTROL_AVBR: u16 = 4;

/// H.264 profile option table (`profile_h264_list` / `profile_h264_text`).
pub const PROFILE_H264_OPTIONS: &[(&str, u16)] = &[
    ("Undefined", MFX_PROFILE_UNKNOWN),
    ("baseline", MFX_PROFILE_AVC_CONSTRAINED_BASELINE),
    ("main", MFX_PROFILE_AVC_MAIN),
    ("extended", MFX_PROFILE_AVC_EXTENDED),
    ("high", MFX_PROFILE_AVC_HIGH),
];

/// MPEG-2 profile option table (`profile_mpeg2_list` / `profile_mpeg2_text`).
pub const PROFILE_MPEG2_OPTIONS: &[(&str, u16)] = &[
    ("Undefined", MFX_PROFILE_UNKNOWN),
    ("simple", MFX_PROFILE_MPEG2_SIMPLE),
    ("main", MFX_PROFILE_MPEG2_MAIN),
    ("high", MFX_PROFILE_MPEG2_HIGH),
];

/// H.264 level option table (`level_h264_list` / `level_h264_text`).
pub const LEVEL_H264_OPTIONS: &[(&str, u16)] = &[
    ("Undefined", MFX_LEVEL_UNKNOWN),
    ("1", MFX_LEVEL_AVC_1),
    ("1.1b", MFX_LEVEL_AVC_1B),
    ("1.2", MFX_LEVEL_AVC_12),
    ("1.3", MFX_LEVEL_AVC_13),
    ("2", MFX_LEVEL_AVC_2),
    ("2.1", MFX_LEVEL_AVC_21),
    ("2.2", MFX_LEVEL_AVC_22),
    ("3", MFX_LEVEL_AVC_3),
    ("3.1", MFX_LEVEL_AVC_31),
    ("3.2", MFX_LEVEL_AVC_32),
    ("4", MFX_LEVEL_AVC_4),
    ("4.1", MFX_LEVEL_AVC_41),
    ("4.2", MFX_LEVEL_AVC_42),
    ("5", MFX_LEVEL_AVC_5),
    ("5.1", MFX_LEVEL_AVC_51),
    ("5.2", MFX_LEVEL_AVC_52),
];

/// MPEG-2 level option table (`level_mpeg2_list` / `level_mpeg2_text`).
pub const LEVEL_MPEG2_OPTIONS: &[(&str, u16)] = &[
    ("Undefined", MFX_LEVEL_UNKNOWN),
    ("low", MFX_LEVEL_MPEG2_LOW),
    ("main", MFX_LEVEL_MPEG2_MAIN),
    ("high", MFX_LEVEL_MPEG2_HIGH),
    ("high1440", MFX_LEVEL_MPEG2_HIGH1440),
];

/// Target usage option table (`target_usage_list` / `target_usage_text`).
pub const TARGET_USAGE_OPTIONS: &[(&str, u16)] = &[
    ("Undefined", MFX_TARGETUSAGE_UNKNOWN),
    ("quality", MFX_TARGETUSAGE_BEST_QUALITY),
    ("balanced", MFX_TARGETUSAGE_BALANCED),
    ("speed", MFX_TARGETUSAGE_BEST_SPEED),
];

/// Rate control method option table (`rc_method_list` / `rc_method_text`).
pub const RC_METHOD_OPTIONS: &[(&str, u16)] = &[
    ("cbr", MFX_RATECONTROL_CBR),
    ("vbr", MFX_RATECONTROL_VBR),
    ("qp", MFX_RATECONTROL_CQP),
    ("avbr", MFX_RATECONTROL_AVBR),
];

/// Supported module configuration option names (`sout_options`).
pub const SOUT_OPTIONS: &[&str] = &[
    "software",
    "h264-profile",
    "h264-level",
    "mpeg2-profile",
    "mpeg2-level",
    "gop-size",
    "gop-refdist",
    "target-usage",
    "rc-method",
    "qp",
    "qpi",
    "qpp",
    "qpb",
    "bitrate-max",
    "accuracy",
    "convergence",
    "num-slice",
    "num-ref-frame",
    "async-depth",
];

/// Intel Media SDK / oneVPL status codes (`mfxStatus`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum MfxStatus {
    None = 0,
    ErrUnknown = -1,
    ErrNullPtr = -2,
    ErrUnsupported = -3,
    ErrMemoryAlloc = -4,
    ErrNotEnoughBuffer = -5,
    ErrInvalidHandle = -6,
    ErrLockMemory = -7,
    ErrNotInitialized = -8,
    ErrNotFound = -9,
    ErrMoreData = -10,
    ErrMoreSurface = -11,
    ErrAborted = -12,
    ErrDeviceLost = -13,
    ErrIncompatibleVideoParam = -14,
    ErrInvalidVideoParam = -15,
    ErrUndefinedBehavior = -16,
    ErrDeviceFailed = -17,
    ErrMoreBitstream = -18,
    WrnInExecution = 1,
    WrnDeviceBusy = 2,
    WrnVideoParamChanged = 3,
    WrnIncompatibleVideoParam = 5,
    WrnValueNotChanged = 6,
    WrnOutOfRange = 7,
}

impl MfxStatus {
    /// Returns `true` when the status is a fatal error (`sts < MFX_ERR_NONE`).
    pub const fn is_error(self) -> bool {
        (self as i32) < 0
    }

    /// Returns `true` when the status is a non-fatal warning (`sts > MFX_ERR_NONE`).
    pub const fn is_warning(self) -> bool {
        (self as i32) > 0
    }
}

/// Video format description matching VLC's `video_format_t` subset used by `qsv.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QsvVideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub sar_num: u32,
    pub sar_den: u32,
}

impl Default for QsvVideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_NV12,
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            sar_num: 1,
            sar_den: 1,
        }
    }
}

/// Elementary stream format subset (`es_format_t`) used by `qsv.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QsvEsFormat {
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub video: QsvVideoFormat,
    pub extra: Vec<u8>,
}

impl Default for QsvEsFormat {
    fn default() -> Self {
        Self {
            codec: VLC_CODEC_H264,
            bitrate: 0,
            video: QsvVideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// NV12 picture input submitted to the QSV encoder (`picture_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QsvInputPicture {
    pub date: VlcTick,
    pub progressive: bool,
    pub top_field_first: bool,
    pub y_pitch: u16,
    pub uv_pitch: u16,
    pub y_plane: Vec<u8>,
    pub uv_plane: Vec<u8>,
}

/// Configuration options for the QSV encoder (`sout-qsv-*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QsvEncoderConfig {
    pub force: bool,
    pub software: bool,
    pub h264_profile: String,
    pub h264_level: String,
    pub mpeg2_profile: String,
    pub mpeg2_level: String,
    pub gop_size: u16,
    pub gop_refdist: u16,
    pub idr_interval: u16,
    pub target_usage: String,
    pub rc_method: String,
    pub qp: u16,
    pub qpi: u16,
    pub qpp: u16,
    pub qpb: u16,
    pub bitrate_max: u16,
    pub accuracy: u16,
    pub convergence: u16,
    pub num_slice: u16,
    pub num_ref_frame: u16,
    pub async_depth: u16,
}

impl Default for QsvEncoderConfig {
    fn default() -> Self {
        Self {
            force: false,
            software: false,
            h264_profile: "unspecified".to_string(),
            h264_level: "unspecified".to_string(),
            mpeg2_profile: "unspecified".to_string(),
            mpeg2_level: "unspecified".to_string(),
            gop_size: 32,
            gop_refdist: 4,
            idr_interval: 0,
            target_usage: "quality".to_string(),
            rc_method: "vbr".to_string(),
            qp: 0,
            qpi: 0,
            qpp: 0,
            qpb: 0,
            bitrate_max: 0,
            accuracy: 0,
            convergence: 0,
            num_slice: 0,
            num_ref_frame: 0,
            async_depth: 4,
        }
    }
}

/// Frame metadata descriptor (`mfxFrameInfo`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxFrameInfo {
    pub fourcc: u32,
    pub chroma_format: u16,
    pub width: u16,
    pub height: u16,
    pub crop_x: u16,
    pub crop_y: u16,
    pub crop_w: u16,
    pub crop_h: u16,
    pub frame_rate_ext_n: u32,
    pub frame_rate_ext_d: u32,
    pub aspect_ratio_w: u16,
    pub aspect_ratio_h: u16,
    pub pic_struct: u16,
    pub bit_depth_luma: u16,
    pub bit_depth_chroma: u16,
}

/// Frame surface data (`mfxFrameData`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxFrameData {
    pub pitch_low: u16,
    pub locked: u16,
    pub time_stamp: i64,
    pub y_plane: Vec<u8>,
    pub uv_plane: Vec<u8>,
}

/// Surface wrapper (`mfxFrameSurface1`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxFrameSurface1 {
    pub info: MfxFrameInfo,
    pub data: MfxFrameData,
}

/// Frame pool entry (`QSVFrame`).
#[derive(Debug, Clone, Default)]
pub struct QsvFrame {
    pub pic: Option<QsvInputPicture>,
    pub surface: MfxFrameSurface1,
    pub used: bool,
}

/// Coding option extension (`mfxExtCodingOption`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MfxExtCodingOption {
    pub buffer_id: u32,
    pub pic_timing_sei: u16,
}

impl Default for MfxExtCodingOption {
    fn default() -> Self {
        Self {
            buffer_id: MFX_EXTBUFF_CODING_OPTION,
            pic_timing_sei: MFX_CODINGOPTION_ON,
        }
    }
}

/// Coding option 2 extension (`mfxExtCodingOption2`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MfxExtCodingOption2 {
    pub buffer_id: u32,
}

impl Default for MfxExtCodingOption2 {
    fn default() -> Self {
        Self {
            buffer_id: MFX_EXTBUFF_CODING_OPTION2,
        }
    }
}

/// SPS/PPS header extraction buffer (`mfxExtCodingOptionSPSPPS`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MfxExtCodingOptionSpsPps {
    pub buffer_id: u32,
    pub sps_buffer: Vec<u8>,
    pub pps_buffer: Vec<u8>,
}

impl Default for MfxExtCodingOptionSpsPps {
    fn default() -> Self {
        Self {
            buffer_id: MFX_EXTBUFF_CODING_OPTION_SPSPPS,
            sps_buffer: Vec::new(),
            pps_buffer: Vec::new(),
        }
    }
}

/// Media SDK codec parameters (`mfxInfoMFX`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxInfoMfx {
    pub codec_id: u32,
    pub codec_profile: u16,
    pub codec_level: u16,
    pub target_usage: u16,
    pub gop_pic_size: u16,
    pub gop_ref_dist: u16,
    pub gop_opt_flag: u16,
    pub idr_interval: u16,
    pub rate_control_method: u16,
    pub target_kbps: u16,
    pub max_kbps: u16,
    pub qpi: u16,
    pub qpp: u16,
    pub qpb: u16,
    pub accuracy: u16,
    pub convergence: u16,
    pub num_slice: u16,
    pub num_ref_frame: u16,
    pub buffer_size_in_kb: u16,
    pub frame_info: MfxFrameInfo,
}

/// Full video parameter structure (`mfxVideoParam`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxVideoParam {
    pub async_depth: u16,
    pub io_pattern: u16,
    pub mfx: MfxInfoMfx,
    pub coding_option: MfxExtCodingOption,
    pub coding_option2: Option<MfxExtCodingOption2>,
    pub sps_pps: Option<MfxExtCodingOptionSpsPps>,
}

/// Surface allocation request (`mfxFrameAllocRequest`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxFrameAllocRequest {
    pub info: MfxFrameInfo,
    pub num_frame_min: u16,
    pub num_frame_suggested: u16,
    pub alloc_type: u16,
}

/// Encoded bitstream payload (`mfxBitstream`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MfxBitstream {
    pub decode_time_stamp: i64,
    pub time_stamp: i64,
    pub data: Vec<u8>,
    pub data_offset: usize,
    pub data_length: usize,
    pub max_length: usize,
    pub frame_type: u16,
}

/// Opaque async synchronization token (`mfxSyncPoint`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct MfxSyncPoint(pub u64);

/// Queued asynchronous encode task (`async_task_t`).
#[derive(Debug, Clone)]
pub struct AsyncTask {
    pub bs: MfxBitstream,
    pub syncp: MfxSyncPoint,
    pub block: VlcFrame,
}

/// Align `val` up to the next multiple of `align` (power of two), matching `vlc_align`.
pub const fn vlc_align(val: u32, align: u32) -> u32 {
    if align == 0 {
        val
    } else {
        (val + align - 1) & !(align - 1)
    }
}

/// Convert 90 kHz MPEG/QSV timestamp to VLC ticks (`FROM_SCALE_NZ`).
pub const fn from_scale_nz(ts_90khz: i64) -> VlcTick {
    ts_90khz.saturating_mul(100) / 9
}

/// Convert VLC ticks to 90 kHz MPEG/QSV timestamp (`TO_SCALE_NZ`).
pub const fn to_scale_nz(ticks: VlcTick) -> i64 {
    ticks.saturating_mul(9) / 100
}

/// Compute frame duration in VLC ticks from samples/framerate (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        0
    } else {
        (samples as i64).saturating_mul(CLOCK_FREQ) / (rate as i64)
    }
}

/// Look up an enum/constant value in a QSV option table (`qsv_params_get_value`).
///
/// Returns the matched constant or the first (default) table entry when `sel` is `None`
/// or unrecognized.
pub fn qsv_params_get_value(table: &[(&str, u16)], sel: Option<&str>) -> u16 {
    if table.is_empty() {
        return 0;
    }
    let Some(s) = sel else {
        return table[0].1;
    };
    for &(name, value) in table {
        if s == name {
            return value;
        }
    }
    table[0].1
}

/// Map Intel Media SDK frame type bitmask to VLC block flags (`qsv_set_block_flags`).
pub fn qsv_set_block_flags(block: &mut VlcFrame, frame_type: u16) {
    if frame_type & MFX_FRAMETYPE_IDR != 0 {
        block.flags = BLOCK_FLAG_TYPE_I;
    } else if (frame_type & MFX_FRAMETYPE_P != 0) || (frame_type & MFX_FRAMETYPE_I != 0) {
        block.flags = BLOCK_FLAG_TYPE_P;
    } else if frame_type & MFX_FRAMETYPE_B != 0 {
        block.flags = BLOCK_FLAG_TYPE_B;
    } else {
        block.flags = BLOCK_FLAG_TYPE_PB;
    }
}

/// Abstract Intel Media SDK / oneVPL backend session for pure-Rust execution & testing.
pub trait QsvBackend {
    fn query_impl(&self) -> u32;
    fn encode_query(&mut self, in_param: &MfxVideoParam) -> Result<MfxVideoParam, MfxStatus>;
    fn encode_query_io_surf(&mut self, param: &MfxVideoParam) -> Result<MfxFrameAllocRequest, MfxStatus>;
    fn encode_init(&mut self, param: &mut MfxVideoParam) -> MfxStatus;
    fn encode_get_video_param(&mut self, param: &mut MfxVideoParam) -> MfxStatus;
    fn encode_frame_async(
        &mut self,
        surface: Option<&mut MfxFrameSurface1>,
        bs: &mut MfxBitstream,
    ) -> Result<MfxSyncPoint, MfxStatus>;
    fn core_sync_operation(
        &mut self,
        syncp: MfxSyncPoint,
        wait_ms: u32,
        bs: &mut MfxBitstream,
    ) -> MfxStatus;
    fn encode_reset(&mut self, param: &MfxVideoParam) -> MfxStatus;
    fn encode_close(&mut self);
}

/// Pure-Rust software simulation backend implementing the QSV Media SDK contract.
#[derive(Debug, Default)]
pub struct SoftwareQsvBackend {
    pub impl_flags: u32,
    pub initialized: bool,
    pub params: MfxVideoParam,
    next_sync_id: u64,
    pending: Vec<(MfxSyncPoint, MfxBitstream)>,
    frame_counter: u64,
}

impl SoftwareQsvBackend {
    pub fn new(software: bool) -> Self {
        Self {
            impl_flags: if software { MFX_IMPL_SOFTWARE } else { MFX_IMPL_HARDWARE },
            initialized: false,
            params: MfxVideoParam::default(),
            next_sync_id: 1,
            pending: Vec::new(),
            frame_counter: 0,
        }
    }
}

impl QsvBackend for SoftwareQsvBackend {
    fn query_impl(&self) -> u32 {
        self.impl_flags
    }

    fn encode_query(&mut self, in_param: &MfxVideoParam) -> Result<MfxVideoParam, MfxStatus> {
        let mut out = in_param.clone();
        if out.mfx.codec_id != MFX_CODEC_AVC && out.mfx.codec_id != MFX_CODEC_MPEG2 {
            return Err(MfxStatus::ErrUnsupported);
        }
        if out.mfx.codec_id == MFX_CODEC_MPEG2 && out.mfx.rate_control_method == MFX_RATECONTROL_CQP {
            return Err(MfxStatus::ErrUnsupported);
        }
        if out.mfx.buffer_size_in_kb == 0 {
            let w = out.mfx.frame_info.width.max(16) as u32;
            let h = out.mfx.frame_info.height.max(32) as u32;
            out.mfx.buffer_size_in_kb = ((w * h) / 1024).clamp(64, 4096) as u16;
        }
        if out.async_depth == 0 {
            out.async_depth = 1;
        }
        Ok(out)
    }

    fn encode_query_io_surf(&mut self, param: &MfxVideoParam) -> Result<MfxFrameAllocRequest, MfxStatus> {
        let min_surf = param.async_depth.max(1) + 2;
        Ok(MfxFrameAllocRequest {
            info: param.mfx.frame_info.clone(),
            num_frame_min: min_surf,
            num_frame_suggested: min_surf + 2,
            alloc_type: param.io_pattern,
        })
    }

    fn encode_init(&mut self, param: &mut MfxVideoParam) -> MfxStatus {
        if param.mfx.frame_info.width == 0 || param.mfx.frame_info.height == 0 {
            return MfxStatus::ErrInvalidVideoParam;
        }
        if param.mfx.buffer_size_in_kb == 0 {
            param.mfx.buffer_size_in_kb = 256;
        }
        self.params = param.clone();
        self.initialized = true;
        MfxStatus::None
    }

    fn encode_get_video_param(&mut self, param: &mut MfxVideoParam) -> MfxStatus {
        if !self.initialized {
            return MfxStatus::ErrNotInitialized;
        }
        if let Some(sps_pps) = param.sps_pps.as_mut() {
            if param.mfx.codec_id == MFX_CODEC_AVC {
                sps_pps.sps_buffer = vec![0x00, 0x00, 0x00, 0x01, 0x67, 0x42, 0x00, 0x1e];
                sps_pps.pps_buffer = vec![0x00, 0x00, 0x00, 0x01, 0x68, 0xce, 0x3c, 0x80];
            } else {
                sps_pps.sps_buffer = vec![0x00, 0x00, 0x01, 0xb3];
                sps_pps.pps_buffer.clear();
            }
        }
        MfxStatus::None
    }

    fn encode_frame_async(
        &mut self,
        surface: Option<&mut MfxFrameSurface1>,
        bs: &mut MfxBitstream,
    ) -> Result<MfxSyncPoint, MfxStatus> {
        if !self.initialized {
            return Err(MfxStatus::ErrNotInitialized);
        }
        let Some(surf) = surface else {
            return Err(MfxStatus::ErrMoreData);
        };

        let idx = self.frame_counter;
        self.frame_counter += 1;

        let gop = self.params.mfx.gop_pic_size.max(1) as u64;
        let ref_dist = self.params.mfx.gop_ref_dist.max(1) as u64;
        let frame_type = if idx % gop == 0 {
            MFX_FRAMETYPE_I | MFX_FRAMETYPE_IDR | MFX_FRAMETYPE_REF
        } else if idx % ref_dist == 0 {
            MFX_FRAMETYPE_P | MFX_FRAMETYPE_REF
        } else {
            MFX_FRAMETYPE_B
        };

        let mut payload = Vec::with_capacity(16);
        payload.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);
        payload.push(if frame_type & MFX_FRAMETYPE_IDR != 0 { 0x65 } else { 0x41 });
        payload.extend_from_slice(&idx.to_be_bytes());
        let copy_len = payload.len().min(bs.max_length);

        let syncp = MfxSyncPoint(self.next_sync_id);
        self.next_sync_id += 1;

        let mut completed = MfxBitstream::default();
        completed.time_stamp = surf.data.time_stamp;
        completed.decode_time_stamp = surf.data.time_stamp;
        completed.frame_type = frame_type;
        completed.data_offset = 0;
        completed.data_length = copy_len;
        completed.data = payload[..copy_len].to_vec();

        self.pending.push((syncp, completed));
        Ok(syncp)
    }

    fn core_sync_operation(
        &mut self,
        syncp: MfxSyncPoint,
        _wait_ms: u32,
        bs: &mut MfxBitstream,
    ) -> MfxStatus {
        let Some(pos) = self.pending.iter().position(|(sp, _)| *sp == syncp) else {
            return MfxStatus::ErrNotFound;
        };
        let (_, completed) = self.pending.remove(pos);
        bs.time_stamp = completed.time_stamp;
        bs.decode_time_stamp = completed.decode_time_stamp;
        bs.frame_type = completed.frame_type;
        bs.data_offset = completed.data_offset;
        bs.data_length = completed.data_length;
        if bs.data.len() < completed.data.len() {
            bs.data.resize(completed.data.len(), 0);
        }
        bs.data[..completed.data.len()].copy_from_slice(&completed.data);
        MfxStatus::None
    }

    fn encode_reset(&mut self, param: &MfxVideoParam) -> MfxStatus {
        self.params = param.clone();
        self.pending.clear();
        MfxStatus::None
    }

    fn encode_close(&mut self) {
        self.initialized = false;
        self.pending.clear();
    }
}

/// Intel QuickSync Video encoder state (`encoder_sys_t`).
pub struct QsvEncoder<B: QsvBackend> {
    pub backend: B,
    pub fmt_in: QsvEsFormat,
    pub fmt_out: QsvEsFormat,
    pub params: MfxVideoParam,
    pub work_frames: Vec<QsvFrame>,
    pub dts_warn_counter: u64,
    pub busy_warn_counter: u64,
    pub async_depth: usize,
    pub packets: VecDeque<AsyncTask>,
    pub offset_pts: VlcTick,
    pub last_dts: VlcTick,
    pub warnings: Vec<String>,
}

impl<B: QsvBackend> QsvEncoder<B> {
    /// Open and initialize the QuickSync encoder (`Open`).
    pub fn open(
        mut backend: B,
        cfg: &QsvEncoderConfig,
        mut fmt_in: QsvEsFormat,
        mut fmt_out: QsvEsFormat,
    ) -> VlcResult<Self> {
        if fmt_out.codec != VLC_CODEC_H264 && fmt_out.codec != VLC_CODEC_MPGV && !cfg.force {
            return Err(VlcError::Unsupported(format!(
                "unsupported output codec {}",
                fmt_out.codec
            )));
        }

        if fmt_in.video.visible_height == 0
            || fmt_in.video.visible_width == 0
            || fmt_in.video.frame_rate == 0
            || fmt_in.video.frame_rate_base == 0
        {
            return Err(VlcError::InvalidArg(
                "Framerate and picture dimensions must be non-zero".to_string(),
            ));
        }

        let impl_flags = backend.query_impl();
        if !cfg.software && (impl_flags & MFX_IMPL_SOFTWARE) != 0 && (impl_flags & MFX_IMPL_HARDWARE) == 0 {
            return Err(VlcError::Unsupported(
                "No hardware implementation found and software mode disabled".to_string(),
            ));
        }

        let mut params = MfxVideoParam::default();
        params.mfx.frame_info = MfxFrameInfo {
            frame_rate_ext_n: fmt_in.video.frame_rate,
            frame_rate_ext_d: fmt_in.video.frame_rate_base,
            fourcc: MFX_FOURCC_NV12,
            chroma_format: MFX_CHROMAFORMAT_YUV420,
            width: vlc_align(fmt_in.video.width, 16) as u16,
            height: vlc_align(fmt_in.video.height, 32) as u16,
            crop_x: 0,
            crop_y: 0,
            crop_w: fmt_in.video.visible_width as u16,
            crop_h: fmt_in.video.visible_height as u16,
            pic_struct: MFX_PICSTRUCT_PROGRESSIVE,
            // Mirrors upstream qsv.c lines 514-515.
            aspect_ratio_h: fmt_in.video.sar_num as u16,
            aspect_ratio_w: fmt_in.video.sar_den as u16,
            bit_depth_chroma: 8,
            bit_depth_luma: 8,
        };

        params.io_pattern = MFX_IOPATTERN_OUT_SYSTEM_MEMORY | MFX_IOPATTERN_IN_SYSTEM_MEMORY;
        params.async_depth = cfg.async_depth.clamp(1, 32);
        params.mfx.gop_opt_flag = 1;
        params.mfx.gop_pic_size = cfg.gop_size;
        params.mfx.gop_ref_dist = cfg.gop_refdist;
        params.mfx.idr_interval = cfg.idr_interval;
        params.mfx.num_slice = cfg.num_slice;
        params.mfx.num_ref_frame = cfg.num_ref_frame;
        params.mfx.target_usage =
            qsv_params_get_value(TARGET_USAGE_OPTIONS, Some(cfg.target_usage.as_str()));

        if fmt_out.codec == VLC_CODEC_H264 {
            params.mfx.codec_id = MFX_CODEC_AVC;
            params.mfx.codec_profile =
                qsv_params_get_value(PROFILE_H264_OPTIONS, Some(cfg.h264_profile.as_str()));
            params.mfx.codec_level =
                qsv_params_get_value(LEVEL_H264_OPTIONS, Some(cfg.h264_level.as_str()));
        } else {
            params.mfx.codec_id = MFX_CODEC_MPEG2;
            params.mfx.codec_profile =
                qsv_params_get_value(PROFILE_MPEG2_OPTIONS, Some(cfg.mpeg2_profile.as_str()));
            params.mfx.codec_level =
                qsv_params_get_value(LEVEL_MPEG2_OPTIONS, Some(cfg.mpeg2_level.as_str()));
        }

        params.mfx.rate_control_method =
            qsv_params_get_value(RC_METHOD_OPTIONS, Some(cfg.rc_method.as_str()));

        if params.mfx.rate_control_method == MFX_RATECONTROL_CQP {
            params.mfx.qpi = cfg.qp.min(51);
            params.mfx.qpp = cfg.qp.min(51);
            params.mfx.qpb = cfg.qp.min(51);
            if cfg.qpi != 0 {
                params.mfx.qpi = cfg.qpi.min(51);
            }
            if cfg.qpb != 0 {
                params.mfx.qpb = cfg.qpb.min(51);
            }
            if cfg.qpp != 0 {
                params.mfx.qpp = cfg.qpp.min(51);
            }
        } else {
            params.mfx.target_kbps = if fmt_out.bitrate == 0 {
                QSV_BITRATE_DEFAULT
            } else {
                (fmt_out.bitrate / 1000) as u16
            };

            if params.mfx.rate_control_method == MFX_RATECONTROL_AVBR {
                params.mfx.accuracy = cfg.accuracy.min(100);
                params.mfx.convergence = cfg.convergence;
            } else if params.mfx.rate_control_method == MFX_RATECONTROL_VBR {
                params.mfx.max_kbps = cfg.bitrate_max;
            }
        }

        let param_out = backend.encode_query(&params).map_err(|sts| {
            VlcError::Generic(format!("Unsupported encoding parameters ({sts:?})"))
        })?;

        if params.mfx.rate_control_method != param_out.mfx.rate_control_method {
            return Err(VlcError::Generic(format!(
                "Unsupported control method {} got {}",
                params.mfx.rate_control_method, param_out.mfx.rate_control_method
            )));
        }

        params = backend.encode_query(&params).map_err(|sts| {
            VlcError::Generic(format!("Error querying encoder params ({sts:?})"))
        })?;

        let _alloc_request = backend.encode_query_io_surf(&params).map_err(|sts| {
            VlcError::Generic(format!("Failed to query for allocation ({sts:?})"))
        })?;

        params.coding_option = MfxExtCodingOption::default();
        params.coding_option2 = Some(MfxExtCodingOption2::default());

        let init_sts = backend.encode_init(&mut params);
        if init_sts.is_error() {
            return Err(VlcError::Generic(format!(
                "Unable to initialize video encoder ({init_sts:?})"
            )));
        }

        params.sps_pps = Some(MfxExtCodingOptionSpsPps::default());
        let _ = backend.encode_get_video_param(&mut params);

        if let Some(ref sps_pps) = params.sps_pps {
            let mut extra = Vec::with_capacity(sps_pps.sps_buffer.len() + sps_pps.pps_buffer.len());
            extra.extend_from_slice(&sps_pps.sps_buffer);
            extra.extend_from_slice(&sps_pps.pps_buffer);
            fmt_out.extra = extra;
        }

        let async_depth = params.async_depth.max(1) as usize;
        fmt_in.codec = VLC_CODEC_NV12;
        fmt_in.video.chroma = VLC_CODEC_NV12;
        fmt_in.video.width = params.mfx.frame_info.width as u32;
        fmt_in.video.height = params.mfx.frame_info.height as u32;

        Ok(Self {
            backend,
            fmt_in,
            fmt_out,
            params,
            work_frames: Vec::with_capacity(QSV_INPUT_POOL_SIZE),
            dts_warn_counter: 0,
            busy_warn_counter: 0,
            async_depth,
            packets: VecDeque::new(),
            offset_pts: 0,
            last_dts: 0,
            warnings: Vec::new(),
        })
    }

    /// Release unused surfaces from the internal frame pool (`clear_unused_frames`).
    pub fn clear_unused_frames(&mut self) {
        for frame in &mut self.work_frames {
            if frame.used && frame.surface.data.locked == 0 {
                frame.pic = None;
                frame.used = false;
            }
        }
    }

    /// Acquire a free frame slot from the pool, growing if needed (`get_free_frame`).
    fn get_free_frame(&mut self) -> usize {
        self.clear_unused_frames();
        if let Some(idx) = self.work_frames.iter().position(|f| !f.used) {
            self.work_frames[idx].used = true;
            return idx;
        }
        self.work_frames.push(QsvFrame {
            pic: None,
            surface: MfxFrameSurface1::default(),
            used: true,
        });
        self.work_frames.len() - 1
    }

    /// Prepare a picture into a QSV surface (`submit_frame`).
    fn submit_frame(&mut self, pic: &QsvInputPicture) -> VlcResult<usize> {
        let expected_y = (pic.y_pitch as usize)
            .checked_mul(self.fmt_in.video.height as usize)
            .unwrap_or(0);
        if pic.y_plane.len() < expected_y && expected_y > 0 {
            return Err(VlcError::InvalidArg(
                "Input picture Y plane smaller than aligned frame height".to_string(),
            ));
        }

        let idx = self.get_free_frame();
        let mut info = self.params.mfx.frame_info.clone();
        info.pic_struct = if pic.progressive {
            MFX_PICSTRUCT_PROGRESSIVE
        } else if pic.top_field_first {
            MFX_PICSTRUCT_FIELD_TFF
        } else {
            MFX_PICSTRUCT_FIELD_BFF
        };

        let frame = &mut self.work_frames[idx];
        frame.pic = Some(pic.clone());
        frame.surface.info = info;
        frame.surface.data.pitch_low = pic.y_pitch;
        frame.surface.data.y_plane = pic.y_plane.clone();
        frame.surface.data.uv_plane = pic.uv_plane.clone();
        frame.surface.data.time_stamp = to_scale_nz(pic.date - self.offset_pts);

        Ok(idx)
    }

    /// Set block PTS/DTS from Media SDK bitstream (`qsv_set_block_ts`).
    fn set_block_ts(&mut self, block: &mut VlcFrame, bs: &MfxBitstream) {
        block.pts = from_scale_nz(bs.time_stamp) + self.offset_pts;
        block.dts = from_scale_nz(bs.decode_time_stamp) + self.offset_pts;

        if bs.decode_time_stamp == 0 || bs.decode_time_stamp > bs.time_stamp {
            if self.dts_warn_counter % 16 == 0 {
                self.warnings.push(
                    "Encode returning empty DTS or DTS > PTS. Your stream will be invalid."
                        .to_string(),
                );
            }
            self.dts_warn_counter += 1;
        }
    }

    /// Synchronize an asynchronous encode task into a `VlcFrame` (`qsv_synchronize_block`).
    fn synchronize_block(&mut self, mut task: AsyncTask) -> Option<VlcFrame> {
        let mut sts;
        loop {
            sts = self
                .backend
                .core_sync_operation(task.syncp, QSV_SYNCPOINT_WAIT_MS, &mut task.bs);
            if sts != MfxStatus::WrnInExecution {
                break;
            }
        }

        if sts != MfxStatus::None || task.bs.data_length == 0 {
            return None;
        }

        let start = task.bs.data_offset.min(task.bs.data.len());
        let end = start.saturating_add(task.bs.data_length).min(task.bs.data.len());
        let mut block = task.block;
        block.data = task.bs.data[start..end].to_vec();

        self.set_block_ts(&mut block, &task.bs);
        qsv_set_block_flags(&mut block, task.bs.frame_type);

        block.length = vlc_tick_from_samples(
            self.fmt_in.video.frame_rate_base,
            self.fmt_in.video.frame_rate,
        );

        // Buggy DTS workaround matching upstream qsv.c line 765.
        if task.bs.decode_time_stamp < -10000 {
            block.dts = self.last_dts + block.length;
        }
        self.last_dts = block.dts;

        Some(block)
    }

    /// Submit one picture (or `None` to drain) into the async pipeline (`encode_frame`).
    fn encode_frame(&mut self, pic: Option<&QsvInputPicture>) -> Option<AsyncTask> {
        let frame_idx = if let Some(p) = pic {
            if self.offset_pts == 0 {
                self.offset_pts = p.date;
            }
            self.submit_frame(p).ok()?
        } else {
            usize::MAX
        };

        let buf_len = (self.params.mfx.buffer_size_in_kb as usize).saturating_mul(1000);
        let block = VlcFrame::new(Vec::with_capacity(buf_len));
        let mut bs = MfxBitstream {
            max_length: buf_len,
            data: vec![0u8; buf_len],
            ..MfxBitstream::default()
        };

        let mut retry_limit = 64u32;
        let result = loop {
            let res = if frame_idx != usize::MAX {
                let surf = &mut self.work_frames[frame_idx].surface;
                self.backend.encode_frame_async(Some(surf), &mut bs)
            } else {
                self.backend.encode_frame_async(None, &mut bs)
            };

            match res {
                Err(sts @ (MfxStatus::WrnDeviceBusy | MfxStatus::WrnInExecution)) => {
                    if self.busy_warn_counter % 16 == 0 {
                        self.warnings
                            .push(format!("Device is busy, let's wait and retry {sts:?}"));
                    }
                    self.busy_warn_counter += 1;
                    retry_limit = retry_limit.saturating_sub(1);
                    if retry_limit == 0 {
                        break Err(sts);
                    }
                }
                other => break other,
            }
        };

        match result {
            Ok(syncp) => Some(AsyncTask { bs, syncp, block }),
            Err(MfxStatus::ErrMoreData) => None,
            Err(sts) if sts.is_error() => {
                let _ = self.backend.encode_reset(&self.params);
                None
            }
            Err(_) => None,
        }
    }

    /// Encode a single video picture, or pass `None` to flush queued frames (`Encode`).
    ///
    /// Implements the 3-phase QSV encoding pipeline:
    /// 1. Feed up to `async_depth + 1` tasks into the FIFO.
    /// 2. Synchronize the oldest task on each subsequent frame.
    /// 3. Drain remaining tasks when `pic` is `None`.
    pub fn encode(&mut self, pic: Option<&QsvInputPicture>) -> Option<VlcFrame> {
        if let Some(p) = pic {
            if let Some(task) = self.encode_frame(Some(p)) {
                self.packets.push_back(task);
            }
        }

        let fifo_count = self.packets.len();
        let should_sync = fifo_count == self.async_depth + 1 || (pic.is_none() && fifo_count > 0);
        if should_sync {
            if let Some(task) = self.packets.pop_front() {
                return self.synchronize_block(task);
            }
        }

        None
    }

    /// Close the encoder and drain pending tasks (`Close` / `delete_sys`).
    pub fn close(mut self) {
        self.packets.clear();
        self.work_frames.clear();
        self.backend.encode_close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_formats() -> (QsvEsFormat, QsvEsFormat) {
        let fmt_in = QsvEsFormat {
            codec: VLC_CODEC_NV12,
            bitrate: 0,
            video: QsvVideoFormat {
                chroma: VLC_CODEC_NV12,
                width: 1920,
                height: 1080,
                visible_width: 1920,
                visible_height: 1080,
                frame_rate: 30,
                frame_rate_base: 1,
                sar_num: 1,
                sar_den: 1,
            },
            extra: Vec::new(),
        };
        let fmt_out = QsvEsFormat {
            codec: VLC_CODEC_H264,
            bitrate: 4_000_000,
            video: QsvVideoFormat::default(),
            extra: Vec::new(),
        };
        (fmt_in, fmt_out)
    }

    #[test]
    fn option_lookup_and_timestamp_scaling() {
        assert_eq!(
            qsv_params_get_value(PROFILE_H264_OPTIONS, Some("high")),
            MFX_PROFILE_AVC_HIGH
        );
        assert_eq!(
            qsv_params_get_value(PROFILE_H264_OPTIONS, Some("nonexistent")),
            MFX_PROFILE_UNKNOWN
        );
        assert_eq!(qsv_params_get_value(RC_METHOD_OPTIONS, None), MFX_RATECONTROL_CBR);
        assert_eq!(vlc_align(1080, 32), 1088);
        assert_eq!(vlc_align(1920, 16), 1920);

        let ticks = vlc_tick_from_ms(1000);
        assert_eq!(to_scale_nz(ticks), 90_000);
        assert_eq!(from_scale_nz(90_000), ticks);
    }

    #[test]
    fn block_flags_mapping() {
        let mut frame = VlcFrame::new(Vec::new());
        qsv_set_block_flags(&mut frame, MFX_FRAMETYPE_I | MFX_FRAMETYPE_IDR);
        assert_eq!(frame.flags, BLOCK_FLAG_TYPE_I);

        qsv_set_block_flags(&mut frame, MFX_FRAMETYPE_P);
        assert_eq!(frame.flags, BLOCK_FLAG_TYPE_P);

        qsv_set_block_flags(&mut frame, MFX_FRAMETYPE_B);
        assert_eq!(frame.flags, BLOCK_FLAG_TYPE_B);

        qsv_set_block_flags(&mut frame, MFX_FRAMETYPE_UNKNOWN);
        assert_eq!(frame.flags, BLOCK_FLAG_TYPE_PB);
    }

    #[test]
    fn open_encode_and_flush_pipeline() {
        let (fmt_in, fmt_out) = sample_formats();
        let cfg = QsvEncoderConfig {
            software: true,
            async_depth: 2,
            gop_size: 4,
            gop_refdist: 2,
            ..QsvEncoderConfig::default()
        };
        let backend = SoftwareQsvBackend::new(true);
        let mut enc = QsvEncoder::open(backend, &cfg, fmt_in, fmt_out).expect("open succeeds");

        assert_eq!(enc.fmt_in.video.width, 1920);
        assert_eq!(enc.fmt_in.video.height, 1088);
        assert!(!enc.fmt_out.extra.is_empty());

        let pic_base = QsvInputPicture {
            date: vlc_tick_from_ms(1000),
            progressive: true,
            top_field_first: true,
            y_pitch: 1920,
            uv_pitch: 1920,
            y_plane: vec![16; 1920 * 1088],
            uv_plane: vec![128; 1920 * 544],
        };

        let mut outputs = Vec::new();
        for i in 0..4 {
            let mut pic = pic_base.clone();
            pic.date = vlc_tick_from_ms(1000 + i * 33);
            if let Some(pkt) = enc.encode(Some(&pic)) {
                outputs.push(pkt);
            }
        }
        while let Some(pkt) = enc.encode(None) {
            outputs.push(pkt);
        }

        assert_eq!(outputs.len(), 4);
        assert_eq!(outputs[0].flags, BLOCK_FLAG_TYPE_I);
        assert_eq!(outputs[0].pts, vlc_tick_from_ms(1000));
        enc.close();
    }

    #[test]
    fn open_rejects_zero_dimensions_and_disabled_software() {
        let (mut fmt_in, fmt_out) = sample_formats();
        fmt_in.video.visible_width = 0;
        let cfg = QsvEncoderConfig {
            software: true,
            ..QsvEncoderConfig::default()
        };
        let err = QsvEncoder::open(SoftwareQsvBackend::new(true), &cfg, fmt_in, fmt_out)
            .err()
            .expect("zero dimension rejected");
        assert!(matches!(err, VlcError::InvalidArg(_)));

        let (fmt_in2, fmt_out2) = sample_formats();
        let cfg_hw_only = QsvEncoderConfig {
            software: false,
            ..QsvEncoderConfig::default()
        };
        let err2 = QsvEncoder::open(SoftwareQsvBackend::new(true), &cfg_hw_only, fmt_in2, fmt_out2)
            .err()
            .expect("software fallback rejected when disabled");
        assert!(matches!(err2, VlcError::Unsupported(_)));
    }
}
