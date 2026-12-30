//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpeg4video.c`.
//!
//! Copyright (C) 2001-2006 VLC authors and VideoLAN
//! Authors: Gildas Bazin <gbazin@videolan.org>,
//!          Laurent Aimar <fenrir@via.ecp.fr>,
//!          Eric Petit <titer@videolan.org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VLC provenance.

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC for MPEG-4 Part 2 Video (`VLC_CODEC_MP4V`).
pub const VLC_CODEC_MP4V: VlcFourcc = VlcFourcc::from_bytes(*b"mp4v");

/// MPEG-4 Simple Profile constant from `mpeg4video.h`.
pub const PROFILE_MPEG4_SIMPLE: i32 = 0;

/// Bitmasks and start codes from `modules/packetizer/mpeg4video.c`.
pub const VIDEO_OBJECT_MASK: u32 = 0x01f;
pub const VIDEO_OBJECT_LAYER_MASK: u32 = 0x00f;

pub const VIDEO_OBJECT_START_CODE: u32 = 0x100;
pub const VIDEO_OBJECT_LAYER_START_CODE: u32 = 0x120;
pub const RESERVED_START_CODE: u32 = 0x130;
pub const VISUAL_OBJECT_SEQUENCE_START_CODE: u32 = 0x1b0;
pub const VISUAL_OBJECT_SEQUENCE_END_CODE: u32 = 0x1b1;
pub const USER_DATA_START_CODE: u32 = 0x1b2;
pub const GROUP_OF_VOP_START_CODE: u32 = 0x1b3;
pub const VIDEO_SESSION_ERROR_CODE: u32 = 0x1b4;
pub const VISUAL_OBJECT_START_CODE: u32 = 0x1b5;
pub const VOP_START_CODE: u32 = 0x1b6;
pub const FACE_OBJECT_START_CODE: u32 = 0x1ba;
pub const FACE_OBJECT_PLANE_START_CODE: u32 = 0x1bb;
pub const MESH_OBJECT_START_CODE: u32 = 0x1bc;
pub const MESH_OBJECT_PLANE_START_CODE: u32 = 0x1bd;
pub const STILL_TEXTURE_OBJECT_START_CODE: u32 = 0x1be;
pub const TEXTURE_SPATIAL_LAYER_START_CODE: u32 = 0x1bf;
pub const TEXTURE_SNR_LAYER_START_CODE: u32 = 0x1c0;

/// Annex-B / MPEG-4 start code prefix (`p_mp4v_startcode`).
pub const MP4V_STARTCODE: [u8; 3] = [0x00, 0x00, 0x01];

/// Minimum access-unit size passed to `packetizer_Init`.
pub const MP4V_AU_MIN_SIZE: usize = 4;

/// Frame flags matching `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_TYPE_P: u32 = 0x0004;
pub const BLOCK_FLAG_TYPE_B: u32 = 0x0008;
pub const BLOCK_FLAG_TYPE_PB: u32 = 0x0010;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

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

impl VideoColorPrimaries {
    pub const SRGB: Self = Self::Bt709;
    pub const SMPTE_170: Self = Self::Bt601_525;
    pub const SMPTE_240: Self = Self::Bt601_525;
    pub const EBU_3213: Self = Self::Bt601_625;
    pub const BT470_BG: Self = Self::Bt601_625;
    pub const BT470_M: Self = Self::Fcc1953;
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

impl VideoTransferFunc {
    pub const BT2020: Self = Self::Bt709;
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

/// Video format subset used by `mpeg4video.c` (`video_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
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
    pub color_range: VideoColorRange,
}

/// Elementary stream format subset used by `mpeg4video.c` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub profile: i32,
    pub extra: Vec<u8>,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Video,
            codec: VLC_CODEC_MP4V,
            profile: -1,
            extra: Vec::new(),
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    pub fn new_mp4v() -> Self {
        Self::default()
    }
}

/// Aspect ratio descriptor (`h26x_aspect_ratio_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct H26xAspectRatio {
    pub aspect_ratio_idc: u8,
    pub sar_width: u16,
    pub sar_height: u16,
}

/// Color description (`h26x_colour_description_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct H26xColourDescription {
    pub colour_primaries: u8,
    pub transfer_characteristics: u8,
    pub matrix_coeffs: u8,
    pub full_range_flag: u8,
}

impl Default for H26xColourDescription {
    fn default() -> Self {
        Self {
            colour_primaries: 1,
            transfer_characteristics: 1,
            matrix_coeffs: 1,
            full_range_flag: 0,
        }
    }
}

/// Read a big-endian 32-bit unsigned integer (`GetDWBE`).
#[inline]
pub fn get_dwbe(buf: &[u8]) -> Option<u32> {
    if buf.len() < 4 {
        None
    } else {
        Some(u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]))
    }
}

/// Integer base-2 logarithm matching `vlc_log2` in `h26x_nal_common.h`.
pub fn vlc_log2(mut v: u32) -> u32 {
    const VLC_LOG2_TABLE: [u32; 16] = [0, 0, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3];
    let mut n = 0;
    if (v & 0xffff_0000) != 0 {
        v >>= 16;
        n += 16;
    }
    if (v & 0xff00) != 0 {
        v >>= 8;
        n += 8;
    }
    if (v & 0xf0) != 0 {
        v >>= 4;
        n += 4;
    }
    n + VLC_LOG2_TABLE[v as usize]
}

/// Sample count to `VlcTick` conversion matching `vlc_tick_from_samples` in `vlc_tick.h`.
#[inline]
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Map ISO/IEC 23001-8 colour primaries to `VideoColorPrimaries`.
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

/// Map ISO/IEC 23001-8 transfer characteristics to `VideoTransferFunc`.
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

/// Map ISO/IEC 23001-8 matrix coefficients to `VideoColorSpace`.
pub fn iso_23001_8_mc_to_vlc_coeffs(v: u8) -> VideoColorSpace {
    match v {
        1 => VideoColorSpace::Bt709,
        5 | 6 => VideoColorSpace::Bt601,
        9 | 10 => VideoColorSpace::Bt2020,
        _ => VideoColorSpace::Undef,
    }
}

/// Convert `H26xAspectRatio` to `(sar_num, sar_den)` (`h26x_get_aspect_ratio`).
pub fn h26x_get_aspect_ratio(ar: &H26xAspectRatio) -> Option<(u32, u32)> {
    if ar.aspect_ratio_idc != 255 {
        const AR_TABLE: [[u32; 2]; 16] = [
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
            [4, 3],
            [3, 2],
            [2, 1],
        ];
        if ar.aspect_ratio_idc == 0 || ar.aspect_ratio_idc >= 17 {
            return None;
        }
        let pair = AR_TABLE[(ar.aspect_ratio_idc - 1) as usize];
        Some((pair[0], pair[1]))
    } else {
        Some((ar.sar_width as u32, ar.sar_height as u32))
    }
}

/// Convert `H26xColourDescription` into VLC video colorimetry fields (`h26x_get_colorimetry`).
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

/// Extract MPEG-4 Visual Object Sequence profile (`mpeg4video_get_profile`).
pub fn mpeg4video_get_profile(buf: &[u8]) -> Option<i32> {
    let mut i = 0;
    while buf.len().saturating_sub(i) > 4 {
        if get_dwbe(&buf[i..]) == Some(VISUAL_OBJECT_SEQUENCE_START_CODE) {
            return Some((buf[i + 4] >> 4) as i32);
        }
        i += 1;
    }
    None
}

/// Find the first Annex-B `0x00 0x00 0x01` start code offset (`startcode_FindAnnexB`).
pub fn startcode_find_annex_b(buf: &[u8]) -> Option<usize> {
    if buf.len() < 3 {
        return None;
    }
    buf.windows(3).position(|w| w == MP4V_STARTCODE)
}

/// MSB-first bitstream reader mirroring VLC's `bs_t`.
#[derive(Debug, Clone)]
pub struct BitReader<'a> {
    data: &'a [u8],
    byte_pos: usize,
    bit_left: u8,
}

impl<'a> BitReader<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_left: 8,
        }
    }

    pub fn remain_bits(&self) -> usize {
        if self.byte_pos >= self.data.len() {
            0
        } else {
            (self.data.len() - self.byte_pos - 1) * 8 + self.bit_left as usize
        }
    }

    pub fn read(&mut self, mut count: u8) -> u32 {
        if count == 0 {
            return 0;
        }
        if count > 32 {
            self.skip((count - 32) as usize);
            count = 32;
        }

        let mut result: u32 = 0;
        while count > 0 {
            if self.byte_pos >= self.data.len() {
                result <<= count;
                break;
            }
            let cur = self.data[self.byte_pos];
            if count < self.bit_left {
                let shift = self.bit_left - count;
                let mask = (1u32 << count) - 1;
                result = (result << count) | (((cur as u32) >> shift) & mask);
                self.bit_left -= count;
                count = 0;
            } else {
                let take = self.bit_left;
                let mask = (1u32 << take) - 1;
                result = (result << take) | ((cur as u32) & mask);
                count -= take;
                self.byte_pos += 1;
                self.bit_left = 8;
            }
        }
        result
    }

    #[inline]
    pub fn read1(&mut self) -> bool {
        self.read(1) != 0
    }

    pub fn skip(&mut self, count: usize) {
        if count == 0 || self.byte_pos >= self.data.len() {
            return;
        }
        let avail = self.remain_bits();
        if count >= avail {
            self.byte_pos = self.data.len();
            self.bit_left = 8;
            return;
        }
        let total_bits_from_byte_start = (8 - self.bit_left as usize) + count;
        self.byte_pos += total_bits_from_byte_start / 8;
        self.bit_left = 8 - (total_bits_from_byte_start % 8) as u8;
    }
}

/// Byte stream queue matching `block_bytestream_t` semantics used by `packetizer_helper.h`.
#[derive(Debug, Clone, Default)]
struct Bytestream {
    blocks: VecDeque<VlcFrame>,
    head_offset: usize,
}

impl Bytestream {
    fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    fn clear(&mut self) {
        self.blocks.clear();
        self.head_offset = 0;
    }

    fn push(&mut self, frame: VlcFrame) {
        if frame.data.is_empty() {
            return;
        }
        self.blocks.push_back(frame);
    }

    fn remaining(&self) -> usize {
        let total: usize = self.blocks.iter().map(|b| b.data.len()).sum();
        total.saturating_sub(self.head_offset)
    }

    fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.head_offset >= front.data.len() {
                self.head_offset -= front.data.len();
                self.blocks.pop_front();
            } else {
                break;
            }
        }
    }

    fn skip_bytes(&mut self, mut count: usize) {
        while count > 0 {
            let Some(front) = self.blocks.front() else {
                self.head_offset = 0;
                return;
            };
            let avail = front.data.len().saturating_sub(self.head_offset);
            if count < avail {
                self.head_offset += count;
                return;
            }
            count -= avail;
            self.blocks.pop_front();
            self.head_offset = 0;
        }
    }

    fn get_bytes(&mut self, count: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(count);
        let mut rem = count;
        let mut idx = 0;
        let mut off = self.head_offset;
        while rem > 0 && idx < self.blocks.len() {
            let slice = &self.blocks[idx].data;
            if off >= slice.len() {
                off -= slice.len();
                idx += 1;
                continue;
            }
            let take = rem.min(slice.len() - off);
            out.extend_from_slice(&slice[off..off + take]);
            rem -= take;
            off += take;
            if off >= slice.len() {
                off = 0;
                idx += 1;
            }
        }
        self.skip_bytes(count);
        out
    }

    /// Find `0x00 0x00 0x01` starting from `start_offset` relative to `head_offset`.
    fn find_startcode_from_offset(&self, start_offset: usize) -> Option<usize> {
        let total = self.remaining();
        if total < start_offset + MP4V_STARTCODE.len() {
            return None;
        }

        // Fast path when scanning solely within the head block.
        if let Some(front) = self.blocks.front() {
            let front_start = self.head_offset + start_offset;
            if self.blocks.len() == 1 {
                if front_start >= front.data.len() {
                    return None;
                }
                return startcode_find_annex_b(&front.data[front_start..])
                    .map(|pos| start_offset + pos);
            }
        }

        // General multi-block scan matching `block_FindStartcodeFromOffset`.
        let mut pos = start_offset;
        let mut block_idx = 0usize;
        let mut in_block_off = self.head_offset + start_offset;
        while block_idx < self.blocks.len() {
            let len = self.blocks[block_idx].data.len();
            if in_block_off < len {
                break;
            }
            in_block_off -= len;
            block_idx += 1;
        }

        let mut match_len = 0usize;
        while block_idx < self.blocks.len() {
            let data = &self.blocks[block_idx].data;
            if match_len == 0 && in_block_off + 3 <= data.len() {
                if let Some(rel) = startcode_find_annex_b(&data[in_block_off..]) {
                    return Some(pos + rel);
                }
                let advance = data.len() - in_block_off;
                pos += advance;
                if data.ends_with(&[0x00, 0x00]) {
                    match_len = 2;
                } else if data.ends_with(&[0x00]) {
                    match_len = 1;
                }
                block_idx += 1;
                in_block_off = 0;
                continue;
            }

            for &b in &data[in_block_off..] {
                if b == MP4V_STARTCODE[match_len] {
                    match_len += 1;
                    if match_len == MP4V_STARTCODE.len() {
                        return Some(pos + 1 - MP4V_STARTCODE.len());
                    }
                } else if match_len > 0 {
                    // Retry overlap for [0, 0, 0, 1] -> stay at match_len == 2 if b == 0.
                    if match_len == 2 && b == 0x00 {
                        match_len = 2;
                    } else if b == 0x00 {
                        match_len = 1;
                    } else {
                        match_len = 0;
                    }
                }
                pos += 1;
            }
            block_idx += 1;
            in_block_off = 0;
        }

        None
    }

    fn head_meta(&self) -> Option<(VlcTick, VlcTick, u32, usize)> {
        let front = self.blocks.front()?;
        let avail = front.data.len().saturating_sub(self.head_offset);
        Some((front.pts, front.dts, front.flags, avail))
    }

    fn clear_head_timestamps(&mut self) {
        if let Some(front) = self.blocks.front_mut() {
            front.pts = VLC_TICK_INVALID;
            front.dts = VLC_TICK_INVALID;
        }
    }
}

/// MPEG-4 Part 2 video packetizer (`decoder_sys_t` + `decoder_t` state).
#[derive(Debug, Clone)]
pub struct Mpeg4VideoPacketizer {
    pub fmt_in: EsFormat,
    pub fmt_out: EsFormat,

    bytestream: Bytestream,
    synched: bool,

    interpolated_pts: VlcTick,
    interpolated_dts: VlcTick,
    last_ref_pts: VlcTick,
    last_time_ref: u64,
    time_ref: u64,
    last_time: i64,
    last_timeincr: u32,

    flags: u32,
    fps_num: u16,
    b_frame: bool,

    /// Current frame fragments being assembled (`p_frame`).
    frame_fragments: Vec<VlcFrame>,
}

impl Mpeg4VideoPacketizer {
    /// Open and initialize the MPEG-4 video packetizer (`Open` in `mpeg4video.c`).
    pub fn open(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MP4V {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected mp4v",
                fmt_in.codec
            )));
        }

        let mut fmt_out = fmt_in.clone();
        fmt_out.codec = VLC_CODEC_MP4V;

        let mut pkt = Self {
            fmt_in: fmt_in.clone(),
            fmt_out,
            bytestream: Bytestream::default(),
            synched: false,
            interpolated_pts: VLC_TICK_INVALID,
            interpolated_dts: VLC_TICK_INVALID,
            last_ref_pts: VLC_TICK_INVALID,
            last_time_ref: 0,
            time_ref: 0,
            last_time: 0,
            last_timeincr: 0,
            flags: 0,
            fps_num: 0,
            b_frame: false,
            frame_fragments: Vec::new(),
        };

        if !pkt.fmt_out.extra.is_empty() {
            if let Some(profile) = mpeg4video_get_profile(&pkt.fmt_out.extra) {
                pkt.fmt_out.profile = profile;
            }
            let vol = pkt.fmt_out.extra.clone();
            let _ = pkt.parse_vol(&vol);
        }

        Ok(pkt)
    }

    /// Flush internal packetizer buffers and reset timestamp state (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.synched = false;
        self.bytestream.clear();
        self.reset(true);
    }

    /// Reset packetizer state (`PacketizeReset`).
    pub fn reset(&mut self, flush: bool) {
        if flush {
            self.frame_fragments.clear();
        }
        self.interpolated_pts = VLC_TICK_INVALID;
        self.interpolated_dts = VLC_TICK_INVALID;
        self.last_ref_pts = VLC_TICK_INVALID;
        self.last_time_ref = 0;
        self.time_ref = 0;
        self.last_time = 0;
        self.last_timeincr = 0;
    }

    /// Packetize input frames or drain remaining buffered access units (`Packetize`).
    ///
    /// Mirrors `packetizer_PacketizeBlock` semantics:
    /// - Pass `Some(frame)` inside `input` to feed data; `*input` is consumed
    ///   (`None`) unless an access unit is drained first due to a discontinuity flag.
    /// - Pass `None` to drain buffered data at end-of-stream.
    pub fn packetize(&mut self, input: &mut Option<VlcFrame>) -> Option<VlcFrame> {
        if input.is_none() && self.bytestream.is_empty() {
            return None;
        }

        if let Some(ref frame) = *input {
            if (frame.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                let mut none_drain = None;
                if let Some(drained) = self.packetize(&mut none_drain) {
                    return Some(drained);
                }
                self.synched = false;
                self.bytestream.clear();
                self.reset(false);
            }
        }

        let draining = input.is_none();
        if let Some(frame) = input.take() {
            self.bytestream.push(frame);
        }

        self.packetize_inner(draining)
    }

    /// Feed a single input frame and collect all emitted access units.
    pub fn packetize_frame(&mut self, frame: VlcFrame) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        let mut pending = Some(frame);
        while pending.is_some() {
            if let Some(au) = self.packetize(&mut pending) {
                out.push(au);
            } else {
                break;
            }
        }
        while let Some(au) = self.packetize_drain() {
            out.push(au);
        }
        out
    }

    /// Drain buffered access units at end-of-stream (`packetizer_Packetize(&pack, NULL)`).
    pub fn packetize_drain(&mut self) -> Option<VlcFrame> {
        if self.bytestream.is_empty() {
            return None;
        }
        self.packetize_inner(true)
    }

    fn packetize_inner(&mut self, draining: bool) -> Option<VlcFrame> {
        loop {
            if !self.synched {
                let Some(start_off) = self.bytestream.find_startcode_from_offset(0) else {
                    if draining {
                        self.bytestream.clear();
                    }
                    return None;
                };
                self.synched = true;
                if start_off > 0 {
                    self.bytestream.skip_bytes(start_off);
                    self.bytestream.flush();
                }
            }

            let block_size = match self.bytestream.find_startcode_from_offset(MP4V_STARTCODE.len())
            {
                Some(next_off) => next_off,
                None => {
                    if !draining || self.bytestream.is_empty() {
                        return None;
                    }
                    let remaining = self.bytestream.remaining();
                    if remaining == 0 {
                        return None;
                    }
                    let head_au_end = self
                        .bytestream
                        .head_meta()
                        .map(|(_, _, flags, _)| (flags & BLOCK_FLAG_AU_END) != 0)
                        .unwrap_or(false);
                    if remaining <= MP4V_STARTCODE.len() && !head_au_end {
                        self.bytestream.skip_bytes(remaining);
                        return None;
                    }
                    remaining
                }
            };

            self.bytestream.flush();
            self.synched = false;

            if block_size < MP4V_AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                return None;
            }

            let Some((head_pts, head_dts, head_flags, head_avail)) = self.bytestream.head_meta()
            else {
                return None;
            };

            let mut frag = VlcFrame::new(self.bytestream.get_bytes(block_size));
            frag.pts = head_pts;
            frag.dts = head_dts;
            if (head_flags & BLOCK_FLAG_AU_END) != 0 && head_avail == block_size {
                frag.flags |= BLOCK_FLAG_AU_END;
            }

            let (au_opt, used_ts) = self.packetize_parse(frag);
            if used_ts && head_avail > block_size {
                self.bytestream.clear_head_timestamps();
            }

            let Some(mut au) = au_opt else {
                continue;
            };

            if !self.packetize_validate(&mut au) {
                continue;
            }

            return Some(au);
        }
    }

    /// Parse a single MPEG-4 fragment and report whether input timestamps were consumed (`PacketizeParse`).
    pub fn packetize_parse(&mut self, block: VlcFrame) -> (Option<VlcFrame>, bool) {
        let dts = block.dts;
        let pts = block.pts;

        let au = self.parse_mpeg_block(block);
        let ts_used = au
            .as_ref()
            .is_some_and(|out| out.dts == dts && out.pts == pts);

        (au, ts_used)
    }

    /// Validate an assembled access unit before emission (`PacketizeValidate`).
    pub fn packetize_validate(&self, au: &mut VlcFrame) -> bool {
        if self.interpolated_pts == VLC_TICK_INVALID && self.interpolated_dts == VLC_TICK_INVALID {
            return false;
        }
        if au.dts == VLC_TICK_INVALID {
            au.dts = au.pts;
        }
        true
    }

    /// Re-assemble start-code-delimited fragments into an access unit (`ParseMPEGBlock`).
    pub fn parse_mpeg_block(&mut self, frag: VlcFrame) -> Option<VlcFrame> {
        if frag.data.len() < 4 {
            return Some(frag);
        }

        let startcode = get_dwbe(&frag.data)?;
        if startcode == VISUAL_OBJECT_SEQUENCE_START_CODE
            || startcode == VISUAL_OBJECT_SEQUENCE_END_CODE
            || startcode == USER_DATA_START_CODE
        {
            if startcode == VISUAL_OBJECT_SEQUENCE_START_CODE {
                if let Some(profile) = mpeg4video_get_profile(&frag.data) {
                    self.fmt_out.profile = profile;
                }
            }
            self.frame_fragments.push(frag);
            return None;
        } else if (VIDEO_OBJECT_LAYER_START_CODE..RESERVED_START_CODE).contains(&startcode) {
            if self.fmt_out.extra != frag.data {
                self.fmt_out.extra = frag.data.clone();
            }
            let vol = self.fmt_out.extra.clone();
            let _ = self.parse_vol(&vol);

            self.frame_fragments.push(frag);
            return None;
        } else {
            if self.fmt_out.extra.is_empty() {
                return None;
            }
            self.frame_fragments.push(frag);
        }

        if startcode == VISUAL_OBJECT_START_CODE {
            let last_idx = self.frame_fragments.len().checked_sub(1)?;
            let vo_data = self.frame_fragments[last_idx].data.clone();
            let _ = self.parse_vo(&vo_data);
            return None;
        }

        if startcode == VOP_START_CODE {
            let vop = self.frame_fragments.last()?.clone();
            if self.parse_vop(&vop).is_ok() {
                let total_len: usize = self.frame_fragments.iter().map(|f| f.data.len()).sum();
                let mut gathered = Vec::with_capacity(total_len);
                for f in self.frame_fragments.drain(..) {
                    gathered.extend_from_slice(&f.data);
                }
                let mut pic = VlcFrame::new(gathered);
                pic.flags = self.flags;
                pic.pts = self.interpolated_pts;
                pic.dts = self.interpolated_dts;
                return Some(pic);
            }
        }

        None
    }

    /// Parse MPEG-4 Video Object Layer (VOL) header (`ParseVOL`).
    pub fn parse_vol(&mut self, vol: &[u8]) -> VlcResult<()> {
        let mut offset = 0usize;
        loop {
            if vol.len().saturating_sub(offset) <= 5 {
                return Err(VlcError::Generic("VOL header too short".into()));
            }
            if let Some(sc) = get_dwbe(&vol[offset..]) {
                if (VIDEO_OBJECT_LAYER_START_CODE..RESERVED_START_CODE).contains(&sc) {
                    break;
                }
            }
            offset += 1;
        }

        let mut s = BitReader::new(&vol[offset + 4..]);

        s.skip(1); // random access
        s.skip(8); // vo_type
        let vo_ver_id = if s.read1() {
            let v = s.read(4);
            s.skip(3);
            v
        } else {
            1
        };

        let mut ar = H26xAspectRatio {
            aspect_ratio_idc: (s.read(4) & 0xf) as u8,
            sar_width: 0,
            sar_height: 0,
        };
        if ar.aspect_ratio_idc == 0xf {
            ar.aspect_ratio_idc = 0xff;
            ar.sar_width = s.read(8) as u16;
            ar.sar_height = s.read(8) as u16;
        }

        if self.fmt_in.video.sar_num == 0 || self.fmt_in.video.sar_den == 0 {
            if let Some((num, den)) = h26x_get_aspect_ratio(&ar) {
                self.fmt_out.video.sar_num = num;
                self.fmt_out.video.sar_den = den;
            }
        }

        if s.read1() {
            // vol control parameter
            s.skip(2); // chroma_format
            s.skip(1); // low_delay

            if s.read1() {
                s.skip(16);
                s.skip(16);
                s.skip(16);
                s.skip(3);
                s.skip(11);
                s.skip(1);
                s.skip(16);
            }
        }

        // shape: 0 -> RECT, 1 -> BIN, 2 -> BIN_ONLY, 3 -> GRAY
        let shape = s.read(2);
        if shape == 3 && vo_ver_id != 1 {
            s.skip(4);
        }

        if !s.read1() {
            return Err(VlcError::Generic("missing VOL marker bit 1".into()));
        }

        self.fps_num = s.read(16) as u16;
        if self.fps_num == 0 {
            self.fps_num = 1;
        }

        if !s.read1() {
            return Err(VlcError::Generic("missing VOL marker bit 2".into()));
        }

        if s.read1() {
            let time_increment_bits = vlc_log2((self.fps_num as u32).saturating_sub(1)) + 1;
            s.skip(time_increment_bits as usize);
        }

        if shape == 0 {
            s.skip(1);
            self.fmt_out.video.width = s.read(13);
            s.skip(1);
            self.fmt_out.video.height = s.read(13);
            s.skip(1);
        }

        Ok(())
    }

    /// Parse Visual Object (VO) header for colorimetry (`ParseVO`).
    pub fn parse_vo(&mut self, vo: &[u8]) -> VlcResult<()> {
        if vo.len() < 4 {
            return Err(VlcError::Generic("VO header too short".into()));
        }
        let mut s = BitReader::new(&vo[4..]);
        if s.read1() {
            s.skip(7);
        }

        let visual_object_type = s.read(4) as u8;
        if visual_object_type == 1 || visual_object_type == 2 {
            let mut colour = H26xColourDescription::default();
            if s.read1() {
                s.skip(3);
                colour.full_range_flag = s.read(1) as u8;
                if s.read1() {
                    colour.colour_primaries = s.read(8) as u8;
                    colour.transfer_characteristics = s.read(8) as u8;
                    colour.matrix_coeffs = s.read(8) as u8;
                }
            }

            if self.fmt_in.video.primaries == VideoColorPrimaries::Undef {
                let (primaries, transfer, space, color_range) = h26x_get_colorimetry(&colour);
                self.fmt_out.video.primaries = primaries;
                self.fmt_out.video.transfer = transfer;
                self.fmt_out.video.space = space;
                self.fmt_out.video.color_range = color_range;
            }
        }

        Ok(())
    }

    /// Parse Video Object Plane (VOP) header and interpolate PTS/DTS (`ParseVOP`).
    pub fn parse_vop(&mut self, vop: &VlcFrame) -> VlcResult<()> {
        if vop.data.len() < 4 {
            return Err(VlcError::Generic("VOP too short".into()));
        }

        let mut s = BitReader::new(&vop.data[4..]);
        match s.read(2) {
            0 => self.flags = BLOCK_FLAG_TYPE_I,
            1 => self.flags = BLOCK_FLAG_TYPE_P,
            2 => {
                self.flags = BLOCK_FLAG_TYPE_B;
                self.b_frame = true;
            }
            3 => self.flags = BLOCK_FLAG_TYPE_PB,
            _ => {}
        }

        let mut modulo_time_base: u64 = 0;
        while s.remain_bits() > 0 && s.read1() {
            modulo_time_base += 1;
        }
        // Note: if the loop exited because `read1()` returned `false`, that `0` bit
        // was the first 0-bit of `modulo_time_base` (which is terminated by 0);
        // in C `while( bs_read(&s, 1) ) i_modulo_time_base++; if( !bs_read1(&s) ) return VLC_EGENERIC;`
        // wait: the `while` loop itself consumes the terminating `0` bit of `modulo_time_base`,
        // and the next bit is the `marker_bit`!
        if !s.read1() {
            return Err(VlcError::Generic("missing VOP marker bit".into()));
        }

        let fps_num_u64 = self.fps_num as u64;
        let mut time_ref: u64 = if (self.flags & BLOCK_FLAG_TYPE_B) == 0 {
            self.last_time_ref = self.time_ref;
            self.time_ref = self
                .time_ref
                .wrapping_add(modulo_time_base.wrapping_mul(fps_num_u64));
            self.time_ref
        } else {
            self.last_time_ref
                .wrapping_add(modulo_time_base.wrapping_mul(fps_num_u64))
        };

        let mut time_increment: u32 = 0;
        if self.fps_num != 0 {
            let time_increment_bits = vlc_log2((self.fps_num as u32).saturating_sub(1)) + 1;
            time_increment = s.read(time_increment_bits as u8);

            let time_diff = (time_ref as i64)
                .wrapping_add(time_increment as i64)
                .wrapping_sub(self.last_time.wrapping_add(self.last_timeincr as i64));
            if modulo_time_base == 0 && time_diff < 0 && -time_diff > self.fps_num as i64 {
                let extra_mod = (-time_diff / self.fps_num as i64) as u64;
                modulo_time_base = modulo_time_base.wrapping_add(extra_mod);
                self.time_ref = self
                    .time_ref
                    .wrapping_add(modulo_time_base.wrapping_mul(fps_num_u64))
                    .wrapping_add((self.last_timeincr as u64) % fps_num_u64);
                time_ref = self.time_ref;
            }
        }

        if self.fps_num < 5
            && self.fmt_in.video.frame_rate > 0
            && self.fmt_in.video.frame_rate_base > 0
        {
            self.interpolated_pts += vlc_tick_from_samples(
                self.fmt_in.video.frame_rate_base as i64,
                self.fmt_in.video.frame_rate,
            );
        } else {
            let time_diff = (time_ref as i64)
                .wrapping_add(time_increment as i64)
                .wrapping_sub(self.last_time.wrapping_add(self.last_timeincr as i64));
            self.interpolated_pts += vlc_tick_from_samples(time_diff, self.fps_num as u32);
        }

        self.last_time = time_ref as i64;
        if self.fps_num != 0 {
            self.last_timeincr = time_increment;
        }

        if vop.pts != VLC_TICK_INVALID {
            self.interpolated_pts = vop.pts;
        }
        if vop.dts != VLC_TICK_INVALID {
            self.interpolated_dts = vop.dts;
        }

        if (self.flags & BLOCK_FLAG_TYPE_B) != 0 || !self.b_frame {
            self.interpolated_dts = self.interpolated_pts;

            if vop.pts != VLC_TICK_INVALID {
                self.interpolated_dts = vop.pts;
            }
            if vop.dts != VLC_TICK_INVALID {
                self.interpolated_dts = vop.dts;
            }

            self.interpolated_pts = self.interpolated_dts;
        } else {
            if self.last_ref_pts != VLC_TICK_INVALID {
                self.interpolated_dts = self.last_ref_pts;
            }
            self.last_ref_pts = self.interpolated_pts;
        }

        Ok(())
    }

    /// Expose current assembled flags for inspection.
    pub fn current_flags(&self) -> u32 {
        self.flags
    }

    /// Expose current parsed time increment resolution (`i_fps_num`).
    pub fn fps_num(&self) -> u16 {
        self.fps_num
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Build a minimal valid MPEG-4 VOL header (`0x00 0x00 0x01 0x20 ...`) with
    /// rectangular shape, `fps_num`, `width`, and `height`.
    fn build_vol(fps_num: u16, width: u16, height: u16) -> Vec<u8> {
        let mut bits: Vec<bool> = Vec::new();
        let push_bits = |b: &mut Vec<bool>, val: u32, count: u8| {
            for i in (0..count).rev() {
                b.push(((val >> i) & 1) != 0);
            }
        };

        push_bits(&mut bits, 0, 1); // random_accessible_vol
        push_bits(&mut bits, 1, 8); // video_object_type_indication
        push_bits(&mut bits, 0, 1); // is_object_layer_identifier = 0 -> vo_ver_id = 1
        push_bits(&mut bits, 1, 4); // aspect_ratio_info = 1 (1:1)
        push_bits(&mut bits, 0, 1); // vol_control_parameters = 0
        push_bits(&mut bits, 0, 2); // video_object_layer_shape = 0 (RECT)
        push_bits(&mut bits, 1, 1); // marker_bit
        push_bits(&mut bits, fps_num as u32, 16); // vop_time_increment_resolution
        push_bits(&mut bits, 1, 1); // marker_bit
        push_bits(&mut bits, 0, 1); // fixed_vop_rate = 0
        push_bits(&mut bits, 1, 1); // marker_bit
        push_bits(&mut bits, width as u32, 13);
        push_bits(&mut bits, 1, 1); // marker_bit
        push_bits(&mut bits, height as u32, 13);
        push_bits(&mut bits, 1, 1); // marker_bit

        let mut bytes = vec![0x00, 0x00, 0x01, 0x20];
        let mut cur = 0u8;
        let mut count = 0u8;
        for bit in bits {
            cur = (cur << 1) | u8::from(bit);
            count += 1;
            if count == 8 {
                bytes.push(cur);
                cur = 0;
                count = 0;
            }
        }
        if count > 0 {
            bytes.push(cur << (8 - count));
        }
        bytes
    }

    fn build_vop(coding_type: u8, modulo_ones: usize, time_incr: u32, fps_num: u16) -> Vec<u8> {
        let mut bits: Vec<bool> = Vec::new();
        let push_bits = |b: &mut Vec<bool>, val: u32, count: u8| {
            for i in (0..count).rev() {
                b.push(((val >> i) & 1) != 0);
            }
        };

        push_bits(&mut bits, coding_type as u32, 2);
        for _ in 0..modulo_ones {
            bits.push(true);
        }
        bits.push(false); // terminates modulo_time_base
        bits.push(true); // marker_bit
        let incr_bits = (vlc_log2((fps_num as u32).saturating_sub(1)) + 1) as u8;
        push_bits(&mut bits, time_incr, incr_bits);
        bits.push(true); // marker_bit

        let mut bytes = vec![0x00, 0x00, 0x01, 0xb6];
        let mut cur = 0u8;
        let mut count = 0u8;
        for bit in bits {
            cur = (cur << 1) | u8::from(bit);
            count += 1;
            if count == 8 {
                bytes.push(cur);
                cur = 0;
                count = 0;
            }
        }
        if count > 0 {
            bytes.push(cur << (8 - count));
        }
        bytes
    }

    #[test]
    fn open_rejects_non_mp4v_and_parses_vol_extra() {
        let mut bad_fmt = EsFormat::new_mp4v();
        bad_fmt.codec = VlcFourcc::from_bytes(*b"h264");
        assert!(Mpeg4VideoPacketizer::open(&bad_fmt).is_err());

        let mut fmt = EsFormat::new_mp4v();
        // VOS (profile 3) + VOL (fps_num=25, 640x480)
        let mut extra = vec![0x00, 0x00, 0x01, 0xb0, 0x31];
        extra.extend_from_slice(&build_vol(25, 640, 480));
        fmt.extra = extra;

        let pkt = Mpeg4VideoPacketizer::open(&fmt).expect("open mp4v");
        assert_eq!(pkt.fmt_out.codec, VLC_CODEC_MP4V);
        assert_eq!(pkt.fmt_out.profile, 3);
        assert_eq!(pkt.fmt_out.video.width, 640);
        assert_eq!(pkt.fmt_out.video.height, 480);
        assert_eq!(pkt.fmt_out.video.sar_num, 1);
        assert_eq!(pkt.fmt_out.video.sar_den, 1);
        assert_eq!(pkt.fps_num(), 25);
    }

    #[test]
    fn packetize_vos_vol_and_vops_interpolates_timestamps() {
        let fmt = EsFormat::new_mp4v();
        let mut pkt = Mpeg4VideoPacketizer::open(&fmt).expect("open mp4v");

        // Build stream: VOS + VOL + I-VOP (t=0, pts=1000us) + P-VOP (t=1, no ts)
        let mut stream = vec![0x00, 0x00, 0x01, 0xb0, 0x01];
        stream.extend_from_slice(&build_vol(25, 320, 240));
        let i_vop = build_vop(0, 0, 0, 25);
        let p_vop = build_vop(1, 0, 1, 25);

        let mut frame1 = VlcFrame::new([stream, i_vop].concat());
        frame1.pts = 1_000;
        frame1.dts = 1_000;
        let mut opt1 = Some(frame1);
        // Without a trailing start code, first call buffers the I-VOP awaiting next start code.
        assert!(pkt.packetize(&mut opt1).is_none());
        assert!(opt1.is_none());

        let mut frame2 = VlcFrame::new(p_vop);
        frame2.flags |= BLOCK_FLAG_AU_END;
        let mut opt2 = Some(frame2);
        let out1 = pkt.packetize(&mut opt2).expect("should emit I-VOP AU");
        assert!(opt2.is_none());
        assert_eq!(out1.flags & BLOCK_FLAG_TYPE_I, BLOCK_FLAG_TYPE_I);
        assert_eq!(out1.pts, 1_000);
        assert_eq!(out1.dts, 1_000);

        let out2 = pkt.packetize_drain().expect("should drain P-VOP AU");
        assert_eq!(out2.flags & BLOCK_FLAG_TYPE_P, BLOCK_FLAG_TYPE_P);
        // 1 tick at 25 Hz = 40_000 us
        assert_eq!(out2.pts, 41_000);
        assert_eq!(out2.dts, 41_000);
    }

    #[test]
    fn parse_vo_sets_colorimetry_and_b_frame_reorders_dts() {
        let mut fmt = EsFormat::new_mp4v();
        fmt.extra = build_vol(30, 1280, 720);
        let mut pkt = Mpeg4VideoPacketizer::open(&fmt).expect("open mp4v");

        // Visual Object: is_identifier=0, type=1 (video), video_signal_type=1,
        // video_format=0 (3 bits), full_range=1, colour_desc=1, cp=1(BT709), tc=1(BT709), mc=1(BT709)
        let vo = vec![
            0x00, 0x00, 0x01, 0xb5, // VISUAL_OBJECT_START_CODE
            0x0c, // 0 (is_id) | 0001 (type=1) | 1 (signal_type) | 00 (2 bits of format)
            0x60, // 0 (1 bit of format) | 1 (full_range) | 1 (colour_desc) | 00000 (top 5 bits of cp=1)
            0x20, // 001 (low 3 bits of cp=1) | 00000 (top 5 bits of tc=1)
            0x20, // 001 (low 3 bits of tc=1) | 00000 (top 5 bits of mc=1)
            0x20, // 001 (low 3 bits of mc=1) | 00000 (padding)
        ];
        pkt.parse_vo(&vo).expect("parse_vo");
        assert_eq!(pkt.fmt_out.video.primaries, VideoColorPrimaries::Bt709);
        assert_eq!(pkt.fmt_out.video.transfer, VideoTransferFunc::Bt709);
        assert_eq!(pkt.fmt_out.video.space, VideoColorSpace::Bt709);
        assert_eq!(pkt.fmt_out.video.color_range, VideoColorRange::Full);

        // First I-VOP sets last_ref_pts on next ref, then B-VOP sets b_frame = true
        let mut f_i = VlcFrame::new(build_vop(0, 0, 0, 30));
        f_i.pts = 100_000;
        let out_i = pkt.parse_mpeg_block(f_i).expect("I-VOP");
        assert_eq!(out_i.pts, 100_000);
        assert_eq!(out_i.dts, 100_000);

        let f_b = VlcFrame::new(build_vop(2, 0, 1, 30));
        let out_b = pkt.parse_mpeg_block(f_b).expect("B-VOP");
        assert_eq!(out_b.flags & BLOCK_FLAG_TYPE_B, BLOCK_FLAG_TYPE_B);

        // First reference VOP after b_frame=true records last_ref_pts (200_000)
        let mut f_p = VlcFrame::new(build_vop(1, 0, 2, 30));
        f_p.pts = 200_000;
        let out_p = pkt.parse_mpeg_block(f_p).expect("P-VOP 1");
        assert_eq!(out_p.pts, 200_000);
        assert_eq!(out_p.dts, 133_333);

        // Subsequent reference VOP gets dts from last_ref_pts (200_000)
        let mut f_p2 = VlcFrame::new(build_vop(1, 0, 4, 30));
        f_p2.pts = 300_000;
        let out_p2 = pkt.parse_mpeg_block(f_p2).expect("P-VOP 2");
        assert_eq!(out_p2.pts, 300_000);
        assert_eq!(out_p2.dts, 200_000);
    }

    #[test]
    fn helpers_vlc_log2_aspect_ratio_and_flush_work() {
        assert_eq!(vlc_log2(0), 0);
        assert_eq!(vlc_log2(1), 0);
        assert_eq!(vlc_log2(24), 4);
        assert_eq!(
            h26x_get_aspect_ratio(&H26xAspectRatio {
                aspect_ratio_idc: 14,
                sar_width: 0,
                sar_height: 0
            }),
            Some((4, 3))
        );
        assert_eq!(
            h26x_get_aspect_ratio(&H26xAspectRatio {
                aspect_ratio_idc: 255,
                sar_width: 16,
                sar_height: 9
            }),
            Some((16, 9))
        );

        let mut fmt = EsFormat::new_mp4v();
        fmt.extra = build_vol(25, 176, 144);
        let mut pkt = Mpeg4VideoPacketizer::open(&fmt).expect("open");
        let mut f = VlcFrame::new(build_vop(0, 0, 0, 25));
        f.pts = 50_000;
        assert!(pkt.parse_mpeg_block(f).is_some());
        pkt.flush();
        let mut au = VlcFrame::new(vec![0]);
        assert!(!pkt.packetize_validate(&mut au));
    }
}
