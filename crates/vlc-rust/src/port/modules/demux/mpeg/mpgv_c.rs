//! Pure-Rust port of `videolan/vlc` `modules/demux/mpeg/mpgv.c`
//! ("MPEG-I/II video demuxer").
//!
//! Upstream provenance:
//! - Original file: `modules/demux/mpeg/mpgv.c`
//! - Copyright (C) 2001-2004 VLC authors and VideoLAN (Laurent Aimar)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later as distributed in `videolan/vlc`.

use crate::prelude::*;

/// Module identifier shortcut (`add_shortcut("mpgv")`).
pub const MPGV_MODULE_NAME: &str = "mpgv";

/// Module human-readable description (`set_description("MPEG-I/II video demuxer")`).
pub const MPGV_MODULE_DESCRIPTION: &str = "MPEG-I/II video demuxer";

/// Module capability (`set_capability("demux", 7)`).
pub const MPGV_MODULE_CAPABILITY: &str = "demux";

/// Module capability priority (`7`).
pub const MPGV_MODULE_PRIORITY: i32 = 7;

/// Packetizer module name requested by `mpgv.c` (`"mpeg video"`).
pub const MPGV_PACKETIZER_NAME: &str = "mpeg video";

/// Read chunk size per `Demux()` call (`#define MPGV_PACKET_SIZE 4096`).
pub const MPGV_PACKET_SIZE: usize = 4096;

/// Minimum bytes peeked during `Open()` (`vlc_stream_Peek(..., 8)`).
pub const MPGV_PEEK_SIZE: usize = 8;

/// FourCC for MPEG-1/2 video (`VLC_CODEC_MPGV`).
pub const VLC_CODEC_MPGV: VlcFourcc = VlcFourcc::from_bytes(*b"mpgv");

/// MPEG start code 3-byte prefix (`0x00, 0x00, 0x01`).
pub const MPEG_START_CODE_PREFIX: [u8; 3] = [0x00, 0x00, 0x01];

/// MPEG Picture Start Code (`0x00`).
pub const MPEG_START_CODE_PICTURE: u8 = 0x00;

/// Reserved / MPEG-4 Visual Object Sequence Start (`0xB0`).
pub const MPEG_START_CODE_B0: u8 = 0xB0;

/// Reserved / MPEG-4 Visual Object Sequence End (`0xB1`).
pub const MPEG_START_CODE_B1: u8 = 0xB1;

/// MPEG-4 Video Object Plane Start (`0xB6`).
pub const MPEG_START_CODE_B6: u8 = 0xB6;

/// MPEG Program End / upper bound for elementary video start codes (`0xB9`).
pub const MPEG_START_CODE_PROGRAM_END: u8 = 0xB9;

/// Default stream caching / PTS delay fallback (300 ms).
pub const DEFAULT_PTS_DELAY: VlcTick = vlc_tick_from_ms(300);

/// Minimal elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
}

impl EsFormat {
    /// Mirrors `es_format_Init(&fmt, category, codec)`.
    pub const fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self { category, codec }
    }
}

/// Opaque handle returned by [`EsOut::add`] (`es_out_id_t *`).
pub type EsOutId = u64;

/// Return status from a single demux step (`VLC_DEMUXER_SUCCESS` / `VLC_DEMUXER_EOF`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
#[repr(i32)]
pub enum DemuxStatus {
    /// End of stream reached (`VLC_DEMUXER_EOF == 0`).
    Eof = 0,
    /// Packet processed successfully (`VLC_DEMUXER_SUCCESS == 1`).
    Success = 1,
}

/// Demuxer control queries routed through `Control()` / `demux_vaControlHelper()`.
#[derive(Debug)]
pub enum DemuxControlQuery<'a> {
    CanSeek(&'a mut bool),
    CanPause(&'a mut bool),
    CanControlPace(&'a mut bool),
    GetPtsDelay(&'a mut VlcTick),
    GetPosition(&'a mut f64),
    SetPosition { pos: f64, precise: bool },
    GetLength(&'a mut VlcTick),
    GetTime(&'a mut VlcTick),
    SetTime { time: VlcTick, precise: bool },
    GetFps(&'a mut f64),
    Other(i32),
}

/// Abstract input byte stream (`stream_t`) used by the `mpgv` demuxer.
pub trait DemuxStream {
    /// Peeks up to `len` bytes at the current stream position without advancing.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Reads up to `size` bytes as a `VlcFrame`, returning `Ok(None)` on EOF.
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>>;

    /// Current byte offset in the stream (`vlc_stream_Tell`).
    fn tell(&self) -> u64;

    /// Total stream size in bytes if known (`stream_Size`).
    fn size(&self) -> Option<u64>;

    /// Seeks to byte offset `pos` (`vlc_stream_Seek`).
    fn seek(&mut self, pos: u64) -> VlcResult<()>;

    /// Whether the underlying stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool;

    /// Whether the underlying stream supports pausing (`STREAM_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        self.can_seek()
    }

    /// Whether the underlying stream supports pace control (`STREAM_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        self.can_seek()
    }

    /// Stream PTS delay (`STREAM_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        DEFAULT_PTS_DELAY
    }
}

/// Abstract elementary stream output sink (`es_out_t`).
pub trait EsOut {
    /// Registers an elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId>;

    /// Updates the Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Delivers a packetized frame to the registered ES (`es_out_Send`).
    fn send(&mut self, es_id: EsOutId, frame: VlcFrame);

    /// Removes an elementary stream (`es_out_Del`).
    fn del(&mut self, _es_id: EsOutId) {}
}

/// Packetizer interface mirroring `decoder_t::pf_packetize` for `"mpeg video"`.
pub trait MpgvPacketizer {
    /// Feeds an optional input chunk (`Some(frame)`) or flushes (`None`) and
    /// returns zero or more packetized output frames.
    ///
    /// Mirrors VLC's `pf_packetize(p_packetizer, p_block_in ? &p_block_in : NULL)`
    /// contract: callers pass `Some(chunk)` once and then `None` until no more
    /// frames are produced.
    fn packetize(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame>;
}

/// Validates an MPEG-1/2 video elementary stream start code (`CheckMPEGStartCode`).
///
/// Rejects:
/// - Picture start code (`0x00`) when the picture coding type (`(peek[5] & 0x38)`) is `0x00`
/// - MPEG-4 / reserved start codes `0xB0`, `0xB1`, `0xB6`
/// - System/PES start codes `> 0xB9`
pub fn check_mpeg_start_code(peek: &[u8]) -> VlcResult<()> {
    if peek.len() < 4 {
        return Err(VlcError::InvalidArg(
            "MPEG start code check requires at least 4 bytes".into(),
        ));
    }

    match peek[3] {
        MPEG_START_CODE_PICTURE => {
            if peek.len() < 6 {
                return Err(VlcError::InvalidArg(
                    "MPEG picture start code check requires at least 6 bytes".into(),
                ));
            }
            if (peek[5] & 0x38) == 0x00 {
                return Err(VlcError::Generic(
                    "invalid MPEG picture coding type 0".into(),
                ));
            }
        }
        MPEG_START_CODE_B0 | MPEG_START_CODE_B1 | MPEG_START_CODE_B6 => {
            return Err(VlcError::Generic(format!(
                "unsupported MPEG start code 0x{:02x}",
                peek[3]
            )));
        }
        code if code > MPEG_START_CODE_PROGRAM_END => {
            return Err(VlcError::Generic(format!(
                "system/PES start code 0x{code:02x} is not an elementary video stream"
            )));
        }
        _ => {}
    }

    Ok(())
}

/// Demuxer private state (`demux_sys_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MpgvDemuxSys {
    /// True until the first packetized frame is emitted; sets initial `VLC_TICK_0`.
    pub start: bool,
    /// Output elementary stream identifier (`es_out_id_t *`).
    pub es: Option<EsOutId>,
    /// Elementary stream format (`VIDEO_ES`, `VLC_CODEC_MPGV`).
    pub format: EsFormat,
}

/// Pure-Rust `mpgv` MPEG-I/II Video demuxer (`demux_t` + `demux_sys_t`).
#[derive(Debug)]
pub struct MpgvDemuxer<P: MpgvPacketizer> {
    sys: MpgvDemuxSys,
    packetizer: P,
    diagnostics: Vec<String>,
    closed: bool,
}

impl<P: MpgvPacketizer> MpgvDemuxer<P> {
    /// Initializes the MPEG-I/II video demuxer (`Open` in `mpgv.c`).
    ///
    /// Peeks [`MPGV_PEEK_SIZE`] (8) bytes from `stream`, validates the
    /// `0x00 0x00 0x01` start code prefix and [`check_mpeg_start_code`]
    /// (recording diagnostic messages and continuing when `forced` is `true`),
    /// loads the `"mpeg video"` packetizer, and registers the `mpgv` video ES
    /// on `es_out`.
    pub fn open<S, E, F>(
        stream: &mut S,
        es_out: &mut E,
        forced: bool,
        make_packetizer: F,
    ) -> VlcResult<Self>
    where
        S: DemuxStream,
        E: EsOut,
        F: FnOnce(&EsFormat, &str) -> VlcResult<P>,
    {
        let peek = stream.peek(MPGV_PEEK_SIZE)?;
        if peek.len() < MPGV_PEEK_SIZE {
            return Err(VlcError::Generic(
                "insufficient data to probe MPEG-I/II video stream".into(),
            ));
        }

        let mut diagnostics = Vec::new();

        if peek[0..3] != MPEG_START_CODE_PREFIX {
            if !forced {
                return Err(VlcError::Generic(
                    "missing MPEG 0x000001 start code prefix".into(),
                ));
            }
            diagnostics.push("this doesn't look like an MPEG ES stream, continuing".into());
        }

        if let Err(err) = check_mpeg_start_code(peek) {
            if !forced {
                return Err(err);
            }
            diagnostics.push(
                "this seems to be a system stream (PS plug-in ?), but continuing".into(),
            );
        }

        let format = EsFormat::init(EsCategory::Video, VLC_CODEC_MPGV);
        let packetizer = make_packetizer(&format, MPGV_PACKETIZER_NAME)?;

        let es_id = es_out.add(&format).ok_or_else(|| {
            VlcError::Generic("failed to add mpgv elementary stream to es_out".into())
        })?;

        Ok(Self {
            sys: MpgvDemuxSys {
                start: true,
                es: Some(es_id),
                format,
            },
            packetizer,
            diagnostics,
            closed: false,
        })
    }

    /// Returns read-only access to demuxer state (`demux_sys_t`).
    pub fn sys(&self) -> &MpgvDemuxSys {
        &self.sys
    }

    /// Returns diagnostic warning messages recorded during `open` (e.g. when `forced`).
    pub fn diagnostics(&self) -> &[String] {
        &self.diagnostics
    }

    /// Reads and demuxes up to [`MPGV_PACKET_SIZE`] bytes (`Demux` in `mpgv.c`).
    pub fn demux<S: DemuxStream, E: EsOut>(
        &mut self,
        stream: &mut S,
        es_out: &mut E,
    ) -> VlcResult<DemuxStatus> {
        if self.closed {
            return Err(VlcError::Generic("demuxer is closed".into()));
        }
        let es_id = self
            .sys
            .es
            .ok_or_else(|| VlcError::Generic("missing elementary stream output".into()))?;

        let mut block_in = stream.read_block(MPGV_PACKET_SIZE)?;
        let eof = block_in.is_none();

        if let Some(ref mut frame) = block_in {
            let ts = if self.sys.start {
                VLC_TICK_0
            } else {
                VLC_TICK_INVALID
            };
            frame.pts = ts;
            frame.dts = ts;
        }

        // Mirror `while((p_block_out = pf_packetize(p_packetizer, p_block_in ? &p_block_in : NULL)))`:
        // pass the input block on the first call, then pass `None` to drain any
        // remaining output frames produced by the packetizer.
        let mut pending = block_in;
        loop {
            let out_frames = self.packetizer.packetize(pending.take());
            if out_frames.is_empty() {
                break;
            }
            self.sys.start = false;
            for frame in out_frames {
                es_out.set_pcr(frame.dts);
                es_out.send(es_id, frame);
            }
        }

        Ok(if eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        })
    }

    /// Handles demuxer control queries (`Control` in `mpgv.c`).
    ///
    /// Explicitly rejects `DEMUX_SET_TIME` and delegates all other queries to
    /// [`demux_va_control_helper`] with `(start=0, end=-1, bitrate=0, fps=1)`.
    pub fn control<S: DemuxStream>(
        &self,
        stream: &mut S,
        query: DemuxControlQuery<'_>,
    ) -> VlcResult<()> {
        if matches!(query, DemuxControlQuery::SetTime { .. }) {
            return Err(VlcError::Generic("DEMUX_SET_TIME is not supported".into()));
        }
        demux_va_control_helper(stream, 0, -1, 0, 1, query)
    }

    /// Releases the elementary stream and marks the demuxer closed (`Close` in `mpgv.c`).
    pub fn close<E: EsOut>(&mut self, es_out: &mut E) {
        if !self.closed {
            if let Some(es_id) = self.sys.es.take() {
                es_out.del(es_id);
            }
            self.closed = true;
        }
    }
}

/// Rust counterpart of VLC's `demux_vaControlHelper`.
pub fn demux_va_control_helper<S: DemuxStream>(
    stream: &mut S,
    start: u64,
    end: i64,
    bitrate: i64,
    fps: i64,
    query: DemuxControlQuery<'_>,
) -> VlcResult<()> {
    let resolved_end = if end < 0 {
        stream.size()
    } else {
        Some(end as u64)
    };

    match query {
        DemuxControlQuery::CanSeek(out) => {
            *out = stream.can_seek();
            Ok(())
        }
        DemuxControlQuery::CanPause(out) => {
            *out = stream.can_pause();
            Ok(())
        }
        DemuxControlQuery::CanControlPace(out) => {
            *out = stream.can_control_pace();
            Ok(())
        }
        DemuxControlQuery::GetPtsDelay(out) => {
            *out = stream.pts_delay();
            Ok(())
        }
        DemuxControlQuery::GetPosition(out) => {
            let tell = stream.tell();
            if let Some(end_pos) = resolved_end {
                if end_pos > start {
                    let span = (end_pos - start) as f64;
                    let offset = tell.saturating_sub(start) as f64;
                    *out = (offset / span).clamp(0.0, 1.0);
                } else {
                    *out = 0.0;
                }
            } else {
                *out = 0.0;
            }
            Ok(())
        }
        DemuxControlQuery::SetPosition { pos, .. } => {
            if !stream.can_seek() {
                return Err(VlcError::Generic("stream is not seekable".into()));
            }
            let Some(end_pos) = resolved_end else {
                return Err(VlcError::Generic("cannot seek in unsized stream".into()));
            };
            if end_pos <= start {
                return Err(VlcError::Generic("invalid stream bounds for seek".into()));
            }
            let clamped = pos.clamp(0.0, 1.0);
            let span = (end_pos - start) as f64;
            let target = start.saturating_add((clamped * span) as u64).min(end_pos);
            stream.seek(target)
        }
        DemuxControlQuery::GetLength(out) => {
            if bitrate > 0 {
                if let Some(end_pos) = resolved_end {
                    if end_pos > start {
                        let bytes = (end_pos - start) as i128;
                        let ticks = (bytes * 8 * i128::from(CLOCK_FREQ)) / i128::from(bitrate);
                        *out = ticks as VlcTick;
                        return Ok(());
                    }
                }
            }
            *out = VLC_TICK_INVALID;
            Err(VlcError::Generic(
                "stream length unavailable without known bitrate".into(),
            ))
        }
        DemuxControlQuery::GetTime(out) => {
            if bitrate > 0 {
                let bytes = stream.tell().saturating_sub(start) as i128;
                let ticks = (bytes * 8 * i128::from(CLOCK_FREQ)) / i128::from(bitrate);
                *out = VLC_TICK_0 + ticks as VlcTick;
                Ok(())
            } else {
                *out = VLC_TICK_INVALID;
                Err(VlcError::Generic(
                    "stream time unavailable without known bitrate".into(),
                ))
            }
        }
        DemuxControlQuery::SetTime { .. } => Err(VlcError::Generic(
            "DEMUX_SET_TIME unavailable without bitrate".into(),
        )),
        DemuxControlQuery::GetFps(out) => {
            if fps > 0 {
                *out = fps as f64;
                Ok(())
            } else {
                Err(VlcError::Generic("fps not available".into()))
            }
        }
        DemuxControlQuery::Other(code) => Err(VlcError::Unsupported(format!(
            "unsupported demux control query {code}"
        ))),
    }
}

/// Simple in-memory [`DemuxStream`] implementation backed by a byte buffer.
#[derive(Debug, Clone)]
pub struct MemoryDemuxStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    pts_delay: VlcTick,
}

impl MemoryDemuxStream {
    pub fn new(data: Vec<u8>, seekable: bool) -> Self {
        Self {
            data,
            pos: 0,
            seekable,
            pts_delay: DEFAULT_PTS_DELAY,
        }
    }
}

impl DemuxStream for MemoryDemuxStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        if self.pos >= self.data.len() {
            return Ok(None);
        }
        let end = self.pos.saturating_add(size).min(self.data.len());
        let chunk = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(Some(VlcFrame::new(chunk)))
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Generic("stream is not seekable".into()));
        }
        let target = usize::try_from(pos).unwrap_or(self.data.len());
        if target > self.data.len() {
            return Err(VlcError::InvalidArg("seek past end of stream".into()));
        }
        self.pos = target;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn pts_delay(&self) -> VlcTick {
        self.pts_delay
    }
}

/// Simple [`EsOut`] implementation that records added streams, PCR updates, and sent frames.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    pub formats: Vec<EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
    pub deleted: Vec<EsOutId>,
    pub reject_add: bool,
}

impl EsOut for RecordingEsOut {
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
        if self.reject_add {
            return None;
        }
        let id = (self.formats.len() as EsOutId) + 1;
        self.formats.push(*fmt);
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, es_id: EsOutId, frame: VlcFrame) {
        self.frames.push((es_id, frame));
    }

    fn del(&mut self, es_id: EsOutId) {
        self.deleted.push(es_id);
    }
}

/// Simple pass-through [`MpgvPacketizer`] splitting or forwarding chunks with monotonic DTS.
#[derive(Debug, Default)]
pub struct PassthroughMpgvPacketizer {
    last_dts: VlcTick,
    step_ticks: VlcTick,
}

impl PassthroughMpgvPacketizer {
    pub fn new(step_ticks: VlcTick) -> Self {
        Self {
            last_dts: VLC_TICK_INVALID,
            step_ticks,
        }
    }
}

impl MpgvPacketizer for PassthroughMpgvPacketizer {
    fn packetize(&mut self, input: Option<VlcFrame>) -> Vec<VlcFrame> {
        let Some(mut frame) = input else {
            return Vec::new();
        };
        if frame.dts != VLC_TICK_INVALID {
            self.last_dts = frame.dts;
        } else if self.last_dts != VLC_TICK_INVALID {
            self.last_dts = self.last_dts.saturating_add(self.step_ticks);
            frame.dts = self.last_dts;
            frame.pts = self.last_dts;
        }
        vec![frame]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_mpeg_start_code_matches_upstream_rules() {
        // Sequence header start code (0xB3) is valid MPEG-1/2 video.
        assert!(check_mpeg_start_code(&[0x00, 0x00, 0x01, 0xB3, 0x2D, 0x01, 0xE0, 0x24]).is_ok());

        // Picture start code (0x00) with non-zero picture coding type (bits 5..3) is valid.
        assert!(check_mpeg_start_code(&[0x00, 0x00, 0x01, 0x00, 0x00, 0x08, 0x00, 0x00]).is_ok());

        // Picture start code (0x00) with coding type == 0 (0x38 mask == 0) is rejected.
        assert!(check_mpeg_start_code(&[0x00, 0x00, 0x01, 0x00, 0x00, 0xC7, 0x00, 0x00]).is_err());

        // MPEG-4 / reserved start codes (0xB0, 0xB1, 0xB6) are rejected.
        for code in [0xB0, 0xB1, 0xB6] {
            assert!(
                check_mpeg_start_code(&[0x00, 0x00, 0x01, code, 0x00, 0x00, 0x00, 0x00]).is_err()
            );
        }

        // System / PES start codes (> 0xB9, e.g. 0xBA pack header, 0xE0 video PES) are rejected.
        assert!(check_mpeg_start_code(&[0x00, 0x00, 0x01, 0xBA, 0x44, 0x00, 0x04, 0x00]).is_err());
        assert!(check_mpeg_start_code(&[0x00, 0x00, 0x01, 0xE0, 0x00, 0x00, 0x80, 0x00]).is_err());
    }

    #[test]
    fn open_enforces_probing_unless_forced() {
        let non_mpeg = vec![0x47, 0x40, 0x00, 0x10, 0x00, 0x00, 0x00, 0x00];
        let mut stream = MemoryDemuxStream::new(non_mpeg.clone(), true);
        let mut es_out = RecordingEsOut::default();

        let err = MpgvDemuxer::open(&mut stream, &mut es_out, false, |_, _| {
            Ok(PassthroughMpgvPacketizer::new(40_000))
        });
        assert!(err.is_err());
        assert!(es_out.formats.is_empty());

        let mut stream_forced = MemoryDemuxStream::new(non_mpeg, true);
        let demuxer = MpgvDemuxer::open(&mut stream_forced, &mut es_out, true, |fmt, name| {
            assert_eq!(fmt.category, EsCategory::Video);
            assert_eq!(fmt.codec, VLC_CODEC_MPGV);
            assert_eq!(name, MPGV_PACKETIZER_NAME);
            Ok(PassthroughMpgvPacketizer::new(40_000))
        })
        .expect("forced open should succeed");

        assert_eq!(demuxer.diagnostics().len(), 1);
        assert_eq!(es_out.formats.len(), 1);
    }

    #[test]
    fn demux_sets_initial_tick_then_invalid_and_drains_eof() {
        let mut payload = vec![0x00, 0x00, 0x01, 0xB3, 0x2D, 0x01, 0xE0, 0x24];
        payload.resize(MPGV_PACKET_SIZE + 128, 0xAA);

        let mut stream = MemoryDemuxStream::new(payload, true);
        let mut es_out = RecordingEsOut::default();

        let mut demuxer = MpgvDemuxer::open(&mut stream, &mut es_out, false, |_, _| {
            Ok(PassthroughMpgvPacketizer::new(33_333))
        })
        .expect("valid mpgv sequence header should open");

        assert!(demuxer.sys().start);

        let status1 = demuxer.demux(&mut stream, &mut es_out).unwrap();
        assert_eq!(status1, DemuxStatus::Success);
        assert!(!demuxer.sys().start);
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.frames[0].1.data.len(), MPGV_PACKET_SIZE);
        assert_eq!(es_out.frames[0].1.dts, VLC_TICK_0);
        assert_eq!(es_out.pcrs, vec![VLC_TICK_0]);

        let status2 = demuxer.demux(&mut stream, &mut es_out).unwrap();
        assert_eq!(status2, DemuxStatus::Success);
        assert_eq!(es_out.frames.len(), 2);
        assert_eq!(es_out.frames[1].1.data.len(), 128);
        assert_eq!(es_out.frames[1].1.dts, VLC_TICK_0 + 33_333);

        let status3 = demuxer.demux(&mut stream, &mut es_out).unwrap();
        assert_eq!(status3, DemuxStatus::Eof);

        demuxer.close(&mut es_out);
        assert_eq!(es_out.deleted, vec![1]);
    }

    #[test]
    fn control_rejects_set_time_and_handles_position_and_seek() {
        let mut payload = vec![0x00, 0x00, 0x01, 0xB3, 0x2D, 0x01, 0xE0, 0x24];
        payload.resize(1000, 0x55);

        let mut stream = MemoryDemuxStream::new(payload, true);
        let mut es_out = RecordingEsOut::default();

        let demuxer = MpgvDemuxer::open(&mut stream, &mut es_out, false, |_, _| {
            Ok(PassthroughMpgvPacketizer::new(40_000))
        })
        .unwrap();

        assert!(
            demuxer
                .control(
                    &mut stream,
                    DemuxControlQuery::SetTime {
                        time: vlc_tick_from_sec(1),
                        precise: true,
                    }
                )
                .is_err()
        );

        let mut can_seek = false;
        demuxer
            .control(&mut stream, DemuxControlQuery::CanSeek(&mut can_seek))
            .unwrap();
        assert!(can_seek);

        demuxer
            .control(
                &mut stream,
                DemuxControlQuery::SetPosition {
                    pos: 0.5,
                    precise: false,
                },
            )
            .unwrap();
        assert_eq!(stream.tell(), 500);

        let mut pos = 0.0;
        demuxer
            .control(&mut stream, DemuxControlQuery::GetPosition(&mut pos))
            .unwrap();
        assert!((pos - 0.5).abs() < 1e-9);

        let mut fps = 0.0;
        demuxer
            .control(&mut stream, DemuxControlQuery::GetFps(&mut fps))
            .unwrap();
        assert_eq!(fps, 1.0);
    }
}
