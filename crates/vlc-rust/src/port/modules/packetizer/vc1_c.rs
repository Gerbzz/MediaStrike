//! Pure-Rust port of `videolan/vlc` `modules/packetizer/vc1.c` (VC-1 video packetizer).
//!
//! Upstream provenance:
//! - File: `modules/packetizer/vc1.c` (along with inline support helpers from
//!   `modules/packetizer/packetizer_helper.h`, `modules/packetizer/hxxx_ep3b.h`,
//!   `modules/packetizer/iso_color_tables.h`, and `modules/codec/cc.h`)
//! - Copyright (C) 2001, 2002, 2006 VLC authors and VideoLAN
//! - Authors: Laurent Aimar <fenrir@via.ecp.fr>, Gildas Bazin <gbazin@videolan.org>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later (matching upstream VLC).

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for VC-1 elementary streams (`VLC_CODEC_VC1`).
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");

/// Annex-B / VC-1 startcode prefix (`0x00, 0x00, 0x01`).
pub const VC1_STARTCODE: [u8; 3] = [0x00, 0x00, 0x01];

/// Frame flags mirroring `vlc_frame.h` (`BLOCK_FLAG_*` / `VLC_FRAME_FLAG_*`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_HEADER: u32 = 0x0020;
pub const BLOCK_FLAG_END_OF_SEQUENCE: u32 = 0x0040;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;
pub const BLOCK_FLAG_TYPE_MASK: u32 =
    BLOCK_FLAG_TYPE_I | BLOCK_FLAG_TYPE_P | BLOCK_FLAG_TYPE_B | BLOCK_FLAG_TYPE_PB;

/// Maximum closed-caption buffer size (`CC_MAX_DATA_SIZE = 2 * 3 * 600`).
pub const CC_MAX_DATA_SIZE: usize = 2 * 3 * 600;

/// VC-1 Independent Decoding Unit (IDU) types (`idu_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum IduType {
    SequenceHeader = 0x0F,
    EntryPoint = 0x0E,
    Frame = 0x0D,
    Field = 0x0C,
    Slice = 0x0B,
    EndOfSequence = 0x0A,
    SequenceLevelUserData = 0x1F,
    EntryPointUserData = 0x1E,
    FrameUserData = 0x1D,
    FieldUserData = 0x1C,
    SliceUserData = 0x1B,
}

impl IduType {
    /// Converts a raw BDU startcode suffix byte into an `IduType` if known.
    pub const fn from_byte(byte: u8) -> Option<Self> {
        match byte {
            0x0F => Some(Self::SequenceHeader),
            0x0E => Some(Self::EntryPoint),
            0x0D => Some(Self::Frame),
            0x0C => Some(Self::Field),
            0x0B => Some(Self::Slice),
            0x0A => Some(Self::EndOfSequence),
            0x1F => Some(Self::SequenceLevelUserData),
            0x1E => Some(Self::EntryPointUserData),
            0x1D => Some(Self::FrameUserData),
            0x1C => Some(Self::FieldUserData),
            0x1B => Some(Self::SliceUserData),
            _ => None,
        }
    }
}

/// Video color primaries (`video_color_primaries_t` in `vlc_es.h`).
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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
}

/// Video transfer functions (`video_transfer_func_t` in `vlc_es.h`).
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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
}

/// Video YCbCr color space (`video_color_space_t` in `vlc_es.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VideoColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
    Bt2020,
}

/// Maps ISO/IEC 23001-8 color primaries code to `VideoColorPrimaries`.
pub fn iso_23001_8_cp_to_vlc_primaries(v: u8) -> VideoColorPrimaries {
    match v {
        1 => VideoColorPrimaries::Bt709,
        4 => VideoColorPrimaries::BT470_M,
        5 => VideoColorPrimaries::BT470_BG,
        6 => VideoColorPrimaries::SMPTE_170,
        7 => VideoColorPrimaries::SMPTE_240,
        9 => VideoColorPrimaries::Bt2020,
        12 => VideoColorPrimaries::DciP3,
        22 => VideoColorPrimaries::EBU_3213,
        _ => VideoColorPrimaries::Undef,
    }
}

/// Maps ISO/IEC 23001-8 transfer characteristics code to `VideoTransferFunc`.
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

/// Maps ISO/IEC 23001-8 matrix coefficients code to `VideoColorSpace`.
pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Minimal video format descriptor matching `video_format_t` fields used by `vc1.c`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub sar_num: u32,
    pub sar_den: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub primaries: VideoColorPrimaries,
    pub transfer: VideoTransferFunc,
    pub space: VideoColorSpace,
}

/// Minimal elementary stream format descriptor matching `es_format_t` fields used by `vc1.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub level: i32,
    pub packetized: bool,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

impl EsFormat {
    /// Creates a new video `EsFormat` for the given codec FourCC.
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            cat: EsCategory::Video,
            codec,
            profile: -1,
            level: -1,
            packetized: false,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }
}

/// Closed-caption stream descriptor returned by `Vc1Packetizer::get_cc` (`decoder_cc_desc_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DecoderCcDesc {
    pub i_608_channels: u8,
    pub i_708_channels: u64,
    pub i_reorder_depth: i32,
}

/// Error-free timestamp accumulator (`date_t` from `vlc_tick.h` / `mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DateState {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateState {
    pub fn new(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    pub fn change(&mut self, num: u32, den: u32) {
        if self.divider_num != 0 {
            self.remainder = ((self.remainder as u64 * num as u64) / self.divider_num as u64) as u32;
        }
        self.divider_num = num;
        self.divider_den = den;
    }

    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    pub fn get(&self) -> VlcTick {
        self.date
    }

    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div_num = self.divider_num as i128;
        let quot = dividend / div_num;
        let rem = (dividend % div_num) as u32;

        self.date = self.date.saturating_add(quot as VlcTick);
        let new_rem = self.remainder as u64 + rem as u64;
        if new_rem >= self.divider_num as u64 {
            self.date = self.date.saturating_add(1);
            self.remainder = (new_rem - self.divider_num as u64) as u32;
        } else {
            self.remainder = new_rem as u32;
        }
        self.date
    }
}

/// Reduces a fraction `num / den` (`vlc_ureduce`). When `max == 0`, reduces by exact GCD.
pub fn vlc_ureduce(num: u32, den: u32, max: u64) -> (u32, u32) {
    if num == 0 && den == 0 {
        return (0, 0);
    }
    if num == 0 {
        return (0, 1);
    }
    if den == 0 {
        return (1, 0);
    }
    let mut a = num as u64;
    let mut b = den as u64;
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    let mut r_num = (num as u64) / a;
    let mut r_den = (den as u64) / a;

    if max > 0 && (r_num > max || r_den > max) {
        let scale_num = if r_num > max { (r_num + max - 1) / max } else { 1 };
        let scale_den = if r_den > max { (r_den + max - 1) / max } else { 1 };
        let scale = scale_num.max(scale_den);
        r_num /= scale;
        r_den /= scale;
    }
    (r_num as u32, r_den as u32)
}

/// Bitstream reader with H.26x/VC-1 emulation-prevention-three-byte (`0x00 0x00 0x03`) stripping
/// matching `bs_t` + `hxxx_bsfw_ep3b_callbacks`.
#[derive(Debug, Clone)]
pub struct Ep3bBitReader<'a> {
    data: &'a [u8],
    pos: Option<usize>,
    left: u8,
    prev: u32,
    error: bool,
}

impl<'a> Ep3bBitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            pos: None,
            left: 0,
            prev: 0,
            error: false,
        }
    }

    pub fn error(&self) -> bool {
        self.error
    }

    fn forward_bytes(&mut self, count: usize) -> usize {
        if count == 0 {
            return 0;
        }
        let Some(mut idx) = self.pos else {
            if self.data.is_empty() {
                return 0;
            }
            self.pos = Some(0);
            if count == 1 {
                return 1;
            }
            let mut idx = 0usize;
            for _ in 1..count {
                idx += 1;
                if idx >= self.data.len() {
                    self.pos = Some(self.data.len());
                    return count;
                }
                let b = self.data[idx];
                self.prev = (self.prev << 1) | u32::from(b == 0);
                if b == 0x03 && (idx + 1) != self.data.len() && (self.prev & 0x06) == 0x06 {
                    idx += 1;
                    self.prev = u32::from(self.data[idx] == 0);
                }
            }
            self.pos = Some(idx);
            return count;
        };

        if idx >= self.data.len() {
            return 0;
        }

        for _ in 0..count {
            idx += 1;
            if idx >= self.data.len() {
                self.pos = Some(self.data.len());
                return count;
            }
            let b = self.data[idx];
            self.prev = (self.prev << 1) | u32::from(b == 0);
            if b == 0x03 && (idx + 1) != self.data.len() && (self.prev & 0x06) == 0x06 {
                idx += 1;
                self.prev = u32::from(self.data[idx] == 0);
            }
        }
        self.pos = Some(idx);
        count
    }

    fn refill(&mut self) -> i32 {
        if self.left == 0 {
            if self.forward_bytes(1) != 1 {
                return -1;
            }
            if let Some(idx) = self.pos {
                if idx < self.data.len() {
                    self.left = 8;
                }
            }
        }
        if self.left > 0 { 0 } else { 1 }
    }

    pub fn skip(&mut self, mut count: usize) {
        if count == 0 {
            return;
        }
        if self.refill() != 0 {
            self.error = true;
            return;
        }
        if count > self.left as usize {
            count -= self.left as usize;
            self.left = 0;
            let bytes = count / 8;
            if bytes > 0 && self.forward_bytes(bytes) != bytes {
                self.error = true;
                return;
            }
            let rem = (count % 8) as u8;
            if rem > 0 {
                if self.refill() == 0 {
                    self.left = 8 - rem;
                } else {
                    self.error = true;
                }
            }
        } else {
            self.left -= count as u8;
        }
    }

    pub fn read(&mut self, mut count: u8) -> u32 {
        let mut drop_bits = 0u8;
        let mut result = 0u32;

        if count > 32 {
            drop_bits = count - 32;
            count = 32;
        }

        while count > 0 {
            if self.refill() != 0 {
                self.error = true;
                break;
            }
            let cur_byte = self.data[self.pos.unwrap_or(0)] as u32;
            if self.left > count {
                let mask = (1u32 << count) - 1;
                let shr = self.left - count;
                result |= (cur_byte >> shr) & mask;
                self.left -= count;
                break;
            } else {
                let mask = (1u32 << self.left) - 1;
                let shr = count - self.left;
                if shr >= 32 {
                    result = 0;
                } else {
                    result |= (cur_byte & mask) << shr;
                }
                count -= self.left;
                self.left = 0;
            }
        }

        if drop_bits > 0 {
            self.skip(drop_bits as usize);
        }
        result
    }

    pub fn read1(&mut self) -> u32 {
        if self.refill() != 0 {
            self.error = true;
            return 0;
        }
        self.left -= 1;
        let cur_byte = self.data[self.pos.unwrap_or(0)] as u32;
        (cur_byte >> self.left) & 0x01
    }
}

/// Plain (non-EP3B) big-endian bitstream reader used for SCTE-20 closed-caption extraction.
struct PlainBitReader<'a> {
    data: &'a [u8],
    byte_idx: usize,
    bit_pos: u8,
}

impl<'a> PlainBitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_idx: 0,
            bit_pos: 0,
        }
    }

    fn read(&mut self, mut count: u8) -> u32 {
        let mut out = 0u32;
        while count > 0 {
            if self.byte_idx >= self.data.len() {
                out <<= count;
                break;
            }
            let avail = 8 - self.bit_pos;
            let take = count.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let bits = (self.data[self.byte_idx] >> shift) & mask;
            out = (out << take) | bits as u32;
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_idx += 1;
            }
            count -= take;
        }
        out
    }

    fn skip(&mut self, count: usize) {
        let total = self.bit_pos as usize + count;
        self.byte_idx = self.byte_idx.saturating_add(total / 8);
        self.bit_pos = (total % 8) as u8;
    }
}

/// Closed-caption payload format (`cc_payload_type_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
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

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
enum Cea708State {
    #[default]
    End,
    WaitBlockHeader,
    WaitExtBlockHeader,
    InBlock,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
struct Cea708Parser {
    pktsize: u8,
    seq: u8,
    sid_bs: u8,
    state: Cea708State,
}

/// Closed-caption extraction buffer and parser state (`cc_data_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CcData {
    pub i_708_channels: u64,
    pub i_608_channels: u8,
    pub b_reorder: bool,
    cea708: Cea708Parser,
    pub i_payload_type: CcPayloadType,
    i_payload_other_count: i32,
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
            i_708_channels: 0,
            i_608_channels: 0,
            b_reorder: false,
            cea708: Cea708Parser::default(),
            i_payload_type: CcPayloadType::None,
            i_payload_other_count: 0,
            data: Vec::new(),
        }
    }

    pub fn flush(&mut self) {
        self.data.clear();
        self.cea708.state = Cea708State::End;
    }

    fn probe_cea708_one_byte(&mut self, start: bool, cc: u8) {
        if start {
            let pkt_seq = cc >> 6;
            if pkt_seq > 0 && ((self.cea708.seq + 1) % 4) != pkt_seq {
                self.cea708.pktsize = 0;
                self.cea708.seq = pkt_seq;
                self.cea708.state = Cea708State::End;
            } else {
                self.cea708.seq = pkt_seq;
                let pktsize = cc & 63;
                self.cea708.pktsize = if pktsize == 0 { 127 } else { pktsize * 2 - 1 };
                self.cea708.state = Cea708State::WaitBlockHeader;
            }
        } else if self.cea708.pktsize == 0 {
            self.cea708.state = Cea708State::End;
        } else if self.cea708.state != Cea708State::End {
            match self.cea708.state {
                Cea708State::WaitBlockHeader => {
                    let mut sid = cc >> 5;
                    self.cea708.sid_bs = cc & 0x1F;
                    if sid != 0x00 && self.cea708.sid_bs != 0 {
                        if sid != 0x07 {
                            sid -= 1;
                            let mask = 1u64 << sid;
                            self.i_708_channels |= mask + (mask - 1);
                            self.cea708.state = Cea708State::InBlock;
                        } else if self.cea708.sid_bs < 2 {
                            self.cea708.state = Cea708State::End;
                        } else {
                            self.cea708.state = Cea708State::WaitExtBlockHeader;
                        }
                    } else {
                        self.cea708.state = Cea708State::End;
                    }
                }
                Cea708State::WaitExtBlockHeader => {
                    let extsid = cc & 0x3F;
                    if extsid >= 0x07 {
                        let mask = 1u64 << (extsid - 1);
                        self.i_708_channels |= mask + (mask - 1);
                    }
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708State::WaitBlockHeader;
                    } else {
                        self.cea708.state = Cea708State::InBlock;
                    }
                }
                Cea708State::InBlock => {
                    self.cea708.sid_bs = self.cea708.sid_bs.saturating_sub(1);
                    if self.cea708.sid_bs == 0 {
                        self.cea708.state = Cea708State::WaitBlockHeader;
                    }
                }
                Cea708State::End => {}
            }
            self.cea708.pktsize = self.cea708.pktsize.saturating_sub(1);
            if self.cea708.pktsize == 0 {
                self.cea708.state = Cea708State::End;
            }
        }
    }

    fn probe_cea708(&mut self, field: u8, cc: [u8; 2]) {
        self.probe_cea708_one_byte(field == 3, cc[0]);
        self.probe_cea708_one_byte(false, cc[1]);
    }

    fn append_data(&mut self, preamble: u8, cc: [u8; 2]) -> bool {
        if self.data.len() + 3 > CC_MAX_DATA_SIZE {
            return false;
        }
        let field = preamble & 0x03;
        if field == 0 || field == 1 {
            self.i_608_channels |= 3 << (2 * field);
        } else {
            self.probe_cea708(field, cc);
            self.i_708_channels |= 1;
        }
        self.data.push(preamble);
        self.data.push(cc[0]);
        self.data.push(cc[1]);
        true
    }

    pub fn extract(
        &mut self,
        payload_type: CcPayloadType,
        top_field_first: bool,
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
                let count_cc = (src[0] & 0x1F) as usize;
                if (src[0] & 0x40) == 0 {
                    return;
                }
                if src.len() < 2 + count_cc * 3 + 1 {
                    return;
                }
                if count_cc == 0 {
                    return;
                }
                if src[2 + count_cc * 3] != 0xFF {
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
                let truncate = (src[4] & 0x01) as usize;
                let count_cc2 = ((src[4] >> 1) & 0x1F) as usize;
                let total = 2 * count_cc2 + truncate;
                let mut rest = &src[5..];
                for _ in 0..total {
                    if rest.len() < 3 {
                        break;
                    }
                    if (rest[0] >> 1) == 0x7F {
                        let even_field: u8 = if (rest[0] & 0x01) != 0 { 0 } else { 1 };
                        let preamble = 0xFC | (0x03 & even_field);
                        if !self.append_data(preamble, [rest[1], rest[2]]) {
                            break;
                        }
                    }
                    rest = &rest[3..];
                }
                self.b_reorder = false;
            }
            CcPayloadType::ReplayTv => {
                if src.is_empty() {
                    return;
                }
                for chunk in src.chunks_exact(4) {
                    let field = (chunk[0] & 0x02) >> 1;
                    let preamble = 0xFC | (0x03 & field);
                    if !self.append_data(preamble, [chunk[2], chunk[3]]) {
                        return;
                    }
                }
                self.b_reorder = false;
            }
            CcPayloadType::Scte20 => {
                if src.len() < 2 {
                    return;
                }
                let mut s = PlainBitReader::new(&src[2..]);
                let cc_count = s.read(5);
                for _ in 0..cc_count {
                    s.skip(2);
                    let field_idx = s.read(2);
                    s.skip(5);
                    let mut cc = [0u8; 2];
                    for byte_slot in &mut cc {
                        let mut val = 0u8;
                        for k in 0..8 {
                            val |= (s.read(1) as u8) << k;
                        }
                        *byte_slot = val;
                    }
                    s.skip(1);
                    if field_idx == 0 {
                        continue;
                    }
                    let mut field = ((field_idx - 1) & 1) as u8;
                    if !top_field_first {
                        field ^= 1;
                    }
                    let preamble = 0xFC | (0x03 & field);
                    let _ = self.append_data(preamble, cc);
                }
                self.b_reorder = true;
            }
            CcPayloadType::Cdp => {
                if src.len() < 7 {
                    return;
                }
                let cdp_length = src[2] as usize;
                if cdp_length < 8 || cdp_length > src.len() {
                    return;
                }
                let cdp_flags = src[4];
                let mut rest = &src[7..];
                if (cdp_flags & (1 << 7)) != 0 {
                    if rest.len() < 5 {
                        return;
                    }
                    rest = &rest[5..];
                }
                if (cdp_flags & (1 << 6)) != 0 {
                    if rest.len() < 2 || rest[0] != 0x72 {
                        return;
                    }
                    let count_cc = (rest[1] & 0x1F) as usize;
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

    pub fn probe_and_extract(&mut self, top_field_first: bool, src: &[u8]) {
        if src.len() < 4 {
            return;
        }
        if src.starts_with(b"GA94") && src.len() >= 8 && src[4] == 0x03 {
            self.extract(CcPayloadType::Ga94, top_field_first, &src[5..]);
        } else if src.starts_with(&[0x43, 0x43, 0x01, 0xF8]) && src.len() > 5 {
            self.extract(CcPayloadType::Dvd, top_field_first, src);
        } else if src.len() >= 8
            && ((src[0..2] == [0xBB, 0x02] && src[4..6] == [0xCC, 0x02])
                || (src[0..2] == [0x99, 0x02] && src[4..6] == [0xAA, 0x02]))
        {
            self.extract(CcPayloadType::ReplayTv, top_field_first, src);
        } else if (src.starts_with(&[0x03, 0x81]) || src.starts_with(&[0x03, 0x01]))
            && src.len() > 2
        {
            self.extract(CcPayloadType::Scte20, top_field_first, src);
        } else if src[0] == 0x03 && (src[1] as usize) == src.len() - 2 {
            self.extract(CcPayloadType::Ga94, top_field_first, &src[2..]);
        } else if src[0] == 0x96 && src[1] == 0x69 {
            self.extract(CcPayloadType::Cdp, top_field_first, src);
        }
    }
}

/// Efficiently finds the first Annex-B `0x00 0x00 0x01` startcode in `data` (`startcode_FindAnnexB`).
pub fn startcode_find_annex_b(data: &[u8]) -> Option<usize> {
    data.windows(3).position(|w| w == VC1_STARTCODE)
}

/// Contiguous byte-queue abstraction mirroring VLC's `block_bytestream_t`.
#[derive(Debug, Clone, Default)]
struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    front_offset: usize,
    total_bytes: usize,
}

impl BlockBytestream {
    fn new() -> Self {
        Self::default()
    }

    fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    fn empty(&mut self) {
        self.blocks.clear();
        self.front_offset = 0;
        self.total_bytes = 0;
    }

    fn push(&mut self, frame: VlcFrame) {
        self.total_bytes += frame.data.len();
        self.blocks.push_back(frame);
    }

    fn remaining(&self) -> usize {
        self.total_bytes.saturating_sub(self.front_offset)
    }

    fn front_flags(&self) -> u32 {
        self.blocks.front().map_or(0, |b| b.flags)
    }

    fn front_remaining(&self) -> usize {
        self.blocks
            .front()
            .map_or(0, |b| b.data.len().saturating_sub(self.front_offset))
    }

    fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.front_offset >= front.data.len() {
                let removed = self.blocks.pop_front().expect("checked front");
                self.total_bytes -= removed.data.len();
                self.front_offset = 0;
            } else {
                break;
            }
        }
    }

    fn find_startcode_from_offset(&self, start_offset: usize, startcode: &[u8]) -> Option<usize> {
        if startcode.is_empty() || self.remaining() < start_offset + startcode.len() {
            return None;
        }

        let mut remaining_skip = start_offset + self.front_offset;
        let mut block_idx = 0usize;
        while block_idx < self.blocks.len() {
            let len = self.blocks[block_idx].data.len();
            if remaining_skip < len {
                break;
            }
            remaining_skip -= len;
            block_idx += 1;
        }
        if block_idx >= self.blocks.len() {
            return None;
        }

        let mut stream_pos = start_offset;
        let mut match_len = 0usize;
        let mut backup: Option<(usize, usize, usize)> = None;

        let mut cur_block_idx = block_idx;
        let mut cur_off = remaining_skip;

        while cur_block_idx < self.blocks.len() {
            let buf = &self.blocks[cur_block_idx].data;
            while cur_off < buf.len() {
                if match_len == 0 && startcode == VC1_STARTCODE && buf.len() - cur_off >= 3 {
                    if let Some(rel) = startcode_find_annex_b(&buf[cur_off..]) {
                        return Some(stream_pos + rel);
                    }
                    let advance = buf.len() - 2 - cur_off;
                    cur_off += advance;
                    stream_pos += advance;
                }

                if buf[cur_off] == startcode[match_len] {
                    if match_len == 0 {
                        backup = Some((cur_block_idx, cur_off, stream_pos));
                    }
                    if match_len + 1 == startcode.len() {
                        return Some(stream_pos - match_len);
                    }
                    match_len += 1;
                    cur_off += 1;
                    stream_pos += 1;
                } else if let Some((b_idx, b_off, b_pos)) = backup.take() {
                    cur_block_idx = b_idx;
                    cur_off = b_off + 1;
                    stream_pos = b_pos + 1;
                    match_len = 0;
                    if cur_off >= self.blocks[cur_block_idx].data.len() {
                        break;
                    }
                } else {
                    cur_off += 1;
                    stream_pos += 1;
                }
            }
            cur_block_idx += 1;
            cur_off = 0;
        }

        None
    }

    fn take_bytes(&mut self, mut count: usize, mut dst: Option<&mut Vec<u8>>) -> Option<(VlcTick, VlcTick)> {
        if self.remaining() < count {
            return None;
        }
        let first_ts = self.blocks.front().map(|b| (b.pts, b.dts));
        if count == 0 {
            return first_ts;
        }

        let mut offset = self.front_offset;
        let mut idx = 0usize;
        while idx < self.blocks.len() && count > 0 {
            let block_len = self.blocks[idx].data.len();
            let avail = block_len.saturating_sub(offset);
            let copy = count.min(avail);
            if copy > 0 {
                if let Some(ref mut out) = dst {
                    out.extend_from_slice(&self.blocks[idx].data[offset..offset + copy]);
                }
                count -= copy;
                offset += copy;
            }
            if count == 0 {
                break;
            }
            idx += 1;
            offset = 0;
        }

        for _ in 0..idx {
            if let Some(removed) = self.blocks.pop_front() {
                self.total_bytes -= removed.data.len();
            }
        }
        self.front_offset = offset;
        first_ts
    }

    fn skip_bytes(&mut self, count: usize) -> bool {
        self.take_bytes(count, None).is_some()
    }

    fn invalidate_front_timestamps(&mut self) {
        if let Some(front) = self.blocks.front_mut() {
            front.dts = VLC_TICK_INVALID;
            front.pts = VLC_TICK_INVALID;
        }
    }

    fn pop_tail_remainder(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.blocks.is_empty() {
            return None;
        }
        if self.blocks.len() == 1 {
            let mut front = self.blocks.pop_front()?;
            if self.front_offset > 0 {
                front.data.drain(..self.front_offset);
            }
            self.front_offset = 0;
            self.total_bytes = 0;
            return Some(front);
        }
        let back = self.blocks.pop_back()?;
        self.total_bytes -= back.data.len();
        Some(back)
    }
}

/// Parsed Sequence Header state (`sh` in `decoder_sys_t`).
#[derive(Debug, Clone, Default)]
pub struct SequenceHeaderState {
    pub p_sh: Option<VlcFrame>,
    pub b_advanced_profile: bool,
    pub b_interlaced: bool,
    pub b_frame_interpolation: bool,
    pub b_range_reduction: bool,
    pub b_has_bframe: bool,
}

/// Pure-Rust VC-1 video packetizer (`decoder_sys_t` + `packetizer_t` in `modules/packetizer/vc1.c`).
#[derive(Debug, Clone)]
pub struct Vc1Packetizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,

    bytestream: BlockBytestream,
    b_synched: bool,

    pub b_sequence_header: bool,
    pub sh: SequenceHeaderState,
    pub b_entry_point: bool,
    pub ep: Option<VlcFrame>,

    b_frame: bool,
    i_frame_dts: VlcTick,
    i_frame_pts: VlcTick,
    frame_fragments: Vec<VlcFrame>,
    dts: DateState,

    b_check_startcode: bool,

    i_cc_flags: u32,
    i_cc_pts: VlcTick,
    i_cc_dts: VlcTick,
    cc: CcData,
    cc_next: CcData,
}

impl Vc1Packetizer {
    /// Opens and initializes a VC-1 packetizer (`Open` in `modules/packetizer/vc1.c`).
    pub fn open(fmt_in: EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_VC1 {
            return Err(VlcError::Generic("unsupported codec, expected VC-1".to_string()));
        }

        let mut fmt_out = fmt_in.clone();
        let dts = if fmt_in.video.frame_rate != 0 && fmt_in.video.frame_rate_base != 0 {
            DateState::new(fmt_in.video.frame_rate * 2, fmt_in.video.frame_rate_base)
        } else {
            DateState::new(30000 * 2, 1000)
        };
        let b_check_startcode = fmt_in.packetized;

        let mut pack = Self {
            fmt_in,
            fmt_out: fmt_out.clone(),
            bytestream: BlockBytestream::new(),
            b_synched: false,
            b_sequence_header: false,
            sh: SequenceHeaderState::default(),
            b_entry_point: false,
            ep: None,
            b_frame: false,
            i_frame_dts: VLC_TICK_INVALID,
            i_frame_pts: VLC_TICK_INVALID,
            frame_fragments: Vec::new(),
            dts,
            b_check_startcode,
            i_cc_flags: 0,
            i_cc_pts: VLC_TICK_INVALID,
            i_cc_dts: VLC_TICK_INVALID,
            cc: CcData::new(),
            cc_next: CcData::new(),
        };

        if !fmt_out.extra.is_empty() {
            /* With (some) ASF the first byte has to be stripped */
            if fmt_out.extra[0] != 0x00 {
                fmt_out.extra.remove(0);
            }
            pack.fmt_out.extra = fmt_out.extra.clone();

            if !pack.fmt_out.extra.is_empty() {
                let header = pack.fmt_out.extra.clone();
                pack.packetizer_header(&header);
            }
        }

        Ok(pack)
    }

    /// Feeds extradata headers through the packetizer during initialization (`packetizer_Header`).
    fn packetizer_header(&mut self, header: &[u8]) {
        let mut init_block = Some(VlcFrame::new(header.to_vec()));
        while self.packetizer_packetize(Some(&mut init_block)).is_some() {}
        while self.packetizer_packetize(None).is_some() {}
        self.b_synched = false;
        self.bytestream.empty();
    }

    /// Packetizes an access unit (`Packetize` in `modules/packetizer/vc1.c`).
    ///
    /// Pass `Some(&mut opt_block)` for normal input (or `Some(&mut None)` / `None` to drain).
    /// When `opt_block` still contains trailing unconsumed data from a multi-frame input buffer,
    /// it is updated in-place so the caller can loop until `opt_block.is_none()`.
    pub fn packetize(&mut self, mut block_slot: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        if self.b_check_startcode {
            if let Some(ref mut slot) = block_slot {
                if let Some(block) = slot.as_mut() {
                    if !block.data.is_empty()
                        && (block.data.len() < VC1_STARTCODE.len()
                            || block.data[..VC1_STARTCODE.len()] != VC1_STARTCODE)
                    {
                        let idu_byte = if self.b_sequence_header
                            && self.sh.b_interlaced
                            && (block.data[0] & 0xC0) == 0xC0
                        {
                            IduType::Field as u8
                        } else {
                            IduType::Frame as u8
                        };
                        let mut prefixed = Vec::with_capacity(block.data.len() + 4);
                        prefixed.extend_from_slice(&VC1_STARTCODE);
                        prefixed.push(idu_byte);
                        prefixed.extend_from_slice(&block.data);
                        block.data = prefixed;
                    }
                }
            }
            self.b_check_startcode = false;
        }

        let p_au = self.packetizer_packetize(block_slot);
        if p_au.is_none() {
            self.b_check_startcode = self.fmt_in.packetized;
        }
        p_au
    }

    /// Convenience helper that feeds one optional input frame and collects all resulting access units.
    pub fn packetize_all(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        if let Some(frame) = input {
            let mut slot = Some(frame);
            loop {
                let had_input = slot.is_some();
                match self.packetize(Some(&mut slot)) {
                    Some(au) => out.push(au),
                    None => {
                        if !had_input || slot.is_none() {
                            break;
                        }
                    }
                }
            }
        } else {
            while let Some(au) = self.packetize(None) {
                out.push(au);
            }
        }
        out
    }

    /// Flushes the packetizer and resets pending frame state (`Flush` in `modules/packetizer/vc1.c`).
    pub fn flush(&mut self) {
        self.b_synched = false;
        self.bytestream.empty();
        self.packetize_reset(true);
    }

    /// Extracts queued closed-caption data and descriptor (`GetCc` in `modules/packetizer/vc1.c`).
    pub fn get_cc(&mut self) -> (VlcFrame, DecoderCcDesc) {
        let mut frame = VlcFrame::new(self.cc.data.clone());
        let ts = if self.cc.b_reorder {
            self.i_cc_pts
        } else {
            self.i_cc_dts
        };
        frame.dts = ts;
        frame.pts = ts;
        frame.flags = self.i_cc_flags & BLOCK_FLAG_TYPE_MASK;

        let desc = DecoderCcDesc {
            i_608_channels: self.cc.i_608_channels,
            i_708_channels: self.cc.i_708_channels,
            i_reorder_depth: if self.cc.b_reorder { 4 } else { -1 },
        };
        self.cc.flush();
        (frame, desc)
    }

    fn packetize_reset(&mut self, flush: bool) {
        if flush {
            self.frame_fragments.clear();
            self.b_frame = false;
        }
        self.i_frame_dts = VLC_TICK_INVALID;
        self.i_frame_pts = VLC_TICK_INVALID;
        self.dts.set(VLC_TICK_INVALID);
    }

    fn packetize_validate(&self, _au: &VlcFrame) -> VlcResult<()> {
        if self.dts.get() == VLC_TICK_INVALID {
            return Err(VlcError::Generic("need a starting pts/dts".to_string()));
        }
        Ok(())
    }

    fn packetize_drain(&mut self) -> Option<VlcFrame> {
        if self.b_frame {
            self.output_frame()
        } else {
            None
        }
    }

    fn packetizer_packetize(&mut self, mut block_slot: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let draining = block_slot.is_none();
        let incoming = match block_slot.as_deref_mut() {
            Some(slot) => slot.take(),
            None => None,
        };

        if let Some(out) = self.packetizer_packetize_block(draining, incoming) {
            if let Some(slot) = block_slot {
                *slot = self.bytestream.pop_tail_remainder();
            }
            return Some(out);
        }

        if draining {
            if let Some(out) = self.packetize_drain() {
                if self.packetize_validate(&out).is_ok() {
                    return Some(out);
                }
            }
        }
        None
    }

    fn packetizer_packetize_block(
        &mut self,
        draining: bool,
        incoming: Option<VlcFrame>,
    ) -> Option<VlcFrame> {
        if incoming.is_none() && self.bytestream.is_empty() {
            return None;
        }

        if let Some(ref blk) = incoming {
            if (blk.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                if let Some(drained) = self.packetizer_packetize_block(true, None) {
                    return Some(drained);
                }
                self.b_synched = false;
                self.bytestream.empty();
                self.packetize_reset(false);
            }
        }

        if let Some(blk) = incoming {
            self.bytestream.push(blk);
        }

        loop {
            if !self.b_synched {
                let Some(start_off) = self.bytestream.find_startcode_from_offset(0, &VC1_STARTCODE) else {
                    return None;
                };
                self.b_synched = true;
                if start_off > 0 {
                    self.bytestream.skip_bytes(start_off);
                    self.bytestream.flush();
                }
            }

            let block_size = match self
                .bytestream
                .find_startcode_from_offset(VC1_STARTCODE.len(), &VC1_STARTCODE)
            {
                Some(next_off) => next_off,
                None => {
                    if !draining || self.bytestream.is_empty() {
                        return None;
                    }
                    let rem = self.bytestream.remaining();
                    if rem == 0 {
                        return None;
                    }
                    if rem <= VC1_STARTCODE.len() && (self.bytestream.front_flags() & BLOCK_FLAG_AU_END) == 0 {
                        self.bytestream.skip_bytes(rem);
                        return None;
                    }
                    rem
                }
            };

            self.bytestream.flush();
            self.b_synched = false;

            if block_size < 4 {
                self.bytestream.skip_bytes(block_size);
                return None;
            }

            let front_flags = self.bytestream.front_flags();
            let front_rem = self.bytestream.front_remaining();

            let mut frag_data = Vec::with_capacity(block_size);
            let Some((pts, dts)) = self.bytestream.take_bytes(block_size, Some(&mut frag_data)) else {
                return None;
            };

            let mut frag = VlcFrame::new(frag_data);
            frag.pts = pts;
            frag.dts = dts;
            if (front_flags & BLOCK_FLAG_AU_END) != 0 && front_rem == block_size {
                frag.flags |= BLOCK_FLAG_AU_END;
            }

            let mut ts_used = false;
            let pic = self.parse_idu(&mut ts_used, frag);
            if ts_used && block_size < front_rem {
                self.bytestream.invalidate_front_timestamps();
            }

            let Some(pic) = pic else {
                continue;
            };
            if self.packetize_validate(&pic).is_err() {
                continue;
            }
            return Some(pic);
        }
    }

    /// Gathers sequence header and entry point into `fmt_out.extra` (`BuildExtraData`).
    fn build_extra_data(&mut self) {
        if !self.b_sequence_header || !self.b_entry_point {
            return;
        }
        let Some(ref sh) = self.sh.p_sh else {
            return;
        };
        let Some(ref ep) = self.ep else {
            return;
        };
        let mut extra = Vec::with_capacity(sh.data.len() + ep.data.len());
        extra.extend_from_slice(&sh.data);
        extra.extend_from_slice(&ep.data);
        self.fmt_out.extra = extra;
    }

    /// Finalizes and outputs the currently accumulated frame (`OutputFrame`).
    fn output_frame(&mut self) -> Option<VlcFrame> {
        if self.frame_fragments.is_empty() {
            self.b_frame = false;
            return None;
        }

        let i_pic_flags = self.frame_fragments[0].flags;
        let mut gathered_len: usize = self.frame_fragments.iter().map(|f| f.data.len()).sum();
        let mut total_length: VlcTick = self.frame_fragments.iter().map(|f| f.length).sum();

        let prepend_sh = if (i_pic_flags & BLOCK_FLAG_TYPE_I) != 0 {
            self.sh.p_sh.as_ref()
        } else {
            None
        };
        let prepend_ep = if (i_pic_flags & BLOCK_FLAG_TYPE_I) != 0 {
            self.ep.as_ref()
        } else {
            None
        };

        if let Some(sh) = prepend_sh {
            gathered_len += sh.data.len();
            total_length += sh.length;
        }
        if let Some(ep) = prepend_ep {
            gathered_len += ep.data.len();
            total_length += ep.length;
        }

        let mut data = Vec::with_capacity(gathered_len);
        if let Some(sh) = prepend_sh {
            data.extend_from_slice(&sh.data);
        }
        if let Some(ep) = prepend_ep {
            data.extend_from_slice(&ep.data);
        }
        for frag in &self.frame_fragments {
            data.extend_from_slice(&frag.data);
        }

        let mut i_dts = self.i_frame_dts;
        let mut i_pts = self.i_frame_pts;

        if i_dts == VLC_TICK_INVALID {
            i_dts = self.dts.get();
        } else {
            self.dts.set(i_dts);
        }

        if i_pts == VLC_TICK_INVALID && (!self.sh.b_has_bframe || (i_pic_flags & BLOCK_FLAG_TYPE_B) != 0)
        {
            i_pts = i_dts;
        }

        let mut pic = VlcFrame::new(data);
        pic.flags = i_pic_flags;
        pic.length = total_length;
        pic.dts = i_dts;
        pic.pts = i_pts;

        if self.fmt_out.video.frame_rate != 0 && self.fmt_out.video.frame_rate_base != 0 {
            self.dts.increment(2);
        }

        /* CC */
        self.i_cc_pts = i_pts;
        self.i_cc_dts = i_dts;
        self.i_cc_flags = i_pic_flags;

        self.cc = self.cc_next.clone();
        self.cc_next.flush();

        /* Reset context */
        self.b_frame = false;
        self.i_frame_dts = VLC_TICK_INVALID;
        self.i_frame_pts = VLC_TICK_INVALID;
        self.frame_fragments.clear();

        Some(pic)
    }

    /// Parses one VC-1 Independent Decoding Unit (`ParseIDU` in `modules/packetizer/vc1.c`).
    fn parse_idu(&mut self, ts_used: &mut bool, mut frag: VlcFrame) -> Option<VlcFrame> {
        let idu_byte = frag.data[3];
        let idu = IduType::from_byte(idu_byte);

        *ts_used = false;
        if !self.b_sequence_header && idu != Some(IduType::SequenceHeader) {
            return None;
        }
        if self.b_sequence_header && !self.b_entry_point && idu != Some(IduType::EntryPoint) {
            return None;
        }

        let mut pic = None;
        if self.b_frame
            && !matches!(
                idu,
                Some(
                    IduType::FrameUserData
                        | IduType::Field
                        | IduType::FieldUserData
                        | IduType::Slice
                        | IduType::SliceUserData
                        | IduType::EndOfSequence
                )
            )
        {
            pic = self.output_frame();
        }

        if self.i_frame_dts == VLC_TICK_INVALID && self.i_frame_pts == VLC_TICK_INVALID {
            self.i_frame_dts = frag.dts;
            self.i_frame_pts = frag.pts;
            *ts_used = true;
        }

        let is_header_idu = matches!(idu, Some(IduType::SequenceHeader | IduType::EntryPoint));

        match idu {
            Some(IduType::SequenceHeader) => {
                self.sh.p_sh = Some(frag.clone());

                /* Auto detect VC-1_SPMP_PESpacket_PayloadFormatHeader (SMPTE RP 227) */
                if frag.data.len() > 8 && (frag.data[4] & 0x80) == 0 {
                    let potential_width = u16::from_be_bytes([frag.data[4], frag.data[5]]) as u32;
                    let potential_height = u16::from_be_bytes([frag.data[6], frag.data[7]]) as u32;

                    if (2..=8192).contains(&potential_width)
                        && (2..=8192).contains(&potential_height)
                        && ((self.fmt_in.video.width == 0 && self.fmt_in.video.height == 0)
                            || (self.fmt_in.video.width == potential_width
                                && self.fmt_in.video.height == potential_height))
                    {
                        self.fmt_out.video.width = potential_width;
                        self.fmt_out.video.height = potential_height;

                        frag.data.drain(..4);
                        frag.data[..4].copy_from_slice(&[
                            0x00,
                            0x00,
                            0x01,
                            IduType::SequenceHeader as u8,
                        ]);
                    }
                }

                let mut s = Ep3bBitReader::new(&frag.data[4..]);
                self.fmt_out.profile = s.read(2) as i32;
                if self.fmt_out.profile == 3 {
                    self.fmt_out.level = s.read(3) as i32;

                    self.sh.b_advanced_profile = true;
                    self.sh.b_range_reduction = false;
                    self.sh.b_has_bframe = true;

                    s.skip(2 + 3 + 5 + 1);

                    self.fmt_out.video.width = 2 * s.read(12) + 2;
                    self.fmt_out.video.height = 2 * s.read(12) + 2;

                    s.skip(1); // pulldown
                    self.sh.b_interlaced = s.read(1) != 0;
                    s.skip(1); // frame counter
                    self.sh.b_frame_interpolation = s.read(1) != 0;
                    s.skip(1); // reserved
                    s.skip(1); // psf

                    if s.read(1) != 0 {
                        let display_width = s.read(14) + 1;
                        let display_height = s.read(14) + 1;

                        self.fmt_out.video.sar_num = display_width * self.fmt_out.video.height;
                        self.fmt_out.video.sar_den = display_height * self.fmt_out.video.width;

                        if s.read(1) != 0 {
                            const AR_TABLE: [[u32; 2]; 16] = [
                                [0, 0],
                                [1, 1],
                                [12, 11],
                                [10, 11],
                                [16, 11],
                                [40, 33],
                                [24, 11],
                                [20, 11],
                                [32, 11],
                                [80, 33],
                                [18, 11],
                                [15, 11],
                                [64, 33],
                                [160, 99],
                                [0, 0],
                                [0, 0],
                            ];
                            let ar_idx = s.read(4) as usize;
                            let (ar_w, ar_h) = if ar_idx == 15 {
                                (s.read(8), s.read(8))
                            } else {
                                (AR_TABLE[ar_idx][0], AR_TABLE[ar_idx][1])
                            };
                            let _ = vlc_ureduce(ar_w, ar_h, 0);
                        }
                    }

                    if s.read(1) != 0 {
                        let (fps_num, fps_den) = if s.read(1) != 0 {
                            (s.read(16) + 1, 32)
                        } else {
                            let nr = s.read(8);
                            let dn = s.read(4);
                            let num = match nr {
                                1 => 24000,
                                2 => 25000,
                                3 => 30000,
                                4 => 50000,
                                5 => 60000,
                                6 => 48000,
                                7 => 72000,
                                _ => 0,
                            };
                            let den = match dn {
                                1 => 1000,
                                2 => 1001,
                                _ => 0,
                            };
                            (num, den)
                        };

                        if fps_num != 0
                            && fps_den != 0
                            && (self.fmt_in.video.frame_rate == 0
                                || self.fmt_in.video.frame_rate_base == 0)
                        {
                            let (r_num, r_den) = vlc_ureduce(fps_num, fps_den, 0);
                            self.fmt_out.video.frame_rate = r_num;
                            self.fmt_out.video.frame_rate_base = r_den;

                            if !self.b_sequence_header {
                                self.dts.change(r_num * 2, r_den);
                            }
                        }
                    }

                    if s.read1() != 0 && self.fmt_in.video.primaries == VideoColorPrimaries::Undef {
                        self.fmt_out.video.primaries =
                            iso_23001_8_cp_to_vlc_primaries(s.read(8) as u8);
                        self.fmt_out.video.transfer =
                            iso_23001_8_tc_to_vlc_xfer(s.read(8) as u8);
                        self.fmt_out.video.space =
                            iso_23001_8_mc_to_vlc_coeffs(s.read(8) as u8);
                    }
                } else {
                    /* Simple and main profile */
                    self.sh.b_advanced_profile = false;
                    self.sh.b_interlaced = false;

                    s.skip(2 + 3 + 5 + 1 + 1 + 1 + 1 + 1 + 1 + 2 + 1 + 1 + 1 + 1);
                    self.sh.b_range_reduction = s.read(1) != 0;
                    self.sh.b_has_bframe = s.read(3) > 0;
                    s.skip(2); // quantizer
                    self.sh.b_frame_interpolation = s.read(1) != 0;
                }

                self.b_sequence_header = true;
                self.build_extra_data();
            }
            Some(IduType::EntryPoint) => {
                self.ep = Some(frag);
                self.b_entry_point = true;
                self.build_extra_data();
            }
            Some(IduType::Frame) => {
                let frame_flag = {
                    let mut s = Ep3bBitReader::new(&frag.data[4..]);
                    if self.sh.b_advanced_profile {
                        let mut fcm = 0;
                        if self.sh.b_interlaced && s.read(1) != 0 {
                            fcm = if s.read(1) != 0 { 1 } else { 2 };
                        }

                        if fcm == 1 {
                            match s.read(3) {
                                0..=2 => BLOCK_FLAG_TYPE_I,
                                3 => BLOCK_FLAG_TYPE_P,
                                4..=7 => BLOCK_FLAG_TYPE_B,
                                _ => 0,
                            }
                        } else if s.read(1) == 0 {
                            BLOCK_FLAG_TYPE_P
                        } else if s.read(1) == 0 {
                            BLOCK_FLAG_TYPE_B
                        } else if s.read(1) == 0 {
                            BLOCK_FLAG_TYPE_I
                        } else if s.read(1) == 0 {
                            BLOCK_FLAG_TYPE_B
                        } else {
                            BLOCK_FLAG_TYPE_P
                        }
                    } else {
                        if self.sh.b_frame_interpolation {
                            s.skip(1);
                        }
                        s.skip(2);
                        if self.sh.b_range_reduction {
                            s.skip(1);
                        }
                        if s.read(1) != 0 {
                            BLOCK_FLAG_TYPE_P
                        } else if !self.sh.b_has_bframe || s.read(1) != 0 {
                            BLOCK_FLAG_TYPE_I
                        } else {
                            BLOCK_FLAG_TYPE_B
                        }
                    }
                };
                self.frame_fragments.push(frag);
                if let Some(head) = self.frame_fragments.first_mut() {
                    head.flags |= frame_flag;
                }
                self.b_frame = true;
            }
            Some(IduType::FrameUserData) => {
                let size = frag.data.len() - 4;
                let mut data = Vec::with_capacity(size);
                {
                    let mut s = Ep3bBitReader::new(&frag.data[4..]);
                    while data.len() + 1 < size {
                        let byte = s.read(8) as u8;
                        if s.error() {
                            break;
                        }
                        data.push(byte);
                    }
                }
                const DVB1_USER_IDENTIFIER: [u8; 4] = [0x47, 0x41, 0x39, 0x34];
                if data.starts_with(&DVB1_USER_IDENTIFIER) {
                    self.cc_next.probe_and_extract(true, &data);
                }
                self.frame_fragments.push(frag);
            }
            _ => {
                if !is_header_idu {
                    self.frame_fragments.push(frag);
                }
            }
        }

        pic
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct BitWriter {
        bytes: Vec<u8>,
        cur: u8,
        bits_used: u8,
    }

    impl BitWriter {
        fn new() -> Self {
            Self {
                bytes: Vec::new(),
                cur: 0,
                bits_used: 0,
            }
        }

        fn push_bits(&mut self, val: u32, count: u8) {
            for shift in (0..count).rev() {
                let bit = ((val >> shift) & 1) as u8;
                self.cur = (self.cur << 1) | bit;
                self.bits_used += 1;
                if self.bits_used == 8 {
                    self.bytes.push(self.cur);
                    self.cur = 0;
                    self.bits_used = 0;
                }
            }
        }

        fn finish(mut self) -> Vec<u8> {
            if self.bits_used > 0 {
                self.cur <<= 8 - self.bits_used;
                self.bytes.push(self.cur);
            }
            self.bytes
        }
    }

    fn build_advanced_seq_header() -> Vec<u8> {
        let mut bw = BitWriter::new();
        bw.push_bits(3, 2); // profile = Advanced (3)
        bw.push_bits(1, 3); // level = L1
        bw.push_bits(0, 11); // chroma + frmrtq + bitrtq + postproc
        bw.push_bits((1920 - 2) / 2, 12); // width = 1920
        bw.push_bits((1080 - 2) / 2, 12); // height = 1080
        bw.push_bits(0, 1); // pulldown
        bw.push_bits(1, 1); // interlace
        bw.push_bits(0, 1); // tfcntrflag
        bw.push_bits(1, 1); // finterpflag
        bw.push_bits(0, 1); // reserved
        bw.push_bits(0, 1); // psf
        bw.push_bits(1, 1); // display_ext
        bw.push_bits(1920 - 1, 14); // display_width
        bw.push_bits(1080 - 1, 14); // display_height
        bw.push_bits(1, 1); // aspect_ratio_flag
        bw.push_bits(1, 4); // 1:1
        bw.push_bits(1, 1); // framerate_flag
        bw.push_bits(0, 1); // framerateind = 0
        bw.push_bits(1, 8); // nr = 1 -> 24000
        bw.push_bits(2, 4); // dn = 2 -> 1001
        bw.push_bits(1, 1); // color_format_flag
        bw.push_bits(1, 8); // BT.709 primaries
        bw.push_bits(1, 8); // BT.709 transfer
        bw.push_bits(1, 8); // BT.709 space

        let mut idu = vec![0x00, 0x00, 0x01, IduType::SequenceHeader as u8];
        idu.extend_from_slice(&bw.finish());
        idu
    }

    #[test]
    fn test_constants_and_color_tables() {
        assert_eq!(VLC_CODEC_VC1, VlcFourcc::from_bytes(*b"VC-1"));
        assert_eq!(IduType::from_byte(0x0F), Some(IduType::SequenceHeader));
        assert_eq!(IduType::from_byte(0x0D), Some(IduType::Frame));
        assert_eq!(IduType::from_byte(0x99), None);

        assert_eq!(iso_23001_8_cp_to_vlc_primaries(1), VideoColorPrimaries::Bt709);
        assert_eq!(iso_23001_8_cp_to_vlc_primaries(22), VideoColorPrimaries::EBU_3213);
        assert_eq!(iso_23001_8_tc_to_vlc_xfer(16), VideoTransferFunc::SmpteSt2084);
        assert_eq!(iso_23001_8_mc_to_vlc_coeffs(9), VideoColorSpace::Bt2020);
    }

    #[test]
    fn test_advanced_profile_packetize_and_extradata() {
        let mut pack = Vc1Packetizer::open(EsFormat::new_video(VLC_CODEC_VC1)).unwrap();

        let sh = build_advanced_seq_header();
        let ep = vec![0x00, 0x00, 0x01, IduType::EntryPoint as u8, 0xAA, 0xBB];
        // Advanced interlaced, progressive fcm (0), I-frame ('110') -> 0b0110_0000 = 0x60
        let i_frame = vec![0x00, 0x00, 0x01, IduType::Frame as u8, 0x60, 0x11];
        // Progressive fcm (0), P-frame ('0') -> 0b0000_0000 = 0x00
        let p_frame = vec![0x00, 0x00, 0x01, IduType::Frame as u8, 0x00, 0x22];

        let mut stream = Vec::new();
        stream.extend_from_slice(&sh);
        stream.extend_from_slice(&ep);
        stream.extend_from_slice(&i_frame);
        stream.extend_from_slice(&p_frame);

        let mut input = VlcFrame::new(stream);
        input.dts = VLC_TICK_0 + 100_000;
        input.pts = VLC_TICK_0 + 100_000;

        let mut out = pack.packetize_all(Some(input));
        out.extend(pack.packetize_all(None));

        assert_eq!(pack.fmt_out.profile, 3);
        assert_eq!(pack.fmt_out.level, 1);
        assert_eq!(pack.fmt_out.video.width, 1920);
        assert_eq!(pack.fmt_out.video.height, 1080);
        assert_eq!(pack.fmt_out.video.frame_rate, 24000);
        assert_eq!(pack.fmt_out.video.frame_rate_base, 1001);
        assert_eq!(pack.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pack.fmt_out.video.transfer, VideoTransferFunc::Bt709);
        assert_eq!(pack.fmt_out.video.space, VideoColorSpace::Bt709);

        let mut expected_extra = sh.clone();
        expected_extra.extend_from_slice(&ep);
        assert_eq!(pack.fmt_out.extra, expected_extra);

        assert_eq!(out.len(), 2);
        assert_ne!(out[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert!(out[0].data.starts_with(&expected_extra));
        assert!(out[0].data.ends_with(&i_frame));
        assert_eq!(out[0].dts, VLC_TICK_0 + 100_000);

        assert_ne!(out[1].flags & BLOCK_FLAG_TYPE_P, 0);
        assert_eq!(out[1].data, p_frame);
        assert!(out[1].dts > out[0].dts);
    }

    #[test]
    fn test_asf_startcode_fixup_and_simple_profile() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_VC1);
        fmt.packetized = true;
        // Leading non-zero ASF byte (0x01) followed by Simple/Main Sequence Header + Entry Point
        // Simple profile (00), res/rates/flags -> 22 bits -> range_red=0, maxbframes=0, quant=0, finterp=0
        fmt.extra = vec![
            0x01,
            0x00, 0x00, 0x01, IduType::SequenceHeader as u8, 0x00, 0x00, 0x00, 0x00,
            0x00, 0x00, 0x01, IduType::EntryPoint as u8, 0x55,
        ];

        let mut pack = Vc1Packetizer::open(fmt).unwrap();
        assert!(pack.b_sequence_header);
        assert!(pack.b_entry_point);
        assert!(!pack.sh.b_advanced_profile);

        // Packetized frame missing Annex-B startcode: Simple profile with no B-frames,
        // 2-bit frmcnt=0, 1-bit ptype=0 (I-frame) => 0x00.
        let mut frame = VlcFrame::new(vec![0x00, 0xAA]);
        frame.dts = VLC_TICK_0 + 50_000;
        frame.pts = VLC_TICK_0 + 50_000;

        let mut out = pack.packetize_all(Some(frame));
        out.extend(pack.packetize_all(None));
        assert_eq!(out.len(), 1);
        assert_ne!(out[0].flags & BLOCK_FLAG_TYPE_I, 0);
        assert!(out[0].data.ends_with(&[0x00, 0x00, 0x01, IduType::Frame as u8, 0x00, 0xAA]));
    }

    #[test]
    fn test_user_data_ga94_closed_captions() {
        let mut pack = Vc1Packetizer::open(EsFormat::new_video(VLC_CODEC_VC1)).unwrap();

        let sh = build_advanced_seq_header();
        let ep = vec![0x00, 0x00, 0x01, IduType::EntryPoint as u8, 0xAA];
        let i_frame = vec![0x00, 0x00, 0x01, IduType::Frame as u8, 0x60, 0x11];
        // GA94 user data: "GA94", 0x03, cc_header(0x41: process=1, cc_count=1), 0xFF,
        // cc_pkt(0xFC = field 0, 0x20, 0x21), marker 0xFF, trailing 0x80 flush byte.
        let user_data = vec![
            0x00, 0x00, 0x01, IduType::FrameUserData as u8,
            b'G', b'A', b'9', b'4', 0x03, 0x41, 0xFF, 0xFC, 0x20, 0x21, 0xFF, 0x80,
        ];

        let mut stream = Vec::new();
        stream.extend_from_slice(&sh);
        stream.extend_from_slice(&ep);
        stream.extend_from_slice(&i_frame);
        stream.extend_from_slice(&user_data);

        let mut input = VlcFrame::new(stream);
        input.dts = VLC_TICK_0 + 200_000;
        input.pts = VLC_TICK_0 + 240_000;

        let mut out = pack.packetize_all(Some(input));
        out.extend(pack.packetize_all(None));
        assert_eq!(out.len(), 1);

        let (cc_frame, desc) = pack.get_cc();
        assert_eq!(cc_frame.data, vec![0xFC, 0x20, 0x21]);
        assert_eq!(cc_frame.pts, VLC_TICK_0 + 240_000);
        assert_eq!(desc.i_608_channels, 0x03);
        assert_eq!(desc.i_reorder_depth, 4);

        let (cc_after, _) = pack.get_cc();
        assert!(cc_after.data.is_empty());
    }

    #[test]
    fn test_flush_clears_pending_frame() {
        let mut pack = Vc1Packetizer::open(EsFormat::new_video(VLC_CODEC_VC1)).unwrap();
        let sh = build_advanced_seq_header();
        let ep = vec![0x00, 0x00, 0x01, IduType::EntryPoint as u8, 0xAA];
        let i_frame = vec![0x00, 0x00, 0x01, IduType::Frame as u8, 0x60, 0x11];

        let mut stream = Vec::new();
        stream.extend_from_slice(&sh);
        stream.extend_from_slice(&ep);
        stream.extend_from_slice(&i_frame);

        let mut input = VlcFrame::new(stream);
        input.dts = VLC_TICK_0 + 10_000;
        input.pts = VLC_TICK_0 + 10_000;

        // Without drain, i_frame stays buffered pending the next startcode.
        let out = pack.packetize_all(Some(input));
        assert!(out.is_empty());

        pack.flush();
        let drained = pack.packetize_all(None);
        assert!(drained.is_empty());
    }
}
