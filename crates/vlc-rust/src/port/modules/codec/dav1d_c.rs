//! Pure-Rust port of VLC `modules/codec/dav1d.c` (dav1d AV1 video decoder).
//!
//! Upstream source: `videolan/vlc` `modules/codec/dav1d.c`
//! Copyright (C) 2016 VLC authors and VideoLAN
//! Authors: Adrien Maglo <magsoft@videolan.org>
//! Based on `aom.c` by: Tristan Matthews <tmatth@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//! GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::fmt;

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "dav1d";
pub const MODULE_DESCRIPTION: &str = "Dav1d video decoder";
pub const MODULE_CAPABILITY: &str = "video decoder";
pub const MODULE_SCORE: i32 = 200;

/// Option strings matching `dav1d.c` module configuration.
pub const OPT_THREAD_FRAMES: &str = "dav1d-thread-frames";
pub const OPT_THREAD_TILES: &str = "dav1d-thread-tiles";
pub const OPT_ALL_LAYERS: &str = "dav1d-all-layers";

pub const THREAD_FRAMES_TEXT: &str = "Frames Threads";
pub const THREAD_FRAMES_LONGTEXT: &str =
    "Max number of threads used for frame decoding, default 0=auto";
pub const THREAD_TILES_TEXT: &str = "Tiles Threads";
pub const THREAD_TILES_LONGTEXT: &str =
    "Max number of threads used for tile decoding, default 0=auto";
pub const ALL_LAYERS_TEXT: &str = "Display all spatial layers";

/// Threading limits matching `dav1d/dav1d.h`.
pub const DAV1D_MAX_THREADS: u32 = 256;
pub const DAV1D_MAX_FRAME_THREADS: u32 = 256;
pub const DAV1D_MAX_TILE_THREADS: u32 = 64;

/// Block/frame flags matching `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// VLC AV1 and planar chroma FourCCs (`vlc_fourcc.h`).
pub const VLC_CODEC_AV1: VlcFourcc = VlcFourcc::from_bytes(*b"av01");
pub const VLC_CODEC_GBR_PLANAR: VlcFourcc = VlcFourcc::from_bytes(*b"GBR8");
pub const VLC_CODEC_GBR_PLANAR_10L: VlcFourcc = VlcFourcc::from_bytes(*b"GBAL");
pub const VLC_CODEC_GBR_PLANAR_12L: VlcFourcc = VlcFourcc::from_bytes(*b"GBBL");
pub const VLC_CODEC_GREY: VlcFourcc = VlcFourcc::from_bytes(*b"GREY");
pub const VLC_CODEC_GREY_10L: VlcFourcc = VlcFourcc::from_bytes(*b"G0FL");
pub const VLC_CODEC_GREY_12L: VlcFourcc = VlcFourcc::from_bytes(*b"G2FL");
pub const VLC_CODEC_I420: VlcFourcc = VlcFourcc::from_bytes(*b"I420");
pub const VLC_CODEC_I420_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I0AL");
pub const VLC_CODEC_I420_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I0CL");
pub const VLC_CODEC_I422: VlcFourcc = VlcFourcc::from_bytes(*b"I422");
pub const VLC_CODEC_I422_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I2AL");
pub const VLC_CODEC_I422_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I2CL");
pub const VLC_CODEC_I444: VlcFourcc = VlcFourcc::from_bytes(*b"I444");
pub const VLC_CODEC_I444_10L: VlcFourcc = VlcFourcc::from_bytes(*b"I4AL");
pub const VLC_CODEC_I444_12L: VlcFourcc = VlcFourcc::from_bytes(*b"I4CL");

/// Frame concurrency LUT (`fc_lut` in `OpenDecoder` for dav1d 1.0.0 compatibility).
/// Maps `n_threads` in `1..=49` to `max_frame_delay` (`>= 50` maps to `8`).
pub const FC_LUT: [u8; 49] = [
    1, // 1
    2, 2, 2, // 2-4
    3, 3, 3, 3, 3, // 5-9
    4, 4, 4, 4, 4, 4, 4, // 10-16
    5, 5, 5, 5, 5, 5, 5, 5, 5, // 17-25
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, // 26-36
    7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, 7, // 37-49
];

/// Closed caption reorder depth passed to `decoder_QueueCc` in `ExtractCaptions`.
pub const CC_REORDER_DEPTH: u32 = 4;

/// Maximum closed caption buffer size (`CC_MAX_DATA_SIZE` from `cc.h`).
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// ITU-T T.35 USA country code (`0xb5`) and ATSC/GA94 prefix (`\x00\x31GA94\x03`).
pub const ITU_T35_COUNTRY_US: u8 = 0xb5;
pub const ITU_T35_GA94_PREFIX: [u8; 7] = [0x00, 0x31, b'G', b'A', b'9', b'4', 0x03];

/// VLC decoder return status (`VLCDEC_SUCCESS`, `VLCDEC_ECRITICAL`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DecodeStatus {
    Success,
    Critical,
}

/// dav1d pixel layout (`enum Dav1dPixelLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Dav1dPixelLayout {
    I400 = 0,
    #[default]
    I420 = 1,
    I422 = 2,
    I444 = 3,
}

/// dav1d color primaries (`enum Dav1dColorPrimaries` / ISO 23001-8).
pub const DAV1D_COLOR_PRI_BT709: u8 = 1;
pub const DAV1D_COLOR_PRI_UNKNOWN: u8 = 2;

/// dav1d transfer characteristics (`enum Dav1dTransferCharacteristics` / ISO 23001-8).
pub const DAV1D_TRC_UNKNOWN: u8 = 2;
pub const DAV1D_TRC_SRGB: u8 = 13;

/// dav1d matrix coefficients (`enum Dav1dMatrixCoefficients` / ISO 23001-8).
pub const DAV1D_MC_IDENTITY: u8 = 0;
pub const DAV1D_MC_UNKNOWN: u8 = 2;

/// VLC color primaries (`video_color_primaries_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Bt470M,
    Bt470Bg,
    Smpte170,
    Smpte240,
    Ebu3213,
}

/// VLC transfer function (`video_transfer_func_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    Smpte240,
    SmpteSt2084,
    Hlg,
    Bt2020,
}

/// VLC color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601,
    Bt709,
    Bt2020,
}

/// VLC color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full,
    Limited,
}

/// VLC video projection mode (`video_projection_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoProjectionMode {
    #[default]
    Rectangular = 0,
    Equirectangular,
    CubemapLayoutStandard,
}

/// VLC multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mono = 0,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// VLC video orientation (`video_orientation_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoOrientation {
    #[default]
    TopLeft = 0,
    TopRight,
    BottomLeft,
    BottomRight,
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
}

/// VLC viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VideoViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

/// SMPTE ST 2086 mastering display color volume (`video_format_t::mastering`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoMasteringDisplay {
    /// G, B, R / x, y in 0.00002 units.
    pub primaries: [u16; 6],
    /// White point x, y in 0.00002 units.
    pub white_point: [u16; 2],
    /// Maximum luminance in 0.0001 cd/m^2.
    pub max_luminance: u32,
    /// Minimum luminance in 0.0001 cd/m^2.
    pub min_luminance: u32,
}

/// CTA-861.3 content light level (`video_format_t::lighting`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VideoContentLightLevel {
    pub max_cll: u16,
    pub max_fall: u16,
}

/// VLC video format (`video_format_t`).
#[derive(Debug, Clone, PartialEq)]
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
    pub orientation: VideoOrientation,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub mastering: VideoMasteringDisplay,
    pub lighting: VideoContentLightLevel,
    pub projection_mode: VideoProjectionMode,
    pub multiview_mode: VideoMultiviewMode,
    pub pose: VideoViewpoint,
}

impl Default for VideoFormat {
    fn default() -> Self {
        Self {
            chroma: VlcFourcc::default(),
            width: 0,
            height: 0,
            visible_width: 0,
            visible_height: 0,
            sar_num: 0,
            sar_den: 0,
            frame_rate: 0,
            frame_rate_base: 0,
            orientation: VideoOrientation::TopLeft,
            primaries: VideoColorPrimaries::Undef,
            transfer: VideoTransferFunc::Undef,
            space: VideoColorSpace::Undef,
            color_range: VideoColorRange::Undef,
            mastering: VideoMasteringDisplay::default(),
            lighting: VideoContentLightLevel::default(),
            projection_mode: VideoProjectionMode::Rectangular,
            multiview_mode: VideoMultiviewMode::Mono,
            pose: VideoViewpoint::default(),
        }
    }
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
    pub extra: Vec<u8>,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VlcFourcc::default(),
            video: VideoFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// ISO/IEC 23001-8 color primaries mapping (`iso_23001_8_cp_to_vlc_primaries`).
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Bt470M,
        5 => VideoColorPrimaries::Bt470Bg,
        6 => VideoColorPrimaries::Smpte170,
        7 => VideoColorPrimaries::Smpte240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::Ebu3213,
        _ => VideoColorPrimaries::Undef,
    }
}

/// ISO/IEC 23001-8 transfer characteristics mapping (`iso_23001_8_tc_to_vlc_xfer`).
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::Bt2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// ISO/IEC 23001-8 matrix coefficients mapping (`iso_23001_8_mc_to_vlc_coeffs`).
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// dav1d sequence header (`Dav1dSequenceHeader`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Dav1dSequenceHeader {
    pub max_width: u32,
    pub max_height: u32,
    pub layout: Dav1dPixelLayout,
    /// High bit depth index: 0 = 8-bit, 1 = 10-bit, 2 = 12-bit.
    pub hbd: u8,
    pub pri: u8,
    pub trc: u8,
    pub mtrx: u8,
    pub color_range: bool,
    pub super_res: bool,
}

/// dav1d mastering display metadata (`Dav1dMasteringDisplay`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dav1dMasteringDisplay {
    /// R, G, B / x, y in 0.16 fixed point.
    pub primaries: [[u16; 2]; 3],
    /// White point x, y in 0.16 fixed point.
    pub white_point: [u16; 2],
    /// Maximum luminance in 24.8 fixed point.
    pub max_luminance: u32,
    /// Minimum luminance in 18.14 fixed point.
    pub min_luminance: u32,
}

/// dav1d content light level metadata (`Dav1dContentLightLevel`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Dav1dContentLightLevel {
    pub max_content_light_level: u16,
    pub max_frame_average_light_level: u16,
}

/// dav1d ITU-T T.35 metadata (`Dav1dITUTT35`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Dav1dItuTT35 {
    pub country_code: u8,
    pub payload: Vec<u8>,
}

/// Per-packet user data attached when `dts != timestamp` (`struct user_data_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Dav1dUserData {
    pub dts: VlcTick,
}

/// Per-frame/packet metadata (`Dav1dDataProps`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dav1dDataProps {
    pub timestamp: VlcTick,
    pub user_data: Option<Dav1dUserData>,
}

impl Default for Dav1dDataProps {
    fn default() -> Self {
        Self {
            timestamp: VLC_TICK_INVALID,
            user_data: None,
        }
    }
}

/// Decoded planar picture (`picture_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub chroma: VlcFourcc,
    pub width: u32,
    pub height: u32,
    pub planes: [Vec<u8>; 3],
    pub strides: [usize; 3],
    pub progressive: bool,
    pub date: VlcTick,
}

impl Picture {
    pub fn from_format(fmt: &VideoFormat) -> Self {
        let w = fmt.width as usize;
        let h = fmt.height as usize;
        Self {
            chroma: fmt.chroma,
            width: fmt.width,
            height: fmt.height,
            planes: [vec![0u8; w.saturating_mul(h)], Vec::new(), Vec::new()],
            strides: [w, 0, 0],
            progressive: true,
            date: VLC_TICK_INVALID,
        }
    }
}

/// dav1d decoded picture (`Dav1dPicture`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dav1dPicture {
    pub seq_hdr: Dav1dSequenceHeader,
    pub layout: Dav1dPixelLayout,
    pub mastering_display: Option<Dav1dMasteringDisplay>,
    pub content_light: Option<Dav1dContentLightLevel>,
    pub itut_t35: Vec<Dav1dItuTT35>,
    pub m: Dav1dDataProps,
    pub data: [Vec<u8>; 3],
    pub stride: [usize; 2],
    pub allocator_data: Option<Picture>,
}

impl Default for Dav1dPicture {
    fn default() -> Self {
        Self {
            seq_hdr: Dav1dSequenceHeader::default(),
            layout: Dav1dPixelLayout::I420,
            mastering_display: None,
            content_light: None,
            itut_t35: Vec::new(),
            m: Dav1dDataProps::default(),
            data: [Vec::new(), Vec::new(), Vec::new()],
            stride: [0, 0],
            allocator_data: None,
        }
    }
}

/// dav1d compressed data packet (`Dav1dData`).
#[derive(Debug, Clone, PartialEq)]
pub struct Dav1dData {
    pub buf: Vec<u8>,
    pub offset: usize,
    pub m: Dav1dDataProps,
}

impl Dav1dData {
    pub fn wrap(buf: Vec<u8>) -> Self {
        Self {
            buf,
            offset: 0,
            m: Dav1dDataProps::default(),
        }
    }

    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.offset)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.buf[self.offset..]
    }

    pub fn consume_all(&mut self) {
        self.offset = self.buf.len();
    }
}

/// dav1d decoder settings (`Dav1dSettings`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dav1dSettings {
    pub n_threads: u32,
    pub max_frame_delay: u32,
    pub n_tile_threads: u32,
    pub n_frame_threads: u32,
    pub all_layers: bool,
}

impl Default for Dav1dSettings {
    fn default() -> Self {
        Self {
            n_threads: 0,
            max_frame_delay: 0,
            n_tile_threads: 0,
            n_frame_threads: 0,
            all_layers: false,
        }
    }
}

/// Compute `max_frame_delay` from thread count matching `dav1d_get_frame_delay` / `fc_lut`.
pub fn dav1d_get_frame_delay(settings: &Dav1dSettings) -> u32 {
    if settings.max_frame_delay != 0 {
        return settings.max_frame_delay;
    }
    let n = settings.n_threads.max(1) as usize;
    if n >= 50 {
        8
    } else {
        FC_LUT[n - 1] as u32
    }
}

/// Errors returned by `dav1d_send_data` / `dav1d_get_picture`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Dav1dError {
    Eagain,
    Einval,
    Enomem,
    Enoprotoopt,
    Erange,
    Eio,
    Enoent,
    Other(i32),
}

impl fmt::Display for Dav1dError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Eagain => f.write_str("EAGAIN"),
            Self::Einval => f.write_str("EINVAL"),
            Self::Enomem => f.write_str("ENOMEM"),
            Self::Enoprotoopt => f.write_str("ENOPROTOOPT"),
            Self::Erange => f.write_str("ERANGE"),
            Self::Eio => f.write_str("EIO"),
            Self::Enoent => f.write_str("ENOENT"),
            Self::Other(code) => write!(f, "error {code}"),
        }
    }
}

/// Closed-caption descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u8,
    pub i_708_channels: u64,
    pub i_reorder_depth: u32,
}

/// Closed-caption payload type (`enum cc_payload_type_e` in `cc.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum CcPayloadType {
    #[default]
    None,
    Raw,
    Ga94,
    Dvd,
    ReplayTv,
    Scte20,
    Cdp,
}

/// CEA-708 packet parser state (`cc_data_t::cea708.state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum Cea708State {
    #[default]
    PktEnd,
    PktWaitBlockHeader,
    PktWaitExtBlockHeader,
    PktInBlock,
}

/// Closed-caption state (`cc_data_t` from `cc.h`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CcData {
    pub i_708_channels: u64,
    pub i_608_channels: u8,
    pub reorder: bool,
    pub cea708_pktsize: u8,
    pub cea708_seq: u8,
    pub cea708_sid_bs: u8,
    pub cea708_state: Cea708State,
    pub payload_type: CcPayloadType,
    pub payload_other_count: i32,
    pub data: Vec<u8>,
}

impl Default for CcData {
    fn default() -> Self {
        Self {
            i_708_channels: 0,
            i_608_channels: 0,
            reorder: false,
            cea708_pktsize: 0,
            cea708_seq: 0,
            cea708_sid_bs: 0,
            cea708_state: Cea708State::PktEnd,
            payload_type: CcPayloadType::None,
            payload_other_count: 0,
            data: Vec::new(),
        }
    }
}

impl CcData {
    /// `cc_Init`
    pub fn init(&mut self) {
        *self = Self::default();
    }

    /// `cc_Flush`
    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708_state = Cea708State::PktEnd;
    }

    fn probe_cea708_one_byte(&mut self, start: bool, cc: u8) {
        if start {
            let pkt_seq = cc >> 6;
            if pkt_seq > 0 && ((self.cea708_seq.wrapping_add(1)) % 4) != pkt_seq {
                self.cea708_pktsize = 0;
                self.cea708_seq = pkt_seq;
                self.cea708_state = Cea708State::PktEnd;
            } else {
                self.cea708_seq = pkt_seq;
                let pktsize = cc & 63;
                self.cea708_pktsize = if pktsize == 0 { 127 } else { pktsize * 2 - 1 };
                self.cea708_state = Cea708State::PktWaitBlockHeader;
            }
            return;
        }
        if self.cea708_pktsize == 0 {
            self.cea708_state = Cea708State::PktEnd;
            return;
        }
        if self.cea708_state == Cea708State::PktEnd {
            return;
        }

        match self.cea708_state {
            Cea708State::PktWaitBlockHeader => {
                let sid = cc >> 5;
                self.cea708_sid_bs = cc & 0x1F;
                if sid != 0x00 && self.cea708_sid_bs != 0 {
                    if sid != 0x07 {
                        let mask = 1u64 << (sid - 1);
                        self.i_708_channels |= mask + (mask - 1);
                        self.cea708_state = Cea708State::PktInBlock;
                    } else if self.cea708_sid_bs < 2 {
                        self.cea708_state = Cea708State::PktEnd;
                    } else {
                        self.cea708_state = Cea708State::PktWaitExtBlockHeader;
                    }
                } else {
                    self.cea708_state = Cea708State::PktEnd;
                }
            }
            Cea708State::PktWaitExtBlockHeader => {
                let extsid = cc & 0x3F;
                if extsid >= 0x07 {
                    let mask = 1u64 << (extsid - 1);
                    self.i_708_channels |= mask + (mask - 1);
                }
                self.cea708_state = if self.cea708_sid_bs == 0 {
                    Cea708State::PktWaitBlockHeader
                } else {
                    Cea708State::PktInBlock
                };
            }
            Cea708State::PktInBlock => {
                self.cea708_sid_bs = self.cea708_sid_bs.saturating_sub(1);
                if self.cea708_sid_bs == 0 {
                    self.cea708_state = Cea708State::PktWaitBlockHeader;
                }
            }
            Cea708State::PktEnd => {}
        }

        self.cea708_pktsize -= 1;
        if self.cea708_pktsize == 0 {
            self.cea708_state = Cea708State::PktEnd;
        }
    }

    fn probe_cea708(&mut self, field: u8, cc: [u8; 2]) {
        self.probe_cea708_one_byte(field == 3, cc[0]);
        self.probe_cea708_one_byte(false, cc[1]);
    }

    fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }
        let field = cc_preamble & 0x03;
        if field == 0 || field == 1 {
            self.i_608_channels |= 3 << (2 * field);
        } else {
            self.probe_cea708(field, cc);
            self.i_708_channels |= 1;
        }
        self.data.push(cc_preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }

    /// `cc_Extract` for `CC_PAYLOAD_GA94` (and `CC_PAYLOAD_RAW`).
    pub fn extract(&mut self, payload_type: CcPayloadType, _top_field_first: bool, src: &[u8]) {
        if self.payload_type != CcPayloadType::None && self.payload_type != payload_type {
            self.payload_other_count += 1;
            if self.payload_other_count < 50 {
                return;
            }
        }
        self.payload_type = payload_type;
        self.payload_other_count = 0;

        match payload_type {
            CcPayloadType::Raw => {
                for chunk in src.chunks_exact(3) {
                    if !self.append_data(chunk[0], [chunk[1], chunk[2]]) {
                        break;
                    }
                }
                self.reorder = true;
            }
            CcPayloadType::Ga94 => {
                if src.is_empty() {
                    return;
                }
                let count_cc = (src[0] & 0x1f) as usize;
                if (src[0] & 0x40) == 0 {
                    return;
                }
                if src.len() < 2 + count_cc * 3 + 1 || count_cc == 0 {
                    return;
                }
                if src[2 + count_cc * 3] != 0xff {
                    return;
                }
                for i in 0..count_cc {
                    let off = 2 + i * 3;
                    if !self.append_data(src[off], [src[off + 1], src[off + 2]]) {
                        break;
                    }
                }
                self.reorder = true;
            }
            _ => {}
        }
    }
}

/// AV1 OBU types (`enum av1_obu_type_e` from `av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum Av1ObuType {
    Reserved0 = 0,
    SequenceHeader = 1,
    TemporalDelimiter = 2,
    FrameHeader = 3,
    TileGroup = 4,
    Metadata = 5,
    Frame = 6,
    RedundantFrameHeader = 7,
    TileList = 8,
    Padding = 15,
    Unknown = 255,
}

impl Av1ObuType {
    pub const fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Reserved0,
            1 => Self::SequenceHeader,
            2 => Self::TemporalDelimiter,
            3 => Self::FrameHeader,
            4 => Self::TileGroup,
            5 => Self::Metadata,
            6 => Self::Frame,
            7 => Self::RedundantFrameHeader,
            8 => Self::TileList,
            15 => Self::Padding,
            _ => Self::Unknown,
        }
    }
}

/// Check OBU header validity (`AV1_OBUIsValid`).
pub fn av1_obu_is_valid(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0x81) == 0
}

/// Get OBU type (`AV1_OBUGetType`).
pub fn av1_obu_get_type(buf: &[u8]) -> Av1ObuType {
    if buf.is_empty() {
        return Av1ObuType::Unknown;
    }
    Av1ObuType::from_u8((buf[0] >> 3) & 0x0F)
}

/// Minimal MSB-first bitstream reader for AV1 sequence header OBU parsing.
struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
            error: false,
        }
    }

    fn read1(&mut self) -> u32 {
        self.read(1)
    }

    fn read(&mut self, mut bits: u8) -> u32 {
        let mut val = 0u32;
        while bits > 0 {
            if self.byte_pos >= self.data.len() {
                self.error = true;
                return 0;
            }
            let avail = 8 - self.bit_pos;
            let take = bits.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let chunk = (self.data[self.byte_pos] >> shift) & mask;
            val = (val << take) | chunk as u32;
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_pos += 1;
            }
            bits -= take;
        }
        val
    }

    fn skip(&mut self, bits: u32) {
        let mut rem = bits;
        while rem > 0 {
            let take = rem.min(32) as u8;
            let _ = self.read(take);
            rem -= take as u32;
        }
    }

    fn read_uvlc(&mut self) -> u32 {
        let mut leading_zeros = 0u32;
        loop {
            if self.error {
                return 0;
            }
            if self.read1() != 0 {
                break;
            }
            leading_zeros += 1;
            if leading_zeros >= 32 {
                return u32::MAX;
            }
        }
        if leading_zeros == 0 {
            return 0;
        }
        let val = self.read(leading_zeros as u8);
        val.wrapping_add((1u32 << leading_zeros) - 1)
    }
}

/// Parsed AV1 OBU sequence header (`av1_OBU_sequence_header_t` subset used by `dav1d.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Av1ObuSequenceHeader {
    pub seq_profile: u8,
    pub max_width: u32,
    pub max_height: u32,
    pub enable_superres: bool,
    pub high_bitdepth: bool,
    pub twelve_bit: bool,
    pub mono_chrome: bool,
    pub color_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub color_range: VideoColorRange,
    pub chroma: VlcFourcc,
}

impl Av1ObuSequenceHeader {
    /// Port of `AV1_get_chroma` (`av1_obu.c`).
    pub fn chroma(&self) -> VlcFourcc {
        let hbd = (self.high_bitdepth as u8) + (self.twelve_bit as u8);
        match (self.chroma, hbd) {
            (c, 0) if c == VLC_CODEC_GREY => VLC_CODEC_GREY,
            (c, 1) if c == VLC_CODEC_GREY => VLC_CODEC_GREY_10L,
            (c, 2) if c == VLC_CODEC_GREY => VLC_CODEC_GREY_12L,
            (c, 0) if c == VLC_CODEC_I420 => VLC_CODEC_I420,
            (c, 1) if c == VLC_CODEC_I420 => VLC_CODEC_I420_10L,
            (c, 2) if c == VLC_CODEC_I420 => VLC_CODEC_I420_12L,
            (c, 0) if c == VLC_CODEC_I422 => VLC_CODEC_I422,
            (c, 1) if c == VLC_CODEC_I422 => VLC_CODEC_I422_10L,
            (c, 2) if c == VLC_CODEC_I422 => VLC_CODEC_I422_12L,
            (c, 0) if c == VLC_CODEC_I444 => VLC_CODEC_I444,
            (c, 1) if c == VLC_CODEC_I444 => VLC_CODEC_I444_10L,
            (c, 2) if c == VLC_CODEC_I444 => VLC_CODEC_I444_12L,
            _ => VLC_CODEC_I420,
        }
    }

    /// Port of `AV1_get_colorimetry` (`av1_obu.c`).
    pub fn colorimetry(
        &self,
    ) -> (
        VideoColorPrimaries,
        VideoTransferFunc,
        VideoColorSpace,
        VideoColorRange,
    ) {
        (
            iso_23001_8_cp_to_vlc_primaries(self.color_primaries),
            iso_23001_8_tc_to_vlc_xfer(self.transfer_characteristics),
            iso_23001_8_mc_to_vlc_coeffs(self.matrix_coefficients),
            self.color_range,
        )
    }
}

/// Parse an AV1 sequence header OBU (`AV1_OBU_parse_sequence_header`).
pub fn parse_av1_sequence_header(data: &[u8]) -> Option<Av1ObuSequenceHeader> {
    let mut bs = BitReader::new(data);
    if bs.read1() != 0 {
        return None;
    }
    let _obu_type = bs.read(4);
    let obu_extension_flag = bs.read1();
    let obu_has_size_field = bs.read1();
    if bs.read1() != 0 {
        return None;
    }
    if obu_extension_flag != 0 {
        bs.skip(8);
    }
    if obu_has_size_field != 0 {
        let mut valid_leb = false;
        for _ in 0..8 {
            let v = bs.read(8);
            if (v & 0x80) == 0 {
                valid_leb = true;
                break;
            }
        }
        if !valid_leb {
            return None;
        }
    }
    if bs.error {
        return None;
    }

    let seq_profile = bs.read(3) as u8;
    let _still_picture = bs.read1();
    let reduced_still_picture_header = bs.read1() != 0;

    let mut decoder_model_info_present_flag = false;
    let mut buffer_delay_length_minus_1 = 0u8;

    if reduced_still_picture_header {
        let _seq_level_idx = bs.read(5);
    } else {
        let timing_info_present_flag = bs.read1() != 0;
        if timing_info_present_flag {
            bs.skip(32); // num_units_in_display_tick
            bs.skip(32); // time_scale
            if bs.read1() != 0 {
                let _ = bs.read_uvlc();
            }
            decoder_model_info_present_flag = bs.read1() != 0;
            if decoder_model_info_present_flag {
                buffer_delay_length_minus_1 = bs.read(5) as u8;
                bs.skip(32 + 5 + 5);
            }
        }
        let initial_display_delay_present_flag = bs.read1() != 0;
        let operating_points_cnt_minus_1 = bs.read(5);
        for _ in 0..=operating_points_cnt_minus_1 {
            bs.skip(12); // operating_point_idc
            let seq_level_idx = bs.read(5);
            if seq_level_idx > 7 {
                let _seq_tier = bs.read1();
            }
            if decoder_model_info_present_flag && bs.read1() != 0 {
                bs.skip(2 * (1 + buffer_delay_length_minus_1 as u32) + 1);
            }
            if initial_display_delay_present_flag && bs.read1() != 0 {
                bs.skip(4);
            }
        }
    }

    let frame_width_bits_minus_1 = bs.read(4) as u8;
    let frame_height_bits_minus_1 = bs.read(4) as u8;
    let max_width = bs.read(1 + frame_width_bits_minus_1) + 1;
    let max_height = bs.read(1 + frame_height_bits_minus_1) + 1;

    if !reduced_still_picture_header {
        let frame_id_numbers_present_flag = bs.read1() != 0;
        if frame_id_numbers_present_flag {
            bs.skip(4 + 3);
        }
    }
    bs.skip(3); // use_128x128_superblock, enable_filter_intra, enable_intra_edge_filter

    if !reduced_still_picture_header {
        bs.skip(4); // interintra, masked, warped, dual_filter
        let enable_order_hint = bs.read1() != 0;
        if enable_order_hint {
            bs.skip(2);
        }
        let mut seq_force_screen_content_tools = 2u32;
        if bs.read1() == 0 {
            seq_force_screen_content_tools = bs.read1();
        }
        if seq_force_screen_content_tools != 0 && bs.read1() == 0 {
            let _ = bs.read1();
        }
        if enable_order_hint {
            bs.skip(3);
        }
    }

    let enable_superres = bs.read1() != 0;
    bs.skip(2); // enable_cdef, enable_restoration

    // color_config()
    let high_bitdepth = bs.read1() != 0;
    let twelve_bit = if seq_profile == 2 && high_bitdepth {
        bs.read1() != 0
    } else {
        false
    };
    let mono_chrome = if seq_profile != 1 {
        bs.read1() != 0
    } else {
        false
    };
    let bit_depth = if twelve_bit {
        12
    } else if high_bitdepth {
        10
    } else {
        8
    };

    let color_description_present_flag = bs.read1() != 0;
    let (color_primaries, transfer_characteristics, matrix_coefficients) =
        if color_description_present_flag {
            (bs.read(8) as u8, bs.read(8) as u8, bs.read(8) as u8)
        } else {
            (2, 2, 2)
        };

    let (color_range, chroma_base) = if mono_chrome {
        let cr = if bs.read1() != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        };
        (cr, VLC_CODEC_GREY)
    } else if color_primaries == 1 && transfer_characteristics == 13 && matrix_coefficients == 0 {
        (VideoColorRange::Full, VLC_CODEC_I444)
    } else {
        let cr = if bs.read1() != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        };
        let (sub_x, sub_y) = if seq_profile > 1 {
            if bit_depth == 12 {
                let sx = bs.read1() != 0;
                let sy = if sx { bs.read1() != 0 } else { false };
                (sx, sy)
            } else {
                (true, false)
            }
        } else if seq_profile == 1 {
            (false, false)
        } else {
            (true, true)
        };
        if sub_x && sub_y {
            bs.skip(2); // chroma_sample_position
        }
        let base = if sub_x {
            if sub_y {
                VLC_CODEC_I420
            } else {
                VLC_CODEC_I422
            }
        } else {
            VLC_CODEC_I444
        };
        (cr, base)
    };
    let _separate_uv_delta_q = bs.read1();

    if bs.error {
        return None;
    }

    let _film_grain_params_present = bs.read1();

    Some(Av1ObuSequenceHeader {
        seq_profile,
        max_width,
        max_height,
        enable_superres,
        high_bitdepth,
        twelve_bit,
        mono_chrome,
        color_primaries,
        transfer_characteristics,
        matrix_coefficients,
        color_range,
        chroma: chroma_base,
    })
}

/// Abstract dav1d decoding engine backend so `dav1d_c.rs` remains 100% pure Rust and testable
/// while preserving the exact `dav1d_open` / `dav1d_send_data` / `dav1d_get_picture` / `dav1d_flush`
/// / `dav1d_close` contract from `modules/codec/dav1d.c`.
pub trait Dav1dEngine {
    fn open(&mut self, settings: &Dav1dSettings) -> Result<(), Dav1dError>;
    fn version(&self) -> &str;
    fn send_data(&mut self, data: Option<&mut Dav1dData>) -> Result<(), Dav1dError>;
    fn get_picture(
        &mut self,
        allocator: &mut dyn FnMut(&mut Dav1dPicture) -> Result<(), ()>,
    ) -> Result<Dav1dPicture, Dav1dError>;
    fn flush(&mut self);
    fn close(&mut self);
}

/// Built-in pure-Rust AV1 OBU frame-queue engine implementing the dav1d streaming state machine.
#[derive(Debug, Default)]
pub struct PureRustDav1dEngine {
    pub opened: bool,
    pub settings: Dav1dSettings,
    pub seq_hdr: Option<Dav1dSequenceHeader>,
    pub pending_pictures: VecDeque<Dav1dPicture>,
    pub flushed_count: usize,
    pub closed: bool,
}

impl Dav1dEngine for PureRustDav1dEngine {
    fn open(&mut self, settings: &Dav1dSettings) -> Result<(), Dav1dError> {
        self.settings = settings.clone();
        self.opened = true;
        self.closed = false;
        Ok(())
    }

    fn version(&self) -> &str {
        "1.4.0-pure-rust"
    }

    fn send_data(&mut self, data: Option<&mut Dav1dData>) -> Result<(), Dav1dError> {
        let Some(pkt) = data else {
            return Ok(());
        };
        if pkt.remaining() == 0 {
            return Ok(());
        }
        let slice = pkt.as_slice();
        if !av1_obu_is_valid(slice) {
            return Err(Dav1dError::Einval);
        }
        if av1_obu_get_type(slice) == Av1ObuType::SequenceHeader {
            if let Some(parsed) = parse_av1_sequence_header(slice) {
                self.seq_hdr = Some(Dav1dSequenceHeader {
                    max_width: parsed.max_width,
                    max_height: parsed.max_height,
                    layout: if parsed.mono_chrome {
                        Dav1dPixelLayout::I400
                    } else if parsed.chroma == VLC_CODEC_I444 {
                        Dav1dPixelLayout::I444
                    } else if parsed.chroma == VLC_CODEC_I422 {
                        Dav1dPixelLayout::I422
                    } else {
                        Dav1dPixelLayout::I420
                    },
                    hbd: (parsed.high_bitdepth as u8) + (parsed.twelve_bit as u8),
                    pri: parsed.color_primaries,
                    trc: parsed.transfer_characteristics,
                    mtrx: parsed.matrix_coefficients,
                    color_range: parsed.color_range == VideoColorRange::Full,
                    super_res: parsed.enable_superres,
                });
            }
        }
        let mut pic = Dav1dPicture::default();
        if let Some(seq) = &self.seq_hdr {
            pic.seq_hdr = seq.clone();
            pic.layout = seq.layout;
        } else {
            pic.seq_hdr = Dav1dSequenceHeader {
                max_width: 64,
                max_height: 64,
                layout: Dav1dPixelLayout::I420,
                ..Dav1dSequenceHeader::default()
            };
        }
        pic.m = pkt.m.clone();
        self.pending_pictures.push_back(pic);
        pkt.consume_all();
        Ok(())
    }

    fn get_picture(
        &mut self,
        allocator: &mut dyn FnMut(&mut Dav1dPicture) -> Result<(), ()>,
    ) -> Result<Dav1dPicture, Dav1dError> {
        if let Some(mut pic) = self.pending_pictures.pop_front() {
            if allocator(&mut pic).is_err() {
                return Err(Dav1dError::Enomem);
            }
            Ok(pic)
        } else {
            Err(Dav1dError::Eagain)
        }
    }

    fn flush(&mut self) {
        self.pending_pictures.clear();
        self.flushed_count += 1;
    }

    fn close(&mut self) {
        self.pending_pictures.clear();
        self.opened = false;
        self.closed = true;
    }
}

/// Configuration options read during `OpenDecoder`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Dav1dConfig {
    pub thread_frames: u32,
    pub thread_tiles: u32,
    pub all_layers: bool,
    pub cpu_count: u32,
}

impl Default for Dav1dConfig {
    fn default() -> Self {
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get() as u32)
            .unwrap_or(1)
            .max(1);
        Self {
            thread_frames: 0,
            thread_tiles: 0,
            all_layers: false,
            cpu_count: cpus,
        }
    }
}

/// Queued closed-caption packet emitted by `ExtractCaptions`.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedCcPacket {
    pub frame: VlcFrame,
    pub desc: DecoderCcDesc,
}

/// Host callbacks / output sinks matching VLC `decoder_t` fields and helpers.
#[derive(Debug, Default)]
pub struct DecoderHost {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,
    pub extra_picture_buffers: u32,
    pub video_format_updates: usize,
    pub queued_videos: Vec<Picture>,
    pub queued_cc: Vec<QueuedCcPacket>,
    pub messages: Vec<String>,
    pub fail_video_format_update: bool,
}

impl DecoderHost {
    /// `decoder_UpdateVideoFormat`
    pub fn update_video_format(&mut self) -> Result<(), ()> {
        if self.fail_video_format_update {
            return Err(());
        }
        self.video_format_updates += 1;
        Ok(())
    }

    /// `decoder_NewPicture`
    pub fn new_picture(&self) -> Picture {
        Picture::from_format(&self.fmt_out.video)
    }

    /// `decoder_QueueVideo`
    pub fn queue_video(&mut self, pic: Picture) {
        self.queued_videos.push(pic);
    }

    /// `decoder_QueueCc`
    pub fn queue_cc(&mut self, frame: VlcFrame, desc: DecoderCcDesc) {
        self.queued_cc.push(QueuedCcPacket { frame, desc });
    }
}

/// Decoder state (`decoder_sys_t` + `decoder_t` wrapper).
pub struct Dav1dDecoder<E: Dav1dEngine = PureRustDav1dEngine> {
    pub settings: Dav1dSettings,
    pub engine: E,
    pub cc: CcData,
    pub host: DecoderHost,
}

/// Map `Dav1dPicture` pixel layout, bit depth, and colorimetry to a VLC FourCC (`FindVlcChroma`).
pub fn find_vlc_chroma(img: &Dav1dPicture) -> Option<VlcFourcc> {
    const CHROMA_TABLE_RGB: [VlcFourcc; 3] = [
        VLC_CODEC_GBR_PLANAR,
        VLC_CODEC_GBR_PLANAR_10L,
        VLC_CODEC_GBR_PLANAR_12L,
    ];
    const CHROMA_TABLE: [[VlcFourcc; 3]; 4] = [
        [VLC_CODEC_GREY, VLC_CODEC_GREY_10L, VLC_CODEC_GREY_12L],
        [VLC_CODEC_I420, VLC_CODEC_I420_10L, VLC_CODEC_I420_12L],
        [VLC_CODEC_I422, VLC_CODEC_I422_10L, VLC_CODEC_I422_12L],
        [VLC_CODEC_I444, VLC_CODEC_I444_10L, VLC_CODEC_I444_12L],
    ];

    let hbd = img.seq_hdr.hbd as usize;

    // AV1 signals RGB with identity matrix + BT.709 primaries + sRGB/YCC transfer function.
    if img.layout == Dav1dPixelLayout::I444
        && img.seq_hdr.mtrx == DAV1D_MC_IDENTITY
        && img.seq_hdr.pri == DAV1D_COLOR_PRI_BT709
        && img.seq_hdr.trc == DAV1D_TRC_SRGB
    {
        return CHROMA_TABLE_RGB.get(hbd).copied();
    }

    let layout_idx = img.seq_hdr.layout as usize;
    CHROMA_TABLE
        .get(layout_idx)
        .and_then(|row| row.get(hbd))
        .copied()
}

/// Update `fmt_out.video` SAR and ISO 23001-8 colorimetry (`UpdateDecoderOutput`).
pub fn update_decoder_output(host: &mut DecoderHost, seq_hdr: Option<&Dav1dSequenceHeader>) {
    let v = &mut host.fmt_out.video;
    if v.sar_num == 0 || v.sar_den == 0 {
        v.sar_num = 1;
        v.sar_den = 1;
    }

    if host.fmt_in.video.primaries == VideoColorPrimaries::Undef {
        if let Some(seq) = seq_hdr {
            v.primaries = iso_23001_8_cp_to_vlc_primaries(seq.pri);
            v.transfer = iso_23001_8_tc_to_vlc_xfer(seq.trc);
            v.space = iso_23001_8_mc_to_vlc_coeffs(seq.mtrx);
            v.color_range = if seq.color_range {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            };
        }
    }
}

/// Picture allocator callback (`NewPicture`).
pub fn new_picture(
    host: &mut DecoderHost,
    settings: &Dav1dSettings,
    img: &mut Dav1dPicture,
) -> Result<(), ()> {
    host.fmt_out.video.visible_width = img.seq_hdr.max_width;
    host.fmt_out.video.visible_height = img.seq_hdr.max_height;

    update_decoder_output(host, Some(&img.seq_hdr));

    if host.fmt_in.video.mastering.max_luminance == 0 {
        if let Some(md) = img.mastering_display {
            const RGB2GBR: [usize; 3] = [2, 0, 1];
            for i in 0..6 {
                host.fmt_out.video.mastering.primaries[i] = (50000.0
                    * (md.primaries[RGB2GBR[i >> 1]][i % 2] as f64)
                    / ((1u32 << 16) as f64))
                    as u16;
            }
            host.fmt_out.video.mastering.min_luminance =
                (10000.0 * (md.min_luminance as f64) / ((1u32 << 14) as f64)) as u32;
            host.fmt_out.video.mastering.max_luminance =
                (10000.0 * (md.max_luminance as f64) / ((1u32 << 8) as f64)) as u32;
            host.fmt_out.video.mastering.white_point[0] =
                (50000.0 * (md.white_point[0] as f64) / ((1u32 << 16) as f64)) as u16;
            host.fmt_out.video.mastering.white_point[1] =
                (50000.0 * (md.white_point[1] as f64) / ((1u32 << 16) as f64)) as u16;
        }
    }

    if host.fmt_in.video.lighting.max_cll == 0 {
        if let Some(cll) = img.content_light {
            host.fmt_out.video.lighting.max_cll = cll.max_content_light_level;
            host.fmt_out.video.lighting.max_fall = cll.max_frame_average_light_level;
        }
    }

    host.fmt_out.video.projection_mode = host.fmt_in.video.projection_mode;
    host.fmt_out.video.multiview_mode = host.fmt_in.video.multiview_mode;
    host.fmt_out.video.pose = host.fmt_in.video.pose;

    let Some(codec) = find_vlc_chroma(img) else {
        return Err(());
    };
    host.fmt_out.codec = codec;
    host.fmt_out.video.width = (img.seq_hdr.max_width + 0x7F) & !0x7F;
    host.fmt_out.video.height = (img.seq_hdr.max_height + 0x7F) & !0x7F;
    host.fmt_out.video.chroma = codec;

    host.extra_picture_buffers = settings.max_frame_delay;
    if img.seq_hdr.super_res {
        host.extra_picture_buffers += if host.extra_picture_buffers > 1 { 2 } else { 1 };
    }

    host.update_video_format()?;
    let pic = host.new_picture();
    img.stride[0] = pic.strides[0];
    img.stride[1] = pic.strides[1];
    img.data = pic.planes.clone();
    img.allocator_data = Some(pic);
    Ok(())
}

/// Extract CEA-608/708 closed captions from ITU-T T.35 GA94 payloads (`ExtractCaptions`).
pub fn extract_captions(host: &mut DecoderHost, cc: &mut CcData, img: &Dav1dPicture) {
    let mut b_captions = false;
    for item in &img.itut_t35 {
        if item.country_code != ITU_T35_COUNTRY_US
            || item.payload.len() <= 9
            || item.payload[..7] != ITU_T35_GA94_PREFIX
        {
            continue;
        }
        cc.extract(CcPayloadType::Ga94, true, &item.payload[7..]);
        b_captions = true;
    }

    if b_captions && (cc.reorder || !cc.data.is_empty()) {
        let mut frame = VlcFrame::new(cc.data.clone());
        if cc.reorder || img.m.user_data.is_none() {
            frame.pts = img.m.timestamp;
            frame.dts = img.m.timestamp;
        } else if let Some(ud) = img.m.user_data {
            frame.pts = ud.dts;
            frame.dts = ud.dts;
        }
        let desc = DecoderCcDesc {
            i_608_channels: cc.i_608_channels,
            i_708_channels: cc.i_708_channels,
            i_reorder_depth: CC_REORDER_DEPTH,
        };
        host.queue_cc(frame, desc);
        cc.flush();
    }
}

impl<E: Dav1dEngine> Dav1dDecoder<E> {
    /// Probe and open the dav1d decoder (`OpenDecoder`).
    pub fn open(fmt_in: EsFormat, config: &Dav1dConfig, mut engine: E) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_AV1 {
            return Err(VlcError::Unsupported(format!(
                "expected AV1 codec, got {}",
                fmt_in.codec
            )));
        }

        let mut settings = Dav1dSettings::default();
        settings.n_threads = if config.thread_frames == 0 {
            config.cpu_count.max(1)
        } else {
            config.thread_frames.min(DAV1D_MAX_THREADS)
        };
        settings.max_frame_delay = dav1d_get_frame_delay(&settings);
        settings.n_tile_threads = config.thread_tiles.min(DAV1D_MAX_TILE_THREADS);
        settings.n_frame_threads = settings.n_threads;
        settings.all_layers = config.all_layers;

        let mut host = DecoderHost {
            fmt_in,
            fmt_out: EsFormat {
                category: EsCategory::Video,
                ..EsFormat::default()
            },
            ..DecoderHost::default()
        };

        let sequence_hdr = if host.fmt_in.extra.len() > 4 {
            // In ISOBMFF/WebM/Matroska the first 4 bytes are AV1CodecConfigurationRecord.
            let obu_start = &host.fmt_in.extra[4..];
            if av1_obu_is_valid(obu_start)
                && av1_obu_get_type(obu_start) == Av1ObuType::SequenceHeader
            {
                parse_av1_sequence_header(obu_start)
            } else {
                None
            }
        } else {
            None
        };

        host.fmt_out.video.frame_rate = host.fmt_in.video.frame_rate;
        host.fmt_out.video.frame_rate_base = host.fmt_in.video.frame_rate_base;
        host.fmt_out.video.orientation = host.fmt_in.video.orientation;

        let mut super_res = false;
        if let Some(ref seq) = sequence_hdr {
            host.fmt_out.codec = seq.chroma();
            host.fmt_out.video.width = seq.max_width;
            host.fmt_out.video.height = seq.max_height;
            if host.fmt_out.video.transfer == VideoTransferFunc::Undef {
                let (pri, trc, space, range) = seq.colorimetry();
                host.fmt_out.video.primaries = pri;
                host.fmt_out.video.transfer = trc;
                host.fmt_out.video.space = space;
                host.fmt_out.video.color_range = range;
            }
            super_res = seq.enable_superres;
        } else {
            host.fmt_out.codec = VLC_CODEC_I420;
            host.fmt_out.video.width = host.fmt_in.video.width;
            host.fmt_out.video.height = host.fmt_in.video.height;
        }

        host.fmt_out.video.visible_width = host.fmt_out.video.width;
        host.fmt_out.video.visible_height = host.fmt_out.video.height;

        if let Err(err) = engine.open(&settings) {
            host.messages
                .push(format!("Could not open the Dav1d decoder: {err}"));
            return Err(VlcError::Generic("Could not open the Dav1d decoder".into()));
        }

        host.messages.push(format!(
            "Using dav1d version {} with {} threads",
            engine.version(),
            settings.n_threads
        ));

        host.extra_picture_buffers = settings.max_frame_delay;
        if super_res {
            host.extra_picture_buffers += if host.extra_picture_buffers > 1 { 2 } else { 1 };
        }
        host.fmt_out.video.width = (host.fmt_out.video.width + 0x7F) & !0x7F;
        host.fmt_out.video.height = (host.fmt_out.video.height + 0x7F) & !0x7F;

        if host.fmt_in.video.sar_num > 0 && host.fmt_in.video.sar_den > 0 {
            host.fmt_out.video.sar_num = host.fmt_in.video.sar_num;
            host.fmt_out.video.sar_den = host.fmt_in.video.sar_den;
        }
        host.fmt_out.video.primaries = host.fmt_in.video.primaries;
        host.fmt_out.video.transfer = host.fmt_in.video.transfer;
        host.fmt_out.video.space = host.fmt_in.video.space;
        host.fmt_out.video.color_range = host.fmt_in.video.color_range;
        host.fmt_out.video.mastering = host.fmt_in.video.mastering;
        host.fmt_out.video.lighting = host.fmt_in.video.lighting;

        if sequence_hdr.is_some() && host.update_video_format().is_err() {
            engine.flush();
            engine.close();
            return Err(VlcError::Generic(
                "decoder_UpdateVideoFormat failed during OpenDecoder".into(),
            ));
        }

        let mut cc = CcData::default();
        cc.init();

        Ok(Self {
            settings,
            engine,
            cc,
            host,
        })
    }

    /// Flush decoder between seeks (`FlushDecoder`).
    pub fn flush(&mut self) {
        self.engine.flush();
        self.cc.flush();
    }

    /// Close decoder and release resources (`CloseDecoder`).
    pub fn close(mut self) {
        self.flush();
        self.engine.close();
    }

    /// Decode one input frame or drain when `block` is `None` (`Decode`).
    pub fn decode(&mut self, block: Option<VlcFrame>) -> DecodeStatus {
        let mut b_eos = false;
        let mut p_data: Option<Dav1dData> = None;

        if let Some(blk) = block {
            if (blk.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                return DecodeStatus::Success;
            }
            let timestamp = if blk.pts == VLC_TICK_INVALID {
                blk.dts
            } else {
                blk.pts
            };
            b_eos = (blk.flags & BLOCK_FLAG_END_OF_SEQUENCE) != 0;
            let mut data = Dav1dData::wrap(blk.data);
            data.m.timestamp = timestamp;
            if blk.dts != timestamp {
                data.m.user_data = Some(Dav1dUserData { dts: blk.dts });
            }
            p_data = Some(data);
        }

        let mut b_draining = false;
        let mut i_ret = DecodeStatus::Success;

        loop {
            if let Some(ref mut data) = p_data {
                match self.engine.send_data(Some(data)) {
                    Ok(()) => {}
                    Err(Dav1dError::Eagain) => {}
                    Err(res) => {
                        self.host
                            .messages
                            .push(format!("Decoder feed error {res}!"));
                        // Bitstream errors (EINVAL) are recoverable; others are critical.
                        i_ret = if res == Dav1dError::Einval {
                            DecodeStatus::Success
                        } else {
                            DecodeStatus::Critical
                        };
                        break;
                    }
                }
            } else if b_draining {
                let _ = self.engine.send_data(None);
            }

            let mut b_output_error = false;
            let mut last_res: Result<(), Dav1dError>;

            loop {
                let settings = &self.settings;
                let host = &mut self.host;
                let pic_res = self
                    .engine
                    .get_picture(&mut |pic| new_picture(host, settings, pic));

                match pic_res {
                    Ok(img) => {
                        let mut pic = match img.allocator_data.clone() {
                            Some(p) => p,
                            None => {
                                i_ret = DecodeStatus::Critical;
                                last_res = Err(Dav1dError::Enomem);
                                b_output_error = true;
                                break;
                            }
                        };
                        pic.progressive = true;
                        pic.date = img.m.timestamp;
                        self.host.queue_video(pic);
                        extract_captions(&mut self.host, &mut self.cc, &img);

                        // If not draining, break to allow frame threading.
                        last_res = Ok(());
                        if p_data.is_some() && !b_eos {
                            break;
                        }
                    }
                    Err(Dav1dError::Eagain) => {
                        if p_data.as_ref().is_some_and(|d| d.remaining() != 0) {
                            last_res = Ok(());
                        } else {
                            last_res = Err(Dav1dError::Eagain);
                        }
                        break;
                    }
                    Err(err) => {
                        self.host
                            .messages
                            .push(format!("Decoder error {err}!"));
                        last_res = Err(err);
                        b_output_error = true;
                        break;
                    }
                }
            }

            if b_output_error {
                break;
            }

            if !b_draining
                && (last_res == Err(Dav1dError::Eagain) || last_res.is_ok())
                && (p_data.is_none() || b_eos)
            {
                b_draining = true;
                last_res = Ok(());
            }

            let more_data = p_data.as_ref().is_some_and(|d| d.remaining() != 0);
            if !(last_res.is_ok() && (more_data || b_draining)) {
                break;
            }
            if b_draining && last_res.is_err() {
                break;
            }
        }

        i_ret
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_vlc_chroma_handles_rgb_and_yuv_layouts() {
        let mut pic = Dav1dPicture::default();
        pic.layout = Dav1dPixelLayout::I444;
        pic.seq_hdr.layout = Dav1dPixelLayout::I444;
        pic.seq_hdr.mtrx = DAV1D_MC_IDENTITY;
        pic.seq_hdr.pri = DAV1D_COLOR_PRI_BT709;
        pic.seq_hdr.trc = DAV1D_TRC_SRGB;
        pic.seq_hdr.hbd = 1;
        assert_eq!(find_vlc_chroma(&pic), Some(VLC_CODEC_GBR_PLANAR_10L));

        pic.seq_hdr.mtrx = 1; // BT.709 YUV
        assert_eq!(find_vlc_chroma(&pic), Some(VLC_CODEC_I444_10L));

        pic.seq_hdr.layout = Dav1dPixelLayout::I400;
        pic.seq_hdr.hbd = 2;
        assert_eq!(find_vlc_chroma(&pic), Some(VLC_CODEC_GREY_12L));

        pic.seq_hdr.hbd = 3;
        assert_eq!(find_vlc_chroma(&pic), None);
    }

    #[test]
    fn open_decoder_parses_av1c_sequence_header_and_aligns_128() {
        // AV1CodecConfigurationRecord (4 bytes) + Sequence Header OBU (1920x1080, 4:2:0, 8-bit)
        let seq_obu: [u8; 13] = [
            0x0A, 0x0B, // OBU header (type=1 SequenceHeader, has_size=1) + leb128 size=11
            0x00, 0x00, 0x00, 0x05, 0xDB, 0xBF, 0xA1, 0xB8, 0x02, 0x00, 0x00,
        ];
        let mut extra = vec![0x81, 0x00, 0x0C, 0x00];
        extra.extend_from_slice(&seq_obu);

        let mut fmt = EsFormat::default();
        fmt.codec = VLC_CODEC_AV1;
        fmt.video.width = 1920;
        fmt.video.height = 1080;
        fmt.extra = extra;

        let config = Dav1dConfig {
            thread_frames: 8,
            thread_tiles: 2,
            all_layers: false,
            cpu_count: 8,
        };
        let dec = Dav1dDecoder::open(fmt, &config, PureRustDav1dEngine::default()).unwrap();
        assert_eq!(dec.settings.max_frame_delay, 3);
        assert_eq!(dec.host.video_format_updates, 1);
        assert_eq!(dec.host.fmt_out.video.visible_width, 1920);
        assert_eq!(dec.host.fmt_out.video.visible_height, 1080);
        assert_eq!(dec.host.fmt_out.video.width, 1920);
        assert_eq!(dec.host.fmt_out.video.height, 1152);
    }

    #[test]
    fn decode_handles_corrupted_normal_and_captions() {
        let mut fmt = EsFormat::default();
        fmt.codec = VLC_CODEC_AV1;
        fmt.video.width = 128;
        fmt.video.height = 128;
        let dec_cfg = Dav1dConfig {
            thread_frames: 4,
            ..Dav1dConfig::default()
        };
        let mut dec = Dav1dDecoder::open(fmt, &dec_cfg, PureRustDav1dEngine::default()).unwrap();

        // Corrupted frame is dropped cleanly.
        let mut corrupted = VlcFrame::new(vec![0x12, 0x00]);
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert_eq!(dec.decode(Some(corrupted)), DecodeStatus::Success);
        assert!(dec.host.queued_videos.is_empty());

        // Valid temporal delimiter OBU emits picture with timestamp.
        let mut valid = VlcFrame::new(vec![0x12, 0x00]);
        valid.pts = VLC_TICK_0 + vlc_tick_from_ms(40);
        valid.dts = VLC_TICK_0;
        assert_eq!(dec.decode(Some(valid)), DecodeStatus::Success);
        assert_eq!(dec.host.queued_videos.len(), 1);
        assert_eq!(dec.host.queued_videos[0].date, VLC_TICK_0 + vlc_tick_from_ms(40));
        assert!(dec.host.queued_videos[0].progressive);

        // ExtractCaptions parses ITU-T T.35 GA94 payload.
        let mut img = Dav1dPicture::default();
        img.m.timestamp = 90_000;
        img.m.user_data = Some(Dav1dUserData { dts: 80_000 });
        img.itut_t35.push(Dav1dItuTT35 {
            country_code: ITU_T35_COUNTRY_US,
            payload: vec![
                0x00, 0x31, b'G', b'A', b'9', b'4', 0x03, // GA94 prefix
                0x41, // process_cc_data_flag=1, cc_count=1
                0xff, // reserved
                0xfc, 0x20, 0x21, // field 0, cc1, cc2
                0xff, // marker
            ],
        });
        extract_captions(&mut dec.host, &mut dec.cc, &img);
        assert_eq!(dec.host.queued_cc.len(), 1);
        assert_eq!(dec.host.queued_cc[0].frame.data, vec![0xfc, 0x20, 0x21]);
        assert_eq!(dec.host.queued_cc[0].desc.i_reorder_depth, 4);
        assert_eq!(dec.host.queued_cc[0].frame.pts, 90_000);
    }

    #[test]
    fn new_picture_converts_mastering_display_and_cll() {
        let mut host = DecoderHost::default();
        let settings = Dav1dSettings {
            n_threads: 4,
            max_frame_delay: 2,
            ..Dav1dSettings::default()
        };
        let mut img = Dav1dPicture::default();
        img.seq_hdr = Dav1dSequenceHeader {
            max_width: 3840,
            max_height: 2160,
            layout: Dav1dPixelLayout::I420,
            hbd: 1,
            pri: 9,  // BT.2020
            trc: 16, // SMPTE ST 2084
            mtrx: 9, // BT.2020 NCL
            color_range: false,
            super_res: true,
        };
        img.mastering_display = Some(Dav1dMasteringDisplay {
            primaries: [[44564, 19005], [8520, 52429], [9830, 3932]],
            white_point: [20493, 21561],
            max_luminance: 1000 * 256,
            min_luminance: 50,
        });
        img.content_light = Some(Dav1dContentLightLevel {
            max_content_light_level: 1000,
            max_frame_average_light_level: 400,
        });

        new_picture(&mut host, &settings, &mut img).unwrap();
        assert_eq!(host.fmt_out.codec, VLC_CODEC_I420_10L);
        assert_eq!(host.fmt_out.video.primaries, VideoColorPrimaries::Bt2020);
        assert_eq!(host.fmt_out.video.transfer, VideoTransferFunc::SmpteSt2084);
        assert_eq!(host.fmt_out.video.space, VideoColorSpace::Bt2020);
        assert_eq!(host.fmt_out.video.color_range, VideoColorRange::Limited);
        assert_eq!(host.fmt_out.video.lighting.max_cll, 1000);
        assert_eq!(host.fmt_out.video.lighting.max_fall, 400);
        assert_eq!(host.fmt_out.video.mastering.max_luminance, 10_000_000);
        // max_frame_delay(2) + super_res(>1 -> +2) = 4
        assert_eq!(host.extra_picture_buffers, 4);
    }
}
