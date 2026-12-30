//! Pure-Rust port of `videolan/vlc` `modules/demux/pva.c` (PVA demuxer).
//!
//! Upstream source: `modules/demux/pva.c` (Copyright (C) 2004 VLC authors and VideoLAN,
//! Authors: Laurent Aimar). Licensed under the GNU Lesser General Public License
//! version 2.1 or later (LGPL-2.1-or-later) / GPL-2.0-or-later, matching upstream VLC.

use std::io::{Read, Seek, SeekFrom};

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/pva.c`.
pub const PVA_MODULE_DESCRIPTION: &str = "PVA demuxer";
pub const PVA_MODULE_CAPABILITY: &str = "demux";
pub const PVA_MODULE_SCORE: i32 = 10;
pub const PVA_MODULE_SHORTCUTS: &[&str] = &["pva"];
pub const PVA_FILE_EXTENSIONS: &[&str] = &["pva"];

/// FourCC codecs registered by the PVA demuxer (`VLC_CODEC_MPGA`, `VLC_CODEC_MPGV`).
pub const VLC_CODEC_MPGA: VlcFourcc = VlcFourcc::from_bytes(*b"mpga");
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");

/// PVA packet header size in bytes.
pub const PVA_HEADER_SIZE: usize = 8;

/// Maximum peek window used by `ReSynch` (`vlc_stream_Peek(..., 1024)`).
pub const PVA_RESYNCH_PEEK_SIZE: usize = 1024;

/// Sync byte constants in a PVA header (`'A'`, `'V'`, ..., `0x55`).
pub const PVA_SYNC_BYTE_0: u8 = b'A';
pub const PVA_SYNC_BYTE_1: u8 = b'V';
pub const PVA_SYNC_BYTE_4: u8 = 0x55;

/// PVA stream identifiers (`p_peek[2]`).
pub const PVA_STREAM_VIDEO: u8 = 0x01;
pub const PVA_STREAM_AUDIO: u8 = 0x02;

/// PVA header flag bits (`p_peek[5]`).
pub const PVA_FLAG_PTS: u8 = 0x10;
pub const PVA_FLAG_PREBYTES_MASK: u8 = 0x03;

/// MPEG-2 90 kHz timestamp type and sentinel (`ts_90khz_t`, `TS_90KHZ_INVALID`).
pub type Ts90Khz = i64;
pub const TS_90KHZ_INVALID: Ts90Khz = -1;

/// Default PTS delay returned by `demux_vaControlHelper` (300 ms).
pub const PVA_DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Convert a 90 kHz MPEG timestamp delta to `VlcTick` (`FROM_SCALE_NZ` in `mpeg/timestamps.h`).
pub const fn from_scale_nz(ts: Ts90Khz) -> VlcTick {
    (ts * 100) / 9
}

/// Convert a 90 kHz MPEG timestamp to `VlcTick` (`FROM_SCALE` in `mpeg/timestamps.h`).
pub const fn from_scale(ts: Ts90Khz) -> VlcTick {
    VLC_TICK_0 + from_scale_nz(ts)
}

/// Decode a 33-bit MPEG-2 PES PTS/DTS timestamp from 5 bytes (`GetPESTimestamp` in `mpeg/pes.h`).
pub fn get_pes_timestamp(data: &[u8]) -> Option<Ts90Khz> {
    if data.len() < 5 {
        return None;
    }
    let ts = ((data[0] as Ts90Khz & 0x0e) << 29)
        | ((data[1] as Ts90Khz) << 22)
        | ((data[2] as Ts90Khz & 0xfe) << 14)
        | ((data[3] as Ts90Khz) << 7)
        | ((data[4] as Ts90Khz) >> 1);
    Some(ts)
}

/// Check whether `hdr` starts with the PVA sync signature (`'A'`, `'V'`, ..., `0x55`).
#[inline]
pub fn is_pva_sync(hdr: &[u8]) -> bool {
    hdr.len() >= 5
        && hdr[0] == PVA_SYNC_BYTE_0
        && hdr[1] == PVA_SYNC_BYTE_1
        && hdr[4] == PVA_SYNC_BYTE_4
}

/// Parsed 8-byte PVA packet header.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PvaPacketHeader {
    pub stream_id: u8,
    pub counter: u8,
    pub flags: u8,
    pub payload_size: u16,
}

impl PvaPacketHeader {
    /// Parse an 8-byte PVA header if it matches the PVA sync signature.
    pub fn parse(hdr: &[u8]) -> Option<Self> {
        if hdr.len() < PVA_HEADER_SIZE || !is_pva_sync(hdr) {
            return None;
        }
        Some(Self {
            stream_id: hdr[2],
            counter: hdr[3],
            flags: hdr[5],
            payload_size: u16::from_be_bytes([hdr[6], hdr[7]]),
        })
    }
}

/// Elementary stream registration descriptor passed to `PvaEsOut::add_es`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PvaEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub packetized: bool,
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Output sink abstraction mirroring VLC's `es_out_t` (`es_out_Add`, `es_out_SetPCR`, `es_out_Send`).
pub trait PvaEsOut {
    fn add_es(&mut self, fmt: PvaEsFormat) -> EsOutId;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// Event recorded by [`PvaEventSink`] for deterministic inspection and testing.
#[derive(Debug, Clone, PartialEq)]
pub enum PvaOutputEvent {
    AddEs { id: EsOutId, format: PvaEsFormat },
    SetPcr(VlcTick),
    Send { id: EsOutId, frame: VlcFrame },
}

/// In-memory [`PvaEsOut`] implementation collecting all ES registrations, PCRs, and frames.
#[derive(Debug, Default, Clone)]
pub struct PvaEventSink {
    next_id: usize,
    pub events: Vec<PvaOutputEvent>,
}

impl PvaEventSink {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pcrs(&self) -> Vec<VlcTick> {
        self.events
            .iter()
            .filter_map(|ev| match ev {
                PvaOutputEvent::SetPcr(pcr) => Some(*pcr),
                _ => None,
            })
            .collect()
    }

    pub fn frames_for(&self, id: EsOutId) -> Vec<&VlcFrame> {
        self.events
            .iter()
            .filter_map(|ev| match ev {
                PvaOutputEvent::Send { id: ev_id, frame } if *ev_id == id => Some(frame),
                _ => None,
            })
            .collect()
    }
}

impl PvaEsOut for PvaEventSink {
    fn add_es(&mut self, fmt: PvaEsFormat) -> EsOutId {
        let id = EsOutId(self.next_id);
        self.next_id += 1;
        self.events.push(PvaOutputEvent::AddEs { id, format: fmt });
        id
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.events.push(PvaOutputEvent::SetPcr(pcr));
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.events.push(PvaOutputEvent::Send { id, frame });
    }
}

/// Byte stream interface mirroring VLC's `stream_t` operations used by `pva.c`.
pub trait PvaStream {
    /// Peek up to `len` bytes without advancing the stream position.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    /// Read up to `len` bytes into a new `VlcFrame`, returning `None` at EOF.
    fn read_block(&mut self, len: usize) -> VlcResult<Option<VlcFrame>>;
    /// Advance/discard up to `len` bytes, returning the actual byte count skipped.
    fn skip(&mut self, len: usize) -> VlcResult<usize>;
    /// Return current stream byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;
    /// Return total stream size in bytes if known (`stream_Size`).
    fn size(&mut self) -> Option<u64>;
    /// Return whether random seeking is supported (`DEMUX_CAN_SEEK`).
    fn can_seek(&self) -> bool;
    /// Seek to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
}

/// Buffered `PvaStream` adapter over any `std::io::Read + std::io::Seek`.
pub struct BufferedPvaStream<R> {
    inner: R,
    buf: Vec<u8>,
    pos: u64,
    seekable: bool,
}

impl<R: Read + Seek> BufferedPvaStream<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            pos: 0,
            seekable: true,
        }
    }

    pub fn with_seekable(inner: R, seekable: bool) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            pos: 0,
            seekable,
        }
    }

    pub fn into_inner(self) -> R {
        self.inner
    }
}

impl<R: Read + Seek> PvaStream for BufferedPvaStream<R> {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        while self.buf.len() < len {
            let need = len - self.buf.len();
            let chunk_size = need.min(4096);
            let old_len = self.buf.len();
            self.buf.resize(old_len + chunk_size, 0);
            match self.inner.read(&mut self.buf[old_len..]) {
                Ok(0) => {
                    self.buf.truncate(old_len);
                    break;
                }
                Ok(n) => {
                    self.buf.truncate(old_len + n);
                }
                Err(e) => {
                    self.buf.truncate(old_len);
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        let avail = self.buf.len().min(len);
        Ok(&self.buf[..avail])
    }

    fn read_block(&mut self, len: usize) -> VlcResult<Option<VlcFrame>> {
        if len == 0 {
            return Ok(None);
        }
        let mut out = Vec::with_capacity(len);
        let from_buf = len.min(self.buf.len());
        if from_buf > 0 {
            out.extend_from_slice(self.buf.drain(..from_buf).as_slice());
            self.pos += from_buf as u64;
        }
        while out.len() < len {
            let need = len - out.len();
            let old_len = out.len();
            out.resize(old_len + need, 0);
            match self.inner.read(&mut out[old_len..]) {
                Ok(0) => {
                    out.truncate(old_len);
                    break;
                }
                Ok(n) => {
                    out.truncate(old_len + n);
                    self.pos += n as u64;
                }
                Err(e) => {
                    out.truncate(old_len);
                    return Err(VlcError::Io(e.to_string()));
                }
            }
        }
        if out.is_empty() {
            Ok(None)
        } else {
            Ok(Some(VlcFrame::new(out)))
        }
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let mut skipped = 0usize;
        let from_buf = len.min(self.buf.len());
        if from_buf > 0 {
            self.buf.drain(..from_buf);
            self.pos += from_buf as u64;
            skipped += from_buf;
        }
        let mut scratch = [0u8; 4096];
        while skipped < len {
            let to_read = (len - skipped).min(scratch.len());
            match self.inner.read(&mut scratch[..to_read]) {
                Ok(0) => break,
                Ok(n) => {
                    self.pos += n as u64;
                    skipped += n;
                }
                Err(e) => return Err(VlcError::Io(e.to_string())),
            }
        }
        Ok(skipped)
    }

    fn tell(&self) -> u64 {
        self.pos
    }

    fn size(&mut self) -> Option<u64> {
        if !self.seekable {
            return None;
        }
        let cur = self.pos + self.buf.len() as u64;
        let end = self.inner.seek(SeekFrom::End(0)).ok()?;
        let _ = self.inner.seek(SeekFrom::Start(cur));
        Some(end)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        self.inner
            .seek(SeekFrom::Start(pos))
            .map_err(|e| VlcError::Io(e.to_string()))?;
        self.buf.clear();
        self.pos = pos;
        Ok(())
    }
}

/// Demuxer step status matching `VLC_DEMUXER_SUCCESS` and `VLC_DEMUXER_EOF`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    Success,
    Eof,
}

/// Control queries handled by `Control()` in `modules/demux/pva.c`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum PvaControl {
    CanSeek,
    GetPosition,
    SetPosition(f64),
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
    SetTime(VlcTick),
    GetTime,
    GetLength,
    GetFps,
}

/// Control query results returned by [`PvaDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum PvaControlResult {
    Bool(bool),
    Position(f64),
    PtsDelay(VlcTick),
    Ack,
}

/// State machine mirroring `demux_sys_t` in `modules/demux/pva.c`.
#[derive(Debug)]
pub struct PvaDemuxer {
    video_es: EsOutId,
    audio_es: EsOutId,
    i_vc: i32,
    i_ac: i32,
    pes_chain: Vec<VlcFrame>,
    es_chain: Vec<VlcFrame>,
    b_pcr_audio: bool,
    paused: bool,
}

impl PvaDemuxer {
    /// Open and validate a PVA stream, mirroring `Open()` in `modules/demux/pva.c`.
    ///
    /// When `force` is `true`, attempts [`Self::resynch`] if the stream does not
    /// start immediately on a PVA sync header.
    pub fn open<S: PvaStream, O: PvaEsOut>(
        stream: &mut S,
        out: &mut O,
        force: bool,
    ) -> VlcResult<Self> {
        let peek = stream.peek(PVA_HEADER_SIZE)?;
        if peek.len() < PVA_HEADER_SIZE {
            return Err(VlcError::Generic("not enough data for PVA header".into()));
        }
        if !is_pva_sync(peek) && (!force || Self::resynch(stream).is_err()) {
            return Err(VlcError::Generic("not a valid PVA stream".into()));
        }

        let audio_es = out.add_es(PvaEsFormat {
            category: EsCategory::Audio,
            codec: VLC_CODEC_MPGA,
            packetized: false,
        });
        let video_es = out.add_es(PvaEsFormat {
            category: EsCategory::Video,
            codec: VLC_CODEC_MPGV,
            packetized: false,
        });

        Ok(Self {
            video_es,
            audio_es,
            i_vc: -1,
            i_ac: -1,
            pes_chain: Vec::new(),
            es_chain: Vec::new(),
            b_pcr_audio: false,
            paused: false,
        })
    }

    pub fn video_es_id(&self) -> EsOutId {
        self.video_es
    }

    pub fn audio_es_id(&self) -> EsOutId {
        self.audio_es
    }

    pub fn has_audio_pcr(&self) -> bool {
        self.b_pcr_audio
    }

    /// Scan forward in `stream` until the next `'A','V',...,0x55` PVA header (`ReSynch`).
    pub fn resynch<S: PvaStream>(stream: &mut S) -> VlcResult<()> {
        loop {
            let i_peek = stream.peek(PVA_RESYNCH_PEEK_SIZE)?.len();
            if i_peek < PVA_HEADER_SIZE {
                break;
            }

            let mut found_at = None;
            {
                let peek = stream.peek(i_peek)?;
                let limit = i_peek.saturating_sub(5);
                let mut i_skip = 0;
                while i_skip < limit {
                    if is_pva_sync(&peek[i_skip..]) {
                        found_at = Some(i_skip);
                        break;
                    }
                    i_skip += 1;
                }
            }

            if let Some(i_skip) = found_at {
                if i_skip > 0 && stream.skip(i_skip)? != i_skip {
                    return Err(VlcError::Generic("failed to skip to PVA sync".into()));
                }
                return Ok(());
            }

            let advance = i_peek.saturating_sub(5);
            if advance == 0 || stream.skip(advance)? != advance {
                break;
            }
        }

        Err(VlcError::Generic("PVA sync marker not found".into()))
    }

    /// Demux a single PVA packet (`Demux` in `modules/demux/pva.c`).
    pub fn demux<S: PvaStream, O: PvaEsOut>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<DemuxStatus> {
        let peek_len = stream.peek(PVA_HEADER_SIZE)?.len();
        if peek_len < PVA_HEADER_SIZE {
            return Ok(DemuxStatus::Eof);
        }
        let need_resynch = !is_pva_sync(stream.peek(PVA_HEADER_SIZE)?);
        if need_resynch {
            Self::resynch(stream)?;
            if stream.peek(PVA_HEADER_SIZE)?.len() < PVA_HEADER_SIZE {
                return Ok(DemuxStatus::Eof);
            }
        }

        let hdr = PvaPacketHeader::parse(stream.peek(PVA_HEADER_SIZE)?)
            .ok_or_else(|| VlcError::Generic("invalid PVA header after resynch".into()))?;
        let i_size = hdr.payload_size as usize;

        match hdr.stream_id {
            PVA_STREAM_VIDEO => {
                if self.i_vc >= 0 && ((self.i_vc + 1) & 0xff) != hdr.counter as i32 {
                    self.es_chain.clear();
                }
                self.i_vc = hdr.counter as i32;

                let mut i_pts: Ts90Khz = TS_90KHZ_INVALID;
                let mut i_skip: usize = PVA_HEADER_SIZE;
                let mut remaining_size: isize = i_size as isize;

                if (hdr.flags & PVA_FLAG_PTS) != 0 {
                    let i_pre = (hdr.flags & PVA_FLAG_PREBYTES_MASK) as usize;
                    if let Some(mut frame) = stream.read_block(PVA_HEADER_SIZE + 4 + i_pre)? {
                        if frame.data.len() >= 12 {
                            i_pts = u32::from_be_bytes([
                                frame.data[8],
                                frame.data[9],
                                frame.data[10],
                                frame.data[11],
                            ]) as Ts90Khz;
                        }
                        if frame.data.len() > 12 {
                            frame.data.drain(..12);
                            self.es_chain.push(frame);
                        }
                    }
                    remaining_size -= (4 + i_pre) as isize;
                    i_skip = 0;

                    if !self.es_chain.is_empty() {
                        let first_pts = self.es_chain[0].pts;
                        if first_pts != VLC_TICK_INVALID && !self.b_pcr_audio {
                            out.set_pcr(first_pts);
                        }
                        if let Some(gathered) = chain_gather(std::mem::take(&mut self.es_chain)) {
                            out.send(self.video_es, gathered);
                        }
                    }
                }

                let read_len = if remaining_size > 0 {
                    remaining_size as usize + i_skip
                } else {
                    i_skip
                };
                if read_len > 0 {
                    if let Some(mut frame) = stream.read_block(read_len)? {
                        if frame.data.len() >= i_skip {
                            if i_skip > 0 {
                                frame.data.drain(..i_skip);
                            }
                            if i_pts != TS_90KHZ_INVALID {
                                frame.pts = from_scale(i_pts);
                            }
                            self.es_chain.push(frame);
                        }
                    }
                }
            }

            PVA_STREAM_AUDIO => {
                if self.i_ac >= 0 && ((self.i_ac + 1) & 0xff) != hdr.counter as i32 {
                    self.pes_chain.clear();
                }
                self.i_ac = hdr.counter as i32;

                if (hdr.flags & PVA_FLAG_PTS) != 0 && !self.pes_chain.is_empty() {
                    self.parse_pes(out);
                }

                if let Some(mut frame) = stream.read_block(i_size + PVA_HEADER_SIZE)? {
                    if frame.data.len() >= PVA_HEADER_SIZE {
                        frame.data.drain(..PVA_HEADER_SIZE);
                        // Non-compliant streams sometimes omit the pes_start flag;
                        // flush pending PES when a 0x00 0x00 0x01 start code appears.
                        if !self.pes_chain.is_empty()
                            && frame.data.len() > 4
                            && frame.data[0] == 0x00
                            && frame.data[1] == 0x00
                            && frame.data[2] == 0x01
                        {
                            self.parse_pes(out);
                        }
                        self.pes_chain.push(frame);
                    }
                }
            }

            _ => {
                let to_skip = i_size + PVA_HEADER_SIZE;
                if stream.skip(to_skip)? != to_skip {
                    return Ok(DemuxStatus::Eof);
                }
            }
        }

        Ok(DemuxStatus::Success)
    }

    /// Demux all remaining packets until EOF (`Demux` loop).
    pub fn demux_all<S: PvaStream, O: PvaEsOut>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> VlcResult<usize> {
        let mut packets = 0usize;
        while self.demux(stream, out)? == DemuxStatus::Success {
            packets += 1;
        }
        Ok(packets)
    }

    /// Handle demux control queries (`Control` in `modules/demux/pva.c`).
    pub fn control<S: PvaStream>(
        &mut self,
        stream: &mut S,
        query: PvaControl,
    ) -> VlcResult<PvaControlResult> {
        match query {
            PvaControl::CanSeek => Ok(PvaControlResult::Bool(stream.can_seek())),
            PvaControl::GetPosition => match stream.size() {
                Some(size) if size > 0 => {
                    let current = stream.tell() as f64;
                    Ok(PvaControlResult::Position(current / size as f64))
                }
                _ => Err(VlcError::Generic("unknown stream size".into())),
            },
            PvaControl::SetPosition(pos) => {
                let size = stream
                    .size()
                    .ok_or_else(|| VlcError::Generic("unknown stream size".into()))?;
                let target = ((size as f64) * pos).max(0.0) as u64;
                stream.seek(target)?;
                Self::resynch(stream)?;
                Ok(PvaControlResult::Ack)
            }
            PvaControl::CanPause | PvaControl::CanControlPace => {
                Ok(PvaControlResult::Bool(stream.can_seek()))
            }
            PvaControl::SetPauseState(paused) => {
                if !stream.can_seek() {
                    return Err(VlcError::Generic("cannot pause unseekable stream".into()));
                }
                self.paused = paused;
                Ok(PvaControlResult::Ack)
            }
            PvaControl::GetPtsDelay => Ok(PvaControlResult::PtsDelay(PVA_DEFAULT_PTS_DELAY)),
            PvaControl::SetTime(_)
            | PvaControl::GetTime
            | PvaControl::GetLength
            | PvaControl::GetFps => Err(VlcError::Generic("unsupported control query".into())),
        }
    }

    /// Discard any buffered incomplete video/audio chains (`Close` cleanup).
    pub fn close(&mut self) {
        self.es_chain.clear();
        self.pes_chain.clear();
    }

    /// Parse accumulated audio PES blocks and emit an elementary audio frame (`ParsePES`).
    fn parse_pes<O: PvaEsOut>(&mut self, out: &mut O) {
        let pes_chain = std::mem::take(&mut self.pes_chain);
        let mut hdr = [0u8; 20];
        let hdr_read = chain_extract(&pes_chain, &mut hdr);

        // See §2.4.3.6 of ISO 13818-1.
        if hdr_read < 9 {
            return;
        }
        if hdr[0] != 0 || hdr[1] != 0 || hdr[2] != 1 {
            return;
        }

        // Assume MPEG-2 PES.
        let i_skip = hdr[8] as usize + 9;
        let Some(mut p_pes) = chain_gather(pes_chain) else {
            return;
        };
        if p_pes.data.len() <= i_skip {
            return;
        }

        p_pes.data.drain(..i_skip);

        if (hdr[7] & 0x80) != 0 && hdr_read >= 9 + 1 + 5 {
            if let Some(i_pts) = get_pes_timestamp(&hdr[9..14]) {
                p_pes.pts = from_scale(i_pts);
            }
            if (hdr[7] & 0x40) != 0 && hdr_read >= 14 + 1 + 5 {
                if let Some(i_dts) = get_pes_timestamp(&hdr[14..19]) {
                    p_pes.dts = from_scale(i_dts);
                }
            }
        }

        if p_pes.pts != VLC_TICK_INVALID {
            out.set_pcr(p_pes.pts);
            self.b_pcr_audio = true;
        }
        out.send(self.audio_es, p_pes);
    }
}

/// Copy up to `dst.len()` bytes across a chain of `VlcFrame`s (`block_ChainExtract`).
fn chain_extract(chain: &[VlcFrame], dst: &mut [u8]) -> usize {
    let mut copied = 0usize;
    for frame in chain {
        if copied >= dst.len() {
            break;
        }
        let n = (dst.len() - copied).min(frame.data.len());
        dst[copied..copied + n].copy_from_slice(&frame.data[..n]);
        copied += n;
    }
    copied
}

/// Concatenate a chain of `VlcFrame`s into a single `VlcFrame` (`block_ChainGather`).
fn chain_gather(chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    let mut iter = chain.into_iter();
    let mut first = iter.next()?;
    let extra_len: usize = iter.as_slice().iter().map(|f| f.data.len()).sum();
    if extra_len > 0 {
        first.data.reserve(extra_len);
        for frame in iter {
            first.data.extend_from_slice(&frame.data);
        }
    }
    Some(first)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn make_pva_packet(stream_id: u8, counter: u8, flags: u8, payload: &[u8]) -> Vec<u8> {
        let mut pkt = Vec::with_capacity(PVA_HEADER_SIZE + payload.len());
        pkt.push(PVA_SYNC_BYTE_0);
        pkt.push(PVA_SYNC_BYTE_1);
        pkt.push(stream_id);
        pkt.push(counter);
        pkt.push(PVA_SYNC_BYTE_4);
        pkt.push(flags);
        pkt.extend_from_slice(&(payload.len() as u16).to_be_bytes());
        pkt.extend_from_slice(payload);
        pkt
    }

    fn encode_pes_ts(ts: u64, prefix_nibble: u8) -> [u8; 5] {
        [
            (prefix_nibble << 4) | (((ts >> 29) as u8) & 0x0e) | 0x01,
            ((ts >> 22) & 0xff) as u8,
            (((ts >> 14) as u8) & 0xfe) | 0x01,
            ((ts >> 7) & 0xff) as u8,
            (((ts << 1) as u8) & 0xfe) | 0x01,
        ]
    }

    #[test]
    fn test_pva_header_and_pes_timestamp() {
        let pkt = make_pva_packet(PVA_STREAM_VIDEO, 7, PVA_FLAG_PTS | 0x02, &[1, 2, 3, 4, 5, 6]);
        let hdr = PvaPacketHeader::parse(&pkt).expect("valid PVA header");
        assert_eq!(hdr.stream_id, PVA_STREAM_VIDEO);
        assert_eq!(hdr.counter, 7);
        assert_eq!(hdr.flags, 0x12);
        assert_eq!(hdr.payload_size, 6);

        let raw_ts = 90_000u64 * 12 + 45_000; // 12.5 s at 90 kHz
        let encoded = encode_pes_ts(raw_ts, 0x02);
        let decoded = get_pes_timestamp(&encoded).unwrap();
        assert_eq!(decoded, raw_ts as i64);
        assert_eq!(from_scale(decoded), VLC_TICK_0 + vlc_tick_from_ms(12_500));
    }

    #[test]
    fn test_demux_video_and_audio_with_prebytes_and_pes() {
        let mut data = Vec::new();

        // Video packet 0: PTS = 90_000 (1.0 s), i_pre = 0, payload [0xaa, 0xbb]
        let mut v0 = Vec::new();
        v0.extend_from_slice(&90_000u32.to_be_bytes());
        v0.extend_from_slice(&[0xaa, 0xbb]);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 0, PVA_FLAG_PTS, &v0));

        // Video packet 1: continuation, payload [0xcc]
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 1, 0x00, &[0xcc]));

        // Video packet 2: PTS = 180_000 (2.0 s), i_pre = 1 ([0xdd] belongs to frame 0), payload [0xee]
        let mut v2 = Vec::new();
        v2.extend_from_slice(&180_000u32.to_be_bytes());
        v2.push(0xdd);
        v2.push(0xee);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 2, PVA_FLAG_PTS | 0x01, &v2));

        // Audio packet 0: MPEG-2 PES header with PTS=270_000 (3s) & DTS=261_000 (2.9s), payload [0x11, 0x22]
        let mut pes0 = vec![
            0x00, 0x00, 0x01, 0xc0, // start code + stream id
            0x00, 0x10,             // PES packet length
            0x80, 0xc0,             // MPEG-2 PES, PTS+DTS flags
            0x0a,                   // header_data_length = 10
        ];
        pes0.extend_from_slice(&encode_pes_ts(270_000, 0x03));
        pes0.extend_from_slice(&encode_pes_ts(261_000, 0x01));
        pes0.extend_from_slice(&[0x11, 0x22]);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_AUDIO, 0, PVA_FLAG_PTS, &pes0));

        // Audio packet 1: new PES start flag flushes audio packet 0
        let pes1 = vec![0x00, 0x00, 0x01, 0xc0, 0x00, 0x04, 0x80, 0x00, 0x00, 0x99];
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_AUDIO, 1, PVA_FLAG_PTS, &pes1));

        let mut stream = BufferedPvaStream::new(Cursor::new(data));
        let mut sink = PvaEventSink::new();
        let mut demuxer = PvaDemuxer::open(&mut stream, &mut sink, false).unwrap();

        let count = demuxer.demux_all(&mut stream, &mut sink).unwrap();
        assert_eq!(count, 5);
        assert!(demuxer.has_audio_pcr());

        let video_frames = sink.frames_for(demuxer.video_es_id());
        assert_eq!(video_frames.len(), 1);
        assert_eq!(video_frames[0].data, vec![0xaa, 0xbb, 0xcc, 0xdd]);
        assert_eq!(video_frames[0].pts, from_scale(90_000));

        let audio_frames = sink.frames_for(demuxer.audio_es_id());
        assert_eq!(audio_frames.len(), 1);
        assert_eq!(audio_frames[0].data, vec![0x11, 0x22]);
        assert_eq!(audio_frames[0].pts, from_scale(270_000));
        assert_eq!(audio_frames[0].dts, from_scale(261_000));

        assert_eq!(sink.pcrs(), vec![from_scale(90_000), from_scale(270_000)]);
    }

    #[test]
    fn test_resynch_and_packet_loss() {
        let mut data = vec![0xff, 0x00, 0x12, 0x34, 0x56]; // leading garbage
        let mut v0 = Vec::new();
        v0.extend_from_slice(&90_000u32.to_be_bytes());
        v0.extend_from_slice(&[0x01, 0x02]);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 5, PVA_FLAG_PTS, &v0));
        // Packet with counter jump (5 -> 7 instead of 6) drops accumulated [0x01, 0x02]
        let mut v_jump = Vec::new();
        v_jump.extend_from_slice(&180_000u32.to_be_bytes());
        v_jump.extend_from_slice(&[0x03]);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 7, PVA_FLAG_PTS, &v_jump));
        // Next PTS packet flushes only [0x03]
        let mut v_flush = Vec::new();
        v_flush.extend_from_slice(&270_000u32.to_be_bytes());
        v_flush.extend_from_slice(&[0x04]);
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 8, PVA_FLAG_PTS, &v_flush));

        // Without force, open must reject garbage prefix
        let mut non_forced = BufferedPvaStream::new(Cursor::new(data.clone()));
        let mut sink = PvaEventSink::new();
        assert!(PvaDemuxer::open(&mut non_forced, &mut sink, false).is_err());

        // With force=true, open resynchronizes and demuxes
        let mut forced = BufferedPvaStream::new(Cursor::new(data));
        let mut sink = PvaEventSink::new();
        let mut demuxer = PvaDemuxer::open(&mut forced, &mut sink, true).unwrap();
        assert_eq!(demuxer.demux_all(&mut forced, &mut sink).unwrap(), 3);

        let video_frames = sink.frames_for(demuxer.video_es_id());
        assert_eq!(video_frames.len(), 1);
        assert_eq!(video_frames[0].data, vec![0x03]);
        assert_eq!(video_frames[0].pts, from_scale(180_000));
    }

    #[test]
    fn test_control_position_seek_and_queries() {
        let mut data = Vec::new();
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 0, 0x00, &[0x10; 16]));
        data.extend_from_slice(&make_pva_packet(PVA_STREAM_VIDEO, 1, 0x00, &[0x20; 16]));

        let mut stream = BufferedPvaStream::new(Cursor::new(data));
        let mut sink = PvaEventSink::new();
        let mut demuxer = PvaDemuxer::open(&mut stream, &mut sink, false).unwrap();

        assert_eq!(
            demuxer.control(&mut stream, PvaControl::CanSeek).unwrap(),
            PvaControlResult::Bool(true)
        );
        assert_eq!(
            demuxer.control(&mut stream, PvaControl::GetPosition).unwrap(),
            PvaControlResult::Position(0.0)
        );
        assert_eq!(
            demuxer
                .control(&mut stream, PvaControl::SetPosition(0.25))
                .unwrap(),
            PvaControlResult::Ack
        );
        // Seek into middle of packet 0 resynchs to packet 1 at offset 24
        assert_eq!(stream.tell(), 24);
        assert!(demuxer.control(&mut stream, PvaControl::GetFps).is_err());
        demuxer.close();
    }
}
