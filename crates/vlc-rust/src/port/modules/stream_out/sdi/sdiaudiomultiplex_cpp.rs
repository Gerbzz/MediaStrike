//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIAudioMultiplex.cpp`
//! (and its companion declarations in `SDIAudioMultiplex.hpp`).
//!
//! Upstream provenance:
//! - Original file: `modules/stream_out/sdi/SDIAudioMultiplex.cpp`
//! - Copyright © 2018 VideoLabs, VideoLAN and VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides SDI AES3 audio multiplexing configuration, stream-to-subframe mapping,
//! per-stream AES3 audio buffering, and sample-aligned frame extraction.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of AES3 stereo frames per SDI audio multiplex group.
pub const MAX_AES3_AUDIO_FRAMES: usize = 8;

/// Maximum number of AES3 subframes (channels) per SDI audio multiplex group.
pub const MAX_AES3_AUDIO_SUBFRAMES: usize = MAX_AES3_AUDIO_FRAMES * 2;

/// Nominal SDI audio samples per video frame (`1536 / 4`).
pub const SAMPLES_PER_FRAME: u32 = 1536 / 4;

/// Nominal SDI AES3 audio sample rate (48 kHz).
pub const SDI_AUDIO_SAMPLE_RATE: u32 = 48_000;

/// Audio channel position masks matching `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;

pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_SIDE_LEFT | AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHANS_5_1: u16 =
    AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHAN_FRONT_CENTER | AOUT_CHAN_FRONT_LFE_LEFT;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// 16-bit signed PCM fourcc in little-endian, big-endian, and native byte order.
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

static NEXT_SEQUENCE_ID: AtomicU32 = AtomicU32::new(0);

/// Elementary stream identifier pairing an optional PID/stream ID with a sequence number.
///
/// Mirrors `sdi_sout::StreamID` from `SDIStream.hpp` / `SDIStream.cpp`.
#[derive(Debug, Clone)]
pub struct StreamID {
    pub stream_id: i32,
    pub sequence_id: u32,
}

impl StreamID {
    /// Creates a `StreamID` with an auto-incrementing sequence number.
    pub fn new(stream_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id: NEXT_SEQUENCE_ID.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// Creates a `StreamID` with an explicit stream ID and sequence ID.
    pub fn with_sequence(stream_id: i32, sequence_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id: sequence_id as u32,
        }
    }
}

impl PartialEq for StreamID {
    fn eq(&self, other: &Self) -> bool {
        if self.stream_id == -1 || other.stream_id == -1 {
            self.sequence_id == other.sequence_id
        } else {
            self.stream_id == other.stream_id
        }
    }
}

impl Eq for StreamID {}

impl fmt::Display for StreamID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Stream(")?;
        if self.stream_id > -1 {
            write!(f, "id #{}, ", self.stream_id)?;
        }
        write!(f, "seq {})", self.sequence_id)
    }
}

/// Audio elementary stream format parameters (`audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initializes an `EsFormat` matching `es_format_Init`.
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            audio: AudioFormat::default(),
        }
    }
}

/// Configures channel layout, count, and block alignment on an `EsFormat`.
///
/// Direct port of `ConfigureChannels(unsigned i, es_format_t *fmt)`.
pub fn configure_channels(mut channels: u32, fmt: &mut EsFormat) {
    if channels >= 8 {
        channels = 8;
        fmt.audio.physical_channels = AOUT_CHANS_7_1;
    } else if channels > 2 {
        channels = 6;
        fmt.audio.physical_channels = AOUT_CHANS_5_1;
    } else {
        fmt.audio.physical_channels = AOUT_CHANS_STEREO;
    }
    fmt.audio.channels = channels as u8;
    fmt.audio.blockalign = channels * 16 / 8;
}

/// Index into an AES3 frame's subframes (or an input buffer's interleaved channels).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AES3AudioSubFrameIndex {
    subframeindex: u8,
}

impl Default for AES3AudioSubFrameIndex {
    fn default() -> Self {
        Self {
            subframeindex: MAX_AES3_AUDIO_SUBFRAMES as u8,
        }
    }
}

impl AES3AudioSubFrameIndex {
    /// Creates a subframe index (`>= MAX_AES3_AUDIO_SUBFRAMES` is invalid).
    pub const fn new(v: u8) -> Self {
        Self { subframeindex: v }
    }

    /// Returns the raw numeric subframe index.
    pub const fn index(self) -> u8 {
        self.subframeindex
    }

    /// Returns `true` when the index addresses a valid AES3 subframe slot.
    pub const fn is_valid(self) -> bool {
        (self.subframeindex as usize) < MAX_AES3_AUDIO_SUBFRAMES
    }
}

/// Internal queued-block buffer backing `AES3AudioBuffer`.
#[derive(Debug, Default)]
struct AES3AudioBufferState {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    buffersubframes: u8,
    toconsume: u32,
    codec: VlcFourcc,
}

impl AES3AudioBufferState {
    fn new(subframes: u8) -> Self {
        Self {
            blocks: VecDeque::new(),
            block_offset: 0,
            buffersubframes: subframes,
            toconsume: 0,
            codec: VLC_CODEC_S16N,
        }
    }

    fn frames_to_bytes(&self, f: u32) -> usize {
        (f as usize) * std::mem::size_of::<u16>() * (self.buffersubframes as usize)
    }

    fn frames_to_duration(&self, f: u32) -> VlcTick {
        ((f as i128 * CLOCK_FREQ as i128) / SDI_AUDIO_SAMPLE_RATE as i128) as VlcTick
    }

    fn bytes_to_frames(&self, s: usize) -> u32 {
        let frame_bytes = std::mem::size_of::<u16>() * (self.buffersubframes as usize);
        if frame_bytes == 0 {
            0
        } else {
            (s / frame_bytes) as u32
        }
    }

    fn ticks_duration_to_frames(&self, t: VlcTick) -> u32 {
        if t <= 0 {
            0
        } else {
            ((t as i128 * SDI_AUDIO_SAMPLE_RATE as i128) / CLOCK_FREQ as i128) as u32
        }
    }

    fn buffer_start(&self) -> VlcTick {
        match self.blocks.front() {
            Some(front) if front.pts != VLC_TICK_INVALID => {
                front.pts + self.frames_to_duration(self.bytes_to_frames(self.block_offset))
            }
            _ => VLC_TICK_INVALID,
        }
    }

    fn offset_to_buffer_start(&self, t: VlcTick) -> i64 {
        let bufferstart = self.buffer_start();
        if bufferstart == VLC_TICK_INVALID {
            return 0;
        }
        if t >= bufferstart {
            -(self.ticks_duration_to_frames(t - bufferstart) as i64)
        } else {
            self.ticks_duration_to_frames(bufferstart - t) as i64
        }
    }

    fn remaining_bytes(&self) -> usize {
        let total: usize = self.blocks.iter().map(|b| b.data.len()).sum();
        total.saturating_sub(self.block_offset)
    }

    fn peek_offset_bytes(&self, offset: usize, dst: &mut [u8]) -> bool {
        let mut to_skip = self.block_offset + offset;
        let mut written = 0usize;

        for block in &self.blocks {
            if to_skip >= block.data.len() {
                to_skip -= block.data.len();
                continue;
            }
            let avail = &block.data[to_skip..];
            let take = avail.len().min(dst.len() - written);
            dst[written..written + take].copy_from_slice(&avail[..take]);
            written += take;
            to_skip = 0;
            if written == dst.len() {
                return true;
            }
        }

        written == dst.len()
    }

    fn skip_bytes(&mut self, mut bytes: usize) -> bool {
        while bytes > 0 {
            let Some(front_len) = self.blocks.front().map(|b| b.data.len()) else {
                self.block_offset = 0;
                return false;
            };
            let avail = front_len.saturating_sub(self.block_offset);
            if bytes < avail {
                self.block_offset += bytes;
                return true;
            }
            bytes -= avail;
            self.blocks.pop_front();
            self.block_offset = 0;
        }
        true
    }

    fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
    }

    fn tag_consumed(&mut self, f: u32) {
        debug_assert!(self.toconsume == 0 || self.toconsume == f);
        self.toconsume = f;
    }

    fn flush_consumed(&mut self) {
        if self.toconsume > 0 {
            let bytes = self.frames_to_bytes(self.toconsume);
            if !self.skip_bytes(bytes) {
                self.empty();
            }
            self.toconsume = 0;
        }
    }
}

/// Thread-safe AES3 audio sample bytestream buffer (`sdi_sout::AES3AudioBuffer`).
#[derive(Debug)]
pub struct AES3AudioBuffer {
    state: Mutex<AES3AudioBufferState>,
}

impl AES3AudioBuffer {
    /// Creates an AES3 buffer configured for `subframes` interleaved 16-bit channels.
    pub fn new(subframes: u8) -> Self {
        Self {
            state: Mutex::new(AES3AudioBufferState::new(subframes)),
        }
    }

    /// Updates the interleaved subframe count stored in this buffer.
    pub fn set_sub_frames_count(&self, count: u8) {
        if let Ok(mut st) = self.state.lock() {
            st.buffersubframes = count;
        }
    }

    /// Appends an audio frame block to the buffer.
    pub fn push(&self, frame: VlcFrame) {
        if let Ok(mut st) = self.state.lock() {
            if !frame.data.is_empty() {
                st.blocks.push_back(frame);
            }
        }
    }

    /// Returns the presentation timestamp of the earliest unconsumed sample in the buffer.
    pub fn buffer_start(&self) -> VlcTick {
        self.state
            .lock()
            .map(|st| st.buffer_start())
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Computes how many virtual samples are available starting at `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let Ok(st) = self.state.lock() else {
            return 0;
        };
        if st.buffer_start() == VLC_TICK_INVALID {
            return 0;
        }
        let mut samples = st.bytes_to_frames(st.remaining_bytes());
        let offset = st.offset_to_buffer_start(from);
        if offset > 0 {
            samples = samples.saturating_add(offset as u32);
        } else if offset < 0 {
            let neg = (-offset) as u32;
            samples = samples.saturating_sub(neg);
        }
        samples
    }

    /// Computes aligned interleave length in samples for non-PCM codecs, or `wanted` for `S16N`.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let Ok(st) = self.state.lock() else {
            return wanted;
        };
        if st.codec == VLC_CODEC_S16N {
            return wanted;
        }
        let Some(front) = st.blocks.front() else {
            return wanted;
        };
        let samples = st.bytes_to_frames(front.data.len().saturating_sub(st.block_offset));
        let offset_samples = st.offset_to_buffer_start(from);
        if offset_samples > 0 {
            offset_samples as u32
        } else {
            samples
        }
    }

    /// Copies `count` 16-bit samples from `src_channel_idx` at `from` into interleaved `dst`.
    pub fn read(
        &self,
        dst: &mut [u8],
        mut count: u32,
        from: VlcTick,
        dst_subframe_idx: AES3AudioSubFrameIndex,
        src_channel_idx: AES3AudioSubFrameIndex,
        dst_frames_width: u32,
    ) -> u32 {
        let Ok(st) = self.state.lock() else {
            return 0;
        };
        if !src_channel_idx.is_valid() || src_channel_idx.index() >= st.buffersubframes {
            return 0;
        }

        let offset = st.offset_to_buffer_start(from);
        if offset.abs() >= count as i64 {
            return 0;
        }

        let mut dstpad = 0u32;
        let mut skip = 0u32;
        if offset > 0 {
            dstpad = offset as u32;
            count -= offset as u32;
        } else if offset < 0 {
            skip = (-offset) as u32;
            count = (count as i64 + offset) as u32;
        }

        let sample_size = std::mem::size_of::<u16>();
        let mut sample_buf = [0u8; 2];
        for i in 0..count {
            let src_offset = sample_size
                * ((i + skip) as usize * st.buffersubframes as usize
                    + src_channel_idx.index() as usize);
            let dst_offset = sample_size
                * ((i + dstpad) as usize * 2 * dst_frames_width as usize
                    + dst_subframe_idx.index() as usize);
            if dst_offset + sample_size <= dst.len()
                && st.peek_offset_bytes(src_offset, &mut sample_buf)
            {
                dst[dst_offset..dst_offset + sample_size].copy_from_slice(&sample_buf);
            }
        }

        0
    }

    /// Marks `frames` starting at `from` as virtually consumed pending `flush_consumed`.
    pub fn tag_virtual_consumed(&self, from: VlcTick, mut frames: u32) {
        let Ok(mut st) = self.state.lock() else {
            return;
        };
        if st.buffer_start() == VLC_TICK_INVALID {
            frames = 0;
        } else {
            let offset = st.offset_to_buffer_start(from);
            if offset > 0 {
                let pos = offset as u32;
                frames = frames.saturating_sub(pos);
            } else if offset < 0 {
                let neg = (-offset) as u32;
                if neg > frames {
                    frames = 0;
                } else {
                    frames -= neg;
                }
            }
        }
        st.tag_consumed(frames);
    }

    /// Flushes previously tagged consumed samples from the front of the buffer.
    pub fn flush_consumed(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.flush_consumed();
        }
    }

    /// Advances the buffer forward to timestamp `t`, discarding earlier samples.
    pub fn forward_to(&self, t: VlcTick) {
        if let Ok(mut st) = self.state.lock() {
            let start = st.buffer_start();
            if start == VLC_TICK_INVALID || t <= start {
                return;
            }
            let frames = st.ticks_duration_to_frames(t - start);
            st.tag_consumed(frames);
            st.flush_consumed();
        }
    }

    /// Sets the fourcc codec stored in this buffer.
    pub fn set_codec(&self, codec: VlcFourcc) {
        if let Ok(mut st) = self.state.lock() {
            st.codec = codec;
        }
    }

    /// Returns the fourcc codec stored in this buffer.
    pub fn codec(&self) -> VlcFourcc {
        self.state
            .lock()
            .map(|st| st.codec)
            .unwrap_or(VLC_CODEC_S16N)
    }
}

/// Abstract stream output buffer contract (`sdi_sout::AbstractStreamOutputBuffer`).
pub trait AbstractStreamOutputBuffer {
    fn flush_queued(&mut self);
    fn enqueue(&mut self, frame: VlcFrame);
    fn dequeue(&mut self) -> Option<VlcFrame>;
    fn drain(&mut self);
    fn is_eos(&self) -> bool;
}

/// Audio multiplex buffer combining an `AES3AudioBuffer` with stream EOS drain state.
///
/// Direct port of `sdi_sout::SDIAudioMultiplexBuffer`.
#[derive(Debug)]
pub struct SDIAudioMultiplexBuffer {
    pub aes3: AES3AudioBuffer,
    draining: bool,
}

impl SDIAudioMultiplexBuffer {
    /// Constructs a stereo (2-subframe) `SDIAudioMultiplexBuffer`.
    pub fn new() -> Self {
        Self {
            aes3: AES3AudioBuffer::new(2),
            draining: false,
        }
    }

    /// Updates the subframe count on the underlying AES3 buffer.
    pub fn set_sub_frames_count(&self, count: u8) {
        self.aes3.set_sub_frames_count(count);
    }

    /// Returns the earliest buffered timestamp.
    pub fn buffer_start(&self) -> VlcTick {
        self.aes3.buffer_start()
    }
}

impl Default for SDIAudioMultiplexBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl AbstractStreamOutputBuffer for SDIAudioMultiplexBuffer {
    fn flush_queued(&mut self) {}

    fn enqueue(&mut self, frame: VlcFrame) {
        self.aes3.push(frame);
    }

    fn dequeue(&mut self) -> Option<VlcFrame> {
        None
    }

    fn drain(&mut self) {
        self.draining = true;
    }

    fn is_eos(&self) -> bool {
        self.draining && self.aes3.buffer_start() == VLC_TICK_INVALID
    }
}

/// Mapping between an input elementary stream ID, its output format, buffer, and assigned AES3 slots.
#[derive(Debug)]
pub struct Mapping {
    pub id: StreamID,
    pub fmt: EsFormat,
    pub decode: bool,
    pub buffer: Arc<Mutex<SDIAudioMultiplexBuffer>>,
    pub subframesslots: Vec<u8>,
}

impl Mapping {
    /// Creates a default 48 kHz 16-bit stereo `Mapping` for `id`.
    pub fn new(id: StreamID) -> Self {
        let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
        fmt.audio.format = VLC_CODEC_S16N;
        fmt.audio.rate = SDI_AUDIO_SAMPLE_RATE;
        fmt.audio.bitspersample = 16;
        configure_channels(2, &mut fmt);
        Self {
            id,
            fmt,
            decode: true,
            buffer: Arc::new(Mutex::new(SDIAudioMultiplexBuffer::new())),
            subframesslots: Vec::new(),
        }
    }
}

/// Parsed VLC configuration chain option `(name, optional value)`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ChainOption {
    name: String,
    value: Option<String>,
}

/// Parses one segment of a VLC `config_ChainCreate` string (`name{opt1,opt2=val}:rest`).
fn parse_chain_create(input: &str) -> (Option<String>, Vec<ChainOption>, Option<&str>) {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return (None, Vec::new(), None);
    }

    let name_end = trimmed
        .find(|c: char| matches!(c, '{' | ':' | ' ' | '\t' | '\r' | '\n'))
        .unwrap_or(trimmed.len());
    let name = trimmed[..name_end].to_string();
    let mut rest = trimmed[name_end..].trim_start();
    let mut options = Vec::new();

    if let Some(after_brace) = rest.strip_prefix('{') {
        let (parsed_opts, remaining) = parse_chain_options(after_brace);
        options = parsed_opts;
        rest = remaining.trim_start();
    }

    let next = rest.strip_prefix(':');
    (Some(name), options, next)
}

/// Extracts `{opt, key=val, ...}` options up to the matching `}` (matching `config_ChainParseOptions`).
fn parse_chain_options(mut s: &str) -> (Vec<ChainOption>, &str) {
    let mut options = Vec::new();
    loop {
        s = s.trim_start();
        if s.is_empty() {
            return (options, s);
        }
        if let Some(after) = s.strip_prefix('}') {
            return (options, after);
        }

        let name_end = s
            .find(|c: char| matches!(c, '=' | ',' | '{' | '}' | ' ' | '\t'))
            .unwrap_or(s.len());

        if name_end == 0 {
            if let Some(after_comma) = s.strip_prefix(',') {
                s = after_comma;
                continue;
            }
            if let Some(after_close) = s.strip_prefix('}') {
                return (options, after_close);
            }
            // Skip unexpected single character to avoid stalling.
            let mut chars = s.chars();
            chars.next();
            s = chars.as_str();
            continue;
        }

        let opt_name = s[..name_end].to_string();
        s = s[name_end..].trim_start();

        let opt_value = if s.starts_with('=') || s.starts_with('{') {
            let (val, next_s) = parse_chain_value(s);
            s = next_s.trim_start();
            val
        } else {
            None
        };

        options.push(ChainOption {
            name: opt_name,
            value: opt_value,
        });

        if let Some(after_comma) = s.strip_prefix(',') {
            s = after_comma;
        } else if let Some(after_close) = s.strip_prefix('}') {
            return (options, after_close);
        } else {
            return (options, s);
        }
    }
}

/// Extracts an option value after `=` or `{...}` until `,` or `}`.
fn parse_chain_value(mut s: &str) -> (Option<String>, &str) {
    let keep_brackets = s.starts_with('{');
    if let Some(after_eq) = s.strip_prefix('=') {
        s = after_eq;
    }

    let bytes = s.as_bytes();
    let mut i = 0usize;
    if i < bytes.len() && (bytes[i] == b'\'' || bytes[i] == b'"' || bytes[i] == b'{') {
        let close = if bytes[i] == b'{' { b'}' } else { bytes[i] };
        i += 1;
        let mut depth = 1usize;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if close == b'}' && bytes[i] == b'{' {
                depth += 1;
            } else if bytes[i] == close {
                depth -= 1;
                if depth == 0 {
                    i += 1;
                    break;
                }
            }
            i += 1;
        }
        let raw = s[..i].trim();
        let val = if !keep_brackets && raw.len() >= 2 {
            let inner = &raw[1..raw.len() - 1];
            if inner.is_empty() {
                None
            } else {
                Some(unescape_chain_value(inner))
            }
        } else if raw.is_empty() {
            None
        } else {
            Some(unescape_chain_value(raw))
        };
        (val, &s[i..])
    } else {
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
                continue;
            }
            if bytes[i] == b',' || bytes[i] == b'}' {
                break;
            }
            i += 1;
        }
        let trimmed = s[..i].trim();
        let val = if trimmed.is_empty() {
            None
        } else {
            Some(unescape_chain_value(trimmed))
        };
        (val, &s[i..])
    }
}

fn unescape_chain_value(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if let Some(next) = chars.next() {
                out.push(next);
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// SDI audio multiplexing configuration (`sdi_sout::SDIAudioMultiplexConfig`).
#[derive(Debug)]
pub struct SDIAudioMultiplexConfig {
    mappings: Vec<Mapping>,
    subframeslotbitmap: u32,
    framewidth: u8,
    accept_any: bool,
}

impl SDIAudioMultiplexConfig {
    /// Creates an `SDIAudioMultiplexConfig` sized for `channels` SDI audio channels.
    ///
    /// Frame width is 8 AES3 pairs when `channels > 8`, 4 pairs when `channels > 2`, else 1 pair.
    pub fn new(channels: u8) -> Self {
        let framewidth = if channels > 8 {
            8
        } else if channels > 2 {
            4
        } else {
            1
        };
        Self {
            mappings: Vec::new(),
            subframeslotbitmap: 0,
            framewidth,
            accept_any: true,
        }
    }

    /// Returns whether the stream identified by `id` should be decoded (false for embed passthrough).
    pub fn decode(&self, id: &StreamID) -> bool {
        self.get_mapping_by_id(id)
            .map(|m| m.decode)
            .unwrap_or(true)
    }

    /// Returns `true` if subframe slot `i` is already assigned.
    pub fn sub_frame_slot_used(&self, i: u8) -> bool {
        (i as u32) < 32 && ((1u32 << i) & self.subframeslotbitmap) != 0
    }

    /// Marks subframe slot `i` as occupied.
    pub fn set_sub_frame_slot_used(&mut self, i: u8) {
        if (i as u32) < 32 {
            self.subframeslotbitmap |= 1u32 << i;
        }
    }

    /// Returns the number of multiplexed AES3 stereo frames (`framewidth`).
    pub const fn get_multiplexed_frames_count(&self) -> u8 {
        self.framewidth
    }

    /// Returns whether unassigned streams are automatically accepted (`only` disables this).
    pub const fn accepts_any(&self) -> bool {
        self.accept_any
    }

    /// Parses a VLC `--sdi-audio` configuration chain string.
    ///
    /// Supports `only`, `#pid{...}`, `seq{...}`, `embed`, `chans=N`, and explicit subframe slot lists.
    pub fn parse_configuration(&mut self, psz: &str) {
        let mut cursor = Some(psz);
        while let Some(current) = cursor {
            let (name_opt, options, next) = parse_chain_create(current);
            if let Some(name) = name_opt {
                if name == "only" {
                    self.accept_any = false;
                } else {
                    let mut i_id: i32 = -1;
                    let mut i_seqid: i32 = -1;
                    let (is_pid, num_str) = if let Some(stripped) = name.strip_prefix('#') {
                        (true, stripped)
                    } else {
                        (false, name.as_str())
                    };
                    if !num_str.is_empty() {
                        if let Ok(val) = num_str.parse::<i32>() {
                            if is_pid {
                                i_id = val;
                            } else {
                                i_seqid = val;
                            }
                        }
                    }

                    if i_id != -1 || i_seqid != -1 {
                        let mut b_embed = false;
                        let mut i_reserved_chans: i32 = 0;
                        let mut subframeslots: Vec<u8> = Vec::new();

                        for opt in &options {
                            if opt.name == "embed" {
                                b_embed = true;
                            } else if opt.name == "chans" && subframeslots.is_empty() {
                                if let Some(val_str) = &opt.value {
                                    if let Ok(val) = val_str.parse::<i32>() {
                                        i_reserved_chans = val;
                                    }
                                }
                            } else if i_reserved_chans == 0 {
                                if let Ok(slot) = opt.name.parse::<i32>() {
                                    if slot >= 0
                                        && (slot as usize) < MAX_AES3_AUDIO_SUBFRAMES
                                        && (slot as usize) < 2 * (self.framewidth as usize)
                                        && !subframeslots.contains(&(slot as u8))
                                    {
                                        subframeslots.push(slot as u8);
                                    }
                                }
                            }
                        }

                        let sid = StreamID::with_sequence(i_id, i_seqid);
                        if b_embed {
                            let _ = self.add_mapping_embed(&sid, Vec::new());
                        } else if subframeslots.is_empty() && i_reserved_chans > 0 {
                            let _ = self.add_mapping_channels(&sid, i_reserved_chans as usize);
                        } else if !subframeslots.is_empty() {
                            let _ = self.add_mapping_slots(&sid, subframeslots);
                        }
                    }
                }
            }
            cursor = next;
        }
    }

    /// Returns available subframe slot indices; when `aligned` is true, trims leading slots until
    /// an aligned even/odd stereo pair `(2k, 2k+1)` starts the list.
    pub fn get_free_sub_frame_slots(&self, aligned: bool) -> Vec<u8> {
        let mut slots = Vec::new();
        for i in 0..(self.get_multiplexed_frames_count() * 2) {
            if !self.sub_frame_slot_used(i) {
                slots.push(i);
            }
        }

        if aligned {
            while slots.len() >= 2 {
                if (slots[0] & 1) == 0 && slots[1] == slots[0] + 1 {
                    break;
                }
                slots.remove(0);
            }
        }

        slots
    }

    /// Returns the subframe slots configured for `id`, or an empty `Vec` if unmapped.
    pub fn get_configured_slots(&self, id: &StreamID) -> Vec<u8> {
        self.get_mapping_by_id(id)
            .map(|m| m.subframesslots.clone())
            .unwrap_or_default()
    }

    /// Maps an incoming stream according to `fmt->audio.i_channels` if `accept_any` is enabled.
    pub fn add_mapping_from_fmt(&mut self, id: &StreamID, fmt: &EsFormat) -> bool {
        if fmt.audio.channels == 0 || !self.accept_any {
            return false;
        }
        self.add_mapping_channels(id, fmt.audio.channels as usize)
    }

    /// Allocates `channels` free subframe slots for `id`.
    fn add_mapping_channels(&mut self, id: &StreamID, channels: usize) -> bool {
        let mut slots = self.get_free_sub_frame_slots(false);
        if slots.len() < channels {
            return false;
        }
        slots.truncate(channels);
        self.add_mapping_slots(id, slots)
    }

    /// Maps a stream in passthrough/embed mode using an aligned 2-subframe pair.
    pub fn add_mapping_embed(&mut self, id: &StreamID, mut slots: Vec<u8>) -> bool {
        if slots.is_empty() {
            slots = self.get_free_sub_frame_slots(true);
        }
        if slots.len() < 2 {
            return false;
        }
        slots.truncate(2);
        let ok = self.add_mapping_slots(id, slots);
        if ok {
            if let Some(m) = self.get_mapping_by_id_mut(id) {
                m.decode = false;
            }
        }
        ok
    }

    /// Registers a mapping from `id` to explicit `subframeslots`.
    pub fn add_mapping_slots(&mut self, id: &StreamID, subframeslots: Vec<u8>) -> bool {
        if self.mappings.iter().any(|m| &m.id == id) {
            return false;
        }
        if subframeslots.iter().any(|&s| self.sub_frame_slot_used(s)) {
            return false;
        }

        let mut assoc = Mapping::new(id.clone());
        assoc.subframesslots = subframeslots.clone();
        self.mappings.push(assoc);

        for slot in subframeslots {
            self.set_sub_frame_slot_used(slot);
        }
        true
    }

    fn get_mapping_by_id(&self, id: &StreamID) -> Option<&Mapping> {
        self.mappings.iter().find(|m| &m.id == id)
    }

    fn get_mapping_by_id_mut(&mut self, id: &StreamID) -> Option<&mut Mapping> {
        self.mappings.iter_mut().find(|m| &m.id == id)
    }

    /// Computes how many audio sample frames fit in a multiplexed block of `s` bytes.
    pub fn get_max_samples_for_block_size(&self, s: usize) -> usize {
        let denom = 2 * std::mem::size_of::<u16>() * (self.get_multiplexed_frames_count() as usize);
        if denom == 0 {
            0
        } else {
            s / denom
        }
    }

    /// Returns a shared handle to the multiplex buffer assigned to `id`.
    pub fn get_buffer_for_stream(
        &self,
        id: &StreamID,
    ) -> Option<Arc<Mutex<SDIAudioMultiplexBuffer>>> {
        self.get_mapping_by_id(id).map(|m| Arc::clone(&m.buffer))
    }

    /// Returns the configured output elementary stream format for `id`.
    pub fn get_configuration_for_stream(&self, id: &StreamID) -> Option<&EsFormat> {
        self.get_mapping_by_id(id).map(|m| &m.fmt)
    }

    /// Updates a mapping's output format and buffer subframe count from the real decoded ES format.
    pub fn update_from_real_es_config(
        &mut self,
        id: &StreamID,
        fmt: &EsFormat,
    ) -> Option<&EsFormat> {
        let mapping = self.get_mapping_by_id_mut(id)?;
        if mapping.subframesslots.len() > 2 && fmt.audio.channels > 2 {
            configure_channels(fmt.audio.channels as u32, &mut mapping.fmt);
        }
        if let Ok(buf) = mapping.buffer.lock() {
            buf.set_sub_frames_count(mapping.fmt.audio.channels);
        }
        Some(&mapping.fmt)
    }
}

/// Source binding a single AES3 subframe slot to a specific channel inside an `SDIAudioMultiplexBuffer`.
#[derive(Debug, Clone, Default)]
pub struct AES3AudioSubFrameSource {
    buffer: Option<Arc<Mutex<SDIAudioMultiplexBuffer>>>,
    buffer_subframe_idx: AES3AudioSubFrameIndex,
}

impl AES3AudioSubFrameSource {
    /// Creates an unbound (available) subframe source.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Binds a subframe source to `buffer` reading from `idx`.
    pub fn new(
        buffer: Arc<Mutex<SDIAudioMultiplexBuffer>>,
        idx: AES3AudioSubFrameIndex,
    ) -> Self {
        Self {
            buffer: Some(buffer),
            buffer_subframe_idx: idx,
        }
    }

    /// Returns `true` when this subframe slot is unbound and available for assignment.
    pub fn available(&self) -> bool {
        self.buffer.is_none()
    }

    /// Returns the buffer start time of the bound buffer, or `VLC_TICK_INVALID` if unbound.
    pub fn buffer_start_time(&self) -> VlcTick {
        match &self.buffer {
            None => VLC_TICK_INVALID,
            Some(buf) => buf
                .lock()
                .map(|b| b.aes3.buffer_start())
                .unwrap_or(VLC_TICK_INVALID),
        }
    }

    /// Copies `count` samples starting at `from` into `dst` at `dst_subframe_idx`.
    pub fn copy(
        &self,
        dst: &mut [u8],
        count: u32,
        from: VlcTick,
        dst_subframe_idx: AES3AudioSubFrameIndex,
        width_in_frames: u32,
    ) -> u32 {
        let Some(buf) = &self.buffer else {
            return 0;
        };
        buf.lock()
            .map(|b| {
                b.aes3.read(
                    dst,
                    count,
                    from,
                    dst_subframe_idx,
                    self.buffer_subframe_idx,
                    width_in_frames,
                )
            })
            .unwrap_or(0)
    }

    /// Flushes consumed samples on the bound buffer.
    pub fn flush_consumed(&self) {
        if let Some(buf) = &self.buffer {
            if let Ok(b) = buf.lock() {
                b.aes3.flush_consumed();
            }
        }
    }

    /// Tags `count` samples from `from` as consumed on the bound buffer.
    pub fn tag_virtual_consumed(&self, from: VlcTick, count: u32) {
        if let Some(buf) = &self.buffer {
            if let Ok(b) = buf.lock() {
                b.aes3.tag_virtual_consumed(from, count);
            }
        }
    }

    /// Advances the bound buffer to `t`.
    pub fn forward_to(&self, t: VlcTick) {
        if let Some(buf) = &self.buffer {
            if let Ok(b) = buf.lock() {
                b.aes3.forward_to(t);
            }
        }
    }

    /// Returns available virtual samples starting at `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let Some(buf) = &self.buffer else {
            return 0;
        };
        buf.lock()
            .map(|b| b.aes3.available_virtual_samples(from))
            .unwrap_or(0)
    }

    /// Returns aligned interleave sample count for `wanted` samples starting at `from`.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let Some(buf) = &self.buffer else {
            return 0;
        };
        buf.lock()
            .map(|b| b.aes3.aligned_interleave_in_samples(from, wanted))
            .unwrap_or(0)
    }

    /// Returns the codec fourcc of the bound buffer, or default (`0`) if unbound.
    pub fn codec(&self) -> VlcFourcc {
        let Some(buf) = &self.buffer else {
            return VlcFourcc::default();
        };
        buf.lock()
            .map(|b| b.aes3.codec())
            .unwrap_or_default()
    }
}

/// Pair of AES3 subframe sources (`subframe0`, `subframe1`) forming one stereo AES3 frame.
#[derive(Debug, Clone, Default)]
pub struct AES3AudioFrameSource {
    pub subframe0: AES3AudioSubFrameSource,
    pub subframe1: AES3AudioSubFrameSource,
}

impl AES3AudioFrameSource {
    /// Returns the earliest valid buffer start time across both subframes.
    pub fn buffer_start_time(&self) -> VlcTick {
        let ret0 = self.subframe0.buffer_start_time();
        let ret1 = self.subframe1.buffer_start_time();
        if ret0 == VLC_TICK_INVALID {
            ret1
        } else if ret1 == VLC_TICK_INVALID || ret1 > ret0 {
            ret0
        } else {
            ret1
        }
    }

    /// Computes sample count from `buffer_start_time()` up to `t`.
    pub fn samples_up_to_time(&self, t: VlcTick) -> u32 {
        let diff = t - self.buffer_start_time();
        if diff <= 0 {
            0
        } else {
            (diff / (SDI_AUDIO_SAMPLE_RATE as i64 * 2 * 2)) as u32
        }
    }

    /// Returns available virtual samples across the bound subframes of this AES3 pair.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        if !self.subframe0.available() && !self.subframe1.available() {
            self.subframe0
                .available_virtual_samples(from)
                .min(self.subframe1.available_virtual_samples(from))
        } else if self.subframe1.available() {
            self.subframe0.available_virtual_samples(from)
        } else {
            self.subframe1.available_virtual_samples(from)
        }
    }

    /// Returns aligned interleave sample count across both subframes.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let mut a0 = wanted;
        let mut a1 = wanted;
        if !self.subframe0.available() {
            a0 = self.subframe0.aligned_interleave_in_samples(from, wanted);
        }
        if !self.subframe1.available() {
            a1 = self.subframe1.aligned_interleave_in_samples(from, wanted);
        }
        a0.max(a1)
    }

    pub fn flush_consumed(&self) {
        self.subframe0.flush_consumed();
        self.subframe1.flush_consumed();
    }

    pub fn tag_virtual_consumed(&self, from: VlcTick, samples: u32) {
        self.subframe0.tag_virtual_consumed(from, samples);
        self.subframe1.tag_virtual_consumed(from, samples);
    }

    pub fn forward_to(&self, t: VlcTick) {
        self.subframe0.forward_to(t);
        self.subframe1.forward_to(t);
    }
}

/// SDI AES3 audio multiplexer (`sdi_sout::SDIAudioMultiplex`).
#[derive(Debug)]
pub struct SDIAudioMultiplex {
    pub config: SDIAudioMultiplexConfig,
    pub head: VlcTick,
    framesources: [AES3AudioFrameSource; MAX_AES3_AUDIO_FRAMES],
}

impl SDIAudioMultiplex {
    /// Creates a new `SDIAudioMultiplex` configured for `channels` audio channels.
    pub fn new(channels: u8) -> Self {
        Self {
            config: SDIAudioMultiplexConfig::new(channels),
            head: VLC_TICK_INVALID,
            framesources: std::array::from_fn(|_| AES3AudioFrameSource::default()),
        }
    }

    /// Returns the minimum available virtual sample count across all active frame sources.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let mut samples = u32::MAX;
        for fs in &self.framesources {
            if fs.subframe0.available() && fs.subframe1.available() {
                continue;
            }
            samples = samples.min(fs.available_virtual_samples(from));
        }
        if samples < u32::MAX {
            samples
        } else {
            0
        }
    }

    /// Returns the aligned interleave sample count bounded by `wanted` across all bound subframes.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let mut align = wanted;
        for fs in &self.framesources {
            if !fs.subframe0.available() {
                align = align.min(fs.subframe0.aligned_interleave_in_samples(from, wanted));
            }
            if !fs.subframe1.available() {
                align = align.min(fs.subframe1.aligned_interleave_in_samples(from, wanted));
            }
        }
        align
    }

    /// Returns the earliest buffer start timestamp across all active frame sources.
    pub fn buffer_start(&self) -> VlcTick {
        let mut start = VLC_TICK_INVALID;
        for fs in &self.framesources {
            if fs.subframe0.available() && fs.subframe1.available() {
                continue;
            }
            let t = fs.buffer_start_time();
            if start == VLC_TICK_INVALID || (t != VLC_TICK_INVALID && t < start) {
                start = t;
            }
        }
        start
    }

    /// Returns a bitfield of free (unbound) subframe slots across all `MAX_AES3_AUDIO_FRAMES`.
    pub fn get_free_sub_frame_slots(&self) -> u32 {
        let mut bitfield = 0u32;
        for (i, source) in self.framesources.iter().enumerate() {
            if source.subframe0.available() {
                bitfield |= 1u32 << (i * 2);
            }
            if source.subframe1.available() {
                bitfield |= 1u32 << (i * 2 + 1);
            }
        }
        bitfield
    }

    /// Binds subframe slot `n` (`< MAX_AES3_AUDIO_SUBFRAMES`) to `buf` at channel index `idx`.
    pub fn set_sub_frame_source(
        &mut self,
        n: u8,
        buf: Arc<Mutex<SDIAudioMultiplexBuffer>>,
        idx: AES3AudioSubFrameIndex,
    ) -> VlcResult<()> {
        if (n as usize) >= MAX_AES3_AUDIO_SUBFRAMES {
            return Err(VlcError::InvalidArg(format!(
                "subframe slot {n} exceeds MAX_AES3_AUDIO_SUBFRAMES ({MAX_AES3_AUDIO_SUBFRAMES})"
            )));
        }
        let frame = &mut self.framesources[(n / 2) as usize];
        let slot = if (n & 1) != 0 {
            &mut frame.subframe1
        } else {
            &mut frame.subframe0
        };
        if !slot.available() {
            return Err(VlcError::InvalidArg(format!(
                "subframe slot {n} is already assigned"
            )));
        }
        *slot = AES3AudioSubFrameSource::new(buf, idx);
        Ok(())
    }

    /// Formats a debug snapshot of `head`, `buffer_start()`, and bound subframe timestamps.
    pub fn debug_summary(&self) -> String {
        use std::fmt::Write;
        let mut out = format!(
            "Multiplex: head {} bufferstart() {}",
            self.head,
            self.buffer_start()
        );
        for (i, source) in self.framesources.iter().enumerate() {
            if !source.subframe0.available() {
                let _ = write!(
                    out,
                    "\n [{}.0] bufferstart() {}",
                    i,
                    source.subframe0.buffer_start_time()
                );
            }
            if !source.subframe1.available() {
                let _ = write!(
                    out,
                    "\n [{}.1] bufferstart() {}",
                    i,
                    source.subframe1.buffer_start_time()
                );
            }
        }
        out
    }

    /// Extracts and interleaves `samples` audio frames across all active AES3 subframes.
    pub fn extract(&mut self, samples: u32) -> Option<VlcFrame> {
        let mut start = self.buffer_start();
        let interleaved_frames = self.config.get_multiplexed_frames_count() as usize;

        // Ensure we never roll back due to late FIFO arrival
        if self.head != VLC_TICK_INVALID {
            if start < self.head {
                for fs in &self.framesources {
                    fs.forward_to(self.head);
                }
            }
            start = self.head;
        }

        let byte_len = interleaved_frames * 2 * std::mem::size_of::<u16>() * (samples as usize);
        let mut frame = VlcFrame::new(vec![0u8; byte_len]);
        frame.pts = start;
        frame.dts = start;
        frame.nb_samples = samples;

        for (i, source) in self.framesources.iter().enumerate() {
            let ahead = source.available_virtual_samples(start);
            if ahead == 0 {
                continue;
            }
            source.subframe0.copy(
                &mut frame.data,
                samples,
                start,
                AES3AudioSubFrameIndex::new((i * 2) as u8),
                interleaved_frames as u32,
            );
            source.subframe1.copy(
                &mut frame.data,
                samples,
                start,
                AES3AudioSubFrameIndex::new((i * 2 + 1) as u8),
                interleaved_frames as u32,
            );
        }

        for fs in &self.framesources {
            fs.tag_virtual_consumed(start, samples);
        }
        for fs in &self.framesources {
            fs.flush_consumed();
        }

        self.head = self.buffer_start();

        Some(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_framewidth_slots_and_embed() {
        assert_eq!(SDIAudioMultiplexConfig::new(2).get_multiplexed_frames_count(), 1);
        assert_eq!(SDIAudioMultiplexConfig::new(6).get_multiplexed_frames_count(), 4);
        assert_eq!(SDIAudioMultiplexConfig::new(16).get_multiplexed_frames_count(), 8);

        let mut cfg = SDIAudioMultiplexConfig::new(4);
        assert_eq!(cfg.get_multiplexed_frames_count(), 4);
        assert_eq!(cfg.get_free_sub_frame_slots(false), vec![0, 1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(cfg.get_max_samples_for_block_size(1600), 100);

        let s_mono = StreamID::with_sequence(10, 0);
        assert!(cfg.add_mapping_slots(&s_mono, vec![0]));
        assert!(cfg.sub_frame_slot_used(0));
        assert!(!cfg.sub_frame_slot_used(1));
        assert!(cfg.decode(&s_mono));

        // Aligned embed skips odd slot 1 and takes aligned pair [2, 3].
        let s_embed = StreamID::with_sequence(20, 1);
        assert!(cfg.add_mapping_embed(&s_embed, Vec::new()));
        assert_eq!(cfg.get_configured_slots(&s_embed), vec![2, 3]);
        assert!(!cfg.decode(&s_embed));
    }

    #[test]
    fn test_parse_configuration_chain() {
        let mut cfg = SDIAudioMultiplexConfig::new(8);
        cfg.parse_configuration("only:#101{embed}:#102{chans=4}:0{6,7}");

        assert!(!cfg.accepts_any());

        let pid101 = StreamID::with_sequence(101, -1);
        assert!(!cfg.decode(&pid101));
        assert_eq!(cfg.get_configured_slots(&pid101), vec![0, 1]);

        let pid102 = StreamID::with_sequence(102, -1);
        assert!(cfg.decode(&pid102));
        assert_eq!(cfg.get_configured_slots(&pid102), vec![2, 3, 4, 5]);

        let seq0 = StreamID::with_sequence(-1, 0);
        assert!(cfg.decode(&seq0));
        assert_eq!(cfg.get_configured_slots(&seq0), vec![6, 7]);

        // Unlisted stream rejected when "only" is set
        let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
        fmt.audio.channels = 2;
        assert!(!cfg.add_mapping_from_fmt(&StreamID::with_sequence(999, 5), &fmt));
    }

    #[test]
    fn test_configure_channels_and_real_es_update() {
        let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
        configure_channels(6, &mut fmt);
        assert_eq!(fmt.audio.channels, 6);
        assert_eq!(fmt.audio.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(fmt.audio.blockalign, 12);

        configure_channels(10, &mut fmt);
        assert_eq!(fmt.audio.channels, 8);
        assert_eq!(fmt.audio.physical_channels, AOUT_CHANS_7_1);
        assert_eq!(fmt.audio.blockalign, 16);

        let mut cfg = SDIAudioMultiplexConfig::new(8);
        let sid = StreamID::with_sequence(50, 0);
        assert!(cfg.add_mapping_slots(&sid, vec![0, 1, 2, 3, 4, 5]));
        let mut real_fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
        real_fmt.audio.channels = 6;
        let updated = cfg.update_from_real_es_config(&sid, &real_fmt).unwrap();
        assert_eq!(updated.audio.channels, 6);
        assert_eq!(updated.audio.physical_channels, AOUT_CHANS_5_1);
    }

    #[test]
    fn test_multiplex_extract_and_eos() {
        let mut mux = SDIAudioMultiplex::new(4); // framewidth = 4 (8 subframes)
        let sid0 = StreamID::with_sequence(1, 0);
        let sid1 = StreamID::with_sequence(2, 1);

        let mut fmt = EsFormat::init(EsCategory::Audio, VLC_CODEC_S16N);
        fmt.audio.channels = 2;
        assert!(mux.config.add_mapping_from_fmt(&sid0, &fmt));
        assert!(mux.config.add_mapping_from_fmt(&sid1, &fmt));

        let buf0 = mux.config.get_buffer_for_stream(&sid0).unwrap();
        let buf1 = mux.config.get_buffer_for_stream(&sid1).unwrap();

        mux.set_sub_frame_source(0, Arc::clone(&buf0), AES3AudioSubFrameIndex::new(0))
            .unwrap();
        mux.set_sub_frame_source(1, Arc::clone(&buf0), AES3AudioSubFrameIndex::new(1))
            .unwrap();
        mux.set_sub_frame_source(2, Arc::clone(&buf1), AES3AudioSubFrameIndex::new(0))
            .unwrap();
        mux.set_sub_frame_source(3, Arc::clone(&buf1), AES3AudioSubFrameIndex::new(1))
            .unwrap();

        // Push 2 stereo samples to each stream at VLC_TICK_0
        let mut f0 = VlcFrame::new(vec![
            0x11, 0x00, 0x22, 0x00, // sample 0: ch0=0x0011, ch1=0x0022
            0x33, 0x00, 0x44, 0x00, // sample 1: ch0=0x0033, ch1=0x0044
        ]);
        f0.pts = VLC_TICK_0;
        buf0.lock().unwrap().enqueue(f0);

        let mut f1 = VlcFrame::new(vec![
            0xAA, 0x00, 0xBB, 0x00, // sample 0: ch0=0x00AA, ch1=0x00BB
            0xCC, 0x00, 0xDD, 0x00, // sample 1: ch0=0x00CC, ch1=0x00DD
        ]);
        f1.pts = VLC_TICK_0;
        buf1.lock().unwrap().enqueue(f1);

        assert_eq!(mux.buffer_start(), VLC_TICK_0);
        assert_eq!(mux.available_virtual_samples(VLC_TICK_0), 2);

        let out = mux.extract(2).unwrap();
        assert_eq!(out.pts, VLC_TICK_0);
        assert_eq!(out.nb_samples, 2);
        // 4 AES3 frames * 2 subframes * 2 bytes * 2 samples = 32 bytes
        assert_eq!(out.data.len(), 32);
        // Sample 0 slots 0..4
        assert_eq!(&out.data[0..8], &[0x11, 0x00, 0x22, 0x00, 0xAA, 0x00, 0xBB, 0x00]);
        // Sample 1 slots 0..4 (starting at byte 16)
        assert_eq!(&out.data[16..24], &[0x33, 0x00, 0x44, 0x00, 0xCC, 0x00, 0xDD, 0x00]);

        assert_eq!(mux.buffer_start(), VLC_TICK_INVALID);
        buf0.lock().unwrap().drain();
        assert!(buf0.lock().unwrap().is_eos());
    }
}
