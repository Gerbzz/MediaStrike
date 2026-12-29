//! Pure-Rust port of `videolan/vlc` `modules/demux/cdg.c` — CD+G (CD Graphics) demuxer.
//!
//! Upstream provenance:
//! - File: `modules/demux/cdg.c` (~172 LOC)
//! - Copyright (C) 2007 Laurent Aimar `<fenrir # via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later).

use crate::prelude::*;

/// Module metadata matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_DESCRIPTION: &str = "CDG demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 6;
pub const MODULE_SHORTCUTS: &[&str] = &["cdg", "subtitle"];

/// Size of a single raw CD+G packet in bytes (`CDG_FRAME_SIZE`).
pub const CDG_FRAME_SIZE: usize = 96;

/// Nominal CD+G packet rate in frames per second (`CDG_FRAME_RATE`).
pub const CDG_FRAME_RATE: u32 = 75;

/// Nominal frame duration in VLC ticks (`CDG_FRAME_DELTA = CLOCK_FREQ / CDG_FRAME_RATE`).
pub const CDG_FRAME_DELTA: VlcTick = CLOCK_FREQ / (CDG_FRAME_RATE as i64);

/// Nominal CD+G stream bitrate in bits per second (`8 * CDG_FRAME_SIZE * CDG_FRAME_RATE`).
pub const CDG_BITRATE: i64 = 8 * (CDG_FRAME_SIZE as i64) * (CDG_FRAME_RATE as i64);

/// Visible CD+G raster width in pixels (`300 - 2 * 6`).
pub const CDG_VIDEO_WIDTH: u32 = 300 - 2 * 6;

/// Visible CD+G raster height in pixels (`216 - 2 * 12`).
pub const CDG_VIDEO_HEIGHT: u32 = 216 - 2 * 12;

/// FourCC for raw CD+G video packets (`VLC_FOURCC('C', 'D', 'G', ' ')`).
pub const VLC_CODEC_CDG: VlcFourcc = VlcFourcc::from_bytes(*b"CDG ");

/// Demuxer return codes mirroring `VLC_DEMUXER_*` from `include/vlc_demux.h`.
pub const VLC_DEMUXER_EGENERIC: i32 = -1;
pub const VLC_DEMUXER_EOF: i32 = 0;
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Status returned by [`CdgDemuxer::demux`].
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream (`VLC_DEMUXER_EOF = 0`).
    Eof = VLC_DEMUXER_EOF,
    /// One packet demuxed and dispatched (`VLC_DEMUXER_SUCCESS = 1`).
    Success = VLC_DEMUXER_SUCCESS,
    /// Generic error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = VLC_DEMUXER_EGENERIC,
}

/// Elementary stream format descriptor initialized in `Open()`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct CdgEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
    pub width: u32,
    pub height: u32,
    pub visible_width: u32,
    pub visible_height: u32,
}

impl Default for CdgEsFormat {
    fn default() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_CDG,
            id: 0,
            width: CDG_VIDEO_WIDTH,
            height: CDG_VIDEO_HEIGHT,
            visible_width: CDG_VIDEO_WIDTH,
            visible_height: CDG_VIDEO_HEIGHT,
        }
    }
}

/// Timestamp tracker mirroring VLC's `date_t` (`include/vlc_tick.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CdgDate {
    pub date: VlcTick,
    pub divider_num: u32,
    pub divider_den: u32,
    pub remainder: u32,
}

impl Default for CdgDate {
    fn default() -> Self {
        Self::init(CDG_FRAME_RATE, 1)
    }
}

impl CdgDate {
    /// Mirrors `date_Init(date, num, den)`.
    pub const fn init(num: u32, den: u32) -> Self {
        Self {
            date: VLC_TICK_INVALID,
            divider_num: num,
            divider_den: den,
            remainder: 0,
        }
    }

    /// Mirrors `date_Set(date, value)`.
    pub fn set(&mut self, value: VlcTick) {
        self.date = value;
        self.remainder = 0;
    }

    /// Mirrors `date_Get(date)`.
    pub const fn get(&self) -> VlcTick {
        self.date
    }
}

/// Byte stream abstraction mirroring the `stream_t` operations used by `cdg.c`.
pub trait CdgStream {
    /// Returns the current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Returns the total byte length of the stream if known (`stream_Size`).
    fn size(&self) -> Option<u64>;

    /// Returns whether the stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;

    /// Seeks to `offset` bytes from the start of the stream (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;

    /// Reads up to `size` bytes as a block, returning `None` at EOF (`vlc_stream_Block`).
    fn read_block(&mut self, size: usize) -> Option<Vec<u8>>;
}

/// In-memory [`CdgStream`] implementation backed by a byte buffer.
#[derive(Debug, Clone)]
pub struct MemoryCdgStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
}

impl MemoryCdgStream {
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

    pub fn position(&self) -> usize {
        self.pos
    }
}

impl CdgStream for MemoryCdgStream {
    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn seek(&mut self, offset: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(offset)
            .map_err(|_| VlcError::InvalidArg("seek offset overflows usize".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Io("seek beyond end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn read_block(&mut self, size: usize) -> Option<Vec<u8>> {
        if size == 0 || self.pos >= self.data.len() {
            return None;
        }
        let available = self.data.len() - self.pos;
        let to_read = available.min(size);
        let slice = &self.data[self.pos..self.pos + to_read];
        self.pos += to_read;
        Some(slice.to_vec())
    }
}

/// Elementary stream output sink mirroring `es_out_Add`, `es_out_SetPCR`, and `es_out_Send`.
pub trait CdgEsOut {
    /// Registers an elementary stream and returns its opaque handle ID (`es_out_Add`).
    fn add(&mut self, fmt: &CdgEsFormat) -> Option<usize>;

    /// Updates the program clock reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Sends a demuxed packet for `es_id` (`es_out_Send`).
    fn send(&mut self, es_id: usize, frame: VlcFrame);
}

/// Recording [`CdgEsOut`] sink useful for downstream pipelines and deterministic tests.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub formats: Vec<CdgEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub packets: Vec<(usize, VlcFrame)>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl CdgEsOut for RecordingEsOut {
    fn add(&mut self, fmt: &CdgEsFormat) -> Option<usize> {
        let id = self.formats.len();
        self.formats.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: usize, frame: VlcFrame) {
        self.packets.push((es_id, frame));
    }
}

/// Demuxer control queries routed through `Control()` / `demux_vaControlHelper()`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum CdgControlQuery {
    CanSeek,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition(f64),
    SetTime(VlcTick),
    GetFps,
    Unsupported(u32),
}

/// Reply returned by [`CdgDemuxer::control`].
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum CdgControlReply {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Mirrors `demux_IsPathExtension(p_demux, extension)` from `include/vlc_demux.h`.
pub fn demux_is_path_extension(path_or_location: Option<&str>, extension: &str) -> bool {
    let Some(name) = path_or_location else {
        return false;
    };
    let Some(dot_idx) = name.rfind('.') else {
        return false;
    };
    name[dot_idx..].eq_ignore_ascii_case(extension)
}

/// Mirrors `demux_IsForced(p_demux, name)` from `include/vlc_demux.h`.
pub fn demux_is_forced(demux_name: Option<&str>, expected: &str) -> bool {
    demux_name.is_some_and(|name| name == expected)
}

/// Converts a sample count at `rate` into VLC ticks (`vlc_tick_from_samples`).
#[inline]
const fn vlc_tick_from_samples(samples: i128, rate: i128) -> VlcTick {
    if rate <= 0 {
        return 0;
    }
    ((samples * (CLOCK_FREQ as i128)) / rate) as VlcTick
}

/// Converts VLC ticks into sample count at `rate` (`samples_from_vlc_tick`).
#[inline]
const fn samples_from_vlc_tick(tick: VlcTick, rate: i128) -> i128 {
    ((tick as i128) * rate) / (CLOCK_FREQ as i128)
}

/// Pure-Rust state of `demux_sys_t` and `demux_t` callbacks from `modules/demux/cdg.c`.
#[derive(Debug, Clone)]
pub struct CdgDemuxer {
    fmt: CdgEsFormat,
    es_id: usize,
    pts: CdgDate,
}

impl CdgDemuxer {
    /// Checks whether the input path/location or forced demuxer name selects CD+G.
    pub fn is_cdg_source(path_or_location: Option<&str>, forced_demux: Option<&str>) -> bool {
        demux_is_path_extension(path_or_location, ".cdg")
            || demux_is_forced(forced_demux, "cdg")
    }

    /// Mirrors `Open(vlc_object_t *p_this)` in `modules/demux/cdg.c`.
    pub fn open<E: CdgEsOut>(
        path_or_location: Option<&str>,
        forced_demux: Option<&str>,
        es_out: &mut E,
    ) -> VlcResult<Self> {
        if !Self::is_cdg_source(path_or_location, forced_demux) {
            return Err(VlcError::Generic("not a CDG source".into()));
        }

        let fmt = CdgEsFormat::default();
        let es_id = es_out.add(&fmt).ok_or(VlcError::NoMem)?;

        let mut pts = CdgDate::init(CDG_FRAME_RATE, 1);
        pts.set(VLC_TICK_0);

        Ok(Self { fmt, es_id, pts })
    }

    /// Converts a byte stream offset to a relative CD+G timestamp (`PosToDate`).
    pub const fn pos_to_date(offset: u64) -> VlcTick {
        ((offset / (CDG_FRAME_SIZE as u64)) as i64).saturating_mul(CDG_FRAME_DELTA)
    }

    /// Returns the elementary stream format descriptor.
    pub const fn fmt(&self) -> &CdgEsFormat {
        &self.fmt
    }

    /// Returns the registered elementary stream ID.
    pub const fn es_id(&self) -> usize {
        self.es_id
    }

    /// Returns the current internal PTS tracker value.
    pub const fn current_pts(&self) -> VlcTick {
        self.pts.get()
    }

    /// Mirrors `Demux(demux_t *p_demux)` in `modules/demux/cdg.c`.
    pub fn demux<S: CdgStream, E: CdgEsOut>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> DemuxStatus {
        let Some(data) = stream.read_block(CDG_FRAME_SIZE) else {
            return DemuxStatus::Eof;
        };

        let i_date = Self::pos_to_date(stream.tell());
        let mut frame = VlcFrame::new(data);

        if i_date >= self.pts.get() + CDG_FRAME_DELTA {
            frame.dts = VLC_TICK_0 + i_date;
            frame.pts = VLC_TICK_0 + i_date;
            self.pts.set(VLC_TICK_0 + i_date);
        } else {
            frame.dts = VLC_TICK_0 + i_date;
            frame.pts = self.pts.get();
        }

        es_out.set_pcr(frame.pts);
        es_out.send(self.es_id, frame);
        DemuxStatus::Success
    }

    /// Mirrors `Control(demux_t *p_demux, int i_query, va_list args)` and the
    /// `demux_vaControlHelper(s, 0, -1, 8*CDG_FRAME_SIZE*CDG_FRAME_RATE, CDG_FRAME_SIZE, ...)`
    /// call in `modules/demux/cdg.c`.
    pub fn control<S: CdgStream>(
        &mut self,
        stream: &mut S,
        query: CdgControlQuery,
    ) -> VlcResult<CdgControlReply> {
        let old_offset = stream.tell();
        let end = stream.size().unwrap_or(0);
        let tell = old_offset;
        let bitrate = CDG_BITRATE as i128;
        let align = CDG_FRAME_SIZE as i128;

        let reply = match query {
            CdgControlQuery::CanSeek => {
                let can = if CDG_BITRATE <= 0 && end == 0 {
                    false
                } else {
                    stream.can_seek()
                };
                CdgControlReply::Bool(can)
            }
            CdgControlQuery::GetLength => {
                if CDG_BITRATE > 0 && end > 0 {
                    let len = vlc_tick_from_samples((end as i128) * 8, bitrate);
                    CdgControlReply::Tick(len)
                } else {
                    return Err(VlcError::Generic("unknown CDG stream length".into()));
                }
            }
            CdgControlQuery::GetTime => {
                if CDG_BITRATE > 0 {
                    let time = vlc_tick_from_samples((tell as i128) * 8, bitrate);
                    CdgControlReply::Tick(time)
                } else {
                    return Err(VlcError::Generic("invalid CDG bitrate".into()));
                }
            }
            CdgControlQuery::GetPosition => {
                if end > 0 {
                    CdgControlReply::Position((tell as f64) / (end as f64))
                } else {
                    return Err(VlcError::Generic("unknown CDG stream length".into()));
                }
            }
            CdgControlQuery::SetPosition(f) => {
                if end > 0 && (0.0..=1.0).contains(&f) {
                    let block = ((f * (end as f64)) / (CDG_FRAME_SIZE as f64)) as u64;
                    stream.seek(block.saturating_mul(CDG_FRAME_SIZE as u64))?;
                    CdgControlReply::Ack
                } else {
                    return Err(VlcError::Generic("invalid CDG seek position".into()));
                }
            }
            CdgControlQuery::SetTime(time) => {
                if CDG_BITRATE > 0 && time >= 0 {
                    let samples = samples_from_vlc_tick(time, bitrate);
                    let block = (samples / (8 * align)) as u64;
                    stream.seek(block.saturating_mul(CDG_FRAME_SIZE as u64))?;
                    CdgControlReply::Ack
                } else {
                    return Err(VlcError::Generic("invalid CDG seek time".into()));
                }
            }
            CdgControlQuery::GetFps | CdgControlQuery::Unsupported(_) => {
                return Err(VlcError::Unsupported("unsupported CDG control query".into()));
            }
        };

        if matches!(
            query,
            CdgControlQuery::SetPosition(_) | CdgControlQuery::SetTime(_)
        ) {
            let new_offset = stream.tell();
            self.pts.set(Self::pos_to_date(new_offset));
            if old_offset > new_offset {
                stream.seek(0)?;
            } else {
                stream.seek(old_offset)?;
            }
        }

        Ok(reply)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_open_match_upstream() {
        assert_eq!(CDG_FRAME_SIZE, 96);
        assert_eq!(CDG_FRAME_RATE, 75);
        assert_eq!(CDG_FRAME_DELTA, 13_333);
        assert_eq!(CDG_BITRATE, 57_600);
        assert_eq!(CDG_VIDEO_WIDTH, 288);
        assert_eq!(CDG_VIDEO_HEIGHT, 192);
        assert_eq!(VLC_CODEC_CDG, VlcFourcc::from_bytes(*b"CDG "));

        let mut out = RecordingEsOut::new();
        assert!(CdgDemuxer::open(Some("song.mp3"), None, &mut out).is_err());
        assert!(CdgDemuxer::open(Some("track.CDG"), None, &mut out).is_ok());

        let demuxer = CdgDemuxer::open(None, Some("cdg"), &mut out).expect("forced cdg");
        assert_eq!(demuxer.fmt().category, EsCategory::Video);
        assert_eq!(demuxer.fmt().codec, VLC_CODEC_CDG);
        assert_eq!(demuxer.fmt().width, 288);
        assert_eq!(demuxer.fmt().height, 192);
        assert_eq!(demuxer.fmt().visible_width, 288);
        assert_eq!(demuxer.fmt().visible_height, 192);
        assert_eq!(demuxer.current_pts(), VLC_TICK_0);
    }

    #[test]
    fn demux_emits_packets_with_expected_dts_pts_and_eof() {
        let mut raw = vec![0u8; CDG_FRAME_SIZE * 3];
        raw[0] = 0x09;
        raw[CDG_FRAME_SIZE] = 0x0A;
        raw[CDG_FRAME_SIZE * 2] = 0x0B;

        let mut stream = MemoryCdgStream::new(raw);
        let mut out = RecordingEsOut::new();
        let mut demuxer = CdgDemuxer::open(Some("karaoke.cdg"), None, &mut out).unwrap();

        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Eof);

        assert_eq!(out.packets.len(), 3);
        assert_eq!(out.pcrs.len(), 3);

        // Frame 0: tell=96 => i_date=13_333 < VLC_TICK_0 + 13_333 (=13_334)
        assert_eq!(out.packets[0].1.data.len(), CDG_FRAME_SIZE);
        assert_eq!(out.packets[0].1.data[0], 0x09);
        assert_eq!(out.packets[0].1.dts, VLC_TICK_0 + CDG_FRAME_DELTA);
        assert_eq!(out.packets[0].1.pts, VLC_TICK_0);

        // Frame 1: tell=192 => i_date=26_666 >= VLC_TICK_0 + 13_333
        assert_eq!(out.packets[1].1.dts, VLC_TICK_0 + 2 * CDG_FRAME_DELTA);
        assert_eq!(out.packets[1].1.pts, VLC_TICK_0 + 2 * CDG_FRAME_DELTA);

        // Frame 2: tell=288 => i_date=39_999 >= (VLC_TICK_0 + 2*13_333) + 13_333?
        // 39_999 < 40_000, so pts stays at previous date_Get = VLC_TICK_0 + 2 * CDG_FRAME_DELTA
        assert_eq!(out.packets[2].1.dts, VLC_TICK_0 + 3 * CDG_FRAME_DELTA);
        assert_eq!(out.packets[2].1.pts, VLC_TICK_0 + 2 * CDG_FRAME_DELTA);
        assert_eq!(out.pcrs[2], out.packets[2].1.pts);
    }

    #[test]
    fn control_queries_and_seek_replay_behavior() {
        // 75 frames = exactly 1 second of CD+G at 75 fps.
        let raw = vec![0x55u8; CDG_FRAME_SIZE * 75];
        let mut stream = MemoryCdgStream::new(raw);
        let mut out = RecordingEsOut::new();
        let mut demuxer = CdgDemuxer::open(Some("test.cdg"), None, &mut out).unwrap();

        assert_eq!(
            demuxer.control(&mut stream, CdgControlQuery::CanSeek).unwrap(),
            CdgControlReply::Bool(true)
        );
        assert_eq!(
            demuxer.control(&mut stream, CdgControlQuery::GetLength).unwrap(),
            CdgControlReply::Tick(CLOCK_FREQ)
        );

        // Advance 30 frames (2880 bytes).
        for _ in 0..30 {
            assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        }
        assert_eq!(stream.tell(), (CDG_FRAME_SIZE * 30) as u64);

        // Forward seek via SetPosition(0.5): 0.5 * 7200 / 96 = 37.5 -> block 37.
        // Updates pts to target date while preserving old_offset (2880).
        demuxer
            .control(&mut stream, CdgControlQuery::SetPosition(0.5))
            .unwrap();
        assert_eq!(stream.tell(), (CDG_FRAME_SIZE * 30) as u64);
        assert_eq!(demuxer.current_pts(), 37 * CDG_FRAME_DELTA);

        // Backward seek via SetTime(200 ms): 200_000 * 57_600 / 1_000_000 / 768 = 15 blocks.
        // Updates pts to target date and rewinds stream to offset 0.
        demuxer
            .control(&mut stream, CdgControlQuery::SetTime(vlc_tick_from_ms(200)))
            .unwrap();
        assert_eq!(stream.tell(), 0);
        assert_eq!(demuxer.current_pts(), 15 * CDG_FRAME_DELTA);

        assert!(demuxer.control(&mut stream, CdgControlQuery::GetFps).is_err());
    }
}
