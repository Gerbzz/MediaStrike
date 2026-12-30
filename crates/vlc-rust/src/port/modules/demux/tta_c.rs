//! Pure-Rust port of `videolan/vlc` `modules/demux/tta.c` (The Lossless True Audio parser).
//!
//! Upstream provenance:
//! - Source: `modules/demux/tta.c` in `videolan/vlc`
//! - Copyright (C) 2006 VLC authors and VideoLAN (Derk-Jan Hartman)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), matching upstream VLC.

use crate::prelude::*;

/// Module short name from `vlc_module_begin()`.
pub const TTA_MODULE_SHORTNAME: &str = "TTA";
/// Module description from `vlc_module_begin()`.
pub const TTA_MODULE_DESCRIPTION: &str = "TTA demuxer";
/// Module capability from `vlc_module_begin()`.
pub const TTA_MODULE_CAPABILITY: &str = "demux";
/// Module capability priority score from `vlc_module_begin()`.
pub const TTA_MODULE_SCORE: i32 = 145;
/// Module shortcut from `vlc_module_begin()`.
pub const TTA_MODULE_SHORTCUT: &str = "tta";

/// Exact TTA frame duration in seconds (`256 / 245`), matching `#define TTA_FRAMETIME`.
pub const TTA_FRAMETIME: f64 = 1.04489795918367346939;

/// Four-byte TTA1 stream signature.
pub const TTA_MAGIC: &[u8; 4] = b"TTA1";

/// Fixed size in bytes of the TTA1 header preceding the seektable.
pub const TTA_HEADER_SIZE: usize = 22;

/// Fixed size in bytes of the trailing seektable CRC32.
pub const TTA_CRC_SIZE: usize = 4;

/// Maximum accepted sample rate (`1 << 20`), preventing `i_framelength` overflow.
pub const TTA_MAX_SAMPLE_RATE: u32 = 1 << 20;

/// FourCC for True Audio (`VLC_CODEC_TTA`).
pub const VLC_CODEC_TTA: VlcFourcc = VlcFourcc::from_bytes(*b"TTA1");

/// VLC demuxer return code on error (`VLC_DEMUXER_EGENERIC`).
pub const VLC_DEMUXER_ERROR: i32 = -1;
/// VLC demuxer return code on end-of-stream (`VLC_DEMUXER_EOF`).
pub const VLC_DEMUXER_EOF: i32 = 0;
/// VLC demuxer return code on success (`VLC_DEMUXER_SUCCESS`).
pub const VLC_DEMUXER_SUCCESS: i32 = 1;

/// Default input PTS delay (300 ms), matching `DEFAULT_PTS_DELAY` in `demux_vaControlHelper`.
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Elementary stream handle returned by `TtaEsOut::add`.
pub type EsOutId = usize;

/// Reads a 16-bit little-endian unsigned integer (`GetWLE`).
#[inline]
pub fn get_wle(bytes: &[u8]) -> u16 {
    u16::from_le_bytes([bytes[0], bytes[1]])
}

/// Reads a 32-bit little-endian unsigned integer (`GetDWLE`).
#[inline]
pub fn get_dwle(bytes: &[u8]) -> u32 {
    u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// Converts a floating-point second duration into `VlcTick`, matching VLC's `double`
/// `vlc_tick_from_sec(sec)` macro (`(vlc_tick_t)((sec) * CLOCK_FREQ)`).
#[inline]
pub fn tta_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * CLOCK_FREQ as f64) as VlcTick
}

/// Audio parameters extracted for `es_format_t::audio`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TtaAudioFormat {
    pub channels: u16,
    pub bits_per_sample: u16,
    pub rate: u32,
}

/// Elementary stream format passed to `es_out_Add` (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct TtaEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub audio: TtaAudioFormat,
    /// Full TTA header + seektable + seektable CRC32 (`fmt.p_extra` / `fmt.i_extra`).
    pub extra: Vec<u8>,
}

impl TtaEsFormat {
    /// Initializes an audio elementary stream format (`es_format_Init`).
    pub fn init_audio(codec: VlcFourcc) -> Self {
        Self {
            category: EsCategory::Audio,
            codec,
            audio: TtaAudioFormat::default(),
            extra: Vec::new(),
        }
    }
}

/// Parsed 22-byte TTA1 header and derived frame layout.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct TtaHeader {
    pub audio_format: u16,
    pub channels: u16,
    pub bits_per_sample: u16,
    pub sample_rate: u32,
    pub data_length: u32,
    pub header_crc: u32,
    pub frame_length: i32,
    pub total_frames: u32,
}

/// Parses and validates a 22-byte TTA1 header.
pub fn parse_tta_header(header: &[u8; TTA_HEADER_SIZE], force: bool) -> VlcResult<TtaHeader> {
    if &header[0..4] != TTA_MAGIC && !force {
        return Err(VlcError::Generic("not a TTA1 stream".into()));
    }

    let audio_format = get_wle(&header[4..6]);
    let channels = get_wle(&header[6..8]);
    let bits_per_sample = get_wle(&header[8..10]);
    let sample_rate = get_dwle(&header[10..14]);

    if sample_rate == 0 || sample_rate > TTA_MAX_SAMPLE_RATE {
        return Err(VlcError::Generic("wrong sample rate".into()));
    }

    let data_length = get_dwle(&header[14..18]);
    let header_crc = get_dwle(&header[18..22]);
    let frame_length = (TTA_FRAMETIME * sample_rate as f64) as i32;
    if frame_length <= 0 {
        return Err(VlcError::Generic("invalid TTA frame length".into()));
    }

    let frame_len_u32 = frame_length as u32;
    let total_frames =
        data_length / frame_len_u32 + u32::from(data_length % frame_len_u32 != 0);

    let max_seektable_entries =
        (i32::MAX as usize - TTA_HEADER_SIZE - TTA_CRC_SIZE) / std::mem::size_of::<u32>();
    if max_seektable_entries < total_frames as usize {
        return Err(VlcError::Generic("TTA seektable exceeds maximum size".into()));
    }

    Ok(TtaHeader {
        audio_format,
        channels,
        bits_per_sample,
        sample_rate,
        data_length,
        header_crc,
        frame_length,
        total_frames,
    })
}

/// Abstract input stream interface mirroring VLC's `stream_t` operations used by `tta.c`.
pub trait TtaStream {
    /// Peeks up to `buf.len()` bytes without advancing the stream position (`vlc_stream_Peek`).
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    /// Reads up to `buf.len()` bytes and advances the stream position (`vlc_stream_Read`).
    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize>;
    /// Reads a frame block of up to `size` bytes (`vlc_stream_Block`), returning `None` on EOF.
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>>;
    /// Returns the current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;
    /// Returns the total stream size in bytes if known (`stream_Size`).
    fn size(&self) -> Option<u64>;
    /// Seeks to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, offset: u64) -> VlcResult<()>;
    /// Reports whether the stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;
    /// Reports whether the stream supports pausing (`STREAM_CAN_PAUSE`).
    fn can_pause(&self) -> bool;
    /// Sets the stream pause state (`STREAM_SET_PAUSE_STATE`).
    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()>;
    /// Reports whether the stream supports pace control (`STREAM_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool;
    /// Returns the stream PTS delay (`STREAM_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick;
}

/// In-memory `TtaStream` implementation backed by a byte buffer.
#[derive(Debug, Clone)]
pub struct MemoryTtaStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    pausable: bool,
    pace_controlled: bool,
    paused: bool,
    pts_delay: VlcTick,
}

impl MemoryTtaStream {
    /// Creates a seekable in-memory TTA stream.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
            pausable: true,
            pace_controlled: true,
            paused: false,
            pts_delay: DEFAULT_PTS_DELAY,
        }
    }

    /// Configures stream capability flags.
    pub fn with_capabilities(
        mut self,
        seekable: bool,
        pausable: bool,
        pace_controlled: bool,
        pts_delay: VlcTick,
    ) -> Self {
        self.seekable = seekable;
        self.pausable = pausable;
        self.pace_controlled = pace_controlled;
        self.pts_delay = pts_delay;
        self
    }

    /// Returns whether the stream is currently paused.
    pub fn is_paused(&self) -> bool {
        self.paused
    }
}

impl TtaStream for MemoryTtaStream {
    fn peek(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let avail = self.data.len().saturating_sub(self.pos);
        let n = buf.len().min(avail);
        buf[..n].copy_from_slice(&self.data[self.pos..self.pos + n]);
        Ok(n)
    }

    fn read(&mut self, buf: &mut [u8]) -> VlcResult<usize> {
        let n = self.peek(buf)?;
        self.pos += n;
        Ok(n)
    }

    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        let avail = self.data.len().saturating_sub(self.pos);
        if avail == 0 {
            return Ok(None);
        }
        let n = size.min(avail);
        let bytes = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        Ok(Some(VlcFrame::new(bytes)))
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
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

    fn can_pause(&self) -> bool {
        self.pausable
    }

    fn set_pause_state(&mut self, paused: bool) -> VlcResult<()> {
        if !self.pausable {
            return Err(VlcError::Unsupported("stream cannot pause".into()));
        }
        self.paused = paused;
        Ok(())
    }

    fn can_control_pace(&self) -> bool {
        self.pace_controlled
    }

    fn pts_delay(&self) -> VlcTick {
        self.pts_delay
    }
}

/// Abstract elementary-stream output interface mirroring VLC's `es_out_t`.
pub trait TtaEsOut {
    /// Registers an elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: &TtaEsFormat) -> Option<EsOutId>;
    /// Updates the program clock reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);
    /// Sends a demuxed packet for the given elementary stream (`es_out_Send`).
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// In-memory `TtaEsOut` recorder collecting registered formats, PCRs, and demuxed frames.
#[derive(Debug, Default, Clone)]
pub struct RecordingEsOut {
    pub formats: Vec<TtaEsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl TtaEsOut for RecordingEsOut {
    fn add(&mut self, fmt: &TtaEsFormat) -> Option<EsOutId> {
        let id = self.formats.len();
        self.formats.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.frames.push((id, frame));
    }
}

/// Outcome of a single `Demux()` call.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxStatus {
    /// End of stream reached (`VLC_DEMUXER_EOF`).
    Eof,
    /// One frame demuxed and dispatched (`VLC_DEMUXER_SUCCESS`).
    Success,
}

impl DemuxStatus {
    /// Maps the status to VLC's integer demux return code (`0` or `1`).
    pub const fn as_vlc_code(self) -> i32 {
        match self {
            Self::Eof => VLC_DEMUXER_EOF,
            Self::Success => VLC_DEMUXER_SUCCESS,
        }
    }
}

/// Demux control queries handled by `Control()` (`DEMUX_*`).
#[derive(Debug)]
pub enum DemuxQuery<'a> {
    CanSeek(&'a mut bool),
    GetPosition(&'a mut f64),
    SetPosition(f64),
    GetLength(&'a mut VlcTick),
    GetTime(&'a mut VlcTick),
    CanPause(&'a mut bool),
    SetPauseState(bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
}

/// Internal TTA demuxer state mirroring `demux_sys_t`.
#[derive(Debug, Clone, PartialEq)]
pub struct TtaDemuxSys {
    pub es_id: Option<EsOutId>,
    pub total_frames: u32,
    pub current_frame: u32,
    pub seektable: Vec<u32>,
    pub data_length: u32,
    pub frame_length: i32,
    pub meta: Option<VlcMeta>,
    pub start: i64,
    pub header: TtaHeader,
}

/// Pure-Rust TTA demuxer (`Open`, `Demux`, `Control`, `Close`).
#[derive(Debug)]
pub struct TtaDemuxer<S, O> {
    stream: S,
    out: O,
    sys: TtaDemuxSys,
}

impl<S: TtaStream, O: TtaEsOut> TtaDemuxer<S, O> {
    /// Opens a TTA stream, validates the header and seektable, and registers the audio ES.
    ///
    /// Mirrors `Open()` in `modules/demux/tta.c`.
    pub fn open(mut stream: S, mut out: O, force: bool) -> VlcResult<Self> {
        let mut magic = [0u8; 4];
        if stream.peek(&mut magic)? < 4 {
            return Err(VlcError::Generic("unable to peek TTA signature".into()));
        }
        if &magic != TTA_MAGIC && !force {
            return Err(VlcError::Generic("stream does not start with TTA1".into()));
        }

        let mut header_bytes = [0u8; TTA_HEADER_SIZE];
        if stream.read(&mut header_bytes)? < TTA_HEADER_SIZE {
            return Err(VlcError::Generic("truncated TTA header".into()));
        }

        let parsed = parse_tta_header(&header_bytes, force)?;

        let mut fmt = TtaEsFormat::init_audio(VLC_CODEC_TTA);
        fmt.audio.channels = parsed.channels;
        fmt.audio.bits_per_sample = parsed.bits_per_sample;
        fmt.audio.rate = parsed.sample_rate;

        let seektable_size = (parsed.total_frames as usize) * std::mem::size_of::<u32>();
        let extra_len = TTA_HEADER_SIZE + seektable_size + TTA_CRC_SIZE;
        let mut full_header = vec![0u8; extra_len];
        full_header[..TTA_HEADER_SIZE].copy_from_slice(&header_bytes);

        let st_end = TTA_HEADER_SIZE + seektable_size;
        if stream.read(&mut full_header[TTA_HEADER_SIZE..st_end])? != seektable_size {
            return Err(VlcError::Generic("truncated TTA seektable".into()));
        }

        let mut seektable = Vec::with_capacity(parsed.total_frames as usize);
        for chunk in full_header[TTA_HEADER_SIZE..st_end].chunks_exact(4) {
            seektable.push(get_dwle(chunk));
        }

        if stream.read(&mut full_header[st_end..extra_len])? != TTA_CRC_SIZE {
            return Err(VlcError::Generic("truncated TTA seektable CRC".into()));
        }

        fmt.extra = full_header;
        let es_id = out
            .add(&fmt)
            .ok_or_else(|| VlcError::Generic("failed to register TTA ES".into()))?;

        let sys = TtaDemuxSys {
            es_id: Some(es_id),
            total_frames: parsed.total_frames,
            current_frame: 0,
            seektable,
            data_length: parsed.data_length,
            frame_length: parsed.frame_length,
            meta: None,
            start: extra_len as i64,
            header: parsed,
        };

        Ok(Self { stream, out, sys })
    }

    /// Demuxes the next TTA frame and pushes it to `TtaEsOut`.
    ///
    /// Mirrors `Demux()` in `modules/demux/tta.c`.
    pub fn demux(&mut self) -> VlcResult<DemuxStatus> {
        if self.sys.current_frame >= self.sys.total_frames {
            return Ok(DemuxStatus::Eof);
        }

        let frame_size = self.sys.seektable[self.sys.current_frame as usize] as usize;
        let Some(mut frame) = self.stream.read_block(frame_size)? else {
            return Ok(DemuxStatus::Eof);
        };

        let ts = VLC_TICK_0 + tta_tick_from_sec_f64(self.sys.current_frame as f64 * TTA_FRAMETIME);
        frame.dts = ts;
        frame.pts = ts;

        self.sys.current_frame += 1;

        self.out.set_pcr(frame.dts);
        if let Some(es_id) = self.sys.es_id {
            self.out.send(es_id, frame);
        }

        Ok(DemuxStatus::Success)
    }

    /// Handles a demux control query (`Control()` in `modules/demux/tta.c`).
    pub fn control(&mut self, query: DemuxQuery<'_>) -> VlcResult<()> {
        match query {
            DemuxQuery::CanSeek(out) => {
                *out = self.stream.can_seek();
                Ok(())
            }
            DemuxQuery::GetPosition(out) => {
                let size = self.stream.size().unwrap_or(0) as i64;
                let payload_len = size - self.sys.start;
                if payload_len > 0 {
                    let tell = self.stream.tell() as i64;
                    *out = (tell - self.sys.start) as f64 / payload_len as f64;
                } else {
                    *out = 0.0;
                }
                Ok(())
            }
            DemuxQuery::SetPosition(pos) => {
                let size = self.stream.size().unwrap_or(0) as i64;
                let target_payload = (pos * (size - self.sys.start) as f64) as i64;
                if target_payload > 0 {
                    let mut tmp: i64 = 0;
                    let mut i: u32 = 0;
                    while i < self.sys.total_frames
                        && tmp + (self.sys.seektable[i as usize] as i64) < target_payload
                    {
                        tmp += self.sys.seektable[i as usize] as i64;
                        i += 1;
                    }
                    let offset = tmp + self.sys.start;
                    if offset < 0 {
                        return Err(VlcError::Generic("invalid TTA seek offset".into()));
                    }
                    self.stream.seek(offset as u64)?;
                    self.sys.current_frame = i;
                    Ok(())
                } else {
                    Err(VlcError::Generic("non-positive seek position".into()))
                }
            }
            DemuxQuery::GetLength(out) => {
                *out = tta_tick_from_sec_f64(self.sys.total_frames as f64 * TTA_FRAMETIME);
                Ok(())
            }
            DemuxQuery::GetTime(out) => {
                *out = tta_tick_from_sec_f64(self.sys.current_frame as f64 * TTA_FRAMETIME);
                Ok(())
            }
            DemuxQuery::CanPause(out) => {
                *out = self.stream.can_pause();
                Ok(())
            }
            DemuxQuery::SetPauseState(paused) => self.stream.set_pause_state(paused),
            DemuxQuery::CanControlPace(out) => {
                *out = self.stream.can_control_pace();
                Ok(())
            }
            DemuxQuery::GetPtsDelay(out) => {
                *out = self.stream.pts_delay();
                Ok(())
            }
        }
    }

    /// Returns a shared reference to the demuxer state (`demux_sys_t`).
    pub fn sys(&self) -> &TtaDemuxSys {
        &self.sys
    }

    /// Returns a shared reference to the underlying stream.
    pub fn stream(&self) -> &S {
        &self.stream
    }

    /// Returns a shared reference to the elementary stream output.
    pub fn es_out(&self) -> &O {
        &self.out
    }

    /// Consumes the demuxer (mirroring `Close()`) and returns its inner parts.
    pub fn close(self) -> (S, O, TtaDemuxSys) {
        (self.stream, self.out, self.sys)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_synthetic_tta(
        sample_rate: u32,
        channels: u16,
        bits_per_sample: u16,
        data_length: u32,
        frame_payloads: &[&[u8]],
    ) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(TTA_MAGIC);
        buf.extend_from_slice(&1u16.to_le_bytes()); // audio format = 1 (PCM)
        buf.extend_from_slice(&channels.to_le_bytes());
        buf.extend_from_slice(&bits_per_sample.to_le_bytes());
        buf.extend_from_slice(&sample_rate.to_le_bytes());
        buf.extend_from_slice(&data_length.to_le_bytes());
        buf.extend_from_slice(&0xAABB_CCDDu32.to_le_bytes()); // header CRC

        for payload in frame_payloads {
            buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        }
        buf.extend_from_slice(&0x1122_3344u32.to_le_bytes()); // seektable CRC
        for payload in frame_payloads {
            buf.extend_from_slice(payload);
        }
        buf
    }

    #[test]
    fn open_and_demux_frames_match_vlc_timing_and_extra() {
        let data = build_synthetic_tta(44_100, 2, 16, 50_000, &[b"frame0", b"frame01"]);
        let stream = MemoryTtaStream::new(data.clone());
        let out = RecordingEsOut::new();

        let mut demuxer = TtaDemuxer::open(stream, out, false).expect("valid TTA1 opens");
        assert_eq!(demuxer.sys().frame_length, 46_080);
        assert_eq!(demuxer.sys().total_frames, 2);
        assert_eq!(demuxer.sys().start, 22 + 8 + 4);
        assert_eq!(demuxer.es_out().formats.len(), 1);
        assert_eq!(demuxer.es_out().formats[0].codec, VLC_CODEC_TTA);
        assert_eq!(demuxer.es_out().formats[0].extra, data[..34]);

        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::Success);
        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::Success);
        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::Eof);

        let frames = &demuxer.es_out().frames;
        assert_eq!(frames.len(), 2);
        assert_eq!(frames[0].1.data, b"frame0");
        assert_eq!(frames[0].1.pts, VLC_TICK_0);
        assert_eq!(frames[1].1.data, b"frame01");
        let expected_pts1 = VLC_TICK_0 + tta_tick_from_sec_f64(TTA_FRAMETIME);
        assert_eq!(frames[1].1.pts, expected_pts1);
        assert_eq!(demuxer.es_out().pcrs, vec![VLC_TICK_0, expected_pts1]);
    }

    #[test]
    fn rejects_bad_magic_and_out_of_range_sample_rates() {
        let mut bad_magic = build_synthetic_tta(44_100, 2, 16, 1000, &[b"abc"]);
        bad_magic[0] = b'X';
        assert!(
            TtaDemuxer::open(MemoryTtaStream::new(bad_magic.clone()), RecordingEsOut::new(), false)
                .is_err()
        );
        assert!(
            TtaDemuxer::open(MemoryTtaStream::new(bad_magic), RecordingEsOut::new(), true).is_ok()
        );

        let zero_rate = build_synthetic_tta(0, 2, 16, 1000, &[]);
        assert!(TtaDemuxer::open(MemoryTtaStream::new(zero_rate), RecordingEsOut::new(), false).is_err());

        let too_high_rate = build_synthetic_tta((1 << 20) + 1, 2, 16, 1000, &[]);
        assert!(
            TtaDemuxer::open(MemoryTtaStream::new(too_high_rate), RecordingEsOut::new(), false)
                .is_err()
        );
    }

    #[test]
    fn control_queries_length_time_position_and_seek() {
        // 3 frames at 44100 Hz (frame_length = 46080): 100_000 samples -> 3 frames.
        let data = build_synthetic_tta(
            44_100,
            2,
            16,
            100_000,
            &[b"aaaaaaaaaa", b"bbbbbbbbbb", b"cccccccccc"],
        );
        let mut demuxer =
            TtaDemuxer::open(MemoryTtaStream::new(data), RecordingEsOut::new(), false).unwrap();

        let mut length = 0;
        demuxer.control(DemuxQuery::GetLength(&mut length)).unwrap();
        assert_eq!(length, tta_tick_from_sec_f64(3.0 * TTA_FRAMETIME));

        let mut can_seek = false;
        demuxer.control(DemuxQuery::CanSeek(&mut can_seek)).unwrap();
        assert!(can_seek);

        let mut pts_delay = 0;
        demuxer
            .control(DemuxQuery::GetPtsDelay(&mut pts_delay))
            .unwrap();
        assert_eq!(pts_delay, DEFAULT_PTS_DELAY);

        // Position <= 0 fails matching VLC's `if (i64 > 0)` check.
        assert!(demuxer.control(DemuxQuery::SetPosition(0.0)).is_err());

        // Seek to 50% of payload (15 bytes): frame 0 (10) < 15, frame 0 + 1 (20) >= 15 -> frame 1.
        demuxer.control(DemuxQuery::SetPosition(0.5)).unwrap();
        assert_eq!(demuxer.sys().current_frame, 1);

        let mut time = 0;
        demuxer.control(DemuxQuery::GetTime(&mut time)).unwrap();
        assert_eq!(time, tta_tick_from_sec_f64(TTA_FRAMETIME));

        let mut pos = 0.0;
        demuxer.control(DemuxQuery::GetPosition(&mut pos)).unwrap();
        assert!((pos - (10.0 / 30.0)).abs() < 1e-9);

        assert_eq!(demuxer.demux().unwrap(), DemuxStatus::Success);
        assert_eq!(demuxer.es_out().frames.last().unwrap().1.data, b"bbbbbbbbbb");
    }

    #[test]
    fn rejects_seektable_integer_overflow() {
        // rate = 1 -> frame_length = 1; data_length = u32::MAX -> total_frames = u32::MAX
        let mut header = [0u8; TTA_HEADER_SIZE];
        header[0..4].copy_from_slice(TTA_MAGIC);
        header[4..6].copy_from_slice(&1u16.to_le_bytes());
        header[6..8].copy_from_slice(&2u16.to_le_bytes());
        header[8..10].copy_from_slice(&16u16.to_le_bytes());
        header[10..14].copy_from_slice(&1u32.to_le_bytes());
        header[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(parse_tta_header(&header, false).is_err());
    }
}
