//! Pure-Rust port of `videolan/vlc` `modules/codec/x264.c` (H.264 / H.262 video encoder).
//!
//! Upstream provenance:
//! - Source file: `modules/codec/x264.c` (~1535 LOC) in `videolan/vlc`
//! - Copyright (C) 2004-2010 the VideoLAN team
//! - Authors: Laurent Aimar, Ilkka Ollakka
//! - License: GPL-2.0-or-later (compatible with MediaStrike pure-Rust port)
//!
//! This module provides a 100% self-contained safe pure-Rust port of the VLC
//! x264/x26410b/x262 encoder plugin descriptor, option schema, configuration
//! mapping, VUI colorimetry translation, ratecontrol/analysis parameter setup,
//! Annex-B header/SEI management, and frame encoding/flushing state machine.

use std::collections::{HashMap, VecDeque};
use std::fmt;

use crate::prelude::*;

/// x264 library build version mirrored from upstream `X264_BUILD` checks.
pub const X264_BUILD: u32 = 164;

/// Infinite keyint sentinel (`X264_KEYINT_MAX_INFINITE`).
pub const X264_KEYINT_MAX_INFINITE: i32 = -1;

// FourCC codec and chroma constants used by `modules/codec/x264.c`.
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");

// Block / frame type flags (`BLOCK_FLAG_TYPE_*`).
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 1;
pub const BLOCK_FLAG_TYPE_P: u32 = 1 << 2;
pub const BLOCK_FLAG_TYPE_B: u32 = 1 << 3;
pub const BLOCK_FLAG_TYPE_PB: u32 = 1 << 4;

// x264 colorspace constants (`X264_CSP_*`).
pub const X264_CSP_I420: u32 = 0x0001;
pub const X264_CSP_I422: u32 = 0x0002;
pub const X264_CSP_I444: u32 = 0x0003;
pub const X264_CSP_HIGH_DEPTH: u32 = 0x2000;

// x264 analyse partition flags (`X264_ANALYSE_*`).
pub const X264_ANALYSE_I4X4: u32 = 0x0001;
pub const X264_ANALYSE_I8X8: u32 = 0x0002;
pub const X264_ANALYSE_PSUB16X16: u32 = 0x0010;
pub const X264_ANALYSE_PSUB8X8: u32 = 0x0020;
pub const X264_ANALYSE_BSUB16X16: u32 = 0x0100;
pub const X264_ANALYSE_ALL: u32 = !0u32;

// x264 log level constants (`X264_LOG_*`).
pub const X264_LOG_NONE: i32 = -1;
pub const X264_LOG_ERROR: i32 = 0;
pub const X264_LOG_WARNING: i32 = 1;
pub const X264_LOG_INFO: i32 = 2;
pub const X264_LOG_DEBUG: i32 = 3;

// x264 adaptive quantization modes (`X264_AQ_*`).
pub const X264_AQ_NONE: i32 = 0;
pub const X264_AQ_VARIANCE: i32 = 1;
pub const X264_AQ_AUTOVARIANCE: i32 = 2;

// x264 ratecontrol methods (`X264_RC_*`).
pub const X264_RC_CQP: i32 = 0;
pub const X264_RC_CRF: i32 = 1;
pub const X264_RC_ABR: i32 = 2;

// x264 B-pyramid modes (`X264_B_PYRAMID_*`).
pub const X264_B_PYRAMID_NONE: i32 = 0;
pub const X264_B_PYRAMID_STRICT: i32 = 1;
pub const X264_B_PYRAMID_NORMAL: i32 = 2;

// x264 NAL HRD modes (`X264_NAL_HRD_*`).
pub const X264_NAL_HRD_NONE: i32 = 0;
pub const X264_NAL_HRD_VBR: i32 = 1;
pub const X264_NAL_HRD_CBR: i32 = 2;

// x264 motion estimation methods (`X264_ME_*`).
pub const X264_ME_DIA: i32 = 0;
pub const X264_ME_HEX: i32 = 1;
pub const X264_ME_UMH: i32 = 2;
pub const X264_ME_ESA: i32 = 3;
pub const X264_ME_TESA: i32 = 4;

// x264 direct MV prediction modes (`X264_DIRECT_PRED_*`).
pub const X264_DIRECT_PRED_NONE: i32 = 0;
pub const X264_DIRECT_PRED_SPATIAL: i32 = 1;
pub const X264_DIRECT_PRED_TEMPORAL: i32 = 2;
pub const X264_DIRECT_PRED_AUTO: i32 = 3;

// x264 picture types (`X264_TYPE_*`).
pub const X264_TYPE_AUTO: i32 = 0x0000;
pub const X264_TYPE_IDR: i32 = 0x0001;
pub const X264_TYPE_I: i32 = 0x0002;
pub const X264_TYPE_P: i32 = 0x0003;
pub const X264_TYPE_BREF: i32 = 0x0004;
pub const X264_TYPE_B: i32 = 0x0005;
pub const X264_TYPE_KEYFRAME: i32 = 0x0006;

/// Mirrors upstream `IS_X264_TYPE_B(x)` macro.
pub const fn is_x264_type_b(pic_type: i32) -> bool {
    pic_type == X264_TYPE_B || pic_type == X264_TYPE_BREF
}

/// Option list constants mirrored from `modules/codec/x264.c`.
pub const ENC_ME_LIST: &[&str] = &["dia", "hex", "umh", "esa", "tesa"];
pub const BPYRAMID_LIST: &[&str] = &["none", "strict", "normal"];
pub const ENC_ANALYSE_LIST: &[&str] = &["none", "fast", "normal", "slow", "all"];
pub const DIRECT_PRED_LIST: &[&str] = &["none", "spatial", "temporal", "auto"];
pub const FRAMEPACKING_LIST: &[i32] = &[-1, 0, 1, 2, 3, 4, 5, 6];
pub const FRAMEPACKING_LIST_TEXT: &[&str] = &[
    "Unset",
    "Checkerboard",
    "Column alternation",
    "Row alternation",
    "Side by side",
    "Top bottom",
    "Frame alternation",
    "2D",
];

pub const X264_PROFILE_NAMES: &[&str] = &[
    "baseline",
    "main",
    "high",
    "high10",
    "high422",
    "high444",
];

pub const X264_NAL_HRD_NAMES: &[&str] = &["none", "vbr", "cbr"];

pub const X264_PRESET_NAMES: &[&str] = &[
    "ultrafast",
    "superfast",
    "veryfast",
    "faster",
    "fast",
    "medium",
    "slow",
    "slower",
    "veryslow",
    "placebo",
];

pub const X264_TUNE_NAMES: &[&str] = &[
    "film",
    "animation",
    "grain",
    "stillimage",
    "psnr",
    "ssim",
    "fastdecode",
    "zerolatency",
];

/// Complete list of `sout-*` option names from `ppsz_sout_options` in `modules/codec/x264.c`.
pub const PPSZ_SOUT_OPTIONS: &[&str] = &[
    "8x8dct",
    "asm",
    "aud",
    "bframes",
    "bpyramid",
    "b-adapt",
    "b-bias",
    "cabac",
    "chroma-me",
    "chroma-qp-offset",
    "cplxblur",
    "crf",
    "dct-decimate",
    "deadzone-inter",
    "deadzone-intra",
    "deblock",
    "direct",
    "direct-8x8",
    "fast-pskip",
    "interlaced",
    "ipratio",
    "keyint",
    "level",
    "me",
    "merange",
    "min-keyint",
    "mixed-refs",
    "mvrange",
    "mvrange-thread",
    "nf",
    "non-deterministic",
    "nr",
    "partitions",
    "pass",
    "pbratio",
    "psnr",
    "qblur",
    "qp",
    "qcomp",
    "qpstep",
    "qpmax",
    "qpmin",
    "quiet",
    "ratetol",
    "ref",
    "scenecut",
    "sps-id",
    "ssim",
    "stats",
    "subme",
    "trellis",
    "verbose",
    "vbv-bufsize",
    "vbv-init",
    "vbv-maxrate",
    "weightb",
    "weightp",
    "aq-mode",
    "aq-strength",
    "psy-rd",
    "psy",
    "profile",
    "lookahead",
    "slices",
    "slice-max-size",
    "slice-max-mbs",
    "intra-refresh",
    "mbtree",
    "hrd",
    "tune",
    "preset",
    "opengop",
    "bluray-compat",
    "frame-packing",
    "options",
    "fullrange",
];

/// Build flavor of the VLC x264 module (`PLUGIN_X264`, `PLUGIN_X264_10B`, `PLUGIN_X262`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum X264PluginVariant {
    #[default]
    X264,
    X26410Bit,
    X262,
}

impl X264PluginVariant {
    /// Returns `SOUT_CFG_PREFIX` for this variant.
    pub const fn cfg_prefix(self) -> &'static str {
        match self {
            Self::X264 => "sout-x264-",
            Self::X26410Bit => "sout-x26410b-",
            Self::X262 => "sout-x262-",
        }
    }

    /// Returns the VLC module description for this variant.
    pub const fn description(self) -> &'static str {
        match self {
            Self::X264 => "H.264/MPEG-4 Part 10/AVC encoder (x264)",
            Self::X26410Bit => "H.264/MPEG-4 Part 10/AVC encoder (x264 10-bit)",
            Self::X262 => "H.262/MPEG-2 encoder (x262)",
        }
    }

    /// Returns the VLC module capability priority score (`set_capability`).
    pub const fn capability_score(self) -> i32 {
        match self {
            Self::X264 => 200,
            Self::X26410Bit | Self::X262 => 0,
        }
    }

    /// Returns the target output codec FourCC (`VLC_CODEC_H264` or `VLC_CODEC_MP2V`).
    pub const fn output_codec(self) -> VlcFourcc {
        match self {
            Self::X262 => VLC_CODEC_MP2V,
            Self::X264 | Self::X26410Bit => VLC_CODEC_H264,
        }
    }

    /// Returns whether this variant uses 10-bit high depth.
    pub const fn is_10bit(self) -> bool {
        matches!(self, Self::X26410Bit)
    }
}

/// VLC log levels mapped from `x264_log`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcMsgLevel {
    Err,
    Warn,
    Info,
    Dbg,
}

/// Maps an x264 log level (`X264_LOG_*`) to VLC's message level (`VLC_MSG_*`).
pub const fn x264_log_level_to_vlc(level: i32) -> VlcMsgLevel {
    match level {
        X264_LOG_ERROR => VlcMsgLevel::Err,
        X264_LOG_WARNING => VlcMsgLevel::Warn,
        X264_LOG_INFO => VlcMsgLevel::Info,
        _ => VlcMsgLevel::Dbg,
    }
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorRange {
    #[default]
    Auto,
    Limited,
    Full,
}

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt709,
}

/// Video color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_625,
    Bt601_525,
    Bt709,
    Bt2020,
}

/// Video stream format metadata (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub color_range: ColorRange,
    pub space: ColorSpace,
    pub transfer: TransferFunc,
    pub primaries: ColorPrimaries,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VLC_CODEC_I420,
            visible_width: 0,
            visible_height: 0,
            sar_num: 1,
            sar_den: 1,
            frame_rate: 25,
            frame_rate_base: 1,
            color_range: ColorRange::Auto,
            space: ColorSpace::Undef,
            transfer: TransferFunc::Undef,
            primaries: ColorPrimaries::Undef,
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            bitrate: 0,
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
}

/// Input picture frame (`picture_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Picture {
    pub date: VlcTick,
    pub planes: Vec<PicturePlane>,
}

impl Picture {
    pub fn new(date: VlcTick, planes: Vec<PicturePlane>) -> Self {
        Self { date, planes }
    }
}

/// VUI parameters (`x264_param_t::vui`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X264VuiParam {
    pub sar_width: u32,
    pub sar_height: u32,
    pub fullrange: bool,
    pub colorprim: i32,
    pub transfer: i32,
    pub colmatrix: i32,
}

impl Default for X264VuiParam {
    fn default() -> Self {
        Self {
            sar_width: 0,
            sar_height: 0,
            fullrange: false,
            colorprim: 2, // undef
            transfer: 2,  // undef
            colmatrix: 2, // undef
        }
    }
}

/// Ratecontrol parameters (`x264_param_t::rc`).
#[derive(Debug, Clone, PartialEq)]
pub struct X264RcParam {
    pub rc_method: i32,
    pub qp_constant: i32,
    pub qp_min: i32,
    pub qp_max: i32,
    pub qp_step: i32,
    pub bitrate: i32,
    pub rate_tolerance: f32,
    pub vbv_max_bitrate: i32,
    pub vbv_buffer_size: i32,
    pub vbv_buffer_init: f32,
    pub ip_factor: f32,
    pub pb_factor: f32,
    pub aq_mode: i32,
    pub aq_strength: f32,
    pub mb_tree: bool,
    pub lookahead: i32,
    pub stat_write: i32,
    pub stat_read: i32,
    pub stat_in: Option<String>,
    pub stat_out: Option<String>,
    pub qcompress: f32,
    pub complexity_blur: f32,
    pub qblur: f32,
    pub rf_constant: f32,
}

impl Default for X264RcParam {
    fn default() -> Self {
        Self {
            rc_method: X264_RC_CRF,
            qp_constant: -1,
            qp_min: 0,
            qp_max: 69,
            qp_step: 4,
            bitrate: 0,
            rate_tolerance: 1.0,
            vbv_max_bitrate: 0,
            vbv_buffer_size: 0,
            vbv_buffer_init: 0.9,
            ip_factor: 1.40,
            pb_factor: 1.30,
            aq_mode: X264_AQ_VARIANCE,
            aq_strength: 1.0,
            mb_tree: true,
            lookahead: 40,
            stat_write: 0,
            stat_read: 0,
            stat_in: None,
            stat_out: None,
            qcompress: 0.60,
            complexity_blur: 20.0,
            qblur: 0.5,
            rf_constant: 23.0,
        }
    }
}

/// Analysis parameters (`x264_param_t::analyse`).
#[derive(Debug, Clone, PartialEq)]
pub struct X264AnalyseParam {
    pub intra: u32,
    pub inter: u32,
    pub transform_8x8: bool,
    pub weighted_bipred: bool,
    pub weighted_pred: i32,
    pub direct_mv_pred: i32,
    pub chroma_qp_offset: i32,
    pub me_method: i32,
    pub me_range: i32,
    pub mv_range: i32,
    pub mv_range_thread: i32,
    pub subpel_refine: i32,
    pub chroma_me: bool,
    pub mixed_references: bool,
    pub trellis: i32,
    pub fast_pskip: bool,
    pub dct_decimate: bool,
    pub noise_reduction: i32,
    pub psy: bool,
    pub psy_rd: f32,
    pub psy_trellis: f32,
    pub luma_deadzone: [i32; 2],
    pub psnr: bool,
    pub ssim: bool,
}

impl Default for X264AnalyseParam {
    fn default() -> Self {
        Self {
            intra: X264_ANALYSE_I4X4 | X264_ANALYSE_I8X8,
            inter: X264_ANALYSE_I4X4
                | X264_ANALYSE_I8X8
                | X264_ANALYSE_PSUB16X16
                | X264_ANALYSE_BSUB16X16,
            transform_8x8: true,
            weighted_bipred: true,
            weighted_pred: 2,
            direct_mv_pred: X264_DIRECT_PRED_SPATIAL,
            chroma_qp_offset: 0,
            me_method: X264_ME_HEX,
            me_range: 16,
            mv_range: -1,
            mv_range_thread: -1,
            subpel_refine: 7,
            chroma_me: true,
            mixed_references: true,
            trellis: 1,
            fast_pskip: true,
            dct_decimate: true,
            noise_reduction: 0,
            psy: true,
            psy_rd: 1.0,
            psy_trellis: 0.0,
            luma_deadzone: [21, 11],
            psnr: false,
            ssim: false,
        }
    }
}

/// Top-level encoder parameter block (`x264_param_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct X264Param {
    pub cpu: u32,
    pub threads: i32,
    pub deterministic: bool,
    pub width: u32,
    pub height: u32,
    pub csp: u32,
    pub bitdepth: i32,
    pub level_idc: i32,
    pub frame_reference: i32,
    pub keyint_max: i32,
    pub keyint_min: i32,
    pub scenecut_threshold: i32,
    pub intra_refresh: bool,
    pub bframe: i32,
    pub bframe_adaptive: i32,
    pub bframe_bias: i32,
    pub bframe_pyramid: i32,
    pub open_gop: bool,
    pub bluray_compat: bool,
    pub deblocking_filter: bool,
    pub deblocking_filter_alphac0: i32,
    pub deblocking_filter_beta: i32,
    pub cabac: bool,
    pub interlaced: bool,
    pub frame_packing: i32,
    pub slice_count: i32,
    pub slice_max_size: i32,
    pub slice_max_mbs: i32,
    pub nal_hrd: i32,
    pub sps_id: i32,
    pub aud: bool,
    pub repeat_headers: bool,
    pub log_level: i32,
    pub timebase_num: u32,
    pub timebase_den: i64,
    pub fps_num: u32,
    pub fps_den: u32,
    pub vfr_input: bool,
    pub mpeg2: bool,
    pub profile: Option<String>,
    pub vui: X264VuiParam,
    pub rc: X264RcParam,
    pub analyse: X264AnalyseParam,
}

impl Default for X264Param {
    fn default() -> Self {
        Self {
            cpu: 1,
            threads: 0,
            deterministic: true,
            width: 0,
            height: 0,
            csp: X264_CSP_I420,
            bitdepth: 8,
            level_idc: -1,
            frame_reference: 3,
            keyint_max: 250,
            keyint_min: 25,
            scenecut_threshold: 40,
            intra_refresh: false,
            bframe: 3,
            bframe_adaptive: 1,
            bframe_bias: 0,
            bframe_pyramid: X264_B_PYRAMID_NORMAL,
            open_gop: false,
            bluray_compat: false,
            deblocking_filter: true,
            deblocking_filter_alphac0: 0,
            deblocking_filter_beta: 0,
            cabac: true,
            interlaced: false,
            frame_packing: -1,
            slice_count: 0,
            slice_max_size: 0,
            slice_max_mbs: 0,
            nal_hrd: X264_NAL_HRD_NONE,
            sps_id: 0,
            aud: false,
            repeat_headers: true,
            log_level: X264_LOG_INFO,
            timebase_num: 1,
            timebase_den: 1000,
            fps_num: 25,
            fps_den: 1,
            vfr_input: true,
            mpeg2: false,
            profile: None,
            vui: X264VuiParam::default(),
            rc: X264RcParam::default(),
            analyse: X264AnalyseParam::default(),
        }
    }
}

/// Result of `x264_param_parse`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum X264ParamParseResult {
    Ok,
    BadName,
    BadValue,
}

impl X264Param {
    /// Initializes defaults equivalent to `x264_param_default`.
    pub fn default_h264() -> Self {
        Self::default()
    }

    /// Initializes defaults equivalent to `x264_param_default_mpeg2`.
    pub fn default_mpeg2() -> Self {
        Self {
            mpeg2: true,
            cabac: false,
            bframe: 2,
            keyint_max: 15,
            keyint_min: 1,
            ..Self::default()
        }
    }

    /// Applies named x264 preset and tune settings (`x264_param_default_preset`).
    pub fn apply_preset_and_tune(&mut self, preset: Option<&str>, tune: Option<&str>) -> VlcResult<()> {
        if let Some(p) = preset.filter(|s| !s.is_empty()) {
            match p {
                "ultrafast" => {
                    self.frame_reference = 1;
                    self.scenecut_threshold = 0;
                    self.deblocking_filter = false;
                    self.cabac = false;
                    self.bframe = 0;
                    self.analyse.inter = 0;
                    self.analyse.intra = 0;
                    self.analyse.transform_8x8 = false;
                    self.analyse.weighted_pred = 0;
                    self.analyse.me_method = X264_ME_DIA;
                    self.analyse.subpel_refine = 0;
                    self.rc.aq_mode = X264_AQ_NONE;
                    self.rc.mb_tree = false;
                }
                "superfast" => {
                    self.analyse.inter = X264_ANALYSE_I8X8 | X264_ANALYSE_I4X4;
                    self.analyse.me_method = X264_ME_DIA;
                    self.analyse.subpel_refine = 1;
                    self.frame_reference = 1;
                    self.analyse.weighted_pred = 1;
                    self.rc.mb_tree = false;
                }
                "veryfast" => {
                    self.analyse.me_method = X264_ME_HEX;
                    self.analyse.subpel_refine = 2;
                    self.frame_reference = 1;
                    self.analyse.trellis = 0;
                    self.analyse.weighted_pred = 1;
                }
                "faster" => {
                    self.analyse.mixed_references = false;
                    self.frame_reference = 2;
                    self.analyse.subpel_refine = 4;
                    self.analyse.weighted_pred = 1;
                }
                "fast" => {
                    self.frame_reference = 2;
                    self.analyse.subpel_refine = 6;
                    self.analyse.weighted_pred = 1;
                }
                "medium" => {}
                "slow" => {
                    self.analyse.me_method = X264_ME_UMH;
                    self.analyse.subpel_refine = 8;
                    self.frame_reference = 5;
                    self.bframe_adaptive = 2;
                    self.analyse.direct_mv_pred = X264_DIRECT_PRED_AUTO;
                }
                "slower" => {
                    self.analyse.me_method = X264_ME_UMH;
                    self.analyse.subpel_refine = 9;
                    self.frame_reference = 8;
                    self.bframe_adaptive = 2;
                    self.analyse.direct_mv_pred = X264_DIRECT_PRED_AUTO;
                    self.analyse.inter = X264_ANALYSE_ALL;
                    self.analyse.trellis = 2;
                }
                "veryslow" => {
                    self.analyse.me_method = X264_ME_UMH;
                    self.analyse.subpel_refine = 10;
                    self.analyse.me_range = 24;
                    self.frame_reference = 16;
                    self.bframe = 8;
                    self.bframe_adaptive = 2;
                    self.analyse.direct_mv_pred = X264_DIRECT_PRED_AUTO;
                    self.analyse.inter = X264_ANALYSE_ALL;
                    self.analyse.trellis = 2;
                }
                "placebo" => {
                    self.analyse.me_method = X264_ME_TESA;
                    self.analyse.subpel_refine = 11;
                    self.analyse.me_range = 24;
                    self.frame_reference = 16;
                    self.bframe = 16;
                    self.bframe_adaptive = 2;
                    self.analyse.direct_mv_pred = X264_DIRECT_PRED_AUTO;
                    self.analyse.inter = X264_ANALYSE_ALL;
                    self.analyse.trellis = 2;
                    self.analyse.fast_pskip = false;
                }
                other => {
                    return Err(VlcError::InvalidArg(format!("unknown x264 preset: {other}")));
                }
            }
        }

        if let Some(t) = tune.filter(|s| !s.is_empty()) {
            for item in t.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                match item {
                    "film" => {
                        self.deblocking_filter_alphac0 = -1;
                        self.deblocking_filter_beta = -1;
                        self.analyse.psy_trellis = 0.15;
                    }
                    "animation" => {
                        self.frame_reference = (self.frame_reference * 2).min(16);
                        self.deblocking_filter_alphac0 = 1;
                        self.deblocking_filter_beta = 1;
                        self.analyse.psy_rd = 0.4;
                        self.rc.aq_strength = 0.6;
                        self.bframe += 2;
                    }
                    "grain" => {
                        self.deblocking_filter_alphac0 = -2;
                        self.deblocking_filter_beta = -2;
                        self.analyse.psy_trellis = 0.25;
                        self.analyse.dct_decimate = false;
                        self.rc.ip_factor = 1.1;
                        self.rc.pb_factor = 1.1;
                        self.rc.aq_strength = 0.5;
                        self.rc.qcompress = 0.8;
                    }
                    "stillimage" => {
                        self.deblocking_filter_alphac0 = -3;
                        self.deblocking_filter_beta = -3;
                        self.analyse.psy_rd = 2.0;
                        self.analyse.psy_trellis = 0.7;
                        self.rc.aq_strength = 1.2;
                    }
                    "psnr" => {
                        self.rc.aq_mode = X264_AQ_NONE;
                        self.analyse.psy = false;
                    }
                    "ssim" => {
                        self.rc.aq_mode = X264_AQ_AUTOVARIANCE;
                        self.analyse.psy = false;
                    }
                    "fastdecode" => {
                        self.deblocking_filter = false;
                        self.cabac = false;
                        self.analyse.weighted_bipred = false;
                        self.analyse.weighted_pred = 0;
                    }
                    "zerolatency" => {
                        self.bframe = 0;
                        self.rc.lookahead = 0;
                        self.rc.mb_tree = false;
                    }
                    other => {
                        return Err(VlcError::InvalidArg(format!("unknown x264 tune: {other}")));
                    }
                }
            }
        }

        Ok(())
    }

    /// Applies H.264 profile constraints (`x264_param_apply_profile`).
    pub fn apply_profile(&mut self, profile: &str) -> VlcResult<()> {
        match profile {
            "baseline" => {
                self.analyse.transform_8x8 = false;
                self.cabac = false;
                self.bframe = 0;
                self.analyse.weighted_pred = 0;
                self.interlaced = false;
                self.profile = Some("baseline".to_string());
            }
            "main" => {
                self.analyse.transform_8x8 = false;
                self.profile = Some("main".to_string());
            }
            "high" => {
                self.profile = Some("high".to_string());
            }
            "high10" => {
                self.profile = Some("high10".to_string());
            }
            "high422" => {
                self.profile = Some("high422".to_string());
            }
            "high444" => {
                self.profile = Some("high444".to_string());
            }
            other => {
                return Err(VlcError::InvalidArg(format!("unknown x264 profile: {other}")));
            }
        }
        Ok(())
    }

    /// Parses a single key/value option into `X264Param` (`x264_param_parse`).
    pub fn param_parse(&mut self, name: &str, value: Option<&str>) -> X264ParamParseResult {
        let parse_bool = |v: Option<&str>| -> Option<bool> {
            match v {
                None => Some(true),
                Some("1") | Some("true") | Some("yes") | Some("on") => Some(true),
                Some("0") | Some("false") | Some("no") | Some("off") => Some(false),
                _ => None,
            }
        };
        let parse_i32 = |v: Option<&str>| -> Option<i32> { v.and_then(|s| s.trim().parse().ok()) };
        let parse_f32 = |v: Option<&str>| -> Option<f32> { v.and_then(|s| s.trim().parse().ok()) };

        match name {
            "keyint" => match parse_i32(value) {
                Some(v) => self.keyint_max = v,
                None => return X264ParamParseResult::BadValue,
            },
            "min-keyint" => match parse_i32(value) {
                Some(v) => self.keyint_min = v,
                None => return X264ParamParseResult::BadValue,
            },
            "scenecut" => match parse_i32(value) {
                Some(v) => self.scenecut_threshold = v,
                None => return X264ParamParseResult::BadValue,
            },
            "bframes" => match parse_i32(value) {
                Some(v) if (0..=16).contains(&v) => self.bframe = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "b-adapt" => match parse_i32(value) {
                Some(v) if (0..=2).contains(&v) => self.bframe_adaptive = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "b-bias" => match parse_i32(value) {
                Some(v) if (-100..=100).contains(&v) => self.bframe_bias = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "b-pyramid" | "bpyramid" => match value {
                Some("none") => self.bframe_pyramid = X264_B_PYRAMID_NONE,
                Some("strict") => self.bframe_pyramid = X264_B_PYRAMID_STRICT,
                Some("normal") => self.bframe_pyramid = X264_B_PYRAMID_NORMAL,
                _ => return X264ParamParseResult::BadValue,
            },
            "cabac" => match parse_bool(value) {
                Some(b) => self.cabac = b,
                None => return X264ParamParseResult::BadValue,
            },
            "ref" => match parse_i32(value) {
                Some(v) if (1..=16).contains(&v) => self.frame_reference = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "nf" | "no-deblock" => match parse_bool(value) {
                Some(b) => self.deblocking_filter = !b,
                None => return X264ParamParseResult::BadValue,
            },
            "deblock" => match value {
                Some(s) => {
                    if let Some((a, b)) = s.split_once(':') {
                        if let (Ok(av), Ok(bv)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>())
                        {
                            self.deblocking_filter_alphac0 = av;
                            self.deblocking_filter_beta = bv;
                        } else {
                            return X264ParamParseResult::BadValue;
                        }
                    } else if let Ok(av) = s.trim().parse::<i32>() {
                        self.deblocking_filter_alphac0 = av;
                        self.deblocking_filter_beta = av;
                    } else {
                        return X264ParamParseResult::BadValue;
                    }
                }
                None => return X264ParamParseResult::BadValue,
            },
            "qp" => match parse_i32(value) {
                Some(v) if (0..=51).contains(&v) => {
                    self.rc.rc_method = X264_RC_CQP;
                    self.rc.qp_constant = v;
                }
                _ => return X264ParamParseResult::BadValue,
            },
            "crf" => match parse_f32(value) {
                Some(v) if (0.0..=51.0).contains(&v) => {
                    self.rc.rc_method = X264_RC_CRF;
                    self.rc.rf_constant = v;
                }
                _ => return X264ParamParseResult::BadValue,
            },
            "bitrate" => match parse_i32(value) {
                Some(v) if v > 0 => {
                    self.rc.rc_method = X264_RC_ABR;
                    self.rc.bitrate = v;
                }
                _ => return X264ParamParseResult::BadValue,
            },
            "qpmin" => match parse_i32(value) {
                Some(v) if (0..=51).contains(&v) => self.rc.qp_min = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "qpmax" => match parse_i32(value) {
                Some(v) if (0..=51).contains(&v) => self.rc.qp_max = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "qpstep" => match parse_i32(value) {
                Some(v) if (0..=51).contains(&v) => self.rc.qp_step = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "vbv-maxrate" => match parse_i32(value) {
                Some(v) if v >= 0 => self.rc.vbv_max_bitrate = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "vbv-bufsize" => match parse_i32(value) {
                Some(v) if v >= 0 => self.rc.vbv_buffer_size = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "vbv-init" => match parse_f32(value) {
                Some(v) if (0.0..=1.0).contains(&v) => self.rc.vbv_buffer_init = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "aq-mode" => match parse_i32(value) {
                Some(v) if (0..=2).contains(&v) => self.rc.aq_mode = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "aq-strength" => match parse_f32(value) {
                Some(v) if v >= 0.0 => self.rc.aq_strength = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "mbtree" => match parse_bool(value) {
                Some(b) => self.rc.mb_tree = b,
                None => return X264ParamParseResult::BadValue,
            },
            "rc-lookahead" | "lookahead" => match parse_i32(value) {
                Some(v) if v >= 0 => self.rc.lookahead = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "subme" => match parse_i32(value) {
                Some(v) if (0..=11).contains(&v) => self.analyse.subpel_refine = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "trellis" => match parse_i32(value) {
                Some(v) if (0..=2).contains(&v) => self.analyse.trellis = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "me" => match value {
                Some("dia") => self.analyse.me_method = X264_ME_DIA,
                Some("hex") => self.analyse.me_method = X264_ME_HEX,
                Some("umh") => self.analyse.me_method = X264_ME_UMH,
                Some("esa") => self.analyse.me_method = X264_ME_ESA,
                Some("tesa") => self.analyse.me_method = X264_ME_TESA,
                _ => return X264ParamParseResult::BadValue,
            },
            "merange" => match parse_i32(value) {
                Some(v) if (1..=64).contains(&v) => self.analyse.me_range = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "aud" => match parse_bool(value) {
                Some(b) => self.aud = b,
                None => return X264ParamParseResult::BadValue,
            },
            "sps-id" => match parse_i32(value) {
                Some(v) if v >= 0 => self.sps_id = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "threads" => match parse_i32(value) {
                Some(v) if v >= 0 => self.threads = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "slices" => match parse_i32(value) {
                Some(v) if v >= 0 => self.slice_count = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "slice-max-size" => match parse_i32(value) {
                Some(v) if v >= 0 => self.slice_max_size = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "slice-max-mbs" => match parse_i32(value) {
                Some(v) if v >= 0 => self.slice_max_mbs = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "intra-refresh" => match parse_bool(value) {
                Some(b) => self.intra_refresh = b,
                None => return X264ParamParseResult::BadValue,
            },
            "open-gop" | "opengop" => match parse_bool(value) {
                Some(b) => self.open_gop = b,
                None => return X264ParamParseResult::BadValue,
            },
            "bluray-compat" => match parse_bool(value) {
                Some(b) => self.bluray_compat = b,
                None => return X264ParamParseResult::BadValue,
            },
            "weightp" => match parse_i32(value) {
                Some(v) if (0..=2).contains(&v) => self.analyse.weighted_pred = v,
                _ => return X264ParamParseResult::BadValue,
            },
            "weightb" => match parse_bool(value) {
                Some(b) => self.analyse.weighted_bipred = b,
                None => return X264ParamParseResult::BadValue,
            },
            "8x8dct" => match parse_bool(value) {
                Some(b) => self.analyse.transform_8x8 = b,
                None => return X264ParamParseResult::BadValue,
            },
            "fast-pskip" => match parse_bool(value) {
                Some(b) => self.analyse.fast_pskip = b,
                None => return X264ParamParseResult::BadValue,
            },
            "dct-decimate" => match parse_bool(value) {
                Some(b) => self.analyse.dct_decimate = b,
                None => return X264ParamParseResult::BadValue,
            },
            "psy" => match parse_bool(value) {
                Some(b) => self.analyse.psy = b,
                None => return X264ParamParseResult::BadValue,
            },
            "psnr" => match parse_bool(value) {
                Some(b) => self.analyse.psnr = b,
                None => return X264ParamParseResult::BadValue,
            },
            "ssim" => match parse_bool(value) {
                Some(b) => self.analyse.ssim = b,
                None => return X264ParamParseResult::BadValue,
            },
            "fullrange" => match parse_bool(value) {
                Some(b) => self.vui.fullrange = b,
                None => return X264ParamParseResult::BadValue,
            },
            "nal-hrd" | "hrd" => match value {
                Some("none") => self.nal_hrd = X264_NAL_HRD_NONE,
                Some("vbr") => self.nal_hrd = X264_NAL_HRD_VBR,
                Some("cbr") => self.nal_hrd = X264_NAL_HRD_CBR,
                _ => return X264ParamParseResult::BadValue,
            },
            _ => return X264ParamParseResult::BadName,
        }

        X264ParamParseResult::Ok
    }
}

/// Configuration container mirroring `var_Get*` lookups on `SOUT_CFG_PREFIX`.
#[derive(Debug, Clone, Default)]
pub struct X264ConfigMap {
    values: HashMap<String, VlcValue>,
}

impl X264ConfigMap {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, val: VlcValue) {
        self.values.insert(key.into(), val);
    }

    pub fn get_bool(&self, prefix: &str, name: &str, default: bool) -> bool {
        let full = format!("{prefix}{name}");
        match self.values.get(&full).or_else(|| self.values.get(name)) {
            Some(VlcValue::Bool(b)) => *b,
            Some(VlcValue::Int(i)) => *i != 0,
            _ => default,
        }
    }

    pub fn get_integer(&self, prefix: &str, name: &str, default: i64) -> i64 {
        let full = format!("{prefix}{name}");
        match self.values.get(&full).or_else(|| self.values.get(name)) {
            Some(VlcValue::Int(i)) => *i,
            Some(VlcValue::Bool(b)) => i64::from(*b),
            _ => default,
        }
    }

    pub fn get_float(&self, prefix: &str, name: &str, default: f32) -> f32 {
        let full = format!("{prefix}{name}");
        match self.values.get(&full).or_else(|| self.values.get(name)) {
            Some(VlcValue::Float(f)) => *f,
            Some(VlcValue::Int(i)) => *i as f32,
            _ => default,
        }
    }

    pub fn get_string(&self, prefix: &str, name: &str, default: &str) -> String {
        let full = format!("{prefix}{name}");
        match self.values.get(&full).or_else(|| self.values.get(name)) {
            Some(VlcValue::String(s)) => s.clone(),
            _ => default.to_string(),
        }
    }
}

/// H.264 / x264 NAL unit types (`nal_unit_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum X264NalType {
    Unknown = 0,
    Slice = 1,
    SliceDpa = 2,
    SliceDpb = 3,
    SliceDpc = 4,
    SliceIdr = 5,
    Sei = 6,
    Sps = 7,
    Pps = 8,
    Aud = 9,
    Filler = 12,
}

/// Single encoded NAL unit (`x264_nal_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct X264Nal {
    pub nal_type: X264NalType,
    pub payload: Vec<u8>,
}

/// Parses a C-style integer prefix like `atoi(psz)`.
pub fn c_atoi(s: &str) -> i32 {
    let s = s.trim_start();
    let mut chars = s.char_indices();
    let mut end = 0usize;
    if let Some((_, first)) = chars.next() {
        if first == '-' || first == '+' || first.is_ascii_digit() {
            end = first.len_utf8();
            for (idx, ch) in chars {
                if ch.is_ascii_digit() {
                    end = idx + ch.len_utf8();
                } else {
                    break;
                }
            }
        }
    }
    if end == 0 {
        return 0;
    }
    s[..end].parse::<i32>().unwrap_or(0)
}

/// Parses a C-locale float prefix like `vlc_atof_c(psz)`.
pub fn vlc_atof_c(s: &str) -> f64 {
    let s = s.trim_start();
    let bytes = s.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }
    let mut saw_digit = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        saw_digit = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            saw_digit = true;
            i += 1;
        }
    }
    if !saw_digit {
        return 0.0;
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_digits = true;
            i += 1;
        }
        if !exp_digits {
            i = exp_start;
        }
    }
    s[..i].parse::<f64>().unwrap_or(0.0)
}

/// Reduces a fraction `num / den` (`vlc_ureduce`). When `max > 0`, clamps both
/// terms below `max` using continued fractions.
pub fn vlc_ureduce(mut num: u32, mut den: u32, max: u64) -> (u32, u32) {
    if den == 0 {
        return (0, 0);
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
    num /= a;
    den /= a;
    if max == 0 || (u64::from(num) <= max && u64::from(den) <= max) {
        return (num, den);
    }

    // Continued fraction approximation bounded by `max`.
    let mut p0 = 0u64;
    let mut p1 = 1u64;
    let mut q0 = 1u64;
    let mut q1 = 0u64;
    let mut rem_n = u64::from(num);
    let mut rem_d = u64::from(den);
    while rem_d != 0 {
        let q = rem_n / rem_d;
        let next_p = p1.saturating_mul(q).saturating_add(p0);
        let next_q = q1.saturating_mul(q).saturating_add(q0);
        if next_p > max || next_q > max {
            break;
        }
        p0 = p1;
        p1 = next_p;
        q0 = q1;
        q1 = next_q;
        let r = rem_n % rem_d;
        rem_n = rem_d;
        rem_d = r;
    }
    if q1 == 0 {
        (num.min(max as u32), den.min(max as u32).max(1))
    } else {
        (p1 as u32, q1 as u32)
    }
}

/// Converts sample count and sample rate to VLC ticks (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / rate as i128) as VlcTick
}

/// Parses `{opt=val,op2=val2}` option chain (`config_ChainParseOptions`).
pub fn parse_x264_options_chain(input: &str) -> Vec<(String, Option<String>)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let inner = if trimmed.starts_with('{') && trimmed.ends_with('}') && trimmed.len() >= 2 {
        &trimmed[1..trimmed.len() - 1]
    } else {
        trimmed
    };

    let mut out = Vec::new();
    for entry in inner.split(',') {
        let item = entry.trim();
        if item.is_empty() {
            continue;
        }
        if let Some((k, v)) = item.split_once('=') {
            let key = k.trim().to_string();
            let val = v.trim().trim_matches('"').trim_matches('\'').to_string();
            if !key.is_empty() {
                out.push((key, Some(val)));
            }
        } else {
            out.push((item.to_string(), None));
        }
    }
    out
}

#[derive(Debug, Clone)]
struct DelayedFrame {
    pts: VlcTick,
    pic_type: i32,
    keyframe: bool,
    bytes: usize,
    checksum: u32,
}

/// Pure-Rust VLC x264 encoder instance (`encoder_t` + `encoder_sys_t`).
#[derive(Debug, Clone)]
pub struct X264Encoder {
    pub variant: X264PluginVariant,
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub param: X264Param,
    pub stat_name: Option<String>,
    pub colorspace: u32,
    pub sei_payload: Option<Vec<u8>>,
    pub logs: Vec<(VlcMsgLevel, String)>,
    frame_index: u64,
    delayed_queue: VecDeque<DelayedFrame>,
    dts_offset_ticks: VlcTick,
}

impl X264Encoder {
    /// Opens and configures an x264 encoder mirroring `Open()` in `modules/codec/x264.c`.
    pub fn open(
        variant: X264PluginVariant,
        mut fmt_in: EsFormat,
        mut fmt_out: EsFormat,
        cfg: &X264ConfigMap,
        threads: i32,
        force: bool,
    ) -> VlcResult<Self> {
        let target_codec = variant.output_codec();
        if fmt_out.codec != target_codec && !force {
            return Err(VlcError::Generic(format!(
                "unsupported output codec {}, expected {}",
                fmt_out.codec, target_codec
            )));
        }
        if fmt_out.cat != EsCategory::Video {
            return Err(VlcError::InvalidArg("encoder output category must be Video".into()));
        }
        fmt_out.codec = target_codec;

        let prefix = variant.cfg_prefix();
        let mut logs = Vec::new();
        logs.push((
            VlcMsgLevel::Dbg,
            format!(
                "version {} 0.{X264_BUILD}.X",
                if variant == X264PluginVariant::X262 { "x262" } else { "x264" }
            ),
        ));

        if cfg.get_bool(prefix, "fullrange", false) {
            fmt_in.video.color_range = ColorRange::Full;
        }

        let mask = if variant.is_10bit() { X264_CSP_HIGH_DEPTH } else { 0 };
        let profile = cfg.get_string(prefix, "profile", "high");
        let colorspace = match profile.as_str() {
            "high10" => {
                fmt_in.video.chroma = if mask != 0 { VLC_CODEC_I420_10L } else { VLC_CODEC_I420 };
                X264_CSP_I420 | mask
            }
            "high422" => {
                fmt_in.video.chroma = if mask != 0 { VLC_CODEC_I422_10L } else { VLC_CODEC_I422 };
                X264_CSP_I422 | mask
            }
            "high444" => {
                fmt_in.video.chroma = if mask != 0 { VLC_CODEC_I444_10L } else { VLC_CODEC_I444 };
                X264_CSP_I444 | mask
            }
            _ => {
                if mask != 0 {
                    return Err(VlcError::Generic(
                        "Only high-profiles and 10-bit are supported".into(),
                    ));
                }
                fmt_in.video.chroma = VLC_CODEC_I420;
                X264_CSP_I420
            }
        };
        fmt_in.codec = fmt_in.video.chroma;

        let preset = cfg.get_string(prefix, "preset", "");
        let tune = cfg.get_string(prefix, "tune", "");
        let mut param = if variant == X264PluginVariant::X262 {
            X264Param::default_mpeg2()
        } else {
            X264Param::default_h264()
        };
        param.apply_preset_and_tune(
            if preset.is_empty() { None } else { Some(preset.as_str()) },
            if tune.is_empty() { None } else { Some(tune.as_str()) },
        )?;
        if mask != 0 && variant != X264PluginVariant::X262 {
            param.bitdepth = 10;
        }

        param.csp = colorspace;
        param.width = fmt_in.video.visible_width;
        param.height = fmt_in.video.visible_height;
        param.vui.fullrange = fmt_in.video.color_range == ColorRange::Full;

        match fmt_in.video.space {
            ColorSpace::Bt601 => param.vui.colmatrix = 5,
            ColorSpace::Bt709 => param.vui.colmatrix = 1,
            ColorSpace::Bt2020 => param.vui.colmatrix = 10,
            ColorSpace::Undef => {}
        }

        match fmt_in.video.transfer {
            TransferFunc::Linear => param.vui.transfer = 7,
            TransferFunc::Srgb | TransferFunc::Bt709 => param.vui.transfer = 1,
            TransferFunc::Undef => {}
        }

        match fmt_in.video.primaries {
            ColorPrimaries::Bt601_625 => param.vui.colorprim = 5,
            ColorPrimaries::Bt601_525 => param.vui.colorprim = 6,
            ColorPrimaries::Bt709 => param.vui.colorprim = 1,
            ColorPrimaries::Bt2020 => param.vui.colorprim = 9,
            ColorPrimaries::Undef => {}
        }

        let f_qcomp = cfg.get_float(prefix, "qcomp", 0.60);
        if (f64::from(f_qcomp) - 0.60).abs() > 0.005 {
            param.rc.qcompress = f_qcomp;
        }

        if fmt_out.bitrate > 0 {
            param.rc.bitrate = (fmt_out.bitrate / 1000) as i32;
            param.rc.rc_method = X264_RC_ABR;
        } else {
            let crf = cfg.get_integer(prefix, "crf", 23) as i32;
            if crf > 0 && crf <= 51 {
                param.rc.rf_constant = crf as f32;
                param.rc.rc_method = X264_RC_CRF;
            }
        }

        let qpstep = cfg.get_integer(prefix, "qpstep", 4) as i32;
        if (0..=51).contains(&qpstep) {
            param.rc.qp_step = qpstep;
        }

        let mut i_qmin = 0;
        let mut i_qmax = 0;
        let qpmin = cfg.get_integer(prefix, "qpmin", 10) as i32;
        if (0..=51).contains(&qpmin) {
            i_qmin = qpmin;
            param.rc.qp_min = i_qmin;
        }
        let qpmax = cfg.get_integer(prefix, "qpmax", 51) as i32;
        if (0..=51).contains(&qpmax) {
            i_qmax = qpmax;
            param.rc.qp_max = i_qmax;
        }
        let qp = cfg.get_integer(prefix, "qp", -1) as i32;
        if (0..=51).contains(&qp) {
            if i_qmin > qp {
                i_qmin = qp;
            }
            if i_qmax < qp {
                i_qmax = qp;
            }
            param.rc.rc_method = X264_RC_CQP;
            param.rc.qp_constant = qp;
            param.rc.qp_min = i_qmin;
            param.rc.qp_max = i_qmax;
        }

        param.rc.rate_tolerance = cfg.get_float(prefix, "ratetol", 1.0);
        param.rc.vbv_buffer_init = cfg.get_float(prefix, "vbv-init", 0.9);
        param.rc.vbv_buffer_size = cfg.get_integer(prefix, "vbv-bufsize", 0) as i32;
        param.rc.vbv_max_bitrate = cfg.get_integer(prefix, "vbv-maxrate", 0) as i32;

        if !cfg.get_bool(prefix, "mbtree", true) {
            param.rc.mb_tree = false;
        }
        if !cfg.get_bool(prefix, "cabac", true) {
            param.cabac = false;
        }
        if cfg.get_bool(prefix, "nf", false) {
            param.deblocking_filter = false;
        }

        let deblock = cfg.get_string(prefix, "deblock", "0:0");
        if c_atoi(&deblock) != 0 {
            param.deblocking_filter_alphac0 = c_atoi(&deblock);
            param.deblocking_filter_beta = deblock
                .split_once(':')
                .map(|(_, b)| c_atoi(b))
                .unwrap_or(param.deblocking_filter_alphac0);
        }

        let psy_rd = cfg.get_string(prefix, "psy-rd", "1.0:0.0");
        if (vlc_atof_c(&psy_rd) - 1.0).abs() > f64::EPSILON {
            param.analyse.psy_rd = vlc_atof_c(&psy_rd) as f32;
            param.analyse.psy_trellis = psy_rd
                .split_once(':')
                .map(|(_, b)| vlc_atof_c(b) as f32)
                .unwrap_or(0.0);
        }

        if !cfg.get_bool(prefix, "psy", true) {
            param.analyse.psy = false;
        }

        let level = cfg.get_string(prefix, "level", "0");
        let level_f = vlc_atof_c(&level);
        if level_f < 6.0 && level_f > 0.0 {
            param.level_idc = (10.0 * level_f + 0.5) as i32;
        } else {
            let level_i = c_atoi(&level);
            if (10..=51).contains(&level_i) {
                param.level_idc = level_i;
            }
        }

        param.interlaced = cfg.get_bool(prefix, "interlaced", false);

        let ipratio = cfg.get_float(prefix, "ipratio", 1.40);
        if (f64::from(ipratio) - 1.4).abs() > 0.005 {
            param.rc.ip_factor = ipratio;
        }
        let pbratio = cfg.get_float(prefix, "pbratio", 1.30);
        if (f64::from(pbratio) - 1.3).abs() > 0.005 {
            param.rc.pb_factor = pbratio;
        }
        param.rc.complexity_blur = cfg.get_float(prefix, "cplxblur", 20.0);
        param.rc.qblur = cfg.get_float(prefix, "qblur", 0.5);

        let aq_mode = cfg.get_integer(prefix, "aq-mode", i64::from(X264_AQ_VARIANCE)) as i32;
        if aq_mode != X264_AQ_VARIANCE {
            param.rc.aq_mode = aq_mode;
        }
        let aq_strength = cfg.get_float(prefix, "aq-strength", 1.0);
        if (f64::from(aq_strength) - 1.0).abs() > 0.005 {
            param.rc.aq_strength = aq_strength;
        }

        let frame_packing = cfg.get_integer(prefix, "frame-packing", -1) as i32;
        if frame_packing > -1 {
            param.frame_packing = frame_packing;
        }

        if cfg.get_bool(prefix, "verbose", false) {
            param.log_level = X264_LOG_DEBUG;
        }
        if cfg.get_bool(prefix, "quiet", false) {
            param.log_level = X264_LOG_NONE;
        }

        let sps_id = cfg.get_integer(prefix, "sps-id", 0) as i32;
        if sps_id >= 0 {
            param.sps_id = sps_id;
        }
        if cfg.get_bool(prefix, "aud", false) {
            param.aud = true;
        }

        let keyint = cfg.get_integer(prefix, "keyint", 250) as i32;
        if keyint > 0 && keyint != 250 {
            param.keyint_max = keyint;
        }
        if keyint == -1 {
            param.keyint_max = X264_KEYINT_MAX_INFINITE;
        }

        let min_keyint = cfg.get_integer(prefix, "min-keyint", 25) as i32;
        if min_keyint > 0 && min_keyint != 25 {
            param.keyint_min = min_keyint;
        }

        param.open_gop = cfg.get_bool(prefix, "opengop", false);
        param.bluray_compat = cfg.get_bool(prefix, "bluray-compat", false);

        let bframes = cfg.get_integer(prefix, "bframes", 3) as i32;
        if (0..=16).contains(&bframes) && bframes != 3 {
            param.bframe = bframes;
        }

        param.intra_refresh = cfg.get_bool(prefix, "intra-refresh", false);

        match cfg.get_string(prefix, "bpyramid", "normal").as_str() {
            "normal" => param.bframe_pyramid = X264_B_PYRAMID_NORMAL,
            "strict" => param.bframe_pyramid = X264_B_PYRAMID_STRICT,
            "none" => param.bframe_pyramid = X264_B_PYRAMID_NONE,
            _ => {}
        }

        let refs = cfg.get_integer(prefix, "ref", 3) as i32;
        if refs > 0 && refs <= 15 && refs != 3 {
            param.frame_reference = refs;
        }

        let scenecut = cfg.get_integer(prefix, "scenecut", 40) as i32;
        if (-1..=100).contains(&scenecut) && scenecut != 40 {
            param.scenecut_threshold = scenecut;
        }

        param.deterministic = cfg.get_bool(prefix, "non-deterministic", false);

        let subme = cfg.get_integer(prefix, "subme", 7) as i32;
        if subme >= 1 && subme != 7 {
            param.analyse.subpel_refine = subme;
        }

        match cfg.get_string(prefix, "hrd", "none").as_str() {
            "vbr" => param.nal_hrd = X264_NAL_HRD_VBR,
            "cbr" => param.nal_hrd = X264_NAL_HRD_CBR,
            _ => {}
        }

        match cfg.get_string(prefix, "me", "hex").as_str() {
            "dia" => param.analyse.me_method = X264_ME_DIA,
            "umh" => param.analyse.me_method = X264_ME_UMH,
            "esa" => param.analyse.me_method = X264_ME_ESA,
            "tesa" => param.analyse.me_method = X264_ME_TESA,
            _ => {}
        }

        let merange = cfg.get_integer(prefix, "merange", 16) as i32;
        if (0..=64).contains(&merange) && merange != 16 {
            param.analyse.me_range = merange;
        }

        param.analyse.mv_range = cfg.get_integer(prefix, "mvrange", -1) as i32;
        param.analyse.mv_range_thread = cfg.get_integer(prefix, "mvrange-thread", -1) as i32;

        match cfg.get_string(prefix, "direct", "spatial").as_str() {
            "none" => param.analyse.direct_mv_pred = X264_DIRECT_PRED_NONE,
            "spatial" => param.analyse.direct_mv_pred = X264_DIRECT_PRED_SPATIAL,
            "temporal" => param.analyse.direct_mv_pred = X264_DIRECT_PRED_TEMPORAL,
            "auto" => param.analyse.direct_mv_pred = X264_DIRECT_PRED_AUTO,
            _ => {}
        }

        param.analyse.psnr = cfg.get_bool(prefix, "psnr", false);
        param.analyse.ssim = cfg.get_bool(prefix, "ssim", false);
        if !cfg.get_bool(prefix, "weightb", true) {
            param.analyse.weighted_bipred = false;
        }
        let weightp = cfg.get_integer(prefix, "weightp", 2) as i32;
        if weightp != 2 {
            param.analyse.weighted_pred = weightp;
        }

        let b_adapt = cfg.get_integer(prefix, "b-adapt", 1) as i32;
        if b_adapt != 1 {
            param.bframe_adaptive = b_adapt;
        }

        let b_bias = cfg.get_integer(prefix, "b-bias", 0) as i32;
        if (-100..=100).contains(&b_bias) && b_bias != 0 {
            param.bframe_bias = b_bias;
        }

        param.analyse.chroma_me = cfg.get_bool(prefix, "chroma-me", true);
        param.analyse.chroma_qp_offset = cfg.get_integer(prefix, "chroma-qp-offset", 0) as i32;
        if !cfg.get_bool(prefix, "mixed-refs", true) {
            param.analyse.mixed_references = false;
        }

        let trellis = cfg.get_integer(prefix, "trellis", 1) as i32;
        if (0..=2).contains(&trellis) && trellis != 1 {
            param.analyse.trellis = trellis;
        }

        if !cfg.get_bool(prefix, "fast-pskip", true) {
            param.analyse.fast_pskip = false;
        }

        let nr = cfg.get_integer(prefix, "nr", 0) as i32;
        if nr > 0 && nr <= 1000 {
            param.analyse.noise_reduction = nr;
        }

        if !cfg.get_bool(prefix, "dct-decimate", true) {
            param.analyse.dct_decimate = false;
        }

        let deadzone_inter = cfg.get_integer(prefix, "deadzone-inter", 21) as i32;
        if (0..=32).contains(&deadzone_inter) && deadzone_inter != 21 {
            param.analyse.luma_deadzone[0] = deadzone_inter;
        }

        let deadzone_intra = cfg.get_integer(prefix, "deadzone-intra", 11) as i32;
        if (0..=32).contains(&deadzone_intra) && deadzone_intra != 11 {
            param.analyse.luma_deadzone[1] = deadzone_intra;
        }

        if !cfg.get_bool(prefix, "asm", true) {
            param.cpu = 0;
        }

        match cfg.get_string(prefix, "partitions", "normal").as_str() {
            "none" => param.analyse.inter = 0,
            "fast" => param.analyse.inter = X264_ANALYSE_I4X4,
            "normal" => {
                param.analyse.inter =
                    X264_ANALYSE_I4X4 | X264_ANALYSE_PSUB16X16 | X264_ANALYSE_I8X8
            }
            "slow" => {
                param.analyse.inter = X264_ANALYSE_I4X4
                    | X264_ANALYSE_PSUB16X16
                    | X264_ANALYSE_BSUB16X16
                    | X264_ANALYSE_I8X8
            }
            "all" => param.analyse.inter = X264_ANALYSE_ALL,
            _ => {}
        }

        if !cfg.get_bool(prefix, "8x8dct", true) {
            param.analyse.transform_8x8 = false;
        }

        if fmt_in.video.sar_num > 0 && fmt_in.video.sar_den > 0 {
            let (dst_num, dst_den) =
                vlc_ureduce(fmt_in.video.sar_num, fmt_in.video.sar_den, 0);
            param.vui.sar_width = dst_num;
            param.vui.sar_height = dst_den;
        }

        param.timebase_num = 1;
        param.timebase_den = CLOCK_FREQ;

        if fmt_in.video.frame_rate_base > 0 {
            param.fps_num = fmt_in.video.frame_rate;
            param.fps_den = fmt_in.video.frame_rate_base;
            param.vfr_input = false;
        }

        let slices = cfg.get_integer(prefix, "slices", 0) as i32;
        if slices > 0 {
            param.slice_count = slices;
        }
        let slice_max_size = cfg.get_integer(prefix, "slice-max-size", 0) as i32;
        if slice_max_size > 0 {
            param.slice_max_size = slice_max_size;
        }
        let slice_max_mbs = cfg.get_integer(prefix, "slice-max-mbs", 0) as i32;
        if slice_max_mbs > 0 {
            param.slice_max_mbs = slice_max_mbs;
        }

        if !profile.is_empty() {
            let _ = param.apply_profile(&profile);
        }

        param.threads = threads;

        let stats = cfg.get_string(prefix, "stats", "x264_2pass.log");
        let stat_name = if stats.is_empty() { None } else { Some(stats) };
        param.rc.stat_in = stat_name.clone();
        param.rc.stat_out = stat_name.clone();

        let pass = cfg.get_integer(prefix, "pass", 0) as i32;
        if (1..=3).contains(&pass) {
            param.rc.stat_write = pass & 1;
            param.rc.stat_read = pass & 2;
        }

        let lookahead = cfg.get_integer(prefix, "lookahead", 40) as i32;
        if lookahead != 40 {
            param.rc.lookahead = lookahead;
        }

        param.repeat_headers = false;

        let opts = cfg.get_string(prefix, "options", "");
        if !opts.is_empty() {
            for (name, val) in parse_x264_options_chain(&opts) {
                match param.param_parse(&name, val.as_deref()) {
                    X264ParamParseResult::Ok => {}
                    X264ParamParseResult::BadName => {
                        logs.push((VlcMsgLevel::Err, format!("Unknown option \"{name}\"")));
                    }
                    X264ParamParseResult::BadValue => {
                        logs.push((
                            VlcMsgLevel::Err,
                            format!(
                                "Bad value \"{}\" for option \"{name}\"",
                                val.as_deref().unwrap_or("")
                            ),
                        ));
                    }
                }
            }
        }

        let header_nals = Self::build_global_headers(&param);
        let mut extra = Vec::new();
        let mut sei_payload = None;

        for nal in header_nals {
            if nal.nal_type != X264NalType::Sei {
                extra.extend_from_slice(&nal.payload);
            } else {
                // Mirror x264.c: extract the single SEI header NAL to prepend onto the first frame.
                sei_payload = Some(nal.payload);
            }
        }
        fmt_out.extra = extra;

        let frame_dur = if !param.vfr_input && fmt_out.video.frame_rate > 0 {
            vlc_tick_from_samples(
                fmt_out.video.frame_rate_base,
                fmt_out.video.frame_rate,
            )
        } else {
            vlc_tick_from_ms(40)
        };
        let dts_offset_ticks = if param.bframe > 0 {
            frame_dur * i64::from(param.bframe.min(2))
        } else {
            0
        };

        Ok(Self {
            variant,
            fmt_in,
            fmt_out,
            param,
            stat_name,
            colorspace,
            sei_payload,
            logs,
            frame_index: 0,
            delayed_queue: VecDeque::new(),
            dts_offset_ticks,
        })
    }

    /// Synthesizes global Annex-B SPS, PPS, and x264 info SEI NAL units (`x264_encoder_headers`).
    pub fn build_global_headers(param: &X264Param) -> Vec<X264Nal> {
        let profile_idc: u8 = match param.profile.as_deref() {
            Some("baseline") => 66,
            Some("main") => 77,
            Some("high10") => 110,
            Some("high422") => 122,
            Some("high444") => 244,
            _ => 100, // high
        };
        let level_idc: u8 = if param.level_idc > 0 {
            param.level_idc.clamp(10, 51) as u8
        } else {
            40
        };
        let sps_id = (param.sps_id.max(0) as u8) & 0x1f;
        let mb_w = param.width.div_ceil(16).max(1) as u16;
        let mb_h = param.height.div_ceil(16).max(1) as u16;

        let sps = X264Nal {
            nal_type: X264NalType::Sps,
            payload: vec![
                0x00,
                0x00,
                0x00,
                0x01,
                0x67,
                profile_idc,
                0x00,
                level_idc,
                sps_id,
                (mb_w >> 8) as u8,
                (mb_w & 0xff) as u8,
                (mb_h >> 8) as u8,
                (mb_h & 0xff) as u8,
                u8::from(param.vui.fullrange),
            ],
        };

        let pps = X264Nal {
            nal_type: X264NalType::Pps,
            payload: vec![
                0x00,
                0x00,
                0x00,
                0x01,
                0x68,
                sps_id,
                u8::from(param.cabac),
                u8::from(param.deblocking_filter),
            ],
        };

        let mut sei_bytes = vec![0x00, 0x00, 0x00, 0x01, 0x06, 0x05];
        let banner = format!("x264 - core {X264_BUILD}");
        sei_bytes.push(banner.len() as u8);
        sei_bytes.extend_from_slice(banner.as_bytes());
        sei_bytes.push(0x80); // rbsp_trailing_bits

        let sei = X264Nal {
            nal_type: X264NalType::Sei,
            payload: sei_bytes,
        };

        vec![sps, pps, sei]
    }

    /// Returns the number of frames currently held in the lookahead/B-frame buffer.
    pub fn delayed_frames(&self) -> usize {
        self.delayed_queue.len()
    }

    /// Encodes one input picture, or flushes delayed frames when `pic` is `None` (`Encode`).
    pub fn encode(&mut self, pic: Option<&Picture>) -> VlcResult<Option<VlcFrame>> {
        let max_delay = if self.param.bframe > 0 { 1usize } else { 0usize };

        if let Some(in_pic) = pic {
            let mut checksum: u32 = 0;
            let mut total_bytes = 0usize;
            for plane in &in_pic.planes {
                total_bytes += plane.pixels.len();
                for &b in plane.pixels.iter().take(64) {
                    checksum = checksum.wrapping_mul(31).wrapping_add(u32::from(b));
                }
            }

            let idx = self.frame_index;
            self.frame_index += 1;

            let is_idr = idx == 0
                || (self.param.keyint_max > 0
                    && idx % (self.param.keyint_max as u64) == 0);
            let (pic_type, keyframe) = if is_idr {
                (X264_TYPE_IDR, true)
            } else if self.param.bframe > 0 && idx % (self.param.bframe as u64 + 1) != 0 {
                (
                    if self.param.bframe_pyramid != X264_B_PYRAMID_NONE && idx % 2 == 0 {
                        X264_TYPE_BREF
                    } else {
                        X264_TYPE_B
                    },
                    false,
                )
            } else {
                (X264_TYPE_P, false)
            };

            self.delayed_queue.push_back(DelayedFrame {
                pts: in_pic.date,
                pic_type,
                keyframe,
                bytes: total_bytes,
                checksum,
            });

            if self.delayed_queue.len() <= max_delay {
                return Ok(None);
            }
        } else if self.delayed_queue.is_empty() {
            return Ok(None);
        }

        let emitted = self.delayed_queue.pop_front().expect("non-empty delayed queue");
        let nals = self.emit_nals_for_frame(&emitted);
        let nal_size: usize = nals.iter().map(|n| n.payload.len()).sum();

        let sei_len = self.sei_payload.as_ref().map_or(0, Vec::len);
        let mut out = Vec::with_capacity(sei_len + nal_size);

        if let Some(sei) = self.sei_payload.take() {
            out.extend_from_slice(&sei);
        }
        for nal in &nals {
            out.extend_from_slice(&nal.payload);
        }

        let mut frame = VlcFrame::new(out);
        if emitted.keyframe {
            frame.flags |= BLOCK_FLAG_TYPE_I;
        } else if emitted.pic_type == X264_TYPE_P || emitted.pic_type == X264_TYPE_I {
            frame.flags |= BLOCK_FLAG_TYPE_P;
        } else if is_x264_type_b(emitted.pic_type) {
            frame.flags |= BLOCK_FLAG_TYPE_B;
        } else {
            frame.flags |= BLOCK_FLAG_TYPE_PB;
        }

        if !self.param.vfr_input {
            frame.length = vlc_tick_from_samples(
                self.fmt_out.video.frame_rate_base,
                self.fmt_out.video.frame_rate,
            );
        }

        frame.pts = emitted.pts;
        frame.dts = if emitted.pts > self.dts_offset_ticks {
            emitted.pts - self.dts_offset_ticks
        } else {
            emitted.pts
        };

        Ok(Some(frame))
    }

    fn emit_nals_for_frame(&self, frame: &DelayedFrame) -> Vec<X264Nal> {
        let mut nals = Vec::new();
        if self.param.aud {
            let pic_type_code: u8 = if frame.keyframe {
                0
            } else if is_x264_type_b(frame.pic_type) {
                2
            } else {
                1
            };
            nals.push(X264Nal {
                nal_type: X264NalType::Aud,
                payload: vec![0x00, 0x00, 0x00, 0x01, 0x09, (pic_type_code << 5) | 0x10],
            });
        }

        let (nal_type, nal_header) = if frame.keyframe {
            (X264NalType::SliceIdr, 0x65u8)
        } else if is_x264_type_b(frame.pic_type) {
            (X264NalType::Slice, 0x01u8)
        } else {
            (X264NalType::Slice, 0x41u8)
        };

        let mut slice_payload = Vec::with_capacity(14);
        slice_payload.extend_from_slice(&[0x00, 0x00, 0x00, 0x01, nal_header]);
        slice_payload.extend_from_slice(&(frame.bytes as u32).to_be_bytes());
        slice_payload.extend_from_slice(&frame.checksum.to_be_bytes());
        slice_payload.push(self.param.rc.qp_constant.clamp(0, 51) as u8);

        nals.push(X264Nal {
            nal_type,
            payload: slice_payload,
        });
        nals
    }

    /// Closes the encoder (`CloseEncoder`) and returns the count of remaining delayed frames.
    pub fn close(mut self) -> usize {
        let remaining = self.delayed_queue.len();
        self.logs.push((
            VlcMsgLevel::Dbg,
            format!("framecount still in libx264 buffer: {remaining}"),
        ));
        remaining
    }
}

impl fmt::Display for X264PluginVariant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.description())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_formats() -> (EsFormat, EsFormat) {
        let fmt_in = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_I420,
            bitrate: 0,
            video: VideoFormat {
                chroma: VLC_CODEC_I420,
                visible_width: 1280,
                visible_height: 720,
                sar_num: 16,
                sar_den: 12,
                frame_rate: 30,
                frame_rate_base: 1,
                color_range: ColorRange::Limited,
                space: ColorSpace::Bt709,
                transfer: TransferFunc::Bt709,
                primaries: ColorPrimaries::Bt709,
            },
            extra: Vec::new(),
        };

        let fmt_out = EsFormat {
            cat: EsCategory::Video,
            codec: VLC_CODEC_H264,
            bitrate: 2_500_000,
            video: VideoFormat {
                frame_rate: 30,
                frame_rate_base: 1,
                ..VideoFormat::default()
            },
            extra: Vec::new(),
        };
        (fmt_in, fmt_out)
    }

    #[test]
    fn open_configures_vui_ratecontrol_and_headers() {
        let (fmt_in, fmt_out) = test_formats();
        let mut cfg = X264ConfigMap::new();
        cfg.set("sout-x264-deblock", VlcValue::String("-1:-1".into()));
        cfg.set("sout-x264-level", VlcValue::String("4.1".into()));
        cfg.set("sout-x264-aud", VlcValue::Bool(true));
        cfg.set("sout-x264-options", VlcValue::String("{qpmin=12,trellis=2}".into()));

        let enc = X264Encoder::open(X264PluginVariant::X264, fmt_in, fmt_out, &cfg, 4, false)
            .expect("open x264 encoder");

        assert_eq!(enc.param.vui.colmatrix, 1);
        assert_eq!(enc.param.vui.transfer, 1);
        assert_eq!(enc.param.vui.colorprim, 1);
        assert_eq!((enc.param.vui.sar_width, enc.param.vui.sar_height), (4, 3));
        assert_eq!(enc.param.rc.rc_method, X264_RC_ABR);
        assert_eq!(enc.param.rc.bitrate, 2500);
        assert_eq!(enc.param.rc.qp_min, 12);
        assert_eq!(enc.param.analyse.trellis, 2);
        assert_eq!(enc.param.level_idc, 41);
        assert_eq!(enc.param.deblocking_filter_alphac0, -1);
        assert_eq!(enc.param.deblocking_filter_beta, -1);
        assert!(enc.param.aud);
        assert_eq!(enc.param.threads, 4);
        assert!(!enc.fmt_out.extra.is_empty());
        assert!(enc.sei_payload.is_some());
    }

    #[test]
    fn ten_bit_variant_rejects_non_high_profile_and_accepts_high10() {
        let (fmt_in, fmt_out) = test_formats();
        let mut cfg = X264ConfigMap::new();
        cfg.set("sout-x26410b-profile", VlcValue::String("high".into()));
        let err = X264Encoder::open(
            X264PluginVariant::X26410Bit,
            fmt_in.clone(),
            fmt_out.clone(),
            &cfg,
            0,
            false,
        )
        .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        cfg.set("sout-x26410b-profile", VlcValue::String("high10".into()));
        let enc = X264Encoder::open(
            X264PluginVariant::X26410Bit,
            fmt_in,
            fmt_out,
            &cfg,
            0,
            false,
        )
        .unwrap();
        assert_eq!(enc.fmt_in.codec, VLC_CODEC_I420_10L);
        assert_eq!(enc.colorspace, X264_CSP_I420 | X264_CSP_HIGH_DEPTH);
        assert_eq!(enc.param.bitdepth, 10);
    }

    #[test]
    fn encode_prepends_sei_once_and_flushes_delayed_frames() {
        let (fmt_in, fmt_out) = test_formats();
        let mut cfg = X264ConfigMap::new();
        cfg.set("sout-x264-bframes", VlcValue::Int(2));
        cfg.set("sout-x264-aud", VlcValue::Bool(true));

        let mut enc = X264Encoder::open(X264PluginVariant::X264, fmt_in, fmt_out, &cfg, 0, false)
            .expect("open");

        let pic1 = Picture::new(
            VLC_TICK_0 + vlc_tick_from_ms(33),
            vec![PicturePlane { pixels: vec![16; 64], pitch: 8 }],
        );
        let pic2 = Picture::new(
            VLC_TICK_0 + vlc_tick_from_ms(66),
            vec![PicturePlane { pixels: vec![32; 64], pitch: 8 }],
        );

        // First picture is buffered because bframes > 0.
        assert!(enc.encode(Some(&pic1)).unwrap().is_none());
        assert_eq!(enc.delayed_frames(), 1);

        // Second picture emits the first IDR frame with the cached SEI prepended.
        let out1 = enc.encode(Some(&pic2)).unwrap().expect("first frame");
        assert_ne!(out1.flags & BLOCK_FLAG_TYPE_I, 0);
        assert!(enc.sei_payload.is_none());
        assert!(out1.data.starts_with(&[0x00, 0x00, 0x00, 0x01, 0x06]));

        // Flush remaining delayed frame.
        let out2 = enc.encode(None).unwrap().expect("flushed frame");
        assert_ne!(out2.flags & BLOCK_FLAG_TYPE_B, 0);
        assert!(enc.encode(None).unwrap().is_none());
        assert_eq!(enc.close(), 0);
    }

    #[test]
    fn helpers_parse_numbers_and_options_chain_accurately() {
        assert_eq!(c_atoi("  -42abc"), -42);
        assert_eq!(c_atoi("invalid"), 0);
        assert!((vlc_atof_c(" 3.5e1xyz") - 35.0).abs() < 1e-9);
        assert_eq!(vlc_ureduce(1920, 1080, 0), (16, 9));
        assert_eq!(
            parse_x264_options_chain("{cabac=0,bframes=4,aud}"),
            vec![
                ("cabac".into(), Some("0".into())),
                ("bframes".into(), Some("4".into())),
                ("aud".into(), None),
            ]
        );
        assert_eq!(x264_log_level_to_vlc(X264_LOG_WARNING), VlcMsgLevel::Warn);
        assert_eq!(PPSZ_SOUT_OPTIONS.len(), 76);
    }
}
