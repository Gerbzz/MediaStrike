//! Pure-Rust port of `videolan/vlc` `modules/demux/hx.c` (HX raw video / audio IP cam demuxer).
//!
//! Upstream provenance:
//! - Original file: `modules/demux/hx.c` (Copyright (C) 2022 - VideoLabs, VLC authors and VideoLAN)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Marker format: `[tag: 4 bytes][size: 4 bytes LE][tag-dependent: 8 bytes]`.
//! Tags:
//! - `HXVS`: H.264 stream header (`width` at +4, `height` at +8)
//! - `HXVT`: HEVC stream header (`width` at +4, `height` at +8)
//! - `HXVF`: Video frame packet (`size` at +4, `pts_ms` at +8)
//! - `HXAF`: Audio frame packet (`size` at +4, `pts_ms` at +8; payload begins with 4-byte prefix `00 01 50 00`)
//! - `HXFI`: RAP seek index located at `stream_size - HX_INDEX_SIZE - HX_HEADER_SIZE`

use crate::prelude::*;

/// H.264 stream tag (`HXVS`).
pub const HXVS: [u8; 4] = *b"HXVS";
/// HEVC stream tag (`HXVT`).
pub const HXVT: [u8; 4] = *b"HXVT";
/// Video sample marker tag (`HXVF`).
pub const HXVF: [u8; 4] = *b"HXVF";
/// Audio sample marker tag (`HXAF`).
pub const HXAF: [u8; 4] = *b"HXAF";
/// Random-access-point index tag (`HXFI`).
pub const HXFI: [u8; 4] = *b"HXFI";

/// Fixed byte size of every HX marker header.
pub const HX_HEADER_SIZE: usize = 16;
/// Fixed byte size of the trailing `HXFI` index payload.
pub const HX_INDEX_SIZE: usize = 200_000;

/// Expected 4-byte `HXAF` audio sample format prefix `[?, channels=1, rate=0x50(80*100=8000), ?]`.
pub const HX_AUDIO_PREFIX: [u8; 4] = [0x00, 0x01, 0x50, 0x00];

/// Default audio sample rate for HX A-law streams (Hz).
pub const HX_DEFAULT_AUDIO_RATE: u32 = 8000;
/// Default audio channel count for HX A-law streams.
pub const HX_DEFAULT_AUDIO_CHANNELS: u32 = 1;

/// FourCC for H.264 (`VLC_CODEC_H264`).
pub const VLC_CODEC_H264: VlcFourcc = VlcFourcc::from_bytes(*b"h264");
/// FourCC for HEVC (`VLC_CODEC_HEVC`).
pub const VLC_CODEC_HEVC: VlcFourcc = VlcFourcc::from_bytes(*b"hevc");
/// FourCC for G.711 A-law (`VLC_CODEC_ALAW`).
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");

/// Video codec identified in the opening `HXVS`/`HXVT` header.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum HxVideoCodec {
    H264,
    Hevc,
}

impl HxVideoCodec {
    /// Returns the corresponding VLC FourCC (`h264` or `hevc`).
    pub const fn fourcc(self) -> VlcFourcc {
        match self {
            Self::H264 => VLC_CODEC_H264,
            Self::Hevc => VLC_CODEC_HEVC,
        }
    }
}

/// Entry inside the `HXFI` seek index (`struct hxfi_index`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HxfiIndex {
    pub offset: u32,
    pub time: u32,
}

/// Elementary stream descriptor passed to `HxEsOut::add_es`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct HxEsDesc {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub visible_width: u32,
    pub visible_height: u32,
    pub packetized: bool,
    pub audio_rate: u32,
    pub audio_channels: u32,
}

impl HxEsDesc {
    /// Creates the default video ES format matching `Open()` in `hx.c`.
    pub const fn video(codec: VlcFourcc, visible_width: u32, visible_height: u32) -> Self {
        Self {
            category: EsCategory::Video,
            codec,
            visible_width,
            visible_height,
            packetized: false,
            audio_rate: 0,
            audio_channels: 0,
        }
    }

    /// Creates the default audio ES format (`alaw`, 8000 Hz, mono) matching `Open()` in `hx.c`.
    pub const fn audio_alaw() -> Self {
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_ALAW,
            visible_width: 0,
            visible_height: 0,
            packetized: true,
            audio_rate: HX_DEFAULT_AUDIO_RATE,
            audio_channels: HX_DEFAULT_AUDIO_CHANNELS,
        }
    }
}

/// Return status of a single `demux()` step (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum HxDemuxStatus {
    Success,
    Eof,
}

/// Control queries handled by `HxDemuxer::control` (mirroring `Control()` in `hx.c`).
#[derive(Debug)]
pub enum HxControlQuery<'a> {
    GetTime(&'a mut VlcTick),
    GetLength(&'a mut VlcTick),
    GetPosition(&'a mut f64),
    SetTime { time: VlcTick, precise: bool },
    SetPosition { pos: f64, precise: bool },
    CanSeek(&'a mut bool),
}

/// Read/seek stream abstraction mirroring VLC's `stream_t` operations used by `hx.c`.
pub trait HxStream {
    /// Reads up to `buf.len()` bytes into `buf`, returning the number of bytes read.
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Peeks `len` bytes at the current stream position without advancing the cursor.
    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Skips up to `len` bytes forward, returning the number of bytes skipped.
    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let mut remaining = len;
        let mut skipped = 0usize;
        let mut scratch = [0u8; 4096];
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            let n = self.read(&mut scratch[..chunk])?;
            skipped += n;
            if n < chunk {
                break;
            }
            remaining -= n;
        }
        Ok(skipped)
    }

    /// Seeks to an absolute byte offset from the start of the stream.
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Returns the current byte offset from the start of the stream.
    fn tell(&self) -> u64;

    /// Returns the total stream size in bytes, if known.
    fn size(&self) -> VlcResult<u64>;

    /// Reports whether the underlying stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;
}

/// In-memory `HxStream` implementation backed by a byte slice/buffer.
#[derive(Debug, Clone)]
pub struct HxMemoryStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
}

impl HxMemoryStream {
    /// Creates a seekable in-memory stream from owned bytes.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
        }
    }

    /// Creates an in-memory stream with explicit seekability (`STREAM_CAN_SEEK`).
    pub fn with_seekable(data: Vec<u8>, seekable: bool) -> Self {
        Self {
            data,
            pos: 0,
            seekable,
        }
    }

    /// Returns the current read cursor position.
    pub fn position(&self) -> usize {
        self.pos
    }
}

impl HxStream for HxMemoryStream {
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = buf.len().min(avail);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn peek(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = len.min(avail);
        Ok(self.data[self.pos..self.pos + n].to_vec())
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = len.min(avail);
        self.pos += n;
        Ok(n)
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Io("seek past end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> VlcResult<u64> {
        Ok(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }
}

/// Elementary-stream output sink mirroring `es_out_t` calls used by `hx.c`.
pub trait HxEsOut {
    /// Registers an elementary stream and returns its opaque ID (`None` if rejected).
    fn add_es(&mut self, desc: &HxEsDesc) -> Option<usize>;

    /// Emits a Program Clock Reference update (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Sends a demuxed packet for the given elementary stream (`es_out_Send`).
    fn send(&mut self, es_id: usize, frame: VlcFrame);

    /// Requests a precise next-display-time after seeking (`ES_OUT_SET_NEXT_DISPLAY_TIME`).
    fn set_next_display_time(&mut self, time: VlcTick);
}

/// Collected `HxEsOut` implementation useful for headless demuxing and verification.
#[derive(Debug, Clone, Default)]
pub struct HxEsCollector {
    pub streams: Vec<HxEsDesc>,
    pub pcrs: Vec<VlcTick>,
    pub packets: Vec<(usize, VlcFrame)>,
    pub next_display_times: Vec<VlcTick>,
}

impl HxEsCollector {
    pub fn new() -> Self {
        Self::default()
    }
}

impl HxEsOut for HxEsCollector {
    fn add_es(&mut self, desc: &HxEsDesc) -> Option<usize> {
        let id = self.streams.len();
        self.streams.push(desc.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }

    fn set_next_display_time(&mut self, time: VlcTick) {
        self.next_display_times.push(time);
    }
}

/// Reads a 32-bit little-endian unsigned integer (`GetDWLE`).
#[inline]
pub fn get_dwle(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Read-exact helper returning how many bytes were read up to `buf.len()`.
fn read_up_to<S: HxStream + ?Sized>(stream: &mut S, buf: &mut [u8]) -> VlcResult<usize> {
    let mut total = 0usize;
    while total < buf.len() {
        let n = stream.read(&mut buf[total..])?;
        if n == 0 {
            break;
        }
        total += n;
    }
    Ok(total)
}

/// Reads up to `len` bytes into a `Vec<u8>` without pre-allocating untrusted sizes.
fn read_block_up_to<S: HxStream + ?Sized>(stream: &mut S, len: usize) -> VlcResult<Vec<u8>> {
    let mut out = Vec::with_capacity(len.min(64 * 1024));
    let mut scratch = [0u8; 8192];
    while out.len() < len {
        let chunk = (len - out.len()).min(scratch.len());
        let n = stream.read(&mut scratch[..chunk])?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&scratch[..n]);
    }
    Ok(out)
}

/// Demuxer state corresponding to `hx_sys_t` in `modules/demux/hx.c`.
#[derive(Debug, Clone)]
pub struct HxDemuxer {
    p_es_video: Option<usize>,
    p_es_audio: Option<usize>,
    video_pts: VlcTick,
    audio_pts: VlcTick,
    pcr: VlcTick,
    video_pts_offset: u32,
    audio_pts_offset: u32,
    duration: u32,
    index: Vec<HxfiIndex>,
    video_codec: HxVideoCodec,
    width: u32,
    height: u32,
}

impl HxDemuxer {
    /// Opens an HX stream (`Open()` in `hx.c`).
    ///
    /// Probes the first 20 bytes for `[HXVS|HXVT][width][height][?][HXVF]`, optionally
    /// loads the trailing `HXFI` index when the stream is seekable, and registers
    /// the video (`h264`/`hevc`) and audio (`alaw`, 8 kHz mono) elementary streams.
    pub fn open<S: HxStream + ?Sized, O: HxEsOut + ?Sized>(
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<Self> {
        let peek = stream.peek(20)?;
        if peek.len() != 20
            || (peek[0..4] != HXVS && peek[0..4] != HXVT)
            || peek[16..20] != HXVF
        {
            return Err(VlcError::Generic("not a valid HX stream".into()));
        }

        let video_codec = if peek[0..4] == HXVT {
            HxVideoCodec::Hevc
        } else {
            HxVideoCodec::H264
        };
        let width = get_dwle(&peek[4..8]);
        let height = get_dwle(&peek[8..12]);

        let mut demuxer = Self {
            p_es_video: None,
            p_es_audio: None,
            video_pts: VLC_TICK_INVALID,
            audio_pts: VLC_TICK_INVALID,
            pcr: VLC_TICK_INVALID,
            video_pts_offset: u32::MAX,
            audio_pts_offset: u32::MAX,
            duration: 0,
            index: Vec::new(),
            video_codec,
            width,
            height,
        };

        if stream.can_seek() {
            let origin = stream.tell();
            let _ = demuxer.load_index(stream);
            stream.seek(origin)?;
        }

        let video_desc = HxEsDesc::video(video_codec.fourcc(), width, height);
        demuxer.p_es_video = out.add_es(&video_desc);

        let audio_desc = HxEsDesc::audio_alaw();
        demuxer.p_es_audio = out.add_es(&audio_desc);

        Ok(demuxer)
    }

    /// Loads the `HXFI` seek index from `stream_size - HX_INDEX_SIZE - HX_HEADER_SIZE`.
    pub fn load_index<S: HxStream + ?Sized>(&mut self, stream: &mut S) -> VlcResult<()> {
        let size = stream.size()?;
        let min_size = (HX_INDEX_SIZE + HX_HEADER_SIZE) as u64;
        if size < min_size {
            return Err(VlcError::Generic(
                "stream too small to contain HXFI index".into(),
            ));
        }

        stream.seek(size - min_size)?;

        let mut temp = [0u8; HX_HEADER_SIZE];
        if read_up_to(stream, &mut temp)? != HX_HEADER_SIZE || temp[0..4] != HXFI {
            return Err(VlcError::Generic(
                "could not find HXFI index at expected location".into(),
            ));
        }

        self.duration = get_dwle(&temp[8..12]);
        self.index.clear();

        let mut prev_time = u32::MAX;
        let mut entry_buf = [0u8; 8];
        loop {
            if read_up_to(stream, &mut entry_buf)? != 8 {
                break;
            }
            let entry = HxfiIndex {
                offset: get_dwle(&entry_buf[0..4]),
                time: get_dwle(&entry_buf[4..8]),
            };
            if entry.offset == 0 {
                break;
            }
            if entry.time != prev_time {
                prev_time = entry.time;
                self.index.push(entry);
            }
        }

        Ok(())
    }

    /// Binary-searches the `HXFI` index for the greatest entry with `entry.time <= time`
    /// (`LookupIndex()` in `hx.c`).
    pub fn lookup_index(&self, time: u32) -> HxfiIndex {
        let mut entry = HxfiIndex { offset: 0, time: 0 };
        if self.index.is_empty() {
            return entry;
        }

        let mut l = 0usize;
        let mut h = self.index.len() - 1;
        while l <= h {
            let m = (l + h) >> 1;
            if self.index[m].time > time {
                if m == 0 {
                    break;
                }
                h = m - 1;
            } else {
                entry = self.index[m];
                if entry.time == time {
                    break;
                }
                l = m + 1;
            }
        }
        entry
    }

    /// Reads and dispatches the next HX chunk (`Demux()` in `hx.c`).
    pub fn demux<S: HxStream + ?Sized, O: HxEsOut + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<HxDemuxStatus> {
        let mut header = [0u8; HX_HEADER_SIZE];
        if read_up_to(stream, &mut header)? != HX_HEADER_SIZE {
            return Ok(HxDemuxStatus::Eof);
        }

        let tag: [u8; 4] = [header[0], header[1], header[2], header[3]];
        let is_video = if tag == HXVF {
            true
        } else if tag == HXAF {
            false
        } else if tag == HXVS || tag == HXVT {
            return Ok(HxDemuxStatus::Success);
        } else {
            return Ok(HxDemuxStatus::Eof);
        };

        let sz = get_dwle(&header[4..8]) as usize;
        let es = if is_video {
            self.p_es_video
        } else {
            self.p_es_audio
        };

        let mut status = HxDemuxStatus::Success;

        if let Some(es_id) = es {
            let header_pts = get_dwle(&header[8..12]);
            let (pts_val, pts_offset) = if is_video {
                (&mut self.video_pts, &mut self.video_pts_offset)
            } else {
                (&mut self.audio_pts, &mut self.audio_pts_offset)
            };

            *pts_val = VLC_TICK_0;
            if *pts_offset != u32::MAX {
                let delta_ms = header_pts.wrapping_sub(*pts_offset) as i64;
                *pts_val += vlc_tick_from_ms(delta_ms);
            } else {
                *pts_offset = header_pts;
            }
            let current_pts = *pts_val;

            let mut payload = read_block_up_to(stream, sz)?;
            let read_len = payload.len();
            if sz > 0 && read_len == 0 {
                return Ok(HxDemuxStatus::Eof);
            }
            if read_len < sz {
                status = HxDemuxStatus::Eof;
            }

            let mut frame_opt = if !is_video {
                if payload.len() >= HX_AUDIO_PREFIX.len()
                    && payload[..HX_AUDIO_PREFIX.len()] == HX_AUDIO_PREFIX
                {
                    payload.drain(..HX_AUDIO_PREFIX.len());
                    Some(VlcFrame::new(payload))
                } else {
                    None
                }
            } else {
                Some(VlcFrame::new(payload))
            };

            if self.pcr == VLC_TICK_INVALID {
                self.pcr = current_pts;
                out.set_pcr(self.pcr);
            }

            if let Some(mut frame) = frame_opt.take() {
                frame.dts = current_pts;
                frame.pts = current_pts;
                out.send(es_id, frame);
            }

            if self.audio_pts > self.pcr {
                self.pcr = self.audio_pts;
                out.set_pcr(self.pcr);
            }
        } else if stream.skip(sz)? != sz {
            status = HxDemuxStatus::Eof;
        }

        Ok(status)
    }

    /// Seeks to the keyframe nearest to `time_ms` using the `HXFI` index (`SeekUsingIndex()`).
    pub fn seek_using_index<S: HxStream + ?Sized, O: HxEsOut + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
        time_ms: u32,
        precise: bool,
    ) -> VlcResult<()> {
        let idx = self.lookup_index(time_ms);
        if idx.offset == 0 {
            return Err(VlcError::Generic("no matching index entry".into()));
        }

        stream.seek(u64::from(idx.offset))?;
        self.pcr = VLC_TICK_0 + vlc_tick_from_ms(i64::from(idx.time));
        self.audio_pts = VLC_TICK_INVALID;
        self.video_pts = VLC_TICK_INVALID;

        if precise {
            out.set_next_display_time(VLC_TICK_0 + vlc_tick_from_ms(i64::from(time_ms)));
        }

        Ok(())
    }

    /// Handles demuxer control queries (`Control()` in `hx.c`).
    pub fn control<S: HxStream + ?Sized, O: HxEsOut + ?Sized>(
        &mut self,
        stream: &mut S,
        out: &mut O,
        query: HxControlQuery<'_>,
    ) -> VlcResult<()> {
        match query {
            HxControlQuery::GetTime(t) => {
                *t = self.pcr;
                Ok(())
            }
            HxControlQuery::GetLength(len) => {
                *len = vlc_tick_from_ms(i64::from(self.duration));
                Ok(())
            }
            HxControlQuery::GetPosition(pos) => {
                if self.duration == 0 {
                    return Err(VlcError::Generic("duration is unknown".into()));
                }
                *pos = ms_from_vlc_tick(self.pcr) as f64 / f64::from(self.duration);
                Ok(())
            }
            HxControlQuery::SetTime { time, precise } => {
                let time_ms = ms_from_vlc_tick(time).max(0) as u32;
                self.seek_using_index(stream, out, time_ms, precise)
            }
            HxControlQuery::SetPosition { pos, precise } => {
                if self.index.is_empty() {
                    return Err(VlcError::Generic("cannot seek without index".into()));
                }
                let target_ms = (pos * f64::from(self.duration)).max(0.0) as u32;
                self.seek_using_index(stream, out, target_ms, precise)
            }
            HxControlQuery::CanSeek(can_seek) => {
                if self.index.is_empty() {
                    return Err(VlcError::Generic("cannot seek without index".into()));
                }
                *can_seek = stream.can_seek();
                Ok(())
            }
        }
    }

    /// Returns the detected video codec (`H264` or `Hevc`).
    pub const fn video_codec(&self) -> HxVideoCodec {
        self.video_codec
    }

    /// Returns the video width parsed from the stream header.
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// Returns the video height parsed from the stream header.
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// Returns the total stream duration in milliseconds from `HXFI`.
    pub const fn duration_ms(&self) -> u32 {
        self.duration
    }

    /// Returns the current PCR tick.
    pub const fn pcr(&self) -> VlcTick {
        self.pcr
    }

    /// Returns the registered video ES id, if any.
    pub const fn video_es_id(&self) -> Option<usize> {
        self.p_es_video
    }

    /// Returns the registered audio ES id, if any.
    pub const fn audio_es_id(&self) -> Option<usize> {
        self.p_es_audio
    }

    /// Returns the parsed `HXFI` seek index entries.
    pub fn index(&self) -> &[HxfiIndex] {
        &self.index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn push_marker(buf: &mut Vec<u8>, tag: [u8; 4], size: u32, field8: u32, field12: u32) {
        buf.extend_from_slice(&tag);
        buf.extend_from_slice(&size.to_le_bytes());
        buf.extend_from_slice(&field8.to_le_bytes());
        buf.extend_from_slice(&field12.to_le_bytes());
    }

    fn build_sample_stream(use_hevc: bool, with_index: bool) -> Vec<u8> {
        let mut buf = Vec::new();
        let start_tag = if use_hevc { HXVT } else { HXVS };
        push_marker(&mut buf, start_tag, 1920, 1080, 0);

        let vf0_offset = buf.len() as u32;
        push_marker(&mut buf, HXVF, 4, 1000, 0);
        buf.extend_from_slice(&[0x00, 0x00, 0x00, 0x01]);

        push_marker(&mut buf, HXAF, 6, 5000, 0);
        buf.extend_from_slice(&HX_AUDIO_PREFIX);
        buf.extend_from_slice(&[0xAA, 0xBB]);

        let vf1_offset = buf.len() as u32;
        push_marker(&mut buf, HXVF, 3, 1040, 0);
        buf.extend_from_slice(&[0x11, 0x22, 0x33]);

        // Bad audio prefix packet should be dropped gracefully
        push_marker(&mut buf, HXAF, 5, 5020, 0);
        buf.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0x99]);

        if with_index {
            let mut idx_block = Vec::with_capacity(HX_HEADER_SIZE + HX_INDEX_SIZE);
            push_marker(&mut idx_block, HXFI, HX_INDEX_SIZE as u32, 2000, 0);
            // Entry 0 at t=0ms
            idx_block.extend_from_slice(&vf0_offset.to_le_bytes());
            idx_block.extend_from_slice(&0u32.to_le_bytes());
            // Duplicate time entry should be skipped
            idx_block.extend_from_slice(&(vf0_offset + 4).to_le_bytes());
            idx_block.extend_from_slice(&0u32.to_le_bytes());
            // Entry 1 at t=40ms
            idx_block.extend_from_slice(&vf1_offset.to_le_bytes());
            idx_block.extend_from_slice(&40u32.to_le_bytes());
            // Zero-filled remainder (terminator offset == 0)
            idx_block.resize(HX_HEADER_SIZE + HX_INDEX_SIZE, 0);
            buf.extend_from_slice(&idx_block);
        }

        buf
    }

    #[test]
    fn open_rejects_invalid_and_detects_codecs() {
        let mut bad = HxMemoryStream::new(b"NOT_AN_HX_STREAM_12345".to_vec());
        let mut out = HxEsCollector::new();
        assert!(HxDemuxer::open(&mut bad, &mut out).is_err());

        let data_h264 = build_sample_stream(false, false);
        let mut s_h264 = HxMemoryStream::with_seekable(data_h264, false);
        let mut out_h264 = HxEsCollector::new();
        let demux_h264 = HxDemuxer::open(&mut s_h264, &mut out_h264).unwrap();
        assert_eq!(demux_h264.video_codec(), HxVideoCodec::H264);
        assert_eq!(demux_h264.width(), 1920);
        assert_eq!(demux_h264.height(), 1080);
        assert_eq!(out_h264.streams[0].codec, VLC_CODEC_H264);
        assert_eq!(out_h264.streams[1].codec, VLC_CODEC_ALAW);
        assert_eq!(out_h264.streams[1].audio_rate, 8000);

        let data_hevc = build_sample_stream(true, false);
        let mut s_hevc = HxMemoryStream::with_seekable(data_hevc, false);
        let mut out_hevc = HxEsCollector::new();
        let demux_hevc = HxDemuxer::open(&mut s_hevc, &mut out_hevc).unwrap();
        assert_eq!(demux_hevc.video_codec(), HxVideoCodec::Hevc);
        assert_eq!(out_hevc.streams[0].codec, VLC_CODEC_HEVC);
    }

    #[test]
    fn demux_emits_video_audio_and_updates_pcr() {
        let data = build_sample_stream(false, false);
        let mut stream = HxMemoryStream::with_seekable(data, false);
        let mut out = HxEsCollector::new();
        let mut demuxer = HxDemuxer::open(&mut stream, &mut out).unwrap();

        // 1. HXVS header -> Success, no packets yet
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert!(out.packets.is_empty());

        // 2. First HXVF -> baseline PTS = VLC_TICK_0, sets initial PCR
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert_eq!(out.packets.len(), 1);
        assert_eq!(out.packets[0].0, 0);
        assert_eq!(out.packets[0].1.pts, VLC_TICK_0);
        assert_eq!(out.packets[0].1.data, vec![0x00, 0x00, 0x00, 0x01]);
        assert_eq!(demuxer.pcr(), VLC_TICK_0);

        // 3. First HXAF -> strips 4-byte HX_AUDIO_PREFIX, PTS = VLC_TICK_0
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert_eq!(out.packets.len(), 2);
        assert_eq!(out.packets[1].0, 1);
        assert_eq!(out.packets[1].1.pts, VLC_TICK_0);
        assert_eq!(out.packets[1].1.data, vec![0xAA, 0xBB]);

        // 4. Second HXVF (+40ms) -> PTS = VLC_TICK_0 + 40ms
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert_eq!(out.packets.len(), 3);
        assert_eq!(out.packets[2].1.pts, VLC_TICK_0 + vlc_tick_from_ms(40));

        // 5. Second HXAF (+20ms) with invalid prefix -> dropped, but audio_pts advances PCR
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert_eq!(out.packets.len(), 3);
        assert_eq!(demuxer.pcr(), VLC_TICK_0 + vlc_tick_from_ms(20));

        // 6. End of stream
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Eof);
    }

    #[test]
    fn load_index_lookup_and_seek_control() {
        let data = build_sample_stream(false, true);
        let mut stream = HxMemoryStream::new(data);
        let mut out = HxEsCollector::new();
        let mut demuxer = HxDemuxer::open(&mut stream, &mut out).unwrap();

        assert_eq!(demuxer.duration_ms(), 2000);
        // Duplicate time=0 entry was deduplicated -> 2 entries
        assert_eq!(demuxer.index().len(), 2);
        assert_eq!(demuxer.lookup_index(0).time, 0);
        assert_eq!(demuxer.lookup_index(25).time, 0);
        assert_eq!(demuxer.lookup_index(40).time, 40);
        assert_eq!(demuxer.lookup_index(999).time, 40);

        let mut can_seek = false;
        demuxer
            .control(&mut stream, &mut out, HxControlQuery::CanSeek(&mut can_seek))
            .unwrap();
        assert!(can_seek);

        let mut len = 0;
        demuxer
            .control(&mut stream, &mut out, HxControlQuery::GetLength(&mut len))
            .unwrap();
        assert_eq!(len, vlc_tick_from_ms(2000));

        // Seek to 50ms -> lands on entry time=40ms, and precise sets next_display_time
        demuxer
            .control(
                &mut stream,
                &mut out,
                HxControlQuery::SetTime {
                    time: vlc_tick_from_ms(50),
                    precise: true,
                },
            )
            .unwrap();
        assert_eq!(demuxer.pcr(), VLC_TICK_0 + vlc_tick_from_ms(40));
        assert_eq!(
            out.next_display_times,
            vec![VLC_TICK_0 + vlc_tick_from_ms(50)]
        );

        let mut pos = 0.0;
        demuxer
            .control(&mut stream, &mut out, HxControlQuery::GetPosition(&mut pos))
            .unwrap();
        assert!((pos - (40.0 / 2000.0)).abs() < 1e-6);

        // After seeking to vf1_offset, next demux call reads the second video frame directly
        assert_eq!(demuxer.demux(&mut stream, &mut out).unwrap(), HxDemuxStatus::Success);
        assert_eq!(out.packets.len(), 1);
        assert_eq!(out.packets[0].1.data, vec![0x11, 0x22, 0x33]);
    }
}
