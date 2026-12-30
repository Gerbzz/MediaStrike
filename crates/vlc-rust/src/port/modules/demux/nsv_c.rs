//! NullSoft Video (NSV) demuxer.
//!
//! Pure-Rust port of `videolan/vlc` upstream `modules/demux/nsv.c`.
//!
//! Copyright (C) 2004-2007 VLC authors and VideoLAN
//! Original author: Laurent Aimar <fenrir@via.ecp.fr>
//!
//! Licensed under the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/nsv.c`.
pub const MODULE_NAME: &str = "nsv";
pub const MODULE_DESCRIPTION: &str = "NullSoft demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_PRIORITY: i32 = 10;
pub const MODULE_SHORTCUTS: &[&str] = &["nsv"];
pub const MODULE_EXTENSIONS: &[&str] = &["nsv"];

/// NSV file header chunk signature (`"NSVf"`).
pub const NSVF_SIGNATURE: [u8; 4] = *b"NSVf";
/// NSV stream sync chunk signature (`"NSVs"`).
pub const NSVS_SIGNATURE: [u8; 4] = *b"NSVs";
/// NSV intra-chunk frame continuation sync word (`0xbeef` little-endian).
pub const NSV_FRAME_SYNC: u16 = 0xbeef;

/// Size in bytes of the `NSVs` header.
pub const NSVS_HEADER_SIZE: usize = 19;
/// Size in bytes of the per-frame video/audio payload length header.
pub const NSV_FRAME_HEADER_SIZE: usize = 5;
/// Size in bytes of the auxiliary chunk header inside a video payload.
pub const NSV_AUX_HEADER_SIZE: usize = 6;
/// Maximum peek window size used by [`re_synch`].
pub const NSV_RESYNCH_PEEK_SIZE: usize = 1024;

/// FourCC sentinel meaning no elementary stream for that track.
pub const FOURCC_NONE: VlcFourcc = VlcFourcc::from_bytes(*b"NONE");
/// FourCC for raw NSV subtitle auxiliary payload (`"SUBT"`).
pub const FOURCC_SUBT_AUX: VlcFourcc = VlcFourcc::from_bytes(*b"SUBT");
/// FourCC for VLC internal text subtitle stream (`"subt"`).
pub const FOURCC_SUBT: VlcFourcc = VlcFourcc::from_bytes(*b"subt");
/// FourCC for raw PCM audio (`"araw"`).
pub const FOURCC_ARAW: VlcFourcc = VlcFourcc::from_bytes(*b"araw");

/// Return status for [`NsvDemuxer::demux`], mirroring `VLC_DEMUXER_*`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    /// One frame/chunk was processed (`VLC_DEMUXER_SUCCESS`).
    Success,
    /// End of stream reached (`VLC_DEMUXER_EOF`).
    Eof,
    /// Fatal demuxer error (`VLC_DEMUXER_EGENERIC`).
    Error(VlcError),
}

/// Elementary stream format descriptor (`es_format_t` subset used by NSV).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct NsvEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u16,
    pub height: u16,
    pub visible_width: u16,
    pub visible_height: u16,
    pub audio_channels: u8,
    pub audio_rate: u16,
}

impl NsvEsFormat {
    /// Equivalent of `es_format_Init`.
    pub fn init(&mut self, category: EsCategory, codec: VlcFourcc) {
        *self = Self {
            category,
            codec,
            ..Self::default()
        };
    }

    pub fn new(category: EsCategory, codec: VlcFourcc) -> Self {
        let mut fmt = Self::default();
        fmt.init(category, codec);
        fmt
    }
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct NsvEsId(pub usize);

/// Stream interface abstracting `stream_t` / `vlc_stream_*` operations.
pub trait NsvStream {
    /// Peeks up to `len` bytes without advancing the cursor.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Reads exact `buf.len()` bytes (or returns fewer bytes if EOF is reached).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;

    /// Skips up to `len` bytes, returning the number of bytes actually skipped.
    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let mut remaining = len;
        let mut scratch = [0u8; 256];
        let mut total = 0usize;
        while remaining > 0 {
            let chunk = remaining.min(scratch.len());
            let n = self.read(&mut scratch[..chunk])?;
            total += n;
            if n < chunk {
                break;
            }
            remaining -= n;
        }
        Ok(total)
    }

    /// Reads a block of `len` bytes into a [`VlcFrame`], returning `None` if fewer than `len` bytes are available.
    fn read_block(&mut self, len: usize) -> VlcResult<Option<VlcFrame>> {
        let mut data = vec![0u8; len];
        let mut read_total = 0usize;
        while read_total < len {
            let n = self.read(&mut data[read_total..])?;
            if n == 0 {
                return Ok(None);
            }
            read_total += n;
        }
        Ok(Some(VlcFrame::new(data)))
    }

    /// Current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Total stream size in bytes (`stream_Size`), or `0` if unknown/unbounded.
    fn size(&self) -> u64;

    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Whether seeking is supported (`DEMUX_CAN_SEEK`).
    fn can_seek(&self) -> bool;

    /// Whether pausing is supported (`DEMUX_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        true
    }

    /// Updates pause state (`DEMUX_SET_PAUSE_STATE`).
    fn set_pause_state(&mut self, _paused: bool) -> VlcResult<()> {
        Ok(())
    }

    /// Whether pace control is supported (`DEMUX_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        true
    }

    /// Presentation timestamp delay (`DEMUX_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        0
    }

    /// Toggles stream-level recording (`STREAM_SET_RECORD_STATE`).
    fn set_record_state(&mut self, _enabled: bool, _dir_path: Option<&str>, _ext: Option<&str>) -> VlcResult<()> {
        Ok(())
    }
}

/// In-memory [`NsvStream`] backed by a byte buffer, useful for unit testing and embedded streams.
#[derive(Debug, Clone)]
pub struct MemoryNsvStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    pub record_events: Vec<(bool, Option<String>, Option<String>)>,
}

impl MemoryNsvStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
            record_events: Vec::new(),
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }
}

impl NsvStream for MemoryNsvStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        Ok(&self.data[self.pos..self.pos + take])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = buf.len().min(avail);
        buf[..take].copy_from_slice(&self.data[self.pos..self.pos + take]);
        self.pos += take;
        Ok(take)
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let take = len.min(avail);
        self.pos += take;
        Ok(take)
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> u64 {
        self.data.len() as u64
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

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn set_record_state(&mut self, enabled: bool, dir_path: Option<&str>, ext: Option<&str>) -> VlcResult<()> {
        self.record_events.push((
            enabled,
            dir_path.map(str::to_owned),
            ext.map(str::to_owned),
        ));
        Ok(())
    }
}

/// Elementary stream output sink abstracting `es_out_t` (`es_out_*`).
pub trait NsvEsOut {
    /// Sets the Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Registers a new elementary stream (`es_out_Add`).
    fn add_es(&mut self, fmt: &NsvEsFormat) -> Option<NsvEsId>;

    /// Removes a previously registered elementary stream (`es_out_Del`).
    fn del_es(&mut self, id: NsvEsId);

    /// Selects an elementary stream (`ES_OUT_SET_ES`).
    fn select_es(&mut self, id: NsvEsId);

    /// Sends a demuxed packet/frame to an elementary stream (`es_out_Send`).
    fn send_frame(&mut self, id: NsvEsId, frame: VlcFrame);
}

/// Collector implementation of [`NsvEsOut`] recording all PCR updates, ES registrations, and frames.
#[derive(Debug, Default)]
pub struct CollectingEsOut {
    pub pcrs: Vec<VlcTick>,
    pub streams: Vec<Option<NsvEsFormat>>,
    pub selected: Vec<NsvEsId>,
    pub frames: Vec<(NsvEsId, VlcFrame)>,
}

impl NsvEsOut for CollectingEsOut {
    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn add_es(&mut self, fmt: &NsvEsFormat) -> Option<NsvEsId> {
        let id = NsvEsId(self.streams.len());
        self.streams.push(Some(fmt.clone()));
        Some(id)
    }

    fn del_es(&mut self, id: NsvEsId) {
        if let Some(slot) = self.streams.get_mut(id.0) {
            *slot = None;
        }
    }

    fn select_es(&mut self, id: NsvEsId) {
        self.selected.push(id);
    }

    fn send_frame(&mut self, id: NsvEsId, frame: VlcFrame) {
        self.frames.push((id, frame));
    }
}

/// Control queries corresponding to `Control()` (`DEMUX_*`) in `modules/demux/nsv.c`.
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    GetTime,
    GetFps,
    CanRecord,
    SetRecordState { enabled: bool, dir_path: Option<String> },
    SetTime(VlcTick),
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Control responses returned by [`NsvDemuxer::control`].
#[derive(Debug, Clone, PartialEq)]
pub enum DemuxControlReply {
    Ack,
    Bool(bool),
    Float(f64),
    Tick(VlcTick),
}

/// Internal state of the NSV demuxer (`demux_sys_t`).
#[derive(Debug, Clone)]
pub struct NsvDemuxer {
    pub fmt_audio: NsvEsFormat,
    pub p_audio: Option<NsvEsId>,

    pub fmt_video: NsvEsFormat,
    pub p_video: Option<NsvEsId>,

    pub fmt_sub: NsvEsFormat,
    pub p_sub: Option<NsvEsId>,

    pub i_pcr: VlcTick,
    pub i_time: VlcTick,
    pub i_pcr_inc: VlcTick,

    pub b_start_record: bool,
    pub record_dir_path: Option<String>,
}

impl Default for NsvDemuxer {
    fn default() -> Self {
        Self {
            fmt_audio: NsvEsFormat::new(EsCategory::Audio, VlcFourcc(0)),
            p_audio: None,
            fmt_video: NsvEsFormat::new(EsCategory::Video, VlcFourcc(0)),
            p_video: None,
            fmt_sub: NsvEsFormat::new(EsCategory::Spu, VlcFourcc(0)),
            p_sub: None,
            i_pcr: 0,
            i_time: 0,
            i_pcr_inc: 0,
            b_start_record: false,
            record_dir_path: None,
        }
    }
}

impl NsvDemuxer {
    /// Opens and validates an NSV stream, mirroring `Open()` in `modules/demux/nsv.c`.
    ///
    /// When `force` is `true` and the stream does not immediately start with
    /// `"NSVf"` or `"NSVs"`, [`re_synch`] scans forward for a valid chunk header.
    pub fn open<S: NsvStream>(stream: &mut S, force: bool) -> VlcResult<Self> {
        let has_header = {
            let peek = stream.peek(8)?;
            if peek.len() < 8 {
                return Err(VlcError::Generic("insufficient data for NSV header".into()));
            }
            peek[..4] == NSVF_SIGNATURE || peek[..4] == NSVS_SIGNATURE
        };

        if !has_header && (!force || re_synch(stream).is_err()) {
            return Err(VlcError::Generic("not an NSV stream".into()));
        }

        Ok(Self::default())
    }

    /// Demuxes one NSV frame (video, optional auxiliary subtitle, and audio), mirroring `Demux()`.
    pub fn demux<S: NsvStream, O: NsvEsOut>(&mut self, stream: &mut S, out: &mut O) -> DemuxStatus {
        loop {
            let signature = {
                let Ok(peek) = stream.peek(8) else {
                    return DemuxStatus::Eof;
                };
                if peek.len() < 8 {
                    return DemuxStatus::Eof;
                }
                let mut sig = [0u8; 4];
                sig.copy_from_slice(&peek[..4]);
                sig
            };

            if signature == NSVF_SIGNATURE {
                if let Err(e) = read_nsvf(stream) {
                    return DemuxStatus::Error(e);
                }
            } else if signature == NSVS_SIGNATURE {
                if self.b_start_record {
                    let _ = stream.set_record_state(
                        true,
                        self.record_dir_path.as_deref(),
                        Some("nsv"),
                    );
                    self.b_start_record = false;
                }

                if let Err(e) = self.read_nsvs(stream, out) {
                    return DemuxStatus::Error(e);
                }
                break;
            } else if u16::from_le_bytes([signature[0], signature[1]]) == NSV_FRAME_SYNC {
                match stream.skip(2) {
                    Ok(2) => break,
                    _ => return DemuxStatus::Eof,
                }
            } else if let Err(e) = re_synch(stream) {
                return DemuxStatus::Error(e);
            }
        }

        let mut header = [0u8; NSV_FRAME_HEADER_SIZE];
        match stream.read(&mut header) {
            Ok(n) if n == NSV_FRAME_HEADER_SIZE => {}
            _ => return DemuxStatus::Eof,
        }

        // Set PCR
        out.set_pcr(VLC_TICK_0 + self.i_pcr);

        // Read video (plus optional auxiliary data)
        let mut video_size = ((header[0] >> 4) as usize)
            | ((header[1] as usize) << 4)
            | ((header[2] as usize) << 12);

        if video_size > 0 {
            if (header[0] & 0x0f) != 0 {
                let mut aux = [0u8; NSV_AUX_HEADER_SIZE];
                match stream.read(&mut aux) {
                    Ok(n) if n == NSV_AUX_HEADER_SIZE => {}
                    _ => return DemuxStatus::Eof,
                }
                let aux_size = u16::from_le_bytes([aux[0], aux[1]]) as usize;
                let fcc = VlcFourcc::from_bytes([aux[2], aux[3], aux[4], aux[5]]);

                if fcc == FOURCC_SUBT_AUX && aux_size > 2 {
                    if self.p_sub.is_none() {
                        self.fmt_sub.codec = FOURCC_SUBT;
                        self.p_sub = out.add_es(&self.fmt_sub);
                        if let Some(sub_id) = self.p_sub {
                            out.select_es(sub_id);
                        }
                    }

                    match stream.skip(2) {
                        Ok(2) => {}
                        _ => return DemuxStatus::Eof,
                    }

                    if let Ok(Some(mut frame)) = stream.read_block(aux_size - 2) {
                        // Skip the first NUL-terminated part (language name) if payload follows.
                        if let Some(nul_pos) = frame.data.iter().position(|&b| b == 0)
                            && nul_pos + 1 < frame.data.len()
                        {
                            frame.data.drain(..=nul_pos);
                        }

                        frame.pts = VLC_TICK_0 + self.i_pcr;
                        frame.dts = VLC_TICK_0 + self.i_pcr + vlc_tick_from_sec(4);

                        if let Some(sub_id) = self.p_sub {
                            out.send_frame(sub_id, frame);
                        }
                    }
                } else {
                    match stream.skip(aux_size) {
                        Ok(n) if n == aux_size => {}
                        _ => return DemuxStatus::Eof,
                    }
                }

                video_size = video_size.saturating_sub(NSV_AUX_HEADER_SIZE + aux_size);
            }

            if video_size > 0
                && let Ok(Some(mut frame)) = stream.read_block(video_size)
            {
                frame.dts = VLC_TICK_0 + self.i_pcr;
                if let Some(video_id) = self.p_video {
                    out.send_frame(video_id, frame);
                }
            }
        }

        // Read audio
        let audio_size = (header[3] as usize) | ((header[4] as usize) << 8);
        if audio_size > 0 {
            let payload_size = if self.fmt_audio.codec == FOURCC_ARAW {
                let mut h = [0u8; 4];
                match stream.read(&mut h) {
                    Ok(4) => {}
                    _ => return DemuxStatus::Eof,
                }
                self.fmt_audio.audio_channels = h[1];
                self.fmt_audio.audio_rate = u16::from_le_bytes([h[2], h[3]]);
                audio_size.checked_sub(4)
            } else {
                Some(audio_size)
            };

            if self.p_audio.is_none() {
                self.p_audio = out.add_es(&self.fmt_audio);
            }

            if let Some(sz) = payload_size
                && let Ok(Some(mut frame)) = stream.read_block(sz)
            {
                frame.dts = VLC_TICK_0 + self.i_pcr;
                frame.pts = VLC_TICK_0 + self.i_pcr;
                if let Some(audio_id) = self.p_audio {
                    out.send_frame(audio_id, frame);
                }
            }
        }

        self.i_pcr = self.i_pcr.saturating_add(self.i_pcr_inc);
        if self.i_time >= 0 {
            self.i_time = self.i_time.saturating_add(self.i_pcr_inc);
        }

        DemuxStatus::Success
    }

    /// Handles demuxer control queries, mirroring `Control()` in `modules/demux/nsv.c`.
    pub fn control<S: NsvStream>(
        &mut self,
        stream: &mut S,
        query: DemuxControlQuery,
    ) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanSeek => Ok(DemuxControlReply::Bool(stream.can_seek())),
            DemuxControlQuery::GetPosition => {
                let size = stream.size();
                let pos = if size > 0 {
                    stream.tell() as f64 / size as f64
                } else {
                    0.0
                };
                Ok(DemuxControlReply::Float(pos))
            }
            DemuxControlQuery::SetPosition(f) => {
                let size = stream.size();
                let offset = ((size as f64) * f).max(0.0) as u64;
                stream.seek(offset)?;
                re_synch(stream)?;
                self.i_time = -1; // Invalidate time display
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::GetTime => {
                if self.i_time < 0 {
                    Err(VlcError::Generic("time display invalidated after seek".into()))
                } else {
                    Ok(DemuxControlReply::Tick(self.i_time))
                }
            }
            DemuxControlQuery::GetFps => {
                let fps = (CLOCK_FREQ as f64) / (self.i_pcr_inc as f64);
                Ok(DemuxControlReply::Float(fps))
            }
            DemuxControlQuery::CanRecord => Ok(DemuxControlReply::Bool(true)),
            DemuxControlQuery::SetRecordState { enabled, dir_path } => {
                self.record_dir_path = None;
                if !enabled {
                    let _ = stream.set_record_state(false, None, None);
                } else if let Some(dir) = dir_path {
                    self.record_dir_path = Some(dir);
                }
                self.b_start_record = enabled;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::SetTime(_) => {
                Err(VlcError::Generic("DEMUX_SET_TIME unsupported in NSV".into()))
            }
            DemuxControlQuery::CanPause => Ok(DemuxControlReply::Bool(stream.can_pause())),
            DemuxControlQuery::SetPauseState(paused) => {
                stream.set_pause_state(paused)?;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::CanControlPace => Ok(DemuxControlReply::Bool(stream.can_control_pace())),
            DemuxControlQuery::GetPtsDelay => Ok(DemuxControlReply::Tick(stream.pts_delay())),
        }
    }

    /// Reads and applies an `NSVs` sync chunk header (`ReadNSVs`).
    pub fn read_nsvs<S: NsvStream, O: NsvEsOut>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<()> {
        let mut header = [0u8; NSVS_HEADER_SIZE];
        if stream.read(&mut header)? < NSVS_HEADER_SIZE {
            return Err(VlcError::Generic("cannot read NSVs header".into()));
        }

        // Video
        let video_fcc = map_nsv_video_fourcc([header[4], header[5], header[6], header[7]]);
        if video_fcc != FOURCC_NONE && video_fcc != self.fmt_video.codec {
            self.fmt_video.init(EsCategory::Video, video_fcc);
            let width = u16::from_le_bytes([header[12], header[13]]);
            let height = u16::from_le_bytes([header[14], header[15]]);
            self.fmt_video.width = width;
            self.fmt_video.height = height;
            self.fmt_video.visible_width = width;
            self.fmt_video.visible_height = height;
            if let Some(old_video) = self.p_video.take() {
                out.del_es(old_video);
            }
            self.p_video = out.add_es(&self.fmt_video);
        }

        // Audio
        let audio_fcc = map_nsv_audio_fourcc([header[8], header[9], header[10], header[11]]);
        if audio_fcc != FOURCC_NONE && audio_fcc != self.fmt_audio.codec {
            if let Some(old_audio) = self.p_audio.take() {
                out.del_es(old_audio);
            }
            self.fmt_audio.init(EsCategory::Audio, audio_fcc);
        }

        // Frame rate -> PCR increment
        self.i_pcr_inc = decode_nsv_pcr_inc(header[16]);

        if self.p_audio.is_none() && self.p_video.is_none() {
            return Err(VlcError::Generic(
                "unable to play neither audio nor video, aborting".into(),
            ));
        }

        Ok(())
    }
}

/// Scans forward in the stream until an `"NSVf"` or `"NSVs"` signature is aligned at the read cursor (`ReSynch`).
pub fn re_synch<S: NsvStream>(stream: &mut S) -> VlcResult<()> {
    loop {
        let found_offset = {
            let peek = stream.peek(NSV_RESYNCH_PEEK_SIZE)?;
            let i_peek = peek.len();
            if i_peek < 8 {
                return Err(VlcError::Generic("NSV resynch failed: EOF".into()));
            }

            let mut i_skip = 0usize;
            let mut matched = None;
            while i_skip < i_peek - 4 {
                let sig = &peek[i_skip..i_skip + 4];
                if sig == NSVF_SIGNATURE || sig == NSVS_SIGNATURE {
                    matched = Some(i_skip);
                    break;
                }
                i_skip += 1;
            }
            (matched, i_skip)
        };

        match found_offset {
            (Some(skip), _) => {
                if skip > 0 && stream.skip(skip)? != skip {
                    return Err(VlcError::Generic("NSV resynch skip failed".into()));
                }
                return Ok(());
            }
            (None, skip) => {
                if stream.skip(skip)? != skip {
                    return Err(VlcError::Generic("NSV resynch advance failed".into()));
                }
            }
        }
    }
}

/// Skips an `"NSVf"` file header chunk (`ReadNSVf`).
pub fn read_nsvf<S: NsvStream>(stream: &mut S) -> VlcResult<()> {
    let header_size = {
        let p = stream.peek(8)?;
        if p.len() < 8 {
            return Err(VlcError::Generic("cannot peek NSVf header".into()));
        }
        u32::from_le_bytes([p[4], p[5], p[6], p[7]])
    };

    if header_size == 0 || header_size == u32::MAX {
        return Err(VlcError::Generic("invalid NSVf header size".into()));
    }
    let skip_len = usize::try_from(header_size)
        .ok()
        .filter(|&n| n <= isize::MAX as usize)
        .ok_or_else(|| VlcError::Generic("NSVf header size exceeds SSIZE_MAX".into()))?;

    if stream.skip(skip_len)? != skip_len {
        return Err(VlcError::Generic("truncated NSVf chunk".into()));
    }
    Ok(())
}

/// Maps a 4-byte NSV video FourCC to its VLC normalized [`VlcFourcc`].
pub const fn map_nsv_video_fourcc(raw: [u8; 4]) -> VlcFourcc {
    match &raw {
        b"VP3 " | b"VP30" => VlcFourcc::from_bytes(*b"VP30"),
        b"VP31" => VlcFourcc::from_bytes(*b"VP31"),
        b"VP5 " | b"VP50" => VlcFourcc::from_bytes(*b"VP50"),
        b"VP60" | b"VP61" | b"VP62" | b"VP80" | b"H264" | b"NONE" => VlcFourcc::from_bytes(raw),
        _ => VlcFourcc::from_bytes(raw),
    }
}

/// Maps a 4-byte NSV audio FourCC to its VLC normalized [`VlcFourcc`].
pub const fn map_nsv_audio_fourcc(raw: [u8; 4]) -> VlcFourcc {
    match &raw {
        b"MP3 " => VlcFourcc::from_bytes(*b"mpga"),
        b"PCM " => VlcFourcc::from_bytes(*b"araw"),
        b"AAC " | b"AACP" => VlcFourcc::from_bytes(*b"mp4a"),
        b"SPX " => VlcFourcc::from_bytes(*b"spx "),
        b"NONE" => FOURCC_NONE,
        _ => VlcFourcc::from_bytes(raw),
    }
}

/// Decodes the NSV `header[16]` frame-rate byte into per-frame PCR increment (`VlcTick`).
pub const fn decode_nsv_pcr_inc(fps_byte: u8) -> VlcTick {
    if (fps_byte & 0x80) != 0 {
        let base: VlcTick = match fps_byte & 0x03 {
            0 => 33_333, // 300000 / 9 (30 fps)
            1 => 33_367, // 300300 / 9 (29.97 fps)
            2 => 40_000, // 360000 / 9 (25 fps)
            3 => 41_700, // 375300 / 9 (23.98 fps)
            _ => unreachable!(),
        };

        if fps_byte < 0xc0 {
            let factor = (((fps_byte ^ 0x80) >> 2) as VlcTick) + 1;
            base * factor
        } else {
            let divisor = (((fps_byte ^ 0xc0) >> 2) as VlcTick) + 1;
            base / divisor
        }
    } else if fps_byte != 0 {
        // Equivalent to vlc_tick_from_samples(1, fps_byte)
        CLOCK_FREQ / (fps_byte as VlcTick)
    } else {
        vlc_tick_from_ms(40)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_nsvs_chunk(
        video: &[u8; 4],
        audio: &[u8; 4],
        width: u16,
        height: u16,
        fps_byte: u8,
    ) -> Vec<u8> {
        let mut buf = Vec::with_capacity(NSVS_HEADER_SIZE);
        buf.extend_from_slice(&NSVS_SIGNATURE);
        buf.extend_from_slice(video);
        buf.extend_from_slice(audio);
        buf.extend_from_slice(&width.to_le_bytes());
        buf.extend_from_slice(&height.to_le_bytes());
        buf.push(fps_byte);
        buf.extend_from_slice(&[0u8; 2]); // sync offset bytes [17..19]
        buf
    }

    fn build_frame_header(video_aux_len: usize, aux_count: u8, audio_len: u16) -> [u8; 5] {
        let h0 = ((aux_count & 0x0f) | (((video_aux_len & 0x0f) as u8) << 4)) as u8;
        let h1 = ((video_aux_len >> 4) & 0xff) as u8;
        let h2 = ((video_aux_len >> 12) & 0xff) as u8;
        let a = audio_len.to_le_bytes();
        [h0, h1, h2, a[0], a[1]]
    }

    #[test]
    fn test_fourcc_mapping_and_fps_decoding() {
        assert_eq!(map_nsv_video_fourcc(*b"VP3 "), VlcFourcc::from_bytes(*b"VP30"));
        assert_eq!(map_nsv_video_fourcc(*b"VP5 "), VlcFourcc::from_bytes(*b"VP50"));
        assert_eq!(map_nsv_video_fourcc(*b"H264"), VlcFourcc::from_bytes(*b"H264"));

        assert_eq!(map_nsv_audio_fourcc(*b"MP3 "), VlcFourcc::from_bytes(*b"mpga"));
        assert_eq!(map_nsv_audio_fourcc(*b"PCM "), FOURCC_ARAW);
        assert_eq!(map_nsv_audio_fourcc(*b"AACP"), VlcFourcc::from_bytes(*b"mp4a"));
        assert_eq!(map_nsv_audio_fourcc(*b"SPX "), VlcFourcc::from_bytes(*b"spx "));

        assert_eq!(decode_nsv_pcr_inc(0x00), 40_000);
        assert_eq!(decode_nsv_pcr_inc(25), 40_000);
        assert_eq!(decode_nsv_pcr_inc(0x81), 33_367);
        assert_eq!(decode_nsv_pcr_inc(0x85), 33_367 * 2);
        assert_eq!(decode_nsv_pcr_inc(0xc6), 40_000 / 2);
    }

    #[test]
    fn test_resynch_and_nsvf_skip() {
        let mut data = vec![0x11, 0x22, 0x33, 0x44, 0x55];
        data.extend_from_slice(&NSVF_SIGNATURE);
        data.extend_from_slice(&12u32.to_le_bytes());
        data.extend_from_slice(&[0xaa; 4]);
        data.extend_from_slice(&build_nsvs_chunk(b"VP62", b"MP3 ", 640, 480, 25));

        let mut stream = MemoryNsvStream::new(data);
        assert!(NsvDemuxer::open(&mut stream, false).is_err());

        stream.seek(0).unwrap();
        let mut demuxer = NsvDemuxer::open(&mut stream, true).unwrap();
        assert_eq!(stream.tell(), 5);

        read_nsvf(&mut stream).unwrap();
        assert_eq!(stream.tell(), 17);

        let mut out = CollectingEsOut::default();
        demuxer.read_nsvs(&mut stream, &mut out).unwrap();
        assert_eq!(demuxer.fmt_video.codec, VlcFourcc::from_bytes(*b"VP62"));
        assert_eq!(demuxer.fmt_video.width, 640);
        assert_eq!(demuxer.fmt_video.height, 480);
        assert_eq!(demuxer.fmt_audio.codec, VlcFourcc::from_bytes(*b"mpga"));
        assert_eq!(demuxer.i_pcr_inc, 40_000);
    }

    #[test]
    fn test_demux_video_subt_araw_and_continuation() {
        let mut data = Vec::new();
        data.extend_from_slice(&build_nsvs_chunk(b"VP3 ", b"PCM ", 320, 240, 0x82)); // 25fps -> 40ms

        // Frame 1: video + SUBT aux + PCM (araw) audio
        let sub_payload = b"en\0Hello NSV!";
        let aux_len = 2 + sub_payload.len(); // 2 skipped bytes + subtitle payload
        let vid_payload = b"\x01\x02\x03\x04";
        let total_video_field = NSV_AUX_HEADER_SIZE + aux_len + vid_payload.len();
        let pcm_hdr = [0x10u8, 2, 0x44, 0xac]; // 2 channels, 44100 Hz
        let pcm_samples = [0x55u8; 6];
        let audio_total = (pcm_hdr.len() + pcm_samples.len()) as u16;

        data.extend_from_slice(&build_frame_header(total_video_field, 1, audio_total));
        data.extend_from_slice(&(aux_len as u16).to_le_bytes());
        data.extend_from_slice(b"SUBT");
        data.extend_from_slice(&[0x00, 0x00]); // 2 bytes skipped before subtitle data
        data.extend_from_slice(sub_payload);
        data.extend_from_slice(vid_payload);
        data.extend_from_slice(&pcm_hdr);
        data.extend_from_slice(&pcm_samples);

        // Frame 2: 0xbeef continuation sync + video only (needs >= 8 bytes available for peek(8))
        data.extend_from_slice(&NSV_FRAME_SYNC.to_le_bytes());
        let vid2 = b"\x0a\x0b\x0c\x0d";
        data.extend_from_slice(&build_frame_header(vid2.len(), 0, 0));
        data.extend_from_slice(vid2);

        let mut stream = MemoryNsvStream::new(data);
        let mut demuxer = NsvDemuxer::open(&mut stream, false).unwrap();
        let mut out = CollectingEsOut::default();

        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Eof);

        assert_eq!(out.pcrs, vec![VLC_TICK_0, VLC_TICK_0 + 40_000]);
        assert_eq!(demuxer.fmt_audio.audio_channels, 2);
        assert_eq!(demuxer.fmt_audio.audio_rate, 44_100);

        // Expected sent frames: sub, video1, audio1, video2
        assert_eq!(out.frames.len(), 4);
        assert_eq!(out.frames[0].1.data, b"Hello NSV!");
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(out.frames[0].1.dts, VLC_TICK_0 + vlc_tick_from_sec(4));
        assert_eq!(out.frames[1].1.data, vid_payload);
        assert_eq!(out.frames[2].1.data, pcm_samples);
        assert_eq!(out.frames[3].1.data, vid2);
        assert_eq!(out.frames[3].1.dts, VLC_TICK_0 + 40_000);
    }

    #[test]
    fn test_control_position_time_fps_and_record() {
        let mut data = Vec::new();
        data.extend_from_slice(&build_nsvs_chunk(b"H264", b"AAC ", 1280, 720, 30));
        data.extend_from_slice(&build_frame_header(4, 0, 0));
        data.extend_from_slice(&[1, 2, 3, 4]);
        // Pad enough bytes for second peek(8) after seek
        data.extend_from_slice(&build_nsvs_chunk(b"H264", b"AAC ", 1280, 720, 30));

        let mut stream = MemoryNsvStream::new(data);
        let mut demuxer = NsvDemuxer::open(&mut stream, false).unwrap();
        let mut out = CollectingEsOut::default();

        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::CanRecord).unwrap(),
            DemuxControlReply::Bool(true)
        );
        demuxer
            .control(
                &mut stream,
                DemuxControlQuery::SetRecordState {
                    enabled: true,
                    dir_path: Some("/tmp/rec".into()),
                },
            )
            .unwrap();

        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(
            stream.record_events,
            vec![(true, Some("/tmp/rec".into()), Some("nsv".into()))]
        );

        let DemuxControlReply::Float(fps) = demuxer
            .control(&mut stream, DemuxControlQuery::GetFps)
            .unwrap()
        else {
            panic!("expected Float");
        };
        assert!((fps - 30.0003).abs() < 0.01);

        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(demuxer.i_pcr_inc)
        );

        demuxer
            .control(&mut stream, DemuxControlQuery::SetPosition(0.5))
            .unwrap();
        assert!(demuxer.control(&mut stream, DemuxControlQuery::GetTime).is_err());
        assert!(demuxer.control(&mut stream, DemuxControlQuery::SetTime(0)).is_err());
    }
}
