//! MPEG audio layer I/II/III sync parser and packetizer.
//!
//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mpegaudio.c`
//! (with associated definitions from `modules/packetizer/mpegaudio.h`,
//! `modules/packetizer/packetizer_helper.h`, and `include/vlc_block_helper.h`).
//!
//! Upstream copyright and license provenance:
//! - Copyright (C) 2001-2016 VLC authors and VideoLAN
//! - Authors: Laurent Aimar, Eric Petit, Christophe Massiot, Gildas Bazin
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later (per upstream VLC).

use std::collections::VecDeque;

use crate::prelude::*;

/// Guard bytes required when peeking ahead for the next MPEG audio sync header (`MAD_BUFFER_GUARD`).
pub const MAD_BUFFER_GUARD: usize = 8;

/// Fixed size in bytes of an MPEG audio frame header (`MPGA_HEADER_SIZE`).
pub const MPGA_HEADER_SIZE: usize = 4;

/// Module capability priority matching upstream `set_capability("audio packetizer", 10)`.
pub const MPEGAUDIO_PRIORITY: i32 = 10;

/// FourCC for generic MPEG audio (`VLC_CODEC_MPGA`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");

/// FourCC for MPEG-1/2 Layer II audio (`VLC_CODEC_MP2`).
pub const VLC_CODEC_MP2: VlcFourcc = VlcFourcc::from_bytes(*b"mp2 ");

/// FourCC for MPEG-1/2 Layer III audio (`VLC_CODEC_MP3`).
pub const VLC_CODEC_MP3: VlcFourcc = VlcFourcc::from_bytes(*b"mp3 ");

/// FourCC for Microsoft DVR-MS stream original codec (`VLC_FOURCC('D','V','R',' ')`).
pub const VLC_FOURCC_DVR: VlcFourcc = VlcFourcc::from_bytes(*b"DVR ");

/// Discontinuity frame flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Corrupted frame flag (`BLOCK_FLAG_CORRUPTED` / `VLC_FRAME_FLAG_CORRUPTED`).
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;

/// Front center channel mask bit (`AOUT_CHAN_FRONT_CENTER`).
pub const AOUT_CHAN_FRONT_CENTER: u64 = 1 << 0;

/// Front left channel mask bit (`AOUT_CHAN_FRONT_LEFT`).
pub const AOUT_CHAN_FRONT_LEFT: u64 = 1 << 1;

/// Front right channel mask bit (`AOUT_CHAN_FRONT_RIGHT`).
pub const AOUT_CHAN_FRONT_RIGHT: u64 = 1 << 2;

/// Mono channel layout mask (`AOUT_CHANS_MONO`).
pub const AOUT_CHANS_MONO: u64 = AOUT_CHAN_FRONT_CENTER;

/// Stereo channel layout mask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: u64 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;

/// Dual-mono channel mode flag (`AOUT_CHANMODE_DUALMONO`).
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;

/// Packetizer state machine states (`enum vlc_packetizer_state`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum VlcPacketizerState {
    #[default]
    StateNosync,
    StateSync,
    StateHeader,
    StateNextSync,
    StateGetData,
    StateSendData,
    StateCustomFirst,
}

/// Decoded MPEG audio frame header (`struct mpga_frameheader_s`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct MpgaFrameHeader {
    pub layer: u8,
    pub channels: u8,
    pub channels_conf: u64,
    pub chan_mode: u16,
    pub bit_rate: u16,
    pub sample_rate: u16,
    pub samples_per_frame: u16,
    pub frame_size: u32,
    pub max_frame_size: u32,
}

/// Bitrate table `[version_index][layer - 1][bitrate_index]` in kbps (`ppi_bitrate`).
const MPGA_BITRATE_TABLE: [[[u16; 16]; 3]; 2] = [
    [
        // v1 l1
        [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448, 0],
        // v1 l2
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384, 0],
        // v1 l3
        [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 0],
    ],
    [
        // v2 l1
        [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256, 0],
        // v2 l2
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
        // v2 l3
        [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160, 0],
    ],
];

/// Sample rate table `[version_index][samplerate_index]` in Hz (`ppi_samplerate`).
const MPGA_SAMPLERATE_TABLE: [[u16; 4]; 2] = [
    [44100, 48000, 32000, 0],
    [22050, 24000, 16000, 0],
];

/// Parse a 32-bit big-endian MPEG audio sync header (`mpga_decode_frameheader`).
pub fn mpga_decode_frameheader(header: u32) -> VlcResult<MpgaFrameHeader> {
    let mpeg_2_5 = 1 - ((header & 0x10_0000) >> 20) != 0;
    let version_index = (1 - ((header & 0x8_0000) >> 19)) as usize;
    let layer = (4 - ((header & 0x6_0000) >> 17)) as u8;
    let bitrate_index = ((header & 0xf000) >> 12) as usize;
    let samplerate_index = ((header & 0x0c00) >> 10) as usize;
    let padding = ((header & 0x0200) >> 9) as u32;
    let mode = ((header & 0x00c0) >> 6) as u8;
    let emphasis = (header & 0x0003) as u8;

    if layer == 4 || bitrate_index == 0x0f || samplerate_index == 0x03 || emphasis == 0x02 {
        return Err(VlcError::InvalidArg("invalid MPEG audio frame header".to_owned()));
    }

    let (channels, channels_conf, chan_mode) = match mode {
        2 => (2, AOUT_CHANS_STEREO, AOUT_CHANMODE_DUALMONO),
        0 | 1 => (2, AOUT_CHANS_STEREO, 0),
        3 => (1, AOUT_CHANS_MONO, 0),
        _ => (2, AOUT_CHANS_STEREO, 0),
    };

    let layer_idx = usize::from(layer - 1);
    let max_bit_rate = MPGA_BITRATE_TABLE[version_index][layer_idx][14];
    let bit_rate = MPGA_BITRATE_TABLE[version_index][layer_idx][bitrate_index];
    let mut sample_rate = MPGA_SAMPLERATE_TABLE[version_index][samplerate_index];

    if mpeg_2_5 {
        sample_rate /= 2;
    }

    let sr = u32::from(sample_rate);
    let br = u32::from(bit_rate);
    let max_br = u32::from(max_bit_rate);

    let (frame_size, mut max_frame_size, samples_per_frame) = match layer {
        1 => (
            (12_000 * br / sr + padding) * 4,
            (12_000 * max_br / sr + 1) * 4,
            384,
        ),
        2 => (
            144_000 * br / sr + padding,
            144_000 * max_br / sr + 1,
            1152,
        ),
        3 => {
            let factor = if version_index != 0 { 72_000 } else { 144_000 };
            let spf = if version_index != 0 { 576 } else { 1152 };
            (
                factor * br / sr + padding,
                factor * max_br / sr + 1,
                spf,
            )
        }
        _ => return Err(VlcError::InvalidArg("unsupported MPEG audio layer".to_owned())),
    };

    // Free bitrate mode can support higher bitrates
    if bit_rate == 0 {
        max_frame_size *= 2;
    }

    Ok(MpgaFrameHeader {
        layer,
        channels,
        channels_conf,
        chan_mode,
        bit_rate,
        sample_rate,
        samples_per_frame,
        frame_size,
        max_frame_size,
    })
}

/// Error-free Bresenham timestamp accumulator (`date_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct DateT {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl DateT {
    /// Initializes a `DateT` (`date_Init`).
    pub fn init(&mut self, num: u32, den: u32) {
        self.date = VLC_TICK_INVALID;
        self.divider_num = num;
        self.divider_den = den;
        self.remainder = 0;
    }

    /// Creates an initialized `DateT`.
    pub fn new(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Changes the sample rate divider while scaling the remainder (`date_Change`).
    pub fn change(&mut self, num: u32, den: u32) {
        assert!(self.divider_num != 0);
        self.remainder = ((u64::from(self.remainder) * u64::from(num))
            / u64::from(self.divider_num)) as u32;
        self.divider_num = num;
        self.divider_den = den;
    }

    /// Sets the exact timestamp and resets the remainder (`date_Set`).
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Gets the current timestamp (`date_Get`).
    pub fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` samples (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.divider_num != 0);

        let dividend = i128::from(count) * i128::from(CLOCK_FREQ) * i128::from(self.divider_den);
        let div_num = i128::from(self.divider_num);
        let quot = (dividend / div_num) as i64;
        let rem = (dividend % div_num) as u32;

        self.date += quot;
        let rem_sum = u64::from(self.remainder) + u64::from(rem);
        if rem_sum >= u64::from(self.divider_num) {
            self.date += 1;
            self.remainder = (rem_sum - u64::from(self.divider_num)) as u32;
        } else {
            self.remainder = rem_sum as u32;
        }

        self.date
    }

    /// Rewinds the timestamp by `count` samples (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        assert!(self.divider_num != 0);

        let dividend = i128::from(count) * i128::from(CLOCK_FREQ) * i128::from(self.divider_den);
        let div_num = i128::from(self.divider_num);
        self.date -= (dividend / div_num) as i64;
        let rem_adjust = (dividend % div_num) as u32;

        if self.remainder < rem_adjust {
            self.date -= 1;
            self.remainder += self.divider_num;
        }
        self.remainder -= rem_adjust;

        self.date
    }
}

/// Linked block bytestream reader matching `block_bytestream_t`.
#[derive(Debug, Clone, Default)]
pub struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    read_idx: usize,
    block_offset: usize,
    base_offset: usize,
    total: usize,
}

impl BlockBytestream {
    /// Creates an empty bytestream (`block_BytestreamInit`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Resets the bytestream, discarding all buffered blocks (`block_BytestreamEmpty`).
    pub fn empty(&mut self) {
        self.blocks.clear();
        self.read_idx = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    /// Flushes already-consumed blocks from the front (`block_BytestreamFlush`).
    pub fn flush(&mut self) {
        while self.read_idx > 0 {
            if let Some(front) = self.blocks.pop_front() {
                self.total -= front.data.len();
                self.base_offset -= front.data.len();
            }
            self.read_idx -= 1;
        }

        while let Some(front) = self.blocks.front() {
            if front.data.len() == self.block_offset {
                let len = front.data.len();
                self.blocks.pop_front();
                self.total -= len;
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    /// Appends a frame to the bytestream (`block_BytestreamPush`).
    pub fn push(&mut self, block: VlcFrame) {
        self.total += block.data.len();
        self.blocks.push_back(block);
    }

    /// Returns unread bytes remaining (`block_BytestreamRemaining`).
    pub fn remaining(&self) -> usize {
        self.total.saturating_sub(self.base_offset + self.block_offset)
    }

    /// Flushes consumed data and pops the trailing unconsumed block if present (`block_BytestreamPop`).
    pub fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();

        if self.blocks.is_empty() {
            return None;
        }

        if self.blocks.len() == 1 {
            let mut block = self.blocks.pop_front()?;
            if self.block_offset > 0 {
                block.data.drain(..self.block_offset);
            }
            self.read_idx = 0;
            self.block_offset = 0;
            self.base_offset = 0;
            self.total = 0;
            return Some(block);
        }

        let block = self.blocks.pop_back()?;
        self.total -= block.data.len();
        Some(block)
    }

    /// Checks whether at least `size` unread bytes are available (`block_WaitBytes`).
    pub fn wait_bytes(&self, size: usize) -> bool {
        self.remaining() >= size
    }

    /// Copies `dst.len()` bytes without advancing the read cursor (`block_PeekBytes`).
    pub fn peek_bytes(&self, dst: &mut [u8]) -> bool {
        self.peek_offset_bytes(0, dst)
    }

    /// Copies `dst.len()` bytes starting at `peek_offset` without advancing (`block_PeekOffsetBytes`).
    pub fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> bool {
        let len = dst.len();
        if self.remaining() < peek_offset.saturating_add(len) {
            return false;
        }

        let mut idx = self.read_idx;
        let mut offset = self.block_offset;
        let mut skip = peek_offset;

        while idx < self.blocks.len() {
            let avail = self.blocks[idx].data.len() - offset;
            let step = skip.min(avail);
            skip -= step;
            if skip == 0 {
                offset += step;
                break;
            }
            idx += 1;
            offset = 0;
        }

        let mut written = 0;
        while written < len && idx < self.blocks.len() {
            let data = &self.blocks[idx].data;
            let copy = (len - written).min(data.len() - offset);
            if copy > 0 {
                dst[written..written + copy].copy_from_slice(&data[offset..offset + copy]);
                written += copy;
            }
            idx += 1;
            offset = 0;
        }

        written == len
    }

    /// Reads or skips `len` bytes and advances the read cursor (`block_GetBytes`).
    pub fn get_bytes(&mut self, mut dst: Option<&mut [u8]>, len: usize) -> bool {
        if self.remaining() < len {
            return false;
        }
        if len == 0 {
            return true;
        }

        let mut offset = self.block_offset;
        let mut written = 0;
        let mut idx = self.read_idx;

        while idx < self.blocks.len() {
            let blk_len = self.blocks[idx].data.len();
            let copy = (len - written).min(blk_len - offset);
            if copy > 0 {
                if let Some(buf) = dst.as_deref_mut() {
                    buf[written..written + copy]
                        .copy_from_slice(&self.blocks[idx].data[offset..offset + copy]);
                }
                written += copy;
            }

            if written == len {
                self.read_idx = idx;
                self.block_offset = offset + copy;
                return true;
            }

            self.base_offset += blk_len;
            idx += 1;
            offset = 0;
        }

        false
    }

    /// Skips a single byte (`block_SkipByte`).
    pub fn skip_byte(&mut self) -> bool {
        self.get_bytes(None, 1)
    }

    /// Returns a reference to the current read-cursor block (`p_bytestream->p_block`).
    pub fn current_block(&self) -> Option<&VlcFrame> {
        self.blocks.get(self.read_idx)
    }

    /// Returns a mutable reference to the current read-cursor block (`p_bytestream->p_block`).
    pub fn current_block_mut(&mut self) -> Option<&mut VlcFrame> {
        self.blocks.get_mut(self.read_idx)
    }
}

/// Audio format metadata subset used by the MPEG audio packetizer (`audio_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MpgaAudioFormat {
    pub rate: u32,
    pub channels: u8,
    pub frame_length: u32,
    pub bytes_per_frame: u32,
    pub physical_channels: u64,
    pub chan_mode: u16,
}

/// Elementary stream format subset used by the MPEG audio packetizer (`es_format_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct MpgaEsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub original_fourcc: VlcFourcc,
    pub profile: i32,
    pub bitrate: u32,
    pub audio: MpgaAudioFormat,
}

/// Pure-Rust MPEG audio Layer I/II/III packetizer (`decoder_sys_t` + `decoder_t` state).
#[derive(Debug, Clone)]
pub struct MpegAudioPacketizer {
    pub state: VlcPacketizerState,
    pub bytestream: BlockBytestream,
    pub end_date: DateT,
    pub pts: VlcTick,
    pub free_frame_size: u32,
    pub header: MpgaFrameHeader,
    pub discontinuity: bool,
    pub fmt_in: MpgaEsFormat,
    pub fmt_out: MpgaEsFormat,
}

impl MpegAudioPacketizer {
    /// Probes input format and initializes the packetizer (`Open`).
    pub fn open(fmt_in: MpgaEsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MPGA
            && fmt_in.codec != VLC_CODEC_MP2
            && fmt_in.codec != VLC_CODEC_MP3
        {
            return Err(VlcError::Generic(format!(
                "unsupported codec for mpegaudio packetizer: {}",
                fmt_in.codec
            )));
        }

        let mut fmt_out = MpgaEsFormat::default();
        fmt_out.cat = EsCategory::Audio;
        fmt_out.codec = fmt_in.codec;
        fmt_out.audio.rate = 0;

        Ok(Self {
            state: VlcPacketizerState::StateNosync,
            bytestream: BlockBytestream::new(),
            end_date: DateT::new(1, 1),
            pts: VLC_TICK_INVALID,
            free_frame_size: MPGA_HEADER_SIZE as u32,
            header: MpgaFrameHeader::default(),
            discontinuity: false,
            fmt_in,
            fmt_out,
        })
    }

    /// Releases packetizer resources (`Close`).
    pub fn close(mut self) {
        self.bytestream.empty();
    }

    /// Flushes internal buffers and resets sync state (`Flush`).
    pub fn flush(&mut self) {
        self.end_date.set(VLC_TICK_INVALID);
        self.state = VlcPacketizerState::StateNosync;
        self.bytestream.empty();
        self.discontinuity = true;
    }

    /// Updates output format and allocates the next packetized output frame (`GetOutBuffer`).
    fn get_out_buffer(&mut self) -> VlcFrame {
        let sample_rate = u32::from(self.header.sample_rate);
        if self.fmt_out.audio.rate != sample_rate || self.end_date.get() == VLC_TICK_INVALID {
            if self.end_date.divider_num == 0 {
                self.end_date.init(sample_rate, 1);
            } else {
                self.end_date.change(sample_rate, 1);
            }
            self.end_date.set(self.pts);
        }

        self.fmt_out.profile = i32::from(self.header.layer);
        self.fmt_out.audio.rate = sample_rate;
        self.fmt_out.audio.channels = self.header.channels;
        self.fmt_out.audio.frame_length = u32::from(self.header.samples_per_frame);
        self.fmt_out.audio.bytes_per_frame = self.header.max_frame_size;
        self.fmt_out.audio.physical_channels = self.header.channels_conf;
        self.fmt_out.audio.chan_mode = self.header.chan_mode;
        self.fmt_out.bitrate = u32::from(self.header.bit_rate) * 1000;

        let mut frame = VlcFrame::new(vec![0u8; self.header.frame_size as usize]);
        let start_pts = self.end_date.get();
        frame.pts = start_pts;
        frame.dts = start_pts;
        frame.length = self
            .end_date
            .increment(u32::from(self.header.samples_per_frame))
            - start_pts;
        frame
    }

    /// Packetizes MPEG audio frames from an optional input block (`DecodeBlock`).
    ///
    /// Pass `Some(&mut input)` during normal streaming (the remaining unconsumed
    /// tail block, if any, is written back into `*pp_block`), or `None` to drain
    /// buffered frames at end-of-stream.
    pub fn decode_block(&mut self, mut pp_block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let mut had_input_block = false;
        let mut p_header = [0u8; MAD_BUFFER_GUARD];

        if let Some(pp) = pp_block.as_deref_mut() {
            if let Some(blk) = pp.as_ref() {
                let flags = blk.flags;
                if (flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0 {
                    // First always drain complete blocks before discontinuity
                    if let Some(drain) = self.decode_block(None) {
                        return Some(drain);
                    }

                    self.flush();

                    if (flags & BLOCK_FLAG_CORRUPTED) != 0 {
                        let _ = pp.take();
                        return None;
                    }
                }
                had_input_block = true;
            }

            if let Some(block) = pp.take() {
                if block.pts == VLC_TICK_INVALID && self.end_date.get() == VLC_TICK_INVALID {
                    // Stream started without an initial PTS: wait for the first PTS
                    return None;
                }
                self.bytestream.push(block);
            }
        }

        loop {
            match self.state {
                VlcPacketizerState::StateNosync => {
                    while self.bytestream.peek_bytes(&mut p_header[..2]) {
                        // Look for sync word - should be 0xffe
                        if p_header[0] == 0xff && (p_header[1] & 0xe0) == 0xe0 {
                            self.state = VlcPacketizerState::StateSync;
                            break;
                        }
                        let _ = self.bytestream.skip_byte();
                    }
                    if self.state != VlcPacketizerState::StateSync {
                        self.bytestream.flush();
                        return None;
                    }
                    continue;
                }

                VlcPacketizerState::StateSync => {
                    // New frame, set the Presentation Time Stamp
                    self.pts = self
                        .bytestream
                        .current_block()
                        .map_or(VLC_TICK_INVALID, |b| b.pts);
                    if self.pts != VLC_TICK_INVALID && self.pts != self.end_date.get() {
                        if self.fmt_in.original_fourcc == VLC_FOURCC_DVR {
                            if self.end_date.get() == VLC_TICK_INVALID {
                                self.end_date.set(self.pts);
                            }
                        } else if self.pts != self.end_date.get() {
                            self.end_date.set(self.pts);
                        }
                    }
                    self.state = VlcPacketizerState::StateHeader;
                    continue;
                }

                VlcPacketizerState::StateHeader => {
                    if !self.bytestream.peek_bytes(&mut p_header[..MPGA_HEADER_SIZE]) {
                        return None;
                    }

                    let raw_header =
                        u32::from_be_bytes([p_header[0], p_header[1], p_header[2], p_header[3]]);

                    match mpga_decode_frameheader(raw_header) {
                        Ok(hdr) => {
                            self.header = hdr;
                        }
                        Err(_) => {
                            // Emulated startcode
                            let _ = self.bytestream.skip_byte();
                            self.state = VlcPacketizerState::StateNosync;
                            continue;
                        }
                    }

                    if self.header.bit_rate == 0 {
                        // Free bitrate mode: -1 accounts for frame padding
                        self.header.frame_size = self.free_frame_size.saturating_sub(1);
                    }

                    self.state = VlcPacketizerState::StateNextSync;
                    continue;
                }

                VlcPacketizerState::StateNextSync => {
                    if !self
                        .bytestream
                        .peek_offset_bytes(self.header.frame_size as usize, &mut p_header)
                    {
                        if !had_input_block {
                            // Drain
                            self.state = VlcPacketizerState::StateSendData;
                            continue;
                        }
                        return None;
                    }

                    if p_header[0] == 0xff && (p_header[1] & 0xe0) == 0xe0 {
                        let raw_next =
                            u32::from_be_bytes([p_header[0], p_header[1], p_header[2], p_header[3]]);

                        let Ok(next_header) = mpga_decode_frameheader(raw_next) else {
                            if self.header.bit_rate == 0 {
                                if self.header.frame_size > self.header.max_frame_size {
                                    let _ = self.bytestream.skip_byte();
                                    self.state = VlcPacketizerState::StateNosync;
                                    self.free_frame_size = MPGA_HEADER_SIZE as u32;
                                } else {
                                    self.header.frame_size += 1;
                                }
                            } else {
                                let _ = self.bytestream.skip_byte();
                                self.state = VlcPacketizerState::StateNosync;
                            }
                            continue;
                        };

                        if next_header.channels_conf != self.header.channels_conf
                            || next_header.chan_mode != self.header.chan_mode
                            || next_header.sample_rate != self.header.sample_rate
                            || next_header.layer != self.header.layer
                            || next_header.samples_per_frame != self.header.samples_per_frame
                        {
                            if self.header.bit_rate == 0 {
                                self.header.frame_size += 1;
                                continue;
                            }
                            let _ = self.bytestream.skip_byte();
                            self.state = VlcPacketizerState::StateNosync;
                            continue;
                        }

                        if self.header.bit_rate == 0 && next_header.bit_rate != 0 {
                            self.header.frame_size += 1;
                            continue;
                        }
                    } else {
                        if self.header.bit_rate == 0 {
                            if self.header.frame_size > self.header.max_frame_size {
                                let _ = self.bytestream.skip_byte();
                                self.state = VlcPacketizerState::StateNosync;
                                self.free_frame_size = MPGA_HEADER_SIZE as u32;
                                continue;
                            }
                            self.header.frame_size += 1;
                            continue;
                        }

                        self.state = VlcPacketizerState::StateNosync;
                        let _ = self.bytestream.skip_byte();
                        continue;
                    }

                    self.state = VlcPacketizerState::StateGetData;
                    continue;
                }

                VlcPacketizerState::StateGetData => {
                    if !self
                        .bytestream
                        .wait_bytes(self.header.frame_size as usize)
                    {
                        return None;
                    }
                    self.state = VlcPacketizerState::StateSendData;
                    continue;
                }

                VlcPacketizerState::StateSendData => {
                    let mut out_buffer = self.get_out_buffer();

                    if self.header.bit_rate == 0 {
                        self.free_frame_size = self.header.frame_size;
                    }

                    let copy_len =
                        (self.header.frame_size as usize).min(out_buffer.data.len());
                    if !self
                        .bytestream
                        .get_bytes(Some(&mut out_buffer.data[..copy_len]), copy_len)
                    {
                        return None;
                    }

                    self.state = VlcPacketizerState::StateNosync;

                    // Make sure we don't reuse the same pts twice
                    if let Some(cur) = self.bytestream.current_block_mut() {
                        if self.pts == cur.pts {
                            self.pts = VLC_TICK_INVALID;
                            cur.pts = VLC_TICK_INVALID;
                        }
                    }

                    if self.discontinuity {
                        out_buffer.flags |= BLOCK_FLAG_DISCONTINUITY;
                        self.discontinuity = false;
                    }

                    let popped = self.bytestream.pop();
                    if let Some(pp) = pp_block {
                        *pp = popped;
                    }

                    return Some(out_buffer);
                }

                VlcPacketizerState::StateCustomFirst => {
                    return None;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_mp3_frame(tag: u8) -> Vec<u8> {
        // MPEG-1 Layer III, 128 kbps, 44100 Hz, stereo, no padding -> 417 bytes
        let mut frame = vec![tag; 417];
        frame[0] = 0xff;
        frame[1] = 0xfb;
        frame[2] = 0x90;
        frame[3] = 0x00;
        frame
    }

    #[test]
    fn decode_frameheader_mpeg1_layer3_and_invalid() {
        let hdr = mpga_decode_frameheader(0xFFFB_9000).expect("valid MP3 header");
        assert_eq!(hdr.layer, 3);
        assert_eq!(hdr.bit_rate, 128);
        assert_eq!(hdr.sample_rate, 44100);
        assert_eq!(hdr.channels, 2);
        assert_eq!(hdr.channels_conf, AOUT_CHANS_STEREO);
        assert_eq!(hdr.chan_mode, 0);
        assert_eq!(hdr.samples_per_frame, 1152);
        assert_eq!(hdr.frame_size, 417);
        assert_eq!(hdr.max_frame_size, 1045);

        // Invalid bitrate index (0x0f), invalid sample rate (0x03), reserved layer (0)
        assert!(mpga_decode_frameheader(0xFFFB_F000).is_err());
        assert!(mpga_decode_frameheader(0xFFFB_9C00).is_err());
        assert!(mpga_decode_frameheader(0xFFF9_9000).is_err());
    }

    #[test]
    fn open_rejects_non_mpeg_codec() {
        let bad_fmt = MpgaEsFormat {
            codec: VlcFourcc::from_bytes(*b"a52 "),
            ..Default::default()
        };
        assert!(MpegAudioPacketizer::open(bad_fmt).is_err());

        let ok_fmt = MpgaEsFormat {
            codec: VLC_CODEC_MP3,
            ..Default::default()
        };
        let pkt = MpegAudioPacketizer::open(ok_fmt).expect("MP3 codec accepted");
        assert_eq!(pkt.fmt_out.codec, VLC_CODEC_MP3);
        assert_eq!(pkt.state, VlcPacketizerState::StateNosync);
    }

    #[test]
    fn packetize_stream_with_garbage_prefix_and_drain() {
        let fmt_in = MpgaEsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MPGA,
            ..Default::default()
        };
        let mut pkt = MpegAudioPacketizer::open(fmt_in).unwrap();

        let mut payload = vec![0x12, 0x34, 0x56]; // junk before sync
        payload.extend_from_slice(&make_mp3_frame(0xAA));
        payload.extend_from_slice(&make_mp3_frame(0xBB));
        payload.extend_from_slice(&make_mp3_frame(0xCC));

        let mut input = Some(VlcFrame {
            data: payload,
            pts: VLC_TICK_0 + CLOCK_FREQ,
            dts: VLC_TICK_0 + CLOCK_FREQ,
            length: 0,
            flags: 0,
            nb_samples: 0,
        });

        let mut out_frames = Vec::new();
        while let Some(frame) = pkt.decode_block(Some(&mut input)) {
            out_frames.push(frame);
        }
        assert!(input.is_none());
        while let Some(frame) = pkt.decode_block(None) {
            out_frames.push(frame);
        }

        assert_eq!(out_frames.len(), 3);
        assert_eq!(out_frames[0].data.len(), 417);
        assert_eq!(out_frames[0].data[4], 0xAA);
        assert_eq!(out_frames[1].data[4], 0xBB);
        assert_eq!(out_frames[2].data[4], 0xCC);
        assert_eq!(out_frames[0].pts, VLC_TICK_0 + CLOCK_FREQ);
        assert_eq!(out_frames[0].length, 26_122);
        assert_eq!(out_frames[1].pts, out_frames[0].pts + out_frames[0].length);
        assert_eq!(out_frames[2].length, 26_123);
        assert_eq!(pkt.fmt_out.audio.rate, 44100);
        assert_eq!(pkt.fmt_out.audio.channels, 2);
        assert_eq!(pkt.fmt_out.bitrate, 128_000);
    }

    #[test]
    fn discontinuity_drains_first_and_marks_next_frame() {
        let fmt_in = MpgaEsFormat {
            cat: EsCategory::Audio,
            codec: VLC_CODEC_MP3,
            ..Default::default()
        };
        let mut pkt = MpegAudioPacketizer::open(fmt_in).unwrap();

        let mut first = Some(VlcFrame {
            data: make_mp3_frame(0x11),
            pts: VLC_TICK_0 + 10_000,
            dts: VLC_TICK_0 + 10_000,
            length: 0,
            flags: 0,
            nb_samples: 0,
        });
        // Single frame without next sync waits for more data or drain
        assert!(pkt.decode_block(Some(&mut first)).is_none());

        let mut second_data = make_mp3_frame(0x22);
        second_data.extend_from_slice(&make_mp3_frame(0x33));
        let mut second = Some(VlcFrame {
            data: second_data,
            pts: VLC_TICK_0 + 500_000,
            dts: VLC_TICK_0 + 500_000,
            length: 0,
            flags: BLOCK_FLAG_DISCONTINUITY,
            nb_samples: 0,
        });

        let drained = pkt
            .decode_block(Some(&mut second))
            .expect("buffered frame drained before discontinuity");
        assert_eq!(drained.data[4], 0x11);
        assert_eq!(drained.flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert!(second.is_some());

        let after_disc = pkt
            .decode_block(Some(&mut second))
            .expect("first frame after discontinuity");
        assert_eq!(after_disc.data[4], 0x22);
        assert_ne!(after_disc.flags & BLOCK_FLAG_DISCONTINUITY, 0);
        assert_eq!(after_disc.pts, VLC_TICK_0 + 500_000);
    }
}
