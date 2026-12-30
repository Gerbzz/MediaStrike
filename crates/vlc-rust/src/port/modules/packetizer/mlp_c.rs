//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mlp.c`.
//!
//! Packetizes MLP (Meridian Lossless Packing) and Dolby TrueHD elementary
//! audio streams, skipping interleaved AC-3 / E-AC-3 core frames when present.
//!
//! Upstream provenance:
//! - Source file: `modules/packetizer/mlp.c` (with internal AC-3 / E-AC-3 header
//!   parsing from `modules/packetizer/a52.h` and helpers from
//!   `modules/packetizer/packetizer_helper.h` for self-contained compilation)
//! - Copyright (C) 2008 Laurent Aimar
//! - Authors: Laurent Aimar <fenrir _AT videolan _DOT_ org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later

use std::collections::VecDeque;

use crate::prelude::*;

/// Module capability metadata matching `vlc_module_begin ()` in `modules/packetizer/mlp.c`.
pub const MODULE_DESCRIPTION: &str = "MLP/TrueHD parser";
pub const MODULE_CAPABILITY: &str = "audio packetizer";
pub const MODULE_PRIORITY: i32 = 50;

/// MLP elementary stream FourCC (`VLC_CODEC_MLP`).
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
/// Dolby TrueHD elementary stream FourCC (`VLC_CODEC_TRUEHD`).
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");

/// Maximum number of MLP/TrueHD substreams (`MLP_MAX_SUBSTREAMS`).
pub const MLP_MAX_SUBSTREAMS: usize = 16;
/// Size of an MLP/TrueHD major sync header (`MLP_HEADER_SYNC`).
pub const MLP_HEADER_SYNC: usize = 28;
/// Total header peek size (`MLP_HEADER_SIZE = 4 + 28 + 4 * 16 = 96`).
pub const MLP_HEADER_SIZE: usize = 4 + MLP_HEADER_SYNC + 4 * MLP_MAX_SUBSTREAMS;

/// Major sync start code (`pu_start_code`).
pub const MLP_START_CODE: [u8; 3] = [0xf8, 0x72, 0x6f];

/// Stream type identifier for MLP major sync (`0xbb`).
pub const MLP_STREAM_TYPE_MLP: i32 = 0xbb;
/// Stream type identifier for TrueHD major sync (`0xba`).
pub const MLP_STREAM_TYPE_TRUEHD: i32 = 0xba;

/// Frame / block flags (`vlc_frame.h` / `vlc_block.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Minimum AC-3 / E-AC-3 header size (`VLC_A52_MIN_HEADER_SIZE` from `a52.h`).
const VLC_A52_MIN_HEADER_SIZE: usize = 8;

/// Channel bitmask type (`vlc_channel_mask` from `vlc_es.h`).
pub type VlcChannelMask = u16;

const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;

const AOUT_CHANMODE_DUALMONO: u32 = 0x1;
const AOUT_CHANMODE_DOLBYSTEREO: u32 = 0x2;
const AOUT_CHANMODE_KARAOKE: u32 = 0x8;

/// Packetizer state machine states (`enum vlc_packetizer_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PacketizerState {
    #[default]
    NoSync,
    Sync,
    Header,
    NextSync,
    GetData,
    SendData,
    CustomFirst,
}

/// Parsed MLP/TrueHD major sync header (`mlp_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlpHeader {
    pub stream_type: i32,
    pub rate: u32,
    pub channels: u32,
    pub channels_conf: VlcChannelMask,
    pub samples: u32,
    pub vbr: bool,
    pub bitrate: u32,
    pub substreams: u32,
}

/// Audio format description (`audio_format_t` subset used by `mlp.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MlpAudioFormat {
    pub rate: u32,
    pub channels: u32,
    pub physical_channels: VlcChannelMask,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
}

/// Elementary stream format (`es_format_t` subset used by `mlp.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MlpEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: MlpAudioFormat,
}

impl Default for MlpEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MLP,
            audio: MlpAudioFormat::default(),
        }
    }
}

impl MlpEsFormat {
    /// Creates an audio `MlpEsFormat` with the specified codec FourCC.
    pub fn new(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            audio: MlpAudioFormat::default(),
        }
    }
}

/// Bresenham timestamp accumulator (`date_t` from `vlc_tick.h` / `src/misc/mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self::new(1, 1)
    }
}

impl Date {
    /// Initializes a `Date` (`date_Init`).
    pub fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Reinitializes an existing `Date` (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Changes the rate while rescaling the Bresenham remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            let scaled = (self.remainder as u64) * (divider_num as u64) / (self.divider_num as u64);
            self.remainder = scaled as u32;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the exact timestamp (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Gets the current timestamp (`date_Get`).
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` without cumulative rounding drift (`date_Increment`).
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }

        let dividend = (nb_samples as i64)
            .saturating_mul(CLOCK_FREQ)
            .saturating_mul(self.divider_den as i64);
        let div = self.divider_num as i64;
        let quot = dividend / div;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        self.remainder = self.remainder.saturating_add(rem);
        if self.remainder >= self.divider_num {
            self.date = self.date.saturating_add(1);
            self.remainder -= self.divider_num;
        }

        self.date
    }
}

/// Linked-block byte stream (`block_bytestream_t` from `vlc_block_helper.h`).
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    chain: VecDeque<VlcFrame>,
    active_idx: usize,
    block_offset: usize,
    base_offset: usize,
    total: usize,
}

impl BlockBytestream {
    /// Creates an empty `BlockBytestream`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Releases all queued frames and resets offsets (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.chain.clear();
        self.active_idx = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Appends a frame to the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, frame: VlcFrame) {
        self.total = self.total.saturating_add(frame.data.len());
        self.chain.push_back(frame);
    }

    /// Returns the number of unread bytes remaining (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total.saturating_sub(self.base_offset + self.block_offset)
    }

    /// Flushes already-consumed blocks (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while self.active_idx > 0 {
            if let Some(front) = self.chain.pop_front() {
                let len = front.data.len();
                self.total = self.total.saturating_sub(len);
                self.base_offset = self.base_offset.saturating_sub(len);
            }
            self.active_idx -= 1;
        }

        while let Some(front) = self.chain.front() {
            if front.data.len() == self.block_offset {
                let len = front.data.len();
                self.total = self.total.saturating_sub(len);
                self.chain.pop_front();
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    /// Pops the trailing unconsumed block after flushing (`block_BytestreamPop`).
    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.chain.is_empty() {
            return None;
        }
        if self.chain.len() == 1 {
            let mut frame = self.chain.pop_front()?;
            if self.block_offset > 0 {
                frame.data.drain(..self.block_offset);
            }
            self.active_idx = 0;
            self.block_offset = 0;
            self.base_offset = 0;
            self.total = 0;
            return Some(frame);
        }

        let tail = self.chain.pop_back()?;
        self.total = self.total.saturating_sub(tail.data.len());
        Some(tail)
    }

    /// Checks whether at least `needed` bytes remain (`block_WaitBytes`).
    pub fn wait_bytes(&self, needed: usize) -> VlcResult<()> {
        if self.remaining() >= needed {
            Ok(())
        } else {
            Err(VlcError::Generic("not enough bytes in bytestream".into()))
        }
    }

    /// Returns the PTS of the current active read block (`bytestream.p_block->i_pts`).
    pub fn current_block_pts(&self) -> Option<VlcTick> {
        self.chain.get(self.active_idx).map(|f| f.pts)
    }

    /// Clears the PTS of the current active read block so it is not reused.
    pub fn clear_current_block_pts(&mut self) {
        if let Some(frame) = self.chain.get_mut(self.active_idx) {
            frame.pts = VLC_TICK_INVALID;
        }
    }

    /// Peeks `dst.len()` bytes from the current read position (`block_PeekBytes`).
    pub fn peek_bytes(&self, dst: &mut [u8]) -> VlcResult<()> {
        self.peek_offset_bytes(0, dst)
    }

    /// Peeks `dst.len()` bytes starting at `peek_offset` (`block_PeekOffsetBytes`).
    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> VlcResult<()> {
        if self.remaining() < peek_offset.saturating_add(dst.len()) {
            return Err(VlcError::Generic("not enough bytes to peek".into()));
        }
        if dst.is_empty() {
            return Ok(());
        }
        if self.active_idx >= self.chain.len() {
            return Err(VlcError::Generic("empty bytestream".into()));
        }

        let mut idx = self.active_idx;
        let mut offset = self.block_offset;
        let mut to_skip = peek_offset;
        while to_skip > 0 {
            let block = &self.chain[idx];
            let avail = block.data.len().saturating_sub(offset);
            if to_skip < avail {
                offset += to_skip;
                to_skip = 0;
            } else {
                to_skip -= avail;
                idx += 1;
                offset = 0;
            }
        }

        let mut written = 0;
        while written < dst.len() {
            let block = &self.chain[idx];
            let avail = block.data.len().saturating_sub(offset);
            let take = avail.min(dst.len() - written);
            if take > 0 {
                dst[written..written + take].copy_from_slice(&block.data[offset..offset + take]);
                written += take;
            }
            idx += 1;
            offset = 0;
        }

        Ok(())
    }

    /// Consumes `dst.len()` bytes into `dst` (`block_GetBytes`).
    pub fn get_bytes(&mut self, dst: &mut [u8]) -> VlcResult<()> {
        let count = dst.len();
        self.consume_bytes(Some(dst), count)
    }

    /// Skips one byte (`block_SkipByte`).
    pub fn skip_byte(&mut self) -> VlcResult<()> {
        self.consume_bytes(None, 1)
    }

    fn consume_bytes(&mut self, mut dst: Option<&mut [u8]>, count: usize) -> VlcResult<()> {
        if self.remaining() < count {
            return Err(VlcError::Generic("not enough bytes to consume".into()));
        }
        if count == 0 {
            return Ok(());
        }
        if self.active_idx >= self.chain.len() {
            return Err(VlcError::Generic("empty bytestream".into()));
        }

        let mut idx = self.active_idx;
        let mut offset = self.block_offset;
        let mut left = count;
        let mut written = 0usize;

        while left > 0 {
            let block = &self.chain[idx];
            let avail = block.data.len().saturating_sub(offset);
            let take = avail.min(left);
            if take > 0 {
                if let Some(out) = dst.as_deref_mut() {
                    out[written..written + take].copy_from_slice(&block.data[offset..offset + take]);
                    written += take;
                }
            }
            left -= take;
            if left == 0 {
                self.active_idx = idx;
                self.block_offset = offset + take;
                break;
            }
            self.base_offset += block.data.len();
            idx += 1;
            offset = 0;
        }

        Ok(())
    }
}

/// MSB-first bit reader matching `vlc_bits.h` (`bs_t`).
struct BitReader<'a> {
    data: &'a [u8],
    bit_pos: usize,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, bit_pos: 0 }
    }

    fn skip(&mut self, bits: usize) {
        self.bit_pos = self.bit_pos.saturating_add(bits);
    }

    fn read(&mut self, count: usize) -> u32 {
        let mut value = 0u32;
        for _ in 0..count {
            let byte_idx = self.bit_pos / 8;
            let bit_idx = 7 - (self.bit_pos % 8);
            let bit = if byte_idx < self.data.len() {
                ((self.data[byte_idx] >> bit_idx) & 1) as u32
            } else {
                0
            };
            value = (value << 1) | bit;
            self.bit_pos += 1;
        }
        value
    }

    fn read1(&mut self) -> u32 {
        self.read(1)
    }
}

/// Computes the channel count from a 13-bit Dolby TrueHD channel map (`TrueHdChannels`).
pub fn true_hd_channels(map: u32) -> u32 {
    const PU_THD: [u8; 13] = [2, 1, 1, 2, 2, 2, 2, 1, 1, 2, 2, 1, 1];
    let mut count = 0u32;
    for (i, &ch) in PU_THD.iter().enumerate() {
        if (map & (1 << i)) != 0 {
            count += ch as u32;
        }
    }
    count
}

/// Parses an MLP or TrueHD 28-byte major sync header (`MlpParse`).
///
/// Expects `hdr` to be at least [`MLP_HEADER_SYNC`] (28) bytes beginning with [`MLP_START_CODE`].
pub fn mlp_parse(hdr: &[u8]) -> VlcResult<MlpHeader> {
    const PU_CHANNELS: [u32; 32] = [
        1, 2, 3, 4, 3, 4, 5, 3, 4, 5, 4, 5, 6, 4, 5, 4,
        5, 6, 5, 5, 6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
    ];

    if hdr.len() < MLP_HEADER_SYNC {
        return Err(VlcError::InvalidArg("MLP sync header too short".into()));
    }
    if hdr[..3] != MLP_START_CODE {
        return Err(VlcError::Generic("missing MLP major sync start code".into()));
    }

    let mut s = BitReader::new(&hdr[3..MLP_HEADER_SYNC]);
    let stream_type = s.read(8) as i32;
    let rate_idx1: u32;
    let channels: u32;

    if stream_type == MLP_STREAM_TYPE_MLP {
        s.skip(4 + 4);
        rate_idx1 = s.read(4);
        s.skip(4);
        s.skip(11);
        let channel_idx = s.read(5) as usize;
        channels = PU_CHANNELS[channel_idx];
    } else if stream_type == MLP_STREAM_TYPE_TRUEHD {
        rate_idx1 = s.read(4);
        s.skip(8);
        let channel1 = s.read(5);
        s.skip(2);
        let channel2 = s.read(13);
        channels = if channel2 != 0 {
            true_hd_channels(channel2)
        } else {
            true_hd_channels(channel1)
        };
    } else {
        return Err(VlcError::Generic("unsupported MLP stream type".into()));
    }

    let rate = if rate_idx1 == 0x0f {
        0
    } else {
        let base = if (rate_idx1 & 0x8) != 0 { 44_100 } else { 48_000 };
        base << (rate_idx1 & 0x7)
    };
    let channels_conf = 0;
    let samples = 40u32 << (rate_idx1 & 0x07);

    s.skip(48);

    let vbr = s.read(1) != 0;
    let bitrate_code = s.read(15) as u64;
    let bitrate = ((bitrate_code * (rate as u64) + 8) / 16) as u32;
    let substreams = s.read(4);
    s.skip(4 + 11 * 8);

    Ok(MlpHeader {
        stream_type,
        rate,
        channels,
        channels_conf,
        samples,
        vbr,
        bitrate,
        substreams,
    })
}

/// Parses an MLP/TrueHD access unit header and returns its frame size in bytes (`SyncInfo`).
///
/// Returns `0` if not synchronized, checksum/parity fails, or the header is invalid.
pub fn sync_info(hdr: &[u8], has_mlp: &mut bool, mlp: &mut MlpHeader) -> usize {
    if hdr.len() < MLP_HEADER_SIZE {
        return 0;
    }

    let has_sync = hdr[4..7] == MLP_START_CODE;

    if !has_sync && !*has_mlp {
        return 0;
    }

    if has_sync {
        match mlp_parse(&hdr[4..4 + MLP_HEADER_SYNC]) {
            Ok(parsed) => {
                *mlp = parsed;
                *has_mlp = true;
            }
            Err(_) => {
                *has_mlp = false;
                return 0;
            }
        }
    }

    if !has_sync {
        let mut tmp: u8 = hdr[0] ^ hdr[1] ^ hdr[2] ^ hdr[3];
        let mut idx = 4usize;

        for _ in 0..mlp.substreams {
            if idx + 1 >= hdr.len() {
                return 0;
            }
            let b0 = hdr[idx];
            let b1 = hdr[idx + 1];
            tmp ^= b0 ^ b1;
            idx += 2;
            if (b0 & 0x80) != 0 {
                if idx + 1 >= hdr.len() {
                    return 0;
                }
                tmp ^= hdr[idx] ^ hdr[idx + 1];
                idx += 2;
            }
        }
        tmp = (tmp >> 4) ^ tmp;

        if (tmp & 0x0f) != 0x0f {
            return 0;
        }
    }

    let word = (((hdr[0] as usize) << 8) | (hdr[1] as usize)) & 0xfff;
    word * 2
}

/// Returns the size in bytes of an AC-3 / E-AC-3 frame, or `0` if invalid (`SyncInfoDolby`).
///
/// Mirrors `vlc_a52_header_Parse` from `modules/packetizer/a52.h`.
pub fn sync_info_dolby(buf: &[u8]) -> usize {
    if buf.len() < VLC_A52_MIN_HEADER_SIZE {
        return 0;
    }
    if buf[0] != 0x0b || buf[1] != 0x77 {
        return 0;
    }

    let bsid = buf[5] >> 3;
    if bsid <= 10 {
        parse_ac3_frame_size(buf).unwrap_or(0)
    } else if bsid <= 16 {
        parse_eac3_frame_size(buf).unwrap_or(0)
    } else {
        0
    }
}

fn parse_ac3_frame_size(buf: &[u8]) -> Option<usize> {
    const AC3_FRMSIZCOD_FSCOD_SIZES: [[u16; 3]; 38] = [
        [96, 69, 64],
        [96, 70, 64],
        [120, 87, 80],
        [120, 88, 80],
        [144, 104, 96],
        [144, 105, 96],
        [168, 121, 112],
        [168, 122, 112],
        [192, 139, 128],
        [192, 140, 128],
        [240, 174, 160],
        [240, 175, 160],
        [288, 208, 192],
        [288, 209, 192],
        [336, 243, 224],
        [336, 244, 224],
        [384, 278, 256],
        [384, 279, 256],
        [480, 348, 320],
        [480, 349, 320],
        [576, 417, 384],
        [576, 418, 384],
        [672, 487, 448],
        [672, 488, 448],
        [768, 557, 512],
        [768, 558, 512],
        [960, 696, 640],
        [960, 697, 640],
        [1152, 835, 768],
        [1152, 836, 768],
        [1344, 975, 896],
        [1344, 976, 896],
        [1536, 1114, 1024],
        [1536, 1115, 1024],
        [1728, 1253, 1152],
        [1728, 1254, 1152],
        [1920, 1393, 1280],
        [1920, 1394, 1280],
    ];
    const ACMOD_CHANNELS: [VlcChannelMask; 8] = [
        AOUT_CHANS_2_0,
        AOUT_CHAN_CENTER,
        AOUT_CHANS_2_0,
        AOUT_CHANS_3_0,
        AOUT_CHANS_3_0_BACK,
        AOUT_CHANS_4_0_BACK,
        AOUT_CHANS_4_0,
        AOUT_CHANS_5_0,
    ];

    let mut s = BitReader::new(&buf[4..VLC_A52_MIN_HEADER_SIZE]);
    let fscod = s.read(2) as usize;
    if fscod == 3 {
        return None;
    }
    let frmsizcod = s.read(6) as usize;
    if frmsizcod >= 38 {
        return None;
    }
    let _bsid = s.read(5);
    let bsmod = s.read(3);
    let acmod = s.read(3) as usize;
    if (acmod & 0x1) != 0 && acmod != 0x1 {
        s.skip(2);
    }
    if (acmod & 0x4) != 0 {
        s.skip(2);
    }
    let dsurmod = if acmod == 0x2 { s.read(2) } else { 0 };
    let lfeon = s.read(1);

    let mut conf = ACMOD_CHANNELS[acmod];
    let mut _chan_mode = 0u32;
    if dsurmod == 2 {
        _chan_mode |= AOUT_CHANMODE_DOLBYSTEREO;
    }
    if acmod == 0 {
        _chan_mode |= AOUT_CHANMODE_DUALMONO;
    }
    if bsmod == 7 && acmod >= 3 {
        _chan_mode |= AOUT_CHANMODE_KARAOKE;
    }
    if lfeon != 0 {
        conf |= AOUT_CHAN_LFE;
    }
    let _ = conf;

    Some((AC3_FRMSIZCOD_FSCOD_SIZES[frmsizcod][2 - fscod] as usize) * 2)
}

fn parse_eac3_frame_size(buf: &[u8]) -> Option<usize> {
    let mut s = BitReader::new(&buf[2..VLC_A52_MIN_HEADER_SIZE]);
    let _strmtyp = s.read(2);
    let _substreamid = s.read(3);
    let frmsiz = s.read(11) as usize;
    if frmsiz < 2 {
        return None;
    }
    let fscod = s.read(2);
    if fscod == 0x03 {
        let fscod2 = s.read(2);
        if fscod2 == 0x03 {
            return None;
        }
    } else {
        let _numblkscod = s.read(2);
    }
    let _acmod = s.read(3);
    let _lfeon = s.read1();
    let _bsid = s.read(5);

    Some(2 * (frmsiz + 1))
}

/// Pure-Rust MLP / TrueHD audio packetizer (`decoder_sys_t` + `decoder_t`).
#[derive(Debug, Clone)]
pub struct MlpPacketizer {
    state: PacketizerState,
    bytestream: BlockBytestream,
    end_date: Date,
    discontinuity: bool,
    pts: VlcTick,
    frame_size: usize,
    has_mlp: bool,
    mlp: MlpHeader,
    fmt_in: MlpEsFormat,
    fmt_out: MlpEsFormat,
}

impl MlpPacketizer {
    /// Opens and initializes a new `MlpPacketizer` (`Open`).
    ///
    /// Accepts [`VLC_CODEC_MLP`] or [`VLC_CODEC_TRUEHD`].
    pub fn open(fmt_in: MlpEsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MLP && fmt_in.codec != VLC_CODEC_TRUEHD {
            return Err(VlcError::Unsupported(format!(
                "unsupported codec {} for MLP packetizer",
                fmt_in.codec
            )));
        }

        let mut fmt_out = MlpEsFormat::new(fmt_in.codec);
        fmt_out.audio.rate = 0;

        Ok(Self {
            state: PacketizerState::NoSync,
            bytestream: BlockBytestream::new(),
            end_date: Date::new(1, 1),
            discontinuity: false,
            pts: VLC_TICK_INVALID,
            frame_size: 0,
            has_mlp: false,
            mlp: MlpHeader::default(),
            fmt_in,
            fmt_out,
        })
    }

    /// Closes the packetizer and releases buffered frames (`Close`).
    pub fn close(mut self) {
        self.bytestream.empty();
    }

    /// Flushes internal synchronization and timestamp state (`Flush`).
    pub fn flush(&mut self) {
        self.has_mlp = false;
        self.state = PacketizerState::NoSync;
        self.discontinuity = true;
        self.bytestream.empty();
        self.end_date.set(VLC_TICK_INVALID);
    }

    /// Returns the current packetizer state.
    pub const fn state(&self) -> PacketizerState {
        self.state
    }

    /// Returns the input elementary stream format.
    pub const fn fmt_in(&self) -> &MlpEsFormat {
        &self.fmt_in
    }

    /// Returns the output elementary stream format.
    pub const fn fmt_out(&self) -> &MlpEsFormat {
        &self.fmt_out
    }

    /// Returns the most recently parsed MLP/TrueHD major sync header, if synchronized.
    pub const fn mlp_header(&self) -> Option<&MlpHeader> {
        if self.has_mlp {
            Some(&self.mlp)
        } else {
            None
        }
    }

    /// Packetizes one input block slot or drains when `None` (`Packetize`).
    ///
    /// Mirrors VLC's `block_t *Packetize(decoder_t *, block_t **pp_block)` contract:
    /// pass `Some(&mut slot)` to feed/continue a block, or `None` to drain buffered frames.
    pub fn packetize_block(
        &mut self,
        mut pp_block: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame> {
        let mut header = [0u8; MLP_HEADER_SIZE];
        let is_drain = match pp_block.as_deref() {
            Some(Some(block)) => {
                if (block.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                    // First always drain complete blocks before discontinuity
                    if let Some(drain) = self.packetize_block(None) {
                        return Some(drain);
                    }

                    self.flush();

                    if (block.flags & BLOCK_FLAG_CORRUPTED) != 0 {
                        if let Some(slot) = pp_block.as_deref_mut() {
                            *slot = None;
                        }
                        return None;
                    }
                }

                if block.pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                    // We've just started the stream, wait for the first PTS.
                    if let Some(slot) = pp_block.as_deref_mut() {
                        *slot = None;
                    }
                    return None;
                }

                if let Some(slot) = pp_block.as_deref_mut() {
                    if let Some(owned) = slot.take() {
                        self.bytestream.push(owned);
                    }
                }
                false
            }
            Some(None) | None => true,
        };

        loop {
            match self.state {
                PacketizerState::NoSync => {
                    while self.bytestream.peek_bytes(&mut header).is_ok() {
                        if sync_info(&header, &mut self.has_mlp, &mut self.mlp) > 0
                            || sync_info_dolby(&header) > 0
                        {
                            self.state = PacketizerState::Sync;
                            break;
                        }
                        let _ = self.bytestream.skip_byte();
                    }
                    if self.state != PacketizerState::Sync {
                        self.bytestream.flush();
                        return None;
                    }
                    // fallthrough to STATE_SYNC
                }
                PacketizerState::Sync => {
                    // New frame, set the Presentation Time Stamp
                    self.pts = self
                        .bytestream
                        .current_block_pts()
                        .unwrap_or(VLC_TICK_INVALID);
                    if self.pts != VLC_TICK_INVALID && self.pts != self.end_date.get() {
                        self.end_date.set(self.pts);
                    }
                    self.state = PacketizerState::Header;
                    // fallthrough to STATE_HEADER
                }
                PacketizerState::Header => {
                    // Get a MLP header
                    if self.bytestream.peek_bytes(&mut header).is_err() {
                        return None;
                    }

                    // Check if frame is valid and get frame info
                    self.frame_size = sync_info_dolby(&header);
                    if self.frame_size == 0 {
                        self.frame_size = sync_info(&header, &mut self.has_mlp, &mut self.mlp);
                    }
                    if self.frame_size == 0 {
                        let _ = self.bytestream.skip_byte();
                        self.has_mlp = false;
                        self.state = PacketizerState::NoSync;
                        continue;
                    }
                    self.state = PacketizerState::NextSync;
                    // fallthrough to STATE_NEXT_SYNC
                }
                PacketizerState::NextSync => {
                    // Check if next expected frame contains the sync word
                    if self
                        .bytestream
                        .peek_offset_bytes(self.frame_size, &mut header)
                        .is_err()
                    {
                        if is_drain {
                            self.state = PacketizerState::GetData;
                            continue;
                        }
                        return None;
                    }

                    let mut next_has_mlp = self.has_mlp;
                    let mut next_mlp = self.mlp;
                    if sync_info(&header, &mut next_has_mlp, &mut next_mlp) == 0
                        && sync_info_dolby(&header) == 0
                    {
                        self.has_mlp = false;
                        self.state = PacketizerState::NoSync;
                        let _ = self.bytestream.skip_byte();
                        continue;
                    }
                    self.state = PacketizerState::GetData;
                }
                PacketizerState::GetData => {
                    // Make sure we have enough data.
                    if self.bytestream.wait_bytes(self.frame_size).is_err() {
                        return None;
                    }
                    self.state = PacketizerState::SendData;
                    // fallthrough to STATE_SEND_DATA
                }
                PacketizerState::SendData => {
                    let mut out_buffer = VlcFrame::new(vec![0u8; self.frame_size]);

                    // Copy the whole frame into the buffer
                    if self.bytestream.get_bytes(&mut out_buffer.data).is_err() {
                        return None;
                    }

                    // Just ignore (E)AC3 frames
                    if sync_info_dolby(&out_buffer.data) > 0 {
                        self.state = PacketizerState::NoSync;
                        continue;
                    }

                    // Setup output
                    if self.fmt_out.audio.rate != self.mlp.rate && self.mlp.rate > 0 {
                        self.end_date.change(self.mlp.rate, 1);
                    }

                    self.fmt_out.audio.rate = self.mlp.rate;
                    self.fmt_out.audio.channels = self.mlp.channels;
                    self.fmt_out.audio.physical_channels = self.mlp.channels_conf;
                    self.fmt_out.audio.bytes_per_frame = self.frame_size as u32;
                    self.fmt_out.audio.frame_length = self.mlp.samples;

                    let pts = self.end_date.get();
                    out_buffer.pts = pts;
                    out_buffer.dts = pts;
                    out_buffer.nb_samples = self.mlp.samples;
                    out_buffer.length = self.end_date.increment(self.mlp.samples) - pts;

                    // Make sure we don't reuse the same pts twice
                    if self.pts
                        == self
                            .bytestream
                            .current_block_pts()
                            .unwrap_or(VLC_TICK_INVALID)
                    {
                        self.pts = VLC_TICK_INVALID;
                        self.bytestream.clear_current_block_pts();
                    }

                    if self.discontinuity {
                        out_buffer.flags |= BLOCK_FLAG_DISCONTINUITY;
                        self.discontinuity = false;
                    }

                    // So block doesn't get re-added several times
                    if let Some(slot) = pp_block {
                        *slot = self.bytestream.pop();
                    }

                    self.state = PacketizerState::NoSync;
                    return Some(out_buffer);
                }
                PacketizerState::CustomFirst => {
                    // do nothing (matches upstream break)
                    return None;
                }
            }
        }
    }

    /// Convenience helper that pushes one optional frame (or `None` to drain)
    /// and collects all packetized output frames produced.
    pub fn packetize(&mut self, mut block: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        if block.is_some() {
            while let Some(frame) = self.packetize_block(Some(&mut block)) {
                out.push(frame);
            }
        } else {
            while let Some(frame) = self.packetize_block(None) {
                out.push(frame);
            }
        }
        out
    }

    /// Drains all remaining complete frames at end-of-stream.
    pub fn drain(&mut self) -> Vec<VlcFrame> {
        self.packetize(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Builds a valid synthetic MLP/TrueHD access unit of `byte_len` (>= 96 and even)
    /// with an optional major sync header (`0xf8, 0x72, 0x6f`).
    fn make_mlp_frame(
        byte_len: usize,
        stream_type: u8,
        rate_idx: u8,
        ch_bits: u32,
        substreams: u8,
        vbr: bool,
        bitrate_code: u16,
    ) -> Vec<u8> {
        assert!(byte_len >= MLP_HEADER_SIZE && byte_len % 2 == 0);
        let words = (byte_len / 2) as u16;
        let mut buf = vec![0u8; byte_len];
        buf[0] = ((words >> 8) & 0x0f) as u8;
        buf[1] = (words & 0xff) as u8;
        // Major sync start code at offset 4..7
        buf[4..7].copy_from_slice(&MLP_START_CODE);
        buf[7] = stream_type;

        if stream_type == MLP_STREAM_TYPE_MLP as u8 {
            // byte 8 skipped (4+4), byte 9 high nibble = rate_idx1
            buf[9] = (rate_idx & 0x0f) << 4;
            // 11 bits skipped (bits 16..27 of post-type), then 5-bit channel_idx (bits 27..32)
            // That sits in the low 5 bits of byte 11
            buf[11] = (ch_bits & 0x1f) as u8;
        } else {
            // TrueHD: rate_idx1 in high nibble of byte 8
            buf[8] = (rate_idx & 0x0f) << 4;
            // 8 bits skipped (4..12), 5 bits ch1 (12..17), 2 bits skip (17..19), 13 bits ch2 (19..32)
            // Place ch_bits into channel2 (low 13 bits spanning bytes 10..12)
            buf[10] = ((ch_bits >> 8) & 0x1f) as u8;
            buf[11] = (ch_bits & 0xff) as u8;
        }

        // 48 bits skipped -> bytes 12..18
        // 1 bit vbr + 15 bits bitrate_code -> bytes 18..20
        let vbr_and_rate = ((vbr as u16) << 15) | (bitrate_code & 0x7fff);
        buf[18] = (vbr_and_rate >> 8) as u8;
        buf[19] = (vbr_and_rate & 0xff) as u8;
        // 4 bits substreams -> high nibble of byte 20
        buf[20] = (substreams & 0x0f) << 4;

        buf
    }

    /// Builds a valid minor-sync (no major sync) MLP frame whose parity nibble evaluates to 0x0f.
    fn make_minor_mlp_frame(byte_len: usize, substreams: u8) -> Vec<u8> {
        assert!(byte_len >= MLP_HEADER_SIZE && byte_len % 2 == 0);
        let words = (byte_len / 2) as u16;
        let mut buf = vec![0u8; byte_len];
        buf[0] = ((words >> 8) & 0x0f) as u8;
        buf[1] = (words & 0xff) as u8;
        // Ensure buf[4..7] != MLP_START_CODE
        buf[4] = 0x11;

        // Compute current parity of bytes 0..4 plus substreams*2 bytes (with bit 7 clear)
        let mut tmp = buf[0] ^ buf[1] ^ buf[2] ^ buf[3];
        for i in 0..substreams as usize {
            tmp ^= buf[4 + i * 2] ^ buf[4 + i * 2 + 1];
        }
        let nib = ((tmp >> 4) ^ tmp) & 0x0f;
        // Flip low nibble of buf[2] so ((tmp >> 4) ^ tmp) & 0x0f == 0x0f
        buf[2] ^= nib ^ 0x0f;
        buf
    }

    #[test]
    fn open_validates_codec_and_parses_truehd_and_mlp_headers() {
        assert!(MlpPacketizer::open(MlpEsFormat::new(VlcFourcc::from_bytes(*b"mp4a"))).is_err());
        assert!(MlpPacketizer::open(MlpEsFormat::new(VLC_CODEC_MLP)).is_ok());
        assert!(MlpPacketizer::open(MlpEsFormat::new(VLC_CODEC_TRUEHD)).is_ok());

        // TrueHD 96 kHz (rate_idx = 1 -> 48000 << 1), 8 channels (L/R + C + LFE + Ls/Rs + Lss/Rss = bits 0,1,2,3,4 -> 2+1+1+2+2 = 8)
        let thd = make_mlp_frame(120, MLP_STREAM_TYPE_TRUEHD as u8, 1, 0b1_1111, 2, true, 500);
        let parsed_thd = mlp_parse(&thd[4..4 + MLP_HEADER_SYNC]).unwrap();
        assert_eq!(parsed_thd.stream_type, MLP_STREAM_TYPE_TRUEHD);
        assert_eq!(parsed_thd.rate, 96_000);
        assert_eq!(parsed_thd.channels, 8);
        assert_eq!(parsed_thd.samples, 80);
        assert!(parsed_thd.vbr);
        assert_eq!(parsed_thd.bitrate, 3_000_000);
        assert_eq!(parsed_thd.substreams, 2);

        // MLP 44.1 kHz (rate_idx = 8 -> 44100 << 0), channel_idx = 11 (5 channels)
        let mlp = make_mlp_frame(100, MLP_STREAM_TYPE_MLP as u8, 8, 11, 1, false, 100);
        let parsed_mlp = mlp_parse(&mlp[4..4 + MLP_HEADER_SYNC]).unwrap();
        assert_eq!(parsed_mlp.stream_type, MLP_STREAM_TYPE_MLP);
        assert_eq!(parsed_mlp.rate, 44_100);
        assert_eq!(parsed_mlp.channels, 5);
        assert_eq!(parsed_mlp.samples, 40);
        assert!(!parsed_mlp.vbr);
        assert_eq!(parsed_mlp.substreams, 1);
    }

    #[test]
    fn sync_info_and_dolby_ac3_detection() {
        let mut has_mlp = false;
        let mut hdr = MlpHeader::default();

        // Minor frame rejected before major sync
        let minor = make_minor_mlp_frame(128, 2);
        assert_eq!(sync_info(&minor, &mut has_mlp, &mut hdr), 0);
        assert!(!has_mlp);

        // Major sync succeeds and establishes state for subsequent minor sync
        let major = make_mlp_frame(160, MLP_STREAM_TYPE_TRUEHD as u8, 0, 0b0_0111, 2, true, 200);
        assert_eq!(sync_info(&major, &mut has_mlp, &mut hdr), 160);
        assert!(has_mlp);
        assert_eq!(sync_info(&minor, &mut has_mlp, &mut hdr), 128);

        // Corrupt parity fails minor sync
        let mut bad_minor = minor;
        bad_minor[2] ^= 0x01;
        assert_eq!(sync_info(&bad_minor, &mut has_mlp, &mut hdr), 0);

        // AC-3 header: 0x0b 0x77, fscod=0 (48kHz), frmsizcod=0 (64 words = 128 bytes), bsid=8
        let mut ac3 = vec![0u8; MLP_HEADER_SIZE];
        ac3[0] = 0x0b;
        ac3[1] = 0x77;
        ac3[4] = 0x00; // fscod=0, frmsizcod=0
        ac3[5] = 8 << 3; // bsid=8
        assert_eq!(sync_info_dolby(&ac3), 128);
    }

    #[test]
    fn packetizes_major_minor_and_skips_interleaved_ac3() {
        let mut pkt = MlpPacketizer::open(MlpEsFormat::new(VLC_CODEC_TRUEHD)).unwrap();

        let major = make_mlp_frame(160, MLP_STREAM_TYPE_TRUEHD as u8, 0, 0b0_0111, 2, true, 200);
        // AC-3 48kHz 128-byte frame (frmsizcod=0, fscod=0, bsid=8)
        let mut ac3 = vec![0u8; 128];
        ac3[0] = 0x0b;
        ac3[1] = 0x77;
        ac3[5] = 8 << 3;
        let minor = make_minor_mlp_frame(128, 2);

        let mut payload = Vec::new();
        payload.extend_from_slice(&[0x00, 0xff, 0xaa]); // leading junk
        payload.extend_from_slice(&major);
        payload.extend_from_slice(&ac3);
        payload.extend_from_slice(&minor);

        let mut frame = VlcFrame::new(payload);
        frame.pts = VLC_TICK_0 + 10_000;

        let mut out = pkt.packetize(Some(frame));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data.len(), 160);
        assert_eq!(out[0].pts, VLC_TICK_0 + 10_000);
        assert_eq!(out[0].nb_samples, 40);
        // 40 samples @ 48000 Hz = 833.333... us
        assert_eq!(out[0].length, 833);

        assert_eq!(out[1].data.len(), 128);
        assert_eq!(out[1].pts, VLC_TICK_0 + 10_833);
        assert_eq!(out[1].nb_samples, 40);
        assert_eq!(pkt.fmt_out().audio.rate, 48_000);
        assert_eq!(pkt.fmt_out().audio.channels, 4);
    }

    #[test]
    fn flush_and_corrupted_discontinuity_handling() {
        let mut pkt = MlpPacketizer::open(MlpEsFormat::new(VLC_CODEC_MLP)).unwrap();
        let major = make_mlp_frame(120, MLP_STREAM_TYPE_MLP as u8, 0, 1, 1, false, 100);

        // Partial frame without PTS is dropped on startup
        let no_pts = VlcFrame::new(major[..60].to_vec());
        assert!(pkt.packetize(Some(no_pts)).is_empty());

        // Feed valid frame then flush
        let mut valid = VlcFrame::new(major.clone());
        valid.pts = VLC_TICK_0 + 5_000;
        let _ = pkt.packetize(Some(valid));
        let drained = pkt.drain();
        assert_eq!(drained.len(), 1);

        // Corrupted block triggers drain + flush + drop
        let mut bad = VlcFrame::new(major);
        bad.pts = VLC_TICK_0 + 20_000;
        bad.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(bad)).is_empty());
        assert!(pkt.mlp_header().is_none());
        assert_eq!(pkt.state(), PacketizerState::NoSync);
        pkt.close();
    }
}
