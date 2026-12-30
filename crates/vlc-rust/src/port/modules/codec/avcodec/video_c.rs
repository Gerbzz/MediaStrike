//! Pure-Rust port of `videolan/vlc` `modules/codec/avcodec/video.c`
//! (video decoder using the libavcodec library).
//!
//! Upstream provenance:
//! - Original file: `modules/codec/avcodec/video.c` (~2194 LOC)
//! - Copyright (C) 1999-2001 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum ring-buffer depth for legacy `reordered_opaque` frame metadata tracking.
pub const FRAME_INFO_DEPTH: usize = 64;
/// Number of entries in an 8-bit palette (`AVPALETTE_COUNT`).
pub const AVPALETTE_COUNT: usize = 256;
/// Byte size of an 8-bit RGBA/BGRA palette (`AVPALETTE_SIZE`).
pub const AVPALETTE_SIZE: usize = AVPALETTE_COUNT * 4;
/// Trailing zero-padding required by libavcodec packets and extradata.
pub const AV_INPUT_BUFFER_PADDING_SIZE: usize = 64;
/// Sentinel timestamp equivalent to libavutil's `AV_NOPTS_VALUE`.
pub const AV_NOPTS_VALUE: i64 = i64::MIN;
/// Maximum representable VLC tick (`VLC_TICK_MAX`).
pub const VLC_TICK_MAX: VlcTick = i64::MAX;
/// Maximum supported decoded video dimension (`video.c` enforces 8192x8192).
pub const MAX_VIDEO_DIMENSION: u32 = 8192;
/// Maximum number of picture planes in VLC (`PICTURE_PLANE_MAX`).
pub const PICTURE_PLANE_MAX: usize = 5;
/// Maximum number of data pointers in `AVFrame` (`AV_NUM_DATA_POINTERS`).
pub const AV_NUM_DATA_POINTERS: usize = 8;

/// ST.2086 mastering display luminance scaling factor (`10000`).
pub const ST2086_LUMA_FACTOR: u64 = 10_000;
/// ST.2086 mastering display chromaticity scaling factor (`50000`).
pub const ST2086_PRIM_FACTOR: u64 = 50_000;
pub const ST2086_GREEN: usize = 0;
pub const ST2086_BLUE: usize = 1;
pub const ST2086_RED: usize = 2;
pub const LAV_RED: usize = 0;
pub const LAV_GREEN: usize = 1;
pub const LAV_BLUE: usize = 2;

/// Well-known VLC FourCC constants referenced by `video.c`.
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGBP: VlcFourcc = VlcFourcc::from_bytes(*b"RGBP");
pub const VLC_CODEC_VVC: VlcFourcc = VlcFourcc::from_bytes(*b"VVC1");
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");

/// Block / frame flags matching VLC `BLOCK_FLAG_*`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 1 << 0;
pub const BLOCK_FLAG_TYPE_I: u32 = 1 << 1;
pub const BLOCK_FLAG_CORRUPTED: u32 = 1 << 9;
pub const BLOCK_FLAG_PREROLL: u32 = 1 << 10;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 1 << 11;

/// Packet and frame flags matching libavcodec / libavutil.
pub const AV_PKT_FLAG_KEY: u32 = 0x0001;
pub const AV_FRAME_FLAG_CORRUPT: u32 = 1 << 0;
pub const AV_FRAME_FLAG_INTERLACED: u32 = 1 << 3;
pub const AV_FRAME_FLAG_TOP_FIELD_FIRST: u32 = 1 << 4;

/// Codec context flags matching libavcodec `AV_CODEC_FLAG_*`.
pub const AV_CODEC_FLAG_GRAY: u32 = 1 << 13;
pub const AV_CODEC_FLAG_LOW_DELAY: u32 = 1 << 19;
pub const AV_CODEC_FLAG_OUTPUT_CORRUPT: u32 = 1 << 23;
pub const AV_CODEC_FLAG_COPY_OPAQUE: u32 = 1 << 7;

/// Codec capabilities and descriptor properties.
pub const AV_CODEC_CAP_DR1: u32 = 1 << 1;
pub const AV_CODEC_PROP_FIELDS: u32 = 1 << 4;

/// Threading mode flags (`FF_THREAD_*`).
pub const FF_THREAD_FRAME: u32 = 1;
pub const FF_THREAD_SLICE: u32 = 2;
pub const FF_COMPLIANCE_EXPERIMENTAL: i32 = -2;

/// Stereo3D invert flag (`AV_STEREO3D_FLAG_INVERT`).
pub const AV_STEREO3D_FLAG_INVERT: u32 = 1 << 0;

/// Decoder status matching `VLCDEC_SUCCESS` / `VLCDEC_ECRITICAL`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// Frame-discard aggressiveness matching `enum AVDiscard`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Default)]
pub enum AvDiscard {
    None = -16,
    #[default]
    Default = 0,
    NonRef = 8,
    Bidir = 16,
    NonIntra = 24,
    NonKey = 32,
    All = 48,
}

impl AvDiscard {
    /// Maps VLC integer options (`avcodec-skiploopfilter`, `avcodec-skip-frame`,
    /// `avcodec-skip-idct`) identically to `InitVideoDecCommon`.
    pub const fn from_skip_option(val: i32, allow_none: bool) -> Self {
        if val >= 4 {
            Self::All
        } else if val == 3 {
            Self::NonKey
        } else if val == 2 {
            Self::Bidir
        } else if val == 1 {
            Self::NonRef
        } else if allow_none && val == -1 {
            Self::None
        } else {
            Self::Default
        }
    }
}

/// Codec identifiers explicitly branched on in `video.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvCodecId {
    #[default]
    None,
    Zmbv,
    Vc1,
    Theora,
    Tscc,
    Cscd,
    Cinepak,
    Hevc,
    Mpeg4,
    H263,
    Mpeg1Video,
    Mpeg2Video,
    Svq3,
    Av1,
    Other(u32),
}

/// Pixel formats referenced by `video.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AvPixelFormat {
    #[default]
    None,
    Pal8,
    D3d11vaVld,
    Dxva2Vld,
    Vaapi,
    Vdpau,
    Yuv420p,
    Nv12,
    Rgba,
    Other(i32),
}

/// Hardware pixel format probe order (`hwfmts[]` in `video.c`).
#[cfg(windows)]
pub const HWFMTS: &[AvPixelFormat] = &[
    AvPixelFormat::D3d11vaVld,
    AvPixelFormat::Dxva2Vld,
    AvPixelFormat::Vaapi,
    AvPixelFormat::Vdpau,
];

#[cfg(not(windows))]
pub const HWFMTS: &[AvPixelFormat] = &[AvPixelFormat::Vaapi, AvPixelFormat::Vdpau];

/// Adaptive frame-drop state machine in `decoder_sys_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum FrameDropMode {
    #[default]
    None,
    NonRef,
    AggressiveRecover,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video multiview / stereo mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum MultiviewMode {
    #[default]
    Mono2D,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// Video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

/// Video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular,
    Equirectangular,
    CubemapLayoutStandard,
}

/// Camera / viewpoint pose (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct Viewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// Stereo3D type matching libavutil `enum AVStereo3DType`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AvStereo3dType {
    Stereo2D,
    SideBySide,
    TopBottom,
    FrameSequence,
    Columns,
    Lines,
    Checkerboard,
}

/// Stereo3D view eye (`enum AVStereo3DView`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AvStereo3dView {
    #[default]
    Packed,
    Left,
    Right,
}

/// Signed rational matching libavutil `AVRational`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvRational {
    pub num: i32,
    pub den: i32,
}

impl AvRational {
    pub const fn new(num: i32, den: i32) -> Self {
        Self { num, den }
    }

    pub fn av_q2d(self) -> f64 {
        if self.den == 0 {
            0.0
        } else {
            self.num as f64 / self.den as f64
        }
    }
}

/// Per-frame tracking metadata carried across encode/decode reordering (`struct frame_info_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct FrameInfo {
    pub sequence_number: u64,
    pub eos: bool,
    pub display: bool,
}

/// 256-entry RGBA palette (`video_palette_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VideoPalette {
    pub entries: usize,
    pub palette: [[u8; 4]; AVPALETTE_COUNT],
}

impl Default for VideoPalette {
    fn default() -> Self {
        Self {
            entries: 0,
            palette: [[0; 4]; AVPALETTE_COUNT],
        }
    }
}

/// Mastering display metadata (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MasteringDisplayMetadata {
    pub primaries: [u16; 6],
    pub white_point: [u16; 2],
    pub max_luminance: u32,
    pub min_luminance: u32,
}

/// Content light level metadata (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct ContentLightMetadata {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// Dolby Vision NLQ method (`enum vlc_dovi_nlq_method_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum DoviNlqMethod {
    #[default]
    None,
    LinearDz,
}

/// Dolby Vision reshaping curve per component.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DoviReshapingCurve {
    pub num_pivots: u8,
    pub pivots: [u16; 9],
    pub mapping_idc: [u8; 8],
    pub poly_order: [u8; 8],
    pub poly_coef: [[i64; 3]; 8],
    pub mmr_order: [u8; 8],
    pub mmr_constant: [i64; 8],
    pub mmr_coef: [[[i64; 7]; 3]; 8],
}

impl Default for DoviReshapingCurve {
    fn default() -> Self {
        Self {
            num_pivots: 0,
            pivots: [0; 9],
            mapping_idc: [0; 8],
            poly_order: [0; 8],
            poly_coef: [[0; 3]; 8],
            mmr_order: [0; 8],
            mmr_constant: [0; 8],
            mmr_coef: [[[0; 7]; 3]; 8],
        }
    }
}

/// Dolby Vision NLQ parameters per component.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DoviNlqParams {
    pub nlq_offset: u16,
    pub vdr_in_max: u64,
    pub linear_deadzone_slope: u64,
    pub linear_deadzone_threshold: u64,
}

/// Dolby Vision metadata (`vlc_video_dovi_metadata_t` + `video_format_t::dovi` summary).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct DoviMetadata {
    pub version_major: u8,
    pub version_minor: u8,
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub coef_log2_denom: u8,
    pub nlq_method_idc: DoviNlqMethod,
    pub nonlinear_offset: [f32; 3],
    pub nonlinear_matrix: [f32; 9],
    pub linear_matrix: [f32; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [DoviReshapingCurve; 3],
    pub nlq: [DoviNlqParams; 3],
}

/// Input AV1/DOVI raw metadata for `map_dovi_metadata`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvDoviMetadata {
    pub bl_bit_depth: u8,
    pub el_bit_depth: u8,
    pub coef_log2_denom: u8,
    pub nlq_method_idc: DoviNlqMethod,
    pub ycc_to_rgb_offset: [AvRational; 3],
    pub ycc_to_rgb_matrix: [AvRational; 9],
    pub rgb_to_lms_matrix: [AvRational; 9],
    pub source_min_pq: u16,
    pub source_max_pq: u16,
    pub curves: [DoviReshapingCurve; 3],
    pub nlq: [DoviNlqParams; 3],
}

/// HDR10+ histogram entry (`vlc_video_hdr_dynamic_metadata_t::histogram`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct HdrDynamicHistogramEntry {
    pub percentage: u8,
    pub percentile: f32,
}

/// HDR10+ dynamic metadata (`vlc_video_hdr_dynamic_metadata_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct HdrDynamicMetadata {
    pub country_code: u8,
    pub application_version: u8,
    pub targeted_luminance: f32,
    pub maxscl: [f32; 3],
    pub average_maxrgb: f32,
    pub num_histogram: usize,
    pub histogram: [HdrDynamicHistogramEntry; 15],
    pub fraction_bright_pixels: f32,
    pub tone_mapping_flag: bool,
    pub knee_point_x: f32,
    pub knee_point_y: f32,
    pub num_bezier_anchors: usize,
    pub bezier_curve_anchors: [f32; 15],
}

/// Input libavutil `AVHDRPlusPercentile`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvHdrPlusPercentile {
    pub percentage: u8,
    pub percentile: AvRational,
}

/// Input libavutil `AVHDRPlusColorTransformParams`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvHdrPlusColorTransformParams {
    pub maxscl: [AvRational; 3],
    pub average_maxrgb: AvRational,
    pub num_distribution_maxrgb_percentiles: usize,
    pub distribution_maxrgb: Vec<AvHdrPlusPercentile>,
    pub fraction_bright_pixels: AvRational,
    pub tone_mapping_flag: bool,
    pub knee_point_x: AvRational,
    pub knee_point_y: AvRational,
    pub num_bezier_curve_anchors: usize,
    pub bezier_curve_anchors: Vec<AvRational>,
}

/// Input libavutil `AVDynamicHDRPlus`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvDynamicHdrPlus {
    pub itu_t_t35_country_code: u8,
    pub application_version: u8,
    pub targeted_system_display_maximum_luminance: AvRational,
    pub params: Vec<AvHdrPlusColorTransformParams>,
}

/// Input libavutil `AVMasteringDisplayMetadata`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvMasteringDisplayMetadata {
    pub has_luminance: bool,
    pub max_luminance: AvRational,
    pub min_luminance: AvRational,
    pub has_primaries: bool,
    pub display_primaries: [[AvRational; 2]; 3],
    pub white_point: [AvRational; 2],
}

/// Input libavutil `AVStereo3D`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AvStereo3d {
    pub stereo_type: AvStereo3dType,
    pub flags: u32,
    pub view: AvStereo3dView,
}

/// Ancillary payloads attached to decoded `Picture`s.
#[derive(Debug, Clone, PartialEq)]
pub enum AncillaryData {
    Dovi(DoviMetadata),
    Hdr10Plus(HdrDynamicMetadata),
    Icc(Vec<u8>),
}

/// Side-data items carried on an `AvFrame`.
#[derive(Debug, Clone, PartialEq)]
pub enum AvFrameSideData {
    MasteringDisplayMetadata(AvMasteringDisplayMetadata),
    ContentLightLevel(ContentLightMetadata),
    Stereo3D(AvStereo3d),
    A53Cc(Vec<u8>),
    DoviMetadata(AvDoviMetadata),
    DynamicHdrPlus(AvDynamicHdrPlus),
    IccProfile(Vec<u8>),
}

/// VLC `date_t` fractional tick accumulator for PTS interpolation.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateClock {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateClock {
    pub fn init(&mut self, divider_n: u32, divider_d: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_n;
        self.divider_den = divider_d;
        self.remainder = 0;
    }

    pub fn change(&mut self, divider_n: u32, divider_d: u32) {
        if self.divider_num != 0 && divider_n != 0 {
            self.remainder = ((self.remainder as u64 * divider_n as u64)
                / self.divider_num as u64) as u32;
        } else {
            self.remainder = 0;
        }
        self.divider_num = divider_n;
        self.divider_den = divider_d;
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
        let num = self.divider_num as i128;
        let den = self.divider_den as i128;
        let total = (nb_samples as i128) * (CLOCK_FREQ as i128) * den + (self.remainder as i128);
        let inc = total / num;
        self.remainder = (total % num) as u32;
        self.date = self.date.saturating_add(inc as i64);
        self.date
    }
}

/// Closed-captions accumulator (`cc_data_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct CcData {
    pub reorder: bool,
    pub data: Vec<u8>,
    pub channels_608: u64,
    pub channels_708: u64,
}

impl CcData {
    pub fn init(&mut self) {
        self.reorder = false;
        self.data.clear();
        self.channels_608 = 0;
        self.channels_708 = 0;
    }

    pub fn flush(&mut self) {
        self.data.clear();
    }

    pub fn extract_raw(&mut self, payload: &[u8]) {
        self.data.extend_from_slice(payload);
    }
}

/// Closed-captions stream descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub channels_608: u64,
    pub channels_708: u64,
    pub reorder_depth: i32,
}

/// Video format description (`video_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub x_offset: u32,
    pub y_offset: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub color_range: ColorRange,
    pub orientation: VideoOrientation,
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: MultiviewMode,
    pub multiview_right_eye_first: bool,
    pub pose: Viewpoint,
    pub mastering: MasteringDisplayMetadata,
    pub dovi: DoviMetadata,
    pub lighting: ContentLightMetadata,
    pub palette: Option<VideoPalette>,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl EsFormat {
    pub fn change(&mut self, category: EsCategory, codec: VlcFourcc) {
        self.category = category;
        self.codec = codec;
    }
}

/// Single picture plane (`plane_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PicturePlane {
    pub pixels: Vec<u8>,
    pub pitch: usize,
    pub lines: usize,
    pub visible_lines: usize,
    pub pixel_pitch: usize,
}

/// Shared picture payload (`picture_t`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct PictureData {
    pub format: VideoFormat,
    pub planes: Vec<PicturePlane>,
    pub date: VlcTick,
    pub force: bool,
    pub nb_fields: i32,
    pub progressive: bool,
    pub top_field_first: bool,
    pub still: bool,
    pub multiview_left_eye: bool,
    pub ancillaries: Vec<AncillaryData>,
}

/// Reference-counted picture handle modeling `picture_Hold` / `picture_Clone` / `picture_Release`.
#[derive(Debug, Clone)]
pub struct Picture {
    inner: Arc<Mutex<PictureData>>,
}

impl Picture {
    pub fn new(data: PictureData) -> Self {
        Self {
            inner: Arc::new(Mutex::new(data)),
        }
    }

    pub fn hold(&self) -> Self {
        self.clone()
    }

    pub fn clone_shallow(&self) -> Self {
        self.clone()
    }

    pub fn ref_count(&self) -> usize {
        Arc::strong_count(&self.inner)
    }

    pub fn with_data<R>(&self, f: impl FnOnce(&PictureData) -> R) -> R {
        let guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&guard)
    }

    pub fn with_data_mut<R>(&self, f: impl FnOnce(&mut PictureData) -> R) -> R {
        let mut guard = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }
}

impl PartialEq for Picture {
    fn eq(&self, other: &Self) -> bool {
        if Arc::ptr_eq(&self.inner, &other.inner) {
            let a = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            return *a == *a;
        }
        let a_ptr = Arc::as_ptr(&self.inner) as usize;
        let b_ptr = Arc::as_ptr(&other.inner) as usize;
        if a_ptr < b_ptr {
            let a = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            let b = other.inner.lock().unwrap_or_else(|e| e.into_inner());
            *a == *b
        } else {
            let b = other.inner.lock().unwrap_or_else(|e| e.into_inner());
            let a = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            *a == *b
        }
    }
}

/// Decoded frame passed from `avcodec_receive_frame` (`AVFrame`).
#[derive(Debug, Clone, PartialEq)]
pub struct AvFrame {
    pub width: i32,
    pub height: i32,
    pub format: AvPixelFormat,
    pub data: [Vec<u8>; AV_NUM_DATA_POINTERS],
    pub linesize: [usize; AV_NUM_DATA_POINTERS],
    pub best_effort_timestamp: i64,
    pub pkt_dts: i64,
    pub repeat_pict: i32,
    pub flags: u32,
    pub interlaced_frame: bool,
    pub top_field_first: bool,
    pub reordered_opaque: i64,
    pub opaque_info: Option<FrameInfo>,
    pub picture: Option<Picture>,
    pub side_data: Vec<AvFrameSideData>,
}

impl Default for AvFrame {
    fn default() -> Self {
        Self {
            width: 0,
            height: 0,
            format: AvPixelFormat::None,
            data: Default::default(),
            linesize: [0; AV_NUM_DATA_POINTERS],
            best_effort_timestamp: AV_NOPTS_VALUE,
            pkt_dts: AV_NOPTS_VALUE,
            repeat_pict: 0,
            flags: 0,
            interlaced_frame: false,
            top_field_first: false,
            reordered_opaque: 0,
            opaque_info: None,
            picture: None,
            side_data: Vec::new(),
        }
    }
}

/// Encoded packet passed to `avcodec_send_packet` (`AVPacket`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvPacket {
    pub data: Vec<u8>,
    pub pts: i64,
    pub dts: i64,
    pub flags: u32,
    pub palette_side_data: Option<Vec<u8>>,
    pub opaque_info: Option<FrameInfo>,
    pub reordered_opaque: i64,
}

/// Pixel format descriptor (`AVPixFmtDescriptor`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvPixFmtDescriptor {
    pub name: String,
    pub hwaccel: bool,
}

/// Codec descriptor (`AVCodecDescriptor`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvCodecDescriptor {
    pub props: u32,
}

/// Codec definition (`AVCodec`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AvCodec {
    pub id: AvCodecId,
    pub name: String,
    pub capabilities: u32,
}

impl Default for AvCodec {
    fn default() -> Self {
        Self {
            id: AvCodecId::None,
            name: String::new(),
            capabilities: 0,
        }
    }
}

/// libavcodec context (`AVCodecContext`).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AvCodecContext {
    pub codec_tag: u32,
    pub flags: u32,
    pub strict_std_compliance: i32,
    pub skip_loop_filter: AvDiscard,
    pub skip_frame: AvDiscard,
    pub skip_idct: AvDiscard,
    pub thread_count: i32,
    pub thread_type: u32,
    pub active_thread_type: u32,
    pub width: i32,
    pub height: i32,
    pub coded_width: i32,
    pub coded_height: i32,
    pub bits_per_coded_sample: i32,
    pub pix_fmt: AvPixelFormat,
    pub sw_pix_fmt: AvPixelFormat,
    pub sample_aspect_ratio: AvRational,
    pub framerate: AvRational,
    pub time_base: AvRational,
    pub profile: i32,
    pub level: i32,
    pub extradata: Vec<u8>,
    pub reordered_opaque: i64,
    pub is_open: bool,
    pub codec_descriptor: AvCodecDescriptor,
    pub has_hwaccel_context: bool,
}

/// Decoder runtime options corresponding to VLC `var_*` configuration lookups.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DecoderConfig {
    pub grayscale: bool,
    pub low_delay: bool,
    pub avcodec_skiploopfilter: i32,
    pub avcodec_hurry_up: bool,
    pub avcodec_corrupted: bool,
    pub avcodec_skip_frame: i32,
    pub avcodec_skip_idct: i32,
    pub avcodec_dr: bool,
    pub avcodec_threads: i32,
    pub cpu_count: i32,
    pub is_win_uwp: bool,
}

impl Default for DecoderConfig {
    fn default() -> Self {
        Self {
            grayscale: false,
            low_delay: false,
            avcodec_skiploopfilter: 0,
            avcodec_hurry_up: true,
            avcodec_corrupted: false,
            avcodec_skip_frame: 0,
            avcodec_skip_idct: 0,
            avcodec_dr: true,
            avcodec_threads: 0,
            cpu_count: 4,
            is_win_uwp: false,
        }
    }
}

/// Hardware acceleration handle (`vlc_va_t` + `vlc_video_context`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VaSession {
    pub id: u64,
    pub hwfmt: AvPixelFormat,
    pub dec_device_id: u64,
    pub vctx_id: u64,
    pub use_hwframes: bool,
    pub extra_pictures: u32,
}

/// Error codes returned by libavcodec `send_packet` / `receive_frame`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AvCodecCallError {
    Eagain,
    Eof,
    Enomem,
    Einval,
    Other(i32),
}

/// Parsed AV1 sequence header subset used by `ExtractAV1Profile`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Av1SequenceHeader {
    pub chroma: VlcFourcc,
    pub max_width: u32,
    pub max_height: u32,
    pub frame_rate_num: Option<u32>,
    pub frame_rate_den: Option<u32>,
    pub profile: i32,
    pub level: i32,
    pub tier: i32,
}

/// Abstract backend providing libavcodec, VA, and VLC core callbacks.
pub trait AvcodecVideoBackend {
    fn get_vlc_chroma(&self, fmt: &mut VideoFormat, pix_fmt: AvPixelFormat) -> VlcResult<()>;
    fn find_ffmpeg_chroma(&self, chroma: VlcFourcc) -> Option<(AvPixelFormat, bool)>;
    fn fourcc_chroma_bpp(&self, chroma: VlcFourcc) -> i32;
    fn align_dimensions(
        &self,
        ctx: &AvCodecContext,
        width: i32,
        height: i32,
    ) -> (i32, i32, [usize; AV_NUM_DATA_POINTERS]);
    fn pix_fmt_desc(&self, pix_fmt: AvPixelFormat) -> Option<AvPixFmtDescriptor>;
    fn set_av_color_settings(&self, fmt: &VideoFormat, ctx: &mut AvCodecContext);
    fn get_vlc_color_settings(&self, ctx: &AvCodecContext, fmt: &mut VideoFormat);
    fn open_codec(&mut self, ctx: &mut AvCodecContext, codec: &AvCodec) -> VlcResult<()>;
    fn flush_buffers(&mut self, ctx: &mut AvCodecContext);
    fn send_packet(
        &mut self,
        ctx: &mut AvCodecContext,
        pkt: Option<&AvPacket>,
    ) -> Result<(), AvCodecCallError>;
    fn receive_frame(&mut self, ctx: &mut AvCodecContext) -> Result<AvFrame, AvCodecCallError>;
    fn default_get_format(
        &self,
        ctx: &AvCodecContext,
        fmts: &[AvPixelFormat],
    ) -> AvPixelFormat;
    fn default_get_buffer(
        &mut self,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
        flags: i32,
    ) -> VlcResult<()>;

    fn va_might_decode(&self, hwfmt: AvPixelFormat) -> bool;
    fn get_decoder_device(&mut self) -> Option<u64>;
    fn open_va(
        &mut self,
        ctx: &mut AvCodecContext,
        hwfmt: AvPixelFormat,
        src_desc: Option<&AvPixFmtDescriptor>,
        dec_device_id: u64,
        fmt_out: &mut VideoFormat,
        prev_vctx: Option<u64>,
    ) -> VlcResult<VaSession>;
    fn close_va(&mut self, va: &VaSession, ctx: Option<&mut AvCodecContext>);
    fn va_get_frame(
        &mut self,
        va: &VaSession,
        pic: &Picture,
        ctx: &mut AvCodecContext,
        frame: &mut AvFrame,
    ) -> VlcResult<()>;

    fn parse_av1_sequence_header(&self, obu: &[u8]) -> Option<Av1SequenceHeader>;

    fn update_video_format(&mut self, fmt_out: &EsFormat) -> VlcResult<()>;
    fn update_video_output(&mut self, fmt_out: &EsFormat, vctx_id: Option<u64>) -> VlcResult<()>;
    fn new_picture(&mut self, fmt_out: &EsFormat) -> Option<Picture>;
    fn queue_video(&mut self, pic: Picture);
    fn queue_cc(&mut self, cc_frame: VlcFrame, desc: DecoderCcDesc);
    fn get_display_date(&self, current_time: VlcTick, pts: VlcTick) -> VlcTick;
    fn now_tick(&self) -> VlcTick;
}

/// Protected decoder state guarded by `lock` in `decoder_sys_t`.
#[derive(Debug, Clone, Default)]
pub struct LockedDecoderState {
    pub pts: DateClock,
    pub dr_failure: bool,
    pub fmt_out: EsFormat,
}

/// Video decoder descriptor (`decoder_sys_t`).
#[derive(Debug)]
pub struct VideoDecoderSys {
    pub context: AvCodecContext,
    pub codec: AvCodec,
    pub cc: CcData,

    pub hurry_up: bool,
    pub show_corrupted: bool,
    pub from_preroll: bool,
    pub hardware_only: bool,
    pub no_frame_drop: bool,
    pub skip_frame: AvDiscard,

    pub next_sequence_number: u64,
    pub frame_info: [FrameInfo; FRAME_INFO_DEPTH],

    pub framedrop: FrameDropMode,
    pub late_frames: i32,
    pub last_output_frame: i64,
    pub last_late_delay: VlcTick,

    pub direct_rendering: bool,
    pub first_frame: bool,
    pub palette_sent: bool,

    pub va: Option<VaSession>,
    pub pix_fmt: AvPixelFormat,
    pub profile: i32,
    pub level: i32,
    pub vctx_out: Option<u64>,
    pub use_hwframes: bool,

    pub decoder_width: u32,
    pub decoder_height: u32,

    pub locked: Mutex<LockedDecoderState>,
}

impl VideoDecoderSys {
    pub fn new(context: AvCodecContext, codec: AvCodec, hardware_only: bool) -> Self {
        Self {
            context,
            codec,
            cc: CcData::default(),
            hurry_up: true,
            show_corrupted: false,
            from_preroll: false,
            hardware_only,
            no_frame_drop: false,
            skip_frame: AvDiscard::Default,
            next_sequence_number: 0,
            frame_info: [FrameInfo::default(); FRAME_INFO_DEPTH],
            framedrop: FrameDropMode::None,
            late_frames: 0,
            last_output_frame: -1,
            last_late_delay: 0,
            direct_rendering: false,
            first_frame: true,
            palette_sent: true,
            va: None,
            pix_fmt: AvPixelFormat::None,
            profile: -1,
            level: -1,
            vctx_out: None,
            use_hwframes: false,
            decoder_width: 0,
            decoder_height: 0,
            locked: Mutex::new(LockedDecoderState::default()),
        }
    }
}

/// Top-level VLC video decoder instance (`decoder_t` + `decoder_sys_t`).
#[derive(Debug)]
pub struct VideoDecoder {
    pub fmt_in: EsFormat,
    pub frame_drop_allowed: bool,
    pub extra_picture_buffers: u32,
    pub sys: VideoDecoderSys,
    pub config: DecoderConfig,
    pub logs: Vec<String>,
    pub queued_pictures: VecDeque<Picture>,
    pub queued_cc: VecDeque<(VlcFrame, DecoderCcDesc)>,
}

/// Computes `ffmpeg_CodecTag`: packs `VlcFourcc` bytes into a little-endian `u32`.
pub const fn ffmpeg_codec_tag(fcc: VlcFourcc) -> u32 {
    let p = fcc.to_bytes();
    (p[0] as u32) | ((p[1] as u32) << 8) | ((p[2] as u32) << 16) | ((p[3] as u32) << 24)
}

/// Returns `true` for stateful delta-only codecs where dropping frames corrupts output.
pub const fn ffmpeg_codec_forbids_frame_drop(codec: AvCodecId) -> bool {
    matches!(codec, AvCodecId::Zmbv)
}

/// Copies an 8-bit libavcodec palette (`AVPALETTE_COUNT` entries) into VLC RGBA order.
pub fn lavc_frame8_palette_copy(dst: &mut VideoPalette, src: &[u8]) -> VlcResult<()> {
    if src.len() < AVPALETTE_SIZE {
        return Err(VlcError::InvalidArg("palette buffer too small".into()));
    }
    for (i, entry) in dst.palette.iter_mut().enumerate() {
        let off = i * 4;
        #[cfg(target_endian = "big")]
        {
            // AV mem is ARGB in byte order
            entry[0] = src[off + 1];
            entry[1] = src[off + 2];
            entry[2] = src[off + 3];
            entry[3] = src[off];
        }
        #[cfg(not(target_endian = "big"))]
        {
            // AV mem is BGRA in byte order
            entry[0] = src[off + 2];
            entry[1] = src[off + 1];
            entry[2] = src[off];
            entry[3] = src[off + 3];
        }
    }
    dst.entries = AVPALETTE_COUNT;
    Ok(())
}

/// Checks chroma and color range compatibility (`chroma_compatible`).
pub fn chroma_compatible(a: &VideoFormat, b: &VideoFormat) -> bool {
    if a.chroma != b.chroma {
        return false;
    }
    if a.color_range != b.color_range && a.color_range != ColorRange::Undef {
        return false;
    }
    true
}

/// Maps libavutil Dolby Vision metadata to VLC `DoviMetadata`.
pub fn map_dovi_metadata(data: &AvDoviMetadata) -> DoviMetadata {
    let mut out = DoviMetadata {
        bl_bit_depth: data.bl_bit_depth,
        el_bit_depth: data.el_bit_depth,
        coef_log2_denom: data.coef_log2_denom,
        nlq_method_idc: data.nlq_method_idc,
        source_min_pq: data.source_min_pq,
        source_max_pq: data.source_max_pq,
        curves: data.curves,
        nlq: data.nlq,
        ..Default::default()
    };
    for (dst, src) in out.nonlinear_offset.iter_mut().zip(data.ycc_to_rgb_offset.iter()) {
        *dst = src.av_q2d() as f32;
    }
    for (dst, src) in out.nonlinear_matrix.iter_mut().zip(data.ycc_to_rgb_matrix.iter()) {
        *dst = src.av_q2d() as f32;
    }
    for (dst, src) in out.linear_matrix.iter_mut().zip(data.rgb_to_lms_matrix.iter()) {
        *dst = src.av_q2d() as f32;
    }
    out
}

/// Maps libavutil HDR10+ dynamic metadata to VLC `HdrDynamicMetadata`.
pub fn map_hdrplus_metadata(data: &AvDynamicHdrPlus) -> VlcResult<HdrDynamicMetadata> {
    let pars = data
        .params
        .first()
        .ok_or_else(|| VlcError::InvalidArg("HDR10+ metadata has zero windows".into()))?;

    let mut out = HdrDynamicMetadata {
        country_code: data.itu_t_t35_country_code,
        application_version: data.application_version,
        targeted_luminance: data.targeted_system_display_maximum_luminance.av_q2d() as f32,
        average_maxrgb: pars.average_maxrgb.av_q2d() as f32,
        fraction_bright_pixels: pars.fraction_bright_pixels.av_q2d() as f32,
        tone_mapping_flag: pars.tone_mapping_flag,
        ..Default::default()
    };

    for (dst, src) in out.maxscl.iter_mut().zip(pars.maxscl.iter()) {
        *dst = src.av_q2d() as f32;
    }

    let hist_count = pars
        .num_distribution_maxrgb_percentiles
        .min(pars.distribution_maxrgb.len())
        .min(out.histogram.len());
    out.num_histogram = hist_count;
    for i in 0..hist_count {
        let pct = pars.distribution_maxrgb[i];
        out.histogram[i] = HdrDynamicHistogramEntry {
            percentage: pct.percentage,
            percentile: pct.percentile.av_q2d() as f32,
        };
    }

    if out.tone_mapping_flag {
        out.knee_point_x = pars.knee_point_x.av_q2d() as f32;
        out.knee_point_y = pars.knee_point_y.av_q2d() as f32;
        let anchor_count = pars
            .num_bezier_curve_anchors
            .min(pars.bezier_curve_anchors.len())
            .min(out.bezier_curve_anchors.len());
        out.num_bezier_anchors = anchor_count;
        for i in 0..anchor_count {
            out.bezier_curve_anchors[i] = pars.bezier_curve_anchors[i].av_q2d() as f32;
        }
    }

    Ok(out)
}

#[inline]
const fn from_av_rat(default_factor: u64, r: AvRational) -> u64 {
    if r.den == 0 {
        0
    } else {
        ((default_factor as i128 * r.num as i128) / r.den as i128) as u64
    }
}

#[inline]
const fn to_av_ts(tick: VlcTick) -> i64 {
    tick
}

#[inline]
const fn from_av_ts(ts: i64) -> VlcTick {
    ts
}

impl VideoDecoder {
    /// Initializes a software-capable video decoder (`InitVideoDec`).
    pub fn init_video_dec(
        fmt_in: EsFormat,
        config: DecoderConfig,
        context: AvCodecContext,
        codec: AvCodec,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<Self> {
        let mut dec = Self {
            fmt_in,
            frame_drop_allowed: true,
            extra_picture_buffers: 0,
            sys: VideoDecoderSys::new(context, codec, false),
            config,
            logs: Vec::new(),
            queued_pictures: VecDeque::new(),
            queued_cc: VecDeque::new(),
        };
        dec.init_video_dec_common(backend)?;
        Ok(dec)
    }

    /// Initializes an AV1 hardware-only video decoder (`InitVideoHwDec`).
    pub fn init_video_hw_dec(
        fmt_in: EsFormat,
        config: DecoderConfig,
        mut context: AvCodecContext,
        codec: AvCodec,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Unsupported("InitVideoHwDec only supports AV1".into()));
        }

        let mut profile = -1;
        let mut level = -1;
        Self::extract_av1_profile(&mut context, &fmt_in, &mut profile, &mut level, backend)?;

        let mut dec = Self {
            fmt_in,
            frame_drop_allowed: true,
            extra_picture_buffers: 0,
            sys: VideoDecoderSys::new(context, codec, true),
            config,
            logs: Vec::new(),
            queued_pictures: VecDeque::new(),
            queued_cc: VecDeque::new(),
        };
        dec.sys.profile = profile;
        dec.sys.level = level;
        dec.sys.pix_fmt = AvPixelFormat::None;

        dec.init_video_dec_common(backend)?;

        let sw_pix_fmt = dec.sys.context.sw_pix_fmt;
        let src_desc = backend.pix_fmt_desc(sw_pix_fmt);
        for &hwfmt in HWFMTS {
            let mut dec_device = None;
            if dec
                .update_hw_video_format(hwfmt, sw_pix_fmt, &mut dec_device, backend)
                .is_err()
            {
                continue;
            }
            if let Some(dev_id) = dec_device {
                if dec
                    .open_va(hwfmt, src_desc.as_ref(), dev_id, None, backend)
                    .is_ok()
                {
                    return Ok(dec);
                }
            }
        }

        dec.end_video_dec(backend);
        Err(VlcError::Generic("no matching hardware decoder".into()))
    }

    fn frame_info_init(&mut self) {
        self.sys.next_sequence_number = 0;
        self.sys.context.reordered_opaque = 0;
    }

    fn frame_info_add(&mut self, pkt: &mut AvPacket) -> FrameInfo {
        let seq = self.sys.next_sequence_number;
        self.sys.next_sequence_number = self.sys.next_sequence_number.wrapping_add(1);
        self.sys.context.reordered_opaque = seq as i64;
        let info = FrameInfo {
            sequence_number: seq,
            eos: false,
            display: true,
        };
        let slot = (seq as usize) % FRAME_INFO_DEPTH;
        self.sys.frame_info[slot] = info;
        pkt.reordered_opaque = seq as i64;
        pkt.opaque_info = Some(info);
        info
    }

    fn frame_info_update_flags(&mut self, seq: u64, eos: bool, display: bool) {
        let slot = (seq as usize) % FRAME_INFO_DEPTH;
        self.sys.frame_info[slot].eos = eos;
        self.sys.frame_info[slot].display = display;
    }

    fn frame_info_get(&self, frame: &AvFrame) -> Option<FrameInfo> {
        if let Some(info) = frame.opaque_info {
            let slot = (info.sequence_number as usize) % FRAME_INFO_DEPTH;
            return Some(self.sys.frame_info[slot]);
        }
        if frame.reordered_opaque >= 0 {
            let slot = (frame.reordered_opaque as usize) % FRAME_INFO_DEPTH;
            return Some(self.sys.frame_info[slot]);
        }
        None
    }

    const fn next_pkt_sequence_number(&self) -> i64 {
        self.sys.next_sequence_number as i64
    }

    const fn frame_sequence_number(frame: &AvFrame, info: &FrameInfo) -> i64 {
        if frame.opaque_info.is_some() {
            info.sequence_number as i64
        } else {
            frame.reordered_opaque
        }
    }

    /// Extracts AV1 sequence header parameters from ISOBMFF/Matroska extradata (`ExtractAV1Profile`).
    pub fn extract_av1_profile(
        ctx: &mut AvCodecContext,
        fmt_in: &EsFormat,
        profile_out: &mut i32,
        level_out: &mut i32,
        backend: &dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        if fmt_in.extra.len() <= 4 {
            return Err(VlcError::Unsupported("missing AV1 extra data".into()));
        }
        let obu = &fmt_in.extra[4..];
        let seq = backend
            .parse_av1_sequence_header(obu)
            .ok_or_else(|| VlcError::Unsupported("invalid AV1 sequence header OBU".into()))?;

        if seq.chroma.0 == 0 {
            return Err(VlcError::Unsupported("unsupported AV1 chroma".into()));
        }
        let (sw_pix_fmt, uv_flipped) = backend
            .find_ffmpeg_chroma(seq.chroma)
            .ok_or_else(|| VlcError::Unsupported("no matching ffmpeg chroma for AV1".into()))?;
        if sw_pix_fmt == AvPixelFormat::None || uv_flipped {
            return Err(VlcError::Unsupported("invalid AV1 software pixel format".into()));
        }

        ctx.sw_pix_fmt = sw_pix_fmt;
        ctx.width = seq.max_width as i32;
        ctx.coded_width = seq.max_width as i32;
        ctx.height = seq.max_height as i32;
        ctx.coded_height = seq.max_height as i32;

        if fmt_in.video.frame_rate == 0 || fmt_in.video.frame_rate_base == 0 {
            if let (Some(num), Some(den)) = (seq.frame_rate_num, seq.frame_rate_den) {
                ctx.framerate = AvRational::new(num as i32, den as i32);
            }
        }

        *profile_out = seq.profile;
        *level_out = seq.level;
        ctx.profile = seq.profile;
        Ok(())
    }

    /// Computes decoder output `VideoFormat` (`lavc_GetVideoFormat`).
    pub fn get_video_format(
        &self,
        pix_fmt: AvPixelFormat,
        sw_pix_fmt: AvPixelFormat,
        has_existing_palette: bool,
        backend: &dyn AvcodecVideoBackend,
    ) -> VlcResult<VideoFormat> {
        let ctx = &self.sys.context;
        let mut width = ctx.coded_width;
        let mut height = ctx.coded_height;
        let mut fmt = VideoFormat::default();

        if pix_fmt == sw_pix_fmt {
            backend.get_vlc_chroma(&mut fmt, pix_fmt)?;
            if pix_fmt == AvPixelFormat::Pal8 && !has_existing_palette {
                fmt.chroma = VLC_CODEC_XRGB;
            }
            let (aligned_w, aligned_h, _) = backend.align_dimensions(ctx, width, height);
            width = aligned_w;
            height = aligned_h;
        }

        if width <= 0
            || height <= 0
            || width > MAX_VIDEO_DIMENSION as i32
            || height > MAX_VIDEO_DIMENSION as i32
            || width < ctx.width
            || height < ctx.height
        {
            return Err(VlcError::InvalidArg(format!(
                "Invalid frame size {}x{} vsz {}x{}",
                width, height, ctx.width, ctx.height
            )));
        }

        fmt.width = width as u32;
        fmt.height = height as u32;

        if self.fmt_in.video.visible_width != 0
            && self.fmt_in.video.visible_width <= ctx.width as u32
            && self.fmt_in.video.visible_height != 0
            && self.fmt_in.video.visible_height <= ctx.height as u32
        {
            fmt.visible_width = self.fmt_in.video.visible_width;
            fmt.visible_height = self.fmt_in.video.visible_height;
            fmt.x_offset = self.fmt_in.video.x_offset;
            fmt.y_offset = self.fmt_in.video.y_offset;
        } else {
            fmt.visible_width = ctx.width as u32;
            fmt.visible_height = ctx.height as u32;
            fmt.x_offset = 0;
            fmt.y_offset = 0;
        }

        if self.fmt_in.video.sar_num > 0 && self.fmt_in.video.sar_den > 0 {
            fmt.sar_num = self.fmt_in.video.sar_num;
            fmt.sar_den = self.fmt_in.video.sar_den;
        } else {
            fmt.sar_num = ctx.sample_aspect_ratio.num.max(0) as u32;
            fmt.sar_den = ctx.sample_aspect_ratio.den.max(0) as u32;
            if fmt.sar_num == 0 || fmt.sar_den == 0 {
                fmt.sar_num = 1;
                fmt.sar_den = 1;
            }
        }

        if self.fmt_in.video.frame_rate > 0 && self.fmt_in.video.frame_rate_base > 0 {
            fmt.frame_rate = self.fmt_in.video.frame_rate;
            fmt.frame_rate_base = self.fmt_in.video.frame_rate_base;
        } else if ctx.framerate.num > 0 && ctx.framerate.den > 0 {
            fmt.frame_rate = ctx.framerate.num as u32;
            fmt.frame_rate_base = ctx.framerate.den as u32;
        } else if ctx.time_base.num > 0 && ctx.time_base.den > 0 {
            fmt.frame_rate = ctx.time_base.den as u32;
            fmt.frame_rate_base = ctx.time_base.num as u32;
        }

        backend.get_vlc_color_settings(ctx, &mut fmt);
        Ok(fmt)
    }

    /// Updates `fmt_out` and `pts` date clock (`lavc_UpdateVideoFormat`).
    pub fn update_video_format_state(
        &mut self,
        fmt: AvPixelFormat,
        swfmt: AvPixelFormat,
        backend: &dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        let has_palette = {
            let guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.fmt_out.video.palette.is_some()
        };
        let mut fmt_out = self.get_video_format(fmt, swfmt, has_palette, backend)?;

        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
        if guard.pts.divider_num != 0 {
            guard.pts.change(fmt_out.frame_rate, fmt_out.frame_rate_base);
        } else {
            guard.pts.init(fmt_out.frame_rate, fmt_out.frame_rate_base);
        }

        fmt_out.palette = guard.fmt_out.video.palette.take();
        let chroma = if fmt == swfmt {
            fmt_out.chroma
        } else {
            VlcFourcc(0)
        };

        guard.fmt_out.change(EsCategory::Video, chroma);
        guard.fmt_out.video = fmt_out;
        guard.fmt_out.video.chroma = chroma;
        guard.fmt_out.video.orientation = self.fmt_in.video.orientation;
        guard.fmt_out.video.projection_mode = self.fmt_in.video.projection_mode;
        guard.fmt_out.video.multiview_mode = self.fmt_in.video.multiview_mode;
        guard.fmt_out.video.pose = self.fmt_in.video.pose;
        if self.fmt_in.video.mastering.max_luminance != 0 {
            guard.fmt_out.video.mastering = self.fmt_in.video.mastering;
        }
        if self.fmt_in.video.dovi.version_major != 0 {
            guard.fmt_out.video.dovi = self.fmt_in.video.dovi;
        }
        guard.fmt_out.video.lighting = self.fmt_in.video.lighting;

        self.sys.decoder_width = guard.fmt_out.video.width;
        self.sys.decoder_height = guard.fmt_out.video.height;
        Ok(())
    }

    /// Copies a decoded `AVFrame` into a `Picture` when direct rendering is inactive (`lavc_CopyPicture`).
    pub fn copy_picture(
        &self,
        pic: &Picture,
        frame: &AvFrame,
        backend: &dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        let mut test_chroma = VideoFormat::default();
        if backend.get_vlc_chroma(&mut test_chroma, frame.format).is_err() {
            let name = backend
                .pix_fmt_desc(frame.format)
                .map(|d| d.name)
                .unwrap_or_else(|| "unknown".into());
            return Err(VlcError::Unsupported(format!(
                "Unsupported decoded output format {:?} ({})",
                self.sys.context.pix_fmt, name
            )));
        }

        pic.with_data_mut(|pic_data| {
            if !chroma_compatible(&test_chroma, &pic_data.format)
                || frame.width != pic_data.format.visible_width as i32
                || frame.height < pic_data.format.visible_height as i32
            {
                return Err(VlcError::Generic(
                    "dropping frame because the vout changed".into(),
                ));
            }

            for (plane_idx, plane) in pic_data.planes.iter_mut().enumerate() {
                if plane_idx >= AV_NUM_DATA_POINTERS {
                    break;
                }
                let src = &frame.data[plane_idx];
                let src_stride = frame.linesize[plane_idx];
                let dst_stride = plane.pitch;
                let copy_len = src_stride.min(dst_stride);
                for line in 0..plane.visible_lines {
                    let src_off = line.saturating_mul(src_stride);
                    let dst_off = line.saturating_mul(dst_stride);
                    if src_off + copy_len > src.len() || dst_off + copy_len > plane.pixels.len() {
                        break;
                    }
                    plane.pixels[dst_off..dst_off + copy_len]
                        .copy_from_slice(&src[src_off..src_off + copy_len]);
                }
            }
            Ok(())
        })
    }

    /// Initializes codec extradata (`ffmpeg_InitCodec`), including SVQ3 SMI atom stripping.
    pub fn init_codec_extradata(&mut self) {
        let extra = &self.fmt_in.extra;
        if extra.is_empty() {
            return;
        }

        if self.sys.codec.id == AvCodecId::Svq3 {
            let mut buf = vec![0u8; extra.len() + 12];
            buf[0..4].copy_from_slice(b"SVQ3");
            buf[4..12].fill(0);
            buf[12..].copy_from_slice(extra);

            let total_len = buf.len();
            if total_len > 0x5a && &buf[0x56..0x5a] != b"SMI " {
                let mut offset = 0x52usize;
                while offset + 8 < total_len {
                    let atom_size = u32::from_be_bytes([
                        buf[offset],
                        buf[offset + 1],
                        buf[offset + 2],
                        buf[offset + 3],
                    ]) as usize;
                    if atom_size <= 1 {
                        break;
                    }
                    if &buf[offset + 4..offset + 8] == b"SMI " {
                        buf.copy_within(offset..total_len, 0x52);
                        break;
                    }
                    match offset.checked_add(atom_size) {
                        Some(next) => offset = next,
                        None => break,
                    }
                }
            }

            self.sys.context.extradata = buf;
        } else {
            self.sys.context.extradata = extra.clone();
        }
    }

    /// Opens the underlying libavcodec codec (`OpenVideoCodec`).
    /// Returns `Ok(true)` if waiting for extradata (VC1/Theora), `Ok(false)` on open success.
    pub fn open_video_codec(&mut self, backend: &mut dyn AvcodecVideoBackend) -> VlcResult<bool> {
        if self.sys.context.extradata.is_empty()
            && matches!(self.sys.codec.id, AvCodecId::Vc1 | AvCodecId::Theora)
        {
            self.logs.push(format!(
                "waiting for extra data for codec {}",
                self.sys.codec.name
            ));
            return Ok(true);
        }

        let ctx = &mut self.sys.context;
        ctx.width = self.fmt_in.video.visible_width as i32;
        ctx.height = self.fmt_in.video.visible_height as i32;
        if ctx.coded_width == 0 || ctx.coded_height == 0 {
            ctx.coded_width = self.fmt_in.video.width as i32;
            ctx.coded_height = self.fmt_in.video.height as i32;
        }

        ctx.bits_per_coded_sample = backend.fourcc_chroma_bpp(self.fmt_in.video.chroma);
        if ctx.bits_per_coded_sample == 0 && self.fmt_in.profile == -1 && self.fmt_in.level != -1 {
            ctx.bits_per_coded_sample = self.fmt_in.level;
        }
        self.sys.pix_fmt = AvPixelFormat::None;
        self.sys.cc.init();

        backend.set_av_color_settings(&self.fmt_in.video, ctx);

        let low_fps = self.fmt_in.video.frame_rate_base != 0
            && self.fmt_in.video.frame_rate != 0
            && (self.fmt_in.video.frame_rate as f64 / self.fmt_in.video.frame_rate_base as f64)
                < 6.0;
        if self.config.low_delay || low_fps {
            ctx.flags |= AV_CODEC_FLAG_LOW_DELAY;
        }

        backend.open_codec(ctx, &self.sys.codec)?;
        ctx.is_open = true;

        match ctx.active_thread_type {
            FF_THREAD_FRAME => self.logs.push(format!(
                "using frame thread mode with {} threads",
                ctx.thread_count
            )),
            FF_THREAD_SLICE => self.logs.push(format!(
                "using slice thread mode with {} threads",
                ctx.thread_count
            )),
            0 => {
                if ctx.thread_count > 1 {
                    self.logs
                        .push("failed to enable threaded decoding".to_string());
                }
            }
            _ => self.logs.push(format!(
                "using unknown thread mode with {} threads",
                ctx.thread_count
            )),
        }

        Ok(false)
    }

    /// Common initialization shared between `InitVideoDec` and `InitVideoHwDec` (`InitVideoDecCommon`).
    pub fn init_video_dec_common(&mut self, backend: &mut dyn AvcodecVideoBackend) -> VlcResult<()> {
        let fcc = if self.fmt_in.original_fourcc.0 != 0 {
            self.fmt_in.original_fourcc
        } else {
            self.fmt_in.codec
        };
        self.sys.context.codec_tag = ffmpeg_codec_tag(fcc);

        if self.config.grayscale {
            self.sys.context.flags |= AV_CODEC_FLAG_GRAY;
        }
        self.sys.context.flags |= AV_CODEC_FLAG_OUTPUT_CORRUPT | AV_CODEC_FLAG_COPY_OPAQUE;

        if self.fmt_in.codec == VLC_CODEC_VVC {
            self.sys.context.strict_std_compliance = FF_COMPLIANCE_EXPERIMENTAL;
        }

        self.sys.context.skip_loop_filter =
            AvDiscard::from_skip_option(self.config.avcodec_skiploopfilter, false);

        self.sys.hurry_up = self.config.avcodec_hurry_up;
        self.sys.show_corrupted = self.config.avcodec_corrupted;
        self.sys.no_frame_drop = ffmpeg_codec_forbids_frame_drop(self.sys.codec.id);
        if self.sys.no_frame_drop {
            self.logs.push(
                "frame dropping disabled for this codec (stateful, no recoverable keyframes)"
                    .into(),
            );
        }

        self.sys.skip_frame = AvDiscard::from_skip_option(self.config.avcodec_skip_frame, true);
        self.sys.context.skip_frame = self.sys.skip_frame;
        self.sys.context.skip_idct =
            AvDiscard::from_skip_option(self.config.avcodec_skip_idct, true);

        self.sys.direct_rendering = self.config.avcodec_dr
            && (self.sys.codec.capabilities & AV_CODEC_CAP_DR1) != 0
            && !matches!(
                self.sys.codec.id,
                AvCodecId::Tscc | AvCodecId::Cscd | AvCodecId::Cinepak
            );

        self.frame_info_init();

        let (mut thread_count, max_threads) = if self.sys.hardware_only {
            (
                1,
                if self.sys.codec.id == AvCodecId::Hevc {
                    32
                } else {
                    16
                },
            )
        } else if self.config.avcodec_threads <= 0 {
            let mut count = self.config.cpu_count.max(1);
            if count > 1 {
                count += 1;
            }
            let max_c = if self.sys.codec.id == AvCodecId::Hevc && !self.config.is_win_uwp {
                10
            } else {
                6
            };
            (count, max_c)
        } else {
            let max_c = if self.sys.codec.id == AvCodecId::Hevc {
                32
            } else {
                16
            };
            (self.config.avcodec_threads, max_c)
        };
        thread_count = thread_count.min(max_threads);
        self.sys.context.thread_count = thread_count;

        match self.sys.codec.id {
            AvCodecId::Mpeg4 | AvCodecId::H263 => {
                self.sys.context.thread_type = 0;
            }
            AvCodecId::Mpeg1Video | AvCodecId::Mpeg2Video => {
                self.sys.context.thread_type &= !FF_THREAD_SLICE;
            }
            _ => {}
        }

        if self.config.low_delay {
            self.sys.context.thread_type &= !FF_THREAD_FRAME;
        }
        if (self.sys.context.thread_type & FF_THREAD_FRAME) != 0 {
            self.extra_picture_buffers = (2 * self.sys.context.thread_count.max(0)) as u32;
        }

        {
            let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.dr_failure = false;
            guard.pts.init(1, 30001);
            if backend
                .get_vlc_chroma(&mut guard.fmt_out.video, self.sys.context.pix_fmt)
                .is_ok()
            {
                guard.fmt_out.codec = guard.fmt_out.video.chroma;
            }
            guard.fmt_out.video.orientation = self.fmt_in.video.orientation;
            if let Some(pal) = &self.fmt_in.video.palette {
                self.sys.palette_sent = false;
                guard.fmt_out.video.palette = Some(pal.clone());
            } else {
                self.sys.palette_sent = true;
            }
        }

        self.sys.first_frame = true;
        self.sys.late_frames = 0;
        self.sys.from_preroll = false;
        self.sys.last_output_frame = -1;
        self.sys.framedrop = FrameDropMode::None;

        self.init_codec_extradata();
        self.open_video_codec(backend)?;
        Ok(())
    }

    fn update_hw_video_format(
        &mut self,
        hwfmt: AvPixelFormat,
        swfmt: AvPixelFormat,
        dec_device_out: &mut Option<u64>,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        if hwfmt == AvPixelFormat::None || !backend.va_might_decode(hwfmt) {
            return Err(VlcError::Unsupported("unknown hardware acceleration".into()));
        }
        if self.sys.context.width == 0 || self.sys.context.height == 0 {
            return Err(VlcError::InvalidArg("unspecified video dimensions".into()));
        }
        self.update_video_format_state(hwfmt, swfmt, backend)?;
        *dec_device_out = backend.get_decoder_device();
        if dec_device_out.is_none() {
            return Err(VlcError::NoObj);
        }
        Ok(())
    }

    fn close_va(&mut self, clear_hwaccel_ctx: bool, backend: &mut dyn AvcodecVideoBackend) {
        if let Some(va) = self.sys.va.take() {
            let ctx = if clear_hwaccel_ctx {
                Some(&mut self.sys.context)
            } else {
                None
            };
            backend.close_va(&va, ctx);
        }
        self.sys.vctx_out = None;
        self.sys.use_hwframes = false;
        if clear_hwaccel_ctx {
            self.sys.context.has_hwaccel_context = false;
        }
    }

    fn open_va(
        &mut self,
        hwfmt: AvPixelFormat,
        src_desc: Option<&AvPixFmtDescriptor>,
        dec_device_id: u64,
        prev_vctx: Option<u64>,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        let mut fmt_out = {
            let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.fmt_out.video.chroma = VlcFourcc(0);
            guard.fmt_out.clone()
        };

        let va = backend.open_va(
            &mut self.sys.context,
            hwfmt,
            src_desc,
            dec_device_id,
            &mut fmt_out.video,
            prev_vctx,
        )?;
        fmt_out.codec = fmt_out.video.chroma;
        self.extra_picture_buffers += va.extra_pictures;

        if backend
            .update_video_output(&fmt_out, Some(va.vctx_id))
            .is_err()
        {
            backend.close_va(&va, Some(&mut self.sys.context));
            return Err(VlcError::Generic("decoder_UpdateVideoOutput failed".into()));
        }

        {
            let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.fmt_out = fmt_out;
        }
        self.sys.vctx_out = Some(va.vctx_id);
        self.sys.pix_fmt = hwfmt;
        self.sys.use_hwframes = va.use_hwframes;
        self.sys.va = Some(va);
        Ok(())
    }

    fn recreate_va(
        &mut self,
        swfmt: AvPixelFormat,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        let prev_vctx = self.sys.vctx_out;
        let dec_device = self
            .sys
            .va
            .as_ref()
            .map(|v| v.dec_device_id)
            .ok_or(VlcError::NoObj)?;
        let pix_fmt = self.sys.pix_fmt;
        self.close_va(true, backend);
        let src_desc = backend.pix_fmt_desc(swfmt);
        self.open_va(pix_fmt, src_desc.as_ref(), dec_device, prev_vctx, backend)
    }

    /// Negotiates output format (`ffmpeg_GetFormat`).
    pub fn get_format(
        &mut self,
        fmts: &[AvPixelFormat],
        backend: &mut dyn AvcodecVideoBackend,
    ) -> AvPixelFormat {
        let mut defaultfmt = backend.default_get_format(&self.sys.context, fmts);
        let mut swfmt = AvPixelFormat::None;
        let mut skipfmt = AvPixelFormat::None;
        let mut can_hwaccel = false;

        for &fmt in fmts {
            if fmt == AvPixelFormat::None {
                break;
            }
            let Some(dsc) = backend.pix_fmt_desc(fmt) else {
                continue;
            };
            if dsc.hwaccel {
                if defaultfmt == fmt {
                    defaultfmt = AvPixelFormat::None;
                }
                can_hwaccel = true;
            } else if swfmt == AvPixelFormat::None && !self.sys.hardware_only {
                swfmt = fmt;
            }
        }

        if defaultfmt != AvPixelFormat::None {
            swfmt = defaultfmt;
        }

        let can_reuse = if self.sys.pix_fmt != AvPixelFormat::None {
            let has_pal = {
                let g = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                g.fmt_out.video.palette.is_some()
            };
            match self.get_video_format(self.sys.pix_fmt, swfmt, has_pal, backend) {
                Ok(fmt)
                    if fmt.width == self.sys.decoder_width
                        && fmt.height == self.sys.decoder_height
                        && self.sys.context.profile == self.sys.profile
                        && self.sys.context.level <= self.sys.level =>
                {
                    let mut reused = None;
                    for &fmt_cand in fmts {
                        if fmt_cand == AvPixelFormat::None {
                            break;
                        }
                        if fmt_cand == self.sys.pix_fmt {
                            if self.sys.use_hwframes {
                                if self.recreate_va(swfmt, backend).is_err() {
                                    skipfmt = self.sys.pix_fmt;
                                    self.sys.pix_fmt = AvPixelFormat::None;
                                    break;
                                }
                            }
                            reused = Some(self.sys.pix_fmt);
                            break;
                        }
                    }
                    reused
                }
                _ => None,
            }
        } else {
            None
        };

        if let Some(reused) = can_reuse {
            return reused;
        }

        if self.sys.va.is_some() {
            self.close_va(true, backend);
        }

        self.sys.profile = self.sys.context.profile;
        self.sys.level = self.sys.context.level;

        if !can_hwaccel {
            return swfmt;
        }

        let src_desc = backend.pix_fmt_desc(swfmt);
        for &cand_hw in HWFMTS {
            let mut hwfmt = AvPixelFormat::None;
            for &f in fmts {
                if f == AvPixelFormat::None {
                    break;
                }
                if f == cand_hw {
                    hwfmt = cand_hw;
                    break;
                }
            }
            if hwfmt == AvPixelFormat::None || hwfmt == skipfmt {
                continue;
            }
            let mut dec_device = None;
            if self
                .update_hw_video_format(hwfmt, swfmt, &mut dec_device, backend)
                .is_err()
            {
                continue;
            }
            if let Some(dev_id) = dec_device {
                if self
                    .open_va(hwfmt, src_desc.as_ref(), dev_id, None, backend)
                    .is_ok()
                {
                    return hwfmt;
                }
            }
        }

        self.sys.pix_fmt = swfmt;
        swfmt
    }

    /// Allocates a buffer for a decoded frame (`lavc_GetFrame`).
    pub fn get_frame(
        &mut self,
        frame: &mut AvFrame,
        flags: i32,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        for i in 0..AV_NUM_DATA_POINTERS {
            frame.data[i].clear();
            frame.linesize[i] = 0;
        }
        frame.picture = None;

        if self.sys.va.is_none() {
            if !self.sys.direct_rendering {
                return backend.default_get_buffer(&mut self.sys.context, frame, flags);
            }
            let pix_fmt = self.sys.context.pix_fmt;
            if self.update_video_format_state(pix_fmt, pix_fmt, backend).is_err() {
                return Err(VlcError::Generic("update video format failed".into()));
            }
            let fmt_out = self
                .sys
                .locked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .fmt_out
                .clone();
            backend.update_video_output(&fmt_out, None)?;
        }

        if let Some(va) = self.sys.va.clone() {
            let fmt_out = self
                .sys
                .locked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .fmt_out
                .clone();
            let pic = backend
                .new_picture(&fmt_out)
                .ok_or(VlcError::NoMem)?;
            backend.va_get_frame(&va, &pic, &mut self.sys.context, frame)?;
            frame.picture = Some(pic);
            return Ok(());
        }

        if self.dr_get_frame(frame, backend).is_err() {
            return backend.default_get_buffer(&mut self.sys.context, frame, flags);
        }
        Ok(())
    }

    fn dr_get_frame(
        &mut self,
        frame: &mut AvFrame,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        {
            let guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            if guard.dr_failure {
                return Err(VlcError::Generic("DR disabled".into()));
            }
        }
        if self.sys.context.pix_fmt == AvPixelFormat::Pal8 {
            return Err(VlcError::Unsupported("PAL8 cannot use DR".into()));
        }

        let fmt_out = self
            .sys
            .locked
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .fmt_out
            .clone();
        let pic = backend.new_picture(&fmt_out).ok_or(VlcError::NoMem)?;

        let (_, _, aligns) =
            backend.align_dimensions(&self.sys.context, frame.width, frame.height);

        let aligned_ok = pic.with_data(|pic_data| {
            for (i, plane) in pic_data.planes.iter().enumerate() {
                if i >= AV_NUM_DATA_POINTERS {
                    break;
                }
                if aligns[i] != 0 && plane.pitch % aligns[i] != 0 {
                    return false;
                }
            }
            true
        });

        if !aligned_ok {
            let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.dr_failure = true;
            return Err(VlcError::Generic("pitch not aligned".into()));
        }

        pic.with_data(|pic_data| {
            for (i, plane) in pic_data.planes.iter().enumerate() {
                if i >= AV_NUM_DATA_POINTERS {
                    break;
                }
                frame.linesize[i] = plane.pitch;
            }
        });
        frame.picture = Some(pic);
        Ok(())
    }

    /// Flushes decoder state and libavcodec buffers (`Flush`).
    pub fn flush(&mut self, backend: &mut dyn AvcodecVideoBackend) {
        self.sys.late_frames = 0;
        self.sys.framedrop = FrameDropMode::None;
        self.sys.cc.flush();

        if self.sys.context.is_open {
            backend.flush_buffers(&mut self.sys.context);
        }

        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
        guard.pts.set(VLC_TICK_INVALID);
    }

    /// Drops late non-key input blocks when in aggressive recovery (`filter_earlydropped_blocks`).
    pub fn filter_earlydropped_blocks(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        let block = block?;

        if (block.flags & BLOCK_FLAG_PREROLL) != 0 {
            self.sys.late_frames = 0;
            self.sys.framedrop = FrameDropMode::None;
            self.sys.from_preroll = true;
            self.sys.last_late_delay = VLC_TICK_MAX;
        }

        if self.sys.late_frames == 0 {
            self.sys.framedrop = FrameDropMode::None;
        }

        if self.sys.framedrop == FrameDropMode::None && self.sys.late_frames < 11 {
            return Some(block);
        }

        if self.sys.last_output_frame >= 0
            && self.next_pkt_sequence_number() - self.sys.last_output_frame > 24
        {
            self.sys.framedrop = FrameDropMode::AggressiveRecover;
        }

        if self.sys.framedrop == FrameDropMode::AggressiveRecover
            && (block.flags & BLOCK_FLAG_TYPE_I) == 0
        {
            self.logs.push(format!(
                "more than {} frames of late video -> dropping frame",
                self.next_pkt_sequence_number() - self.sys.last_output_frame
            ));
            let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
            guard.pts.set(VLC_TICK_INVALID);
            self.sys.late_frames -= 1;
            return None;
        }

        Some(block)
    }

    /// Interpolates the next expected PTS (`interpolate_next_pts`).
    pub fn interpolate_next_pts(&self, frame: &AvFrame) -> VlcTick {
        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
        if guard.pts.divider_num == 0 || guard.pts.get() == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        let tick = if (self.sys.context.codec_descriptor.props & AV_CODEC_PROP_FIELDS) != 0 {
            2
        } else {
            1
        };
        let nb = (tick + frame.repeat_pict).max(0) as u32;
        guard.pts.increment(nb)
    }

    /// Tracks consecutive late frames (`update_late_frame_count`).
    pub fn update_late_frame_count(
        &mut self,
        block: Option<&VlcFrame>,
        current_time: VlcTick,
        pts: VlcTick,
        next_pts: VlcTick,
        fnum: i64,
        backend: &dyn AvcodecVideoBackend,
    ) {
        let is_preroll = block.is_some_and(|b| (b.flags & BLOCK_FLAG_PREROLL) != 0);
        let display_date = if !is_preroll {
            backend.get_display_date(current_time, pts)
        } else {
            VLC_TICK_INVALID
        };

        let threshold = if next_pts != VLC_TICK_INVALID {
            (next_pts - pts) / 2
        } else {
            vlc_tick_from_ms(20)
        };

        if display_date != VLC_TICK_INVALID && display_date.saturating_add(threshold) <= current_time
        {
            let delay = current_time - display_date;
            if self.sys.from_preroll {
                if self.sys.last_late_delay > delay {
                    self.sys.last_late_delay = delay;
                    return;
                }
                self.sys.from_preroll = false;
            }
            self.sys.late_frames += 1;
        } else {
            self.sys.last_output_frame = fnum;
            self.sys.late_frames = 0;
        }
    }

    /// Processes `AVFrame` side data into `Picture` metadata and closed captions (`DecodeSidedata`).
    pub fn decode_sidedata(
        &mut self,
        frame: &AvFrame,
        pic: &Picture,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> VlcResult<()> {
        let mut format_changed = false;

        for sd in &frame.side_data {
            match sd {
                AvFrameSideData::MasteringDisplayMetadata(hdr_meta) => {
                    pic.with_data_mut(|p| {
                        if hdr_meta.has_luminance {
                            p.format.mastering.max_luminance =
                                from_av_rat(ST2086_LUMA_FACTOR, hdr_meta.max_luminance) as u32;
                            p.format.mastering.min_luminance =
                                from_av_rat(ST2086_LUMA_FACTOR, hdr_meta.min_luminance) as u32;
                        }
                        if hdr_meta.has_primaries {
                            p.format.mastering.primaries[ST2086_RED * 2] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_RED][0],
                            ) as u16;
                            p.format.mastering.primaries[ST2086_RED * 2 + 1] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_RED][1],
                            ) as u16;
                            p.format.mastering.primaries[ST2086_GREEN * 2] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_GREEN][0],
                            ) as u16;
                            p.format.mastering.primaries[ST2086_GREEN * 2 + 1] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_GREEN][1],
                            ) as u16;
                            p.format.mastering.primaries[ST2086_BLUE * 2] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_BLUE][0],
                            ) as u16;
                            p.format.mastering.primaries[ST2086_BLUE * 2 + 1] = from_av_rat(
                                ST2086_PRIM_FACTOR,
                                hdr_meta.display_primaries[LAV_BLUE][1],
                            ) as u16;
                            p.format.mastering.white_point[0] =
                                from_av_rat(ST2086_PRIM_FACTOR, hdr_meta.white_point[0]) as u16;
                            p.format.mastering.white_point[1] =
                                from_av_rat(ST2086_PRIM_FACTOR, hdr_meta.white_point[1]) as u16;
                        }
                        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                        if guard.fmt_out.video.mastering != p.format.mastering {
                            guard.fmt_out.video.mastering = p.format.mastering;
                            format_changed = true;
                        }
                    });
                }
                AvFrameSideData::ContentLightLevel(light) => {
                    pic.with_data_mut(|p| {
                        p.format.lighting = *light;
                        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                        if guard.fmt_out.video.lighting != p.format.lighting {
                            guard.fmt_out.video.lighting = p.format.lighting;
                            format_changed = true;
                        }
                    });
                }
                AvFrameSideData::Stereo3D(stereo) => {
                    let mode = match stereo.stereo_type {
                        AvStereo3dType::SideBySide => MultiviewMode::StereoSbs,
                        AvStereo3dType::TopBottom => MultiviewMode::StereoTb,
                        AvStereo3dType::FrameSequence => MultiviewMode::StereoFrame,
                        AvStereo3dType::Columns => MultiviewMode::StereoRow,
                        AvStereo3dType::Lines => MultiviewMode::StereoCol,
                        AvStereo3dType::Checkerboard => MultiviewMode::StereoCheckerboard,
                        AvStereo3dType::Stereo2D => MultiviewMode::Mono2D,
                    };
                    pic.with_data_mut(|p| {
                        p.format.multiview_mode = mode;
                        p.format.multiview_right_eye_first =
                            (stereo.flags & AV_STEREO3D_FLAG_INVERT) != 0;
                        p.multiview_left_eye = stereo.view == AvStereo3dView::Left;

                        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                        guard.fmt_out.video.multiview_right_eye_first =
                            p.format.multiview_right_eye_first;
                        if guard.fmt_out.video.multiview_mode != p.format.multiview_mode {
                            guard.fmt_out.video.multiview_mode = p.format.multiview_mode;
                            format_changed = true;
                        }
                    });
                }
                _ => {}
            }
        }

        if !frame
            .side_data
            .iter()
            .any(|s| matches!(s, AvFrameSideData::Stereo3D(_)))
        {
            let mode = self
                .sys
                .locked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .fmt_out
                .video
                .multiview_mode;
            pic.with_data_mut(|p| p.format.multiview_mode = mode);
        }

        if format_changed {
            let fmt_out = self
                .sys
                .locked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .fmt_out
                .clone();
            backend.update_video_output(&fmt_out, self.sys.vctx_out)?;
        }

        for sd in &frame.side_data {
            match sd {
                AvFrameSideData::A53Cc(raw) => {
                    self.sys.cc.extract_raw(raw);
                    if self.sys.cc.reorder || !self.sys.cc.data.is_empty() {
                        let mut cc_frame = VlcFrame::new(self.sys.cc.data.clone());
                        if self.sys.cc.reorder {
                            let pic_date = pic.with_data(|p| p.date);
                            cc_frame.dts = pic_date;
                            cc_frame.pts = pic_date;
                        } else {
                            cc_frame.pts = cc_frame.dts;
                        }
                        let desc = DecoderCcDesc {
                            channels_608: self.sys.cc.channels_608,
                            channels_708: self.sys.cc.channels_708,
                            reorder_depth: 4,
                        };
                        self.queued_cc.push_back((cc_frame.clone(), desc));
                        backend.queue_cc(cc_frame, desc);
                        self.sys.cc.flush();
                    }
                }
                AvFrameSideData::DoviMetadata(dovi) => {
                    let mapped = map_dovi_metadata(dovi);
                    pic.with_data_mut(|p| p.ancillaries.push(AncillaryData::Dovi(mapped)));
                }
                AvFrameSideData::DynamicHdrPlus(hdrplus) => {
                    let mapped = map_hdrplus_metadata(hdrplus)?;
                    pic.with_data_mut(|p| p.ancillaries.push(AncillaryData::Hdr10Plus(mapped)));
                }
                AvFrameSideData::IccProfile(icc) => {
                    pic.with_data_mut(|p| p.ancillaries.push(AncillaryData::Icc(icc.clone())));
                }
                _ => {}
            }
        }

        Ok(())
    }

    /// Decodes a single compressed block or drains when `block` is `None` (`DecodeVideo` + `DecodeBlock`).
    pub fn decode_video(
        &mut self,
        mut block: Option<VlcFrame>,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> DecodeStatus {
        if let Some(ref b) = block {
            if (b.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                self.sys.late_frames = 0;
                self.sys.last_output_frame = -1;
                self.sys.framedrop = FrameDropMode::None;

                {
                    let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                    guard.pts.set(VLC_TICK_INVALID);
                }
                self.sys.cc.flush();

                if (b.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    block = None;
                }
            }
        }

        let is_drain = block.is_none();
        self.decode_block(block, is_drain, backend)
    }

    /// Core packet-send / frame-receive loop (`DecodeBlock`).
    pub fn decode_block(
        &mut self,
        mut block: Option<VlcFrame>,
        mut drain: bool,
        backend: &mut dyn AvcodecVideoBackend,
    ) -> DecodeStatus {
        let mut error = false;

        if self.sys.context.extradata.is_empty() && !self.fmt_in.extra.is_empty() {
            self.init_codec_extradata();
            if !self.sys.context.is_open && self.open_video_codec(backend).is_err() {
                return DecodeStatus::Critical;
            }
        }

        if !self.sys.context.is_open {
            return DecodeStatus::Success;
        }

        let need_output_picture = block
            .as_ref()
            .is_none_or(|b| (b.flags & BLOCK_FLAG_PREROLL) == 0);

        self.sys.context.skip_frame = self.sys.skip_frame;

        if self.sys.hurry_up && !self.sys.no_frame_drop && self.frame_drop_allowed {
            block = self.filter_earlydropped_blocks(block);
        }

        if !self.sys.no_frame_drop
            && (!need_output_picture || self.sys.framedrop == FrameDropMode::NonRef)
        {
            self.sys.context.skip_frame = self.sys.context.skip_frame.max(AvDiscard::NonRef);
        }

        let mut cursor = 0usize;
        let mut drained = false;
        let mut first_output_sequence = true;

        loop {
            let mut used = 0usize;
            let remaining = block.as_ref().map_or(0, |b| b.data.len().saturating_sub(cursor));

            if remaining > 0 || drain {
                let mut pkt = AvPacket::default();
                if remaining > 0 {
                    if let Some(ref mut b) = block {
                        let mut padded =
                            Vec::with_capacity(remaining + AV_INPUT_BUFFER_PADDING_SIZE);
                        padded.extend_from_slice(&b.data[cursor..]);
                        padded.resize(remaining + AV_INPUT_BUFFER_PADDING_SIZE, 0);
                        pkt.data = padded;
                        pkt.pts = if b.pts != VLC_TICK_INVALID {
                            to_av_ts(b.pts)
                        } else {
                            AV_NOPTS_VALUE
                        };
                        pkt.dts = if b.dts != VLC_TICK_INVALID {
                            to_av_ts(b.dts)
                        } else {
                            AV_NOPTS_VALUE
                        };
                        if (b.flags & BLOCK_FLAG_TYPE_I) != 0 {
                            pkt.flags |= AV_PKT_FLAG_KEY;
                        }
                        b.pts = VLC_TICK_INVALID;
                        b.dts = VLC_TICK_INVALID;
                    }
                } else {
                    drain = false;
                    drained = true;
                }

                if !self.sys.palette_sent {
                    if let Some(ref pal) = self.fmt_in.video.palette {
                        let mut side = Vec::with_capacity(AVPALETTE_SIZE);
                        for entry in &pal.palette {
                            side.extend_from_slice(entry);
                        }
                        pkt.palette_side_data = Some(side);
                        self.sys.palette_sent = true;
                    }
                }

                let info = self.frame_info_add(&mut pkt);
                let eos = block
                    .as_ref()
                    .is_some_and(|b| (b.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0);
                self.frame_info_update_flags(info.sequence_number, eos, need_output_picture);
                if let Some(ref mut oi) = pkt.opaque_info {
                    oi.eos = eos;
                    oi.display = need_output_picture;
                }

                let pkt_opt = if pkt.data.is_empty() && drained {
                    None
                } else {
                    Some(&pkt)
                };
                match backend.send_packet(&mut self.sys.context, pkt_opt) {
                    Ok(()) => {
                        used = remaining;
                    }
                    Err(AvCodecCallError::Eagain) => {
                        used = 0;
                    }
                    Err(AvCodecCallError::Enomem | AvCodecCallError::Einval) => {
                        self.logs.push("avcodec_send_packet critical error".into());
                        error = true;
                        break;
                    }
                    Err(_) => break,
                }

                if eos && !drained {
                    let _ = backend.send_packet(&mut self.sys.context, None);
                    drained = true;
                }
            }

            let frame_res = backend.receive_frame(&mut self.sys.context);
            if block.is_some() {
                cursor = cursor.saturating_add(used);
            }

            let frame = match frame_res {
                Ok(f) => f,
                Err(AvCodecCallError::Eof) => break,
                Err(AvCodecCallError::Enomem | AvCodecCallError::Einval) => {
                    self.logs.push("avcodec_receive_frame critical error".into());
                    error = true;
                    break;
                }
                Err(_) => {
                    if used == 0 {
                        break;
                    }
                    continue;
                }
            };

            let frame_info = self.frame_info_get(&frame);
            if frame_info.is_some_and(|fi| fi.eos) {
                self.sys.first_frame = true;
            }

            let av_pts = if frame.best_effort_timestamp != AV_NOPTS_VALUE {
                frame.best_effort_timestamp
            } else {
                frame.pkt_dts
            };

            let mut pts = {
                let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                let resolved = if av_pts == AV_NOPTS_VALUE {
                    guard.pts.get()
                } else {
                    from_av_ts(av_pts)
                };
                if resolved != VLC_TICK_INVALID {
                    guard.pts.set(resolved);
                }
                resolved
            };

            let next_pts = self.interpolate_next_pts(&frame);
            if first_output_sequence {
                if let Some(fi) = frame_info {
                    let now = backend.now_tick();
                    let seq = Self::frame_sequence_number(&frame, &fi);
                    self.update_late_frame_count(
                        block.as_ref(),
                        now,
                        pts,
                        next_pts,
                        seq,
                        backend,
                    );
                }
                first_output_sequence = false;
            }

            if frame_info.is_some_and(|fi| !fi.display)
                || (self.sys.va.is_none() && frame.linesize[0] == 0)
                || (self.frame_drop_allowed
                    && (frame.flags & AV_FRAME_FLAG_CORRUPT) != 0
                    && !self.sys.show_corrupted)
            {
                continue;
            }

            if self.sys.context.pix_fmt == AvPixelFormat::Pal8 {
                let needs_pal_init = self
                    .sys
                    .locked
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .fmt_out
                    .video
                    .palette
                    .is_none();
                if needs_pal_init {
                    if frame.data[1].len() < AVPALETTE_SIZE {
                        error = true;
                        break;
                    }
                    let mut pal = VideoPalette::default();
                    if lavc_frame8_palette_copy(&mut pal, &frame.data[1]).is_err() {
                        error = true;
                        break;
                    }
                    let fmt_out = {
                        let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                        guard.fmt_out.video.palette = Some(pal);
                        guard.fmt_out.video.chroma = VLC_CODEC_RGBP;
                        guard.fmt_out.clone()
                    };
                    if backend.update_video_format(&fmt_out).is_err() {
                        continue;
                    }
                }
            }

            let pic = if let Some(ref existing) = frame.picture {
                existing.clone_shallow()
            } else {
                let pix_fmt = self.sys.context.pix_fmt;
                if self.sys.va.is_none()
                    && self
                        .update_video_format_state(pix_fmt, pix_fmt, backend)
                        .is_ok()
                {
                    let fmt_out = self
                        .sys
                        .locked
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .fmt_out
                        .clone();
                    if backend.update_video_output(&fmt_out, None).is_ok() {
                        match backend.new_picture(&fmt_out) {
                            Some(p) => {
                                if self.copy_picture(&p, &frame, backend).is_err() {
                                    break;
                                }
                                p
                            }
                            None => break,
                        }
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            };

            if self.fmt_in.video.sar_num == 0 || self.fmt_in.video.sar_den == 0 {
                let mut guard = self.sys.locked.lock().unwrap_or_else(|e| e.into_inner());
                let mut sn = self.sys.context.sample_aspect_ratio.num.max(0) as u32;
                let mut sd = self.sys.context.sample_aspect_ratio.den.max(0) as u32;
                if sn == 0 || sd == 0 {
                    sn = 1;
                    sd = 1;
                }
                guard.fmt_out.video.sar_num = sn;
                guard.fmt_out.video.sar_den = sd;
            }

            if self.sys.context.pix_fmt == AvPixelFormat::Pal8 && frame.data[1].len() >= AVPALETTE_SIZE
            {
                pic.with_data_mut(|p| {
                    if let Some(ref mut pal) = p.format.palette {
                        let _ = lavc_frame8_palette_copy(pal, &frame.data[1]);
                    }
                });
            }

            pic.with_data_mut(|p| {
                p.date = pts;
                p.force = self.sys.first_frame;
                p.nb_fields = 2 + frame.repeat_pict;
                p.progressive = (frame.flags & AV_FRAME_FLAG_INTERLACED) == 0 && !frame.interlaced_frame;
                p.top_field_first =
                    (frame.flags & AV_FRAME_FLAG_TOP_FIELD_FIRST) != 0 || frame.top_field_first;
                p.still = frame_info.is_some_and(|fi| fi.eos);
            });

            if self.decode_sidedata(&frame, &pic, backend).is_err() {
                pts = VLC_TICK_INVALID;
            }

            if pts != VLC_TICK_INVALID {
                self.sys.first_frame = false;
                self.queued_pictures.push_back(pic.clone());
                backend.queue_video(pic);
            }
        }

        if drained {
            backend.flush_buffers(&mut self.sys.context);
        }

        if error {
            DecodeStatus::Critical
        } else {
            DecodeStatus::Success
        }
    }

    /// Tears down the decoder (`EndVideoDec`).
    pub fn end_video_dec(&mut self, backend: &mut dyn AvcodecVideoBackend) {
        self.sys.cc.flush();
        if self.sys.va.is_some() {
            self.close_va(false, backend);
        }
        self.sys.context.is_open = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct MockBackend {
        frames_out: VecDeque<AvFrame>,
        received_packets: Vec<Option<AvPacket>>,
        queued_pics: usize,
        now: VlcTick,
        display_delay: VlcTick,
        flushed: usize,
    }

    impl Default for MockBackend {
        fn default() -> Self {
            Self {
                frames_out: VecDeque::new(),
                received_packets: Vec::new(),
                queued_pics: 0,
                now: vlc_tick_from_ms(100),
                display_delay: 0,
                flushed: 0,
            }
        }
    }

    impl AvcodecVideoBackend for MockBackend {
        fn get_vlc_chroma(&self, fmt: &mut VideoFormat, pix_fmt: AvPixelFormat) -> VlcResult<()> {
            match pix_fmt {
                AvPixelFormat::Yuv420p => {
                    fmt.chroma = VlcFourcc::from_bytes(*b"I420");
                    Ok(())
                }
                AvPixelFormat::Pal8 => {
                    fmt.chroma = VLC_CODEC_RGBP;
                    Ok(())
                }
                _ => Err(VlcError::Unsupported("chroma".into())),
            }
        }

        fn find_ffmpeg_chroma(&self, chroma: VlcFourcc) -> Option<(AvPixelFormat, bool)> {
            if chroma == VlcFourcc::from_bytes(*b"I420") {
                Some((AvPixelFormat::Yuv420p, false))
            } else {
                None
            }
        }

        fn fourcc_chroma_bpp(&self, _chroma: VlcFourcc) -> i32 {
            12
        }

        fn align_dimensions(
            &self,
            _ctx: &AvCodecContext,
            width: i32,
            height: i32,
        ) -> (i32, i32, [usize; AV_NUM_DATA_POINTERS]) {
            (width, height, [16, 8, 8, 0, 0, 0, 0, 0])
        }

        fn pix_fmt_desc(&self, pix_fmt: AvPixelFormat) -> Option<AvPixFmtDescriptor> {
            let (name, hwaccel) = match pix_fmt {
                AvPixelFormat::Yuv420p => ("yuv420p", false),
                AvPixelFormat::Vaapi => ("vaapi", true),
                AvPixelFormat::Pal8 => ("pal8", false),
                _ => return None,
            };
            Some(AvPixFmtDescriptor {
                name: name.into(),
                hwaccel,
            })
        }

        fn set_av_color_settings(&self, _fmt: &VideoFormat, _ctx: &mut AvCodecContext) {}
        fn get_vlc_color_settings(&self, _ctx: &AvCodecContext, _fmt: &mut VideoFormat) {}
        fn open_codec(&mut self, ctx: &mut AvCodecContext, _codec: &AvCodec) -> VlcResult<()> {
            ctx.active_thread_type = FF_THREAD_FRAME;
            Ok(())
        }
        fn flush_buffers(&mut self, _ctx: &mut AvCodecContext) {
            self.flushed += 1;
        }
        fn send_packet(
            &mut self,
            _ctx: &mut AvCodecContext,
            pkt: Option<&AvPacket>,
        ) -> Result<(), AvCodecCallError> {
            self.received_packets.push(pkt.cloned());
            Ok(())
        }
        fn receive_frame(&mut self, _ctx: &mut AvCodecContext) -> Result<AvFrame, AvCodecCallError> {
            self.frames_out.pop_front().ok_or(AvCodecCallError::Eagain)
        }
        fn default_get_format(
            &self,
            _ctx: &AvCodecContext,
            fmts: &[AvPixelFormat],
        ) -> AvPixelFormat {
            fmts.first().copied().unwrap_or(AvPixelFormat::None)
        }
        fn default_get_buffer(
            &mut self,
            _ctx: &mut AvCodecContext,
            _frame: &mut AvFrame,
            _flags: i32,
        ) -> VlcResult<()> {
            Ok(())
        }
        fn va_might_decode(&self, _hwfmt: AvPixelFormat) -> bool {
            false
        }
        fn get_decoder_device(&mut self) -> Option<u64> {
            None
        }
        fn open_va(
            &mut self,
            _ctx: &mut AvCodecContext,
            _hwfmt: AvPixelFormat,
            _src_desc: Option<&AvPixFmtDescriptor>,
            _dec_device_id: u64,
            _fmt_out: &mut VideoFormat,
            _prev_vctx: Option<u64>,
        ) -> VlcResult<VaSession> {
            Err(VlcError::Unsupported("no va".into()))
        }
        fn close_va(&mut self, _va: &VaSession, _ctx: Option<&mut AvCodecContext>) {}
        fn va_get_frame(
            &mut self,
            _va: &VaSession,
            _pic: &Picture,
            _ctx: &mut AvCodecContext,
            _frame: &mut AvFrame,
        ) -> VlcResult<()> {
            Err(VlcError::Unsupported("no va".into()))
        }
        fn parse_av1_sequence_header(&self, _obu: &[u8]) -> Option<Av1SequenceHeader> {
            None
        }
        fn update_video_format(&mut self, _fmt_out: &EsFormat) -> VlcResult<()> {
            Ok(())
        }
        fn update_video_output(
            &mut self,
            _fmt_out: &EsFormat,
            _vctx_id: Option<u64>,
        ) -> VlcResult<()> {
            Ok(())
        }
        fn new_picture(&mut self, fmt_out: &EsFormat) -> Option<Picture> {
            let w = fmt_out.video.visible_width as usize;
            let h = fmt_out.video.visible_height as usize;
            let plane = PicturePlane {
                pixels: vec![0u8; w * h],
                pitch: w,
                lines: h,
                visible_lines: h,
                pixel_pitch: 1,
            };
            Some(Picture::new(PictureData {
                format: fmt_out.video.clone(),
                planes: vec![plane],
                ..Default::default()
            }))
        }
        fn queue_video(&mut self, _pic: Picture) {
            self.queued_pics += 1;
        }
        fn queue_cc(&mut self, _cc_frame: VlcFrame, _desc: DecoderCcDesc) {}
        fn get_display_date(&self, current_time: VlcTick, pts: VlcTick) -> VlcTick {
            pts + self.display_delay + (current_time - current_time)
        }
        fn now_tick(&self) -> VlcTick {
            self.now
        }
    }

    #[test]
    fn codec_tag_and_frame_drop_policy() {
        let avc1 = VlcFourcc::from_bytes(*b"avc1");
        assert_eq!(ffmpeg_codec_tag(avc1), u32::from_le_bytes(*b"avc1"));
        assert!(ffmpeg_codec_forbids_frame_drop(AvCodecId::Zmbv));
        assert!(!ffmpeg_codec_forbids_frame_drop(AvCodecId::Hevc));
        assert_eq!(AvDiscard::from_skip_option(4, false), AvDiscard::All);
        assert_eq!(AvDiscard::from_skip_option(-1, true), AvDiscard::None);
        assert_eq!(AvDiscard::from_skip_option(-1, false), AvDiscard::Default);
    }

    #[test]
    fn palette_copy_reorders_to_rgba() {
        let mut src = vec![0u8; AVPALETTE_SIZE];
        // Entry 0: B=10, G=20, R=30, A=255 (little-endian BGRA)
        src[0] = 10;
        src[1] = 20;
        src[2] = 30;
        src[3] = 255;

        let mut dst = VideoPalette::default();
        lavc_frame8_palette_copy(&mut dst, &src).expect("palette copy");
        assert_eq!(dst.entries, AVPALETTE_COUNT);
        #[cfg(not(target_endian = "big"))]
        assert_eq!(dst.palette[0], [30, 20, 10, 255]);
        #[cfg(target_endian = "big")]
        assert_eq!(dst.palette[0], [20, 10, 255, 30]);
    }

    #[test]
    fn decode_block_outputs_picture_and_sidedata() {
        let mut backend = MockBackend::default();
        let mut fmt_in = EsFormat::default();
        fmt_in.category = EsCategory::Video;
        fmt_in.codec = VlcFourcc::from_bytes(*b"h264");
        fmt_in.video.width = 16;
        fmt_in.video.height = 16;
        fmt_in.video.visible_width = 16;
        fmt_in.video.visible_height = 16;
        fmt_in.video.frame_rate = 30;
        fmt_in.video.frame_rate_base = 1;

        let mut ctx = AvCodecContext::default();
        ctx.pix_fmt = AvPixelFormat::Yuv420p;
        ctx.coded_width = 16;
        ctx.coded_height = 16;
        ctx.width = 16;
        ctx.height = 16;

        let codec = AvCodec {
            id: AvCodecId::Other(27),
            name: "h264".into(),
            capabilities: AV_CODEC_CAP_DR1,
        };

        let mut dec =
            VideoDecoder::init_video_dec(fmt_in, DecoderConfig::default(), ctx, codec, &mut backend)
                .expect("init decoder");

        let mut frame = AvFrame::default();
        frame.width = 16;
        frame.height = 16;
        frame.format = AvPixelFormat::Yuv420p;
        frame.data[0] = vec![0x42u8; 16 * 16];
        frame.linesize[0] = 16;
        frame.best_effort_timestamp = vlc_tick_from_ms(200);
        frame.opaque_info = Some(FrameInfo {
            sequence_number: 0,
            eos: false,
            display: true,
        });
        frame.side_data.push(AvFrameSideData::ContentLightLevel(
            ContentLightMetadata {
                max_cll: 1000,
                max_fall: 400,
            },
        ));
        backend.frames_out.push_back(frame);

        let mut blk = VlcFrame::new(vec![0x00, 0x00, 0x01, 0x65]);
        blk.pts = vlc_tick_from_ms(200);
        blk.flags = BLOCK_FLAG_TYPE_I;

        let status = dec.decode_video(Some(blk), &mut backend);
        assert_eq!(status, DecodeStatus::Success);
        assert_eq!(backend.queued_pics, 1);
        let pic = dec.queued_pictures.pop_front().expect("queued picture");
        pic.with_data(|p| {
            assert_eq!(p.date, vlc_tick_from_ms(200));
            assert_eq!(p.format.lighting.max_cll, 1000);
            assert_eq!(p.planes[0].pixels[0], 0x42);
            assert!(p.force);
        });
    }

    #[test]
    fn aggressive_framedrop_drops_non_keyframes() {
        let mut backend = MockBackend::default();
        let mut fmt_in = EsFormat::default();
        fmt_in.codec = VlcFourcc::from_bytes(*b"h264");
        fmt_in.video.visible_width = 16;
        fmt_in.video.visible_height = 16;
        fmt_in.video.width = 16;
        fmt_in.video.height = 16;

        let mut dec = VideoDecoder::init_video_dec(
            fmt_in,
            DecoderConfig::default(),
            AvCodecContext::default(),
            AvCodec::default(),
            &mut backend,
        )
        .expect("init decoder");

        dec.sys.late_frames = 12;
        dec.sys.last_output_frame = 0;
        dec.sys.next_sequence_number = 30;

        let non_key = VlcFrame::new(vec![1, 2, 3]);
        assert!(dec.filter_earlydropped_blocks(Some(non_key)).is_none());
        assert_eq!(dec.sys.framedrop, FrameDropMode::AggressiveRecover);
        assert_eq!(dec.sys.late_frames, 11);

        let mut key = VlcFrame::new(vec![4, 5, 6]);
        key.flags = BLOCK_FLAG_TYPE_I;
        assert!(dec.filter_earlydropped_blocks(Some(key)).is_some());
    }

    #[test]
    fn picture_and_avframe_partial_eq() {
        let mut data = PictureData::default();
        data.date = vlc_tick_from_ms(42);
        let pic1 = Picture::new(data.clone());
        let pic1_clone = pic1.hold();
        let pic2 = Picture::new(data);

        assert_eq!(pic1, pic1_clone);
        assert_eq!(pic1, pic2);

        pic2.with_data_mut(|p| p.date = vlc_tick_from_ms(99));
        assert_ne!(pic1, pic2);

        let mut f1 = AvFrame::default();
        let mut f2 = AvFrame::default();
        assert_eq!(f1, f2);

        f1.picture = Some(pic1.clone());
        f2.picture = Some(pic1_clone);
        assert_eq!(f1, f2);

        f2.picture = Some(pic2);
        assert_ne!(f1, f2);
    }
}
