//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/SDIAudioMultiplex.hpp`.
//!
//! Upstream source: `modules/stream_out/sdi/SDIAudioMultiplex.hpp`
//! (with behavioral definitions from `SDIAudioMultiplex.cpp` and `AES3Audio.hpp`/`.cpp`).
//!
//! Copyright (C) 2018 VideoLabs, VideoLAN and VideoLAN Authors.
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Number of audio samples per SDI frame (`1536 / 4` = 384).
pub const SAMPLES_PER_FRAME: u32 = 1536 / 4;

/// Maximum number of AES3 audio frame pairs supported in SDI multiplexing.
pub const MAX_AES3_AUDIO_FRAMES: usize = 8;

/// Maximum number of AES3 audio subframes (`MAX_AES3_AUDIO_FRAMES * 2`).
pub const MAX_AES3_AUDIO_SUBFRAMES: usize = MAX_AES3_AUDIO_FRAMES * 2;

/// Configuration prefix for SDI output module options (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "sdiout-";

/// Fixed AES3 audio sample rate in Hz (48 kHz).
pub const AES3_SAMPLE_RATE: u32 = 48_000;

/// FourCC for signed 16-bit native-endian PCM (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// VLC physical channel bitmask constants matching `vlc_aout.h`.
pub const AOUT_CHAN_LEFT: u32 = 0x1;
pub const AOUT_CHAN_RIGHT: u32 = 0x2;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x10;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x20;
pub const AOUT_CHAN_REARLEFT: u32 = 0x4;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x8;
pub const AOUT_CHAN_CENTER: u32 = 0x100;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_5_1: u32 =
    AOUT_CHANS_STEREO | AOUT_CHAN_CENTER | AOUT_CHAN_LFE | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// Converts a sample count at `sample_rate` Hz into `VlcTick` microseconds.
#[inline]
pub fn vlc_tick_from_samples(samples: u32, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / sample_rate as i128) as VlcTick
}

/// Converts a `VlcTick` duration into a sample count at `sample_rate` Hz.
#[inline]
pub fn samples_from_vlc_tick(ticks: VlcTick, sample_rate: u32) -> u32 {
    if ticks <= 0 || sample_rate == 0 {
        return 0;
    }
    ((ticks as i128 * sample_rate as i128) / CLOCK_FREQ as i128) as u32
}

/// Elementary stream identifier (`sdi_sout::StreamID`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub struct StreamID {
    pub stream_id: i32,
    pub sequence_id: i32,
}

impl StreamID {
    /// Creates a `StreamID` with an elementary stream ID and default sequence `-1`.
    pub const fn new(stream_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id: -1,
        }
    }

    /// Creates a `StreamID` with explicit stream ID (`pid`) and sequence ID.
    pub const fn with_sequence(stream_id: i32, sequence_id: i32) -> Self {
        Self {
            stream_id,
            sequence_id,
        }
    }
}

impl fmt::Display for StreamID {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.stream_id >= 0 {
            write!(f, "#{}", self.stream_id)
        } else {
            write!(f, "seq:{}", self.sequence_id)
        }
    }
}

/// Audio stream format descriptor (`audio_format_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct AudioFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_bitspersample: u32,
    pub i_channels: u8,
    pub i_physical_channels: u32,
    pub i_blockalign: u32,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            i_format: VLC_CODEC_S16N,
            i_rate: AES3_SAMPLE_RATE,
            i_bitspersample: 16,
            i_channels: 2,
            i_physical_channels: AOUT_CHANS_STEREO,
            i_blockalign: 4,
        }
    }
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: AudioFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self::new_audio(VLC_CODEC_S16N)
    }
}

impl EsFormat {
    /// Initializes an audio `EsFormat` matching `es_format_Init(&fmt, AUDIO_ES, codec)`.
    pub fn new_audio(codec: VlcFourcc) -> Self {
        let mut fmt = Self {
            category: EsCategory::Audio,
            codec,
            audio: AudioFormat::default(),
        };
        fmt.audio.i_format = codec;
        fmt.audio.i_rate = AES3_SAMPLE_RATE;
        fmt.audio.i_bitspersample = 16;
        configure_channels(2, &mut fmt);
        fmt
    }
}

/// Configures channel count, physical channel mask, and block alignment (`ConfigureChannels`).
pub fn configure_channels(channels: u32, fmt: &mut EsFormat) {
    let aligned = if channels >= 8 {
        fmt.audio.i_physical_channels = AOUT_CHANS_7_1;
        8u8
    } else if channels > 2 {
        fmt.audio.i_physical_channels = AOUT_CHANS_5_1;
        6u8
    } else {
        fmt.audio.i_physical_channels = AOUT_CHANS_STEREO;
        2u8
    };
    fmt.audio.i_channels = aligned;
    fmt.audio.i_blockalign = (aligned as u32) * 16 / 8;
}

/// Stream output buffer trait (`sdi_sout::AbstractStreamOutputBuffer`).
pub trait AbstractStreamOutputBuffer {
    fn flush_queued(&mut self);
    fn enqueue(&mut self, block: VlcFrame);
    fn dequeue(&mut self) -> Option<VlcFrame>;
    fn drain(&mut self);
    fn is_eos(&self) -> bool;
}

/// Index into AES3 subframes (`sdi_sout::AES3AudioSubFrameIndex`).
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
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
    /// Creates a subframe index (`MAX_AES3_AUDIO_SUBFRAMES` denotes invalid/unassigned).
    pub const fn new(index: u8) -> Self {
        Self {
            subframeindex: index,
        }
    }

    /// Returns the raw subframe index.
    pub const fn index(&self) -> u8 {
        self.subframeindex
    }

    /// Returns `true` when the index falls within `0..MAX_AES3_AUDIO_SUBFRAMES`.
    pub const fn is_valid(&self) -> bool {
        (self.subframeindex as usize) < MAX_AES3_AUDIO_SUBFRAMES
    }
}

/// Buffered AES3 audio sample queue (`sdi_sout::AES3AudioBuffer`).
#[derive(Debug)]
pub struct AES3AudioBuffer {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    buffersubframes: u8,
    toconsume: u32,
    i_codec: VlcFourcc,
}

impl Default for AES3AudioBuffer {
    fn default() -> Self {
        Self::new(0)
    }
}

impl AES3AudioBuffer {
    /// Creates a new `AES3AudioBuffer` with `count` subframes per frame.
    pub fn new(count: u8) -> Self {
        Self {
            blocks: VecDeque::new(),
            block_offset: 0,
            buffersubframes: count,
            toconsume: 0,
            i_codec: VLC_CODEC_S16N,
        }
    }

    /// Updates the number of subframes stored per input audio frame.
    pub fn set_sub_frames_count(&mut self, count: u8) {
        self.buffersubframes = count;
    }

    /// Returns the current subframe count.
    pub fn sub_frames_count(&self) -> u8 {
        self.buffersubframes
    }

    /// Sets the fourcc codec carried by this buffer.
    pub fn set_codec(&mut self, codec: VlcFourcc) {
        self.i_codec = codec;
    }

    /// Returns the fourcc codec carried by this buffer.
    pub fn get_codec(&self) -> VlcFourcc {
        self.i_codec
    }

    /// Pushes a frame block into the internal bytestream queue.
    pub fn push(&mut self, block: VlcFrame) {
        if !block.data.is_empty() {
            self.blocks.push_back(block);
        }
    }

    /// Clears all queued blocks from the bytestream.
    pub fn clear(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
        self.toconsume = 0;
    }

    #[inline]
    fn frames_to_bytes(&self, frames: u32) -> usize {
        (frames as usize) * std::mem::size_of::<u16>() * (self.buffersubframes as usize)
    }

    #[inline]
    fn frames_to_duration(&self, frames: u32) -> VlcTick {
        vlc_tick_from_samples(frames, AES3_SAMPLE_RATE)
    }

    #[inline]
    fn bytes_to_frames(&self, bytes: usize) -> u32 {
        let frame_bytes = std::mem::size_of::<u16>() * (self.buffersubframes as usize);
        if frame_bytes == 0 {
            0
        } else {
            (bytes / frame_bytes) as u32
        }
    }

    #[inline]
    fn ticks_duration_to_frames(&self, t: VlcTick) -> u32 {
        samples_from_vlc_tick(t, AES3_SAMPLE_RATE)
    }

    fn remaining_bytes(&self) -> usize {
        let total: usize = self.blocks.iter().map(|b| b.data.len()).sum();
        total.saturating_sub(self.block_offset)
    }

    fn peek_offset_bytes(&self, mut offset: usize, dst: &mut [u8]) -> bool {
        if dst.is_empty() {
            return true;
        }
        offset = offset.saturating_add(self.block_offset);
        let mut written = 0usize;
        for blk in &self.blocks {
            if offset >= blk.data.len() {
                offset -= blk.data.len();
                continue;
            }
            let avail = blk.data.len() - offset;
            let to_copy = avail.min(dst.len() - written);
            dst[written..written + to_copy].copy_from_slice(&blk.data[offset..offset + to_copy]);
            written += to_copy;
            offset = 0;
            if written == dst.len() {
                return true;
            }
        }
        false
    }

    fn skip_bytes(&mut self, mut bytes: usize) -> bool {
        while bytes > 0 {
            let Some(front) = self.blocks.front() else {
                self.block_offset = 0;
                return false;
            };
            let avail = front.data.len().saturating_sub(self.block_offset);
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

    /// Returns the timestamp of the earliest unconsumed sample in the buffer.
    pub fn buffer_start(&self) -> VlcTick {
        let Some(front) = self.blocks.front() else {
            return VLC_TICK_INVALID;
        };
        if front.pts == VLC_TICK_INVALID {
            return VLC_TICK_INVALID;
        }
        front.pts + self.frames_to_duration(self.bytes_to_frames(self.block_offset))
    }

    fn offset_to_buffer_start(&self, t: VlcTick) -> i64 {
        let start = self.buffer_start();
        if start == VLC_TICK_INVALID {
            return 0;
        }
        if t >= start {
            -(self.ticks_duration_to_frames(t - start) as i64)
        } else {
            self.ticks_duration_to_frames(start - t) as i64
        }
    }

    /// Returns the number of virtual samples available starting at `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let start = self.buffer_start();
        if start == VLC_TICK_INVALID {
            return 0;
        }
        let samples = self.bytes_to_frames(self.remaining_bytes());
        let offset = self.offset_to_buffer_start(from);
        if offset > 0 {
            samples.saturating_add(offset as u32)
        } else if offset < 0 {
            let neg = offset.unsigned_abs();
            if neg > samples as u64 {
                0
            } else {
                samples.saturating_sub(neg as u32)
            }
        } else {
            samples
        }
    }

    /// Returns aligned interleave sample count for compressed/PCM streams.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        if self.i_codec == VLC_CODEC_S16N {
            return wanted;
        }
        let Some(front) = self.blocks.front() else {
            return wanted;
        };
        let samples = self.bytes_to_frames(front.data.len().saturating_sub(self.block_offset));
        let offset_samples = self.offset_to_buffer_start(from);
        if offset_samples > 0 {
            offset_samples as u32
        } else {
            samples
        }
    }

    /// Copies up to `count` 16-bit subframe samples into an interleaved AES3 output buffer.
    pub fn read(
        &self,
        dstbuf: &mut [u8],
        mut count: u32,
        from: VlcTick,
        dstbuf_subframe_idx: &AES3AudioSubFrameIndex,
        src_channel_idx: &AES3AudioSubFrameIndex,
        dst_frames_width: u32,
    ) -> u32 {
        if !src_channel_idx.is_valid()
            || src_channel_idx.index() >= self.buffersubframes
            || !dstbuf_subframe_idx.is_valid()
            || dst_frames_width == 0
        {
            return 0;
        }

        let mut dstpad = 0u32;
        let mut skip = 0u32;
        let offset = self.offset_to_buffer_start(from);
        if offset.unsigned_abs() >= count as u64 {
            return 0;
        }

        if offset > 0 {
            dstpad = offset as u32;
            count -= offset as u32;
        } else if offset < 0 {
            skip = offset.unsigned_abs() as u32;
            count -= skip;
        }

        let mut sample_bytes = [0u8; 2];
        for i in 0..count {
            let src_offset = std::mem::size_of::<u16>()
                * (((i as usize) + (skip as usize)) * (self.buffersubframes as usize)
                    + (src_channel_idx.index() as usize));
            let dst_offset = std::mem::size_of::<u16>()
                * (((i as usize) + (dstpad as usize)) * 2 * (dst_frames_width as usize)
                    + (dstbuf_subframe_idx.index() as usize));
            if dst_offset + 2 <= dstbuf.len() && self.peek_offset_bytes(src_offset, &mut sample_bytes)
            {
                dstbuf[dst_offset..dst_offset + 2].copy_from_slice(&sample_bytes);
            }
        }
        0
    }

    fn tag_consumed(&mut self, frames: u32) {
        self.toconsume = frames;
    }

    /// Records the number of frames virtually consumed from `from` over `frames`.
    pub fn tag_virtual_consumed(&mut self, from: VlcTick, mut frames: u32) {
        if self.buffer_start() == VLC_TICK_INVALID {
            frames = 0;
        } else {
            let offset = self.offset_to_buffer_start(from);
            if offset > 0 {
                let pos = offset as u32;
                if pos >= frames {
                    frames = 0;
                } else {
                    frames -= pos;
                }
            } else if offset < 0 {
                let neg = offset.unsigned_abs();
                if neg >= frames as u64 {
                    frames = 0;
                } else {
                    frames -= neg as u32;
                }
            }
        }
        self.tag_consumed(frames);
    }

    /// Advances the bytestream by any tagged consumed frames.
    pub fn flush_consumed(&mut self) {
        if self.toconsume > 0 {
            let bytes = self.frames_to_bytes(self.toconsume);
            if !self.skip_bytes(bytes) {
                self.blocks.clear();
                self.block_offset = 0;
            }
            self.toconsume = 0;
        }
    }

    /// Discards queued samples prior to timestamp `t`.
    pub fn forward_to(&mut self, t: VlcTick) {
        let start = self.buffer_start();
        if start == VLC_TICK_INVALID || t <= start {
            return;
        }
        let frames = self.ticks_duration_to_frames(t - start);
        self.tag_consumed(frames);
        self.flush_consumed();
    }
}

/// Source binding for a single AES3 subframe (`sdi_sout::AES3AudioSubFrameSource`).
#[derive(Debug, Clone, Default)]
pub struct AES3AudioSubFrameSource {
    aes3_audio_buffer: Option<Arc<Mutex<AES3AudioBuffer>>>,
    buffer_subframe_idx: AES3AudioSubFrameIndex,
}

impl AES3AudioSubFrameSource {
    /// Creates an unbound (available) subframe source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a subframe source bound to `buf` at channel index `idx`.
    pub fn with_buffer(buf: Arc<Mutex<AES3AudioBuffer>>, idx: AES3AudioSubFrameIndex) -> Self {
        Self {
            aes3_audio_buffer: Some(buf),
            buffer_subframe_idx: idx,
        }
    }

    /// Returns `true` if no buffer is bound to this subframe slot.
    pub fn available(&self) -> bool {
        self.aes3_audio_buffer.is_none()
    }

    /// Returns the buffer start time or `VLC_TICK_INVALID` when unbound.
    pub fn buffer_start_time(&self) -> VlcTick {
        let Some(buf) = &self.aes3_audio_buffer else {
            return VLC_TICK_INVALID;
        };
        buf.lock().map(|g| g.buffer_start()).unwrap_or(VLC_TICK_INVALID)
    }

    /// Copies `count` samples starting at `from` into `dstbuf`.
    pub fn copy(
        &self,
        dstbuf: &mut [u8],
        count: u32,
        from: VlcTick,
        dst_subframe_idx: &AES3AudioSubFrameIndex,
        width_in_frames: u32,
    ) -> u32 {
        let Some(buf) = &self.aes3_audio_buffer else {
            return 0;
        };
        buf.lock()
            .map(|g| {
                g.read(
                    dstbuf,
                    count,
                    from,
                    dst_subframe_idx,
                    &self.buffer_subframe_idx,
                    width_in_frames,
                )
            })
            .unwrap_or(0)
    }

    /// Flushes previously tagged consumed samples on the bound buffer.
    pub fn flush_consumed(&self) {
        if let Some(buf) = &self.aes3_audio_buffer {
            if let Ok(mut g) = buf.lock() {
                g.flush_consumed();
            }
        }
    }

    /// Tags `count` virtually consumed samples from timestamp `from`.
    pub fn tag_virtual_consumed(&self, from: VlcTick, count: u32) {
        if let Some(buf) = &self.aes3_audio_buffer {
            if let Ok(mut g) = buf.lock() {
                g.tag_virtual_consumed(from, count);
            }
        }
    }

    /// Advances the bound buffer to `t`.
    pub fn forward_to(&self, t: VlcTick) {
        if let Some(buf) = &self.aes3_audio_buffer {
            if let Ok(mut g) = buf.lock() {
                g.forward_to(t);
            }
        }
    }

    /// Returns the number of virtual samples available starting at `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let Some(buf) = &self.aes3_audio_buffer else {
            return 0;
        };
        buf.lock()
            .map(|g| g.available_virtual_samples(from))
            .unwrap_or(0)
    }

    /// Returns aligned interleave sample count starting at `from`.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let Some(buf) = &self.aes3_audio_buffer else {
            return 0;
        };
        buf.lock()
            .map(|g| g.aligned_interleave_in_samples(from, wanted))
            .unwrap_or(0)
    }

    /// Returns the fourcc codec of the bound buffer, or default `0` if unbound.
    pub fn get_codec(&self) -> VlcFourcc {
        let Some(buf) = &self.aes3_audio_buffer else {
            return VlcFourcc(0);
        };
        buf.lock().map(|g| g.get_codec()).unwrap_or(VlcFourcc(0))
    }
}

/// Pair of AES3 subframe sources forming one AES3 frame (`sdi_sout::AES3AudioFrameSource`).
#[derive(Debug, Clone, Default)]
pub struct AES3AudioFrameSource {
    pub subframe0: AES3AudioSubFrameSource,
    pub subframe1: AES3AudioSubFrameSource,
}

impl AES3AudioFrameSource {
    /// Creates an unbound AES3 frame source pair.
    pub fn new() -> Self {
        Self::default()
    }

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

    /// Computes samples between `buffer_start_time()` and `t`.
    pub fn samples_up_to_time(&self, t: VlcTick) -> u32 {
        let diff = t - self.buffer_start_time();
        if diff <= 0 {
            0
        } else {
            (diff / (AES3_SAMPLE_RATE as i64 * 2 * 2)) as u32
        }
    }

    /// Returns available virtual samples across the bound subframe(s).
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

    /// Returns aligned interleave sample count across bound subframe(s).
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let a0 = if !self.subframe0.available() {
            self.subframe0.aligned_interleave_in_samples(from, wanted)
        } else {
            wanted
        };
        let a1 = if !self.subframe1.available() {
            self.subframe1.aligned_interleave_in_samples(from, wanted)
        } else {
            wanted
        };
        a0.max(a1)
    }

    /// Flushes consumed samples on both subframes.
    pub fn flush_consumed(&self) {
        self.subframe0.flush_consumed();
        self.subframe1.flush_consumed();
    }

    /// Tags virtually consumed samples on both subframes.
    pub fn tag_virtual_consumed(&self, from: VlcTick, samples: u32) {
        self.subframe0.tag_virtual_consumed(from, samples);
        self.subframe1.tag_virtual_consumed(from, samples);
    }

    /// Advances both subframes to timestamp `t`.
    pub fn forward_to(&self, t: VlcTick) {
        self.subframe0.forward_to(t);
        self.subframe1.forward_to(t);
    }
}

/// SDI audio multiplex buffer (`sdi_sout::SDIAudioMultiplexBuffer`).
///
/// Combines an `AES3AudioBuffer` (initialized to 2 subframes) with the
/// `AbstractStreamOutputBuffer` streaming lifecycle.
#[derive(Debug, Clone)]
pub struct SDIAudioMultiplexBuffer {
    inner: Arc<Mutex<AES3AudioBuffer>>,
    b_draining: Arc<AtomicBool>,
}

impl Default for SDIAudioMultiplexBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl SDIAudioMultiplexBuffer {
    /// Creates a new `SDIAudioMultiplexBuffer` with 2 subframes per frame.
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(AES3AudioBuffer::new(2))),
            b_draining: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Returns a shared handle to the underlying `AES3AudioBuffer`.
    pub fn aes3_buffer(&self) -> Arc<Mutex<AES3AudioBuffer>> {
        Arc::clone(&self.inner)
    }

    /// Sets the number of subframes per frame on the underlying buffer.
    pub fn set_sub_frames_count(&self, count: u8) {
        if let Ok(mut g) = self.inner.lock() {
            g.set_sub_frames_count(count);
        }
    }

    /// Sets the fourcc codec on the underlying buffer.
    pub fn set_codec(&self, codec: VlcFourcc) {
        if let Ok(mut g) = self.inner.lock() {
            g.set_codec(codec);
        }
    }

    /// Returns the timestamp of the earliest sample currently buffered.
    pub fn buffer_start(&self) -> VlcTick {
        self.inner
            .lock()
            .map(|g| g.buffer_start())
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Flushes any queued blocks (`FlushQueued`).
    pub fn flush_queued(&mut self) {
        // Upstream `SDIAudioMultiplexBuffer::FlushQueued()` is intentionally empty;
        // queued samples are released on drop or via `flush_consumed`.
    }

    /// Enqueues a frame block into the AES3 buffer (`Enqueue`).
    pub fn enqueue(&mut self, block: VlcFrame) {
        if let Ok(mut g) = self.inner.lock() {
            g.push(block);
        }
    }

    /// Dequeues a block if supported (`Dequeue`, always `None` for AES3 multiplex buffers).
    pub fn dequeue(&mut self) -> Option<VlcFrame> {
        None
    }

    /// Marks the buffer as draining (`Drain`).
    pub fn drain(&mut self) {
        self.b_draining.store(true, Ordering::Release);
    }

    /// Returns `true` when draining and the buffer contains no remaining frames (`isEOS`).
    pub fn is_eos(&self) -> bool {
        self.b_draining.load(Ordering::Acquire) && self.buffer_start() == VLC_TICK_INVALID
    }
}

impl AbstractStreamOutputBuffer for SDIAudioMultiplexBuffer {
    fn flush_queued(&mut self) {
        SDIAudioMultiplexBuffer::flush_queued(self);
    }

    fn enqueue(&mut self, block: VlcFrame) {
        SDIAudioMultiplexBuffer::enqueue(self, block);
    }

    fn dequeue(&mut self) -> Option<VlcFrame> {
        SDIAudioMultiplexBuffer::dequeue(self)
    }

    fn drain(&mut self) {
        SDIAudioMultiplexBuffer::drain(self);
    }

    fn is_eos(&self) -> bool {
        SDIAudioMultiplexBuffer::is_eos(self)
    }
}

/// Internal mapping entry associating a `StreamID` with its format, buffer, and subframe slots.
#[derive(Debug, Clone)]
struct Mapping {
    id: StreamID,
    fmt: EsFormat,
    b_decode: bool,
    buffer: SDIAudioMultiplexBuffer,
    subframeslots: Vec<u8>,
}

impl Mapping {
    fn new(id: StreamID) -> Self {
        Self {
            id,
            fmt: EsFormat::new_audio(VLC_CODEC_S16N),
            b_decode: true,
            buffer: SDIAudioMultiplexBuffer::new(),
            subframeslots: Vec::new(),
        }
    }
}

/// SDI audio multiplexing configuration (`sdi_sout::SDIAudioMultiplexConfig`).
#[derive(Debug, Clone)]
pub struct SDIAudioMultiplexConfig {
    mappings: Vec<Mapping>,
    subframeslotbitmap: u32,
    framewidth: u8,
    b_accept_any: bool,
}

impl Default for SDIAudioMultiplexConfig {
    fn default() -> Self {
        Self::new(2)
    }
}

impl SDIAudioMultiplexConfig {
    /// Creates a new configuration sized for `channels` SDI audio channels (default 2).
    ///
    /// - `channels > 8` -> `framewidth = 8` (16 subframes)
    /// - `channels > 2` -> `framewidth = 4` (8 subframes)
    /// - otherwise      -> `framewidth = 1` (2 subframes)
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
            b_accept_any: true,
        }
    }

    /// Returns whether streams not explicitly declared are still accepted.
    pub fn accepts_any(&self) -> bool {
        self.b_accept_any
    }

    /// Returns the buffer associated with `id`, if configured.
    pub fn get_buffer_for_stream(&self, id: &StreamID) -> Option<SDIAudioMultiplexBuffer> {
        self.get_mapping_by_id(id).map(|m| m.buffer.clone())
    }

    /// Returns the configured elementary stream format for `id`, if present.
    pub fn get_configuration_for_stream(&self, id: &StreamID) -> Option<&EsFormat> {
        self.get_mapping_by_id(id).map(|m| &m.fmt)
    }

    /// Updates a mapping's format and buffer subframe count from the real ES config.
    pub fn update_from_real_es_config(
        &mut self,
        id: &StreamID,
        fmt: &EsFormat,
    ) -> Option<&EsFormat> {
        let mapping = self.get_mapping_by_id_mut(id)?;
        if mapping.subframeslots.len() > 2 && fmt.audio.i_channels > 2 {
            configure_channels(fmt.audio.i_channels as u32, &mut mapping.fmt);
        }
        mapping
            .buffer
            .set_sub_frames_count(mapping.fmt.audio.i_channels);
        Some(&mapping.fmt)
    }

    /// Returns whether stream `id` should be decoded to PCM (`true`) or embedded (`false`).
    pub fn decode(&self, id: &StreamID) -> bool {
        self.get_mapping_by_id(id).map(|m| m.b_decode).unwrap_or(true)
    }

    /// Returns `true` if subframe slot `slot` is already marked in use.
    pub fn sub_frame_slot_used(&self, slot: u8) -> bool {
        if (slot as u32) >= 32 {
            return false;
        }
        (self.subframeslotbitmap & (1u32 << slot)) != 0
    }

    /// Marks subframe slot `slot` as used in the slot bitmap.
    pub fn set_sub_frame_slot_used(&mut self, slot: u8) {
        if (slot as u32) < 32 {
            self.subframeslotbitmap |= 1u32 << slot;
        }
    }

    /// Returns the number of multiplexed AES3 frames (`framewidth`).
    pub const fn get_multiplexed_frames_count(&self) -> u8 {
        self.framewidth
    }

    /// Returns free subframe slot indices; when `aligned` is `true`, advances to the first
    /// even/odd adjacent pair `(2k, 2k + 1)`.
    pub fn get_free_sub_frame_slots(&self, aligned: bool) -> Vec<u8> {
        let total_slots = self.get_multiplexed_frames_count().saturating_mul(2);
        let mut slots = Vec::with_capacity(total_slots as usize);
        for i in 0..total_slots {
            if !self.sub_frame_slot_used(i) {
                slots.push(i);
            }
        }
        while aligned && slots.len() >= 2 {
            if (slots[0] & 1) == 0 && slots[1] == slots[0] + 1 {
                break;
            }
            slots.remove(0);
        }
        slots
    }

    /// Returns the subframe slots configured for stream `id`, or an empty vector if unmapped.
    pub fn get_configured_slots(&self, id: &StreamID) -> Vec<u8> {
        self.get_mapping_by_id(id)
            .map(|m| m.subframeslots.clone())
            .unwrap_or_default()
    }

    /// Adds a stream mapping using the channel count in `fmt`, unless `only` mode rejected it.
    pub fn add_mapping_from_format(&mut self, id: &StreamID, fmt: &EsFormat) -> bool {
        if fmt.audio.i_channels == 0 || !self.b_accept_any {
            return false;
        }
        self.add_mapping_channels(id, fmt.audio.i_channels as usize)
    }

    /// Adds a stream mapping with explicit subframe slot indices.
    pub fn add_mapping_slots(&mut self, id: &StreamID, subframeslots: Vec<u8>) -> bool {
        if self.get_mapping_by_id(id).is_some() {
            return false;
        }
        for (idx, &slot) in subframeslots.iter().enumerate() {
            if (slot as u32) >= 32 || self.sub_frame_slot_used(slot) {
                return false;
            }
            if subframeslots[..idx].contains(&slot) {
                return false;
            }
        }

        let mut mapping = Mapping::new(*id);
        mapping.subframeslots = subframeslots.clone();
        self.mappings.push(mapping);

        for slot in subframeslots {
            self.set_sub_frame_slot_used(slot);
        }
        true
    }

    /// Adds an embedded (passthrough, non-decoded) stream mapping occupying 2 subframe slots.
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
                m.b_decode = false;
            }
        }
        ok
    }

    /// Returns the maximum number of audio samples fitting in a block of `block_size` bytes.
    pub fn get_max_samples_for_block_size(&self, block_size: usize) -> u32 {
        let denom = 2 * std::mem::size_of::<u16>() * (self.get_multiplexed_frames_count() as usize);
        if denom == 0 {
            0
        } else {
            (block_size / denom) as u32
        }
    }

    /// Parses a VLC config-chain audio mapping string (e.g. `"only:#100{0,1}:2{chans=6}:#101{embed}"`).
    pub fn parse_configuration(&mut self, config: &str) {
        for (name, options) in parse_config_chain(config) {
            if name == "only" {
                self.b_accept_any = false;
                continue;
            }

            let mut i_id: i32 = -1;
            let mut i_seqid: i32 = -1;
            let (is_pid, id_str) = if let Some(rest) = name.strip_prefix('#') {
                (true, rest)
            } else {
                (false, name.as_str())
            };

            if !id_str.is_empty() {
                if let Ok(val) = id_str.parse::<i32>() {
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
                let max_slots = 2 * (self.framewidth as i32);

                for (opt_name, opt_val) in options {
                    if opt_name == "embed" {
                        b_embed = true;
                    } else if opt_name == "chans" && subframeslots.is_empty() {
                        if let Some(v) = opt_val.as_deref() {
                            if let Ok(parsed) = v.parse::<i32>() {
                                i_reserved_chans = parsed;
                            }
                        }
                    } else if i_reserved_chans == 0 {
                        if let Ok(slot) = opt_name.parse::<i32>() {
                            if slot >= 0
                                && (slot as usize) < MAX_AES3_AUDIO_SUBFRAMES
                                && slot < max_slots
                            {
                                let slot_u8 = slot as u8;
                                if !subframeslots.contains(&slot_u8) {
                                    subframeslots.push(slot_u8);
                                }
                            }
                        }
                    }
                }

                let id = StreamID::with_sequence(i_id, i_seqid);
                if b_embed {
                    let _ = self.add_mapping_embed(&id, Vec::new());
                } else if subframeslots.is_empty() && i_reserved_chans > 0 {
                    let _ = self.add_mapping_channels(&id, i_reserved_chans as usize);
                } else if !subframeslots.is_empty() {
                    let _ = self.add_mapping_slots(&id, subframeslots);
                }
            }
        }
    }

    fn add_mapping_channels(&mut self, id: &StreamID, channels: usize) -> bool {
        let mut slots = self.get_free_sub_frame_slots(false);
        if slots.len() < channels {
            return false;
        }
        slots.truncate(channels);
        self.add_mapping_slots(id, slots)
    }

    fn get_mapping_by_id(&self, id: &StreamID) -> Option<&Mapping> {
        self.mappings.iter().find(|m| &m.id == id)
    }

    fn get_mapping_by_id_mut(&mut self, id: &StreamID) -> Option<&mut Mapping> {
        self.mappings.iter_mut().find(|m| &m.id == id)
    }
}

/// Parses VLC `config_ChainCreate`-style `name{opt1,opt2=val}:name2{...}` strings.
fn parse_config_chain(input: &str) -> Vec<(String, Vec<(String, Option<String>)>)> {
    let mut items = Vec::new();
    let bytes = input.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }

        let name_start = i;
        while i < bytes.len()
            && bytes[i] != b'{'
            && bytes[i] != b':'
            && bytes[i] != b' '
            && bytes[i] != b'\t'
        {
            i += 1;
        }
        let name = input[name_start..i].to_string();

        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }

        let mut options = Vec::new();
        if i < bytes.len() && bytes[i] == b'{' {
            i += 1; // skip '{'
            while i < bytes.len() && bytes[i] != b'}' {
                while i < bytes.len()
                    && (bytes[i] == b' ' || bytes[i] == b'\t' || bytes[i] == b',')
                {
                    i += 1;
                }
                if i >= bytes.len() || bytes[i] == b'}' {
                    break;
                }
                let opt_start = i;
                while i < bytes.len()
                    && !matches!(bytes[i], b'=' | b',' | b'{' | b'}' | b' ' | b'\t')
                {
                    i += 1;
                }
                let opt_name = input[opt_start..i].to_string();
                while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                    i += 1;
                }
                let mut opt_val = None;
                if i < bytes.len() && bytes[i] == b'=' {
                    i += 1;
                    while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                        i += 1;
                    }
                    let val_start = i;
                    if i < bytes.len() && (bytes[i] == b'\'' || bytes[i] == b'"') {
                        let quote = bytes[i];
                        i += 1;
                        let inner_start = i;
                        while i < bytes.len() && bytes[i] != quote {
                            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                                i += 2;
                            } else {
                                i += 1;
                            }
                        }
                        opt_val = Some(input[inner_start..i].to_string());
                        if i < bytes.len() && bytes[i] == quote {
                            i += 1;
                        }
                    } else {
                        while i < bytes.len() && bytes[i] != b',' && bytes[i] != b'}' {
                            i += 1;
                        }
                        let trimmed = input[val_start..i].trim_end_matches([' ', '\t']);
                        if !trimmed.is_empty() {
                            opt_val = Some(trimmed.to_string());
                        }
                    }
                }
                if !opt_name.is_empty() {
                    options.push((opt_name, opt_val));
                }
            }
            if i < bytes.len() && bytes[i] == b'}' {
                i += 1;
            }
        }

        while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
            i += 1;
        }
        items.push((name, options));

        if i < bytes.len() && bytes[i] == b':' {
            i += 1;
        } else {
            break;
        }
    }

    items
}

/// SDI audio multiplexer (`sdi_sout::SDIAudioMultiplex`).
#[derive(Debug)]
pub struct SDIAudioMultiplex {
    pub config: SDIAudioMultiplexConfig,
    pub head: VlcTick,
    framesources: [AES3AudioFrameSource; MAX_AES3_AUDIO_FRAMES],
}

impl SDIAudioMultiplex {
    /// Creates a new `SDIAudioMultiplex` configured for `channels` SDI channels.
    pub fn new(channels: u8) -> Self {
        Self {
            config: SDIAudioMultiplexConfig::new(channels),
            head: VLC_TICK_INVALID,
            framesources: std::array::from_fn(|_| AES3AudioFrameSource::new()),
        }
    }

    /// Returns the earliest buffer start timestamp across all bound frame sources.
    pub fn buffer_start(&self) -> VlcTick {
        let mut start = VLC_TICK_INVALID;
        for source in &self.framesources {
            if source.subframe0.available() && source.subframe1.available() {
                continue;
            }
            let t = source.buffer_start_time();
            if start == VLC_TICK_INVALID || (t != VLC_TICK_INVALID && t < start) {
                start = t;
            }
        }
        start
    }

    /// Returns the minimum available virtual samples across all active AES3 frame sources from `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let mut samples = u32::MAX;
        for source in &self.framesources {
            if source.subframe0.available() && source.subframe1.available() {
                continue;
            }
            samples = samples.min(source.available_virtual_samples(from));
        }
        if samples < u32::MAX {
            samples
        } else {
            0
        }
    }

    /// Returns the aligned interleave sample count across all active subframe sources.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let mut align = wanted;
        for source in &self.framesources {
            if !source.subframe0.available() {
                align = align.min(source.subframe0.aligned_interleave_in_samples(from, wanted));
            }
            if !source.subframe1.available() {
                align = align.min(source.subframe1.aligned_interleave_in_samples(from, wanted));
            }
        }
        align
    }

    /// Extracts and interleaves `samples` samples from all active AES3 subframe sources into a `VlcFrame`.
    pub fn extract(&mut self, samples: u32) -> Option<VlcFrame> {
        let mut start = self.buffer_start();
        let interleaved_frames = self.config.get_multiplexed_frames_count();

        // Ensure we never roll back due to a late FIFO.
        if self.head != VLC_TICK_INVALID {
            if start < self.head {
                for source in &self.framesources {
                    source.forward_to(self.head);
                }
            }
            start = self.head;
        }

        let buf_len = (interleaved_frames as usize)
            .checked_mul(2)?
            .checked_mul(std::mem::size_of::<u16>())?
            .checked_mul(samples as usize)?;
        let mut block = VlcFrame::new(vec![0u8; buf_len]);
        block.pts = start;
        block.dts = start;
        block.nb_samples = samples;

        for (i, source) in self.framesources.iter().enumerate() {
            let ahead = source.available_virtual_samples(start);
            if ahead == 0 {
                continue;
            }
            let dst0 = AES3AudioSubFrameIndex::new((i * 2) as u8);
            let dst1 = AES3AudioSubFrameIndex::new((i * 2 + 1) as u8);
            source
                .subframe0
                .copy(&mut block.data, samples, start, &dst0, interleaved_frames as u32);
            source
                .subframe1
                .copy(&mut block.data, samples, start, &dst1, interleaved_frames as u32);
        }

        for source in &self.framesources {
            source.tag_virtual_consumed(start, samples);
        }
        for source in &self.framesources {
            source.flush_consumed();
        }

        self.head = self.buffer_start();
        Some(block)
    }

    /// Returns a bitmask of currently unbound (free) AES3 subframe slots.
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

    /// Binds an `AES3AudioBuffer` channel `idx` to output subframe slot `slot`.
    pub fn set_sub_frame_source(
        &mut self,
        slot: u8,
        buf: Arc<Mutex<AES3AudioBuffer>>,
        idx: AES3AudioSubFrameIndex,
    ) -> VlcResult<()> {
        if (slot as usize) >= MAX_AES3_AUDIO_SUBFRAMES {
            return Err(VlcError::InvalidArg(format!(
                "subframe slot {slot} exceeds MAX_AES3_AUDIO_SUBFRAMES ({MAX_AES3_AUDIO_SUBFRAMES})"
            )));
        }
        let frame = &mut self.framesources[(slot as usize) / 2];
        let sub = if (slot & 1) != 0 {
            &mut frame.subframe1
        } else {
            &mut frame.subframe0
        };
        if !sub.available() {
            return Err(VlcError::InvalidArg(format!(
                "subframe slot {slot} is already assigned"
            )));
        }
        *sub = AES3AudioSubFrameSource::with_buffer(buf, idx);
        Ok(())
    }

    /// Formats diagnostic multiplex timing information (`SDIAudioMultiplex::Debug`).
    pub fn debug_summary(&self) -> String {
        let mut out = format!(
            "Multiplex: head {} bufferstart() {}",
            self.head,
            self.buffer_start()
        );
        for (i, source) in self.framesources.iter().enumerate() {
            if !source.subframe0.available() {
                out.push_str(&format!(
                    "\n [{}.0] bufferstart() {}",
                    i,
                    source.subframe0.buffer_start_time()
                ));
            }
            if !source.subframe1.available() {
                out.push_str(&format!(
                    "\n [{}.1] bufferstart() {}",
                    i,
                    source.subframe1.buffer_start_time()
                ));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_frame_widths() {
        assert_eq!(SAMPLES_PER_FRAME, 384);
        assert_eq!(MAX_AES3_AUDIO_FRAMES, 8);
        assert_eq!(MAX_AES3_AUDIO_SUBFRAMES, 16);

        assert_eq!(SDIAudioMultiplexConfig::new(2).get_multiplexed_frames_count(), 1);
        assert_eq!(SDIAudioMultiplexConfig::new(6).get_multiplexed_frames_count(), 4);
        assert_eq!(SDIAudioMultiplexConfig::new(16).get_multiplexed_frames_count(), 8);
        assert_eq!(SDIAudioMultiplexConfig::new(4).get_max_samples_for_block_size(320), 20);
    }

    #[test]
    fn config_parsing_and_slot_allocation() {
        let mut cfg = SDIAudioMultiplexConfig::new(8);
        cfg.parse_configuration("only:#100{0,1}:2{chans=2}:#101{embed}");

        assert!(!cfg.accepts_any());
        let pid100 = StreamID::with_sequence(100, -1);
        let seq2 = StreamID::with_sequence(-1, 2);
        let pid101 = StreamID::with_sequence(101, -1);

        assert_eq!(cfg.get_configured_slots(&pid100), vec![0, 1]);
        assert!(cfg.decode(&pid100));
        assert_eq!(cfg.get_configured_slots(&seq2), vec![2, 3]);
        assert_eq!(cfg.get_configured_slots(&pid101), vec![4, 5]);
        assert!(!cfg.decode(&pid101));

        // Unmapped stream rejected in `only` mode.
        let extra = StreamID::new(999);
        assert!(!cfg.add_mapping_from_format(&extra, &EsFormat::default()));
    }

    #[test]
    fn aligned_free_slots_skips_unaligned_singleton() {
        let mut cfg = SDIAudioMultiplexConfig::new(4); // 4 frames = 8 subframes (0..8)
        cfg.set_sub_frame_slot_used(0);
        // Slot 1 is free, followed by aligned pair (2, 3).
        assert_eq!(cfg.get_free_sub_frame_slots(false), vec![1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(cfg.get_free_sub_frame_slots(true), vec![2, 3, 4, 5, 6, 7]);
    }

    #[test]
    fn multiplex_extract_interleaves_and_drains() {
        let mut mux = SDIAudioMultiplex::new(2);
        let id = StreamID::new(1);
        assert!(mux.config.add_mapping_from_format(&id, &EsFormat::default()));

        let mut buf = mux.config.get_buffer_for_stream(&id).expect("mapping buffer");
        mux.set_sub_frame_source(0, buf.aes3_buffer(), AES3AudioSubFrameIndex::new(0))
            .unwrap();
        mux.set_sub_frame_source(1, buf.aes3_buffer(), AES3AudioSubFrameIndex::new(1))
            .unwrap();

        // 2 stereo samples: (0x1122, 0x3344) and (0x5566, 0x7788)
        let mut frame = VlcFrame::new(vec![0x22, 0x11, 0x44, 0x33, 0x66, 0x55, 0x88, 0x77]);
        frame.pts = VLC_TICK_0 + 1000;
        buf.enqueue(frame);
        buf.drain();
        assert!(!buf.is_eos());
        assert_eq!(mux.available_virtual_samples(VLC_TICK_0 + 1000), 2);

        let extracted = mux.extract(2).expect("extracted block");
        assert_eq!(extracted.pts, VLC_TICK_0 + 1000);
        assert_eq!(extracted.nb_samples, 2);
        assert_eq!(
            extracted.data,
            vec![0x22, 0x11, 0x44, 0x33, 0x66, 0x55, 0x88, 0x77]
        );
        assert!(buf.is_eos());
    }
}
