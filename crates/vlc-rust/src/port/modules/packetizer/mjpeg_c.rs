//! Pure-Rust port of `videolan/vlc` `modules/packetizer/mjpeg.c` (MJPEG video packetizer).
//!
//! Upstream provenance:
//! - Source file: `modules/packetizer/mjpeg.c`
//! - Copyright (C) 2018 VideoLabs, VLC authors and VideoLAN
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// FourCC identifier for Motion JPEG (`VLC_CODEC_MJPG`).
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");

/// MJPEG access unit startcode prefix (`FF D8 FF E0`, SOI + APP0).
/// Note that [`startcode_find`] accepts any `FF D8 FF (E0..=FF)` APPn marker.
pub const MJPG_STARTCODE: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

/// Minimum access unit size enforced by the MJPEG packetizer (`packetizer_Init(..., 295, ...)`).
pub const MJPG_AU_MIN_SIZE: usize = 295;

/// Fallback framerate numerator when the input format does not specify one.
pub const MJPG_DEFAULT_FPS_NUM: u32 = 30_000;

/// Fallback framerate denominator when the input format does not specify one.
pub const MJPG_DEFAULT_FPS_DEN: u32 = 1_001;

/// Module metadata matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_DESCRIPTION: &str = "MJPEG video packetizer";
pub const MODULE_CAPABILITY: &str = "video packetizer";
pub const MODULE_SCORE: i32 = 50;

/// Frame / block flags mirroring `vlc_frame.h` / `vlc_block.h`.
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;
pub const BLOCK_FLAG_TYPE_I: u32 = 0x0002;
pub const BLOCK_FLAG_CORRUPTED: u32 = 0x0400;
pub const BLOCK_FLAG_AU_END: u32 = 0x0800;

const JPEG_MARKER_PREFIX: u8 = 0xFF;
const JPEG_MARKER_SOI: u8 = 0xD8;
const JPEG_MARKER_APP_MASK: u8 = 0xE0;
const JPEG_MARKER_SOF0: u8 = 0xC0;

/// Reads a big-endian 16-bit unsigned integer (`GetWBE`).
#[inline]
pub fn read_u16_be(data: &[u8]) -> Option<u16> {
    if data.len() < 2 {
        None
    } else {
        Some(u16::from_be_bytes([data[0], data[1]]))
    }
}

/// Checks whether a 4-byte window matches an MJPEG SOI + APPn startcode
/// (`FF D8 FF` followed by a byte with `(b3 & 0xE0) == 0xE0`).
#[inline]
pub const fn is_mjpg_startcode(window: [u8; 4]) -> bool {
    window[0] == JPEG_MARKER_PREFIX
        && window[1] == JPEG_MARKER_SOI
        && window[2] == JPEG_MARKER_PREFIX
        && (window[3] & JPEG_MARKER_APP_MASK) == JPEG_MARKER_APP_MASK
}

/// Finds the byte offset of the first MJPEG startcode in `data` (`startcode_Find`).
pub fn startcode_find(data: &[u8]) -> Option<usize> {
    let mut pos = 0;
    while pos + 3 < data.len() {
        let rel = data[pos..].iter().position(|&b| b == JPEG_MARKER_PREFIX)?;
        pos += rel;
        if pos + 3 >= data.len() {
            break;
        }
        if data[pos + 1] == JPEG_MARKER_SOI
            && data[pos + 2] == JPEG_MARKER_PREFIX
            && (data[pos + 3] & JPEG_MARKER_APP_MASK) == JPEG_MARKER_APP_MASK
        {
            return Some(pos);
        }
        pos += 1;
    }
    None
}

/// Video format fields used by `modules/packetizer/mjpeg.c` (`video_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFormat {
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub video: VideoFormat,
}

impl Default for EsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_MJPG,
            video: VideoFormat::default(),
        }
    }
}

impl EsFormat {
    /// Creates a new video elementary stream format for the given codec.
    pub fn new_video(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            video: VideoFormat::default(),
        }
    }
}

/// Error-free rational timestamp accumulator mirroring `date_t` (`src/misc/mtime.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Date {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for Date {
    fn default() -> Self {
        Self::new(MJPG_DEFAULT_FPS_NUM, MJPG_DEFAULT_FPS_DEN)
    }
}

impl Date {
    /// Initializes a `Date` with `date = VLC_TICK_INVALID` (`date_Init`).
    pub const fn new(divider_num: u32, divider_den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num,
            divider_den,
            remainder: 0,
        }
    }

    /// Re-initializes an existing `Date` (`date_Init`).
    pub fn init(&mut self, divider_num: u32, divider_den: u32) {
        *self = Self::new(divider_num, divider_den);
    }

    /// Changes the timebase while rescaling any accumulated remainder (`date_Change`).
    pub fn change(&mut self, divider_num: u32, divider_den: u32) {
        if self.divider_num != 0 {
            let scaled = (self.remainder as u64) * (divider_num as u64) / (self.divider_num as u64);
            self.remainder = scaled as u32;
        } else {
            self.remainder = 0;
        }
        self.divider_num = divider_num;
        self.divider_den = divider_den;
    }

    /// Sets the current timestamp and clears the fractional remainder (`date_Set`).
    #[inline]
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Returns the current timestamp (`date_Get`).
    #[inline]
    pub const fn get(&self) -> VlcTick {
        self.date
    }

    /// Advances the timestamp by `count` ticks/frames using Bresenham error accumulation (`date_Increment`).
    pub fn increment(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem = (dividend % div) as u32;

        self.date = self.date.saturating_add(quot);
        let total_rem = (self.remainder as u64) + (rem as u64);
        let num = self.divider_num as u64;
        if total_rem >= num {
            self.date = self.date.saturating_add(1);
            self.remainder = (total_rem - num) as u32;
        } else {
            self.remainder = total_rem as u32;
        }

        self.date
    }

    /// Moves the timestamp backward by `count` ticks/frames (`date_Decrement`).
    pub fn decrement(&mut self, count: u32) -> VlcTick {
        if self.date == VLC_TICK_INVALID || self.divider_num == 0 {
            return VLC_TICK_INVALID;
        }
        let dividend = (count as i128) * (CLOCK_FREQ as i128) * (self.divider_den as i128);
        let div = self.divider_num as i128;
        let quot = (dividend / div) as i64;
        let rem_adjust = (dividend % div) as u32;

        self.date = self.date.saturating_sub(quot);
        if self.remainder < rem_adjust {
            self.date = self.date.saturating_sub(1);
            let adjusted = (self.remainder as u64) + (self.divider_num as u64) - (rem_adjust as u64);
            self.remainder = adjusted as u32;
        } else {
            self.remainder -= rem_adjust;
        }

        self.date
    }
}

/// Internal bytestream buffer mirroring `block_bytestream_t` (`vlc_block_helper.h`).
#[derive(Debug, Clone, Default)]
struct Bytestream {
    blocks: VecDeque<VlcFrame>,
    block_offset: usize,
    total_bytes: usize,
}

impl Bytestream {
    fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    fn remaining(&self) -> usize {
        self.total_bytes.saturating_sub(self.block_offset)
    }

    fn push(&mut self, frame: VlcFrame) {
        self.total_bytes += frame.data.len();
        self.blocks.push_back(frame);
    }

    fn empty(&mut self) {
        self.blocks.clear();
        self.block_offset = 0;
        self.total_bytes = 0;
    }

    fn flush(&mut self) {
        while let Some(front) = self.blocks.front() {
            if self.block_offset >= front.data.len() {
                let len = front.data.len();
                self.block_offset -= len;
                self.total_bytes -= len;
                self.blocks.pop_front();
            } else {
                break;
            }
        }
    }

    fn front_mut(&mut self) -> Option<&mut VlcFrame> {
        self.flush();
        self.blocks.front_mut()
    }

    fn pop(&mut self) -> Option<VlcFrame> {
        self.flush();
        if self.blocks.is_empty() {
            None
        } else if self.blocks.len() == 1 {
            let mut blk = self.blocks.pop_front()?;
            if self.block_offset > 0 {
                let drain_len = self.block_offset.min(blk.data.len());
                blk.data.drain(..drain_len);
            }
            self.block_offset = 0;
            self.total_bytes = 0;
            Some(blk)
        } else {
            let blk = self.blocks.pop_back()?;
            self.total_bytes -= blk.data.len();
            Some(blk)
        }
    }

    fn get_bytes(&mut self, mut dst: Option<&mut [u8]>, len: usize) -> bool {
        if self.remaining() < len {
            return false;
        }
        let mut rem = len;
        let mut dst_off = 0;
        let mut idx = 0;
        let mut off = self.block_offset;

        while rem > 0 {
            let blk = &self.blocks[idx];
            let avail = blk.data.len().saturating_sub(off);
            let take = rem.min(avail);
            if take > 0 {
                if let Some(out) = dst.as_deref_mut() {
                    out[dst_off..dst_off + take].copy_from_slice(&blk.data[off..off + take]);
                    dst_off += take;
                }
            }
            rem -= take;
            if rem == 0 {
                off += take;
                break;
            }
            idx += 1;
            off = 0;
        }

        for _ in 0..idx {
            if let Some(popped) = self.blocks.pop_front() {
                self.total_bytes -= popped.data.len();
            }
        }
        self.block_offset = off;
        true
    }

    fn skip_bytes(&mut self, len: usize) -> bool {
        self.get_bytes(None, len)
    }

    fn peek_4_at(&self, mut blk_idx: usize, mut off: usize) -> Option<[u8; 4]> {
        let mut out = [0u8; 4];
        let mut collected = 0;
        while collected < 4 {
            let blk = self.blocks.get(blk_idx)?;
            if off < blk.data.len() {
                let avail = blk.data.len() - off;
                let take = (4 - collected).min(avail);
                out[collected..collected + take].copy_from_slice(&blk.data[off..off + take]);
                collected += take;
                off += take;
            } else {
                blk_idx += 1;
                off = 0;
            }
        }
        Some(out)
    }

    fn find_startcode_from_offset(&self, offset: usize) -> Option<usize> {
        let mut skip = self.block_offset.checked_add(offset)?;
        let mut blk_idx = 0;
        while let Some(blk) = self.blocks.get(blk_idx) {
            if skip < blk.data.len() {
                break;
            }
            skip -= blk.data.len();
            blk_idx += 1;
        }

        let mut pos = offset;
        let mut cur_off = skip;

        while let Some(blk) = self.blocks.get(blk_idx) {
            let len = blk.data.len();
            if cur_off + 3 < len {
                if let Some(rel) = startcode_find(&blk.data[cur_off..]) {
                    return Some(pos + rel);
                }
                let advance = (len - 3) - cur_off;
                pos += advance;
                cur_off = len - 3;
            }

            while cur_off < len {
                if let Some(win) = self.peek_4_at(blk_idx, cur_off) {
                    if is_mjpg_startcode(win) {
                        return Some(pos);
                    }
                }
                cur_off += 1;
                pos += 1;
            }

            blk_idx += 1;
            cur_off = 0;
        }

        None
    }
}

/// MJPEG video packetizer (`decoder_t` + `decoder_sys_t` + `packetizer_t`).
#[derive(Debug, Clone)]
pub struct MjpegPacketizer {
    fmt_in: EsFormat,
    fmt_out: EsFormat,
    bytestream: Bytestream,
    synced: bool,
    next_block_flags: u32,
    date: Date,
}

impl MjpegPacketizer {
    /// Opens an MJPEG packetizer for `fmt_in` (`Open`).
    pub fn open(fmt_in: &EsFormat) -> VlcResult<Self> {
        if fmt_in.codec != VLC_CODEC_MJPG {
            return Err(VlcError::Generic(format!(
                "unsupported codec {}, expected MJPG",
                fmt_in.codec
            )));
        }

        let date = if fmt_in.video.frame_rate != 0 && fmt_in.video.frame_rate_base != 0 {
            Date::new(fmt_in.video.frame_rate, fmt_in.video.frame_rate_base)
        } else {
            Date::new(MJPG_DEFAULT_FPS_NUM, MJPG_DEFAULT_FPS_DEN)
        };

        Ok(Self {
            fmt_in: fmt_in.clone(),
            fmt_out: fmt_in.clone(),
            bytestream: Bytestream::default(),
            synced: false,
            next_block_flags: 0,
            date,
        })
    }

    /// Releases packetizer resources (`Close`).
    pub fn close(mut self) {
        self.bytestream.empty();
    }

    /// Returns a reference to the input format.
    pub fn fmt_in(&self) -> &EsFormat {
        &self.fmt_in
    }

    /// Returns a reference to the output format (updated with parsed SOF0 dimensions).
    pub fn fmt_out(&self) -> &EsFormat {
        &self.fmt_out
    }

    /// Returns the flags queued for the next output frame.
    pub fn next_block_flags(&self) -> u32 {
        self.next_block_flags
    }

    /// Returns the internal timestamp accumulator.
    pub fn date(&self) -> &Date {
        &self.date
    }

    /// Flushes buffered data and marks a discontinuity (`PacketizeFlush`).
    pub fn flush(&mut self) {
        self.date.set(VLC_TICK_INVALID);
        self.next_block_flags = BLOCK_FLAG_DISCONTINUITY;
        self.synced = false;
        self.bytestream.empty();
        self.reset(true);
    }

    /// Internal reset callback (`PacketizeReset`).
    fn reset(&mut self, _flush: bool) {
        self.date.set(VLC_TICK_INVALID);
        self.next_block_flags = BLOCK_FLAG_DISCONTINUITY;
    }

    /// Parses JPEG marker segments for SOF0 dimensions and resolves frame timestamps/flags (`PacketizeParse`).
    pub fn parse(&mut self, ts_used: &mut bool, mut frame: VlcFrame) -> Option<VlcFrame> {
        if let Some(mut buf) = frame.data.get(2..) {
            while buf.len() > 4 && buf[0] == JPEG_MARKER_PREFIX {
                let marker_len = u16::from_be_bytes([buf[2], buf[3]]) as usize;
                let size = 2 + marker_len;
                if size > buf.len() {
                    break;
                }
                if buf[1] == JPEG_MARKER_SOF0 && buf.len() > 9 {
                    let height = u16::from_be_bytes([buf[5], buf[6]]) as u32;
                    let width = u16::from_be_bytes([buf[7], buf[8]]) as u32;
                    if height != 0
                        && width != 0
                        && (self.fmt_out.video.height != height || self.fmt_out.video.width != width)
                    {
                        self.fmt_out.video.width = width;
                        self.fmt_out.video.visible_width = width;
                        self.fmt_out.video.height = height;
                        self.fmt_out.video.visible_height = height;
                    }
                    break;
                }
                buf = &buf[size..];
            }
        }

        if frame.dts == VLC_TICK_INVALID {
            frame.dts = frame.pts;
        } else if frame.pts == VLC_TICK_INVALID {
            frame.pts = frame.dts;
        }

        let prev_dts = self.date.get();
        if frame.dts != VLC_TICK_INVALID {
            self.date.set(frame.dts);
        } else if self.fmt_in.video.frame_rate != 0 && self.fmt_in.video.frame_rate_base != 0 {
            self.date.increment(1);
            let d = self.date.get();
            frame.dts = d;
            frame.pts = d;
        }

        if prev_dts != VLC_TICK_INVALID && frame.dts != VLC_TICK_INVALID {
            frame.length = frame.dts - prev_dts;
        }

        *ts_used = true;

        frame.flags = self.next_block_flags | BLOCK_FLAG_TYPE_I;
        self.next_block_flags = 0;

        Some(frame)
    }

    /// Validates a parsed access unit (`PacketizeValidate`).
    #[inline]
    pub fn validate(&self, _frame: &VlcFrame) -> VlcResult<()> {
        Ok(())
    }

    /// Packetizes incoming MJPEG bytes, matching `Packetize` / `packetizer_Packetize`.
    ///
    /// Pass `Some(&mut Some(frame))` to feed data (a remaining slice may be left in the
    /// `Option` if the input contained multiple access units; loop until `None` is returned).
    /// Pass `None` to drain buffered access units at end-of-stream.
    pub fn packetize(&mut self, mut block: Option<&mut Option<VlcFrame>>) -> Option<VlcFrame> {
        let is_draining = block.is_none();

        if let Some(slot) = block.as_deref() {
            if slot.is_none() && self.bytestream.is_empty() {
                return None;
            }
        }

        if is_draining && self.bytestream.is_empty() {
            return None;
        }

        if let Some(slot) = block.as_deref_mut() {
            let has_discont_or_corrupt = slot
                .as_ref()
                .map(|f| (f.flags & (BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_CORRUPTED)) != 0)
                .unwrap_or(false);
            if has_discont_or_corrupt {
                if let Some(drained) = self.packetize(None) {
                    return Some(drained);
                }
                self.synced = false;
                self.bytestream.empty();
                self.reset(false);
            }
        }

        if let Some(slot) = block.as_deref_mut() {
            if let Some(in_frame) = slot.take() {
                self.bytestream.push(in_frame);
            }
        }

        loop {
            if !self.synced {
                let Some(startcode_offset) = self.bytestream.find_startcode_from_offset(0) else {
                    return None;
                };
                self.synced = true;
                if startcode_offset > 0 {
                    self.bytestream.skip_bytes(startcode_offset);
                    self.bytestream.flush();
                }
            }

            let block_size = match self
                .bytestream
                .find_startcode_from_offset(MJPG_STARTCODE.len())
            {
                Some(offset) => offset,
                None => {
                    if !is_draining || self.bytestream.is_empty() {
                        return None;
                    }
                    let remaining = self.bytestream.remaining();
                    if remaining == 0 {
                        return None;
                    }
                    let front_au_end = self
                        .bytestream
                        .front_mut()
                        .map(|f| (f.flags & BLOCK_FLAG_AU_END) != 0)
                        .unwrap_or(false);
                    if remaining <= MJPG_STARTCODE.len() && !front_au_end {
                        self.bytestream.skip_bytes(remaining);
                        return None;
                    }
                    remaining
                }
            };

            self.bytestream.flush();
            self.synced = false;

            if block_size < MJPG_AU_MIN_SIZE {
                self.bytestream.skip_bytes(block_size);
                return None;
            }

            let (front_pts, front_dts, front_au_end, front_len) = match self.bytestream.front_mut() {
                Some(front) => (
                    front.pts,
                    front.dts,
                    (front.flags & BLOCK_FLAG_AU_END) != 0,
                    front.data.len(),
                ),
                None => return None,
            };

            let mut pic_data = vec![0u8; block_size];
            if !self.bytestream.get_bytes(Some(&mut pic_data), block_size) {
                return None;
            }

            let mut pic = VlcFrame::new(pic_data);
            pic.pts = front_pts;
            pic.dts = front_dts;
            if front_au_end && front_len == block_size {
                pic.flags |= BLOCK_FLAG_AU_END;
            }

            let mut ts_used = false;
            let parsed = self.parse(&mut ts_used, pic);
            if ts_used {
                if let Some(front) = self.bytestream.front_mut() {
                    front.dts = VLC_TICK_INVALID;
                    front.pts = VLC_TICK_INVALID;
                }
            }

            let Some(pic) = parsed else {
                continue;
            };
            if self.validate(&pic).is_err() {
                continue;
            }

            if let Some(slot) = block {
                *slot = self.bytestream.pop();
            }

            return Some(pic);
        }
    }

    /// Convenience helper that pushes `frame` (or drains if `None`) and collects all produced AUs.
    pub fn packetize_all(&mut self, mut frame: Option<VlcFrame>) -> Vec<VlcFrame> {
        let mut out = Vec::new();
        if frame.is_some() {
            while let Some(au) = self.packetize(Some(&mut frame)) {
                out.push(au);
                if frame.is_none() {
                    break;
                }
            }
        } else {
            while let Some(au) = self.packetize(None) {
                out.push(au);
            }
        }
        out
    }

    /// Convenience helper that drains all remaining access units at end-of-stream.
    pub fn drain(&mut self) -> Vec<VlcFrame> {
        self.packetize_all(None)
    }
}

impl Drop for MjpegPacketizer {
    fn drop(&mut self) {
        self.bytestream.empty();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_mjpeg_frame(width: u16, height: u16, payload_pad: usize, app_marker: u8) -> Vec<u8> {
        let mut buf = Vec::with_capacity(32 + payload_pad);
        // SOI
        buf.extend_from_slice(&[0xFF, 0xD8]);
        // APPn segment (4-byte header + 12 bytes payload = 16 bytes)
        buf.extend_from_slice(&[0xFF, app_marker, 0x00, 0x0E]);
        buf.extend_from_slice(&[0u8; 12]);
        // SOF0 segment: FF C0 [len=17] [prec=8] [height:u16] [width:u16] [nf=3] + 9 bytes comp
        buf.extend_from_slice(&[0xFF, 0xC0, 0x00, 0x11, 0x08]);
        buf.extend_from_slice(&height.to_be_bytes());
        buf.extend_from_slice(&width.to_be_bytes());
        buf.push(3);
        buf.extend_from_slice(&[0u8; 9]);
        // EOI after padding so total >= payload_pad
        if buf.len() + 2 < payload_pad {
            buf.resize(payload_pad - 2, 0x42);
        }
        buf.extend_from_slice(&[0xFF, 0xD9]);
        buf
    }

    #[test]
    fn open_rejects_non_mjpg_and_initializes_default_date() {
        let mut bad = EsFormat::new_video(VlcFourcc::from_bytes(*b"h264"));
        assert!(MjpegPacketizer::open(&bad).is_err());

        bad.codec = VLC_CODEC_MJPG;
        let pkt = MjpegPacketizer::open(&bad).expect("MJPG should open");
        assert_eq!(pkt.date().divider_num, MJPG_DEFAULT_FPS_NUM);
        assert_eq!(pkt.date().divider_den, MJPG_DEFAULT_FPS_DEN);
        assert_eq!(pkt.date().get(), VLC_TICK_INVALID);
    }

    #[test]
    fn startcode_find_matches_app_markers_and_skips_false_ff() {
        let data = [
            0x00, 0xFF, 0x00, 0xFF, 0xD8, 0x00, 0xFF, 0xD8, 0xFF, 0xC0, 0xFF, 0xD8, 0xFF, 0xE1,
        ];
        assert_eq!(startcode_find(&data), Some(10));
        assert_eq!(startcode_find(&[0xFF, 0xD8, 0xFF]), None);
    }

    #[test]
    fn packetizes_concatenated_frames_parses_sof0_and_interpolates_timestamps() {
        let mut fmt = EsFormat::new_video(VLC_CODEC_MJPG);
        fmt.video.frame_rate = 25;
        fmt.video.frame_rate_base = 1;

        let mut pkt = MjpegPacketizer::open(&fmt).expect("open");

        let frame1 = build_mjpeg_frame(1280, 720, 320, 0xE0);
        let frame2 = build_mjpeg_frame(1920, 1080, 320, 0xE1);

        let mut combined = vec![0xAA, 0xBB, 0xCC]; // leading junk bytes
        combined.extend_from_slice(&frame1);
        combined.extend_from_slice(&frame2);

        let mut input = VlcFrame::new(combined);
        input.pts = vlc_tick_from_sec(10);

        let mut out = pkt.packetize_all(Some(input));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 2);
        assert_eq!(out[0].data, frame1);
        assert_eq!(out[0].pts, vlc_tick_from_sec(10));
        assert_eq!(out[0].dts, vlc_tick_from_sec(10));
        assert_eq!(out[0].flags, BLOCK_FLAG_TYPE_I);

        assert_eq!(out[1].data, frame2);
        assert_eq!(out[1].pts, vlc_tick_from_sec(10) + 40_000);
        assert_eq!(out[1].dts, vlc_tick_from_sec(10) + 40_000);
        assert_eq!(out[1].length, 40_000);
        assert_eq!(out[1].flags, BLOCK_FLAG_TYPE_I);

        assert_eq!(pkt.fmt_out().video.width, 1920);
        assert_eq!(pkt.fmt_out().video.height, 1080);
        assert_eq!(pkt.fmt_out().video.visible_width, 1920);
        assert_eq!(pkt.fmt_out().video.visible_height, 1080);
    }

    #[test]
    fn handles_split_startcode_and_flush_discontinuity() {
        let fmt = EsFormat::new_video(VLC_CODEC_MJPG);
        let mut pkt = MjpegPacketizer::open(&fmt).expect("open");

        let frame1 = build_mjpeg_frame(640, 480, 300, 0xE0);
        let frame2 = build_mjpeg_frame(800, 600, 300, 0xE0);

        // Split right inside frame2's startcode [FF, D8, | FF, E0]
        let split_at = frame1.len() + 2;
        let mut combined = frame1.clone();
        combined.extend_from_slice(&frame2);

        let mut chunk1 = VlcFrame::new(combined[..split_at].to_vec());
        chunk1.dts = vlc_tick_from_ms(100);
        let chunk2 = VlcFrame::new(combined[split_at..].to_vec());

        let out1 = pkt.packetize_all(Some(chunk1));
        assert!(out1.is_empty());

        let out2 = pkt.packetize_all(Some(chunk2));
        assert_eq!(out2.len(), 1);
        assert_eq!(out2[0].data, frame1);
        assert_eq!(out2[0].pts, vlc_tick_from_ms(100));

        // Flush sets discontinuity flag for the next emitted frame
        pkt.flush();
        assert_eq!(pkt.next_block_flags(), BLOCK_FLAG_DISCONTINUITY);

        let mut f3 = VlcFrame::new(frame2.clone());
        f3.pts = vlc_tick_from_ms(500);
        assert!(pkt.packetize_all(Some(f3)).is_empty());
        let drained = pkt.drain();
        assert_eq!(drained.len(), 1);
        assert_eq!(drained[0].data, frame2);
        assert_eq!(drained[0].flags, BLOCK_FLAG_DISCONTINUITY | BLOCK_FLAG_TYPE_I);
        assert_eq!(pkt.next_block_flags(), 0);
    }

    #[test]
    fn discards_undersized_access_unit_below_min_size() {
        let fmt = EsFormat::new_video(VLC_CODEC_MJPG);
        let mut pkt = MjpegPacketizer::open(&fmt).expect("open");

        let tiny = build_mjpeg_frame(320, 240, 64, 0xE0);
        assert!(tiny.len() < MJPG_AU_MIN_SIZE);
        let valid = build_mjpeg_frame(320, 240, 310, 0xE0);

        let mut combined = tiny;
        combined.extend_from_slice(&valid);

        let mut out = pkt.packetize_all(Some(VlcFrame::new(combined)));
        out.extend(pkt.drain());

        assert_eq!(out.len(), 1);
        assert_eq!(out[0].data, valid);
    }
}
