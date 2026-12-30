//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpegvideo.c` (MPEG-1/2 video packetizer).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/packetizer/mpegvideo.c` (and `mpegvideo.h`,
//!   with self-contained equivalents of `packetizer_helper.h`, `startcode_helper.h`,
//!   `h26x_nal_common.h`, `iso_color_tables.h`, and `../codec/cc.h`)
//! - Original copyright: Copyright (C) 2001-2006 VLC authors and VideoLAN
//! - Original authors: Laurent Aimar, Eric Petit, Gildas Bazin, Jean-Paul Saman
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

#![allow(dead_code)]

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for MPEG-1/2 video (`'m' 'p' 'g' 'v'`).
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");
/// FourCC for MPEG-2 video (`'m' 'p' '2' 'v'`).
pub const VLC_CODEC_MP2V: VlcFourcc = VlcFourcc::from_bytes(*b"mp2v");
/// FourCC for Microsoft DVR-MS (`'D' 'V' 'R' ' '`).
pub const VLC_FOURCC_DVR: VlcFourcc = VlcFourcc::from_bytes(*b"DVR ");

/// Module option name: sync on the first intra frame found.
pub const PACKETIZER_MPEGVIDEO_SYNC_IFRAME_VAR: &str = "packetizer-mpegvideo-sync-iframe";

/// MPEG-1/2 Annex-B start code prefix `{ 0x00, 0x00, 0x01 }`.
pub const MP2V_STARTCODE: [u8; 3] = [0x00, 0x00, 0x01];

// Frame / block flags mirroring `include/vlc_frame.h` and `include/vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_SCRAMBLED: u32 = 0x0100;
pub const BLOCK_FLAG_PREROLL: u32 = 0x0200;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;
pub const BLOCK_FLAG_TOP_FIELD_FIRST: u32 = 0x1000;
pub const BLOCK_FLAG_BOTTOM_FIELD_FIRST: u32 = 0x2000;
pub const BLOCK_FLAG_SINGLE_FIELD: u32 = 0x4000;

pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

// MPEG-2 profile and level constants from `modules/packetizer/mpegvideo.h`.
pub const PROFILE_MPEG2_HIGH: i32 = 1;
pub const PROFILE_MPEG2_SPATIALLY_SCALABLE: i32 = 2;
pub const PROFILE_MPEG2_SNR_SCALABLE: i32 = 3;
pub const PROFILE_MPEG2_MAIN: i32 = 4;
pub const PROFILE_MPEG2_SIMPLE: i32 = 5;
pub const PROFILE_MPEG2_422: i32 = 0x80 + 2;
pub const PROFILE_MPEG2_MULTIVIEW: i32 = 0x80 + 10;

pub const LEVEL_MPEG2_HIGH: i32 = 4;
pub const LEVEL_MPEG2_HIGH_1440: i32 = 6;
pub const LEVEL_MPEG2_MAIN: i32 = 8;
pub const LEVEL_MPEG2_LOW: i32 = 10;

// Start code constants from `enum mpeg_startcode_e`.
pub const PICTURE_STARTCODE: u8 = 0x00;
pub const SLICE_STARTCODE_FIRST: u8 = 0x01;
pub const SLICE_STARTCODE_LAST: u8 = 0xAF;
pub const USER_DATA_STARTCODE: u8 = 0xB2;
pub const SEQUENCE_HEADER_STARTCODE: u8 = 0xB3;
pub const SEQUENCE_ERROR_STARTCODE: u8 = 0xB4;
pub const EXTENSION_STARTCODE: u8 = 0xB5;
pub const SEQUENCE_END_STARTCODE: u8 = 0xB7;
pub const GROUP_STARTCODE: u8 = 0xB8;
pub const SYSTEM_STARTCODE_FIRST: u8 = 0xB9;
pub const SYSTEM_STARTCODE_LAST: u8 = 0xFF;

/// MPEG-1/2 start codes (`enum mpeg_startcode_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum MpegStartcode {
    Picture = PICTURE_STARTCODE,
    SliceFirst = SLICE_STARTCODE_FIRST,
    SliceLast = SLICE_STARTCODE_LAST,
    UserData = USER_DATA_STARTCODE,
    SequenceHeader = SEQUENCE_HEADER_STARTCODE,
    SequenceError = SEQUENCE_ERROR_STARTCODE,
    Extension = EXTENSION_STARTCODE,
    SequenceEnd = SEQUENCE_END_STARTCODE,
    Group = GROUP_STARTCODE,
    SystemFirst = SYSTEM_STARTCODE_FIRST,
    SystemLast = SYSTEM_STARTCODE_LAST,
}

impl MpegStartcode {
    /// Returns `true` if `code` is within the MPEG slice start code range (`0x01..=0xAF`).
    pub const fn is_slice(code: u8) -> bool {
        code >= SLICE_STARTCODE_FIRST && code <= SLICE_STARTCODE_LAST
    }

    /// Returns `true` if `code` is within the MPEG system start code range (`0xB9..=0xFF`).
    pub const fn is_system(code: u8) -> bool {
        code >= SYSTEM_STARTCODE_FIRST
    }

    /// Converts an exact non-range start code byte to `MpegStartcode`.
    pub const fn from_u8(code: u8) -> Option<Self> {
        match code {
            PICTURE_STARTCODE => Some(Self::Picture),
            SLICE_STARTCODE_FIRST => Some(Self::SliceFirst),
            SLICE_STARTCODE_LAST => Some(Self::SliceLast),
            USER_DATA_STARTCODE => Some(Self::UserData),
            SEQUENCE_HEADER_STARTCODE => Some(Self::SequenceHeader),
            SEQUENCE_ERROR_STARTCODE => Some(Self::SequenceError),
            EXTENSION_STARTCODE => Some(Self::Extension),
            SEQUENCE_END_STARTCODE => Some(Self::SequenceEnd),
            GROUP_STARTCODE => Some(Self::Group),
            SYSTEM_STARTCODE_FIRST => Some(Self::SystemFirst),
            SYSTEM_STARTCODE_LAST => Some(Self::SystemLast),
            _ => None,
        }
    }
}

/// Extension start code identifiers (`enum extension_start_code_identifier_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum ExtensionStartCodeIdentifier {
    SequenceExtension = 0x01,
    SequenceDisplayExtension = 0x02,
    QuantMatrixExtension = 0x03,
    CopyrightExtension = 0x04,
    SequenceScalableExtension = 0x05,
    PictureDisplayExtension = 0x07,
    PictureCodingExtension = 0x08,
    PictureSpatialScalableExtension = 0x09,
    PictureTemporalScalableExtension = 0x0A,
    CameraParametersExtension = 0x0B,
    ItuTExtension = 0x0C,
}

impl ExtensionStartCodeIdentifier {
    pub const fn from_u8(id: u8) -> Option<Self> {
        match id {
            0x01 => Some(Self::SequenceExtension),
            0x02 => Some(Self::SequenceDisplayExtension),
            0x03 => Some(Self::QuantMatrixExtension),
            0x04 => Some(Self::CopyrightExtension),
            0x05 => Some(Self::SequenceScalableExtension),
            0x07 => Some(Self::PictureDisplayExtension),
            0x08 => Some(Self::PictureCodingExtension),
            0x09 => Some(Self::PictureSpatialScalableExtension),
            0x0A => Some(Self::PictureTemporalScalableExtension),
            0x0B => Some(Self::CameraParametersExtension),
            0x0C => Some(Self::ItuTExtension),
            _ => None,
        }
    }
}

/// MPEG-1/2 frame_rate_code table (`code_to_frame_rate[16][2]` in `ProcessSequenceParameters`).
pub const CODE_TO_FRAME_RATE: [(u32, u32); 16] = [
    (1, 1),        // invalid
    (24000, 1001), // 23.976
    (24, 1),
    (25, 1),
    (30000, 1001), // 29.97
    (30, 1),
    (50, 1),
    (60000, 1001), // 59.94
    (60, 1),
    // Unofficial 15fps from Xing
    (15, 1),
    // Unofficial economy rates from libmpeg3
    (5, 1),
    (10, 1),
    (12, 1),
    (15, 1),
    (1, 1), // invalid
    (1, 1), // invalid
];

/// Stereoscopic multiview mode (`video_multiview_mode_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    TwoD = 0,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

/// Video color primaries (`video_color_primaries_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
    Bt2020,
    DciP3,
    Fcc1953,
}

/// Video transfer function (`video_transfer_func_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoTransferFunc {
    #[default]
    Undef,
    Linear,
    Srgb,
    Bt470Bg,
    Bt470M,
    Bt709,
    SmpteSt2084,
    Smpte240,
    Hlg,
}

/// Video color space (`video_color_space_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Colour description from `modules/packetizer/h26x_nal_common.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xColourDescription {
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub full_range_flag: u8,
}

/// Maps ISO/IEC 23001-8 colour primaries code to `VideoColorPrimaries`.
pub const fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,    // BT.470-M
        5 => VideoColorPrimaries::Bt601_625,  // BT.470-BG
        6 => VideoColorPrimaries::Bt601_525,  // SMPTE 170M
        7 => VideoColorPrimaries::Bt601_525,  // SMPTE 240M
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,     // SMPTE 432
        22 => VideoColorPrimaries::Bt601_625, // EBU 3213
        _ => VideoColorPrimaries::Undef,
    }
}

/// Maps ISO/IEC 23001-8 transfer characteristics code to `VideoTransferFunc`.
pub const fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709, // BT.601 -> BT.709 in VLC
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::Bt709, // BT.2020 -> BT.709 alias in VLC
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// Maps ISO/IEC 23001-8 matrix coefficients code to `VideoColorSpace`.
pub const fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Equivalent of `h26x_get_colorimetry` in `h26x_nal_common.h`.
pub fn h26x_get_colorimetry(
    colour: &H26xColourDescription,
) -> (
    VideoColorPrimaries,
    VideoTransferFunc,
    VideoColorSpace,
    VideoColorRange,
) {
    (
        iso_23001_8_cp_to_vlc_primaries(colour.colour_primaries),
        iso_23001_8_tc_to_vlc_xfer(colour.transfer_characteristics),
        iso_23001_8_mc_to_vlc_coeffs(colour.matrix_coeffs),
        if colour.full_range_flag != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        },
    )
}

/// Video format subset used by `mpegvideo.c` (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub multiview_mode: VideoMultiviewMode,
}

/// Elementary stream format subset used by `mpegvideo.c` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub bitrate: u32,
    pub profile: i32,
    pub level: i32,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_MPGV,
            original_fourcc: VlcFourcc::default(),
            bitrate: 0,
            profile: -1,
            level: -1,
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            codec,
            ..Self::default()
        }
    }
}

/// Error-free Bresenham timestamp accumulator (`date_t` from `include/vlc_tick.h` & `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: 1,
            divider_den: 1,
            remainder: 0,
        }
    }
}

impl Date {
    /// Initializes a `Date` (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Changes the rate while scaling the remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            self.remainder =
                ((self.remainder as u64) * (divider_num as u64) / (self.divider_num as u64)) as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the exact timestamp (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Increments timestamp by `count` ticks at the configured divider (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }
        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128);
        let div_num = self.divider_num as u128;
        let quot = dividend / div_num;
        let rem = (dividend % div_num) as u32;

        self.date = self.date.saturating_add(quot as VlcTick);
        self.remainder = self.remainder.saturating_add(rem);

        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }

        self.date
    }

    /// Decrements timestamp by `count` ticks at the configured divider (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }
        let dividend = (count as u128) * (CLOCK_FREQ as u128) * (self.divider_den as u128);
        let div_num = self.divider_num as u128;
        self.date = self.date.saturating_sub((dividend / div_num) as VlcTick);
        let rem_adjust = (dividend % div_num) as u32;

        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder += self.divider_num;
        }
        self.remainder -= rem_adjust;

        self.date
    }
}

/// Rational reduction mirroring `vlc_ureduce` (`src/extras/libc.c`).
pub fn vlc_ureduce(mut i_nom: u64, mut i_den: u64, mut i_max: u64) -> (u32, u32, bool) {
    if i_den == 0 {
        return (0, 1, true);
    }

    let mut i_gcd = i_nom;
    let mut i_b = i_den;
    while i_b != 0 {
        let i_r = i_gcd % i_b;
        i_gcd = i_b;
        i_b = i_r;
    }
    if i_gcd != 0 {
        i_nom /= i_gcd;
        i_den /= i_gcd;
    }

    if i_max == 0 || i_max > u32::MAX as u64 {
        i_max = u32::MAX as u64;
    }

    let mut b_exact = true;
    if i_nom > i_max || i_den > i_max {
        let (mut i_a0_num, mut i_a0_den) = (0u64, 1u64);
        let (mut i_a1_num, mut i_a1_den) = (1u64, 0u64);
        b_exact = false;

        loop {
            if i_den == 0 {
                break;
            }
            let i_x = i_nom / i_den;
            if i_x > i_max {
                break;
            }
            let i_a2n = i_x.saturating_mul(i_a1_num).saturating_add(i_a0_num);
            let i_a2d = i_x.saturating_mul(i_a1_den).saturating_add(i_a0_den);
            if i_a2n > i_max || i_a2d > i_max {
                break;
            }

            i_nom %= i_den;
            i_a0_num = i_a1_num;
            i_a0_den = i_a1_den;
            i_a1_num = i_a2n;
            i_a1_den = i_a2d;
            if i_nom == 0 {
                break;
            }
            std::mem::swap(&mut i_nom, &mut i_den);
        }
        i_nom = i_a1_num;
        i_den = i_a1_den;
    }

    (i_nom as u32, i_den as u32, b_exact)
}

// ============================================================================
// Closed captions extraction (`modules/codec/cc.h`)
// ============================================================================

pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

const fn cc_pkt_byte0(field: u8) -> u8 {
    0xFC | (0x03 & field)
}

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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
enum Cea708PktState {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct Cea708State {
    pktsize: u8,
    seq: u8,
    sid_bs: u8,
    state: Cea708PktState,
}

/// Closed-caption descriptor returned by `GetCc` (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u8,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

/// Closed-caption extractor state (`cc_data_t` from `modules/codec/cc.h`).
#[derive(Debug, Clone)]
pub struct CcData {
    pub i_708channels: u64,
    pub i_608channels: u8,
    pub b_reorder: bool,
    cea708: Cea708State,
    pub i_payload_type: CcPayloadType,
    pub i_payload_other_count: i32,
    pub data: Vec<u8>,
}

impl Default for CcData {
    fn default() -> Self {
        Self::new()
    }
}

impl CcData {
    pub fn new() -> Self {
        Self {
            i_708channels: 0,
            i_608channels: 0,
            b_reorder: false,
            cea708: Cea708State::default(),
            i_payload_type: CcPayloadType::None,
            i_payload_other_count: 0,
            data: Vec::new(),
        }
    }

    pub fn init(&mut self) {
        *self = Self::new();
    }

    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708.state = Cea708PktState::End;
    }

    fn probe_cea708_one_byte(&mut self, b_start: bool, cc: u8) {
        if b_start {
            let i_pkt_sequence = cc >> 6;
            if i_pkt_sequence > 0 && ((self.cea708.seq + 1) % 4) != i_pkt_sequence {
                self.cea708.pktsize = 0;
                self.cea708.seq = i_pkt_sequence;
                self.cea708.state = Cea708PktState::End;
            } else {
                self.cea708.seq = i_pkt_sequence;
                let sz = cc & 63;
                self.cea708.pktsize = if sz == 0 { 127 } else { sz * 2 - 1 };
                self.cea708.state = Cea708PktState::WaitBlockHeader;
            }
        } else if self.cea708.pktsize == 0 {
            self.cea708.state = Cea708PktState::End;
        } else if self.cea708.state != Cea708PktState::End {
            match self.cea708.state {
                Cea708PktState::WaitBlockHeader => {
                    let mut i_sid = cc >> 5;
                    self.cea708.sid_bs = cc & 0x1F;
                    if i_sid != 0x00 && self.cea708.sid_bs != 0 {
                        if i_sid != 0x07 {
                            i_sid -= 1;
                            let mask = 1u64 << i_sid;
                            self.i_708channels |= mask + (mask - 1);
                            self.cea708.state = Cea708PktState::InBlock;
                        } else if self.cea708.sid_bs < 2 {
                            self.cea708.state = Cea708PktState::End;
                        } else {
                            self.cea708.state = Cea708PktState::WaitExtBlockHeader;
                        }
                    } else {
                        self.cea708.state = Cea708PktState::End;
                    }
                }
                Cea708PktState::WaitExtBlockHeader => {
                    let mut i_extsid = cc & 0x3F;
                    if i_extsid >= 0x07 {
                        i_extsid -= 1;
                        let mask = 1u64 << i_extsid;
                        self.i_708channels |= mask + (mask - 1);
                    }
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708PktState::WaitBlockHeader;
                    } else {
                        self.cea708.state = Cea708PktState::InBlock;
                    }
                }
                Cea708PktState::InBlock => {
                    self.cea708.sid_bs = self.cea708.sid_bs.saturating_sub(1);
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708PktState::WaitBlockHeader;
                    }
                }
                Cea708PktState::End => {}
            }
            self.cea708.pktsize = self.cea708.pktsize.saturating_sub(1);
            if self.cea708.pktsize == 0 {
                self.cea708.state = Cea708PktState::End;
            }
        }
    }

    fn probe_cea708(&mut self, i_field: u8, cc: [u8; 2]) {
        self.probe_cea708_one_byte(i_field == 3, cc[0]);
        self.probe_cea708_one_byte(false, cc[1]);
    }

    fn append_data(&mut self, cc_preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }
        let i_field = cc_preamble & 0x03;
        if i_field == 0 || i_field == 1 {
            self.i_608channels |= 3u8 << (2 * i_field);
        } else {
            self.probe_cea708(i_field, cc);
            self.i_708channels |= 1;
        }
        self.data.push(cc_preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }

    pub fn extract(
        &mut self,
        payload_type: CcPayloadType,
        b_top_field_first: bool,
        src: &[u8],
    ) {
        if self.i_payload_type != CcPayloadType::None && self.i_payload_type != payload_type {
            self.i_payload_other_count += 1;
            if self.i_payload_other_count < 50 {
                return;
            }
        }
        self.i_payload_type = payload_type;
        self.i_payload_other_count = 0;

        match payload_type {
            CcPayloadType::None => {}
            CcPayloadType::Raw => {
                for chunk in src.chunks_exact(3) {
                    if !self.append_data(chunk[0], [chunk[1], chunk[2]]) {
                        break;
                    }
                }
                self.b_reorder = true;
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
                self.b_reorder = true;
            }
            CcPayloadType::Dvd => {
                if src.len() < 6 {
                    return;
                }
                let b_truncate = (src[4] & 0x01) as usize;
                let count_cc2 = ((src[4] >> 1) & 0x1f) as usize;
                let total = 2 * count_cc2 + b_truncate;
                const CC_ALIGNMENT_TEST: u8 = 0x7f;
                for (i, chunk) in src[5..].chunks_exact(3).enumerate() {
                    if i >= total {
                        break;
                    }
                    if (chunk[0] >> 1) == CC_ALIGNMENT_TEST {
                        let even_field: u8 = if (chunk[0] & 0x01) != 0 { 0 } else { 1 };
                        if !self.append_data(cc_pkt_byte0(even_field), [chunk[1], chunk[2]]) {
                            break;
                        }
                    }
                }
                self.b_reorder = false;
            }
            CcPayloadType::ReplayTv => {
                if src.is_empty() {
                    return;
                }
                for chunk in src.chunks_exact(4) {
                    let i_field = (chunk[0] & 0x02) >> 1;
                    if !self.append_data(cc_pkt_byte0(i_field), [chunk[2], chunk[3]]) {
                        return;
                    }
                }
                self.b_reorder = false;
            }
            CcPayloadType::Scte20 => {
                if src.len() < 2 {
                    return;
                }
                let mut reader = BitReader::new(&src[2..]);
                let count_cc = reader.read_bits(5);
                for _ in 0..count_cc {
                    reader.skip_bits(2);
                    let field_idx = reader.read_bits(2);
                    reader.skip_bits(5);
                    let mut cc = [0u8; 2];
                    for byte in &mut cc {
                        for k in 0..8 {
                            *byte |= (reader.read_bits(1) as u8) << k;
                        }
                    }
                    reader.skip_bits(1);

                    if field_idx == 0 {
                        continue;
                    }
                    let mut i_field = ((field_idx - 1) & 1) as u8;
                    if !b_top_field_first {
                        i_field ^= 1;
                    }
                    let _ = self.append_data(cc_pkt_byte0(i_field), cc);
                }
                self.b_reorder = true;
            }
            CcPayloadType::Cdp => {
                const CDP_FLAG_TIME_CODE_PRESENT: u8 = 1 << 7;
                const CDP_FLAG_CC_DATA_PRESENT: u8 = 1 << 6;

                if src.len() < 7 {
                    return;
                }
                let cdp_length = src[2] as usize;
                if cdp_length < 8 || cdp_length > src.len() {
                    return;
                }
                let cdp_flags = src[4];
                let mut rest = &src[7..];

                if (cdp_flags & CDP_FLAG_TIME_CODE_PRESENT) != 0 {
                    if rest.len() < 5 {
                        return;
                    }
                    rest = &rest[5..];
                }
                if (cdp_flags & CDP_FLAG_CC_DATA_PRESENT) != 0 {
                    if rest.len() < 2 || rest[0] != 0x72 {
                        return;
                    }
                    let count_cc = (rest[1] & 0x1f) as usize;
                    if rest.len() - 2 < count_cc * 3 {
                        return;
                    }
                    for i in 0..count_cc {
                        let off = 2 + i * 3;
                        if !self.append_data(rest[off], [rest[off + 1], rest[off + 2]]) {
                            break;
                        }
                    }
                }
                self.b_reorder = false;
            }
        }
    }

    pub fn probe_and_extract(&mut self, b_top_field_first: bool, src: &[u8]) {
        const GA94: [u8; 4] = [0x47, 0x41, 0x39, 0x34];
        const DVD: [u8; 4] = [0x43, 0x43, 0x01, 0xf8];
        const REPLAYTV4A: [u8; 2] = [0xbb, 0x02];
        const REPLAYTV4B: [u8; 2] = [0xcc, 0x02];
        const REPLAYTV5A: [u8; 2] = [0x99, 0x02];
        const REPLAYTV5B: [u8; 2] = [0xaa, 0x02];
        const SCTE20: [u8; 2] = [0x03, 0x81];
        const SCTE20_OLD: [u8; 2] = [0x03, 0x01];

        if src.len() < 4 {
            return;
        }

        if src.starts_with(&GA94) && src.len() >= 8 && src[4] == 0x03 {
            self.extract(CcPayloadType::Ga94, b_top_field_first, &src[5..]);
        } else if src.starts_with(&DVD) && src.len() > 5 {
            self.extract(CcPayloadType::Dvd, b_top_field_first, src);
        } else if src.len() >= 8
            && ((src[0..2] == REPLAYTV4A && src[4..6] == REPLAYTV4B)
                || (src[0..2] == REPLAYTV5A && src[4..6] == REPLAYTV5B))
        {
            self.extract(CcPayloadType::ReplayTv, b_top_field_first, src);
        } else if (src.starts_with(&SCTE20) || src.starts_with(&SCTE20_OLD)) && src.len() > 2 {
            self.extract(CcPayloadType::Scte20, b_top_field_first, src);
        } else if src[0] == 0x03 && (src[1] as usize) == src.len() - 2 {
            // DIRECTV
            self.extract(CcPayloadType::Ga94, b_top_field_first, &src[2..]);
        } else if src[0] == 0x96 && src[1] == 0x69 {
            // CDP
            self.extract(CcPayloadType::Cdp, b_top_field_first, src);
        }
    }
}

/// Minimal MSB-first bitstream reader for SCTE-20 closed caption parsing.
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn read_bits(&mut self, count: usize) -> u32 {
        let mut val = 0u32;
        for _ in 0..count {
            val <<= 1;
            let byte_idx = self.bit_pos / 8;
            let bit_idx = 7 - (self.bit_pos % 8);
            if byte_idx < self.data.len() {
                val |= ((self.data[byte_idx] >> bit_idx) & 1) as u32;
            }
            self.bit_pos += 1;
        }
        val
    }

    fn skip_bits(&mut self, count: usize) {
        self.bit_pos += count;
    }
}

// ============================================================================
// Block bytestream & Annex-B startcode helper (`vlc_block_helper.h`, `packetizer_helper.h`)
// ============================================================================

/// Annex-B startcode search helper (`startcode_FindAnnexB`).
/// Returns the index of the first `0x00 0x00 0x01` sequence in `data`, if present.
pub fn startcode_find_annex_b(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == MP2V_STARTCODE)
}

#[derive(Debug, Default)]
struct BlockBytestream {
    chunks: VecDeque<VlcFrame>,
    offset: usize,
    total: usize,
}

impl BlockBytestream {
    fn new() -> Self {
        Self::default()
    }

    fn empty(&mut self) {
        self.chunks.clear();
        self.offset = 0;
        self.total = 0;
    }

    fn is_empty(&self) -> bool {
        self.chunks.is_empty()
    }

    fn remaining(&self) -> usize {
        self.total.saturating_sub(self.offset)
    }

    fn push(&mut self, frame: VlcFrame) {
        self.total += frame.data.len();
        self.chunks.push_back(frame);
    }

    fn flush(&mut self) {
        while let Some(front) = self.chunks.front() {
            if self.offset >= front.data.len() {
                let len = front.data.len();
                self.offset -= len;
                self.total -= len;
                self.chunks.pop_front();
            } else {
                break;
            }
        }
    }

    fn skip_bytes(&mut self, mut count: usize) {
        while count > 0 {
            let Some(front) = self.chunks.front() else {
                break;
            };
            let avail = front.data.len().saturating_sub(self.offset);
            if count < avail {
                self.offset += count;
                break;
            }
            count -= avail;
            let len = front.data.len();
            self.total -= len;
            self.offset = 0;
            self.chunks.pop_front();
        }
    }

    fn get_bytes(&mut self, count: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(count);
        let mut rem = count;
        let mut ci = 0;
        let mut off = self.offset;

        while rem > 0 && ci < self.chunks.len() {
            let data = &self.chunks[ci].data;
            let avail = data.len().saturating_sub(off);
            let take = rem.min(avail);
            out.extend_from_slice(&data[off..off + take]);
            rem -= take;
            off += take;
            if off >= data.len() {
                ci += 1;
                off = 0;
            }
        }

        // Advance cursor without flushing the front chunk immediately so caller
        // can clear timestamps on the originating front chunk if needed.
        let mut advance = count;
        while advance > 0 && !self.chunks.is_empty() {
            if self.chunks.len() == 1 {
                let avail = self.chunks[0].data.len().saturating_sub(self.offset);
                let step = advance.min(avail);
                self.offset += step;
                break;
            }
            let avail = self.chunks[0].data.len().saturating_sub(self.offset);
            if advance < avail {
                self.offset += advance;
                break;
            }
            advance -= avail;
            let len = self.chunks[0].data.len();
            self.total -= len;
            self.offset = 0;
            self.chunks.pop_front();
        }

        out
    }

    fn find_annexb_startcode_from(&self, start_offset: usize) -> Option<usize> {
        let mut ci = 0usize;
        let mut bi = self.offset;
        let mut skip = start_offset;

        while ci < self.chunks.len() {
            let avail = self.chunks[ci].data.len().saturating_sub(bi);
            if skip < avail {
                bi += skip;
                skip = 0;
                break;
            }
            skip -= avail;
            ci += 1;
            bi = 0;
        }
        if skip > 0 || ci >= self.chunks.len() {
            return None;
        }

        let mut logical_pos = start_offset;
        let mut zeros: u8 = 0;
        while ci < self.chunks.len() {
            let slice = &self.chunks[ci].data[bi..];
            for (idx, &b) in slice.iter().enumerate() {
                if b == 0 {
                    zeros = zeros.saturating_add(1).min(2);
                } else if b == 1 && zeros == 2 {
                    return Some(logical_pos + idx - 2);
                } else {
                    zeros = 0;
                }
            }
            logical_pos += slice.len();
            ci += 1;
            bi = 0;
        }
        None
    }

    fn pop_tail(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.chunks.is_empty() {
            return None;
        }
        if self.chunks.len() == 1 {
            let mut frame = self.chunks.pop_front()?;
            if self.offset > 0 {
                frame.data.drain(..self.offset);
            }
            self.offset = 0;
            self.total = 0;
            return Some(frame);
        }
        let popped = self.chunks.pop_back()?;
        self.total -= popped.data.len();
        Some(popped)
    }
}

// ============================================================================
// MPEG-1/2 Video Packetizer (`decoder_sys_t` and callbacks in `mpegvideo.c`)
// ============================================================================

/// MPEG-1/2 video packetizer state (`decoder_sys_t` + `packetizer_t` from `modules/packetizer/mpegvideo.c`).
#[derive(Debug)]
pub struct MpegVideoPacketizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,

    bytestream: BlockBytestream,
    b_synched: bool,

    /* Sequence header and extension */
    p_seq: Option<VlcFrame>,
    p_ext: Option<VlcFrame>,

    /* Current frame being built */
    p_frame: Vec<VlcFrame>,
    b_frame_slice: bool,
    i_pts: VlcTick,
    i_dts: VlcTick,

    dts: Date,
    prev_iframe_dts: Date,

    /* Sequence properties */
    i_h_size_value: u16,
    i_v_size_value: u16,
    i_aspect_ratio_info: u8,
    i_frame_rate_value: u8,
    i_bitratelower18: u32,

    /* Extended Sequence properties (MPEG2) */
    i_h_size_ext: u8,
    i_v_size_ext: u8,
    i_bitrateupper12: u16,
    b_seq_progressive: bool,
    b_low_delay: bool,
    i_frame_rate_ext_n: u8,
    i_frame_rate_ext_d: u8,

    /* Picture properties */
    i_temporal_ref: i32,
    i_prev_temporal_ref: i32,
    i_picture_type: i32,
    i_picture_structure: i32,
    i_top_field_first: i32,
    i_repeat_first_field: i32,
    i_progressive_frame: i32,

    i_last_ref_pts: VlcTick,
    i_last_frame_pts: VlcTick,
    i_last_frame_refid: u16,
    b_second_field: bool,

    /* Number of pictures since last sequence header */
    i_seq_old: u32,

    /* Sync behaviour */
    b_sync_on_intra_frame: bool,
    b_waiting_iframe: bool,
    i_next_block_flags: u32,

    /* Closed captions */
    b_cc_reset: bool,
    i_cc_flags: u32,
    i_cc_pts: VlcTick,
    i_cc_dts: VlcTick,
    cc: CcData,
}

impl MpegVideoPacketizer {
    /// Opens and initializes the MPEG-1/2 video packetizer (`Open`).
    pub fn open(fmt_in: EsFormat, sync_on_intra_frame: bool) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MPGV && fmt_in.codec != VLC_CODEC_MP2V {
            return Err(VlcError::Generic(format!(
                "unsupported codec {:?} for mpegvideo packetizer",
                fmt_in.codec
            )));
        }

        let mut fmt_out = EsFormat::new_video(VLC_CODEC_MPGV);
        fmt_out.original_fourcc = fmt_in.original_fourcc;

        let (num, den) = if fmt_in.video.frame_rate != 0
            && fmt_in.video.frame_rate_base != 0
            && fmt_in.video.frame_rate.checked_mul(2).is_some()
        {
            (fmt_in.video.frame_rate, fmt_in.video.frame_rate_base)
        } else {
            (30000, 1001)
        };

        let mut dts = Date::default();
        let mut prev_iframe_dts = Date::default();
        dts.init(2 * num, den); // fields / den
        prev_iframe_dts.init(2 * num, den);

        Ok(Self {
            fmt_in,
            fmt_out,
            bytestream: BlockBytestream::new(),
            b_synched: false,
            p_seq: None,
            p_ext: None,
            p_frame: Vec::new(),
            b_frame_slice: false,
            i_pts: VLC_TICK_INVALID,
            i_dts: VLC_TICK_INVALID,
            dts,
            prev_iframe_dts,
            i_h_size_value: 0,
            i_v_size_value: 0,
            i_aspect_ratio_info: 0,
            i_frame_rate_value: 0,
            i_bitratelower18: 0,
            i_h_size_ext: 0,
            i_v_size_ext: 0,
            i_bitrateupper12: 0,
            b_seq_progressive: true,
            b_low_delay: false,
            i_frame_rate_ext_n: 0,
            i_frame_rate_ext_d: 0,
            i_temporal_ref: 0,
            i_prev_temporal_ref: 2048,
            i_picture_type: 0,
            i_picture_structure: 0x03, // frame
            i_top_field_first: 0,
            i_repeat_first_field: 0,
            i_progressive_frame: 0,
            i_last_ref_pts: VLC_TICK_INVALID,
            i_last_frame_pts: VLC_TICK_INVALID,
            i_last_frame_refid: 0,
            b_second_field: false,
            i_seq_old: 0,
            b_sync_on_intra_frame: sync_on_intra_frame,
            b_waiting_iframe: sync_on_intra_frame,
            i_next_block_flags: 0,
            b_cc_reset: false,
            i_cc_flags: 0,
            i_cc_pts: 0,
            i_cc_dts: 0,
            cc: CcData::new(),
        })
    }

    /// Flushes the packetizer (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.b_synched = false;
        self.bytestream.empty();
        self.packetize_reset(true);
    }

    /// Extracts queued closed captions (`GetCc`).
    pub fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        if !self.cc.b_reorder && self.cc.data.is_empty() {
            return None;
        }

        let ts = if self.cc.b_reorder {
            self.i_cc_pts
        } else {
            self.i_cc_dts
        };
        let mut frame = VlcFrame::new(self.cc.data.clone());
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.i_cc_flags & BLOCK_FLAG_TYPE_MASK;

        let desc = DecoderCcDesc {
            i_608_channels: self.cc.i_608channels,
            i_708_channels: self.cc.i_708channels,
            i_reorder_depth: if self.cc.b_reorder { 0 } else { -1 },
        };

        self.cc.flush();
        Some((frame, desc))
    }

    /// Packetizes input stream chunks matching VLC's `Packetize(p_dec, pp_block)` contract.
    ///
    /// Pass `Some(&mut Some(frame))` to feed a frame (which may leave leftover trailing bytes
    /// back in the slot when an output frame is produced), or `None` to drain buffered frames.
    pub fn packetize(&mut self, pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let is_drain = pp_block.is_none();
        let out = self.packetize_block(pp_block);
        if out.is_some() {
            return out;
        }

        // Handle caller drain (`pp_block == NULL && pf_drain`)
        if is_drain {
            if let Some(mut drained) = self.packetize_drain() {
                if self.packetize_validate(&mut drained).is_ok() {
                    return Some(drained);
                }
            }
        }
        None
    }

    /// Convenience wrapper that feeds `frame` (or drains if `None`) and collects all produced frames.
    pub fn packetize_all(&mut self, mut frame: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        if frame.is_some() {
            while frame.is_some() {
                if let Some(pic) = self.packetize(Some(&mut frame)) {
                    out.push(pic);
                }
            }
        } else {
            while let Some(pic) = self.packetize(None) {
                out.push(pic);
            }
        }
        out
    }

    fn packetize_block(&mut self, mut pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let has_input = pp_block.as_ref().is_some_and(|slot| slot.is_some());
        if !has_input && self.bytestream.is_empty() {
            return None;
        }

        let discont_or_corrupt = pp_block
            .as_ref()
            .and_then(|slot| slot.as_ref())
            .is_some_and(|blk| {
                (blk.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0
            });

        if discont_or_corrupt {
            if let Some(drained) = self.packetize_block(None) {
                return Some(drained);
            }
            self.b_synched = false;
            self.bytestream.empty();
            self.packetize_reset(false);
        }

        let is_draining = pp_block.is_none();
        if let Some(slot) = pp_block.as_mut() {
            if let Some(block) = slot.take() {
                self.bytestream.push(block);
            }
        }

        loop {
            if !self.b_synched {
                let Some(start_offset) = self.bytestream.find_annexb_startcode_from(0) else {
                    return None;
                };
                self.b_synched = true;
                if start_offset > 0 {
                    self.bytestream.skip_bytes(start_offset);
                    self.bytestream.flush();
                }
            }

            let block_size = match self.bytestream.find_annexb_startcode_from(MP2V_STARTCODE.len())
            {
                Some(sz) => sz,
                None => {
                    if !is_draining || self.bytestream.is_empty() {
                        return None;
                    }
                    let rem = self.bytestream.remaining();
                    if rem == 0 {
                        return None;
                    }
                    let front_au_end = self
                        .bytestream
                        .chunks
                        .front()
                        .is_some_and(|f| (f.flags & BLOCK_FLAG_AU_END) != 0);
                    if rem <= MP2V_STARTCODE.len() && !front_au_end {
                        self.bytestream.skip_bytes(rem);
                        return None;
                    }
                    rem
                }
            };

            self.bytestream.flush();
            self.b_synched = false;

            const AU_MIN_SIZE: usize = 4;
            if block_size < AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                return None;
            }

            let (front_pts, front_dts, front_flags, front_avail) = match self.bytestream.chunks.front()
            {
                Some(f) => (
                    f.pts,
                    f.dts,
                    f.flags,
                    f.data.len().saturating_sub(self.bytestream.offset),
                ),
                None => return None,
            };

            let data = self.bytestream.get_bytes(block_size);
            let mut frag = VlcFrame::new(data);
            frag.pts = front_pts;
            frag.dts = front_dts;
            if (front_flags & BLOCK_FLAG_AU_END) != 0 && front_avail == block_size {
                frag.flags |= BLOCK_FLAG_AU_END;
            }

            let (parsed, b_used_ts) = self.packetize_parse(frag);
            if b_used_ts && block_size < front_avail {
                if let Some(front) = self.bytestream.chunks.front_mut() {
                    front.dts = VLC_TICK_INVALID;
                    front.pts = VLC_TICK_INVALID;
                }
            }
            self.bytestream.flush();

            let Some(mut pic) = parsed else {
                continue;
            };
            if self.packetize_validate(&mut pic).is_err() {
                continue;
            }

            if let Some(slot) = pp_block {
                *slot = self.bytestream.pop_tail();
            }
            return Some(pic);
        }
    }

    fn process_sequence_parameters(&mut self) {
        let fmt = &mut self.fmt_out.video;

        /* Picture size */
        fmt.visible_width =
            (self.i_h_size_value as u32) + ((self.i_h_size_ext as u32) << 14);
        fmt.width = (fmt.visible_width + 0x0F) & !0x0F;
        fmt.visible_height =
            (self.i_v_size_value as u32) + ((self.i_v_size_ext as u32) << 14);
        if self.b_seq_progressive {
            fmt.height = (fmt.visible_height + 0x0F) & !0x0F;
        } else {
            fmt.height = (fmt.visible_height + 0x1F) & !0x1F;
        }

        /* Bitrate */
        if self.fmt_out.bitrate == 0 {
            self.fmt_out.bitrate = (((self.i_bitrateupper12 as u32) << 18)
                | self.i_bitratelower18)
                .wrapping_mul(400);
        }

        /* Frame Rate (only if not specified by container) */
        if self.fmt_in.video.frame_rate == 0 || self.fmt_in.video.frame_rate_base == 0 {
            let idx = (self.i_frame_rate_value & 0x0F) as usize;
            let (base_num, base_den) = CODE_TO_FRAME_RATE[idx];
            let mut num = base_num << 1;
            let mut den = base_den;

            if self.i_frame_rate_ext_n != 0 || self.i_frame_rate_ext_d != 0 {
                let (r_num, r_den, _) = vlc_ureduce(
                    (num as u64) * (1 + self.i_frame_rate_ext_n as u64),
                    (den as u64) * (1 + self.i_frame_rate_ext_d as u64),
                    CLOCK_FREQ as u64,
                );
                num = r_num;
                den = r_den;
            }

            if num != 0 && den != 0 {
                self.dts.change(num, den);
                self.prev_iframe_dts.change(num, den);
            }
        }

        fmt.frame_rate = self.dts.divider_num >> 1;
        fmt.frame_rate_base = self.dts.divider_den;
    }

    fn output_frame(&mut self) -> Option<VlcFrame> {
        if self.p_frame.is_empty() {
            return None;
        }

        self.process_sequence_parameters();

        let total_len: usize = self.p_frame.iter().map(|b| b.data.len()).sum();
        let mut gathered = Vec::with_capacity(total_len);
        for blk in self.p_frame.drain(..) {
            gathered.extend_from_slice(&blk.data);
        }
        self.b_frame_slice = false;

        let mut pic = VlcFrame::new(gathered);

        let mut i_num_fields: u32 = if !self.b_seq_progressive && self.i_picture_structure != 0x03
        {
            1
        } else {
            2
        };

        if self.b_seq_progressive {
            if self.i_top_field_first == 0 && self.i_repeat_first_field == 1 {
                i_num_fields *= 2;
            } else if self.i_top_field_first == 1 && self.i_repeat_first_field == 1 {
                i_num_fields *= 3;
            }
        } else if self.i_picture_structure == 0x03
            && self.i_progressive_frame != 0
            && self.i_repeat_first_field != 0
        {
            i_num_fields += 1;
        }

        match self.i_picture_type {
            0x01 => pic.flags |= BLOCK_FLAG_TYPE_I,
            0x02 => pic.flags |= BLOCK_FLAG_TYPE_P,
            0x03 => pic.flags |= BLOCK_FLAG_TYPE_B,
            _ => {}
        }

        if !self.b_seq_progressive {
            if self.i_picture_structure < 0x03 {
                pic.flags |= BLOCK_FLAG_SINGLE_FIELD;
                pic.flags |= if self.i_picture_structure == 0x01 {
                    BLOCK_FLAG_TOP_FIELD_FIRST
                } else {
                    BLOCK_FLAG_BOTTOM_FIELD_FIRST
                };
            } else {
                pic.flags |= if self.i_top_field_first != 0 {
                    BLOCK_FLAG_TOP_FIELD_FIRST
                } else {
                    BLOCK_FLAG_BOTTOM_FIELD_FIRST
                };
            }
        }

        /* Special case for DVR-MS */
        if self.fmt_in.original_fourcc == VLC_FOURCC_DVR {
            let b_first_xmited = self.i_prev_temporal_ref != self.i_temporal_ref;

            if (pic.flags & BLOCK_FLAG_TYPE_I) != 0 && b_first_xmited {
                if self.prev_iframe_dts.get() == VLC_TICK_INVALID {
                    if self.i_dts != VLC_TICK_INVALID {
                        self.dts.set(self.i_dts);
                    } else if self.dts.get() == VLC_TICK_INVALID {
                        self.dts.set(VLC_TICK_0);
                    }
                }
                self.prev_iframe_dts = self.dts;
            }

            pic.dts = self.dts.get();

            let mut datepts = self.prev_iframe_dts;
            let poc_fields = (1 + self.i_temporal_ref).max(0) as u32 * 2;
            datepts.increment(poc_fields);

            if self.i_picture_structure != 0x03 {
                let not_tff = if self.i_top_field_first == 0 { 1 } else { 0 };
                if (self.i_picture_structure >> 1) != not_tff && b_first_xmited {
                    datepts.increment(2);
                }
            }

            pic.pts = datepts.get();

            if self.dts.get() != VLC_TICK_INVALID {
                self.dts.increment(i_num_fields);
                pic.length = self.dts.get() - pic.dts;
            }
            self.i_prev_temporal_ref = self.i_temporal_ref;
        } else {
            if self.b_low_delay || self.i_picture_type == 0x03 {
                if self.i_pts != VLC_TICK_INVALID {
                    self.dts.set(self.i_pts);
                }
                if self.i_dts != VLC_TICK_INVALID {
                    self.dts.set(self.i_dts);
                }
            } else {
                if self.i_last_ref_pts != VLC_TICK_INVALID && !self.b_second_field {
                    self.dts.set(self.i_last_ref_pts);
                }
                if self.i_dts != VLC_TICK_INVALID {
                    self.dts.set(self.i_dts);
                }
                if !self.b_second_field {
                    self.i_last_ref_pts = self.i_pts;
                }
            }

            pic.dts = self.dts.get();

            if self.i_pts != VLC_TICK_INVALID {
                pic.pts = self.i_pts;
            } else if self.i_picture_type == 0x03 {
                pic.pts = pic.dts;
            } else {
                pic.pts = VLC_TICK_INVALID;
            }

            if self.dts.get() != VLC_TICK_INVALID {
                self.dts.increment(i_num_fields);
                pic.length = self.dts.get() - pic.dts;
            }
        }

        if self.i_picture_structure != 0x03 {
            self.b_second_field = !self.b_second_field;
        } else {
            self.b_second_field = false;
        }

        /* CC */
        self.b_cc_reset = true;
        self.i_cc_pts = pic.pts;
        self.i_cc_dts = pic.dts;
        self.i_cc_flags = pic.flags & BLOCK_FLAG_TYPE_MASK;

        Some(pic)
    }

    fn packetize_reset(&mut self, _b_flush: bool) {
        self.i_next_block_flags = BLOCK_FLAG_DISCONTINUITY;
        self.p_frame.clear();
        self.b_frame_slice = false;
        self.dts.set(VLC_TICK_INVALID);
        self.prev_iframe_dts.set(VLC_TICK_INVALID);
        self.i_dts = VLC_TICK_INVALID;
        self.i_pts = VLC_TICK_INVALID;
        self.i_last_ref_pts = VLC_TICK_INVALID;
        self.b_waiting_iframe = self.b_sync_on_intra_frame;
        self.i_prev_temporal_ref = 2048;
    }

    fn packetize_parse(&mut self, frag: VlcFrame) -> (Option<VlcFrame>, bool) {
        let mut ts_used = frag.data.get(3).copied() == Some(PICTURE_STARTCODE);
        let parsed = self.parse_mpeg_block(frag);
        if let Some(mut block) = parsed {
            block.flags |= self.i_next_block_flags;
            self.i_next_block_flags = 0;
            (Some(block), ts_used)
        } else {
            ts_used = false;
            (None, ts_used)
        }
    }

    fn packetize_drain(&mut self) -> Option<VlcFrame> {
        if self.b_waiting_iframe || !self.b_frame_slice {
            return None;
        }
        let mut out = self.output_frame()?;
        out.flags |= self.i_next_block_flags;
        self.i_next_block_flags = 0;
        Some(out)
    }

    fn packetize_validate(&mut self, au: &mut VlcFrame) -> VlcResult<()> {
        if self.b_waiting_iframe {
            if (au.flags & BLOCK_FLAG_TYPE_I) == 0 {
                return Err(VlcError::Generic("waiting on intra frame".to_string()));
            }
            self.b_waiting_iframe = false;
        }

        if self.i_dts == VLC_TICK_INVALID
            && self.i_pts == VLC_TICK_INVALID
            && self.dts.get() == VLC_TICK_INVALID
        {
            return Err(VlcError::Generic("need a starting pts/dts".to_string()));
        }

        if au.dts == VLC_TICK_INVALID {
            au.dts = au.pts;
        }

        Ok(())
    }

    /// Re-assembles Annex-B MPEG-1/2 fragments into complete picture frames (`ParseMPEGBlock`).
    pub fn parse_mpeg_block(&mut self, frag: VlcFrame) -> Option<VlcFrame> {
        let startcode = frag.data[3];
        let mut p_pic: Option<VlcFrame> = None;
        let mut frag_opt: Option<VlcFrame> = Some(frag);

        /* Check if previous picture is finished */
        if self.b_frame_slice
            && (startcode == PICTURE_STARTCODE || startcode > SLICE_STARTCODE_LAST)
            && self.p_seq.is_none()
        {
            self.p_frame.clear();
            self.b_frame_slice = false;
        } else if self.b_frame_slice
            && (startcode == PICTURE_STARTCODE || startcode > SLICE_STARTCODE_LAST)
        {
            let b_eos = startcode == SEQUENCE_END_STARTCODE;
            if b_eos {
                if let Some(f) = frag_opt.take() {
                    self.p_frame.push(f);
                }
            }

            p_pic = self.output_frame();

            if let Some(ref mut pic) = p_pic {
                if b_eos {
                    pic.flags |= BLOCK_FLAG_END_OF_SEQUENCE;
                }
            }
        }

        if p_pic.is_none() && self.b_cc_reset {
            self.b_cc_reset = false;
            self.cc.flush();
        }

        let Some(mut frag) = frag_opt else {
            return p_pic;
        };

        /* Check info of current fragment */
        if startcode == GROUP_STARTCODE {
            let denom = self.dts.divider_den.saturating_mul(2);
            let i_fps = if denom != 0 {
                self.dts.divider_num / denom
            } else {
                0
            };
            if self.p_seq.is_some() && self.i_seq_old > i_fps {
                if let Some(ref seq) = self.p_seq {
                    self.p_frame.push(seq.clone());
                }
                if let Some(ref ext) = self.p_ext {
                    self.p_frame.push(ext.clone());
                }
                self.i_seq_old = 0;
            }
        } else if startcode == SEQUENCE_HEADER_STARTCODE && frag.data.len() >= 11 {
            self.p_seq = Some(frag.clone());
            self.i_seq_old = 0;
            self.p_ext = None;

            self.i_h_size_value =
                ((frag.data[4] as u16) << 4) | ((frag.data[5] >> 4) as u16);
            self.i_v_size_value =
                (((frag.data[5] & 0x0f) as u16) << 8) | (frag.data[6] as u16);
            self.i_aspect_ratio_info = frag.data[7] >> 4;
            self.i_frame_rate_value = frag.data[7] & 0x0f;

            self.i_bitratelower18 = ((frag.data[8] as u32) << 12)
                | ((frag.data[9] as u32) << 4)
                | ((frag.data[10] & 0x0F) as u32);
        } else if startcode == EXTENSION_STARTCODE && frag.data.len() > 4 {
            let extid = ExtensionStartCodeIdentifier::from_u8(frag.data[4] >> 4);
            match extid {
                Some(ExtensionStartCodeIdentifier::SequenceExtension) => {
                    self.p_ext = Some(frag.clone());

                    if frag.data.len() >= 10 {
                        if self.fmt_out.profile == -1 {
                            let profilelevel =
                                (((frag.data[4] as u16) << 4) | ((frag.data[5] >> 4) as u16))
                                    & 0xFF;
                            let (i_profile, i_level) = match profilelevel {
                                0x82 => (PROFILE_MPEG2_422, LEVEL_MPEG2_HIGH),
                                0x85 => (PROFILE_MPEG2_422, LEVEL_MPEG2_MAIN),
                                0x8A => (PROFILE_MPEG2_MULTIVIEW, LEVEL_MPEG2_HIGH),
                                0x8B => (PROFILE_MPEG2_MULTIVIEW, LEVEL_MPEG2_HIGH_1440),
                                0x8D => (PROFILE_MPEG2_MULTIVIEW, LEVEL_MPEG2_MAIN),
                                0x8E => (PROFILE_MPEG2_MULTIVIEW, LEVEL_MPEG2_LOW),
                                _ => {
                                    if (profilelevel & 0x80) == 0 {
                                        (
                                            ((profilelevel >> 4) & 0x07) as i32,
                                            (profilelevel & 0x0F) as i32,
                                        )
                                    } else {
                                        (-1, -1)
                                    }
                                }
                            };
                            self.fmt_out.profile = i_profile;
                            self.fmt_out.level = i_level;
                        }

                        self.b_seq_progressive = (frag.data[5] & 0x08) != 0;
                        self.i_h_size_ext = ((frag.data[5] & 0x01) << 1) | (frag.data[6] >> 7);
                        self.i_v_size_ext = (frag.data[6] >> 5) & 0x03;
                        self.i_bitrateupper12 =
                            (((frag.data[6] & 0x1F) as u16) << 8) | ((frag.data[7] >> 1) as u16);
                        self.b_low_delay = (frag.data[9] & 0x80) != 0;
                        self.i_frame_rate_ext_n = (frag.data[9] >> 5) & 0x03;
                        self.i_frame_rate_ext_d = frag.data[9] & 0x1F;
                    }
                }
                Some(ExtensionStartCodeIdentifier::PictureCodingExtension)
                    if frag.data.len() > 8 =>
                {
                    self.i_picture_structure = (frag.data[6] & 0x03) as i32;
                    self.i_top_field_first = (frag.data[7] >> 7) as i32;
                    self.i_repeat_first_field = ((frag.data[7] >> 1) & 0x01) as i32;
                    self.i_progressive_frame = (frag.data[8] >> 7) as i32;
                }
                Some(ExtensionStartCodeIdentifier::SequenceDisplayExtension)
                    if frag.data.len() > 8 =>
                {
                    let contains_color_description = (frag.data[4] & 0x01) != 0;
                    if contains_color_description && frag.data.len() > 11 {
                        let colour = H26xColourDescription {
                            colour_primaries: frag.data[5],
                            transfer_characteristics: frag.data[6],
                            matrix_coeffs: frag.data[7],
                            full_range_flag: 0,
                        };
                        let (primaries, transfer, space, _range) = h26x_get_colorimetry(&colour);
                        self.fmt_out.video.primaries = primaries;
                        self.fmt_out.video.transfer = transfer;
                        self.fmt_out.video.space = space;
                    }
                }
                _ => {}
            }
        } else if startcode == USER_DATA_STARTCODE && frag.data.len() > 8 {
            if &frag.data[4..8] == b"JP3D"
                && frag.data.len() > 11
                && frag.data[8] == 0x03
                && self.fmt_in.video.multiview_mode == VideoMultiviewMode::TwoD
            {
                self.fmt_out.video.multiview_mode = match frag.data[9] & 0x7F {
                    0x03 => VideoMultiviewMode::StereoSbs,
                    0x04 => VideoMultiviewMode::StereoTb,
                    _ => VideoMultiviewMode::TwoD,
                };
            } else {
                self.cc
                    .probe_and_extract(self.i_top_field_first != 0, &frag.data[4..]);
            }
        } else if startcode == PICTURE_STARTCODE {
            self.i_seq_old += 1;

            if frag.data.len() >= 6 {
                self.i_temporal_ref =
                    (((frag.data[4] as i32) << 2) | ((frag.data[5] >> 6) as i32)) as i32;
                self.i_picture_type = ((frag.data[5] >> 3) & 0x03) as i32;
            }

            if frag.dts != VLC_TICK_INVALID && frag.dts <= self.i_dts {
                let mut next = self.dts;
                next.set(frag.dts);
                if next.increment(4) >= self.i_dts {
                    frag.dts = VLC_TICK_INVALID;
                    frag.pts = VLC_TICK_INVALID;
                }
            }

            self.i_dts = frag.dts;
            self.i_pts = frag.pts;
        } else if MpegStartcode::is_slice(startcode) {
            self.b_frame_slice = true;
        }

        self.p_frame.push(frag);

        p_pic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_seq_header_720x480_2997() -> Vec<u8> {
        // 00 00 01 B3: width=720 (0x2D0), height=480 (0x1E0), aspect=2 (4:3), fps_code=4 (30000/1001)
        vec![
            0x00, 0x00, 0x01, SEQUENCE_HEADER_STARTCODE,
            0x2D, // h_size_value[11:4] = 0x2D
            0x01, // h_size_value[3:0] = 0, v_size_value[11:8] = 1
            0xE0, // v_size_value[7:0] = 0xE0 -> 0x1E0 = 480
            0x24, // aspect=2, frame_rate_code=4 (30000/1001)
            0x00, 0x10, 0x00, 0x00,
        ]
    }

    fn build_seq_ext_main_progressive() -> Vec<u8> {
        // 00 00 01 B5, extid=1, profile=4 (Main), level=8 (Main) => profilelevel = 0x48
        // byte 4: (1 << 4) | (0x48 >> 4) = 0x14
        // byte 5: ((0x48 & 0x0F) << 4) | 0x08 (progressive=1) = 0x88
        vec![
            0x00, 0x00, 0x01, EXTENSION_STARTCODE,
            0x14, 0x88, 0x00, 0x00, 0x00, 0x00,
        ]
    }

    fn build_picture(temporal_ref: u16, pic_type: u8) -> Vec<u8> {
        let b4 = (temporal_ref >> 2) as u8;
        let b5 = (((temporal_ref & 0x03) as u8) << 6) | ((pic_type & 0x07) << 3);
        vec![
            0x00, 0x00, 0x01, PICTURE_STARTCODE,
            b4, b5, 0x00, 0x00,
            0x00, 0x00, 0x01, SLICE_STARTCODE_FIRST,
            0xAA, 0xBB,
        ]
    }

    #[test]
    fn open_validates_codec_and_date_math() {
        assert!(MpegVideoPacketizer::open(EsFormat::new_video(VlcFourcc::from_bytes(*b"h264")), false).is_err());

        let fmt_in = EsFormat::new_video(VLC_CODEC_MP2V);
        let pkt = MpegVideoPacketizer::open(fmt_in, true).expect("open mp2v");
        assert_eq!(pkt.fmt_out.codec, VLC_CODEC_MPGV);
        assert!(pkt.b_sync_on_intra_frame);
        assert!(pkt.b_waiting_iframe);

        let (num, den, exact) = vlc_ureduce(60000, 1001, CLOCK_FREQ as u64);
        assert!(exact);
        assert_eq!((num, den), (60000, 1001));
    }

    #[test]
    fn packetizes_sequence_header_and_i_p_frames_with_eos_drain() {
        let mut pkt = MpegVideoPacketizer::open(EsFormat::new_video(VLC_CODEC_MPGV), true)
            .expect("open mpgv");

        let mut part1 = Vec::new();
        // Leading P-frame before intra frame should be skipped when sync_on_intra_frame=true
        part1.extend_from_slice(&build_seq_header_720x480_2997());
        part1.extend_from_slice(&build_seq_ext_main_progressive());
        part1.extend_from_slice(&build_picture(0, 2)); // P-frame
        let mut frame1 = VlcFrame::new(part1);
        frame1.pts = vlc_tick_from_ms(900);
        frame1.dts = vlc_tick_from_ms(900);

        let mut part2 = Vec::new();
        part2.extend_from_slice(&build_picture(1, 1)); // I-frame
        part2.extend_from_slice(&build_picture(2, 3)); // B-frame
        part2.extend_from_slice(&[0x00, 0x00, 0x01, SEQUENCE_END_STARTCODE, 0x00]);
        let mut frame2 = VlcFrame::new(part2);
        frame2.pts = vlc_tick_from_ms(1000);
        frame2.dts = vlc_tick_from_ms(1000);

        let mut out = pkt.packetize_all(Some(frame1));
        out.extend(pkt.packetize_all(Some(frame2)));
        out.extend(pkt.packetize_all(None));

        // P-frame discarded due to sync-on-iframe; I-frame and B-frame emitted
        assert_eq!(out.len(), 2);
        assert_ne!(out[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert_ne!(out[1].flags & BLOCK_FLAG_TYPE_B, 0);
        assert_ne!(out[1].flags & BLOCK_FLAG_END_OF_SEQUENCE, 0);

        assert_eq!(pkt.fmt_out.video.visible_width, 720);
        assert_eq!(pkt.fmt_out.video.visible_height, 480);
        assert_eq!(pkt.fmt_out.video.width, 720);
        assert_eq!(pkt.fmt_out.video.height, 480);
        assert_eq!(pkt.fmt_out.profile, PROFILE_MPEG2_MAIN);
        assert_eq!(pkt.fmt_out.level, LEVEL_MPEG2_MAIN);
        assert_eq!(pkt.fmt_out.video.frame_rate, 30000);
        assert_eq!(pkt.fmt_out.video.frame_rate_base, 1001);
    }

    #[test]
    fn extracts_ga94_closed_captions_and_jp3d_multiview() {
        let mut pkt = MpegVideoPacketizer::open(EsFormat::new_video(VLC_CODEC_MPGV), false)
            .expect("open mpgv");

        let mut stream = Vec::new();
        stream.extend_from_slice(&build_seq_header_720x480_2997());
        // JP3D Stereo SBS user data
        stream.extend_from_slice(&[
            0x00, 0x00, 0x01, USER_DATA_STARTCODE,
            b'J', b'P', b'3', b'D', 0x03, 0x03, 0x00, 0x00,
        ]);
        // GA94 user data with 1 CC triplet (field 1)
        stream.extend_from_slice(&[
            0x00, 0x00, 0x01, USER_DATA_STARTCODE,
            0x47, 0x41, 0x39, 0x34, 0x03, // GA94 + 0x03
            0x41, // process_cc_data_flag=1, cc_count=1
            0xFF, // reserved
            0xFC, 0x14, 0x20, // field 0 (608 ch1/ch2), data=0x14, 0x20
            0xFF, // marker
        ]);
        stream.extend_from_slice(&build_picture(0, 1));

        let mut frame = VlcFrame::new(stream);
        frame.pts = vlc_tick_from_ms(500);
        frame.dts = vlc_tick_from_ms(500);

        let mut out = pkt.packetize_all(Some(frame));
        out.extend(pkt.packetize_all(None));
        assert_eq!(out.len(), 1);
        assert_eq!(pkt.fmt_out.video.multiview_mode, VideoMultiviewMode::StereoSbs);

        let (cc_frame, cc_desc) = pkt.get_cc().expect("expected cc packet");
        assert_eq!(cc_frame.data, vec![0xFC, 0x14, 0x20]);
        assert_eq!(cc_desc.i_608_channels, 0x03);
        assert_eq!(cc_desc.i_reorder_depth, 0);
        // GA94 sets b_reorder = true and cc_Flush preserves b_reorder while clearing data,
        // so subsequent GetCc returns an empty reorder placeholder frame per upstream mpegvideo.c.
        let (empty_cc, _) = pkt.get_cc().expect("reordered GetCc emits empty frame");
        assert!(empty_cc.data.is_empty());
    }

    #[test]
    fn sequence_display_extension_and_flush_reset() {
        let mut pkt = MpegVideoPacketizer::open(EsFormat::new_video(VLC_CODEC_MP2V), false)
            .expect("open mp2v");

        let mut stream = Vec::new();
        stream.extend_from_slice(&build_seq_header_720x480_2997());
        // Sequence Display Extension (extid=2, color_description=1 -> byte4=0x21)
        // primaries=1 (BT.709), transfer=1 (BT.709), matrix=1 (BT.709)
        stream.extend_from_slice(&[
            0x00, 0x00, 0x01, EXTENSION_STARTCODE,
            0x21, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00,
        ]);
        stream.extend_from_slice(&build_picture(0, 1));

        let mut frame = VlcFrame::new(stream);
        frame.pts = vlc_tick_from_ms(200);
        frame.dts = vlc_tick_from_ms(200);

        let mut out = pkt.packetize_all(Some(frame));
        out.extend(pkt.packetize_all(None));
        assert_eq!(out.len(), 1);
        assert_eq!(pkt.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pkt.fmt_out.video.transfer, VideoTransferFunc::Bt709);
        assert_eq!(pkt.fmt_out.video.space, VideoColorSpace::Bt709);

        pkt.flush();
        assert_eq!(pkt.i_next_block_flags, BLOCK_FLAG_DISCONTINUITY);
        assert!(pkt.packetize_all(None).is_empty());
    }
}
