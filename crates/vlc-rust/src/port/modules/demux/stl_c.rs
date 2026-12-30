//! Pure-Rust port of `videolan/vlc` `modules/demux/stl.c` — EBU STL subtitles demuxer.
//!
//! Upstream provenance:
//! - File: `modules/demux/stl.c` (~342 LOC)
//! - Copyright (C) 2010 Laurent Aimar `<fenrir _AT_ videolan _DOT_ org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module metadata matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_DESCRIPTION: &str = "EBU STL subtitles parser";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 4;
pub const MODULE_SHORTCUTS: &[&str] = &["stl", "subtitle"];

/// Size of the EBU STL General Subtitle Information (GSI) header block in bytes.
pub const STL_HEADER_SIZE: usize = 1024;

/// Size of each Text and Timing Information (TTI) block in bytes.
pub const STL_TTI_SIZE: usize = 128;

/// Size of the TTI fixed metadata header in bytes.
pub const STL_TTI_HEADER_SIZE: usize = 16;

/// Size of the TTI text payload in bytes.
pub const STL_TTI_TEXT_SIZE: usize = 112;

/// Minimum bytes peeked during `Open` to check the STL format identifier.
pub const STL_PEEK_SIZE: usize = 11;

/// Magic signature for 25 fps EBU STL files (`&header[3..11]`).
pub const STL25_MAGIC: &[u8; 8] = b"STL25.01";

/// Magic signature for 30 fps EBU STL files (`&header[3..11]`).
pub const STL30_MAGIC: &[u8; 8] = b"STL30.01";

/// Step duration per `Demux` call when not running in slave mode (`VLC_TICK_FROM_MS(125)`).
pub const STL_DEMUX_STEP_TICK: VlcTick = vlc_tick_from_ms(125);

/// FourCC for EBU STL subtitles (`VLC_FOURCC('S', 'T', 'L', ' ')`).
pub const VLC_CODEC_EBU_STL: VlcFourcc = VlcFourcc::from_bytes(*b"STL ");

/// Demuxer return codes mirroring `VLC_DEMUXER_*` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Extension block numbers (EBN) in TTI blocks (`tti[3]`).
pub const STL_EBN_USER_DATA_START: u8 = 0xf0;
pub const STL_EBN_USER_DATA_END: u8 = 0xfd;
pub const STL_EBN_RESERVED: u8 = 0xfe;
pub const STL_EBN_LAST: u8 = 0xff;

/// Status returned by [`StlDemuxer::demux`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// One step demuxed (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Generic error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = VLC_DEMUXER_EGENERIC,
}

/// Indexed subtitle entry built during `Open` (`stl_entry_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StlEntry {
    pub start: VlcTick,
    pub stop: VlcTick,
    pub blocknumber: usize,
    pub count: usize,
}

/// Elementary stream format descriptor initialized in `Open` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct StlEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub extra: Vec<u8>,
}

impl StlEsFormat {
    /// Creates an EBU STL `SPU_ES` format containing the 1024-byte GSI header as extradata.
    pub fn new(header: Vec<u8>) -> Self {
        Self {
            category: EsCategory::Spu,
            codec: VLC_CODEC_EBU_STL,
            id: 0,
            extra: header,
        }
    }
}

/// Control queries handled by `Control()` (`DEMUX_*`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum StlControlQuery {
    CanSeek,
    GetLength,
    GetTime,
    SetNextDemuxTime(VlcTick),
    SetTime(VlcTick),
    SetPosition(f64),
    GetPosition,
    CanPause,
    SetPauseState(bool),
    CanControlPace,
    GetPtsDelay,
}

/// Result returned by [`StlDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum StlControlResult {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Byte stream abstraction mirroring the `stream_t` operations used by `stl.c`.
pub trait StlStream {
    /// Peeks `len` bytes at the current position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;
    /// Reads into `buf`, returning the number of bytes read (`vlc_stream_Read`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    /// Skips `len` bytes forward, returning the number of bytes skipped (`vlc_stream_Read(s, NULL, len)`).
    fn skip(&mut self, len: usize) -> VlcResult<usize>;
    /// Reads a block of `len` bytes as a `VlcFrame` (`vlc_stream_Block`).
    fn read_block(&mut self, len: usize) -> VlcResult<VlcFrame>;
    /// Returns the current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64;
    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;
    /// Whether the underlying stream supports seeking (`DEMUX_CAN_SEEK`).
    fn can_seek(&self) -> bool;
    /// Whether the underlying stream supports pausing (`DEMUX_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        self.can_seek()
    }
    /// Whether the underlying stream can control pace (`DEMUX_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        true
    }
    /// Stream PTS delay (`DEMUX_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        0
    }
}

/// Elementary stream output abstraction mirroring `es_out_*` and `"spu-delay"`.
pub trait StlEsOut {
    type EsId: Copy;

    /// Registers the SPU elementary stream (`es_out_Add`).
    fn add_es(&mut self, fmt: StlEsFormat) -> Option<Self::EsId>;
    /// Reports the Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
    /// Sends one demuxed TTI block frame (`es_out_Send`).
    fn send(&mut self, es: Self::EsId, frame: VlcFrame);
    /// Returns the current `"spu-delay"` integer variable on the parent object (`var_GetInteger`).
    fn spu_delay(&self) -> VlcTick {
        0
    }
}

/// In-memory [`StlStream`] implementation suitable for standalone use and tests.
#[derive(Debug, Clone)]
pub struct MemoryStlStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
}

impl MemoryStlStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
        }
    }

    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }
}

impl StlStream for MemoryStlStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = buf.len().min(avail);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = len.min(avail);
        self.pos += n;
        Ok(n)
    }

    fn read_block(&mut self, len: usize) -> VlcResult<VlcFrame> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = len.min(avail);
        let bytes = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        Ok(VlcFrame::new(bytes))
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Generic("stream is not seekable".into()));
        }
        let target = usize::try_from(pos).map_err(|_| VlcError::InvalidArg("seek overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }
}

/// Recording [`StlEsOut`] implementation capturing PCR updates and demuxed SPU frames.
#[derive(Debug, Default, Clone)]
pub struct RecordingStlEsOut {
    pub formats: Vec<StlEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(usize, VlcFrame)>,
    pub spu_delay_ticks: VlcTick,
}

impl StlEsOut for RecordingStlEsOut {
    type EsId = usize;

    fn add_es(&mut self, fmt: StlEsFormat) -> Option<Self::EsId> {
        let id = self.formats.len();
        self.formats.push(fmt);
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es: Self::EsId, frame: VlcFrame) {
        self.frames.push((es, frame));
    }

    fn spu_delay(&self) -> VlcTick {
        self.spu_delay_ticks
    }
}

/// Parses an ASCII base-10 integer slice mirroring `ParseInteger` (`strtol(..., 10)`).
///
/// Upstream asserts `size < 16`; slices of up to 15 bytes are parsed identically to `strtol`.
pub fn parse_integer(data: &[u8]) -> usize {
    debug_assert!(data.len() < 16);
    let max_len = data.len().min(15);
    let s = &data[..max_len];

    let mut idx = 0;
    while idx < s.len() && s[idx].is_ascii_whitespace() {
        idx += 1;
    }

    let mut neg = false;
    if idx < s.len() {
        if s[idx] == b'-' {
            neg = true;
            idx += 1;
        } else if s[idx] == b'+' {
            idx += 1;
        }
    }

    let mut val: i64 = 0;
    let mut has_digit = false;
    while idx < s.len() && s[idx].is_ascii_digit() {
        has_digit = true;
        val = val.saturating_mul(10).saturating_add((s[idx] - b'0') as i64);
        idx += 1;
    }

    if !has_digit {
        return 0;
    }
    if neg {
        (-val) as usize
    } else {
        val as usize
    }
}

/// Converts a 4-byte binary SMPTE-like STL timecode `[HH, MM, SS, FF]` into `VlcTick`.
///
/// Mirrors `ParseTimeCode`: `CLOCK_FREQ * (data[0]*3600 + data[1]*60 + data[2] + data[3]/fps)`.
pub fn parse_time_code(data: &[u8], fps: f64) -> VlcTick {
    if data.len() < 4 || fps <= 0.0 {
        return 0;
    }
    let whole_sec = (data[0] as i64) * 3600 + (data[1] as i64) * 60 + (data[2] as i64);
    let seconds = (whole_sec as f64) + (data[3] as f64) / fps;
    ((CLOCK_FREQ as f64) * seconds) as VlcTick
}

/// Converts an 8-byte ASCII text timecode `HHMMSSFF` into `VlcTick`.
///
/// Mirrors `ParseTextTimeCode`.
pub fn parse_text_time_code(data: &[u8], fps: f64) -> VlcTick {
    if data.len() < 8 {
        return 0;
    }
    let mut tmp = [0u8; 4];
    for (i, slot) in tmp.iter_mut().enumerate() {
        *slot = parse_integer(&data[2 * i..2 * i + 2]) as u8;
    }
    parse_time_code(&tmp, fps)
}

/// EBU STL demuxer state mirroring `demux_sys_t`.
#[derive(Debug, Clone)]
pub struct StlDemuxer<EsId: Copy> {
    pub index: Vec<StlEntry>,
    pub es: EsId,
    pub current: usize,
    pub next_date: VlcTick,
    pub b_slave: bool,
    pub b_first_time: bool,
    pub cct: usize,
    pub fps: f64,
    pub program_start: VlcTick,
    pub paused: bool,
}

impl<EsId: Copy> StlDemuxer<EsId> {
    /// Opens and indexes an EBU STL stream (`Open`).
    pub fn open<S, O>(stream: &mut S, out: &mut O) -> VlcResult<Self>
    where
        S: StlStream,
        O: StlEsOut<EsId = EsId>,
    {
        let peek = stream.peek(STL_PEEK_SIZE)?;
        if peek.len() != STL_PEEK_SIZE {
            return Err(VlcError::Generic("short peek for EBU STL header".into()));
        }

        let is_stl_25 = &peek[3..11] == STL25_MAGIC;
        let is_stl_30 = &peek[3..11] == STL30_MAGIC;
        if !is_stl_25 && !is_stl_30 {
            return Err(VlcError::Generic("not an EBU STL file".into()));
        }
        let fps = if is_stl_25 { 25.0 } else { 30.0 };

        let mut header = [0u8; STL_HEADER_SIZE];
        if stream.read(&mut header)? != STL_HEADER_SIZE {
            return Err(VlcError::Generic("Incomplete EBU STL header".into()));
        }

        let cct = parse_integer(&header[12..14]);
        let program_start = parse_text_time_code(&header[256..264], fps);
        let tti_count = parse_integer(&header[238..243]);
        if tti_count == 0 {
            return Err(VlcError::Generic("EBU STL file has zero TTI blocks".into()));
        }

        let mut index = Vec::with_capacity(tti_count);
        let mut comment = false;
        let mut current_entry = StlEntry::default();

        for i in 0..tti_count {
            let mut tti = [0u8; STL_TTI_HEADER_SIZE];
            if stream.read(&mut tti)? != STL_TTI_HEADER_SIZE
                || stream.skip(STL_TTI_TEXT_SIZE)? != STL_TTI_TEXT_SIZE
            {
                break;
            }

            let ebn = tti[3];
            if (STL_EBN_USER_DATA_START..=STL_EBN_USER_DATA_END).contains(&ebn)
                || ebn == STL_EBN_RESERVED
            {
                continue;
            }

            if current_entry.count == 0 {
                comment = tti[15] != 0;
                current_entry.start = parse_time_code(&tti[5..9], fps) - program_start;
                current_entry.stop = parse_time_code(&tti[9..13], fps) - program_start;
                current_entry.blocknumber = i;
            }
            current_entry.count += 1;

            if ebn == STL_EBN_LAST && !comment {
                index.push(current_entry);
            }
            if ebn == STL_EBN_LAST {
                current_entry = StlEntry::default();
            }
        }

        if index.is_empty() {
            return Err(VlcError::Generic("no valid EBU STL subtitle entries".into()));
        }

        let first_pos = (STL_HEADER_SIZE as u64)
            + (STL_TTI_SIZE as u64) * (index[0].blocknumber as u64);
        stream.seek(first_pos)?;

        let fmt = StlEsFormat::new(header.to_vec());
        let es = out
            .add_es(fmt)
            .ok_or_else(|| VlcError::Generic("es_out_Add failed for EBU STL".into()))?;

        Ok(Self {
            index,
            es,
            current: 0,
            next_date: 0,
            b_slave: false,
            b_first_time: true,
            cct,
            fps,
            program_start,
            paused: false,
        })
    }

    /// Demuxes pending subtitle blocks up to the current barrier (`Demux`).
    pub fn demux<S, O>(&mut self, stream: &mut S, out: &mut O) -> DemuxStatus
    where
        S: StlStream,
        O: StlEsOut<EsId = EsId>,
    {
        let mut barrier = self.next_date - out.spu_delay();
        if barrier < 0 {
            barrier = self.next_date;
        }

        while self.current < self.index.len() && self.index[self.current].start <= barrier {
            let entry = self.index[self.current];

            if !self.b_slave && self.b_first_time {
                out.set_pcr(VLC_TICK_0 + barrier);
                self.b_first_time = false;
            }

            let pos = (STL_HEADER_SIZE as u64)
                + (STL_TTI_SIZE as u64) * (entry.blocknumber as u64);
            if pos != stream.tell() && stream.seek(pos).is_err() {
                return DemuxStatus::Eof;
            }

            match stream.read_block(STL_TTI_SIZE) {
                Ok(mut block) if block.data.len() == STL_TTI_SIZE => {
                    block.dts = VLC_TICK_0 + entry.start;
                    block.pts = VLC_TICK_0 + entry.start;
                    if entry.stop > entry.start {
                        block.length = entry.stop - entry.start;
                    }
                    out.send(self.es, block);
                }
                _ => return DemuxStatus::Eof,
            }

            self.current += 1;
        }

        if !self.b_slave {
            out.set_pcr(VLC_TICK_0 + barrier);
            self.next_date += STL_DEMUX_STEP_TICK;
        }

        if self.current < self.index.len() {
            DemuxStatus::Success
        } else {
            DemuxStatus::Eof
        }
    }

    /// Handles demuxer control queries (`Control`).
    pub fn control<S, O>(
        &mut self,
        stream: &mut S,
        out: &O,
        query: StlControlQuery,
    ) -> VlcResult<StlControlResult>
    where
        S: StlStream,
        O: StlEsOut<EsId = EsId>,
    {
        match query {
            StlControlQuery::CanSeek => Ok(StlControlResult::Bool(stream.can_seek())),
            StlControlQuery::GetLength => {
                let len = self.index.last().map(|e| e.stop).unwrap_or(0);
                Ok(StlControlResult::Tick(len))
            }
            StlControlQuery::GetTime => {
                let mut t = self.next_date - out.spu_delay();
                if t < 0 {
                    t = self.next_date;
                }
                Ok(StlControlResult::Tick(t))
            }
            StlControlQuery::SetNextDemuxTime(t) => {
                self.b_slave = true;
                self.next_date = t;
                Ok(StlControlResult::Ack)
            }
            StlControlQuery::SetTime(t) => {
                for i in 0..self.index.len().saturating_sub(1) {
                    if self.index[i + 1].start >= t {
                        let pos = (STL_HEADER_SIZE as u64)
                            + (STL_TTI_SIZE as u64) * (self.index[i].blocknumber as u64);
                        if stream.seek(pos).is_ok() {
                            self.current = i;
                            self.next_date = t;
                            self.b_first_time = true;
                            return Ok(StlControlResult::Ack);
                        }
                    }
                }
                Err(VlcError::Generic("seek time out of STL range".into()))
            }
            StlControlQuery::SetPosition(f) => {
                if let Some(last) = self.index.last() {
                    if last.stop > 0 {
                        let target = (f * (last.stop as f64)) as VlcTick;
                        return self.control(stream, out, StlControlQuery::SetTime(target));
                    }
                }
                Err(VlcError::Generic("cannot set position on empty/zero-length STL".into()))
            }
            StlControlQuery::GetPosition => {
                let pos = if self.current >= self.index.len() {
                    1.0
                } else if let Some(last) = self.index.last() {
                    if last.stop > 0 {
                        let mut t = self.next_date - out.spu_delay();
                        if t < 0 {
                            t = self.next_date;
                        }
                        (t as f64) / (last.stop as f64)
                    } else {
                        0.0
                    }
                } else {
                    0.0
                };
                Ok(StlControlResult::Position(pos))
            }
            StlControlQuery::CanPause => Ok(StlControlResult::Bool(stream.can_pause())),
            StlControlQuery::SetPauseState(paused) => {
                self.paused = paused;
                Ok(StlControlResult::Ack)
            }
            StlControlQuery::CanControlPace => Ok(StlControlResult::Bool(stream.can_control_pace())),
            StlControlQuery::GetPtsDelay => Ok(StlControlResult::Tick(stream.pts_delay())),
        }
    }

    /// Releases resources mirroring `Close`.
    pub fn close(mut self) {
        self.index.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_gsi_header(magic: &[u8; 8], cct: &str, tti_count: usize, start_tc: &[u8; 8]) -> Vec<u8> {
        let mut header = vec![b' '; STL_HEADER_SIZE];
        header[..3].copy_from_slice(b"850");
        header[3..11].copy_from_slice(magic);
        let cct_bytes = cct.as_bytes();
        header[12..12 + cct_bytes.len().min(2)].copy_from_slice(&cct_bytes[..cct_bytes.len().min(2)]);
        let count_str = format!("{tti_count:05}");
        header[238..243].copy_from_slice(count_str.as_bytes());
        header[256..264].copy_from_slice(start_tc);
        header
    }

    fn make_tti_block(
        sn: u16,
        ebn: u8,
        tci: [u8; 4],
        tco: [u8; 4],
        comment: u8,
        text_byte: u8,
    ) -> Vec<u8> {
        let mut block = vec![text_byte; STL_TTI_SIZE];
        block[0] = 0; // SGN
        block[1..3].copy_from_slice(&sn.to_le_bytes());
        block[3] = ebn;
        block[4] = 0; // CS
        block[5..9].copy_from_slice(&tci);
        block[9..13].copy_from_slice(&tco);
        block[13] = 1; // VP
        block[14] = 1; // JC
        block[15] = comment; // CF
        block
    }

    #[test]
    fn parses_timecodes_and_integers() {
        assert_eq!(parse_integer(b" 42"), 42);
        assert_eq!(parse_integer(b"00017"), 17);
        assert_eq!(parse_integer(b"abc"), 0);

        // 01:02:03:10 at 25 fps => 3723.4 s
        let tc25 = parse_time_code(&[1, 2, 3, 10], 25.0);
        assert_eq!(tc25, 3_723_400_000);

        // "01000000" at 30 fps => 3600 s
        let start30 = parse_text_time_code(b"01000000", 30.0);
        assert_eq!(start30, 3_600 * CLOCK_FREQ);
    }

    #[test]
    fn open_filters_comments_and_extension_blocks() {
        // Program starts at 01:00:00:00, 5 TTI blocks:
        // 0: comment (skipped)
        // 1: user-data EBN 0xf0 (skipped)
        // 2: subtitle 1 part A (EBN 0x00, 01:00:01:00 -> 01:00:02:00)
        // 3: subtitle 1 part B (EBN 0xff)
        // 4: subtitle 2 (EBN 0xff, 01:00:03:00 -> 01:00:05:12 @ 25fps)
        let mut data = make_gsi_header(STL25_MAGIC, "00", 5, b"01000000");
        data.extend_from_slice(&make_tti_block(0, 0xff, [1, 0, 0, 0], [1, 0, 0, 10], 1, b'C'));
        data.extend_from_slice(&make_tti_block(1, 0xf0, [1, 0, 0, 0], [1, 0, 0, 10], 0, b'U'));
        data.extend_from_slice(&make_tti_block(2, 0x00, [1, 0, 1, 0], [1, 0, 2, 0], 0, b'A'));
        data.extend_from_slice(&make_tti_block(2, 0xff, [1, 0, 1, 0], [1, 0, 2, 0], 0, b'B'));
        data.extend_from_slice(&make_tti_block(3, 0xff, [1, 0, 3, 0], [1, 0, 5, 12], 0, b'D'));

        let mut stream = MemoryStlStream::new(data);
        let mut out = RecordingStlEsOut::default();
        let demuxer = StlDemuxer::open(&mut stream, &mut out).expect("valid STL");

        assert_eq!(demuxer.fps, 25.0);
        assert_eq!(demuxer.index.len(), 2);
        assert_eq!(demuxer.index[0].blocknumber, 2);
        assert_eq!(demuxer.index[0].count, 2);
        assert_eq!(demuxer.index[0].start, vlc_tick_from_sec(1));
        assert_eq!(demuxer.index[0].stop, vlc_tick_from_sec(2));

        assert_eq!(demuxer.index[1].blocknumber, 4);
        assert_eq!(demuxer.index[1].count, 1);
        assert_eq!(demuxer.index[1].start, vlc_tick_from_sec(3));
        assert_eq!(demuxer.index[1].stop, 5_480_000);

        assert_eq!(out.formats.len(), 1);
        assert_eq!(out.formats[0].codec, VLC_CODEC_EBU_STL);
        assert_eq!(out.formats[0].category, EsCategory::Spu);
        assert_eq!(out.formats[0].extra.len(), STL_HEADER_SIZE);
    }

    #[test]
    fn demux_and_control_seek_and_position() {
        let mut data = make_gsi_header(STL30_MAGIC, "01", 2, b"00000000");
        data.extend_from_slice(&make_tti_block(0, 0xff, [0, 0, 0, 0], [0, 0, 1, 0], 0, b'1'));
        data.extend_from_slice(&make_tti_block(1, 0xff, [0, 0, 2, 0], [0, 0, 4, 0], 0, b'2'));

        let mut stream = MemoryStlStream::new(data);
        let mut out = RecordingStlEsOut::default();
        let mut demuxer = StlDemuxer::open(&mut stream, &mut out).expect("open STL30");

        assert_eq!(
            demuxer.control(&mut stream, &out, StlControlQuery::GetLength),
            Ok(StlControlResult::Tick(vlc_tick_from_sec(4)))
        );

        // First demux emits entry 0 (start = 0 <= barrier 0) and sets PCR.
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(out.frames[0].1.length, vlc_tick_from_sec(1));
        assert_eq!(demuxer.next_date, STL_DEMUX_STEP_TICK);

        // Seek via SetPosition(0.5) => target = 2s, matches entry 1.start >= 2s for i=0.
        assert_eq!(
            demuxer.control(&mut stream, &out, StlControlQuery::SetPosition(0.5)),
            Ok(StlControlResult::Ack)
        );
        assert_eq!(demuxer.current, 0);

        // Slave mode advances barrier directly to 2s so both entry 0 and 1 are emitted to EOF.
        assert_eq!(
            demuxer.control(
                &mut stream,
                &out,
                StlControlQuery::SetNextDemuxTime(vlc_tick_from_sec(2))
            ),
            Ok(StlControlResult::Ack)
        );
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Eof);
        assert_eq!(out.frames.len(), 3);
        assert_eq!(
            demuxer.control(&mut stream, &out, StlControlQuery::GetPosition),
            Ok(StlControlResult::Position(1.0))
        );
    }

    #[test]
    fn open_rejects_invalid_magic_or_zero_tti() {
        let bad_magic = vec![0u8; STL_HEADER_SIZE];
        let mut s1 = MemoryStlStream::new(bad_magic);
        let mut o1 = RecordingStlEsOut::default();
        assert!(StlDemuxer::open(&mut s1, &mut o1).is_err());

        let zero_tti = make_gsi_header(STL25_MAGIC, "00", 0, b"00000000");
        let mut s2 = MemoryStlStream::new(zero_tti);
        let mut o2 = RecordingStlEsOut::default();
        assert!(StlDemuxer::open(&mut s2, &mut o2).is_err());
    }
}
