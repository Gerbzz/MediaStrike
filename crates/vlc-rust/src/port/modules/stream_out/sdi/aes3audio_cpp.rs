//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/AES3Audio.cpp`
//! (with declarations from `modules/stream_out/sdi/AES3Audio.hpp`).
//!
//! AES3 audio buffer, subframe index, subframe source, and frame source
//! abstractions used by the SDI stream output multiplexer.
//!
//! Upstream provenance:
//! - Source: `modules/stream_out/sdi/AES3Audio.cpp`
//! - Copyright © 2018 VideoLabs, VideoLAN and VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of AES3 audio stereo frames (pairs of subframes).
pub const MAX_AES3_AUDIO_FRAMES: u8 = 8;

/// Maximum number of AES3 audio subframes (`MAX_AES3_AUDIO_FRAMES * 2`).
pub const MAX_AES3_AUDIO_SUBFRAMES: u8 = MAX_AES3_AUDIO_FRAMES * 2;

/// Fixed AES3 sample clock rate (48 kHz).
pub const AES3_AUDIO_SAMPLE_RATE: u32 = 48_000;

/// SMPTE 337M non-PCM AES3 sync word (`Pa` preamble at bytes `[4..6]` big-endian).
pub const AES3_NON_PCM_SYNC_WORD: u16 = 0xf872;

/// 16-bit signed little-endian PCM FourCC (`s16l`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// 16-bit signed big-endian PCM FourCC (`s16b`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Native-endian 16-bit signed PCM FourCC (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

/// Native-endian 16-bit signed PCM FourCC (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Converts a sample count at `samp_rate` Hz to a `VlcTick` duration
/// (`vlc_tick_from_samples` in `vlc_tick.h`).
#[inline]
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        0
    } else {
        CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
    }
}

/// Converts a `VlcTick` duration to a sample count at `samp_rate` Hz
/// (`samples_from_vlc_tick` in `vlc_tick.h`).
#[inline]
pub const fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    t.saturating_mul(samp_rate as i64) / CLOCK_FREQ
}

/// Safe pure-Rust equivalent of VLC's `block_bytestream_t` (`vlc_block_helper.h`).
#[derive(Debug, Clone, Default)]
struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    read_idx: usize,
    block_offset: usize,
    base_offset: usize,
    total: usize,
}

impl BlockBytestream {
    fn new() -> Self {
        Self::default()
    }

    fn empty(&mut self) {
        self.blocks.clear();
        self.read_idx = 0;
        self.block_offset = 0;
        self.base_offset = 0;
        self.total = 0;
    }

    fn push(&mut self, block: VlcFrame) {
        self.total = self.total.saturating_add(block.data.len());
        self.blocks.push_back(block);
    }

    fn remaining(&self) -> usize {
        self.total
            .saturating_sub(self.base_offset.saturating_add(self.block_offset))
    }

    fn current_block(&self) -> Option<&VlcFrame> {
        self.blocks.get(self.read_idx)
    }

    fn flush(&mut self) {
        while self.read_idx > 0 {
            if let Some(front) = self.blocks.pop_front() {
                let len = front.data.len();
                self.total = self.total.saturating_sub(len);
                self.base_offset = self.base_offset.saturating_sub(len);
                self.read_idx -= 1;
            } else {
                self.read_idx = 0;
                break;
            }
        }

        while let Some(front) = self.blocks.front() {
            if front.data.len() == self.block_offset {
                let len = front.data.len();
                self.blocks.pop_front();
                self.total = self.total.saturating_sub(len);
                self.block_offset = 0;
            } else {
                break;
            }
        }
    }

    fn skip_bytes(&mut self, mut data_len: usize) -> VlcResult<()> {
        if self.remaining() < data_len {
            return Err(VlcError::Generic("not enough bytes in bytestream".into()));
        }

        let mut offset = self.block_offset;
        let mut idx = self.read_idx;
        let mut copy_len = 0usize;

        while idx < self.blocks.len() {
            let buf_len = self.blocks[idx].data.len();
            let avail = buf_len.saturating_sub(offset);
            copy_len = data_len.min(avail);
            data_len -= copy_len;

            if data_len == 0 {
                break;
            }

            self.base_offset = self.base_offset.saturating_add(buf_len);
            idx += 1;
            offset = 0;
        }

        self.read_idx = idx;
        self.block_offset = offset.saturating_add(copy_len);
        Ok(())
    }

    fn peek_offset_bytes(&self, peek_offset: usize, dst: &mut [u8]) -> VlcResult<()> {
        let needed = peek_offset
            .checked_add(dst.len())
            .ok_or_else(|| VlcError::InvalidArg("peek offset overflow".into()))?;
        if self.remaining() < needed {
            return Err(VlcError::Generic("not enough bytes to peek".into()));
        }

        let mut offset = self.block_offset;
        let mut rem_skip = peek_offset;
        let mut idx = self.read_idx;
        let mut copy_len = 0usize;

        while idx < self.blocks.len() {
            let avail = self.blocks[idx].data.len().saturating_sub(offset);
            copy_len = rem_skip.min(avail);
            rem_skip -= copy_len;

            if rem_skip == 0 {
                break;
            }

            idx += 1;
            offset = 0;
        }

        offset = offset.saturating_add(copy_len);
        let mut written = 0usize;
        while written < dst.len() && idx < self.blocks.len() {
            let data = &self.blocks[idx].data;
            let avail = data.len().saturating_sub(offset);
            let to_copy = (dst.len() - written).min(avail);
            if to_copy > 0 {
                dst[written..written + to_copy].copy_from_slice(&data[offset..offset + to_copy]);
                written += to_copy;
            }
            idx += 1;
            offset = 0;
        }

        Ok(())
    }
}

/// Index of an AES3 subframe within an SDI audio buffer or frame (`AES3AudioSubFrameIndex`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Aes3AudioSubFrameIndex {
    subframe_index: u8,
}

impl Default for Aes3AudioSubFrameIndex {
    fn default() -> Self {
        Self::new(MAX_AES3_AUDIO_SUBFRAMES)
    }
}

impl Aes3AudioSubFrameIndex {
    /// Creates a subframe index (`MAX_AES3_AUDIO_SUBFRAMES` is the invalid sentinel).
    pub const fn new(v: u8) -> Self {
        Self { subframe_index: v }
    }

    /// Returns the raw subframe index.
    pub const fn index(&self) -> u8 {
        self.subframe_index
    }

    /// Returns `true` if the index refers to a valid subframe (`< MAX_AES3_AUDIO_SUBFRAMES`).
    pub const fn is_valid(&self) -> bool {
        self.subframe_index < MAX_AES3_AUDIO_SUBFRAMES
    }
}

#[derive(Debug)]
struct Aes3AudioBufferInner {
    bytestream: BlockBytestream,
    buffer_subframes: u8,
    to_consume: u32,
    codec: VlcFourcc,
}

impl Aes3AudioBufferInner {
    fn frames_to_bytes(&self, f: u32) -> usize {
        (f as usize)
            .saturating_mul(size_of::<u16>())
            .saturating_mul(self.buffer_subframes as usize)
    }

    fn bytes_to_frames(&self, s: usize) -> u32 {
        let stride = size_of::<u16>() * (self.buffer_subframes as usize);
        if stride == 0 {
            0
        } else {
            (s / stride) as u32
        }
    }

    fn buffer_start(&self) -> VlcTick {
        match self.bytestream.current_block() {
            Some(block) => {
                let offset_frames = self.bytes_to_frames(self.bytestream.block_offset);
                block.pts + Aes3AudioBuffer::frames_to_duration(offset_frames)
            }
            None => VLC_TICK_INVALID,
        }
    }

    fn offset_to_buffer_start(&self, t: VlcTick) -> i32 {
        let buffer_start = self.buffer_start();
        if buffer_start == VLC_TICK_INVALID {
            return 0;
        }
        if t >= buffer_start {
            -(Aes3AudioBuffer::ticks_duration_to_frames(t - buffer_start) as i32)
        } else {
            Aes3AudioBuffer::ticks_duration_to_frames(buffer_start - t) as i32
        }
    }

    fn tag_consumed(&mut self, f: u32) {
        debug_assert!(self.to_consume == 0 || self.to_consume == f);
        self.to_consume = f;
    }

    fn flush_consumed(&mut self) {
        if self.to_consume != 0 {
            let bytes = self.frames_to_bytes(self.to_consume);
            if self.bytestream.skip_bytes(bytes).is_ok() {
                self.bytestream.flush();
            } else {
                self.bytestream.empty();
            }
            self.to_consume = 0;
        }
    }
}

/// Thread-safe AES3 audio sample buffer (`AES3AudioBuffer`).
#[derive(Debug)]
pub struct Aes3AudioBuffer {
    inner: Mutex<Aes3AudioBufferInner>,
}

impl Default for Aes3AudioBuffer {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Aes3AudioBuffer {
    /// Creates a new `Aes3AudioBuffer` with `count` subframes per audio frame
    /// and default codec `VLC_CODEC_S16N`.
    pub fn new(count: u8) -> Self {
        Self {
            inner: Mutex::new(Aes3AudioBufferInner {
                bytestream: BlockBytestream::new(),
                buffer_subframes: count,
                to_consume: 0,
                codec: VLC_CODEC_S16N,
            }),
        }
    }

    /// Sets the number of interleaved 16-bit subframes per frame in the buffer.
    pub fn set_subframes_count(&self, c: u8) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.buffer_subframes = c;
    }

    /// Returns the configured number of subframes per frame.
    pub fn subframes_count(&self) -> u8 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.buffer_subframes
    }

    /// Appends an incoming `VlcFrame` to the internal bytestream.
    pub fn push(&self, block: VlcFrame) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.bytestream.push(block);
    }

    /// Reads `count` 16-bit samples for `src_channel_idx` starting at `from` into
    /// `dst_buf` at subframe `dst_buf_subframe_idx` with frame stride `dst_buf_frames_width`.
    ///
    /// Mirrors `AES3AudioBuffer::read` (returns `0`, matching upstream).
    pub fn read(
        &self,
        mut dst_buf: Option<&mut [u8]>,
        mut count: u32,
        from: VlcTick,
        dst_buf_subframe_idx: &Aes3AudioSubFrameIndex,
        src_channel_idx: &Aes3AudioSubFrameIndex,
        dst_buf_frames_width: u32,
    ) -> u32 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        if !src_channel_idx.is_valid() || src_channel_idx.index() >= inner.buffer_subframes {
            return 0;
        }

        let mut dst_pad: u32 = 0;
        let mut skip: u32 = 0;
        let offset = inner.offset_to_buffer_start(from);
        if offset.unsigned_abs() >= count {
            return 0;
        }

        if offset > 0 {
            // Buffer is ahead in time
            let off = offset as u32;
            dst_pad = off;
            count -= off;
        } else if offset < 0 {
            // Requested time is past buffer start
            let off = (-offset) as u32;
            skip = off;
            count -= off;
        }

        let stride_bytes = size_of::<u16>();
        let buf_subframes = inner.buffer_subframes as usize;
        let src_ch = src_channel_idx.index() as usize;
        let dst_sf = dst_buf_subframe_idx.index() as usize;
        let dst_width = dst_buf_frames_width as usize;

        for i in 0..count {
            let src_offset = stride_bytes * (((i + skip) as usize) * buf_subframes + src_ch);
            let dst_offset = stride_bytes * (((i + dst_pad) as usize) * 2 * dst_width + dst_sf);

            if inner.codec != VLC_CODEC_S16N {
                debug_assert!(inner.bytestream.block_offset == 0 || skip == 0);
                if let Some(block) = inner.bytestream.current_block() {
                    debug_assert!(
                        block.data.len() < 6
                            || u16::from_be_bytes([block.data[4], block.data[5]])
                                == AES3_NON_PCM_SYNC_WORD
                    );
                }
            }

            if let Some(dst) = dst_buf.as_deref_mut() {
                if dst_offset + stride_bytes <= dst.len() {
                    let _ = inner.bytestream.peek_offset_bytes(
                        src_offset,
                        &mut dst[dst_offset..dst_offset + stride_bytes],
                    );
                }
            }
        }

        0
    }

    /// Converts a frame count to a `VlcTick` duration at 48 kHz.
    #[inline]
    pub const fn frames_to_duration(f: u32) -> VlcTick {
        vlc_tick_from_samples(f as i64, AES3_AUDIO_SAMPLE_RATE)
    }

    /// Converts a `VlcTick` duration to a frame count at 48 kHz.
    #[inline]
    pub const fn ticks_duration_to_frames(t: VlcTick) -> u32 {
        let samples = samples_from_vlc_tick(t, AES3_AUDIO_SAMPLE_RATE);
        if samples <= 0 {
            0
        } else if samples > u32::MAX as i64 {
            u32::MAX
        } else {
            samples as u32
        }
    }

    /// Converts a frame count to byte length using the configured subframe count.
    pub fn frames_to_bytes(&self, f: u32) -> usize {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.frames_to_bytes(f)
    }

    /// Converts a byte length to whole frames using the configured subframe count.
    pub fn bytes_to_frames(&self, s: usize) -> u32 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.bytes_to_frames(s)
    }

    /// Computes the signed sample offset from `t` to `buffer_start()`.
    pub fn offset_to_buffer_start(&self, t: VlcTick) -> i32 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.offset_to_buffer_start(t)
    }

    /// Skips and flushes any previously tagged consumed frames.
    pub fn flush_consumed(&self) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.flush_consumed();
    }

    /// Tags `f` virtual samples starting at `from` as consumed.
    pub fn tag_virtual_consumed(&self, from: VlcTick, mut f: u32) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        if inner.buffer_start() == VLC_TICK_INVALID {
            f = 0;
        } else {
            let offset = inner.offset_to_buffer_start(from);
            if offset > 0 {
                let off = offset as u32;
                if off >= f {
                    f = 0;
                } else {
                    f -= off;
                }
            } else if offset < 0 {
                let off = (-offset) as u32;
                if off > f {
                    f = 0;
                } else {
                    f -= off;
                }
            }
        }
        inner.tag_consumed(f);
    }

    /// Advances the buffer head forward to timestamp `t` and flushes consumed bytes.
    pub fn forward_to(&self, t: VlcTick) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        let start = inner.buffer_start();
        if start == VLC_TICK_INVALID || t <= start {
            return;
        }
        let frames = Self::ticks_duration_to_frames(t - start);
        inner.tag_consumed(frames);
        inner.flush_consumed();
    }

    /// Sets the FourCC codec identifier (`VLC_CODEC_S16N`, etc.).
    pub fn set_codec(&self, codec: VlcFourcc) {
        let mut inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.codec = codec;
    }

    /// Returns the FourCC codec identifier.
    pub fn get_codec(&self) -> VlcFourcc {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.codec
    }

    /// Returns the timestamp of the next unread frame in the buffer, or `VLC_TICK_INVALID`.
    pub fn buffer_start(&self) -> VlcTick {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        inner.buffer_start()
    }

    /// Returns the number of virtual samples available starting from `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        if inner.buffer_start() == VLC_TICK_INVALID {
            return 0;
        }

        let mut samples = inner.bytes_to_frames(inner.bytestream.remaining());
        let offset = inner.offset_to_buffer_start(from);
        if offset > 0 {
            samples = samples.saturating_add(offset as u32);
        } else if offset < 0 {
            samples = samples.saturating_sub((-offset) as u32);
        }
        samples
    }

    /// Returns the aligned interleave sample count for non-PCM codecs, or `wanted` for PCM.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let inner = self.inner.lock().expect("Aes3AudioBuffer mutex poisoned");
        if inner.codec == VLC_CODEC_S16N {
            return wanted;
        }
        let Some(block) = inner.bytestream.current_block() else {
            return wanted;
        };
        let mut samples =
            inner.bytes_to_frames(block.data.len().saturating_sub(inner.bytestream.block_offset));
        let offset_samples = inner.offset_to_buffer_start(from);
        if offset_samples > 0 {
            // Align to buffer start
            samples = offset_samples as u32;
        }
        samples
    }
}

/// Source binding one channel of an `Aes3AudioBuffer` to a single AES3 subframe
/// (`AES3AudioSubFrameSource`).
#[derive(Debug, Clone, Default)]
pub struct Aes3AudioSubFrameSource {
    aes3_audio_buffer: Option<Arc<Aes3AudioBuffer>>,
    buffer_subframe_idx: Aes3AudioSubFrameIndex,
}

impl Aes3AudioSubFrameSource {
    /// Creates an unassigned (available) subframe source.
    pub fn new_empty() -> Self {
        Self::default()
    }

    /// Binds a shared `Aes3AudioBuffer` and channel index `idx`.
    pub fn new(buf: Arc<Aes3AudioBuffer>, idx: Aes3AudioSubFrameIndex) -> Self {
        Self {
            aes3_audio_buffer: Some(buf),
            buffer_subframe_idx: idx,
        }
    }

    /// Returns the buffer start timestamp, or `VLC_TICK_INVALID` if unassigned.
    pub fn buffer_start_time(&self) -> VlcTick {
        match &self.aes3_audio_buffer {
            None => VLC_TICK_INVALID,
            Some(buf) => buf.buffer_start(),
        }
    }

    /// Copies up to `count` samples from the underlying buffer into `buf`.
    pub fn copy(
        &self,
        buf: Option<&mut [u8]>,
        count: u32,
        from: VlcTick,
        src_subframe_idx: &Aes3AudioSubFrameIndex,
        width_in_frames: u32,
    ) -> u32 {
        match &self.aes3_audio_buffer {
            None => 0,
            Some(audio_buf) => audio_buf.read(
                buf,
                count,
                from,
                src_subframe_idx,
                &self.buffer_subframe_idx,
                width_in_frames,
            ),
        }
    }

    /// Flushes consumed samples on the underlying buffer, if bound.
    pub fn flush_consumed(&self) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.flush_consumed();
        }
    }

    /// Tags `count` virtual samples starting at `from` as consumed on the underlying buffer.
    pub fn tag_virtual_consumed(&self, from: VlcTick, count: u32) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.tag_virtual_consumed(from, count);
        }
    }

    /// Advances the underlying buffer to timestamp `t`.
    pub fn forward_to(&self, t: VlcTick) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.forward_to(t);
        }
    }

    /// Returns `true` when this subframe source slot is unbound (`aes3AudioBuffer == NULL` in C++).
    pub fn available(&self) -> bool {
        self.aes3_audio_buffer.is_none()
    }

    /// Returns the underlying buffer's codec, or `VlcFourcc(0)` if unbound.
    pub fn get_codec(&self) -> VlcFourcc {
        match &self.aes3_audio_buffer {
            None => VlcFourcc(0),
            Some(buf) => buf.get_codec(),
        }
    }

    /// Returns available virtual samples starting at `from`, or `0` if unbound.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        match &self.aes3_audio_buffer {
            None => 0,
            Some(buf) => buf.available_virtual_samples(from),
        }
    }

    /// Returns aligned interleave samples starting at `from`, or `0` if unbound.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, n: u32) -> u32 {
        match &self.aes3_audio_buffer {
            None => 0,
            Some(buf) => buf.aligned_interleave_in_samples(from, n),
        }
    }
}

/// Pair of AES3 subframe sources forming a full AES3 stereo frame (`AES3AudioFrameSource`).
#[derive(Debug, Clone, Default)]
pub struct Aes3AudioFrameSource {
    pub subframe0: Aes3AudioSubFrameSource,
    pub subframe1: Aes3AudioSubFrameSource,
}

impl Aes3AudioFrameSource {
    /// Creates an empty `Aes3AudioFrameSource` with both subframes unbound.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the earliest valid buffer start timestamp across `subframe0` and `subframe1`.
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

    /// Computes sample count from `buffer_start_time()` up to `t` (`diff / (48000 * 2 * 2)`).
    pub fn samples_up_to_time(&self, t: VlcTick) -> u32 {
        let diff = t - self.buffer_start_time();
        if diff <= 0 {
            0
        } else {
            (diff / ((AES3_AUDIO_SAMPLE_RATE as i64) * 2 * 2)) as u32
        }
    }

    /// Returns the minimum available virtual samples across bound subframes.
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

    /// Returns the maximum aligned interleave sample count across bound subframes.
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

    /// Flushes consumed samples on both subframes.
    pub fn flush_consumed(&self) {
        self.subframe0.flush_consumed();
        self.subframe1.flush_consumed();
    }

    /// Tags `samples` virtual samples starting at `from` as consumed on both subframes.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subframe_index_and_conversions() {
        let invalid = Aes3AudioSubFrameIndex::default();
        assert!(!invalid.is_valid());
        assert_eq!(invalid.index(), MAX_AES3_AUDIO_SUBFRAMES);

        let valid = Aes3AudioSubFrameIndex::new(MAX_AES3_AUDIO_SUBFRAMES - 1);
        assert!(valid.is_valid());

        let buf = Aes3AudioBuffer::new(2);
        assert_eq!(buf.frames_to_bytes(48), 48 * 2 * 2);
        assert_eq!(buf.bytes_to_frames(192), 48);
        assert_eq!(Aes3AudioBuffer::frames_to_duration(48_000), CLOCK_FREQ);
        assert_eq!(Aes3AudioBuffer::ticks_duration_to_frames(CLOCK_FREQ), 48_000);
    }

    #[test]
    fn buffer_read_interleaves_and_offsets_correctly() {
        let buf = Arc::new(Aes3AudioBuffer::new(2));
        // Push 4 stereo frames (2 subframes * 2 bytes = 4 bytes/frame -> 16 bytes)
        let mut raw = Vec::new();
        for f in 0u16..4 {
            let left = (f + 1) * 10;
            let right = (f + 1) * 100;
            raw.extend_from_slice(&left.to_ne_bytes());
            raw.extend_from_slice(&right.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(raw);
        let pts0 = vlc_tick_from_sec(1);
        frame.pts = pts0;
        buf.push(frame);

        assert_eq!(buf.buffer_start(), pts0);
        assert_eq!(buf.available_virtual_samples(pts0), 4);

        // Read channel 1 into destination subframe 0 with width 1 frame (2 subframes/row = 4 bytes/row)
        let mut dst = vec![0u8; 4 * 2 * 2];
        buf.read(
            Some(&mut dst),
            4,
            pts0,
            &Aes3AudioSubFrameIndex::new(0),
            &Aes3AudioSubFrameIndex::new(1),
            1,
        );
        for f in 0..4usize {
            let sample = u16::from_ne_bytes([dst[f * 4], dst[f * 4 + 1]]);
            assert_eq!(sample, ((f + 1) * 100) as u16);
        }

        // At 48 kHz, 6 frames = 125 ticks exact (1_000_000 / 48_000 = 125 / 6).
        let six_frames_dur = Aes3AudioBuffer::frames_to_duration(6);
        assert_eq!(
            buf.available_virtual_samples(pts0 - six_frames_dur),
            10
        );
    }

    #[test]
    fn virtual_consume_flush_and_forward_advance_pts() {
        let buf = Arc::new(Aes3AudioBuffer::new(2));
        // 48 frames = 1 ms at 48 kHz = 1000 ticks
        let data = vec![0xAAu8; 48 * 4];
        let mut frame = VlcFrame::new(data);
        let pts0 = vlc_tick_from_ms(100);
        frame.pts = pts0;
        buf.push(frame);

        buf.tag_virtual_consumed(pts0, 24);
        buf.flush_consumed();
        let expected_start = pts0 + vlc_tick_from_samples(24, 48_000);
        assert_eq!(buf.buffer_start(), expected_start);
        assert_eq!(buf.available_virtual_samples(expected_start), 24);
        assert_eq!(buf.available_virtual_samples(pts0), 48);

        // Forward remaining 24 frames to end of block
        buf.forward_to(pts0 + vlc_tick_from_ms(1));
        assert_eq!(buf.buffer_start(), VLC_TICK_INVALID);
    }

    #[test]
    fn frame_source_combines_subframes() {
        let buf0 = Arc::new(Aes3AudioBuffer::new(2));
        let mut f0 = VlcFrame::new(vec![0u8; 96 * 4]);
        f0.pts = vlc_tick_from_ms(200);
        buf0.push(f0);

        let buf1 = Arc::new(Aes3AudioBuffer::new(2));
        let mut f1 = VlcFrame::new(vec![0u8; 48 * 4]);
        f1.pts = vlc_tick_from_ms(150);
        buf1.push(f1);

        let mut frame_src = Aes3AudioFrameSource::new();
        assert!(frame_src.subframe0.available());
        assert_eq!(frame_src.buffer_start_time(), VLC_TICK_INVALID);

        frame_src.subframe0 = Aes3AudioSubFrameSource::new(buf0, Aes3AudioSubFrameIndex::new(0));
        frame_src.subframe1 = Aes3AudioSubFrameSource::new(buf1, Aes3AudioSubFrameIndex::new(1));
        assert!(!frame_src.subframe0.available());
        assert!(!frame_src.subframe1.available());
        assert_eq!(frame_src.buffer_start_time(), vlc_tick_from_ms(150));
        assert_eq!(frame_src.available_virtual_samples(vlc_tick_from_ms(200)), 0);
        assert_eq!(frame_src.available_virtual_samples(vlc_tick_from_ms(150)), 48);
    }

    #[test]
    fn non_pcm_aligned_interleave_respects_block_boundaries() {
        let buf = Arc::new(Aes3AudioBuffer::new(2));
        let non_pcm_fourcc = VlcFourcc::from_bytes(*b"a52 ");
        buf.set_codec(non_pcm_fourcc);
        assert_eq!(buf.get_codec(), non_pcm_fourcc);

        let mut payload = vec![0u8; 64 * 4];
        payload[4] = 0xf8;
        payload[5] = 0x72;
        let mut frame = VlcFrame::new(payload);
        let pts0 = vlc_tick_from_ms(50);
        frame.pts = pts0;
        buf.push(frame);

        assert_eq!(buf.aligned_interleave_in_samples(pts0, 1920), 64);
        // At 48 kHz, 12 frames = 250 ticks exact (multiples of 6 frames round-trip losslessly).
        let ahead = pts0 - Aes3AudioBuffer::frames_to_duration(12);
        assert_eq!(buf.aligned_interleave_in_samples(ahead, 1920), 12);
    }
}
