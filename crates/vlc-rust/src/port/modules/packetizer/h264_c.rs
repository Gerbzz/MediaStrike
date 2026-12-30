//! Pure-Rust port of `videolan/vlc` `modules/packetizer/h264.c` (H.264/AVC video packetizer).
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` — `modules/packetizer/h264.c` (and accompanying H.264 NAL/slice/SEI/helper headers)
//! - Original copyright: Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! - Original authors: Laurent Aimar, Eric Petit, Gildas Bazin, Derk-Jan Hartman
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

#![allow(dead_code)]

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for H.264/AVC (`'h' '2' '6' '4'`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for MP4/MKV length-prefixed AVC (`'a' 'v' 'c' '1'`).
pub const VLC_FOURCC_AVC1: VlcFourcc = VlcFourcc::from_bytes(*b"avc1");
/// FourCC for CEA-708/608 GA94 closed-caption payload (`'G' 'A' '9' '4'`).
pub const VLC_FOURCC_GA94: VlcFourcc = VlcFourcc::from_bytes(*b"GA94");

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

pub const BLOCK_FLAG_PRIVATE_MASK: u32 = 0xff00_0000;
pub const BLOCK_FLAG_PRIVATE_SHIFT: u32 = 24;

// Private packetizer flags from `modules/packetizer/h264.c`.
const BLOCK_FLAG_PRIVATE_AUD: u32 = 1 << BLOCK_FLAG_PRIVATE_SHIFT;
const BLOCK_FLAG_PRIVATE_SEI: u32 = 2 << BLOCK_FLAG_PRIVATE_SHIFT;
const BLOCK_FLAG_DROP: u32 = 4 << BLOCK_FLAG_PRIVATE_SHIFT;

// Annex B start codes from `modules/packetizer/hxxx_nal.h`.
pub const ANNEXB_STARTCODE4: [u8; 4] = [0x00, 0x00, 0x00, 0x01];
pub const ANNEXB_STARTCODE3: [u8; 3] = [0x00, 0x00, 0x01];

// H.264 profile constants from `modules/packetizer/h264_nal.h`.
pub const PROFILE_H264_BASELINE: u8 = 66;
pub const PROFILE_H264_MAIN: u8 = 77;
pub const PROFILE_H264_EXTENDED: u8 = 88;
pub const PROFILE_H264_HIGH: u8 = 100;
pub const PROFILE_H264_HIGH_10: u8 = 110;
pub const PROFILE_H264_HIGH_422: u8 = 122;
pub const PROFILE_H264_HIGH_444: u8 = 144;
pub const PROFILE_H264_HIGH_444_PREDICTIVE: u8 = 244;
pub const PROFILE_H264_CAVLC_INTRA: u8 = 44;
pub const PROFILE_H264_SVC_BASELINE: u8 = 83;
pub const PROFILE_H264_SVC_HIGH: u8 = 86;
pub const PROFILE_H264_MVC_STEREO_HIGH: u8 = 128;
pub const PROFILE_H264_MVC_MULTIVIEW_HIGH: u8 = 118;
pub const PROFILE_H264_MFC_HIGH: u8 = 134;
pub const PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH: u8 = 138;
pub const PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH: u8 = 139;

pub const H264_SPS_ID_MAX: usize = 31;
pub const H264_PPS_ID_MAX: usize = 255;
pub const H264_SPSEXT_ID_MAX: usize = H264_SPS_ID_MAX;
pub const H264_MAX_NUM_SPS: usize = H264_SPS_ID_MAX + 1;
pub const H264_MAX_NUM_PPS: usize = H264_PPS_ID_MAX + 1;
pub const H264_MAX_NUM_SPSEXT: usize = H264_SPSEXT_ID_MAX + 1;
pub const H264_MIN_AVCC_SIZE: usize = 7;

const fn h264_constraint_set_flag(n: u8) -> u8 {
    0x80 >> n
}

/// H.264 NAL unit types (`enum h264_nal_unit_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(u8)]
pub enum H264NalUnitType {
    Unknown = 0,
    Slice = 1,
    SliceDpa = 2,
    SliceDpb = 3,
    SliceDpc = 4,
    SliceIdr = 5,
    Sei = 6,
    Sps = 7,
    Pps = 8,
    AuDelimiter = 9,
    EndOfSeq = 10,
    EndOfStream = 11,
    FillerData = 12,
    SpsExt = 13,
    Prefix = 14,
    SubsetSps = 15,
    DepthPs = 16,
    Reserved17 = 17,
    Reserved18 = 18,
    SliceWp = 19,
    SliceExt = 20,
    Slice3dExt = 21,
    Reserved22 = 22,
    Reserved23 = 23,
    /// Unspecified / application NAL types (24..=31).
    Unspecified(u8),
}

impl H264NalUnitType {
    pub const fn from_nal_byte(byte: u8) -> Self {
        match byte & 0x1f {
            0 => Self::Unknown,
            1 => Self::Slice,
            2 => Self::SliceDpa,
            3 => Self::SliceDpb,
            4 => Self::SliceDpc,
            5 => Self::SliceIdr,
            6 => Self::Sei,
            7 => Self::Sps,
            8 => Self::Pps,
            9 => Self::AuDelimiter,
            10 => Self::EndOfSeq,
            11 => Self::EndOfStream,
            12 => Self::FillerData,
            13 => Self::SpsExt,
            14 => Self::Prefix,
            15 => Self::SubsetSps,
            16 => Self::DepthPs,
            17 => Self::Reserved17,
            18 => Self::Reserved18,
            19 => Self::SliceWp,
            20 => Self::SliceExt,
            21 => Self::Slice3dExt,
            22 => Self::Reserved22,
            23 => Self::Reserved23,
            v => Self::Unspecified(v),
        }
    }

    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::Slice => 1,
            Self::SliceDpa => 2,
            Self::SliceDpb => 3,
            Self::SliceDpc => 4,
            Self::SliceIdr => 5,
            Self::Sei => 6,
            Self::Sps => 7,
            Self::Pps => 8,
            Self::AuDelimiter => 9,
            Self::EndOfSeq => 10,
            Self::EndOfStream => 11,
            Self::FillerData => 12,
            Self::SpsExt => 13,
            Self::Prefix => 14,
            Self::SubsetSps => 15,
            Self::DepthPs => 16,
            Self::Reserved17 => 17,
            Self::Reserved18 => 18,
            Self::SliceWp => 19,
            Self::SliceExt => 20,
            Self::Slice3dExt => 21,
            Self::Reserved22 => 22,
            Self::Reserved23 => 23,
            Self::Unspecified(v) => v,
        }
    }
}

/// Extract the H.264 NAL unit type from the first byte of a NAL header (`h264_getNALType`).
#[inline]
pub const fn h264_get_nal_type(nal_header: u8) -> H264NalUnitType {
    H264NalUnitType::from_nal_byte(nal_header)
}

/// H.264 slice type (`enum h264_slice_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum H264SliceType {
    P = 0,
    B = 1,
    I = 2,
    Sp = 3,
    Si = 4,
    #[default]
    Unknown = 5,
}

impl H264SliceType {
    pub const fn from_raw(v: u32) -> Option<Self> {
        if v > 9 {
            return None;
        }
        match v % 5 {
            0 => Some(Self::P),
            1 => Some(Self::B),
            2 => Some(Self::I),
            3 => Some(Self::Sp),
            4 => Some(Self::Si),
            _ => None,
        }
    }
}

/// Video color primaries (`video_color_primaries_t`).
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

/// Video transfer function (`video_transfer_func_t`).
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

/// Video color space (`video_color_space_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Video color range (`video_color_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorRange {
    #[default]
    Undef,
    Full,
    Limited,
}

/// Video multiview mode (`video_multiview_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoMultiviewMode {
    #[default]
    Mode2d,
    StereoSbs,
    StereoTb,
    StereoRow,
    StereoCol,
    StereoFrame,
    StereoCheckerboard,
}

fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::Fcc1953,
        5 | 22 => VideoColorPrimaries::Bt601_625,
        6 | 7 => VideoColorPrimaries::Bt601_525,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        _ => VideoColorPrimaries::Undef,
    }
}

fn iso_23001_8_tc_to_vlc_xfer(v: u8) -> VideoTransferFunc {
    match v {
        1 | 6 | 14 | 15 => VideoTransferFunc::Bt709,
        4 => VideoTransferFunc::Bt470M,
        5 => VideoTransferFunc::Bt470Bg,
        7 => VideoTransferFunc::Smpte240,
        8 => VideoTransferFunc::Linear,
        13 => VideoTransferFunc::Srgb,
        16 => VideoTransferFunc::SmpteSt2084,
        18 => VideoTransferFunc::Hlg,
        _ => VideoTransferFunc::Undef,
    }
}

fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Video elementary stream format subset used by `h264.c`.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct VideoFormat {
    pub x_offset: u32,
    pub y_offset: u32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
    pub color_range: VideoColorRange,
    pub multiview_mode: VideoMultiviewMode,
}

/// Elementary stream format (`es_format_t`) subset used by `h264.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_H264,
            original_fourcc: VlcFourcc::default(),
            profile: -1,
            level: -1,
            packetized: false,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }
}

/// Closed-caption channel descriptor (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u8,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

/// Closed-caption data buffer (`cc_data_t` / `cc_storage_t`).
#[derive(Debug, Clone, Default)]
struct CcBuffer {
    data: Vec<u8>,
    b_reorder: bool,
    i_608_channels: u8,
    i_708_channels: u64,
}

impl CcBuffer {
    fn flush(&mut self) {
        self.data.clear();
        self.b_reorder = false;
        self.i_608_channels = 0;
        self.i_708_channels = 0;
    }

    fn extract_ga94(&mut self, b_top_field_first: bool, payload: &[u8]) {
        if payload.len() < 2 {
            return;
        }
        let cc_count = (payload[0] & 0x1f) as usize;
        // payload[1] is em_data / reserved; each cc_data tuple is 3 bytes
        let tuples = &payload[2..];
        let avail = tuples.len() / 3;
        let count = cc_count.min(avail);
        if count == 0 {
            return;
        }
        self.b_reorder = true;
        for i in 0..count {
            let chunk = &tuples[i * 3..i * 3 + 3];
            let cc_valid = (chunk[0] & 0x04) != 0;
            let cc_type = chunk[0] & 0x03;
            if cc_valid {
                match cc_type {
                    0 | 1 => {
                        let field_idx = if b_top_field_first { cc_type } else { cc_type ^ 1 };
                        self.i_608_channels |= 1 << (field_idx & 0x03);
                    }
                    2 | 3 => {
                        self.i_708_channels |= 1;
                    }
                    _ => {}
                }
            }
            self.data.extend_from_slice(chunk);
        }
    }
}

/// Storage for CEA-608/708 closed captions extracted from H.264 SEI (`cc_storage_t`).
#[derive(Debug, Clone, Default)]
pub struct CcStorage {
    flags: u32,
    dts: VlcTick,
    pts: VlcTick,
    current: CcBuffer,
    next: CcBuffer,
}

impl CcStorage {
    pub fn new() -> Self {
        Self {
            flags: 0,
            dts: VLC_TICK_INVALID,
            pts: VLC_TICK_INVALID,
            current: CcBuffer::default(),
            next: CcBuffer::default(),
        }
    }

    pub fn reset(&mut self) {
        self.next.flush();
    }

    pub fn append(&mut self, b_top_field_first: bool, data: &[u8]) {
        self.next.extract_ga94(b_top_field_first, data);
    }

    pub fn commit(&mut self, pic: &VlcFrame) {
        self.pts = pic.pts;
        self.dts = pic.dts;
        self.flags = pic.flags;
        self.current = std::mem::take(&mut self.next);
    }

    pub fn get_current(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        if !self.current.b_reorder && self.current.data.is_empty() {
            return None;
        }
        let mut frame = VlcFrame::new(std::mem::take(&mut self.current.data));
        let ts = if self.current.b_reorder { self.pts } else { self.dts };
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.flags & BLOCK_FLAG_TYPE_MASK;
        let desc = DecoderCcDesc {
            i_608_channels: self.current.i_608_channels,
            i_708_channels: self.current.i_708_channels,
            i_reorder_depth: if self.current.b_reorder { 4 } else { -1 },
        };
        self.current.flush();
        Some((frame, desc))
    }
}

/// Error-free timestamp accumulator (`date_t` from `include/vlc_tick.h` / `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    pub fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num == 0 || divider_num == 0 {
            return;
        }
        let scaled = (self.remainder as u64)
            .saturating_mul(divider_num as u64)
            / (self.divider_num as u64);
        self.remainder = scaled as u32;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub const fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128)
            * (CLOCK_FREQ as i128)
            * (self.divider_den as i128);
        let num = self.divider_num as i128;
        let quot = (dividend / num) as i64;
        let rem = (dividend % num) as u32;
        self.date = self.date.saturating_add(quot);
        let new_rem = (self.remainder as u64) + (rem as u64);
        if new_rem >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.remainder = (new_rem - self.divider_num as u64) as u32;
        } else {
            self.remainder = new_rem as u32;
        }
        self.date
    }

    pub fn decrement(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (nb_samples as i128)
            * (CLOCK_FREQ as i128)
            * (self.divider_den as i128);
        let num = self.divider_num as i128;
        let quot = (dividend / num) as i64;
        let rem_adjust = (dividend % num) as u32;
        self.date = self.date.saturating_sub(quot);
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            self.remainder = self.remainder + self.divider_num - rem_adjust;
        } else {
            self.remainder -= rem_adjust;
        }
        self.date
    }
}

/// Bitstream reader with optional H.264/H.265 emulation-prevention-three-byte (`00 00 03`) removal.
struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_pos: u8, // 0..8 within current byte (MSB first)
    strip_ep3b: bool,
    ep3b_zeros: u8,
    logical_bytes_consumed: usize,
    error: bool,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8], strip_ep3b: bool) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
            strip_ep3b,
            ep3b_zeros: 0,
            logical_bytes_consumed: 0,
            error: false,
        }
    }

    fn current_byte(&self) -> Option<u8> {
        self.data.get(self.byte_pos).copied()
    }

    fn advance_one_byte(&mut self) {
        if self.byte_pos >= self.data.len() {
            self.error = true;
            return;
        }
        if self.strip_ep3b {
            let b = self.data[self.byte_pos];
            if b == 0 {
                self.ep3b_zeros = self.ep3b_zeros.saturating_add(1).min(2);
            } else {
                self.ep3b_zeros = 0;
            }
            self.byte_pos += 1;
            self.logical_bytes_consumed += 1;
            // Skip 0x03 if preceded by two 0x00 bytes and not at end of NAL
            if self.ep3b_zeros >= 2
                && self.byte_pos + 1 < self.data.len()
                && self.data[self.byte_pos] == 0x03
            {
                self.byte_pos += 1;
                self.ep3b_zeros = 0;
            }
        } else {
            self.byte_pos += 1;
            self.logical_bytes_consumed += 1;
        }
    }

    fn eof(&self) -> bool {
        self.byte_pos >= self.data.len()
    }

    fn bit_offset(&self) -> usize {
        self.logical_bytes_consumed * 8 + self.bit_pos as usize
    }

    fn read1(&mut self) -> u32 {
        let Some(b) = self.current_byte() else {
            self.error = true;
            return 0;
        };
        let bit = ((b >> (7 - self.bit_pos)) & 1) as u32;
        self.bit_pos += 1;
        if self.bit_pos == 8 {
            self.bit_pos = 0;
            self.advance_one_byte();
        }
        bit
    }

    fn read(&mut self, n: u8) -> u32 {
        if n == 0 {
            return 0;
        }
        let mut val = 0u32;
        for _ in 0..n {
            val = (val << 1) | self.read1();
        }
        val
    }

    fn skip(&mut self, n: usize) {
        for _ in 0..n {
            self.read1();
            if self.error {
                return;
            }
        }
    }

    fn read_ue(&mut self) -> u32 {
        if self.eof() {
            self.error = true;
            return 0;
        }
        let mut leading_zeros = 0u32;
        while self.read1() == 0 {
            leading_zeros += 1;
            if leading_zeros >= 31 || self.error {
                self.error = true;
                return 0;
            }
        }
        if self.error || leading_zeros == 0 {
            return 0;
        }
        let suffix = self.read(leading_zeros as u8);
        ((1u32 << leading_zeros) - 1).saturating_add(suffix)
    }

    fn read_se(&mut self) -> i32 {
        let ue = self.read_ue();
        let val = ((ue + 1) >> 1) as i32;
        if (ue & 1) == 0 { -val } else { val }
    }
}

/// Strips any Annex B start code (`[0x00] 0x00 0x00 0x01`) from `data`.
pub fn hxxx_strip_annexb_startcode(data: &[u8]) -> Option<&[u8]> {
    let mut bitflow: u32 = 0;
    let mut idx = 0;
    while idx < data.len() && data[idx] <= 1 {
        let is_zero = u32::from(data[idx] == 0);
        bitflow = (bitflow << 1) | is_zero;
        idx += 1;
        if (bitflow & 0x01) == 0 {
            if (bitflow & 0x06) == 0x06 {
                return Some(&data[idx..]);
            }
            return None;
        }
    }
    None
}

/// Finds the byte index of the first Annex B 3-byte start code (`0x00 0x00 0x01`).
pub fn startcode_find_annexb(data: &[u8]) -> Option<usize> {
    if data.len() < 3 {
        return None;
    }
    data.windows(3).position(|w| w == ANNEXB_STARTCODE3)
}

/// Checks if `extra` is a valid AVCDecoderConfigurationRecord (`h264_isavcC`).
pub fn h264_is_avcc(buf: &[u8]) -> bool {
    buf.len() >= H264_MIN_AVCC_SIZE && buf[0] != 0x00 && buf[1] != 0x00
}

/// Converts an AVCDecoderConfigurationRecord (`avcC`) into Annex B SPS/PPS NAL bytes (`h264_avcC_to_AnnexB_NAL`).
pub fn h264_avcc_to_annexb_nal(buf: &[u8]) -> Option<(Vec<u8>, u8)> {
    if buf.len() < H264_MIN_AVCC_SIZE {
        return None;
    }
    let nal_length_size = (buf[4] & 0x03) + 1;
    let mut cursor = &buf[5..];
    let mut total_size = 0usize;

    // Pass 1: validate and compute total Annex B size
    for j in 0..2 {
        if cursor.is_empty() {
            return None;
        }
        let mask = if j == 0 { 0x1f } else { 0xff };
        let count = (cursor[0] & mask) as usize;
        cursor = &cursor[1..];
        for _ in 0..count {
            if cursor.len() < 2 {
                return None;
            }
            let nal_size = u16::from_be_bytes([cursor[0], cursor[1]]) as usize;
            cursor = &cursor[2..];
            if nal_size > cursor.len() {
                return None;
            }
            total_size += 4 + nal_size;
            cursor = &cursor[nal_size..];
        }
        if j == 0 && cursor.is_empty() {
            return None;
        }
    }

    // Pass 2: emit Annex B NALs
    let mut out = Vec::with_capacity(total_size);
    let mut cursor = &buf[5..];
    for j in 0..2 {
        let mask = if j == 0 { 0x1f } else { 0xff };
        let count = (cursor[0] & mask) as usize;
        cursor = &cursor[1..];
        for _ in 0..count {
            let nal_size = u16::from_be_bytes([cursor[0], cursor[1]]) as usize;
            cursor = &cursor[2..];
            out.extend_from_slice(&ANNEXB_STARTCODE4);
            out.extend_from_slice(&cursor[..nal_size]);
            cursor = &cursor[nal_size..];
        }
    }

    Some((out, nal_length_size))
}

/// Extracts SPS/PPS/SPSEXT ID from a stripped NAL buffer (`h264_get_xps_id`).
pub fn h264_get_xps_id(nal: &[u8]) -> Option<usize> {
    if nal.len() < 2 {
        return None;
    }
    let (offset, max_id) = match h264_get_nal_type(nal[0]) {
        H264NalUnitType::Sps => (1 + 3, H264_SPS_ID_MAX),
        H264NalUnitType::Pps => (1, H264_PPS_ID_MAX),
        H264NalUnitType::SpsExt => (1, H264_SPSEXT_ID_MAX),
        _ => return None,
    };
    if nal.len() <= offset {
        return None;
    }
    let mut br = BitReader::new(&nal[offset..], false);
    let id = br.read_ue() as usize;
    if br.error || id > max_id {
        None
    } else {
        Some(id)
    }
}

/// Decoded H.264 Sequence Parameter Set (`h264_sequence_parameter_set_t`).
#[derive(Debug, Clone, Default)]
pub struct H264Sps {
    pub id: u8,
    pub profile: u8,
    pub level: u8,
    pub constraint_set_flags: u8,
    pub chroma_idc: u8,
    pub bit_depth_luma: u8,
    pub bit_depth_chroma: u8,
    pub separate_colour_planes_flag: bool,
    pub pic_width_in_mbs_minus1: u32,
    pub pic_height_in_map_units_minus1: u32,
    pub frame_crop_left: u32,
    pub frame_crop_right: u32,
    pub frame_crop_top: u32,
    pub frame_crop_bottom: u32,
    pub frame_mbs_only_flag: bool,
    pub mb_adaptive_frame_field_flag: bool,
    pub log2_max_frame_num: u32,
    pub pic_order_cnt_type: u32,
    pub delta_pic_order_always_zero_flag: bool,
    pub offset_for_non_ref_pic: i32,
    pub offset_for_top_to_bottom_field: i32,
    pub num_ref_frames_in_pic_order_cnt_cycle: u32,
    pub offset_for_ref_frame: Vec<i32>,
    pub log2_max_pic_order_cnt_lsb: u32,
    pub vui_parameters_present_flag: bool,
    pub sar_num: u32,
    pub sar_den: u32,
    pub full_range: bool,
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coefficients: u8,
    pub timing_info_present_flag: bool,
    pub num_units_in_tick: u32,
    pub time_scale: u32,
    pub fixed_frame_rate: bool,
    pub pic_struct_present_flag: bool,
    pub hrd_parameters_present_flag: bool,
    pub cpb_removal_delay_length_minus1: u8,
    pub dpb_output_delay_length_minus1: u8,
    pub bitstream_restriction_flag: bool,
    pub max_num_reorder_frames: u8,
    pub max_dec_frame_buffering: u8,
}

impl H264Sps {
    pub fn decode(nal: &[u8], escaped: bool) -> Option<Self> {
        if nal.is_empty() {
            return None;
        }
        let mut br = BitReader::new(&nal[1..], escaped);
        let mut sps = Self::default();
        let profile_idc = br.read(8) as u8;
        sps.profile = profile_idc;
        sps.constraint_set_flags = br.read(8) as u8;
        sps.level = br.read(8) as u8;
        let sps_id = br.read_ue();
        if sps_id > H264_SPS_ID_MAX as u32 {
            return None;
        }
        sps.id = sps_id as u8;

        let is_high_profile = matches!(
            profile_idc,
            PROFILE_H264_HIGH
                | PROFILE_H264_HIGH_10
                | PROFILE_H264_HIGH_422
                | PROFILE_H264_HIGH_444
                | PROFILE_H264_HIGH_444_PREDICTIVE
                | PROFILE_H264_CAVLC_INTRA
                | PROFILE_H264_SVC_BASELINE
                | PROFILE_H264_SVC_HIGH
                | PROFILE_H264_MVC_MULTIVIEW_HIGH
                | PROFILE_H264_MVC_STEREO_HIGH
                | PROFILE_H264_MVC_MULTIVIEW_DEPTH_HIGH
                | PROFILE_H264_MVC_ENHANCED_MULTIVIEW_DEPTH_HIGH
                | PROFILE_H264_MFC_HIGH
        );

        if is_high_profile {
            let chroma = br.read_ue();
            if chroma > 3 {
                return None;
            }
            sps.chroma_idc = chroma as u8;
            if sps.chroma_idc == 3 {
                sps.separate_colour_planes_flag = br.read1() != 0;
            }
            let luma_minus8 = br.read_ue();
            if luma_minus8 > 6 {
                return None;
            }
            sps.bit_depth_luma = (luma_minus8 + 8) as u8;
            let chroma_minus8 = br.read_ue();
            if chroma_minus8 > 6 {
                return None;
            }
            sps.bit_depth_chroma = (chroma_minus8 + 8) as u8;
            br.skip(1); // qpprime_y_zero_transform_bypass_flag
            if br.read1() != 0 {
                let count = if sps.chroma_idc != 3 { 8 } else { 12 };
                for i in 0..count {
                    if br.read1() == 0 {
                        continue;
                    }
                    let list_size = if i < 6 { 16 } else { 64 };
                    let mut last_scale = 8i32;
                    let mut next_scale = 8i32;
                    for _ in 0..list_size {
                        if next_scale != 0 {
                            let delta = br.read_se();
                            if !(-128..=127).contains(&delta) {
                                return None;
                            }
                            next_scale = (last_scale + delta + 256) % 256;
                        }
                        if next_scale != 0 {
                            last_scale = next_scale;
                        }
                    }
                }
            }
        } else {
            sps.chroma_idc = 1;
            sps.bit_depth_luma = 8;
            sps.bit_depth_chroma = 8;
        }

        sps.log2_max_frame_num = br.read_ue().min(12);
        sps.pic_order_cnt_type = br.read_ue();
        if sps.pic_order_cnt_type > 2 {
            return None;
        }
        if sps.pic_order_cnt_type == 0 {
            sps.log2_max_pic_order_cnt_lsb = br.read_ue().min(12);
        } else if sps.pic_order_cnt_type == 1 {
            sps.delta_pic_order_always_zero_flag = br.read1() != 0;
            sps.offset_for_non_ref_pic = br.read_se();
            sps.offset_for_top_to_bottom_field = br.read_se();
            sps.num_ref_frames_in_pic_order_cnt_cycle = br.read_ue();
            if sps.num_ref_frames_in_pic_order_cnt_cycle > 255 {
                return None;
            }
            sps.offset_for_ref_frame = Vec::with_capacity(sps.num_ref_frames_in_pic_order_cnt_cycle as usize);
            for _ in 0..sps.num_ref_frames_in_pic_order_cnt_cycle {
                sps.offset_for_ref_frame.push(br.read_se());
            }
        }

        if br.read_ue() > 16 {
            return None;
        }
        br.skip(1); // gaps_in_frame_num_value_allowed_flag

        sps.pic_width_in_mbs_minus1 = br.read_ue();
        sps.pic_height_in_map_units_minus1 = br.read_ue();
        sps.frame_mbs_only_flag = br.read1() != 0;
        if !sps.frame_mbs_only_flag {
            sps.mb_adaptive_frame_field_flag = br.read1() != 0;
        }
        br.skip(1); // direct_8x8_inference_flag

        if br.read1() != 0 {
            sps.frame_crop_left = br.read_ue();
            sps.frame_crop_right = br.read_ue();
            sps.frame_crop_top = br.read_ue();
            sps.frame_crop_bottom = br.read_ue();
        }

        sps.vui_parameters_present_flag = br.read1() != 0;
        if sps.vui_parameters_present_flag {
            sps.colour_primaries = 2; // ISO_23001_8_CP_UNSPECIFIED
            sps.transfer_characteristics = 2;
            sps.matrix_coefficients = 2;

            if br.read1() != 0 {
                const SAR_TABLE: [(u32, u32); 17] = [
                    (0, 0),
                    (1, 1),
                    (12, 11),
                    (10, 11),
                    (16, 11),
                    (40, 33),
                    (24, 11),
                    (20, 11),
                    (32, 11),
                    (80, 33),
                    (18, 11),
                    (15, 11),
                    (64, 33),
                    (160, 99),
                    (4, 3),
                    (3, 2),
                    (2, 1),
                ];
                let sar_idx = br.read(8) as usize;
                let (w, h) = if sar_idx < SAR_TABLE.len() {
                    SAR_TABLE[sar_idx]
                } else if sar_idx == 255 {
                    (br.read(16), br.read(16))
                } else {
                    (0, 0)
                };
                if w != 0 && h != 0 {
                    sps.sar_num = w;
                    sps.sar_den = h;
                } else {
                    sps.sar_num = 1;
                    sps.sar_den = 1;
                }
            }

            if br.read1() != 0 {
                br.skip(1); // overscan_appropriate_flag
            }
            if br.read1() != 0 {
                br.skip(3); // video_format
                sps.full_range = br.read1() != 0;
                if br.read1() != 0 {
                    sps.colour_primaries = br.read(8) as u8;
                    sps.transfer_characteristics = br.read(8) as u8;
                    sps.matrix_coefficients = br.read(8) as u8;
                }
            }
            if br.read1() != 0 {
                let _ = br.read_ue();
                let _ = br.read_ue();
            }
            sps.timing_info_present_flag = br.read1() != 0;
            if sps.timing_info_present_flag {
                sps.num_units_in_tick = br.read(32);
                sps.time_scale = br.read(32);
                sps.fixed_frame_rate = br.read1() != 0;
            }
            sps.hrd_parameters_present_flag = false;
            for _ in 0..2 {
                if br.read1() != 0 {
                    sps.hrd_parameters_present_flag = true;
                    let count = br.read_ue().saturating_add(1);
                    if count > 31 {
                        return None;
                    }
                    br.skip(8);
                    for _ in 0..count {
                        let _ = br.read_ue();
                        let _ = br.read_ue();
                        br.skip(1);
                        if br.error {
                            return None;
                        }
                    }
                    br.skip(5);
                    sps.cpb_removal_delay_length_minus1 = br.read(5) as u8;
                    sps.dpb_output_delay_length_minus1 = br.read(5) as u8;
                    br.skip(5);
                }
            }
            if sps.hrd_parameters_present_flag {
                br.skip(1);
            }
            sps.pic_struct_present_flag = br.read1() != 0;
            sps.bitstream_restriction_flag = br.read1() != 0;
            if sps.bitstream_restriction_flag {
                br.skip(1);
                let _ = br.read_ue();
                let _ = br.read_ue();
                let _ = br.read_ue();
                let _ = br.read_ue();
                sps.max_num_reorder_frames = br.read_ue() as u8;
                sps.max_dec_frame_buffering = br.read_ue() as u8;
            }
        }

        if br.error { None } else { Some(sps) }
    }

    pub fn max_frame_num(&self) -> u32 {
        1u32 << (self.log2_max_frame_num + 4)
    }

    pub fn picture_size(&self) -> Option<(u32, u32, u32, u32, u32, u32)> {
        let mut crop_unit_x = 1u32;
        let mut crop_unit_y = 2u32 - u32::from(self.frame_mbs_only_flag);
        if !self.separate_colour_planes_flag && self.chroma_idc > 0 {
            let sub_w = if self.chroma_idc > 2 { 1 } else { 2 };
            let sub_h = if self.chroma_idc > 1 { 1 } else { 2 };
            crop_unit_x *= sub_w;
            crop_unit_y *= sub_h;
        }
        let w = 16u32.checked_mul(self.pic_width_in_mbs_minus1.checked_add(1)?)?;
        let h = 16u32
            .checked_mul(self.pic_height_in_map_units_minus1.checked_add(1)?)?
            .checked_mul(2 - u32::from(self.frame_mbs_only_flag))?;

        let offset_w = self
            .frame_crop_left
            .checked_add(self.frame_crop_right)?
            .checked_mul(crop_unit_x)?;
        let ox = self.frame_crop_left.checked_mul(crop_unit_x)?;

        let offset_h = self
            .frame_crop_bottom
            .checked_add(self.frame_crop_top)?
            .checked_mul(crop_unit_y)?;
        let oy = self.frame_crop_top.checked_mul(crop_unit_y)?;

        if w < offset_w || h < offset_h {
            return None;
        }
        Some((ox, oy, w, h, w - offset_w, h - offset_h))
    }

    pub fn frame_rate(&self) -> Option<(u32, u32)> {
        if !self.vui_parameters_present_flag || self.num_units_in_tick == 0 || self.time_scale <= 1 {
            None
        } else {
            Some((self.time_scale, self.num_units_in_tick))
        }
    }

    pub fn aspect_ratio(&self) -> Option<(u32, u32)> {
        if self.sar_num == 0 || self.sar_den == 0 {
            None
        } else {
            Some((self.sar_num, self.sar_den))
        }
    }

    pub fn colorimetry(&self) -> Option<(VideoColorPrimaries, VideoTransferFunc, VideoColorSpace, VideoColorRange)> {
        if !self.vui_parameters_present_flag {
            return None;
        }
        Some((
            iso_23001_8_cp_to_vlc_primaries(self.colour_primaries),
            iso_23001_8_tc_to_vlc_xfer(self.transfer_characteristics),
            iso_23001_8_mc_to_vlc_coeffs(self.matrix_coefficients),
            if self.full_range {
                VideoColorRange::Full
            } else {
                VideoColorRange::Limited
            },
        ))
    }
}

/// Decoded H.264 Picture Parameter Set (`h264_picture_parameter_set_t`).
#[derive(Debug, Clone, Default)]
pub struct H264Pps {
    pub id: u8,
    pub sps_id: u8,
    pub pic_order_present_flag: bool,
    pub redundant_pic_present_flag: bool,
    pub weighted_pred_flag: bool,
    pub weighted_bipred_idc: u8,
    pub num_ref_idx_l01_default_active_minus1: [u32; 2],
}

impl H264Pps {
    pub fn decode(nal: &[u8], escaped: bool) -> Option<Self> {
        if nal.is_empty() {
            return None;
        }
        let mut br = BitReader::new(&nal[1..], escaped);
        let pps_id = br.read_ue();
        let sps_id = br.read_ue();
        if pps_id > H264_PPS_ID_MAX as u32 || sps_id > H264_SPS_ID_MAX as u32 {
            return None;
        }
        let mut pps = Self {
            id: pps_id as u8,
            sps_id: sps_id as u8,
            ..Self::default()
        };
        br.skip(1); // entropy_coding_mode_flag
        pps.pic_order_present_flag = br.read1() != 0;

        let num_slice_groups_minus1 = br.read_ue();
        if num_slice_groups_minus1 > 7 {
            return None;
        }
        if num_slice_groups_minus1 > 0 {
            let slice_group_map_type = br.read_ue();
            if slice_group_map_type == 0 {
                for _ in 0..=num_slice_groups_minus1 {
                    let _ = br.read_ue();
                }
            } else if slice_group_map_type == 2 {
                for _ in 0..num_slice_groups_minus1 {
                    let _ = br.read_ue();
                    let _ = br.read_ue();
                }
            } else if (3..=5).contains(&slice_group_map_type) {
                let _ = br.read1();
                let _ = br.read_ue();
            } else if slice_group_map_type == 6 {
                let pic_size_in_map_units = br.read_ue().saturating_add(1) as usize;
                const CEIL_LOG2: [usize; 8] = [0, 1, 2, 2, 3, 3, 3, 3];
                let bits = CEIL_LOG2[num_slice_groups_minus1 as usize];
                br.skip(bits.saturating_mul(pic_size_in_map_units));
            }
        }

        pps.num_ref_idx_l01_default_active_minus1[0] = br.read_ue();
        pps.num_ref_idx_l01_default_active_minus1[1] = br.read_ue();
        if pps.num_ref_idx_l01_default_active_minus1[0] > 31
            || pps.num_ref_idx_l01_default_active_minus1[1] > 31
        {
            return None;
        }
        pps.weighted_pred_flag = br.read1() != 0;
        pps.weighted_bipred_idc = br.read(2) as u8;
        let _ = br.read_se();
        let _ = br.read_se();
        let _ = br.read_se();
        br.skip(1);
        br.skip(1);
        pps.redundant_pic_present_flag = br.read1() != 0;
        if br.error { None } else { Some(pps) }
    }
}

/// Decoded H.264 Slice Header (`h264_slice_t`).
#[derive(Debug, Clone, Default)]
pub struct H264Slice {
    pub nal_type: u8,
    pub nal_ref_idc: u8,
    pub slice_type: H264SliceType,
    pub pic_parameter_set_id: u32,
    pub frame_num: u32,
    pub field_pic_flag: bool,
    pub bottom_field_flag: bool,
    pub idr_pic_id: u32,
    pub pic_order_cnt_type: u32,
    pub pic_order_cnt_lsb: i32,
    pub delta_pic_order_cnt_bottom: i32,
    pub delta_pic_order_cnt0: i32,
    pub delta_pic_order_cnt1: i32,
    pub no_output_of_prior_pics_flag: bool,
    pub has_mmco5: bool,
}

impl H264Slice {
    pub fn copy_idr_id_from(&mut self, src: Option<&Self>) {
        if let Some(prev) = src
            && prev.nal_type == H264NalUnitType::SliceIdr.as_u8()
        {
            self.idr_pic_id = prev.idr_pic_id;
        }
    }

    pub fn is_first_vcl_nal_unit(prev: Option<&Self>, cur: &Self) -> bool {
        let Some(prev) = prev else {
            return true;
        };
        if cur.frame_num != prev.frame_num
            || cur.pic_parameter_set_id != prev.pic_parameter_set_id
            || cur.field_pic_flag != prev.field_pic_flag
            || (cur.nal_ref_idc != 0) != (prev.nal_ref_idc != 0)
        {
            return true;
        }
        if cur.field_pic_flag && cur.bottom_field_flag != prev.bottom_field_flag {
            return true;
        }
        if cur.pic_order_cnt_type == prev.pic_order_cnt_type {
            if cur.pic_order_cnt_type == 0
                && (cur.pic_order_cnt_lsb != prev.pic_order_cnt_lsb
                    || cur.delta_pic_order_cnt_bottom != prev.delta_pic_order_cnt_bottom)
            {
                return true;
            } else if cur.pic_order_cnt_type == 1
                && (cur.delta_pic_order_cnt0 != prev.delta_pic_order_cnt0
                    || cur.delta_pic_order_cnt1 != prev.delta_pic_order_cnt1)
            {
                return true;
            }
        }
        if (cur.nal_type == H264NalUnitType::SliceIdr.as_u8()
            || prev.nal_type == H264NalUnitType::SliceIdr.as_u8())
            && (cur.nal_type != prev.nal_type || cur.idr_pic_id != prev.idr_pic_id)
        {
            return true;
        }
        false
    }

    pub fn can_swap_pts_with_dts(&self, sps: &H264Sps) -> bool {
        if self.nal_ref_idc == 0 && self.slice_type == H264SliceType::B {
            true
        } else if sps.vui_parameters_present_flag {
            sps.max_num_reorder_frames == 0
        } else {
            sps.profile == PROFILE_H264_CAVLC_INTRA
        }
    }
}

/// POC tracking context (`h264_poc_context_t`).
#[derive(Debug, Clone, Default)]
pub struct H264PocContext {
    pub prev_pic_order_cnt_lsb: i32,
    pub prev_pic_order_cnt_msb: i32,
    pub prev_frame_num: u32,
    pub prev_frame_num_offset: u32,
    pub prev_ref_picture_tfoc: i32,
    pub prev_ref_picture_is_bottom_field: bool,
    pub prev_ref_picture_has_mmco5: bool,
}

impl H264PocContext {
    pub fn init(&mut self) {
        self.prev_pic_order_cnt_lsb = 0;
        self.prev_pic_order_cnt_msb = 0;
        self.prev_frame_num = 0;
        self.prev_frame_num_offset = 0;
        self.prev_ref_picture_is_bottom_field = false;
        self.prev_ref_picture_has_mmco5 = false;
    }

    pub fn compute_poc(&mut self, sps: &H264Sps, slice: &H264Slice) -> (i32, i32, i32) {
        let mut t_foc = 0i32;
        let mut b_foc = 0i32;

        if sps.pic_order_cnt_type == 0 {
            let max_poc_lsb = 1i32 << (sps.log2_max_pic_order_cnt_lsb + 4);
            if slice.nal_type == H264NalUnitType::SliceIdr.as_u8() {
                self.prev_pic_order_cnt_lsb = 0;
                self.prev_pic_order_cnt_msb = 0;
            } else if self.prev_ref_picture_has_mmco5 {
                self.prev_pic_order_cnt_msb = 0;
                self.prev_pic_order_cnt_lsb = if !self.prev_ref_picture_is_bottom_field {
                    self.prev_ref_picture_tfoc
                } else {
                    0
                };
            }

            let mut poc_msb = self.prev_pic_order_cnt_msb;
            let order_diff = i64::from(slice.pic_order_cnt_lsb) - i64::from(self.prev_pic_order_cnt_lsb);
            let half_max = i64::from(max_poc_lsb) / 2;
            if order_diff < 0 && -order_diff >= half_max {
                poc_msb += max_poc_lsb;
            } else if order_diff > half_max {
                poc_msb -= max_poc_lsb;
            }

            t_foc = poc_msb + slice.pic_order_cnt_lsb;
            b_foc = t_foc;
            if slice.field_pic_flag {
                b_foc += slice.delta_pic_order_cnt_bottom;
            }

            if slice.nal_ref_idc != 0 {
                self.prev_ref_picture_is_bottom_field =
                    slice.field_pic_flag && slice.bottom_field_flag;
                self.prev_ref_picture_has_mmco5 = slice.has_mmco5;
                self.prev_ref_picture_tfoc = t_foc;
                self.prev_pic_order_cnt_lsb = slice.pic_order_cnt_lsb;
                self.prev_pic_order_cnt_msb = poc_msb;
            }
        } else {
            let max_frame_num = 1u32 << (sps.log2_max_frame_num + 4);
            let frame_num_offset = if slice.nal_type == H264NalUnitType::SliceIdr.as_u8() {
                0
            } else if self.prev_frame_num > slice.frame_num {
                self.prev_frame_num_offset.wrapping_add(max_frame_num)
            } else {
                self.prev_frame_num_offset
            };

            if sps.pic_order_cnt_type == 1 {
                let mut abs_frame_num = if sps.num_ref_frames_in_pic_order_cnt_cycle != 0 {
                    frame_num_offset.wrapping_add(slice.frame_num)
                } else {
                    0
                };
                if slice.nal_ref_idc == 0 && abs_frame_num > 0 {
                    abs_frame_num -= 1;
                }
                let mut expected_poc = 0i32;
                if abs_frame_num > 0 {
                    let expected_delta_per_cycle: i32 = sps
                        .offset_for_ref_frame
                        .iter()
                        .take(sps.num_ref_frames_in_pic_order_cnt_cycle as usize)
                        .copied()
                        .fold(0i32, |acc, v| acc.wrapping_add(v));
                    let (cycle_cnt, frame_in_cycle) = if sps.num_ref_frames_in_pic_order_cnt_cycle != 0 {
                        (
                            (abs_frame_num - 1) / sps.num_ref_frames_in_pic_order_cnt_cycle,
                            (abs_frame_num - 1) % sps.num_ref_frames_in_pic_order_cnt_cycle,
                        )
                    } else {
                        (0, 0)
                    };
                    expected_poc = (cycle_cnt as i32).wrapping_mul(expected_delta_per_cycle);
                    for i in 0..=frame_in_cycle as usize {
                        if let Some(&off) = sps.offset_for_ref_frame.get(i) {
                            expected_poc = expected_poc.wrapping_add(off);
                        }
                    }
                }
                if slice.nal_ref_idc == 0 {
                    expected_poc = expected_poc.wrapping_add(sps.offset_for_non_ref_pic);
                }
                t_foc = expected_poc.wrapping_add(slice.delta_pic_order_cnt0);
                if !slice.field_pic_flag {
                    b_foc = t_foc
                        .wrapping_add(sps.offset_for_top_to_bottom_field)
                        .wrapping_add(slice.delta_pic_order_cnt1);
                } else if slice.bottom_field_flag {
                    b_foc = expected_poc
                        .wrapping_add(sps.offset_for_top_to_bottom_field)
                        .wrapping_add(slice.delta_pic_order_cnt0);
                }
            } else if sps.pic_order_cnt_type == 2 {
                let temp_poc = if slice.nal_type == H264NalUnitType::SliceIdr.as_u8() {
                    0u32
                } else if slice.nal_ref_idc == 0 {
                    2 * frame_num_offset.wrapping_add(slice.frame_num) - 1
                } else {
                    2 * frame_num_offset.wrapping_add(slice.frame_num)
                };
                t_foc = temp_poc as i32;
                b_foc = t_foc;
            }

            self.prev_frame_num = slice.frame_num;
            self.prev_frame_num_offset = if slice.has_mmco5 { 0 } else { frame_num_offset };
        }

        let poc = if !slice.field_pic_flag {
            t_foc.min(b_foc)
        } else if slice.bottom_field_flag {
            b_foc
        } else {
            t_foc
        };
        (poc, t_foc, b_foc)
    }
}

fn h264_infer_pic_struct(
    sps: &H264Sps,
    slice: &H264Slice,
    pic_struct: u8,
    t_foc: i32,
    b_foc: i32,
) -> u8 {
    if !sps.pic_struct_present_flag || pic_struct >= 9 {
        if slice.field_pic_flag {
            1 + u8::from(slice.bottom_field_flag)
        } else if t_foc == b_foc {
            0
        } else if t_foc < b_foc {
            3
        } else {
            4
        }
    } else {
        pic_struct
    }
}

pub fn h264_get_num_ts(
    sps: &H264Sps,
    slice: &H264Slice,
    pic_struct: u8,
    t_foc: i32,
    b_foc: i32,
) -> u8 {
    const NUM_CLOCK: [u8; 9] = [2, 1, 1, 2, 2, 3, 3, 4, 6];
    let inferred = h264_infer_pic_struct(sps, slice, pic_struct, t_foc, b_foc);
    NUM_CLOCK[inferred as usize]
}

/// Decodes a slice header from a stripped NAL unit (`h264_decode_slice`).
fn decode_slice<'a, F>(nal: &[u8], get_sps_pps: F) -> Option<(H264Slice, &'a H264Sps, &'a H264Pps)>
where
    F: FnOnce(usize) -> Option<(&'a H264Sps, &'a H264Pps)>,
{
    if nal.len() < 2 {
        return None;
    }
    let mut br = BitReader::new(nal, true);
    br.skip(1);
    let nal_ref_idc = br.read(2) as u8;
    let nal_type = br.read(5) as u8;

    let _first_mb = br.read_ue();
    let raw_slice_type = br.read_ue();
    let slice_type = H264SliceType::from_raw(raw_slice_type)?;

    let pps_id = br.read_ue();
    if pps_id > H264_PPS_ID_MAX as u32 {
        return None;
    }
    let (sps, pps) = get_sps_pps(pps_id as usize)?;

    let mut slice = H264Slice {
        nal_type,
        nal_ref_idc,
        slice_type,
        pic_parameter_set_id: pps_id,
        frame_num: br.read((sps.log2_max_frame_num + 4) as u8),
        pic_order_cnt_type: sps.pic_order_cnt_type,
        ..H264Slice::default()
    };

    if !sps.frame_mbs_only_flag {
        slice.field_pic_flag = br.read1() != 0;
        if slice.field_pic_flag {
            slice.bottom_field_flag = br.read1() != 0;
        }
    }

    if slice.nal_type == H264NalUnitType::SliceIdr.as_u8() {
        slice.idr_pic_id = br.read_ue();
        if slice.idr_pic_id > 65535 {
            return None;
        }
    }

    if sps.pic_order_cnt_type == 0 {
        slice.pic_order_cnt_lsb = br.read((sps.log2_max_pic_order_cnt_lsb + 4) as u8) as i32;
        if pps.pic_order_present_flag && !slice.field_pic_flag {
            slice.delta_pic_order_cnt_bottom = br.read_se();
        }
    } else if sps.pic_order_cnt_type == 1 && !sps.delta_pic_order_always_zero_flag {
        slice.delta_pic_order_cnt0 = br.read_se();
        if pps.pic_order_present_flag && !slice.field_pic_flag {
            slice.delta_pic_order_cnt1 = br.read_se();
        }
    }

    if pps.redundant_pic_present_flag {
        let _ = br.read_ue();
    }

    let mut num_ref_idx_l01 = pps.num_ref_idx_l01_default_active_minus1;
    if raw_slice_type == 1 || raw_slice_type == 6 {
        br.skip(1); // direct_spatial_mv_pred_flag
    }
    if matches!(raw_slice_type, 0 | 5 | 3 | 8 | 1 | 6) && br.read1() != 0 {
        num_ref_idx_l01[0] = br.read_ue();
        if num_ref_idx_l01[0] > 31 {
            num_ref_idx_l01[0] = pps.num_ref_idx_l01_default_active_minus1[0];
        }
        if raw_slice_type == 1 || raw_slice_type == 6 {
            num_ref_idx_l01[1] = br.read_ue();
            if num_ref_idx_l01[1] > 31 {
                num_ref_idx_l01[1] = pps.num_ref_idx_l01_default_active_minus1[1];
            }
        }
    }

    if slice.nal_type == 5 || slice.nal_ref_idc == 0 {
        slice.has_mmco5 = false;
        return if br.error { None } else { Some((slice, sps, pps)) };
    }

    let b_mvc = slice.nal_type == 20 || slice.nal_type == 21;
    let mut ref_lists = 0u8;
    if raw_slice_type % 5 != 2 && raw_slice_type % 5 != 4 {
        ref_lists += 1;
    }
    if raw_slice_type % 5 == 1 {
        ref_lists += 1;
    }
    for _ in 0..ref_lists {
        if br.read1() != 0 {
            loop {
                let modification = br.read_ue();
                if modification < 3 || (b_mvc && (modification == 4 || modification == 5)) {
                    let _ = br.read_ue();
                }
                if modification == 3 || br.eof() || br.error {
                    break;
                }
            }
        }
    }
    if br.error {
        return None;
    }

    if (pps.weighted_pred_flag && matches!(raw_slice_type, 0 | 5 | 3 | 8))
        || (pps.weighted_bipred_idc == 1 && (raw_slice_type == 1 || raw_slice_type == 6))
    {
        let _ = br.read_ue();
        if !sps.separate_colour_planes_flag {
            let _ = br.read_ue();
        }
        let num_layers = if raw_slice_type % 5 == 1 { 2 } else { 1 };
        for j in 0..num_layers {
            for _ in 0..=num_ref_idx_l01[j] {
                if br.read1() != 0 {
                    let _ = br.read_se();
                    let _ = br.read_se();
                }
                if !sps.separate_colour_planes_flag && br.read1() != 0 {
                    let _ = br.read_se();
                    let _ = br.read_se();
                    let _ = br.read_se();
                    let _ = br.read_se();
                }
            }
        }
    }

    if br.read1() != 0 {
        loop {
            let mmco = br.read_ue();
            if mmco > 6 {
                return None;
            }
            if mmco == 1 || mmco == 3 {
                let _ = br.read_ue();
            }
            if mmco == 2 {
                let _ = br.read_ue();
            }
            if mmco == 3 || mmco == 6 {
                let _ = br.read_ue();
            }
            if mmco == 4 {
                let _ = br.read_ue();
            }
            if mmco == 5 {
                slice.has_mmco5 = true;
                break;
            }
            if mmco == 0 || br.eof() || br.error {
                break;
            }
        }
    }

    if br.error {
        None
    } else {
        Some((slice, sps, pps))
    }
}

/// SEI message types handled by `h264.c`.
const HXXX_SEI_PIC_TIMING: u32 = 1;
const HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35: u32 = 4;
const HXXX_SEI_RECOVERY_POINT: u32 = 6;
const HXXX_SEI_FRAME_PACKING_ARRANGEMENT: u32 = 45;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
enum FramePackingType {
    Cancel,
    InterleavedCheckerboard,
    InterleavedColumn,
    InterleavedRow,
    SideBySide,
    TopBottom,
    Temporal,
    None2d,
    Tiled,
    Other,
}

impl FramePackingType {
    fn from_u32(v: u32) -> Self {
        match v {
            0 => Self::InterleavedCheckerboard,
            1 => Self::InterleavedColumn,
            2 => Self::InterleavedRow,
            3 => Self::SideBySide,
            4 => Self::TopBottom,
            5 => Self::Temporal,
            6 => Self::None2d,
            7 => Self::Tiled,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Default)]
struct XpsSlot<T> {
    block: Option<Vec<u8>>,
    parsed: Option<T>,
}

/// Byte stream FIFO used by the Annex B packetizer helper (`packetizer_t`).
#[derive(Debug, Default)]
struct Bytestream {
    chunks: VecDeque<VlcFrame>,
    head_offset: usize,
    total_remaining: usize,
}

impl Bytestream {
    fn empty(&mut self) {
        self.chunks.clear();
        self.head_offset = 0;
        self.total_remaining = 0;
    }

    fn push(&mut self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        self.total_remaining += frame.data.len();
        self.chunks.push_back(frame);
    }

    fn remaining(&self) -> usize {
        self.total_remaining
    }

    fn flush_consumed(&mut self) {
        while let Some(front) = self.chunks.front() {
            if self.head_offset >= front.data.len() {
                let consumed = front.data.len();
                self.head_offset = self.head_offset.saturating_sub(consumed);
                self.chunks.pop_front();
            } else {
                break;
            }
        }
    }

    fn byte_at(&self, offset: usize) -> Option<u8> {
        if offset >= self.total_remaining {
            return None;
        }
        let mut rem = offset + self.head_offset;
        for chunk in &self.chunks {
            if rem < chunk.data.len() {
                return Some(chunk.data[rem]);
            }
            rem -= chunk.data.len();
        }
        None
    }

    fn find_startcode_from_offset(&self, start_offset: usize, startcode: &[u8]) -> Option<usize> {
        if startcode.is_empty() || self.total_remaining < start_offset + startcode.len() {
            return None;
        }
        let limit = self.total_remaining - startcode.len();
        for pos in start_offset..=limit {
            let mut matched = true;
            for (j, &sc) in startcode.iter().enumerate() {
                if self.byte_at(pos + j) != Some(sc) {
                    matched = false;
                    break;
                }
            }
            if matched {
                return Some(pos);
            }
        }
        None
    }

    fn skip_bytes(&mut self, count: usize) {
        let to_skip = count.min(self.total_remaining);
        self.total_remaining -= to_skip;
        self.head_offset += to_skip;
        self.flush_consumed();
    }

    fn get_bytes(&mut self, count: usize) -> Option<Vec<u8>> {
        if self.total_remaining < count {
            return None;
        }
        let mut out = Vec::with_capacity(count);
        let mut need = count;
        while need > 0 {
            let front = self.chunks.front()?;
            let avail = front.data.len() - self.head_offset;
            let take = avail.min(need);
            out.extend_from_slice(&front.data[self.head_offset..self.head_offset + take]);
            self.head_offset += take;
            self.total_remaining -= take;
            need -= take;
            if self.head_offset >= front.data.len() {
                self.head_offset = 0;
                self.chunks.pop_front();
            }
        }
        Some(out)
    }
}

/// Core H.264/AVC packetizer state machine (`decoder_sys_t` + `decoder_t` fields in `modules/packetizer/h264.c`).
#[derive(Debug)]
pub struct H264Packetizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,

    is_avc: bool,
    avcc_length_size: u8,

    // Packetizer helper state (Annex B framing)
    bytestream: Bytestream,
    synched: bool,

    // Stored NAL chains for the picture being assembled
    frame_chain: Vec<VlcFrame>,
    leading_chain: Vec<VlcFrame>,

    // Parameter sets (SPS / PPS / SPS_EXT)
    b_new_sps: bool,
    b_new_pps: bool,
    sps: Vec<XpsSlot<H264Sps>>,
    pps: Vec<XpsSlot<H264Pps>>,
    spsext: Vec<Option<Vec<u8>>>,
    active_sps_id: Option<usize>,
    active_pps_id: Option<usize>,

    // From SEI for current frame
    pic_struct: u8,
    dpb_output_delay: u8,
    recovery_frame_cnt: u32,

    // Current slice header
    slice: Option<H264Slice>,

    // Recovery & discontinuity tracking
    next_block_flags: u32,
    b_recovered: bool,
    recovery_fnum: u32,
    recovery_start_fnum: u32,

    // POC & timestamp fixup
    poc_ctx: H264PocContext,
    prev_dated_poc_pts: VlcTick,
    prev_dated_poc_num: i32,
    frame_pts: VlcTick,
    frame_dts: VlcTick,
    dts: DateState,

    // Closed-caption storage
    ccs: CcStorage,
}

impl H264Packetizer {
    const AU_MIN_SIZE: usize = 5;

    /// Opens and configures the H.264 packetizer (`Open` in `modules/packetizer/h264.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        let is_avc = fmt_in.original_fourcc == VLC_FOURCC_AVC1;
        if fmt_in.codec != VLC_CODEC_H264 {
            return Err(VlcError::Generic("codec is not H264".into()));
        }
        if is_avc && fmt_in.extra.len() < H264_MIN_AVCC_SIZE {
            return Err(VlcError::Generic("AVC extradata too short".into()));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = VLC_CODEC_H264;
        fmt_out.packetized = true;

        let mut dts = DateState::new(30_000 * 2, 1001);
        if fmt_in.video.frame_rate_base != 0
            && fmt_in.video.frame_rate != 0
            && fmt_in.video.frame_rate <= u32::MAX / 2
        {
            dts.change(fmt_in.video.frame_rate * 2, fmt_in.video.frame_rate_base);
        }

        let mut avcc_length_size = 0u8;
        let mut b_recovered = false;

        if is_avc {
            if !h264_is_avcc(&fmt_in.extra) {
                return Err(VlcError::Generic("Invalid or missing AVC extradata".into()));
            }
            let Some((new_extra, len_size)) = h264_avcc_to_annexb_nal(&fmt_in.extra) else {
                return Err(VlcError::Generic("Invalid AVC extradata".into()));
            };
            avcc_length_size = len_size;
            fmt_out.extra = new_extra;
            b_recovered = !fmt_out.extra.is_empty();
        }

        let mut pkt = Self {
            fmt_in,
            fmt_out,
            is_avc,
            avcc_length_size,
            bytestream: Bytestream::default(),
            synched: false,
            frame_chain: Vec::new(),
            leading_chain: Vec::new(),
            b_new_sps: false,
            b_new_pps: false,
            sps: (0..H264_MAX_NUM_SPS).map(|_| XpsSlot::default()).collect(),
            pps: (0..H264_MAX_NUM_PPS).map(|_| XpsSlot::default()).collect(),
            spsext: vec![None; H264_MAX_NUM_SPSEXT],
            active_sps_id: None,
            active_pps_id: None,
            pic_struct: u8::MAX,
            dpb_output_delay: 0,
            recovery_frame_cnt: u32::MAX,
            slice: None,
            next_block_flags: 0,
            b_recovered,
            recovery_fnum: u32::MAX,
            recovery_start_fnum: 0,
            poc_ctx: H264PocContext::default(),
            prev_dated_poc_pts: VLC_TICK_INVALID,
            prev_dated_poc_num: 0,
            frame_pts: VLC_TICK_INVALID,
            frame_dts: VLC_TICK_INVALID,
            dts,
            ccs: CcStorage::new(),
        };
        pkt.poc_ctx.init();

        if !pkt.fmt_out.extra.is_empty() {
            let extra = pkt.fmt_out.extra.clone();
            pkt.packetizer_header(&extra);
        }

        if pkt.is_avc && (!pkt.b_new_pps || !pkt.b_new_sps) {
            return Err(VlcError::Generic(
                "Invalid or missing SPS or PPS in AVC extradata".into(),
            ));
        }

        Ok(pkt)
    }

    /// Returns true if the packetizer was opened in length-prefixed AVC1 mode.
    pub const fn is_avc(&self) -> bool {
        self.is_avc
    }

    /// Returns the AVC1 NAL length prefix size in bytes (1, 2, or 4).
    pub const fn avcc_length_size(&self) -> u8 {
        self.avcc_length_size
    }

    /// Flushes internal buffers and resets packetizer state (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.synched = false;
        self.bytestream.empty();
        self.packetize_reset(true);
    }

    /// Extracts pending closed-caption packet if available (`GetCc`).
    pub fn get_cc(&mut self) -> Option<(VlcFrame, DecoderCcDesc)> {
        self.ccs.get_current()
    }

    /// Packetizes either Annex B or AVC1 input (`Packetize` / `PacketizeAVC1`).
    /// Pass `None` to drain any buffered access unit at EOS.
    pub fn packetize(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame> {
        if self.is_avc {
            self.packetize_avc1(input)
        } else {
            self.packetize_annexb(input)
        }
    }

    fn packetizer_header(&mut self, header: &[u8]) {
        let _ = self.packetize_annexb(Some(VlcFrame::new(header.to_vec())));
        let _ = self.packetize_annexb(None);
        self.synched = false;
        self.bytestream.empty();
    }

    fn packetize_annexb(&mut self, mut input: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut outputs = Vec::new();
        let is_draining = input.is_none();

        if is_draining && self.bytestream.remaining() == 0 {
            if let Some(drained) = self.packetize_drain() {
                outputs.push(drained);
            }
            return outputs;
        }

        if let Some(ref block) = input
            && (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0
        {
            if self.bytestream.remaining() > 0 {
                outputs.extend(self.packetize_annexb(None));
            }
            self.synched = false;
            self.bytestream.empty();
            self.packetize_reset(false);
        }

        if let Some(block) = input.take() {
            self.bytestream.push(block);
        }

        loop {
            if !self.synched {
                let Some(start_offset) = self
                    .bytestream
                    .find_startcode_from_offset(0, &ANNEXB_STARTCODE3)
                else {
                    break;
                };
                self.synched = true;
                if start_offset > 0 {
                    self.bytestream.skip_bytes(start_offset);
                }
            }

            let block_size = match self
                .bytestream
                .find_startcode_from_offset(ANNEXB_STARTCODE3.len(), &ANNEXB_STARTCODE3)
            {
                Some(next_offset) => next_offset,
                None => {
                    if !is_draining || self.bytestream.remaining() == 0 {
                        break;
                    }
                    let rem = self.bytestream.remaining();
                    let head_au_end = self
                        .bytestream
                        .chunks
                        .front()
                        .is_some_and(|c| (c.flags & BLOCK_FLAG_AU_END) != 0);
                    if rem <= ANNEXB_STARTCODE3.len() && !head_au_end {
                        self.bytestream.skip_bytes(rem);
                        break;
                    }
                    rem
                }
            };

            self.bytestream.flush_consumed();
            self.synched = false;

            // `i_au_prepend = 1` prepends 0x00 to the 3-byte startcode to form a 4-byte startcode.
            if block_size + 1 < Self::AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                continue;
            }

            let (head_pts, head_dts, head_au_end_exact) = match self.bytestream.chunks.front() {
                Some(c) => (
                    c.pts,
                    c.dts,
                    (c.flags & BLOCK_FLAG_AU_END) != 0
                        && c.data.len().saturating_sub(self.bytestream.head_offset) == block_size,
                ),
                None => break,
            };

            let Some(payload) = self.bytestream.get_bytes(block_size) else {
                break;
            };

            let mut nal_buf = Vec::with_capacity(1 + payload.len());
            nal_buf.push(0x00);
            nal_buf.extend_from_slice(&payload);

            let mut frag = VlcFrame::new(nal_buf);
            frag.pts = head_pts;
            frag.dts = head_dts;
            if head_au_end_exact {
                frag.flags |= BLOCK_FLAG_AU_END;
            }

            let (out_pic, ts_used) = self.packetize_parse(frag);
            if ts_used && let Some(front) = self.bytestream.chunks.front_mut() {
                front.dts = VLC_TICK_INVALID;
                front.pts = VLC_TICK_INVALID;
            }

            if let Some(pic) = out_pic {
                outputs.push(pic);
            }
        }

        if is_draining && let Some(drained) = self.packetize_drain() {
            outputs.push(drained);
        }

        outputs
    }

    fn packetize_avc1(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame> {
        let Some(block) = input else {
            return self.packetize_drain().into_iter().collect();
        };
        if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
            return Vec::new();
        }
        let mut outputs = Vec::new();
        let len_size = self.avcc_length_size as usize;
        if len_size == 0 || len_size > 4 {
            return outputs;
        }
        let mut pos = 0usize;
        let data = &block.data;
        while pos < data.len() {
            if data.len() - pos < len_size {
                break;
            }
            let mut nal_size = 0usize;
            for _ in 0..len_size {
                nal_size = (nal_size << 8) | (data[pos] as usize);
                pos += 1;
            }
            if nal_size == 0 || nal_size > data.len() - pos {
                break;
            }
            let mut nal_buf = Vec::with_capacity(4 + nal_size);
            nal_buf.extend_from_slice(&ANNEXB_STARTCODE4);
            nal_buf.extend_from_slice(&data[pos..pos + nal_size]);
            pos += nal_size;

            let mut frag = VlcFrame::new(nal_buf);
            frag.dts = block.dts;
            frag.pts = block.pts;
            let (pic, _) = self.parse_nal_block(frag);
            if let Some(p) = pic {
                outputs.push(p);
            }
        }
        outputs
    }

    fn drop_stored_nal(&mut self) {
        self.frame_chain.clear();
        self.leading_chain.clear();
    }

    fn reset_output_variables(&mut self) {
        self.frame_dts = VLC_TICK_INVALID;
        self.frame_pts = VLC_TICK_INVALID;
        self.slice = None;
        self.b_new_sps = false;
        self.b_new_pps = false;
        self.dpb_output_delay = 0;
        self.pic_struct = u8::MAX;
        self.recovery_frame_cnt = u32::MAX;
    }

    fn packetize_reset(&mut self, b_flush: bool) {
        if b_flush || self.slice.is_none() {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.active_pps_id = None;
            self.active_sps_id = None;
            self.b_recovered = false;
            self.recovery_fnum = u32::MAX;
            self.poc_ctx.init();
            self.prev_dated_poc_pts = VLC_TICK_INVALID;
        }
        self.next_block_flags = BLOCK_FLAG_DISCONTINUITY;
        self.dts.set(VLC_TICK_INVALID);
    }

    fn packetize_parse(&mut self, mut block: VlcFrame) -> (Option<VlcFrame>, bool) {
        while block.data.len() > 5 && block.data.last() == Some(&0x00) {
            block.data.pop();
        }
        self.parse_nal_block(block)
    }

    fn packetize_drain(&mut self) -> Option<VlcFrame> {
        self.slice.as_ref()?;
        let out = self.output_picture()?;
        if (out.flags & BLOCK_FLAG_DROP) != 0 {
            None
        } else {
            Some(out)
        }
    }

    fn parse_nal_block(&mut self, mut frag: VlcFrame) -> (Option<VlcFrame>, bool) {
        if frag.data.len() < 5 {
            return (None, false);
        }
        let mut pic: Option<VlcFrame> = None;
        let nal_type = h264_get_nal_type(frag.data[4]);
        let frag_dts = frag.dts;
        let frag_pts = frag.pts;
        let b_au_end = (frag.flags & BLOCK_FLAG_AU_END) != 0;
        frag.flags &= !BLOCK_FLAG_AU_END;

        if self.slice.is_some() && (self.active_pps_id.is_none() || self.active_sps_id.is_none()) {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
        }

        match nal_type {
            H264NalUnitType::Slice
            | H264NalUnitType::SliceDpa
            | H264NalUnitType::SliceDpb
            | H264NalUnitType::SliceDpc
            | H264NalUnitType::SliceIdr => {
                if nal_type == H264NalUnitType::SliceIdr {
                    self.b_recovered = true;
                    self.recovery_frame_cnt = u32::MAX;
                    self.recovery_fnum = u32::MAX;
                }

                if let Some(mut new_slice) = self.parse_slice_header(&frag) {
                    new_slice.copy_idr_id_from(self.slice.as_ref());
                    let b_new_picture =
                        H264Slice::is_first_vcl_nal_unit(self.slice.as_ref(), &new_slice);
                    if b_new_picture {
                        let sei_blocks: Vec<Vec<u8>> = self
                            .leading_chain
                            .iter()
                            .filter(|b| (b.flags & BLOCK_FLAG_PRIVATE_SEI) != 0)
                            .map(|b| b.data.clone())
                            .collect();
                        for sei_data in sei_blocks {
                            self.parse_annexb_sei(&sei_data);
                        }
                        if self.slice.is_some() {
                            pic = self.output_picture();
                        }
                    }
                    self.slice = Some(new_slice);
                } else {
                    self.active_pps_id = None;
                }

                self.frame_chain.push(frag);
            }
            H264NalUnitType::AuDelimiter => {
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
                self.drop_stored_nal();
                frag.flags |= BLOCK_FLAG_PRIVATE_AUD;
                self.leading_chain.push(frag);
            }
            H264NalUnitType::Sps | H264NalUnitType::Pps => {
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
                let updated = self.put_xps(nal_type, frag);
                if nal_type == H264NalUnitType::Sps {
                    self.b_new_sps |= updated;
                } else {
                    self.b_new_pps |= updated;
                }
            }
            H264NalUnitType::Sei => {
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
                frag.flags |= BLOCK_FLAG_PRIVATE_SEI;
                self.leading_chain.push(frag);
            }
            H264NalUnitType::SpsExt => {
                self.put_xps(nal_type, frag);
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
            }
            H264NalUnitType::Prefix
            | H264NalUnitType::SubsetSps
            | H264NalUnitType::DepthPs
            | H264NalUnitType::Reserved17
            | H264NalUnitType::Reserved18 => {
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
                self.leading_chain.push(frag);
            }
            H264NalUnitType::EndOfSeq | H264NalUnitType::EndOfStream => {
                self.frame_chain.push(frag);
                self.next_block_flags |= BLOCK_FLAG_END_OF_SEQUENCE;
                if self.slice.is_some() {
                    pic = self.output_picture();
                }
            }
            _ => {
                self.frame_chain.push(frag);
            }
        }

        let mut ts_used = false;
        if self.frame_dts == VLC_TICK_INVALID && self.frame_pts == VLC_TICK_INVALID {
            self.frame_dts = frag_dts;
            self.frame_pts = frag_pts;
            ts_used = true;
            if frag_dts != VLC_TICK_INVALID {
                self.dts.set(frag_dts);
            }
        }

        if self.slice.is_some() && b_au_end && pic.is_none() {
            pic = self.output_picture();
        }

        if let Some(ref p) = pic
            && (p.flags & BLOCK_FLAG_DROP) != 0
        {
            pic = None;
        }

        (pic, ts_used)
    }

    fn gather_sets(&self, need_sps: bool, need_pps: bool) -> Vec<u8> {
        let mut out = Vec::new();
        if need_sps {
            for i in 0..=H264_SPS_ID_MAX {
                if let Some(ref blk) = self.sps[i].block {
                    out.extend_from_slice(&ANNEXB_STARTCODE4);
                    out.extend_from_slice(blk);
                }
                if let Some(ref ext) = self.spsext[i] {
                    out.extend_from_slice(&ANNEXB_STARTCODE4);
                    out.extend_from_slice(ext);
                }
            }
        }
        if need_pps {
            for i in 0..=H264_PPS_ID_MAX {
                if let Some(ref blk) = self.pps[i].block {
                    out.extend_from_slice(&ANNEXB_STARTCODE4);
                    out.extend_from_slice(blk);
                }
            }
        }
        out
    }

    fn activate_sets(&mut self, sps_id: usize, pps_id: usize) {
        self.active_pps_id = Some(pps_id);
        self.active_sps_id = Some(sps_id);

        let Some(sps) = self.sps.get(sps_id).and_then(|s| s.parsed.as_ref()).cloned() else {
            return;
        };

        self.fmt_out.profile = i32::from(sps.profile);
        self.fmt_out.level = i32::from(sps.level);

        if let Some((ox, oy, w, h, vw, vh)) = sps.picture_size() {
            self.fmt_out.video.x_offset = ox;
            self.fmt_out.video.y_offset = oy;
            self.fmt_out.video.width = w;
            self.fmt_out.video.height = h;
            self.fmt_out.video.visible_width = vw;
            self.fmt_out.video.visible_height = vh;
        }

        if let Some((sar_num, sar_den)) = sps.aspect_ratio() {
            self.fmt_out.video.sar_num = sar_num;
            self.fmt_out.video.sar_den = sar_den;
        }

        if self.fmt_out.video.frame_rate == 0 || self.fmt_out.video.frame_rate_base == 0 {
            if let Some((num, den)) = sps.frame_rate() {
                self.dts.change(num, den);
            }
            self.fmt_out.video.frame_rate = self.dts.divider_num >> 1;
            self.fmt_out.video.frame_rate_base = self.dts.divider_den;
        }

        if self.fmt_in.video.primaries == VideoColorPrimaries::Undef
            && let Some((primaries, transfer, space, color_range)) = sps.colorimetry()
        {
            self.fmt_out.video.primaries = primaries;
            self.fmt_out.video.transfer = transfer;
            self.fmt_out.video.space = space;
            self.fmt_out.video.color_range = color_range;
        }

        if self.fmt_out.extra.is_empty() && self.pps.get(pps_id).and_then(|p| p.parsed.as_ref()).is_some() {
            let xps_bytes = self.gather_sets(true, true);
            if !xps_bytes.is_empty() {
                self.fmt_out.extra = xps_bytes;
            }
        }
    }

    fn put_xps(&mut self, nal_type: H264NalUnitType, frag: VlcFrame) -> bool {
        let Some(stripped) = hxxx_strip_annexb_startcode(&frag.data) else {
            return false;
        };
        let Some(id) = h264_get_xps_id(stripped) else {
            return false;
        };
        let stripped_vec = stripped.to_vec();

        match nal_type {
            H264NalUnitType::Sps => {
                if self.sps[id].block.as_ref() == Some(&stripped_vec) {
                    return false;
                }
                let Some(decoded) = H264Sps::decode(&stripped_vec, true) else {
                    return false;
                };
                if self.active_sps_id == Some(id) {
                    self.active_sps_id = None;
                }
                self.sps[id].parsed = Some(decoded);
                self.sps[id].block = Some(stripped_vec);
                true
            }
            H264NalUnitType::Pps => {
                if self.pps[id].block.as_ref() == Some(&stripped_vec) {
                    return false;
                }
                let Some(decoded) = H264Pps::decode(&stripped_vec, true) else {
                    return false;
                };
                if self.active_pps_id == Some(id) {
                    self.active_pps_id = None;
                }
                self.pps[id].parsed = Some(decoded);
                self.pps[id].block = Some(stripped_vec);
                true
            }
            H264NalUnitType::SpsExt => {
                if self.spsext[id].as_ref() == Some(&stripped_vec) {
                    return false;
                }
                self.spsext[id] = Some(stripped_vec);
                true
            }
            _ => false,
        }
    }

    fn parse_slice_header(&mut self, frag: &VlcFrame) -> Option<H264Slice> {
        let stripped = hxxx_strip_annexb_startcode(&frag.data)?;
        if stripped.len() < 2 {
            return None;
        }
        let sps_slots = &self.sps;
        let pps_slots = &self.pps;
        let (slice, sps_id, pps_id) = {
            let (slice, sps, pps) = decode_slice(stripped, |pps_id| {
                let pps = pps_slots.get(pps_id)?.parsed.as_ref()?;
                let sps = sps_slots.get(pps.sps_id as usize)?.parsed.as_ref()?;
                Some((sps, pps))
            })?;
            (slice, sps.id as usize, pps.id as usize)
        };
        self.activate_sets(sps_id, pps_id);
        Some(slice)
    }

    fn parse_annexb_sei(&mut self, buf: &[u8]) {
        let Some(stripped) = hxxx_strip_annexb_startcode(buf) else {
            return;
        };
        if stripped.len() <= 1 {
            return;
        }
        let mut br = BitReader::new(&stripped[1..], true);
        let mut b_continue = true;

        while !br.eof() && br.bit_pos == 0 && b_continue {
            let mut sei_type = 0u32;
            while !br.eof() {
                let byte = br.read(8);
                sei_type = sei_type.saturating_add(byte);
                if byte != 0xff {
                    break;
                }
            }
            if br.error {
                return;
            }
            let mut sei_size = 0u32;
            while !br.eof() {
                let byte = br.read(8);
                sei_size = sei_size.saturating_add(byte);
                if byte != 0xff {
                    break;
                }
            }
            if br.error || br.eof() {
                return;
            }

            let start_bit_pos = br.bit_offset();
            match sei_type {
                HXXX_SEI_PIC_TIMING => {
                    if let Some(sps) = self.active_sps_id.and_then(|id| self.sps[id].parsed.as_ref())
                        && sps.vui_parameters_present_flag
                    {
                        if sps.hrd_parameters_present_flag {
                            br.skip((sps.cpb_removal_delay_length_minus1 + 1) as usize);
                            self.dpb_output_delay =
                                br.read(sps.dpb_output_delay_length_minus1 + 1) as u8;
                        }
                        if sps.pic_struct_present_flag {
                            self.pic_struct = br.read(4) as u8;
                        }
                    }
                }
                HXXX_SEI_USER_DATA_REGISTERED_ITU_T_T35 => {
                    let count = sei_size as usize;
                    let mut t35 = Vec::with_capacity(count.min(1024));
                    for _ in 0..count {
                        if br.eof() {
                            break;
                        }
                        t35.push(br.read(8) as u8);
                    }
                    if !br.error && t35.len() > 4 && t35[0] == 0xb5 {
                        if t35[1] == 0x00 && t35[2] == 0x31 && t35.len() > 7 {
                            let fourcc = VlcFourcc::from_bytes([t35[3], t35[4], t35[5], t35[6]]);
                            if fourcc == VLC_FOURCC_GA94 && t35[7] == 0x03 {
                                self.ccs.append(true, &t35[8..]);
                            }
                        } else if t35[1] == 0x00 && t35[2] == 0x2f && t35[3] == 0x03 && t35.len() > 5 {
                            self.ccs.append(true, &t35[5..]);
                        }
                    }
                }
                HXXX_SEI_FRAME_PACKING_ARRANGEMENT => {
                    let _ = br.read_ue();
                    let packing_type = if br.read1() == 0 {
                        let t = FramePackingType::from_u32(br.read(7));
                        br.skip(1);
                        let _ = br.read(6);
                        br.skip(3);
                        t
                    } else {
                        FramePackingType::Cancel
                    };
                    if self.fmt_in.video.multiview_mode == VideoMultiviewMode::Mode2d {
                        self.fmt_out.video.multiview_mode = match packing_type {
                            FramePackingType::InterleavedCheckerboard => {
                                VideoMultiviewMode::StereoCheckerboard
                            }
                            FramePackingType::InterleavedColumn => VideoMultiviewMode::StereoCol,
                            FramePackingType::InterleavedRow => VideoMultiviewMode::StereoRow,
                            FramePackingType::SideBySide => VideoMultiviewMode::StereoSbs,
                            FramePackingType::TopBottom => VideoMultiviewMode::StereoTb,
                            FramePackingType::Temporal => VideoMultiviewMode::StereoFrame,
                            _ => VideoMultiviewMode::Mode2d,
                        };
                    }
                }
                HXXX_SEI_RECOVERY_POINT => {
                    if !self.b_recovered {
                        let frames = br.read_ue();
                        if !br.error {
                            self.recovery_frame_cnt = frames;
                        }
                    }
                }
                _ => {
                    b_continue = true;
                }
            }

            let end_bit_pos = br.bit_offset();
            let total_bits = (sei_size as usize).saturating_mul(8);
            let consumed_bits = end_bit_pos.saturating_sub(start_bit_pos);
            if consumed_bits > total_bits {
                break;
            }
            br.skip(total_bits - consumed_bits);
        }
    }

    fn output_picture(&mut self) -> Option<VlcFrame> {
        if self.frame_chain.is_empty() {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
            return None;
        }

        let (Some(sps_id), Some(pps_id)) = (self.active_sps_id, self.active_pps_id) else {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
            return None;
        };

        let Some(sps) = self.sps.get(sps_id).and_then(|s| s.parsed.as_ref()).cloned() else {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
            return None;
        };
        if self.pps.get(pps_id).and_then(|p| p.parsed.as_ref()).is_none() {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
            return None;
        }
        let Some(slice) = self.slice.clone() else {
            self.drop_stored_nal();
            self.reset_output_variables();
            self.ccs.reset();
            return None;
        };

        if !self.b_recovered
            && self.recovery_fnum == u32::MAX
            && self.recovery_frame_cnt == u32::MAX
            && slice.slice_type == H264SliceType::I
        {
            self.b_recovered = true;
        }

        let mut b_need_sps_pps = slice.slice_type == H264SliceType::I;
        let frame_num = slice.frame_num;

        if !self.b_recovered
            && self.recovery_frame_cnt != u32::MAX
            && self.recovery_fnum == u32::MAX
        {
            self.recovery_fnum = frame_num.saturating_add(self.recovery_frame_cnt);
            self.recovery_start_fnum = frame_num;
            b_need_sps_pps = true;
        }

        if self.recovery_fnum != u32::MAX {
            let max_frame_num = sps.max_frame_num();
            if (self.recovery_fnum > max_frame_num
                && frame_num < self.recovery_start_fnum
                && frame_num >= self.recovery_fnum % max_frame_num)
                || (self.recovery_fnum <= max_frame_num && frame_num >= self.recovery_fnum)
            {
                self.recovery_fnum = u32::MAX;
                self.b_recovered = true;
            }
        }

        let xps_nal = self.gather_sets(b_need_sps_pps || self.b_new_sps, b_need_sps_pps || self.b_new_pps);

        let mut total_len = xps_nal.len();
        for f in &self.leading_chain {
            total_len += f.data.len();
        }
        for f in &self.frame_chain {
            total_len += f.data.len();
        }

        let mut gathered_data = Vec::with_capacity(total_len);
        let mut gathered_flags = 0u32;

        // AUD comes first if present at head of leading_chain
        let mut leading_iter = self.leading_chain.drain(..).peekable();
        if let Some(first) = leading_iter.peek()
            && (first.flags & BLOCK_FLAG_PRIVATE_AUD) != 0
            && let Some(aud) = leading_iter.next()
        {
            gathered_flags |= aud.flags;
            gathered_data.extend_from_slice(&aud.data);
        }

        if !xps_nal.is_empty() {
            gathered_data.extend_from_slice(&xps_nal);
        }

        for lead in leading_iter {
            gathered_flags |= lead.flags;
            gathered_data.extend_from_slice(&lead.data);
        }

        for frame_frag in self.frame_chain.drain(..) {
            gathered_flags |= frame_frag.flags;
            gathered_data.extend_from_slice(&frame_frag.data);
        }

        let mut pic = VlcFrame::new(gathered_data);
        pic.flags = gathered_flags & !BLOCK_FLAG_PRIVATE_MASK;

        let (poc, t_foc, b_foc) = self.poc_ctx.compute_poc(&sps, &slice);
        let num_clock_ts = h264_get_num_ts(&sps, &slice, self.pic_struct, t_foc, b_foc);

        if !sps.frame_mbs_only_flag && self.pic_struct != u8::MAX {
            match self.pic_struct {
                1 | 2 => {
                    pic.flags |= BLOCK_FLAG_SINGLE_FIELD;
                    pic.flags |= if !slice.bottom_field_flag {
                        BLOCK_FLAG_TOP_FIELD_FIRST
                    } else {
                        BLOCK_FLAG_BOTTOM_FIELD_FIRST
                    };
                }
                3 | 5 => {
                    pic.flags |= BLOCK_FLAG_TOP_FIELD_FIRST;
                }
                4 | 6 => {
                    pic.flags |= BLOCK_FLAG_BOTTOM_FIELD_FIRST;
                }
                _ => {}
            }
        }

        pic.dts = self.frame_dts;
        pic.pts = self.frame_pts;

        if pic.dts == VLC_TICK_INVALID {
            pic.dts = self.dts.get();
        }

        if slice.slice_type == H264SliceType::I {
            self.prev_dated_poc_pts = VLC_TICK_INVALID;
        }

        if pic.pts == VLC_TICK_INVALID {
            if self.prev_dated_poc_pts != VLC_TICK_INVALID && self.dts.get() != VLC_TICK_INVALID {
                let mut pts = self.dts;
                pts.set(self.prev_dated_poc_pts);
                let diff = t_foc - self.prev_dated_poc_num;
                if diff > 0 {
                    pts.increment(diff as u32);
                } else {
                    pts.decrement((-diff) as u32);
                }
                pic.pts = pts.get();
                if pic.pts < pic.dts {
                    pic.pts = pic.dts;
                }
            } else if slice.can_swap_pts_with_dts(&sps) {
                pic.pts = pic.dts;
            } else if slice.slice_type == H264SliceType::I && self.dts.get() != VLC_TICK_INVALID {
                let mut pts = self.dts;
                pts.increment(2);
                pic.pts = pts.get();
            }
        } else if pic.dts == VLC_TICK_INVALID && slice.can_swap_pts_with_dts(&sps) {
            pic.dts = pic.pts;
            if self.dts.get() == VLC_TICK_INVALID {
                self.dts.set(pic.pts);
            }
        }

        if pic.pts != VLC_TICK_INVALID {
            self.prev_dated_poc_pts = pic.pts;
            self.prev_dated_poc_num = poc;
        }

        if pic.length == 0 {
            let mut next = self.dts;
            next.increment(u32::from(num_clock_ts));
            pic.length = next.get().saturating_sub(self.dts.get());
        }

        if self.dts.get() != VLC_TICK_INVALID {
            if (self.next_block_flags & BLOCK_FLAG_DISCONTINUITY) != 0 {
                self.dts.set(VLC_TICK_INVALID);
            } else {
                self.dts.increment(u32::from(num_clock_ts));
            }
        }

        pic.flags |= self.next_block_flags;
        self.next_block_flags = 0;

        match slice.slice_type {
            H264SliceType::P => pic.flags |= BLOCK_FLAG_TYPE_P,
            H264SliceType::B => pic.flags |= BLOCK_FLAG_TYPE_B,
            H264SliceType::I => pic.flags |= BLOCK_FLAG_TYPE_I,
            _ => {}
        }

        if !self.b_recovered {
            if self.recovery_fnum != u32::MAX {
                pic.flags |= BLOCK_FLAG_PREROLL;
            } else {
                pic.flags |= BLOCK_FLAG_DROP;
            }
        }

        pic.flags &= !BLOCK_FLAG_PRIVATE_AUD;

        self.reset_output_variables();
        self.ccs.commit(&pic);

        Some(pic)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Minimal valid Baseline 3.0 16x16 SPS NAL (without Annex B start code)
    const TEST_SPS_NAL: [u8; 6] = [0x67, 0x42, 0xc0, 0x1e, 0xfb, 0x88];
    // Minimal valid PPS NAL (pps_id=0, sps_id=0, CAVLC)
    const TEST_PPS_NAL: [u8; 4] = [0x68, 0xce, 0x38, 0x80];
    // Minimal valid IDR slice NAL (first_mb=0, slice_type=7 (I), pps_id=0, frame_num=0, idr_pic_id=0, poc_lsb=0)
    const TEST_IDR_SLICE_NAL: [u8; 4] = [0x65, 0x88, 0x84, 0x21];

    fn build_test_avcc() -> Vec<u8> {
        let mut avcc = vec![
            0x01, 0x42, 0xc0, 0x1e, 0xff, // version, profile, compat, level, lengthSizeMinusOne=3 (4 bytes)
            0xe1, // 1 SPS
        ];
        avcc.extend_from_slice(&(TEST_SPS_NAL.len() as u16).to_be_bytes());
        avcc.extend_from_slice(&TEST_SPS_NAL);
        avcc.push(0x01); // 1 PPS
        avcc.extend_from_slice(&(TEST_PPS_NAL.len() as u16).to_be_bytes());
        avcc.extend_from_slice(&TEST_PPS_NAL);
        avcc
    }

    #[test]
    fn test_avcc_conversion_and_open_avc1() {
        let avcc = build_test_avcc();
        assert!(h264_is_avcc(&avcc));
        let (annexb, len_size) = h264_avcc_to_annexb_nal(&avcc).expect("valid avcC");
        assert_eq!(len_size, 4);
        assert!(annexb.starts_with(&ANNEXB_STARTCODE4));

        let fmt_in = EsFormat {
            codec: VLC_CODEC_H264,
            original_fourcc: VLC_FOURCC_AVC1,
            extra: avcc,
            ..EsFormat::default()
        };
        let mut pkt = H264Packetizer::open(fmt_in).expect("open avc1 packetizer");
        assert!(pkt.is_avc());
        assert_eq!(pkt.avcc_length_size(), 4);
        assert!(pkt.fmt_out.packetized);

        // Feed one length-prefixed IDR sample and drain it
        let mut sample = Vec::new();
        sample.extend_from_slice(&(TEST_IDR_SLICE_NAL.len() as u32).to_be_bytes());
        sample.extend_from_slice(&TEST_IDR_SLICE_NAL);
        let mut frame = VlcFrame::new(sample);
        frame.pts = vlc_tick_from_ms(40);
        frame.dts = vlc_tick_from_ms(40);

        assert!(pkt.packetize(Some(frame)).is_empty());
        let drained = pkt.packetize(None);
        assert_eq!(drained.len(), 1);
        assert_ne!(drained[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(drained[0].pts, vlc_tick_from_ms(40));
        assert!(drained[0].data.starts_with(&ANNEXB_STARTCODE4));
    }

    #[test]
    fn test_annexb_packetizer_splits_access_units() {
        let fmt_in = EsFormat {
            codec: VLC_CODEC_H264,
            ..EsFormat::default()
        };
        let mut pkt = H264Packetizer::open(fmt_in).expect("open annexb packetizer");
        assert!(!pkt.is_avc());

        let mut stream = Vec::new();
        stream.extend_from_slice(&ANNEXB_STARTCODE4);
        stream.extend_from_slice(&TEST_SPS_NAL);
        stream.extend_from_slice(&ANNEXB_STARTCODE4);
        stream.extend_from_slice(&TEST_PPS_NAL);
        stream.extend_from_slice(&ANNEXB_STARTCODE4);
        stream.extend_from_slice(&TEST_IDR_SLICE_NAL);
        stream.extend_from_slice(&ANNEXB_STARTCODE3);
        stream.extend_from_slice(&[0x09, 0xf0]); // AU delimiter closes previous AU
        stream.extend_from_slice(&ANNEXB_STARTCODE3);
        stream.extend_from_slice(&[0x09, 0xf0]); // Trailing delimiter to bound the first AUD

        let mut input = VlcFrame::new(stream);
        input.pts = vlc_tick_from_ms(100);
        input.dts = vlc_tick_from_ms(100);

        let out = pkt.packetize(Some(input));
        assert_eq!(out.len(), 1);
        assert_ne!(out[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert_eq!(out[0].pts, vlc_tick_from_ms(100));
        assert_eq!(pkt.fmt_out.profile, i32::from(PROFILE_H264_BASELINE));
        assert_eq!(pkt.fmt_out.level, 30);
        assert_eq!(pkt.fmt_out.video.width, 16);
        assert_eq!(pkt.fmt_out.video.height, 16);
        assert!(pkt.packetize(None).is_empty());
    }

    #[test]
    fn test_date_state_bresenham_precision() {
        let mut d = DateState::new(30_000 * 2, 1001);
        d.set(VLC_TICK_0);
        let t1 = d.increment(2);
        // 2 * 1_000_000 * 1001 / 60_000 = 33_366 remainder 40_000
        assert_eq!(t1, VLC_TICK_0 + 33_366);
        let t2 = d.increment(2);
        // remainder 40_000 + 40_000 = 80_000 >= 60_000 => +1 tick
        assert_eq!(t2, VLC_TICK_0 + 33_366 + 33_367);
        let back = d.decrement(2);
        assert_eq!(back, t1);
    }

    #[test]
    fn test_nal_and_xps_id_helpers() {
        assert_eq!(h264_get_nal_type(0x67), H264NalUnitType::Sps);
        assert_eq!(h264_get_nal_type(0x68), H264NalUnitType::Pps);
        assert_eq!(h264_get_nal_type(0x65), H264NalUnitType::SliceIdr);
        assert_eq!(h264_get_xps_id(&TEST_SPS_NAL), Some(0));
        assert_eq!(h264_get_xps_id(&TEST_PPS_NAL), Some(0));
        assert!(hxxx_strip_annexb_startcode(&[0x00, 0x00, 0x01, 0x67]).is_some());
        assert!(hxxx_strip_annexb_startcode(&[0x00, 0x01, 0x67]).is_none());
    }
}
