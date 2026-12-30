//! Pure-Rust port of `videolan/vlc` `modules/stream_out/sdi/AES3Audio.hpp`.
//!
//! Original C++ header:
//! `AES3Buffer.hpp: AES3 audio buffer`
//! Copyright © 2018 VideoLabs, VideoLAN and VideoLAN Authors
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later / GPL-2.0-or-later).

use std::collections::VecDeque;
use std::mem::size_of;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Maximum number of AES3 audio stereo frames (pairs of subframes).
pub const MAX_AES3_AUDIO_FRAMES: u8 = 8;

/// Maximum number of AES3 audio subframes (`MAX_AES3_AUDIO_FRAMES * 2`).
pub const MAX_AES3_AUDIO_SUBFRAMES: u8 = MAX_AES3_AUDIO_FRAMES * 2;

/// Fixed AES3 SDI audio sample rate in Hz (48 kHz).
pub const AES3_AUDIO_SAMPLE_RATE: u32 = 48_000;

/// Native-endian 16-bit signed PCM codec FourCC (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VlcFourcc::from_bytes(*b"s16b")
} else {
    VlcFourcc::from_bytes(*b"s16l")
};

#[inline]
const fn vlc_tick_from_samples(samples: u32, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

#[inline]
const fn samples_from_vlc_tick(tick: VlcTick, rate: u32) -> u32 {
    if tick <= 0 || rate == 0 {
        return 0;
    }
    ((tick as i128 * rate as i128) / CLOCK_FREQ as i128) as u32
}

/// Index into AES3 audio subframes (`0..MAX_AES3_AUDIO_SUBFRAMES`).
///
/// Mirrors `sdi_sout::AES3AudioSubFrameIndex` in `AES3Audio.hpp`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AES3AudioSubFrameIndex {
    subframeindex: u8,
}

impl Default for AES3AudioSubFrameIndex {
    fn default() -> Self {
        Self::new(MAX_AES3_AUDIO_SUBFRAMES)
    }
}

impl AES3AudioSubFrameIndex {
    /// Creates a new subframe index; values `>= MAX_AES3_AUDIO_SUBFRAMES` are invalid.
    pub const fn new(v: u8) -> Self {
        Self { subframeindex: v }
    }

    /// Returns the raw subframe index value.
    pub const fn index(self) -> u8 {
        self.subframeindex
    }

    /// Returns `true` if the index is within `0..MAX_AES3_AUDIO_SUBFRAMES`.
    pub const fn is_valid(self) -> bool {
        self.subframeindex < MAX_AES3_AUDIO_SUBFRAMES
    }
}

/// Safe pure-Rust equivalent of VLC's `block_bytestream_t`.
#[derive(Debug, Default)]
struct BlockBytestream {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
}

impl BlockBytestream {
    fn push(&mut self, block: VlcFrame) {
        self.blocks.push_back(block);
    }

    fn remaining_bytes(&self) -> usize {
        let total: usize = self.blocks.iter().map(|b| b.data.len()).sum();
        total.saturating_sub(self.block_offset)
    }

    fn front_pts(&self) -> Option<VlcTick> {
        self.blocks.front().map(|b| b.pts)
    }

    fn front_remaining_bytes(&self) -> Option<usize> {
        self.blocks
            .front()
            .map(|b| b.data.len().saturating_sub(self.block_offset))
    }

    fn peek_offset_bytes(&self, offset: usize, dst: &mut [u8]) -> bool {
        if dst.is_empty() {
            return true;
        }
        let mut to_skip = self.block_offset.saturating_add(offset);
        let mut written = 0usize;

        for block in &self.blocks {
            if to_skip >= block.data.len() {
                to_skip -= block.data.len();
                continue;
            }
            let avail = &block.data[to_skip..];
            let need = dst.len() - written;
            let take = avail.len().min(need);
            dst[written..written + take].copy_from_slice(&avail[..take]);
            written += take;
            to_skip = 0;
            if written == dst.len() {
                return true;
            }
        }
        false
    }

    fn skip_and_flush(&mut self, bytes: usize) {
        if bytes > self.remaining_bytes() {
            self.empty();
            return;
        }
        let mut rem = bytes;
        while rem > 0 {
            let Some(front) = self.blocks.front() else {
                self.block_offset = 0;
                return;
            };
            let avail = front.data.len().saturating_sub(self.block_offset);
            if rem >= avail {
                rem -= avail;
                self.blocks.pop_front();
                self.block_offset = 0;
            } else {
                self.block_offset += rem;
                rem = 0;
            }
        }
        while let Some(front) = self.blocks.front() {
            if self.block_offset >= front.data.len() {
                self.block_offset -= front.data.len();
                self.blocks.pop_front();
            } else {
                break;
            }
        }
    }

    fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
    }
}

#[derive(Debug)]
struct AES3AudioBufferState {
    bytestream: BlockBytestream,
    buffersubframes: u8,
    toconsume: u32,
    codec: VlcFourcc,
}

impl AES3AudioBufferState {
    fn frames_to_bytes(&self, f: u32) -> usize {
        (f as usize)
            .saturating_mul(size_of::<u16>())
            .saturating_mul(self.buffersubframes as usize)
    }

    fn frames_to_duration(&self, f: u32) -> VlcTick {
        vlc_tick_from_samples(f, AES3_AUDIO_SAMPLE_RATE)
    }

    fn bytes_to_frames(&self, s: usize) -> u32 {
        let frame_bytes = size_of::<u16>() * (self.buffersubframes as usize);
        if frame_bytes == 0 {
            return 0;
        }
        (s / frame_bytes) as u32
    }

    fn ticks_duration_to_frames(&self, t: VlcTick) -> u32 {
        samples_from_vlc_tick(t, AES3_AUDIO_SAMPLE_RATE)
    }

    fn buffer_start(&self) -> VlcTick {
        match self.bytestream.front_pts() {
            Some(pts) if pts != VLC_TICK_INVALID => {
                let offset_frames = self.bytes_to_frames(self.bytestream.block_offset);
                pts.saturating_add(self.frames_to_duration(offset_frames))
            }
            _ => VLC_TICK_INVALID,
        }
    }

    fn offset_to_buffer_start(&self, t: VlcTick) -> i32 {
        let bufferstart = self.buffer_start();
        if bufferstart == VLC_TICK_INVALID {
            return 0;
        }
        if t >= bufferstart {
            -(self.ticks_duration_to_frames(t - bufferstart).min(i32::MAX as u32) as i32)
        } else {
            self.ticks_duration_to_frames(bufferstart - t).min(i32::MAX as u32) as i32
        }
    }

    fn tag_consumed(&mut self, f: u32) {
        self.toconsume = f;
    }

    fn flush_consumed(&mut self) {
        if self.toconsume > 0 {
            let bytes = self.frames_to_bytes(self.toconsume);
            self.bytestream.skip_and_flush(bytes);
            self.toconsume = 0;
        }
    }
}

/// Thread-safe AES3 audio sample buffer backing one or more SDI subframe sources.
///
/// Mirrors `sdi_sout::AES3AudioBuffer` in `AES3Audio.hpp`.
#[derive(Debug)]
pub struct AES3AudioBuffer {
    state: Mutex<AES3AudioBufferState>,
}

impl Default for AES3AudioBuffer {
    fn default() -> Self {
        Self::new(0)
    }
}

impl AES3AudioBuffer {
    /// Creates a new `AES3AudioBuffer` configured for `count` subframes per frame.
    pub fn new(count: u8) -> Self {
        Self {
            state: Mutex::new(AES3AudioBufferState {
                bytestream: BlockBytestream::default(),
                buffersubframes: count,
                toconsume: 0,
                codec: VLC_CODEC_S16N,
            }),
        }
    }

    /// Sets the number of interleaved 16-bit subframes per audio frame.
    pub fn set_sub_frames_count(&self, c: u8) {
        if let Ok(mut guard) = self.state.lock() {
            guard.buffersubframes = c;
        }
    }

    /// Returns the PTS of the next unread sample in the buffer, or `VLC_TICK_INVALID`.
    pub fn buffer_start(&self) -> VlcTick {
        self.state
            .lock()
            .map(|g| g.buffer_start())
            .unwrap_or(VLC_TICK_INVALID)
    }

    /// Returns the number of virtual samples available from timestamp `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        let Ok(guard) = self.state.lock() else {
            return 0;
        };
        if guard.buffer_start() == VLC_TICK_INVALID {
            return 0;
        }
        let mut samples = guard.bytes_to_frames(guard.bytestream.remaining_bytes());
        let offset = guard.offset_to_buffer_start(from);
        if offset > 0 {
            samples = samples.saturating_add(offset as u32);
        } else if offset < 0 {
            let abs_off = (-offset) as u32;
            samples = samples.saturating_sub(abs_off);
        }
        samples
    }

    /// Returns the aligned interleave sample count for `from` given `wanted` samples.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        let Ok(guard) = self.state.lock() else {
            return wanted;
        };
        if guard.codec == VLC_CODEC_S16N {
            return wanted;
        }
        let Some(front_rem) = guard.bytestream.front_remaining_bytes() else {
            return wanted;
        };
        let mut samples = guard.bytes_to_frames(front_rem);
        let offset_samples = guard.offset_to_buffer_start(from);
        if offset_samples > 0 {
            samples = offset_samples as u32;
        }
        samples
    }

    /// Enqueues an audio frame (`block_t` / `VlcFrame`) into the bytestream.
    pub fn push(&self, block: VlcFrame) {
        if let Ok(mut guard) = self.state.lock() {
            guard.bytestream.push(block);
        }
    }

    /// Reads up to `count` 16-bit samples for `src_channel_idx` starting at `from`
    /// into `dstbuf` at `dst_subframe_idx` with frame stride `dst_frames_width`.
    ///
    /// Matches upstream `AES3AudioBuffer::read` (returns `0`).
    pub fn read(
        &self,
        dstbuf: &mut [u8],
        mut count: u32,
        from: VlcTick,
        dst_subframe_idx: AES3AudioSubFrameIndex,
        src_channel_idx: AES3AudioSubFrameIndex,
        dst_frames_width: u32,
    ) -> u32 {
        let Ok(guard) = self.state.lock() else {
            return 0;
        };
        if !src_channel_idx.is_valid() || src_channel_idx.index() >= guard.buffersubframes {
            return 0;
        }

        let offset = guard.offset_to_buffer_start(from);
        if offset.unsigned_abs() >= count {
            return 0;
        }

        let mut dstpad: u32 = 0;
        let mut skip: u32 = 0;
        if offset > 0 {
            dstpad = offset as u32;
            count -= dstpad;
        } else if offset < 0 {
            skip = (-offset) as u32;
            count -= skip;
        }

        let subframes = guard.buffersubframes as usize;
        let src_ch = src_channel_idx.index() as usize;
        let dst_sub = dst_subframe_idx.index() as usize;
        let dst_stride = 2usize.saturating_mul(dst_frames_width as usize);
        let sample_bytes = size_of::<u16>();

        for i in 0..count as usize {
            let src_offset = sample_bytes * ((i + skip as usize) * subframes + src_ch);
            let dst_offset = sample_bytes * ((i + dstpad as usize) * dst_stride + dst_sub);
            if dst_offset
                .checked_add(sample_bytes)
                .is_some_and(|end| end <= dstbuf.len())
            {
                let mut sample = [0u8; 2];
                if guard.bytestream.peek_offset_bytes(src_offset, &mut sample) {
                    dstbuf[dst_offset..dst_offset + sample_bytes].copy_from_slice(&sample);
                }
            }
        }

        0
    }

    /// Flushes any samples previously marked via `tag_virtual_consumed`.
    pub fn flush_consumed(&self) {
        if let Ok(mut guard) = self.state.lock() {
            guard.flush_consumed();
        }
    }

    /// Marks `f` virtual samples starting at `from` as pending consumption.
    pub fn tag_virtual_consumed(&self, from: VlcTick, mut f: u32) {
        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        if guard.buffer_start() == VLC_TICK_INVALID {
            f = 0;
        } else {
            let offset = guard.offset_to_buffer_start(from);
            if offset > 0 {
                let off = offset as u32;
                f = f.saturating_sub(off);
            } else if offset < 0 {
                let abs_off = (-offset) as u32;
                if abs_off > f {
                    f = 0;
                } else {
                    f -= abs_off;
                }
            }
        }
        guard.tag_consumed(f);
    }

    /// Advances the buffer by discarding samples up to timestamp `t`.
    pub fn forward_to(&self, t: VlcTick) {
        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        let start = guard.buffer_start();
        if start == VLC_TICK_INVALID || t <= start {
            return;
        }
        let frames = guard.ticks_duration_to_frames(t - start);
        guard.tag_consumed(frames);
        guard.flush_consumed();
    }

    /// Sets the buffer's audio codec FourCC.
    pub fn set_codec(&self, codec: VlcFourcc) {
        if let Ok(mut guard) = self.state.lock() {
            guard.codec = codec;
        }
    }

    /// Returns the buffer's audio codec FourCC.
    pub fn get_codec(&self) -> VlcFourcc {
        self.state
            .lock()
            .map(|g| g.codec)
            .unwrap_or(VlcFourcc(0))
    }
}

/// Source view over a single subframe (channel) inside an `AES3AudioBuffer`.
///
/// Mirrors `sdi_sout::AES3AudioSubFrameSource` in `AES3Audio.hpp`.
#[derive(Debug, Clone, Default)]
pub struct AES3AudioSubFrameSource {
    aes3_audio_buffer: Option<Arc<AES3AudioBuffer>>,
    buffer_sub_frame_idx: AES3AudioSubFrameIndex,
}

impl AES3AudioSubFrameSource {
    /// Creates an unassigned (available) subframe source.
    pub fn new() -> Self {
        Self::default()
    }

    /// Binds a subframe source to `buf` and channel index `idx`.
    pub fn with_buffer(buf: Arc<AES3AudioBuffer>, idx: AES3AudioSubFrameIndex) -> Self {
        Self {
            aes3_audio_buffer: Some(buf),
            buffer_sub_frame_idx: idx,
        }
    }

    /// Returns `true` when no buffer is bound to this subframe slot
    /// (matching upstream `AES3AudioSubFrameSource::available()`).
    pub fn available(&self) -> bool {
        self.aes3_audio_buffer.is_none()
    }

    /// Returns the buffer start PTS, or `VLC_TICK_INVALID` if unassigned/empty.
    pub fn buffer_start_time(&self) -> VlcTick {
        match &self.aes3_audio_buffer {
            None => VLC_TICK_INVALID,
            Some(buf) => buf.buffer_start(),
        }
    }

    /// Copies up to `count` samples from `from` into `buf` at `dst_subframe_idx`.
    pub fn copy(
        &self,
        buf: &mut [u8],
        count: u32,
        from: VlcTick,
        dst_subframe_idx: AES3AudioSubFrameIndex,
        width_in_frames: u32,
    ) -> u32 {
        let Some(audio_buf) = &self.aes3_audio_buffer else {
            return 0;
        };
        audio_buf.read(
            buf,
            count,
            from,
            dst_subframe_idx,
            self.buffer_sub_frame_idx,
            width_in_frames,
        )
    }

    /// Flushes consumed samples on the underlying buffer.
    pub fn flush_consumed(&self) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.flush_consumed();
        }
    }

    /// Marks `count` virtual samples starting at `from` for consumption.
    pub fn tag_virtual_consumed(&self, from: VlcTick, count: u32) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.tag_virtual_consumed(from, count);
        }
    }

    /// Discards samples prior to `t` on the underlying buffer.
    pub fn forward_to(&self, t: VlcTick) {
        if let Some(buf) = &self.aes3_audio_buffer {
            buf.forward_to(t);
        }
    }

    /// Returns available virtual samples starting at `from`.
    pub fn available_virtual_samples(&self, from: VlcTick) -> u32 {
        match &self.aes3_audio_buffer {
            None => 0,
            Some(buf) => buf.available_virtual_samples(from),
        }
    }

    /// Returns aligned interleave sample count for `from` given `wanted`.
    pub fn aligned_interleave_in_samples(&self, from: VlcTick, wanted: u32) -> u32 {
        match &self.aes3_audio_buffer {
            None => 0,
            Some(buf) => buf.aligned_interleave_in_samples(from, wanted),
        }
    }

    /// Returns the codec FourCC of the underlying buffer, or `VlcFourcc(0)` if unbound.
    pub fn get_codec(&self) -> VlcFourcc {
        match &self.aes3_audio_buffer {
            None => VlcFourcc(0),
            Some(buf) => buf.get_codec(),
        }
    }
}

/// Paired AES3 audio frame source containing two subframes (`subframe0`, `subframe1`).
///
/// Mirrors `sdi_sout::AES3AudioFrameSource` in `AES3Audio.hpp`.
#[derive(Debug, Clone, Default)]
pub struct AES3AudioFrameSource {
    pub subframe0: AES3AudioSubFrameSource,
    pub subframe1: AES3AudioSubFrameSource,
}

impl AES3AudioFrameSource {
    /// Creates an empty `AES3AudioFrameSource` with both subframes unassigned.
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the earliest valid `buffer_start_time` across `subframe0` and `subframe1`.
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

    /// Returns sample count up to timestamp `t` matching upstream `samplesUpToTime`.
    pub fn samples_up_to_time(&self, t: VlcTick) -> u32 {
        let diff = t.saturating_sub(self.buffer_start_time());
        if diff <= 0 {
            return 0;
        }
        (diff / (AES3_AUDIO_SAMPLE_RATE as i64 * 2 * 2)) as u32
    }

    /// Returns the available virtual samples across the bound subframes from `from`.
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
    fn subframe_index_bounds_and_constants() {
        assert_eq!(MAX_AES3_AUDIO_FRAMES, 8);
        assert_eq!(MAX_AES3_AUDIO_SUBFRAMES, 16);

        let default_idx = AES3AudioSubFrameIndex::default();
        assert_eq!(default_idx.index(), 16);
        assert!(!default_idx.is_valid());

        let valid_idx = AES3AudioSubFrameIndex::new(15);
        assert_eq!(valid_idx.index(), 15);
        assert!(valid_idx.is_valid());
        assert!(AES3AudioSubFrameIndex::new(0).is_valid());
    }

    #[test]
    fn buffer_push_read_consume_and_forward() {
        let buf = AES3AudioBuffer::new(2);
        assert_eq!(buf.buffer_start(), VLC_TICK_INVALID);
        assert_eq!(buf.get_codec(), VLC_CODEC_S16N);

        // 48 samples @ 48 kHz = 1 ms = 1000 ticks; 2 subframes * 2 bytes = 4 bytes/sample.
        let mut data = Vec::with_capacity(48 * 4);
        for i in 0..48u16 {
            data.extend_from_slice(&i.to_le_bytes());
            data.extend_from_slice(&(i + 1000).to_le_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.pts = vlc_tick_from_ms(100);
        buf.push(frame);

        assert_eq!(buf.buffer_start(), vlc_tick_from_ms(100));
        assert_eq!(buf.available_virtual_samples(vlc_tick_from_ms(100)), 48);
        // 0.5 ms earlier -> 24 padding samples + 48 buffered samples = 72 virtual samples.
        assert_eq!(buf.available_virtual_samples(vlc_tick_from_ms(100) - 500), 72);

        // Read channel 1 into destination subframe 0 (width=1 => stride 2 u16s per frame).
        let mut dst = vec![0u8; 4 * 4];
        buf.read(
            &mut dst,
            4,
            vlc_tick_from_ms(100),
            AES3AudioSubFrameIndex::new(0),
            AES3AudioSubFrameIndex::new(1),
            1,
        );
        assert_eq!(u16::from_le_bytes([dst[0], dst[1]]), 1000);
        assert_eq!(u16::from_le_bytes([dst[4], dst[5]]), 1001);
        assert_eq!(u16::from_le_bytes([dst[12], dst[13]]), 1003);

        // Consume first 24 samples (500 ticks) and verify PTS advances.
        buf.tag_virtual_consumed(vlc_tick_from_ms(100), 24);
        buf.flush_consumed();
        assert_eq!(buf.buffer_start(), vlc_tick_from_ms(100) + 500);
        assert_eq!(buf.available_virtual_samples(buf.buffer_start()), 24);

        // Forward past remaining samples empties the buffer.
        buf.forward_to(vlc_tick_from_ms(102));
        assert_eq!(buf.buffer_start(), VLC_TICK_INVALID);
    }

    #[test]
    fn frame_source_pairing_and_interleave() {
        let buf = Arc::new(AES3AudioBuffer::new(2));
        let mut frame = VlcFrame::new(vec![0u8; 96 * 4]);
        frame.pts = vlc_tick_from_ms(50);
        buf.push(frame);

        let mut pair = AES3AudioFrameSource::new();
        assert!(pair.subframe0.available());
        assert!(pair.subframe1.available());
        assert_eq!(pair.buffer_start_time(), VLC_TICK_INVALID);

        pair.subframe0 =
            AES3AudioSubFrameSource::with_buffer(Arc::clone(&buf), AES3AudioSubFrameIndex::new(0));
        pair.subframe1 =
            AES3AudioSubFrameSource::with_buffer(Arc::clone(&buf), AES3AudioSubFrameIndex::new(1));

        assert!(!pair.subframe0.available());
        assert_eq!(pair.buffer_start_time(), vlc_tick_from_ms(50));
        assert_eq!(pair.available_virtual_samples(vlc_tick_from_ms(50)), 96);
        assert_eq!(pair.aligned_interleave_in_samples(vlc_tick_from_ms(50), 64), 64);

        // Non-S16N codec aligns to buffered block size.
        buf.set_codec(VlcFourcc::from_bytes(*b"a52 "));
        assert_eq!(pair.aligned_interleave_in_samples(vlc_tick_from_ms(50), 64), 96);

        // Zero subframe count must safely avoid division by zero.
        let empty_cfg = AES3AudioBuffer::new(0);
        empty_cfg.push(VlcFrame::new(vec![0u8; 16]));
        assert_eq!(empty_cfg.available_virtual_samples(VLC_TICK_0), 0);
    }
}
