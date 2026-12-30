//! Pure-Rust port of `videolan/vlc` `modules/packetizer/dts.c`.
//!
//! Parses DTS audio sync information and packetizes DTS core, DTS-HD
//! substream extension, and DTS Express (LBR) elementary streams.
//!
//! Upstream provenance:
//! - Source file: `modules/packetizer/dts.c` (with internal header definitions
//!   from `modules/packetizer/dts_header.h` / `dts_header.c` and
//!   `modules/packetizer/packetizer_helper.h` for self-contained compilation)
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// Module capability metadata matching `vlc_module_begin ()` in `modules/packetizer/dts.c`.
pub const MODULE_DESCRIPTION: &str = "DTS audio packetizer";
pub const MODULE_CAPABILITY: &str = "audio packetizer";
pub const MODULE_PRIORITY: i32 = 10;

/// DTS elementary stream FourCC (`VLC_CODEC_DTS`).
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");

/// DTS header peek size in bytes (`VLC_DTS_HEADER_SIZE`).
pub const VLC_DTS_HEADER_SIZE: usize = 14;

/// DTS profile identifiers (`vlc_codec.h` / `dts_header.h`).
pub const PROFILE_DTS_INVALID: i32 = -1;
pub const PROFILE_DTS: i32 = 0;
pub const PROFILE_DTS_HD: i32 = 1;
pub const PROFILE_DTS_EXPRESS: i32 = 2;

/// Frame / block flags (`vlc_frame.h` / `vlc_block.h`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Audio channel bitmap masks (`vlc_es.h`).
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u16 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u16 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_6_0_BACK: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// DTS syncword type (`enum vlc_dts_syncword_e`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum DtsSyncword {
    #[default]
    None,
    CoreBe,
    CoreLe,
    Core14BitsBe,
    Core14BitsLe,
    Substream,
    SubstreamLbr,
}

/// Parsed DTS frame header (`vlc_dts_header_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct VlcDtsHeader {
    pub syncword: DtsSyncword,
    pub rate: u32,
    pub bitrate: u32,
    pub frame_size: u32,
    pub frame_length: u32,
    pub substream_header_size: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
}

/// Packetizer state machine states (`enum vlc_packetizer_state` + `dts.c` custom states).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PacketizerState {
    #[default]
    NoSync,
    Sync,
    Header,
    NextSync,
    GetData,
    SendData,
    SyncSubstreamExtensions,
    NextSyncSubstreamExtensions,
}

/// Audio channel mapping type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio format description (`audio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

/// Elementary stream format subset used by the DTS packetizer (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct DtsEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
    pub bitrate: u32,
    pub profile: i32,
}

impl Default for DtsEsFormat {
    fn default() -> Self {
        Self {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_DTS,
            audio: AudioFormat::default(),
            bitrate: 0,
            profile: PROFILE_DTS_INVALID,
        }
    }
}

/// Error-free Bresenham timestamp accumulator (`date_t` from `vlc_tick.h` / `mtime.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateT {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateT {
    /// Initializes a `DateT` with `date = VLC_TICK_INVALID` and `remainder = 0`.
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = divider_num;
        self.divider_den = divider_den;
        self.remainder = 0;
    }

    /// Sets the exact timestamp and resets the Bresenham remainder.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp.
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `nb_samples` without long-term rounding drift.
    pub fn increment(&mut self, nb_samples: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        if self.divider_num == 0 {
            return self.date;
        }

        let dividend = (nb_samples as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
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
        while let Some(front) = self.chain.front() {
            if self.base_offset >= front.data.len() {
                let len = front.data.len();
                self.total = self.total.saturating_sub(len);
                self.base_offset -= len;
                self.chain.pop_front();
            } else {
                break;
            }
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
        self.active_block_index()
            .and_then(|idx| self.chain.get(idx))
            .map(|f| f.pts)
    }

    /// Clears the PTS of the current active read block so it is not reused.
    pub fn clear_current_block_pts(&mut self) {
        if let Some(idx) = self.active_block_index() {
            if let Some(frame) = self.chain.get_mut(idx) {
                frame.pts = VLC_TICK_INVALID;
            }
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

        let Some(mut idx) = self.active_block_index() else {
            return if dst.is_empty() {
                Ok(())
            } else {
                Err(VlcError::Generic("empty bytestream".into()))
            };
        };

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
        let len = dst.len();
        self.consume_bytes(Some(dst), len)
    }

    /// Skips `count` bytes (`block_SkipBytes`).
    pub fn skip_bytes(&mut self, count: usize) -> VlcResult<()> {
        self.consume_bytes(None, count)
    }

    /// Skips one byte (`block_SkipByte`).
    pub fn skip_byte(&mut self) -> VlcResult<()> {
        self.consume_bytes(None, 1)
    }

    fn active_block_index(&self) -> Option<usize> {
        let mut skipped = 0usize;
        for (idx, frame) in self.chain.iter().enumerate() {
            if skipped == self.base_offset {
                return Some(idx);
            }
            skipped += frame.data.len();
        }
        None
    }

    fn consume_bytes(&mut self, mut dst: Option<&mut [u8]>, count: usize) -> VlcResult<()> {
        if self.remaining() < count {
            return Err(VlcError::Generic("not enough bytes to consume".into()));
        }
        if count == 0 {
            return Ok(());
        }

        let Some(mut idx) = self.active_block_index() else {
            return Err(VlcError::Generic("empty bytestream".into()));
        };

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
    byte_pos: usize,
    bit_pos: u8,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self {
            data,
            byte_pos: 0,
            bit_pos: 0,
        }
    }

    fn skip(&mut self, bits: usize) {
        let total_bits = self.byte_pos * 8 + self.bit_pos as usize + bits;
        self.byte_pos = total_bits / 8;
        self.bit_pos = (total_bits % 8) as u8;
    }

    fn read(&mut self, mut bits: u8) -> u32 {
        let mut val = 0u32;
        while bits > 0 {
            if self.byte_pos >= self.data.len() {
                val <<= bits;
                self.skip(bits as usize);
                break;
            }
            let avail = 8 - self.bit_pos;
            let take = bits.min(avail);
            let shift = avail - take;
            let mask = ((1u16 << take) - 1) as u8;
            let chunk = (self.data[self.byte_pos] >> shift) & mask;
            val = (val << take) | (chunk as u32);
            bits -= take;
            self.bit_pos += take;
            if self.bit_pos == 8 {
                self.bit_pos = 0;
                self.byte_pos += 1;
            }
        }
        val
    }

    fn read1(&mut self) -> u8 {
        self.read(1) as u8
    }
}

fn buf_le_to_be(out: &mut [u8], inp: &[u8]) {
    for i in 0..(out.len().min(inp.len()) / 2) {
        out[i * 2] = inp[i * 2 + 1];
        out[i * 2 + 1] = inp[i * 2];
    }
}

fn buf_14_to_16(out: &mut [u8], inp: &[u8], in_le: usize, out_le: usize) -> usize {
    let mut cur = 0u8;
    let mut bits_out = 0usize;
    let mut i_out = 0usize;

    for i in 0..inp.len() {
        let (mut tmp, mut bits_in) = if i % 2 != 0 {
            (inp[i - in_le], 8usize)
        } else {
            (inp[i + in_le] & 0x3F, 6usize)
        };

        if bits_out < 8 {
            let need = (8 - bits_out).min(bits_in);
            cur = cur.wrapping_shl(need as u32);
            cur |= tmp >> (bits_in - need);
            let rem_bits = bits_in - need;
            tmp = if rem_bits == 0 {
                0
            } else {
                tmp & ((1u8 << rem_bits) - 1)
            };
            bits_in = rem_bits;
            bits_out += need;
        }

        if bits_out == 8 {
            let out_idx = if i_out % 2 != 0 {
                i_out - out_le
            } else {
                i_out + out_le
            };
            if out_idx < out.len() {
                out[out_idx] = cur;
            }
            cur = 0;
            bits_out = 0;
            i_out += 1;
        }

        bits_out += bits_in;
        cur = cur.wrapping_shl(bits_in as u32) | tmp;
    }

    i_out
}

fn dts_header_get_syncword(buf: &[u8]) -> DtsSyncword {
    if buf.len() < 6 {
        return DtsSyncword::None;
    }
    if &buf[..4] == b"\x7F\xFE\x80\x01" {
        DtsSyncword::CoreBe
    } else if &buf[..4] == b"\xFE\x7F\x01\x80" {
        DtsSyncword::CoreLe
    } else if &buf[..4] == b"\x64\x58\x20\x25" {
        DtsSyncword::Substream
    } else if &buf[..4] == b"\x1F\xFF\xE8\x00" && buf[4] == 0x07 && (buf[5] & 0xF0) == 0xF0 {
        DtsSyncword::Core14BitsBe
    } else if &buf[..4] == b"\xFF\x1F\x00\xE8" && (buf[4] & 0xF0) == 0xF0 && buf[5] == 0x07 {
        DtsSyncword::Core14BitsLe
    } else if &buf[..4] == b"\x0A\x80\x19\x21" {
        DtsSyncword::SubstreamLbr
    } else {
        DtsSyncword::None
    }
}

/// Checks whether `buf` begins with a valid 6-byte DTS syncword (`vlc_dts_header_IsSync`).
pub fn vlc_dts_header_is_sync(buf: &[u8]) -> bool {
    buf.len() >= 6 && dts_header_get_syncword(buf) != DtsSyncword::None
}

fn dca_get_samplerate(sfreq: u8) -> u32 {
    const DCA_SAMPLERATES: [u32; 16] = [
        0, 8000, 16000, 32000, 0, 0, 11025, 22050, 44100, 0, 0, 12000, 24000, 48000, 96000,
        192000,
    ];
    DCA_SAMPLERATES.get(sfreq as usize).copied().unwrap_or(0)
}

fn dca_get_bitrate(rate: u8) -> u32 {
    const DCA_BITRATES: [u32; 32] = [
        32000, 56000, 64000, 96000, 112000, 128000, 192000, 224000, 256000, 320000, 384000,
        448000, 512000, 576000, 640000, 768000, 896000, 1024000, 1152000, 1280000, 1344000,
        1408000, 1411200, 1472000, 1536000, 1920000, 2048000, 3072000, 3840000, 0, 0, 0,
    ];
    DCA_BITRATES.get(rate as usize).copied().unwrap_or(0)
}

fn dca_get_channels(amode: u8, lfe: bool, chan_mode: &mut u16) -> u16 {
    let mut physical_channels = match amode {
        0x0 => AOUT_CHANS_MONO,
        0x1 => {
            *chan_mode = AOUT_CHANMODE_DUALMONO;
            AOUT_CHANS_FRONT
        }
        0x2 | 0x3 | 0x4 => AOUT_CHANS_FRONT,
        0x5 => AOUT_CHANS_3_0,
        0x6 => AOUT_CHANS_3_0_BACK,
        0x7 => AOUT_CHANS_4_0_BACK,
        0x8 => AOUT_CHANS_4_0,
        0x9 => AOUT_CHANS_5_0,
        0xA | 0xB => AOUT_CHANS_6_0,
        0xC => AOUT_CHANS_6_0_BACK,
        0xD | 0xE | 0xF => AOUT_CHANS_7_0,
        _ => return 0,
    };
    if lfe {
        physical_channels |= AOUT_CHAN_LFE;
    }
    physical_channels
}

fn dca_get_lbr_channels(mut spkr_activity_mask: u16, chans: &mut u16) -> u8 {
    const BITMASK: [(u16, u8); 16] = [
        (AOUT_CHAN_CENTER, 1),
        (AOUT_CHANS_FRONT, 2),
        (AOUT_CHANS_MIDDLE, 2),
        (AOUT_CHAN_LFE, 1),
        (AOUT_CHAN_REARCENTER, 1),
        (0, 2),
        (AOUT_CHANS_REAR, 2),
        (0, 1),
        (0, 1),
        (0, 2),
        (AOUT_CHANS_FRONT, 2),
        (AOUT_CHANS_MIDDLE, 2),
        (0, 1),
        (0, 2),
        (0, 1),
        (0, 2),
    ];

    let mut physical_channels = 0u16;
    let mut channels = 0u8;
    let mut i = 0usize;
    while spkr_activity_mask != 0 && i < BITMASK.len() {
        if (spkr_activity_mask & 1) != 0 {
            physical_channels |= BITMASK[i].0;
            channels = channels.saturating_add(BITMASK[i].1);
        }
        spkr_activity_mask >>= 1;
        i += 1;
    }
    *chans = physical_channels;
    channels
}

fn dts_header_parse_substream(buf: &[u8]) -> VlcDtsHeader {
    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip(32 + 8 + 2);
    let header_size_type = s.read1();
    let (ext_ss_header_size, bits4_ex_ss_fsize) = if header_size_type == 0 {
        (s.read(8), s.read(16))
    } else {
        (s.read(12), s.read(20))
    };

    VlcDtsHeader {
        syncword: DtsSyncword::Substream,
        substream_header_size: ext_ss_header_size + 1,
        frame_size: bits4_ex_ss_fsize + 1,
        ..VlcDtsHeader::default()
    }
}

fn dts_header_parse_lbr_ext_substream(buf: &[u8]) -> VlcResult<VlcDtsHeader> {
    const LBR_SAMPLERATES: [u32; 13] = [
        8000, 16000, 32000, 0, 0, 22050, 44100, 0, 0, 0, 12000, 24000, 48000,
    ];

    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip(32);
    let fmt_info_code = s.read(8) as u8;
    if fmt_info_code != 0x02 {
        return Err(VlcError::Generic("unexpected LBR format info code".into()));
    }
    let rate_idx = s.read(8) as usize;
    let rate = *LBR_SAMPLERATES
        .get(rate_idx)
        .ok_or_else(|| VlcError::Generic("invalid LBR sample rate index".into()))?;

    let frame_length = if rate < 16000 {
        1024
    } else if rate < 32000 {
        2048
    } else {
        4096
    };

    let spkr_mask = s.read(16) as u16;
    let mut physical_channels = 0u16;
    dca_get_lbr_channels(spkr_mask, &mut physical_channels);
    s.skip(16 + 8);
    let lbr_bitrate_ms_nybbles = s.read(8);
    s.skip(16);
    let lbr_scaled_bitrate_lsw = s.read(16);
    let bitrate = lbr_scaled_bitrate_lsw | ((lbr_bitrate_ms_nybbles & 0xF0) << 12);

    Ok(VlcDtsHeader {
        syncword: DtsSyncword::SubstreamLbr,
        rate,
        bitrate,
        frame_size: 0,
        frame_length,
        substream_header_size: 0,
        physical_channels,
        chan_mode: 0,
    })
}

fn dts_header_parse_core(syncword: DtsSyncword, buf: &[u8]) -> VlcResult<VlcDtsHeader> {
    let mut s = BitReader::new(&buf[..VLC_DTS_HEADER_SIZE]);
    s.skip(32 + 1 + 5 + 1);
    let nblks = s.read(7);
    if nblks < 5 {
        return Err(VlcError::Generic("invalid DTS nblks".into()));
    }
    let fsize = s.read(14);
    if fsize < 95 {
        return Err(VlcError::Generic("invalid DTS fsize".into()));
    }
    let amode = s.read(6) as u8;
    let sfreq = s.read(4) as u8;
    let rate_idx = s.read(5) as u8;
    s.skip(1 + 1 + 1 + 1 + 1 + 3 + 1 + 1);
    let lff = s.read(2) as u8;
    let b_lfe = lff == 1 || lff == 2;

    let rate = dca_get_samplerate(sfreq);
    let bitrate = dca_get_bitrate(rate_idx);
    let mut frame_size = fsize + 1;
    if syncword == DtsSyncword::Core14BitsLe || syncword == DtsSyncword::Core14BitsBe {
        frame_size = frame_size * 16 / 14;
    }
    let frame_length = (nblks + 1) * 32;
    let mut chan_mode = 0u16;
    let physical_channels = dca_get_channels(amode, b_lfe, &mut chan_mode);

    if rate == 0 || frame_size == 0 || frame_length == 0 || physical_channels == 0 {
        return Err(VlcError::Generic("invalid DTS core parameters".into()));
    }

    Ok(VlcDtsHeader {
        syncword,
        rate,
        bitrate,
        frame_size,
        frame_length,
        substream_header_size: 0,
        physical_channels,
        chan_mode,
    })
}

/// Parses a DTS header from `buf` (`vlc_dts_header_Parse`).
pub fn vlc_dts_header_parse(buf: &[u8]) -> VlcResult<VlcDtsHeader> {
    if buf.len() < VLC_DTS_HEADER_SIZE {
        return Err(VlcError::Generic("buffer smaller than DTS header".into()));
    }

    let syncword = dts_header_get_syncword(buf);
    match syncword {
        DtsSyncword::None => Err(VlcError::Generic("no DTS syncword".into())),
        DtsSyncword::CoreLe => {
            let mut conv_buf = [0u8; VLC_DTS_HEADER_SIZE];
            buf_le_to_be(&mut conv_buf, &buf[..VLC_DTS_HEADER_SIZE]);
            dts_header_parse_core(syncword, &conv_buf)
        }
        DtsSyncword::CoreBe => dts_header_parse_core(syncword, buf),
        DtsSyncword::Core14BitsBe | DtsSyncword::Core14BitsLe => {
            let mut conv_buf = [0u8; VLC_DTS_HEADER_SIZE];
            let is_le = usize::from(syncword == DtsSyncword::Core14BitsLe);
            buf_14_to_16(&mut conv_buf, &buf[..VLC_DTS_HEADER_SIZE], is_le, 0);
            dts_header_parse_core(syncword, &conv_buf)
        }
        DtsSyncword::Substream => Ok(dts_header_parse_substream(buf)),
        DtsSyncword::SubstreamLbr => dts_header_parse_lbr_ext_substream(buf),
    }
}

/// DTS audio packetizer (`decoder_sys_t` + `decoder_t` format state from `modules/packetizer/dts.c`).
#[derive(Debug, Clone)]
pub struct DtsPacketizer {
    state: PacketizerState,
    bytestream: BlockBytestream,
    next_offset: usize,
    end_date: DateT,
    date_set: bool,
    pts: VlcTick,
    discontinuity: bool,
    first: VlcDtsHeader,
    second: VlcDtsHeader,
    input_size: usize,
    fmt_in: DtsEsFormat,
    fmt_out: DtsEsFormat,
}

impl DtsPacketizer {
    /// Opens and initializes the DTS packetizer (`Open` in `modules/packetizer/dts.c`).
    pub fn open(fmt_in: DtsEsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_DTS {
            return Err(VlcError::Unsupported(format!(
                "expected DTS codec, got {}",
                fmt_in.codec
            )));
        }

        let mut end_date = DateT::default();
        end_date.set(VLC_TICK_INVALID);

        let mut fmt_out = DtsEsFormat::default();
        fmt_out.codec = fmt_in.codec;
        fmt_out.audio = fmt_in.audio;

        Ok(Self {
            state: PacketizerState::NoSync,
            bytestream: BlockBytestream::new(),
            next_offset: 0,
            end_date,
            date_set: false,
            pts: VLC_TICK_INVALID,
            discontinuity: false,
            first: VlcDtsHeader::default(),
            second: VlcDtsHeader::default(),
            input_size: 0,
            fmt_in,
            fmt_out,
        })
    }

    /// Closes the packetizer and releases queued buffered data (`Close`).
    pub fn close(mut self) {
        self.bytestream.empty();
    }

    /// Flushes buffered state on seek or discontinuity (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.discontinuity = true;
        self.end_date.set(VLC_TICK_INVALID);
        self.state = PacketizerState::NoSync;
        self.bytestream.empty();
    }

    /// Returns the current packetizer state.
    pub const fn state(&self) -> PacketizerState {
        self.state
    }

    /// Returns the input format.
    pub const fn fmt_in(&self) -> &DtsEsFormat {
        &self.fmt_in
    }

    /// Returns the negotiated output format.
    pub const fn fmt_out(&self) -> &DtsEsFormat {
        &self.fmt_out
    }

    /// Returns the latest parsed primary DTS frame header.
    pub const fn first_header(&self) -> &VlcDtsHeader {
        &self.first
    }

    /// Returns the latest parsed extension DTS frame header.
    pub const fn second_header(&self) -> &VlcDtsHeader {
        &self.second
    }

    /// Allocates and timestamps the output packet buffer (`GetOutBuffer`).
    pub fn get_out_buffer(&mut self) -> Option<VlcFrame> {
        if self.input_size == 0 {
            return None;
        }

        if !self.date_set || self.fmt_out.audio.rate != self.first.rate {
            self.end_date.init(self.first.rate, 1);
            self.end_date.set(self.pts);
            self.date_set = true;
        }

        self.fmt_out.audio.rate = self.first.rate;
        if self.fmt_out.audio.bytes_per_frame < self.first.frame_size {
            self.fmt_out.audio.bytes_per_frame = self.first.frame_size;
        }
        self.fmt_out.audio.frame_length = self.first.frame_length;

        self.fmt_out.audio.chan_mode = self.first.chan_mode;
        self.fmt_out.audio.physical_channels = self.first.physical_channels;
        self.fmt_out.audio.channels = self.fmt_out.audio.physical_channels.count_ones() as u8;
        self.fmt_out.bitrate = self.first.bitrate;

        let mut frame = VlcFrame::new(vec![0u8; self.input_size]);
        frame.nb_samples = self.first.frame_length;
        frame.pts = self.end_date.get();
        frame.dts = frame.pts;
        frame.length = self.end_date.increment(frame.nb_samples) - frame.pts;
        Some(frame)
    }

    /// Packetizes input blocks following `PacketizeBlock` in `modules/packetizer/dts.c`.
    ///
    /// Pass `Some(&mut slot)` for normal streaming (mirroring `block_t **pp_block`)
    /// or `None` to drain buffered frames at EOS/discontinuity.
    pub fn packetize_block(
        &mut self,
        mut pp_block: Option<&mut Option<VlcFrame>>,
    ) -> Option<VlcFrame> {
        let mut header = [0u8; VLC_DTS_HEADER_SIZE];
        let is_drain = if let Some(Some(block)) = pp_block.as_deref() {
            let flags = block.flags;
            let pts = block.pts;

            if (flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                // First always drain complete blocks before discontinuity
                if let Some(drain) = self.packetize_block(None) {
                    return Some(drain);
                }

                self.flush();

                if (flags & BLOCK_FLAG_CORRUPTED) != 0 {
                    if let Some(slot) = pp_block {
                        *slot = None;
                    }
                    return None;
                }
            }

            if pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                // We've just started the stream, wait for the first PTS.
                if let Some(slot) = pp_block {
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
        } else {
            true
        };

        loop {
            match self.state {
                PacketizerState::NoSync => {
                    while self.bytestream.peek_bytes(&mut header[..6]).is_ok() {
                        if vlc_dts_header_is_sync(&header[..6]) {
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
                    if self.bytestream.peek_bytes(&mut header).is_err() {
                        return None;
                    }

                    match vlc_dts_header_parse(&header) {
                        Ok(parsed) if parsed.frame_size != 0 => {
                            self.first = parsed;
                        }
                        _ => {
                            let _ = self.bytestream.skip_byte();
                            self.state = PacketizerState::NoSync;
                            continue;
                        }
                    }

                    if self.first.syncword == DtsSyncword::Substream {
                        self.state = PacketizerState::SyncSubstreamExtensions;
                    } else {
                        self.state = PacketizerState::NextSync;
                    }
                    self.input_size = self.first.frame_size as usize;
                    self.next_offset = self.first.frame_size as usize;
                }
                PacketizerState::SyncSubstreamExtensions => {
                    if self
                        .bytestream
                        .peek_offset_bytes(self.first.substream_header_size as usize, &mut header)
                        .is_err()
                    {
                        return None;
                    }

                    let Ok(xssheader) = vlc_dts_header_parse(&header) else {
                        let _ = self.bytestream.skip_byte();
                        self.state = PacketizerState::NoSync;
                        continue;
                    };

                    if xssheader.syncword == DtsSyncword::SubstreamLbr
                        && xssheader.rate != 0
                        && xssheader.frame_length != 0
                    {
                        self.fmt_out.profile = PROFILE_DTS_EXPRESS;
                        self.first.rate = xssheader.rate;
                        self.first.frame_length = xssheader.frame_length;
                        self.state = PacketizerState::NextSync;
                        continue;
                    }

                    self.state = PacketizerState::NoSync;
                    self.fmt_out.profile = PROFILE_DTS;
                    if self
                        .bytestream
                        .skip_bytes(self.first.frame_size as usize)
                        .is_err()
                    {
                        return None;
                    }
                }
                PacketizerState::NextSync => {
                    while self.state == PacketizerState::NextSync {
                        if self
                            .bytestream
                            .peek_offset_bytes(self.next_offset, &mut header)
                            .is_err()
                        {
                            if is_drain {
                                self.state = PacketizerState::GetData;
                                break;
                            }
                            return None;
                        }

                        if header[0] == 0 {
                            // DTS wav files, audio CDs and some mkvs use stuffing
                            self.next_offset += 1;
                            continue;
                        }

                        if !vlc_dts_header_is_sync(&header) {
                            // Even frame size is likely incorrect FSIZE #18166
                            if (self.first.frame_size % 2) != 0
                                && self.next_offset > 0
                                && self
                                    .bytestream
                                    .peek_offset_bytes(self.next_offset - 1, &mut header)
                                    .is_ok()
                                && vlc_dts_header_is_sync(&header)
                            {
                                self.input_size = (self.first.frame_size as usize) - 1;
                                self.next_offset = self.input_size;
                                debug_assert!(self.input_size > 0);
                                if self.input_size >= VLC_DTS_HEADER_SIZE {
                                    break;
                                }
                            }

                            self.state = PacketizerState::NoSync;
                            let _ = self.bytestream.skip_byte();
                            break;
                        }

                        if self.next_offset == self.first.frame_size as usize {
                            if let Ok(second_hdr) = vlc_dts_header_parse(&header) {
                                if second_hdr.syncword == DtsSyncword::Substream {
                                    self.second = second_hdr;
                                    self.state = PacketizerState::NextSyncSubstreamExtensions;
                                    continue;
                                }
                            }
                        }
                        self.fmt_out.profile = PROFILE_DTS;
                        self.state = PacketizerState::GetData;
                    }
                }
                PacketizerState::NextSyncSubstreamExtensions => {
                    debug_assert_eq!(self.second.syncword, DtsSyncword::Substream);
                    if self.first.syncword == DtsSyncword::Substream {
                        self.fmt_out.profile = PROFILE_DTS_EXPRESS;
                    } else {
                        self.fmt_out.profile = PROFILE_DTS_HD;
                        self.input_size += self.second.frame_size as usize;
                    }
                    self.state = PacketizerState::GetData;
                }
                PacketizerState::GetData => {
                    if self.bytestream.wait_bytes(self.input_size).is_err() {
                        return None;
                    }
                    self.state = PacketizerState::SendData;
                    // fallthrough to STATE_SEND_DATA
                }
                PacketizerState::SendData => {
                    let mut out_buffer = self.get_out_buffer()?;

                    let _ = self.bytestream.get_bytes(&mut out_buffer.data);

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
                        self.discontinuity = false;
                        out_buffer.flags |= BLOCK_FLAG_DISCONTINUITY;
                    }

                    if let Some(slot) = pp_block {
                        *slot = self.bytestream.pop();
                    }

                    self.state = PacketizerState::NoSync;
                    return Some(out_buffer);
                }
            }
        }
    }

    /// Convenience helper that pushes one optional block (or `None` to drain)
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

    fn build_dts_core_be_frame(frame_size: usize) -> Vec<u8> {
        assert!(frame_size >= VLC_DTS_HEADER_SIZE);
        let fsize = (frame_size - 1) as u16;
        let nblks = 15u8; // (15 + 1) * 32 = 512 samples
        let amode = 9u8; // 5.0
        let sfreq = 13u8; // 48000 Hz
        let rate = 24u8; // 1536000 bps
        let lff = 1u8; // LFE present -> 5.1 (6 channels)

        let mut frame = vec![0xAAu8; frame_size];
        frame[0..4].copy_from_slice(b"\x7F\xFE\x80\x01");
        // bits 32..40: FTYPE(1)=1, SHORT(5)=31, CPF(1)=0, NBLKS MSB(1)
        frame[4] = 0b1_11111_0_0 | ((nblks >> 6) & 0x01);
        // bits 40..48: NBLKS low(6), FSIZE top(2)
        frame[5] = ((nblks & 0x3F) << 2) | (((fsize >> 12) & 0x03) as u8);
        // bits 48..56: FSIZE mid(8)
        frame[6] = ((fsize >> 4) & 0xFF) as u8;
        // bits 56..64: FSIZE low(4), AMODE top(4)
        frame[7] = (((fsize & 0x0F) as u8) << 4) | ((amode >> 2) & 0x0F);
        // bits 64..72: AMODE low(2), SFREQ(4), RATE top(2)
        frame[8] = ((amode & 0x03) << 6) | ((sfreq & 0x0F) << 2) | ((rate >> 3) & 0x03);
        // bits 72..80: RATE low(3), 5 zero bits
        frame[9] = (rate & 0x07) << 5;
        // bits 80..88: 5 zero bits, LFF(2), 1 zero bit
        frame[10] = (lff & 0x03) << 1;
        frame[11] = 0;
        frame[12] = 0;
        frame[13] = 0;
        frame
    }

    fn build_dts_substream(header_size: u8, frame_size: usize) -> Vec<u8> {
        assert!(frame_size >= VLC_DTS_HEADER_SIZE);
        let fsize = (frame_size - 1) as u16;
        let hdr = header_size - 1;
        let mut frame = vec![0x55u8; frame_size];
        frame[0..4].copy_from_slice(b"\x64\x58\x20\x25");
        frame[4] = 0; // UserDefinedBits
        // bits 40..48: nExtSSIndex(2)=0, bHeaderSizeType(1)=0, nuExtSSHeaderSize top(5)
        frame[5] = (hdr >> 3) & 0x1F;
        // bits 48..56: nuExtSSHeaderSize low(3), nuBits4ExSSFsize top(5)
        frame[6] = ((hdr & 0x07) << 5) | (((fsize >> 11) & 0x1F) as u8);
        // bits 56..64: nuBits4ExSSFsize mid(8)
        frame[7] = ((fsize >> 3) & 0xFF) as u8;
        // bits 64..72: nuBits4ExSSFsize low(3)
        frame[8] = ((fsize & 0x07) as u8) << 5;
        frame
    }

    #[test]
    fn test_open_rejects_non_dts_and_initializes_dts() {
        let mut bad_fmt = DtsEsFormat::default();
        bad_fmt.codec = VlcFourcc::from_bytes(*b"mp4a");
        assert!(DtsPacketizer::open(bad_fmt).is_err());

        let mut ok_fmt = DtsEsFormat::default();
        ok_fmt.audio.rate = 48_000;
        let mut pkt = DtsPacketizer::open(ok_fmt).expect("DTS open must succeed");
        assert_eq!(pkt.state(), PacketizerState::NoSync);
        assert_eq!(pkt.fmt_out().codec, VLC_CODEC_DTS);
        pkt.flush();
        assert_eq!(pkt.state(), PacketizerState::NoSync);
    }

    #[test]
    fn test_packetize_core_be_two_frames_and_drain() {
        let mut pkt = DtsPacketizer::open(DtsEsFormat::default()).unwrap();
        let f1 = build_dts_core_be_frame(96);
        let f2 = build_dts_core_be_frame(96);
        let mut payload = Vec::with_capacity(192);
        payload.extend_from_slice(&f1);
        payload.extend_from_slice(&f2);

        let mut block = VlcFrame::new(payload);
        block.pts = VLC_TICK_0 + 1_000;

        let mut out = pkt.packetize(Some(block));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, f1);
        assert_eq!(out[1].data, f2);
        assert_eq!(out[0].pts, VLC_TICK_0 + 1_000);
        assert_eq!(out[0].nb_samples, 512);
        assert_eq!(out[0].length, 10_666);
        assert_eq!(out[1].pts, VLC_TICK_0 + 11_666);
        assert_eq!(out[1].length, 10_667);

        let fmt = pkt.fmt_out();
        assert_eq!(fmt.profile, PROFILE_DTS);
        assert_eq!(fmt.audio.rate, 48_000);
        assert_eq!(fmt.audio.channels, 6);
        assert_eq!(fmt.audio.frame_length, 512);
        assert_eq!(fmt.audio.bytes_per_frame, 96);
        assert_eq!(fmt.bitrate, 1_536_000);
    }

    #[test]
    fn test_packetize_core_plus_hd_substream_and_stuffing() {
        let mut pkt = DtsPacketizer::open(DtsEsFormat::default()).unwrap();
        let core = build_dts_core_be_frame(96);
        let hd_ext = build_dts_substream(14, 32);
        let next_core = build_dts_core_be_frame(96);

        let mut stream = Vec::new();
        stream.extend_from_slice(&core);
        stream.extend_from_slice(&hd_ext);
        stream.extend_from_slice(&[0x00, 0x00]); // zero stuffing before next frame
        stream.extend_from_slice(&next_core);

        let mut block = VlcFrame::new(stream);
        block.pts = VLC_TICK_0 + 5_000;

        let mut out = pkt.packetize(Some(block));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data.len(), 96 + 32);
        assert_eq!(&out[0].data[..96], &core[..]);
        assert_eq!(&out[0].data[96..], &hd_ext[..]);
        assert_eq!(out[1].data, next_core);
        assert_eq!(pkt.fmt_out().profile, PROFILE_DTS_HD);
        assert_eq!(pkt.second_header().syncword, DtsSyncword::Substream);

        // Also verify zero-stuffing skipping inside STATE_NEXT_SYNC
        let mut pkt2 = DtsPacketizer::open(DtsEsFormat::default()).unwrap();
        let mut stuffed = Vec::new();
        stuffed.extend_from_slice(&core);
        stuffed.extend_from_slice(&[0x00, 0x00, 0x00]);
        stuffed.extend_from_slice(&next_core);
        let mut b = VlcFrame::new(stuffed);
        b.pts = VLC_TICK_0;
        let mut out2 = pkt2.packetize(Some(b));
        out2.extend(pkt2.drain());
        assert_eq!(out2.len(), 2);
        assert_eq!(out2[0].data, core);
        assert_eq!(out2[1].data, next_core);
        assert_eq!(pkt2.fmt_out().profile, PROFILE_DTS);
    }

    #[test]
    fn test_packetize_substream_lbr_express() {
        let mut pkt = DtsPacketizer::open(DtsEsFormat::default()).unwrap();
        let mut lbr_substream = build_dts_substream(14, 40);
        // Embed LBR extension header at offset 14
        lbr_substream[14..18].copy_from_slice(b"\x0A\x80\x19\x21");
        lbr_substream[18] = 0x02; // LBR_HDRCODE_DECODERINIT
        lbr_substream[19] = 12; // 48000 Hz
        lbr_substream[20] = 0x00;
        lbr_substream[21] = 0x03; // C + L + R

        let next_substream = lbr_substream.clone();

        let mut stream = Vec::new();
        stream.extend_from_slice(&lbr_substream);
        stream.extend_from_slice(&next_substream);

        let mut block = VlcFrame::new(stream);
        block.pts = VLC_TICK_0;

        let mut out = pkt.packetize(Some(block));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(pkt.fmt_out().profile, PROFILE_DTS_EXPRESS);
        assert_eq!(pkt.fmt_out().audio.rate, 48_000);
        assert_eq!(pkt.fmt_out().audio.frame_length, 4096);
    }

    #[test]
    fn test_discontinuity_corrupted_and_invalid_pts() {
        let mut pkt = DtsPacketizer::open(DtsEsFormat::default()).unwrap();

        // Initial block without PTS is dropped
        let invalid_pts = VlcFrame::new(build_dts_core_be_frame(96));
        assert!(pkt.packetize(Some(invalid_pts)).is_empty());

        // Feed valid block followed by a discontinuity block
        let mut b1 = VlcFrame::new(build_dts_core_be_frame(96));
        b1.pts = VLC_TICK_0 + 10_000;
        assert!(pkt.packetize(Some(b1)).is_empty());

        let mut b2 = VlcFrame::new(build_dts_core_be_frame(96));
        b2.pts = VLC_TICK_0 + 50_000;
        b2.flags = BLOCK_FLAG_DISCONTINUITY;

        let mut out = pkt.packetize(Some(b2));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].pts, VLC_TICK_0 + 10_000);
        assert_eq!(out[0].flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(out[1].pts, VLC_TICK_0 + 50_000);
        assert_ne!(out[1].flags & BLOCK_FLAG_DISCONTINUITY, 0);

        // Corrupted block triggers flush and produces no frame
        let mut corrupted = VlcFrame::new(build_dts_core_be_frame(96));
        corrupted.pts = VLC_TICK_0 + 90_000;
        corrupted.flags = BLOCK_FLAG_CORRUPTED;
        assert!(pkt.packetize(Some(corrupted)).is_empty());
        assert_eq!(pkt.state(), PacketizerState::NoSync);
    }
}
