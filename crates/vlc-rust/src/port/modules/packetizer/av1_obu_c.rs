//! Pure-Rust port of `videolan/vlc` `modules/packetizer/av1_obu.c` (AV1 OBU parser).
//!
//! Upstream source: `modules/packetizer/av1_obu.c` (with associated inline definitions
//! from `modules/packetizer/av1.h`, `modules/packetizer/av1_obu.h`, and
//! `modules/packetizer/iso_color_tables.h`).
//!
//! Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.

#![allow(dead_code)]

use crate::prelude::*;

pub const SELECT_SCREEN_CONTENT_TOOLS: u8 = 2;
pub const SELECT_INTEGER_MV: u8 = 2;
pub const AV1_OPERATING_POINTS_COUNT: usize = 32;

// VLC FourCC constants from `include/vlc_fourcc.h`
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

/// AV1 profile (`enum av1_profile_e` from `av1.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Av1Profile {
    #[default]
    Main = 0,
    High = 1,
    Professional = 2,
}

/// AV1 OBU type (`enum av1_obu_type_e` from `av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Av1ObuType {
    #[default]
    Reserved0 = 0,
    SequenceHeader = 1,
    TemporalDelimiter = 2,
    FrameHeader = 3,
    TileGroup = 4,
    Metadata = 5,
    Frame = 6,
    RedundantFrameHeader = 7,
    TileList = 8,
    Reserved9 = 9,
    Reserved10 = 10,
    Reserved11 = 11,
    Reserved12 = 12,
    Reserved13 = 13,
    Reserved14 = 14,
    Padding = 15,
}

impl Av1ObuType {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x0F {
            0 => Self::Reserved0,
            1 => Self::SequenceHeader,
            2 => Self::TemporalDelimiter,
            3 => Self::FrameHeader,
            4 => Self::TileGroup,
            5 => Self::Metadata,
            6 => Self::Frame,
            7 => Self::RedundantFrameHeader,
            8 => Self::TileList,
            9 => Self::Reserved9,
            10 => Self::Reserved10,
            11 => Self::Reserved11,
            12 => Self::Reserved12,
            13 => Self::Reserved13,
            14 => Self::Reserved14,
            _ => Self::Padding,
        }
    }
}

/// AV1 OBU metadata type (`enum av1_obu_metadata_type_e` from `av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum Av1ObuMetadataType {
    #[default]
    Reserved = 0,
    HdrCll = 1,
    HdrMdcv = 2,
    Scalability = 3,
    ItutT35 = 4,
    Timecode = 5,
    UserPrivate(u32),
    ReservedExtended(u32),
}

impl Av1ObuMetadataType {
    pub const fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::Reserved,
            1 => Self::HdrCll,
            2 => Self::HdrMdcv,
            3 => Self::Scalability,
            4 => Self::ItutT35,
            5 => Self::Timecode,
            6..=31 => Self::UserPrivate(v),
            _ => Self::ReservedExtended(v),
        }
    }

    pub const fn to_u32(self) -> u32 {
        match self {
            Self::Reserved => 0,
            Self::HdrCll => 1,
            Self::HdrMdcv => 2,
            Self::Scalability => 3,
            Self::ItutT35 => 4,
            Self::Timecode => 5,
            Self::UserPrivate(v) | Self::ReservedExtended(v) => v,
        }
    }
}

/// AV1 frame type (`enum av1_frame_type_e` from `av1_obu.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum Av1FrameType {
    #[default]
    Key = 0,
    Inter = 1,
    IntraOnly = 2,
    Switch = 3,
}

impl Av1FrameType {
    pub const fn from_u8(v: u8) -> Self {
        match v & 0x03 {
            0 => Self::Key,
            1 => Self::Inter,
            2 => Self::IntraOnly,
            _ => Self::Switch,
        }
    }
}

/// Video color primaries (`video_color_primaries_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoColorPrimaries {
    #[default]
    Undef = 0,
    Bt601_525 = 1,
    Bt601_625 = 2,
    Bt709 = 3,
    Bt2020 = 4,
    DciP3 = 5,
    Fcc1953 = 6,
}

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMTPE_170: Self = Self::Bt601_525;
    pub const SMTPE_240: Self = Self::Bt601_525;
    pub const SMTPE_RP145: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer functions (`video_transfer_func_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoTransferFunc {
    #[default]
    Undef = 0,
    Linear = 1,
    Srgb = 2,
    Bt470Bg = 3,
    Bt470M = 4,
    Bt709 = 5,
    SmpteSt2084 = 6,
    Smpte240 = 7,
    Hlg = 8,
}

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt709;
    pub const SMPTE_274: Self = Self::Bt709;
    pub const SMPTE_293: Self = Self::Bt709;
    pub const SMPTE_296: Self = Self::Bt709;
    pub const ARIB_B67: Self = Self::Hlg;
}

/// Video color space (`video_color_space_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoColorSpace {
    #[default]
    Undef = 0,
    Bt601 = 1,
    Bt709 = 2,
    Bt2020 = 3,
}

impl VideoColorSpace {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601;
    pub const SMPTE_240: Self = Self::Bt601;
}

/// Video color range (`video_color_range_t` from `include/vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum VideoColorRange {
    #[default]
    Undef = 0,
    Full = 1,
    Limited = 2,
}

/// ISO/IEC 23001-8 color primaries mapping (`iso_23001_8_cp_to_vlc_primaries`).
pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMTPE_170,
        7 => VideoColorPrimaries::SMTPE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

/// ISO/IEC 23001-8 transfer characteristics mapping (`iso_23001_8_tc_to_vlc_xfer`).
pub fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        6 => VideoTransferFunc::Bt709,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        14 | 15 => VideoTransferFunc::BT2020,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

/// ISO/IEC 23001-8 matrix coefficients mapping (`iso_23001_8_mc_to_vlc_coeffs`).
pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Safe MSB-first bitstream reader mirroring `vlc_bits.h` `bs_t`.
struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    left: u8,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: 0,
            left: 0,
            error: false,
        }
    }

    fn refill(&mut self) -> bool {
        if self.left == 0 {
            if self.pos >= self.data.len() {
                return false;
            }
            self.left = 8;
        }
        true
    }

    fn advance_byte_if_empty(&mut self) {
        if self.left == 0 {
            self.pos += 1;
        }
    }

    fn read1(&mut self) -> u8 {
        if !self.refill() {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        let bit = (self.data[self.pos] >> self.left) & 0x01;
        self.advance_byte_if_empty();
        bit
    }

    fn skip(&mut self, mut count: usize) {
        while count > 0 {
            if !self.refill() {
                self.error = true;
                return;
            }
            if count > self.left as usize {
                count -= self.left as usize;
                self.left = 0;
                self.pos += 1;
                let bytes = count / 8;
                if bytes > 0 {
                    if self.pos.saturating_add(bytes) > self.data.len() {
                        self.pos = self.data.len();
                        self.error = true;
                        return;
                    }
                    self.pos += bytes;
                }
                count %= 8;
            } else {
                self.left -= count as u8;
                self.advance_byte_if_empty();
                count = 0;
            }
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut drop = 0u8;
        if count > 32 {
            drop = count - 32;
            count = 32;
        }
        let mut result = 0u32;
        while count > 0 {
            if !self.refill() {
                self.error = true;
                break;
            }
            if self.left > count {
                let mask = ((1u64 << count) - 1) as u32;
                let shr = self.left - count;
                result |= ((self.data[self.pos] >> shr) as u32) & mask;
                self.left -= count;
                break;
            } else {
                let mask = ((1u64 << self.left) - 1) as u32;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= ((self.data[self.pos] as u32) & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
                self.pos += 1;
            }
        }
        if drop > 0 {
            self.skip(drop as usize);
        }
        result
    }

    /// Reads an unsigned Exp-Golomb / AV1 `uvlc()` value (`bs_read_ue`).
    fn read_ue(&mut self) -> u32 {
        let mut i: u8 = 0;
        while !self.error && self.read1() == 0 && i < 31 {
            i += 1;
        }
        let base = (1u32 << i).wrapping_sub(1);
        base.wrapping_add(self.read(i))
    }

    fn has_error(&self) -> bool {
        self.error
    }
}

/// Safe MSB-first bitstream writer mirroring `vlc_bits.h` `bs_write`.
struct BitWriter<'a> {
    data: &'a mut [u8],
    pos: usize,
    left: u8,
    error: bool,
}

impl<'a> BitWriter<'a> {
    fn new(data: &'a mut [u8]) -> Self {
        let left = if data.is_empty() { 0 } else { 8 };
        Self {
            data,
            pos: 0,
            left,
            error: false,
        }
    }

    fn write(&mut self, mut count: u8, bits: u32) {
        while count > 0 {
            if self.left == 0 {
                self.pos += 1;
                if self.pos >= self.data.len() {
                    self.error = true;
                    break;
                }
                self.left = 8;
            }
            if self.pos >= self.data.len() {
                self.error = true;
                break;
            }
            count -= 1;
            let bit_mask = 1u8 << (self.left - 1);
            if ((bits >> count) & 0x01) != 0 {
                self.data[self.pos] |= bit_mask;
            } else {
                self.data[self.pos] &= !bit_mask;
            }
            self.left -= 1;
        }
    }
}

/// Decodes an AV1 LEB128 unsigned integer (`leb128` from `av1_obu.h`).
/// Returns `Some((value, bytes_read))` on success, or `None` if truncated/malformed (> 8 bytes).
pub fn leb128(buf: &[u8]) -> Option<(u64, u8)> {
    let mut val: u64 = 0;
    let limit = buf.len().min(8);
    for (i, &byte) in buf.iter().take(limit).enumerate() {
        val |= ((byte & 0x7F) as u64) << (i * 7);
        if (byte & 0x80) == 0 {
            return Some((val, (i + 1) as u8));
        }
    }
    None
}

pub fn av1_obu_get_type(buf: &[u8]) -> Option<Av1ObuType> {
    buf.first().map(|&b| Av1ObuType::from_u8(b >> 3))
}

pub fn av1_obu_has_size_field(buf: &[u8]) -> bool {
    buf.first().is_some_and(|&b| (b & 0x02) != 0)
}

pub fn av1_obu_has_extension_field(buf: &[u8]) -> bool {
    buf.first().is_some_and(|&b| (b & 0x04) != 0)
}

pub fn av1_obu_is_valid(buf: &[u8]) -> bool {
    !buf.is_empty() && (buf[0] & 0x81) == 0
}

pub fn av1_obu_is_base_layer(buf: &[u8]) -> bool {
    !av1_obu_has_extension_field(buf) || buf.len() < 2 || (buf[1] >> 3) == 0
}

/// Computes the OBU payload size and LEB128 size field byte length (`AV1_OBUSize`).
pub fn av1_obu_size(buf: &[u8]) -> Option<(u32, u8)> {
    if buf.is_empty() {
        return None;
    }
    if !av1_obu_has_size_field(buf) {
        let ext = usize::from(av1_obu_has_extension_field(buf));
        if buf.len() < 1 + ext {
            return None;
        }
        let payload = buf.len() - 1 - ext;
        return u32::try_from(payload).ok().map(|sz| (sz, 0));
    }

    let offset = 1 + usize::from(av1_obu_has_extension_field(buf));
    if buf.len() < offset {
        return None;
    }
    let (size, len) = leb128(&buf[offset..])?;
    if size > u32::MAX as u64 {
        return None;
    }
    Some((size as u32, len))
}

/// Skips the OBU header (and optional extension + LEB128 size field), returning the payload slice.
pub fn av1_obu_skip_header(buf: &[u8]) -> Option<&[u8]> {
    if buf.is_empty() {
        return None;
    }
    let mut header_len = 1 + usize::from(av1_obu_has_extension_field(buf));
    if av1_obu_has_size_field(buf) {
        let (_, len) = av1_obu_size(buf)?;
        if len == 0 {
            return None;
        }
        header_len += len as usize;
    }
    if header_len > buf.len() {
        return None;
    }
    Some(&buf[header_len..])
}

pub fn av1_obu_get_metadata_type(buf: &[u8]) -> Av1ObuMetadataType {
    let Some(payload) = av1_obu_skip_header(buf) else {
        return Av1ObuMetadataType::Reserved;
    };
    if payload.is_empty() {
        return Av1ObuMetadataType::Reserved;
    }
    let Some((meta_type, len)) = leb128(payload) else {
        return Av1ObuMetadataType::Reserved;
    };
    if len == 0 || meta_type > u32::MAX as u64 {
        return Av1ObuMetadataType::Reserved;
    }
    Av1ObuMetadataType::from_u32(meta_type as u32)
}

/// Iterator over concatenated OBUs in a bitstream buffer (`AV1_OBU_iterator_ctx_t`).
#[derive(Debug, Clone)]
pub struct Av1ObuIterator<'a> {
    remaining: &'a [u8],
}

impl<'a> Av1ObuIterator<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self { remaining: data }
    }
}

impl<'a> Iterator for Av1ObuIterator<'a> {
    type Item = &'a [u8];

    fn next(&mut self) -> Option<Self::Item> {
        if !av1_obu_is_valid(self.remaining) {
            return None;
        }
        if !av1_obu_has_size_field(self.remaining) {
            let obu = self.remaining;
            self.remaining = &[];
            return Some(obu);
        }
        let (obu_size, size_len) = av1_obu_size(self.remaining)?;
        if size_len == 0 {
            return None;
        }
        let total = (obu_size as usize)
            .checked_add(size_len as usize)?
            .checked_add(usize::from(av1_obu_has_extension_field(self.remaining)))?
            .checked_add(1)?;
        if total > self.remaining.len() {
            return None;
        }
        let (obu, rest) = self.remaining.split_at(total);
        self.remaining = rest;
        Some(obu)
    }
}

/// Parsed OBU header (`struct av1_header_info_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1HeaderInfo {
    pub obu_type: u8,
    pub temporal_id: u8,
    pub spatial_id: u8,
}

fn av1_read_header(bs: &mut BitReader<'_>) -> Option<Av1HeaderInfo> {
    if bs.read1() != 0 {
        return None;
    }
    let mut hdr = Av1HeaderInfo {
        obu_type: bs.read(4) as u8,
        temporal_id: 0,
        spatial_id: 0,
    };
    let obu_extension_flag = bs.read1();
    let obu_has_size_field = bs.read1();
    if bs.read1() != 0 {
        return None;
    }
    if obu_extension_flag != 0 {
        hdr.temporal_id = bs.read(3) as u8;
        hdr.spatial_id = bs.read(2) as u8;
        bs.skip(3);
    }
    if obu_has_size_field != 0 {
        for i in 0..8u8 {
            let v = bs.read(8) as u8;
            if (v & 0x80) == 0 {
                break;
            }
            if i == 7 {
                return None;
            }
        }
    }
    if bs.has_error() {
        None
    } else {
        Some(hdr)
    }
}

/// Sequence timing info (`struct av1_timing_info_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1TimingInfo {
    pub num_units_in_display_tick: u32,
    pub time_scale: u32,
    pub equal_picture_interval: u8,
    pub num_ticks_per_picture_minus_1: u32,
}

fn av1_parse_timing_info(bs: &mut BitReader<'_>) -> Av1TimingInfo {
    let num_units_in_display_tick = bs.read(32);
    let time_scale = bs.read(32);
    let equal_picture_interval = bs.read1();
    let num_ticks_per_picture_minus_1 = if equal_picture_interval != 0 {
        bs.read_ue()
    } else {
        0
    };
    Av1TimingInfo {
        num_units_in_display_tick,
        time_scale,
        equal_picture_interval,
        num_ticks_per_picture_minus_1,
    }
}

/// Sequence decoder model info (`struct av1_decoder_model_info_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1DecoderModelInfo {
    pub buffer_delay_length_minus_1: u8,
    pub num_units_in_decoding_tick: u32,
    pub buffer_removal_time_length_minus_1: u8,
    pub frame_presentation_time_length_minus_1: u8,
}

fn av1_parse_decoder_model_info(bs: &mut BitReader<'_>) -> Av1DecoderModelInfo {
    Av1DecoderModelInfo {
        buffer_delay_length_minus_1: bs.read(5) as u8,
        num_units_in_decoding_tick: bs.read(32),
        buffer_removal_time_length_minus_1: bs.read(5) as u8,
        frame_presentation_time_length_minus_1: bs.read(5) as u8,
    }
}

/// Sequence operating parameters info (`struct av1_operating_parameters_info_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1OperatingParametersInfo {
    pub decoder_buffer_delay: u32,
    pub encoder_buffer_delay: u32,
    pub low_delay_mode_flag: u8,
}

fn av1_parse_operating_parameters_info(
    bs: &mut BitReader<'_>,
    buffer_delay_length_minus_1: u8,
) -> Av1OperatingParametersInfo {
    let bits = 1 + buffer_delay_length_minus_1;
    Av1OperatingParametersInfo {
        decoder_buffer_delay: bs.read(bits),
        encoder_buffer_delay: bs.read(bits),
        low_delay_mode_flag: bs.read1(),
    }
}

/// Sequence color configuration (`struct av1_color_config_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1ColorConfig {
    pub high_bitdepth: u8,
    pub twelve_bit: u8,
    pub mono_chrome: u8,
    pub color_description_present_flag: u8,
    pub color_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub color_range: VideoColorRange,
    pub subsampling_x: u8,
    pub subsampling_y: u8,
    pub chroma_sample_position: u8,
    pub separate_uv_delta_q: u8,
    pub i_chroma: VlcFourcc,
}

fn av1_parse_color_config(bs: &mut BitReader<'_>, seq_profile: u8) -> Av1ColorConfig {
    let mut cc = Av1ColorConfig::default();
    cc.high_bitdepth = bs.read1();
    if seq_profile == 2 && cc.high_bitdepth != 0 {
        cc.twelve_bit = bs.read1();
    }
    if seq_profile != 1 {
        cc.mono_chrome = bs.read1();
    }
    let bit_depth: u8 = if cc.twelve_bit != 0 {
        12
    } else if cc.high_bitdepth != 0 {
        10
    } else {
        8
    };

    cc.color_description_present_flag = bs.read1();
    if cc.color_description_present_flag != 0 {
        cc.color_primaries = bs.read(8) as u8;
        cc.transfer_characteristics = bs.read(8) as u8;
        cc.matrix_coefficients = bs.read(8) as u8;
    } else {
        cc.color_primaries = 2;
        cc.transfer_characteristics = 2;
        cc.matrix_coefficients = 2;
    }

    if cc.mono_chrome != 0 {
        cc.color_range = if bs.read1() != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        };
        cc.i_chroma = VLC_CODEC_GREY;
        cc.subsampling_x = 1;
        cc.subsampling_y = 1;
    } else if cc.color_primaries == 1
        && cc.transfer_characteristics == 13
        && cc.matrix_coefficients == 0
    {
        cc.color_range = VideoColorRange::Full;
        cc.i_chroma = VLC_CODEC_I444;
        cc.subsampling_x = 0;
        cc.subsampling_y = 0;
    } else {
        cc.color_range = if bs.read1() != 0 {
            VideoColorRange::Full
        } else {
            VideoColorRange::Limited
        };
        if seq_profile > 1 {
            if bit_depth == 12 {
                cc.subsampling_x = bs.read1();
                cc.subsampling_y = if cc.subsampling_x != 0 { bs.read1() } else { 0 };
            } else {
                cc.subsampling_x = 1;
                cc.subsampling_y = 0;
            }
            cc.i_chroma = if cc.subsampling_x != 0 {
                if cc.subsampling_y != 0 {
                    VLC_CODEC_I420
                } else {
                    VLC_CODEC_I422
                }
            } else {
                VLC_CODEC_I444
            };
        } else if seq_profile == 1 {
            cc.i_chroma = VLC_CODEC_I444;
            cc.subsampling_x = 0;
            cc.subsampling_y = 0;
        } else {
            cc.i_chroma = VLC_CODEC_I420;
            cc.subsampling_x = 1;
            cc.subsampling_y = 1;
        }

        if cc.subsampling_x != 0 && cc.subsampling_y != 0 {
            cc.chroma_sample_position = bs.read(2) as u8;
        }
    }

    cc.separate_uv_delta_q = bs.read1();
    cc
}

/// Operating point entry in `Av1ObuSequenceHeader`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1OperatingPoint {
    pub operating_point_idc: u16,
    pub seq_level_idx: u8,
    pub seq_tier: u8,
    pub decoder_model_present_for_this_op: u8,
    pub operating_parameters_info: Av1OperatingParametersInfo,
    pub initial_display_delay_present_for_this_op: u8,
    pub initial_display_delay_minus_1: u8,
}

/// Parsed AV1 Sequence Header OBU (`av1_OBU_sequence_header_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Av1ObuSequenceHeader {
    pub obu_header: Av1HeaderInfo,
    pub seq_profile: u8,
    pub still_picture: u8,
    pub reduced_still_picture_header: u8,
    pub timing_info_present_flag: u8,
    pub timing_info: Av1TimingInfo,
    pub decoder_model_info_present_flag: u8,
    pub decoder_model_info: Av1DecoderModelInfo,
    pub initial_display_delay_present_flag: u8,
    pub operating_points_cnt_minus_1: u8,
    pub operating_points: [Av1OperatingPoint; AV1_OPERATING_POINTS_COUNT],
    pub max_frame_width_minus_1: u32,
    pub max_frame_height_minus_1: u32,
    pub frame_id_numbers_present_flag: u8,
    pub delta_frame_id_length_minus_2: u8,
    pub additional_frame_id_length_minus_1: u8,
    pub use_128x128_superblock: u8,
    pub enable_filter_intra: u8,
    pub enable_intra_edge_filter: u8,
    pub enable_interintra_compound: u8,
    pub enable_masked_compound: u8,
    pub enable_warped_motion: u8,
    pub enable_dual_filter: u8,
    pub enable_order_hint: u8,
    pub enable_jnt_comp: u8,
    pub enable_ref_frame_mvs: u8,
    pub seq_force_screen_content_tools: u8,
    pub seq_force_integer_mv: u8,
    pub order_hint_bits_minus_1: u8,
    pub enable_superres: u8,
    pub enable_cdef: u8,
    pub enable_restoration: u8,
    pub color_config: Av1ColorConfig,
    pub film_grain_params_present: u8,
}

impl Default for Av1ObuSequenceHeader {
    fn default() -> Self {
        Self {
            obu_header: Av1HeaderInfo::default(),
            seq_profile: 0,
            still_picture: 0,
            reduced_still_picture_header: 0,
            timing_info_present_flag: 0,
            timing_info: Av1TimingInfo::default(),
            decoder_model_info_present_flag: 0,
            decoder_model_info: Av1DecoderModelInfo::default(),
            initial_display_delay_present_flag: 0,
            operating_points_cnt_minus_1: 0,
            operating_points: [Av1OperatingPoint::default(); AV1_OPERATING_POINTS_COUNT],
            max_frame_width_minus_1: 0,
            max_frame_height_minus_1: 0,
            frame_id_numbers_present_flag: 0,
            delta_frame_id_length_minus_2: 0,
            additional_frame_id_length_minus_1: 0,
            use_128x128_superblock: 0,
            enable_filter_intra: 0,
            enable_intra_edge_filter: 0,
            enable_interintra_compound: 0,
            enable_masked_compound: 0,
            enable_warped_motion: 0,
            enable_dual_filter: 0,
            enable_order_hint: 0,
            enable_jnt_comp: 0,
            enable_ref_frame_mvs: 0,
            seq_force_screen_content_tools: SELECT_SCREEN_CONTENT_TOOLS,
            seq_force_integer_mv: SELECT_INTEGER_MV,
            order_hint_bits_minus_1: 0,
            enable_superres: 0,
            enable_cdef: 0,
            enable_restoration: 0,
            color_config: Av1ColorConfig::default(),
            film_grain_params_present: 0,
        }
    }
}

/// Parses an AV1 Sequence Header OBU (`AV1_OBU_parse_sequence_header`).
pub fn av1_obu_parse_sequence_header(data: &[u8]) -> Option<Av1ObuSequenceHeader> {
    let mut bs = BitReader::new(data);
    let obu_header = av1_read_header(&mut bs)?;

    let mut seq = Av1ObuSequenceHeader {
        obu_header,
        ..Av1ObuSequenceHeader::default()
    };

    seq.seq_profile = bs.read(3) as u8;
    seq.still_picture = bs.read1();
    seq.reduced_still_picture_header = bs.read1();

    if seq.reduced_still_picture_header != 0 {
        seq.operating_points[0].seq_level_idx = bs.read(5) as u8;
    } else {
        seq.timing_info_present_flag = bs.read1();
        if seq.timing_info_present_flag != 0 {
            seq.timing_info = av1_parse_timing_info(&mut bs);
            seq.decoder_model_info_present_flag = bs.read1();
            if seq.decoder_model_info_present_flag != 0 {
                seq.decoder_model_info = av1_parse_decoder_model_info(&mut bs);
            }
        }

        seq.initial_display_delay_present_flag = bs.read1();
        seq.operating_points_cnt_minus_1 = bs.read(5) as u8;
        let op_count = (seq.operating_points_cnt_minus_1 as usize).min(AV1_OPERATING_POINTS_COUNT - 1);
        for i in 0..=op_count {
            seq.operating_points[i].operating_point_idc = bs.read(12) as u16;
            seq.operating_points[i].seq_level_idx = bs.read(5) as u8;
            if seq.operating_points[i].seq_level_idx > 7 {
                seq.operating_points[i].seq_tier = bs.read1();
            }
            if seq.decoder_model_info_present_flag != 0 {
                seq.operating_points[i].decoder_model_present_for_this_op = bs.read1();
                if seq.operating_points[i].decoder_model_present_for_this_op != 0 {
                    seq.operating_points[i].operating_parameters_info =
                        av1_parse_operating_parameters_info(
                            &mut bs,
                            seq.decoder_model_info.buffer_delay_length_minus_1,
                        );
                }
            }
            if seq.initial_display_delay_present_flag != 0 {
                seq.operating_points[i].initial_display_delay_present_for_this_op = bs.read1();
                if seq.operating_points[i].initial_display_delay_present_for_this_op != 0 {
                    seq.operating_points[i].initial_display_delay_minus_1 = bs.read(4) as u8;
                }
            }
        }
    }

    let frame_width_bits_minus_1 = bs.read(4) as u8;
    let frame_height_bits_minus_1 = bs.read(4) as u8;
    seq.max_frame_width_minus_1 = bs.read(1 + frame_width_bits_minus_1);
    seq.max_frame_height_minus_1 = bs.read(1 + frame_height_bits_minus_1);

    if seq.reduced_still_picture_header == 0 {
        seq.frame_id_numbers_present_flag = bs.read1();
        if seq.frame_id_numbers_present_flag != 0 {
            seq.delta_frame_id_length_minus_2 = bs.read(4) as u8;
            seq.additional_frame_id_length_minus_1 = bs.read(3) as u8;
        }
    }

    seq.use_128x128_superblock = bs.read1();
    seq.enable_filter_intra = bs.read1();
    seq.enable_intra_edge_filter = bs.read1();

    if seq.reduced_still_picture_header == 0 {
        seq.enable_interintra_compound = bs.read1();
        seq.enable_masked_compound = bs.read1();
        seq.enable_warped_motion = bs.read1();
        seq.enable_dual_filter = bs.read1();
        seq.enable_order_hint = bs.read1();
        if seq.enable_order_hint != 0 {
            seq.enable_jnt_comp = bs.read1();
            seq.enable_ref_frame_mvs = bs.read1();
        }
        let seq_choose_screen_content_tools = bs.read1();
        if seq_choose_screen_content_tools == 0 {
            seq.seq_force_screen_content_tools = bs.read1();
        }

        if seq.seq_force_screen_content_tools != 0 {
            let seq_choose_integer_mv = bs.read1();
            if seq_choose_integer_mv == 0 {
                seq.seq_force_integer_mv = bs.read1();
            }
        }

        if seq.enable_order_hint != 0 {
            seq.order_hint_bits_minus_1 = bs.read(3) as u8;
        }
    }

    seq.enable_superres = bs.read1();
    seq.enable_cdef = bs.read1();
    seq.enable_restoration = bs.read1();
    seq.color_config = av1_parse_color_config(&mut bs, seq.seq_profile);

    if bs.has_error() {
        return None;
    }

    seq.film_grain_params_present = bs.read1();

    Some(seq)
}

/// Uncompressed frame header fields (`struct av1_uncompressed_header_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1UncompressedHeader {
    pub show_existing_frame: u8,
    pub frame_type: Av1FrameType,
    pub show_frame: u8,
    pub frame_presentation_time: u32,
}

fn av1_parse_uncompressed_header(
    bs: &mut BitReader<'_>,
    seq: &Av1ObuSequenceHeader,
) -> Av1UncompressedHeader {
    let mut uh = Av1UncompressedHeader::default();
    if seq.reduced_still_picture_header != 0 {
        uh.frame_type = Av1FrameType::Key;
        uh.show_frame = 1;
    } else {
        uh.show_existing_frame = bs.read1();
        if uh.show_existing_frame != 0 {
            let _frame_to_show_map_idx = bs.read(3);
            if seq.decoder_model_info_present_flag != 0
                && seq.timing_info.equal_picture_interval == 0
            {
                uh.frame_presentation_time =
                    bs.read(1 + seq.decoder_model_info.frame_presentation_time_length_minus_1);
            }
            if seq.frame_id_numbers_present_flag != 0 {
                let id_len = seq
                    .additional_frame_id_length_minus_1
                    .saturating_add(seq.delta_frame_id_length_minus_2)
                    .saturating_add(3);
                let _display_frame_id = bs.read(id_len);
            }
            uh.frame_type = Av1FrameType::Inter;
            uh.show_frame = 1;
            return uh;
        }
        uh.frame_type = Av1FrameType::from_u8(bs.read(2) as u8);
        uh.show_frame = bs.read1();
    }
    uh
}

/// Parsed AV1 Frame Header OBU (`av1_OBU_frame_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Av1ObuFrameHeader {
    pub obu_header: Av1HeaderInfo,
    pub header: Av1UncompressedHeader,
}

/// Parses an AV1 Frame / Frame Header OBU (`AV1_OBU_parse_frame_header`).
pub fn av1_obu_parse_frame_header(
    data: &[u8],
    seq: &Av1ObuSequenceHeader,
) -> Option<Av1ObuFrameHeader> {
    let mut bs = BitReader::new(data);
    let obu_header = av1_read_header(&mut bs)?;
    let header = av1_parse_uncompressed_header(&mut bs, seq);
    Some(Av1ObuFrameHeader { obu_header, header })
}

pub fn av1_get_frame_type(fh: &Av1ObuFrameHeader) -> Av1FrameType {
    fh.header.frame_type
}

pub fn av1_get_frame_visibility(fh: &Av1ObuFrameHeader) -> bool {
    fh.header.show_frame != 0
}

pub fn av1_get_frame_max_dimensions(seq: &Av1ObuSequenceHeader) -> (u32, u32) {
    let w = 1u32.saturating_add(seq.max_frame_width_minus_1);
    let h = 1u32.saturating_add(seq.max_frame_height_minus_1);
    (w, h)
}

pub fn av1_get_profile_level(seq: &Av1ObuSequenceHeader) -> (i32, i32, i32) {
    (
        seq.seq_profile as i32,
        seq.operating_points[0].seq_level_idx as i32,
        seq.operating_points[0].seq_tier as i32,
    )
}

pub fn av1_get_frame_rate(seq: &Av1ObuSequenceHeader) -> Option<(u32, u32)> {
    if seq.timing_info_present_flag == 0 || seq.timing_info.equal_picture_interval == 0 {
        return None;
    }
    let ticks = 1u32.wrapping_add(seq.timing_info.num_ticks_per_picture_minus_1);
    let num = ticks.wrapping_mul(seq.timing_info.num_units_in_display_tick);
    let den = seq.timing_info.time_scale;
    Some((num, den))
}

pub fn av1_get_super_res(seq: &Av1ObuSequenceHeader) -> bool {
    seq.enable_superres != 0
}

pub fn av1_get_colorimetry(
    seq: &Av1ObuSequenceHeader,
) -> Option<(
    VideoColorPrimaries,
    VideoTransferFunc,
    VideoColorSpace,
    VideoColorRange,
)> {
    if seq.color_config.color_description_present_flag == 0 {
        return None;
    }
    let primaries = iso_23001_8_cp_to_vlc_primaries(seq.color_config.color_primaries);
    let transfer = iso_23001_8_tc_to_vlc_xfer(seq.color_config.transfer_characteristics);
    let colorspace = iso_23001_8_mc_to_vlc_coeffs(seq.color_config.matrix_coefficients);
    // Preserves the parsed VideoColorRange::Full / Limited from `av1_parse_color_config`.
    let range = match seq.color_config.color_range {
        VideoColorRange::Undef => VideoColorRange::Limited,
        other => other,
    };
    Some((primaries, transfer, colorspace, range))
}

pub fn av1_get_chroma(seq: &Av1ObuSequenceHeader) -> VlcFourcc {
    let depth_idx = seq.color_config.high_bitdepth + seq.color_config.twelve_bit;
    match seq.color_config.i_chroma {
        VLC_CODEC_GREY => match depth_idx {
            0 => VLC_CODEC_GREY,
            1 => VLC_CODEC_GREY_10L,
            _ => VLC_CODEC_GREY_12L,
        },
        VLC_CODEC_I420 => match depth_idx {
            0 => VLC_CODEC_I420,
            1 => VLC_CODEC_I420_10L,
            _ => VLC_CODEC_I420_12L,
        },
        VLC_CODEC_I422 => match depth_idx {
            0 => VLC_CODEC_I422,
            1 => VLC_CODEC_I422_10L,
            _ => VLC_CODEC_I422_12L,
        },
        VLC_CODEC_I444 => match depth_idx {
            0 => VLC_CODEC_I444,
            1 => VLC_CODEC_I444_10L,
            _ => VLC_CODEC_I444_12L,
        },
        other => other,
    }
}

/// HDR mastering display color volume / content light level payload (`av1_OBU_hdr_metadata_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum Av1HdrMetadataPayload {
    Mastering {
        /// G, B, R / x, y chromaticity coordinates scaled to 50000.
        primaries: [u16; 6],
        white_point: [u16; 2],
        max_luminance: u32,
        min_luminance: u32,
    },
    Lighting {
        max_cll: u16,
        max_fall: u16,
    },
}

/// Parsed HDR metadata OBU (`av1_OBU_hdr_metadata_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Av1ObuHdrMetadata {
    pub metadata_type: Av1ObuMetadataType,
    pub payload: Av1HdrMetadataPayload,
}

/// Parses an HDR CLL or MDCV Metadata OBU (`AV1_OBU_parse_hdr_metadata`).
pub fn av1_obu_parse_hdr_metadata(data: &[u8]) -> Option<Av1ObuHdrMetadata> {
    let payload = av1_obu_skip_header(data)?;
    let (raw_type, len) = leb128(payload)?;
    if len == 0 {
        return None;
    }
    let meta_type = match raw_type {
        1 => Av1ObuMetadataType::HdrCll,
        2 => Av1ObuMetadataType::HdrMdcv,
        _ => return None,
    };

    let mut bs = BitReader::new(&payload[len as usize..]);
    let parsed = match meta_type {
        Av1ObuMetadataType::HdrCll => Av1HdrMetadataPayload::Lighting {
            max_cll: bs.read(16) as u16,
            max_fall: bs.read(16) as u16,
        },
        Av1ObuMetadataType::HdrMdcv => {
            const RGB2GBR: [usize; 3] = [2, 0, 1];
            let mut primaries = [0u16; 6];
            for &dst_idx in &RGB2GBR {
                primaries[dst_idx * 2] = ((bs.read(16) * 50000) >> 16) as u16;
                primaries[dst_idx * 2 + 1] = ((bs.read(16) * 50000) >> 16) as u16;
            }
            let white_point = [
                ((bs.read(16) * 50000) >> 16) as u16,
                ((bs.read(16) * 50000) >> 16) as u16,
            ];
            let max_luminance = (((bs.read(32) as u64) * 10000) >> 8) as u32;
            let min_luminance = (((bs.read(32) as u64) * 10000) >> 14) as u32;
            Av1HdrMetadataPayload::Mastering {
                primaries,
                white_point,
                max_luminance,
                min_luminance,
            }
        }
        _ => return None,
    };

    if bs.has_error() {
        return None;
    }

    Some(Av1ObuHdrMetadata {
        metadata_type: meta_type,
        payload: parsed,
    })
}

/// Extracts ITU-T T.35 country code and payload slice from a Metadata OBU (`AV1_OBU_get_itut_t35`).
pub fn av1_obu_get_itut_t35(data: &[u8]) -> Option<(u8, &[u8])> {
    let payload = av1_obu_skip_header(data)?;
    let (meta_type, len) = leb128(payload)?;
    if meta_type != Av1ObuMetadataType::ItutT35.to_u32() as u64 {
        return None;
    }
    let mut rest = &payload[len as usize..];
    while rest.last() == Some(&0) {
        rest = &rest[..rest.len() - 1];
    }
    if rest.len() < 2 {
        return None;
    }
    rest = &rest[..rest.len() - 1];
    let header_len = if rest[0] == 0xFF { 2 } else { 1 };
    if rest.len() < header_len {
        return None;
    }
    Some((rest[0], &rest[header_len..]))
}

/// Builds an ISOBMFF `av1C` `AV1CodecConfigurationRecord` (`AV1_create_DecoderConfigurationRecord`).
pub fn av1_create_decoder_configuration_record(
    seq: &Av1ObuSequenceHeader,
    obus: &[&[u8]],
) -> Vec<u8> {
    let total_obus: usize = obus.iter().map(|o| o.len()).sum();
    let mut buf = vec![0u8; 4 + total_obus];

    {
        let mut bs = BitWriter::new(&mut buf[..4]);
        bs.write(1, 1); // marker = 1
        bs.write(7, 1); // version = 1
        bs.write(3, seq.seq_profile as u32);
        bs.write(5, seq.operating_points[0].seq_level_idx as u32);

        bs.write(1, seq.operating_points[0].seq_tier as u32);
        bs.write(1, seq.color_config.high_bitdepth as u32);
        bs.write(1, seq.color_config.twelve_bit as u32);
        bs.write(1, seq.color_config.mono_chrome as u32);
        bs.write(1, seq.color_config.subsampling_x as u32);
        bs.write(1, seq.color_config.subsampling_y as u32);
        bs.write(2, seq.color_config.chroma_sample_position as u32);

        bs.write(3, 0); // reserved = 0
        bs.write(1, 0); // initial_presentation_delay_present = 0
        bs.write(4, 0); // reserved = 0
    }

    let mut offset = 4;
    for obu in obus {
        buf[offset..offset + obu.len()].copy_from_slice(obu);
        offset += obu.len();
    }
    buf
}

/// Compares two parsed AV1 Sequence Headers for structural equality (`AV1_sequence_header_equal`).
pub fn av1_sequence_header_equal(
    seq1: &Av1ObuSequenceHeader,
    seq2: &Av1ObuSequenceHeader,
) -> bool {
    seq1 == seq2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_leb128_and_obu_iterator() {
        // 1-byte LEB128
        assert_eq!(leb128(&[0x0A]), Some((10, 1)));
        // 2-byte LEB128: (0x81, 0x01) -> 1 | (1 << 7) = 129
        assert_eq!(leb128(&[0x81, 0x01]), Some((129, 2)));
        // Unterminated 8 bytes returns None
        assert_eq!(leb128(&[0x80; 8]), None);

        // Two concatenated OBUs with size fields:
        // OBU 1: Temporal Delimiter (type=2 -> 0x12, has_size=1), size=0 -> [0x12, 0x00]
        // OBU 2: Padding (type=15 -> 0x7A, has_size=1), size=2, payload=[0xAA, 0xBB]
        let stream = [0x12u8, 0x00, 0x7A, 0x02, 0xAA, 0xBB];
        let obus: Vec<&[u8]> = Av1ObuIterator::new(&stream).collect();
        assert_eq!(obus.len(), 2);
        assert_eq!(av1_obu_get_type(obus[0]), Some(Av1ObuType::TemporalDelimiter));
        assert_eq!(av1_obu_get_type(obus[1]), Some(Av1ObuType::Padding));
        assert_eq!(av1_obu_skip_header(obus[1]), Some(&[0xAAu8, 0xBB][..]));
    }

    #[test]
    fn test_parse_sequence_header_and_av1c_record() {
        // Minimal reduced_still_picture_header sequence header OBU:
        // Header: type=1 (SequenceHeader), has_size=1 -> (1 << 3) | 0x02 = 0x0A
        // Payload (10 bytes):
        //   seq_profile(3)=0, still_picture(1)=1, reduced_still_picture_header(1)=1,
        //   seq_level_idx[0](5)=8, frame_width_bits_minus_1(4)=10, frame_height_bits_minus_1(4)=10,
        //   max_frame_width_minus_1(11)=1919, max_frame_height_minus_1(11)=1079,
        //   use_128x128_superblock(1)=0, enable_filter_intra(1)=1, enable_intra_edge_filter(1)=1,
        //   enable_superres(1)=0, enable_cdef(1)=1, enable_restoration(1)=1,
        //   color_config: high_bitdepth(1)=0, mono_chrome(1)=0, color_desc_present(1)=1,
        //     cp(8)=1 (BT709), tc(8)=1 (BT709), mc(8)=1 (BT709), color_range(1)=0 (limited),
        //     chroma_sample_pos(2)=0, separate_uv_delta_q(1)=0
        //   film_grain_params_present(1)=0, trailing bit(1)=1
        // Let's construct exact bits using BitWriter:
        let mut payload = [0u8; 10];
        {
            let mut bw = BitWriter::new(&mut payload);
            bw.write(3, 0); // seq_profile = 0 (Main)
            bw.write(1, 1); // still_picture = 1
            bw.write(1, 1); // reduced_still_picture_header = 1
            bw.write(5, 8); // seq_level_idx[0] = 8
            bw.write(4, 10); // frame_width_bits_minus_1 = 10 -> 11 bits
            bw.write(4, 10); // frame_height_bits_minus_1 = 10 -> 11 bits
            bw.write(11, 1919); // max_frame_width_minus_1
            bw.write(11, 1079); // max_frame_height_minus_1
            bw.write(1, 0); // use_128x128_superblock
            bw.write(1, 1); // enable_filter_intra
            bw.write(1, 1); // enable_intra_edge_filter
            bw.write(1, 0); // enable_superres
            bw.write(1, 1); // enable_cdef
            bw.write(1, 1); // enable_restoration
            // color_config
            bw.write(1, 0); // high_bitdepth
            bw.write(1, 0); // mono_chrome
            bw.write(1, 1); // color_description_present_flag
            bw.write(8, 1); // color_primaries = BT709
            bw.write(8, 1); // transfer_characteristics = BT709
            bw.write(8, 1); // matrix_coefficients = BT709
            bw.write(1, 0); // color_range = limited
            bw.write(2, 0); // chroma_sample_position
            bw.write(1, 0); // separate_uv_delta_q
            bw.write(1, 0); // film_grain_params_present
            bw.write(1, 1); // trailing bit
        }

        let mut obu = Vec::with_capacity(2 + payload.len());
        obu.push(0x0A); // SequenceHeader + has_size
        obu.push(payload.len() as u8);
        obu.extend_from_slice(&payload);

        let seq = av1_obu_parse_sequence_header(&obu).expect("valid sequence header");
        assert_eq!(av1_get_frame_max_dimensions(&seq), (1920, 1080));
        assert_eq!(av1_get_profile_level(&seq), (0, 8, 0));
        assert_eq!(av1_get_chroma(&seq), VLC_CODEC_I420);
        assert!(!av1_get_super_res(&seq));
        assert_eq!(
            av1_get_colorimetry(&seq),
            Some((
                VideoColorPrimaries::Bt709,
                VideoTransferFunc::Bt709,
                VideoColorSpace::Bt709,
                VideoColorRange::Limited,
            ))
        );
        assert!(av1_sequence_header_equal(&seq, &seq));

        // Frame header on reduced_still_picture_header forces KEY + visible
        let fh_obu = [0x1Au8, 0x01, 0x80]; // FrameHeader (type=3 -> 0x1A)
        let fh = av1_obu_parse_frame_header(&fh_obu, &seq).expect("valid frame header");
        assert_eq!(av1_get_frame_type(&fh), Av1FrameType::Key);
        assert!(av1_get_frame_visibility(&fh));

        // ISOBMFF av1C record: marker=1, version=1 -> 0x81, profile=0, level=8 -> 0x08,
        // tier=0, high_bitdepth=0, twelve_bit=0, monochrome=0, subsampling_x=1, subsampling_y=1, chroma_sample_pos=0 -> 0x0C
        let av1c = av1_create_decoder_configuration_record(&seq, &[&obu]);
        assert_eq!(av1c[0], 0x81);
        assert_eq!(av1c[1], 0x08);
        assert_eq!(av1c[2], 0x0C);
        assert_eq!(av1c[3], 0x00);
        assert_eq!(&av1c[4..], obu.as_slice());
    }

    #[test]
    fn test_hdr_metadata_and_itut_t35() {
        // Metadata OBU (type=5 -> 0x2A), has_size=1, size=5, metadata_type=1 (HDR_CLL),
        // MaxCLL=1000 (0x03E8), MaxFALL=400 (0x0190)
        let cll_obu = [0x2Au8, 0x05, 0x01, 0x03, 0xE8, 0x01, 0x90];
        assert_eq!(av1_obu_get_metadata_type(&cll_obu), Av1ObuMetadataType::HdrCll);
        let parsed = av1_obu_parse_hdr_metadata(&cll_obu).expect("valid CLL metadata");
        assert_eq!(
            parsed.payload,
            Av1HdrMetadataPayload::Lighting {
                max_cll: 1000,
                max_fall: 400,
            }
        );

        // ITU-T T.35 OBU: metadata_type=4, country_code=0xB5 (USA), payload=[0x00, 0x31], trailing 0x80 + 0x00 padding
        let t35_obu = [0x2Au8, 0x06, 0x04, 0xB5, 0x00, 0x31, 0x80, 0x00];
        assert_eq!(av1_obu_get_metadata_type(&t35_obu), Av1ObuMetadataType::ItutT35);
        assert_eq!(Av1ObuMetadataType::ItutT35.to_u32(), 4);
        assert_eq!(Av1ObuMetadataType::from_u32(10).to_u32(), 10);
        assert_eq!(Av1ObuMetadataType::from_u32(42).to_u32(), 42);
        assert_eq!(av1_obu_get_itut_t35(&t35_obu), Some((0xB5, &[0x00u8, 0x31][..])));

        // Empty BitWriter should flag error cleanly without panicking
        let mut empty = [];
        let mut bw = BitWriter::new(&mut empty);
        bw.write(1, 1);
        assert!(bw.error);
    }
}
