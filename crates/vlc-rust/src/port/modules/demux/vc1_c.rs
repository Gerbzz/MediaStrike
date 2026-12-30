//! Pure-Rust port of `videolan/vlc` `modules/demux/vc1.c` (VC-1 video elementary stream demuxer).
//!
//! Upstream provenance:
//! - Source file: `modules/demux/vc1.c`
//! - Original copyright: Copyright (C) 2002-2004 VLC authors and VideoLAN
//! - Original author: Laurent Aimar `<fenrir@via.ecp.fr>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later), matching upstream `videolan/vlc`.

use crate::prelude::*;

/// Module short name registered in `vlc_module_begin()`.
pub const VC1_MODULE_SHORTNAME: &str = "VC-1";
/// Module description registered in `vlc_module_begin()`.
pub const VC1_MODULE_DESCRIPTION: &str = "VC1 video demuxer";
/// Module capability registered in `vlc_module_begin()`.
pub const VC1_MODULE_CAPABILITY: &str = "demux";
/// Module capability priority score registered in `vlc_module_begin()`.
pub const VC1_MODULE_SCORE: i32 = 0;
/// Module shortcut name registered via `add_shortcut("vc1")`.
pub const VC1_SHORTCUT: &str = "vc1";

/// Configuration variable name for the desired frame rate (`add_float("vc1-fps", ...)`).
pub const VC1_CFG_FPS: &str = "vc1-fps";
/// Default fallback frame rate (`25.0` fps) when `vc1-fps` is not overridden.
pub const VC1_DEFAULT_FPS: f32 = 25.0;
/// Minimum positive frame rate threshold below which `f_fps` is clamped to `0.0`.
pub const VC1_MIN_FPS: f32 = 0.001;
/// UI label for `vc1-fps`.
pub const VC1_FPS_TEXT: &str = "Frames per Second";
/// Long UI description for `vc1-fps`.
pub const VC1_FPS_LONGTEXT: &str = "Desired frame rate for the VC-1 stream.";

/// Number of bytes read per `vlc_stream_Block` call (`#define VC1_PACKET_SIZE 4096`).
pub const VC1_PACKET_SIZE: usize = 4096;

/// VC-1 sequence header start code (`0x00 0x00 0x01 0x0f`).
pub const VC1_SEQUENCE_START_CODE: [u8; 4] = [0x00, 0x00, 0x01, 0x0f];

/// FourCC for VC-1 elementary streams (`VLC_FOURCC('V','C','-','1')`).
pub const VLC_CODEC_VC1: VlcFourcc = VlcFourcc::from_bytes(*b"VC-1");

/// Default 40 ms frame duration (`VLC_TICK_FROM_MS(40)`) when neither stream FPS nor `vc1-fps` is set.
pub const VC1_DEFAULT_FRAME_DURATION: VlcTick = vlc_tick_from_ms(40);

/// Return status codes for `Demux` (`VLC_DEMUXER_*` from `vlc_demux.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    /// Demuxing encountered a fatal error (`VLC_DEMUXER_EGENERIC = -1`).
    GenericError = -1,
    /// End of stream reached (`VLC_DEMUXER_EOF = 0`).
    Eof = 0,
    /// Demuxing step succeeded (`VLC_DEMUXER_SUCCESS = 1`).
    Success = 1,
}

/// Opaque elementary stream output identifier (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Video-specific format fields used by the VC-1 demuxer (`video_format_t` subset).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct Vc1VideoFormat {
    /// Frame rate numerator (`i_frame_rate`).
    pub frame_rate: u32,
    /// Frame rate denominator (`i_frame_rate_base`).
    pub frame_rate_base: u32,
}

/// Elementary stream format descriptor (`es_format_t` subset).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Vc1EsFormat {
    /// Stream category (`i_cat`, `VIDEO_ES`).
    pub category: EsCategory,
    /// Codec FourCC (`i_codec`, `VLC_CODEC_VC1`).
    pub codec: VlcFourcc,
    /// Elementary stream ID (`i_id`).
    pub id: i32,
    /// Whether frames produced are packetized (`b_packetized`).
    pub packetized: bool,
    /// Video timing parameters (`video`).
    pub video: Vc1VideoFormat,
}

impl Vc1EsFormat {
    /// Equivalent of `es_format_Init(&fmt, VIDEO_ES, VLC_CODEC_VC1)`.
    pub const fn new_vc1() -> Self {
        Self {
            category: EsCategory::Video,
            codec: VLC_CODEC_VC1,
            id: 0,
            packetized: false,
            video: Vc1VideoFormat {
                frame_rate: 0,
                frame_rate_base: 0,
            },
        }
    }
}

/// Configuration parameters read during `Open`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Vc1Config {
    /// Desired frame rate (`vc1-fps`), defaulting to `25.0`.
    pub fps: f32,
    /// Force opening even when the VC-1 sequence start code is absent (`p_demux->obj.force`).
    pub force: bool,
}

impl Default for Vc1Config {
    fn default() -> Self {
        Self {
            fps: VC1_DEFAULT_FPS,
            force: false,
        }
    }
}

/// Abstraction over VLC's input byte stream (`stream_t`).
pub trait Vc1Stream {
    /// Inspect up to `len` bytes at the current stream position without advancing (`vlc_stream_Peek`).
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Read at most `size` bytes as a frame (`vlc_stream_Block`). Returns `Ok(None)` on EOF.
    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>>;

    /// Total stream byte size if known (`stream_Size`).
    fn size(&self) -> Option<u64> {
        None
    }

    /// Current byte offset (`vlc_stream_Tell`).
    fn tell(&self) -> u64 {
        0
    }

    /// Seek to an absolute byte offset (`vlc_stream_Seek`).
    fn seek(&mut self, _pos: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported("seek is not supported on this stream".to_string()))
    }

    /// Whether the stream supports seeking (`STREAM_CAN_SEEK`).
    fn can_seek(&self) -> bool {
        false
    }

    /// Whether the stream supports pausing (`STREAM_CAN_PAUSE`).
    fn can_pause(&self) -> bool {
        true
    }

    /// Whether the stream supports pace control (`STREAM_CAN_CONTROL_PACE`).
    fn can_control_pace(&self) -> bool {
        true
    }

    /// Stream caching/PTS delay (`STREAM_GET_PTS_DELAY`).
    fn pts_delay(&self) -> VlcTick {
        0
    }
}

/// In-memory `Vc1Stream` implementation backed by a byte buffer.
#[derive(Debug, Clone)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
    seekable: bool,
    pts_delay: VlcTick,
}

impl MemoryStream {
    /// Creates a seekable in-memory stream positioned at byte 0.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            seekable: true,
            pts_delay: 0,
        }
    }

    /// Configures whether the stream reports itself as seekable.
    pub fn with_seekable(mut self, seekable: bool) -> Self {
        self.seekable = seekable;
        self
    }

    /// Configures the reported PTS delay.
    pub fn with_pts_delay(mut self, pts_delay: VlcTick) -> Self {
        self.pts_delay = pts_delay;
        self
    }
}

impl Vc1Stream for MemoryStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let end = self.pos.saturating_add(len).min(self.data.len());
        Ok(&self.data[self.pos..end])
    }

    fn read_block(&mut self, size: usize) -> VlcResult<Option<VlcFrame>> {
        if self.pos >= self.data.len() || size == 0 {
            return Ok(None);
        }
        let end = self.pos.saturating_add(size).min(self.data.len());
        let chunk = self.data[self.pos..end].to_vec();
        self.pos = end;
        Ok(Some(VlcFrame::new(chunk)))
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".to_string()));
        }
        if pos > self.data.len() as u64 {
            return Err(VlcError::InvalidArg("seek past end of stream".to_string()));
        }
        self.pos = pos as usize;
        Ok(())
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn pts_delay(&self) -> VlcTick {
        self.pts_delay
    }
}

/// Abstraction over VLC's VC-1 packetizer (`decoder_t *p_packetizer`).
pub trait Vc1Packetizer {
    /// Immutable access to `p_packetizer->fmt_out`.
    fn fmt_out(&self) -> &Vc1EsFormat;

    /// Mutable access to `p_packetizer->fmt_out`.
    fn fmt_out_mut(&mut self) -> &mut Vc1EsFormat;

    /// Packetize an input block (or flush when `block_in` is `None`), matching `pf_packetize`.
    ///
    /// Implementations should consume `block_in` via `.take()` once accepted and return
    /// any ready output frames. Returning an empty `Vec` ends the demux packetizer loop.
    fn packetize(&mut self, block_in: Option<&mut Option<VlcFrame>>) -> Vec<VlcFrame>;
}

/// Abstraction over VLC's elementary stream output (`es_out_t`).
pub trait Vc1EsOut {
    /// Register a new elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: &Vc1EsFormat) -> Option<EsOutId>;

    /// Update the Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Send a packetized frame to the registered ES (`es_out_Send`).
    fn send(&mut self, es_id: EsOutId, frame: VlcFrame);
}

/// In-memory `Vc1EsOut` collector useful for standalone execution and unit tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryEsOut {
    /// Registered stream formats.
    pub streams: Vec<Vc1EsFormat>,
    /// Recorded PCR updates in emission order.
    pub pcr_history: Vec<VlcTick>,
    /// Dispatched frames paired with their target `EsOutId`.
    pub frames: Vec<(EsOutId, VlcFrame)>,
    /// When true, `add` returns `None` to simulate `es_out_Add` failure.
    pub reject_add: bool,
}

impl MemoryEsOut {
    /// Creates an empty `MemoryEsOut`.
    pub fn new() -> Self {
        Self::default()
    }
}

impl Vc1EsOut for MemoryEsOut {
    fn add(&mut self, fmt: &Vc1EsFormat) -> Option<EsOutId> {
        if self.reject_add {
            return None;
        }
        let id = EsOutId(self.streams.len());
        self.streams.push(fmt.clone());
        Some(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcr_history.push(pcr);
    }

    fn send(&mut self, es_id: EsOutId, frame: VlcFrame) {
        self.frames.push((es_id, frame));
    }
}

/// Demuxer control queries (`DEMUX_*` in `vlc_demux.h`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Vc1ControlQuery {
    CanSeek,
    CanPause,
    CanControlPace,
    GetPtsDelay,
    GetLength,
    GetTime,
    GetPosition,
    SetPosition { pos: f64, precise: bool },
    SetTime { time: VlcTick, precise: bool },
    GetNormalTime,
    GetFps,
}

/// Result values returned by `Vc1Demuxer::control`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum Vc1ControlValue {
    Bool(bool),
    Tick(VlcTick),
    Position(f64),
    Ack,
}

/// Checks whether `data` starts with the VC-1 sequence header start code (`00 00 01 0F`).
#[inline]
pub fn has_vc1_sequence_startcode(data: &[u8]) -> bool {
    data.len() >= VC1_SEQUENCE_START_CODE.len()
        && data[..VC1_SEQUENCE_START_CODE.len()] == VC1_SEQUENCE_START_CODE
}

/// Converts a sample/frame count and rate into `VlcTick` (`vlc_tick_from_samples`).
///
/// Matches `CLOCK_FREQ * samples / samp_rate` in `vlc_tick.h`, returning `0` if `samp_rate == 0`.
#[inline]
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / (samp_rate as i128)) as VlcTick
}

/// Computes the DTS increment for a single output frame, matching lines 186–194 of `vc1.c`.
pub fn compute_frame_duration(fmt: &Vc1EsFormat, fallback_fps: f32) -> VlcTick {
    if fmt.video.frame_rate > 0 && fmt.video.frame_rate_base > 0 {
        vlc_tick_from_samples(fmt.video.frame_rate_base as i64, fmt.video.frame_rate)
    } else if fallback_fps > VC1_MIN_FPS && fallback_fps.is_finite() {
        ((CLOCK_FREQ as f32) / fallback_fps) as VlcTick
    } else {
        VC1_DEFAULT_FRAME_DURATION
    }
}

/// Pure-Rust state of the VC-1 elementary stream demuxer (`demux_sys_t`).
#[derive(Debug)]
pub struct Vc1Demuxer<P: Vc1Packetizer> {
    i_dts: VlcTick,
    es_id: Option<EsOutId>,
    f_fps: f32,
    packetizer: P,
    warnings: Vec<String>,
}

impl<P: Vc1Packetizer> Vc1Demuxer<P> {
    /// Initializes the VC-1 demuxer (`Open` in `vc1.c`).
    ///
    /// Probes the first 4 bytes for `VC1_SEQUENCE_START_CODE` (`0x00 0x00 0x01 0x0f`).
    /// Unless `config.force` is `true`, missing or mismatched start codes cause an error.
    pub fn open<S: Vc1Stream>(
        stream: &mut S,
        config: Vc1Config,
        mut packetizer: P,
    ) -> VlcResult<Self> {
        let peek = stream.peek(4)?;
        if peek.len() < 4 {
            return Err(VlcError::Generic(
                "insufficient data to probe VC-1 startcode".to_string(),
            ));
        }

        let mut warnings = Vec::new();
        if !has_vc1_sequence_startcode(peek) {
            if !config.force {
                return Err(VlcError::Generic(
                    "vc-1 module discarded (no startcode)".to_string(),
                ));
            }
            warnings.push(
                "this doesn't look like a VC-1 ES stream, continuing anyway".to_string(),
            );
        }

        let f_fps = if !config.fps.is_finite() || config.fps < VC1_MIN_FPS {
            0.0
        } else {
            config.fps
        };

        let init_fmt = Vc1EsFormat::new_vc1();
        let fmt_out = packetizer.fmt_out_mut();
        fmt_out.category = init_fmt.category;
        fmt_out.codec = init_fmt.codec;

        Ok(Self {
            i_dts: 0,
            es_id: None,
            f_fps,
            packetizer,
            warnings,
        })
    }

    /// Reads one `VC1_PACKET_SIZE` chunk, packetizes it, and dispatches frames (`Demux` in `vc1.c`).
    pub fn demux<S: Vc1Stream, O: Vc1EsOut>(
        &mut self,
        stream: &mut S,
        out: &mut O,
    ) -> DemuxStatus {
        let mut b_eof = false;
        let mut block_in = match stream.read_block(VC1_PACKET_SIZE) {
            Ok(Some(mut block)) => {
                let dts = if self.i_dts != VLC_TICK_INVALID {
                    self.i_dts
                } else {
                    VLC_TICK_0
                };
                block.dts = dts;
                block.pts = dts;
                Some(block)
            }
            Ok(None) | Err(_) => {
                b_eof = true;
                None
            }
        };

        loop {
            let out_blocks = if block_in.is_some() {
                self.packetizer.packetize(Some(&mut block_in))
            } else {
                self.packetizer.packetize(None)
            };

            if out_blocks.is_empty() {
                break;
            }

            for mut block_out in out_blocks {
                if self.es_id.is_none() {
                    {
                        let fmt_out = self.packetizer.fmt_out_mut();
                        fmt_out.packetized = true;
                        fmt_out.id = 0;
                    }
                    self.es_id = out.add(self.packetizer.fmt_out());
                }

                let ts = VLC_TICK_0.saturating_add(self.i_dts);
                out.set_pcr(ts);
                block_out.dts = ts;
                block_out.pts = ts;

                if let Some(es_id) = self.es_id {
                    out.send(es_id, block_out);
                } else {
                    drop(block_out);
                    b_eof = true;
                }

                let step = compute_frame_duration(self.packetizer.fmt_out(), self.f_fps);
                self.i_dts = self.i_dts.saturating_add(step);
            }
        }

        if b_eof {
            DemuxStatus::Eof
        } else {
            DemuxStatus::Success
        }
    }

    /// Handles demuxer control queries (`Control` in `vc1.c`), delegating to
    /// `demux_vaControlHelper(s, 0, -1, 0, 1, ...)` semantics except `DEMUX_SET_TIME`.
    pub fn control<S: Vc1Stream>(
        &self,
        stream: &mut S,
        query: Vc1ControlQuery,
    ) -> VlcResult<Vc1ControlValue> {
        if matches!(query, Vc1ControlQuery::SetTime { .. }) {
            return Err(VlcError::Generic("DEMUX_SET_TIME is not supported".to_string()));
        }

        // Equivalent of demux_vaControlHelper(s, 0, -1, 0, 1, query, args)
        let i_start: u64 = 0;
        let i_end = stream.size();
        let i_tell = stream.tell();

        match query {
            Vc1ControlQuery::CanSeek => {
                let has_range = i_end.is_some_and(|end| end > i_start);
                Ok(Vc1ControlValue::Bool(has_range && stream.can_seek()))
            }
            Vc1ControlQuery::CanPause => Ok(Vc1ControlValue::Bool(stream.can_pause())),
            Vc1ControlQuery::CanControlPace => {
                Ok(Vc1ControlValue::Bool(stream.can_control_pace()))
            }
            Vc1ControlQuery::GetPtsDelay => Ok(Vc1ControlValue::Tick(stream.pts_delay())),
            Vc1ControlQuery::GetLength | Vc1ControlQuery::GetTime => {
                // Bitrate is 0 in vc1.c (`demux_vaControlHelper(s, 0, -1, 0, 1, ...)`).
                Err(VlcError::Generic("bitrate unknown".to_string()))
            }
            Vc1ControlQuery::GetPosition => match i_end {
                Some(end) if end > i_start => {
                    let pos = (i_tell.saturating_sub(i_start)) as f64 / (end - i_start) as f64;
                    Ok(Vc1ControlValue::Position(pos))
                }
                _ => Err(VlcError::Generic("stream size unknown".to_string())),
            },
            Vc1ControlQuery::SetPosition { pos, .. } => match i_end {
                Some(end) if end > i_start && (0.0..=1.0).contains(&pos) => {
                    let target = i_start + (pos * (end - i_start) as f64) as u64;
                    stream.seek(target)?;
                    Ok(Vc1ControlValue::Ack)
                }
                _ => Err(VlcError::Generic("invalid seek position".to_string())),
            },
            Vc1ControlQuery::SetTime { .. } => {
                Err(VlcError::Generic("DEMUX_SET_TIME is not supported".to_string()))
            }
            Vc1ControlQuery::GetNormalTime | Vc1ControlQuery::GetFps => {
                Err(VlcError::Generic("control query unsupported".to_string()))
            }
        }
    }

    /// Destroys the demuxer and releases its internal state (`Close` in `vc1.c`),
    /// returning the owned packetizer.
    pub fn close(self) -> P {
        self.packetizer
    }

    /// Current internal DTS accumulator (`p_sys->i_dts`).
    pub fn dts(&self) -> VlcTick {
        self.i_dts
    }

    /// Effective configured fallback FPS (`p_sys->f_fps`).
    pub fn fps(&self) -> f32 {
        self.f_fps
    }

    /// Registered ES output ID if at least one packet has been emitted.
    pub fn es_id(&self) -> Option<EsOutId> {
        self.es_id
    }

    /// Diagnostic messages recorded during `open` (e.g. forced stream warning).
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Immutable reference to the underlying packetizer.
    pub fn packetizer(&self) -> &P {
        &self.packetizer
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    #[derive(Debug)]
    struct TestPacketizer {
        fmt_out: Vc1EsFormat,
        queue: VecDeque<Vec<u8>>,
        emit_per_call: usize,
        flush_calls: usize,
    }

    impl TestPacketizer {
        fn new(frame_rate: u32, frame_rate_base: u32) -> Self {
            let mut fmt_out = Vc1EsFormat::new_vc1();
            fmt_out.video.frame_rate = frame_rate;
            fmt_out.video.frame_rate_base = frame_rate_base;
            Self {
                fmt_out,
                queue: VecDeque::new(),
                emit_per_call: 1,
                flush_calls: 0,
            }
        }
    }

    impl Vc1Packetizer for TestPacketizer {
        fn fmt_out(&self) -> &Vc1EsFormat {
            &self.fmt_out
        }

        fn fmt_out_mut(&mut self) -> &mut Vc1EsFormat {
            &mut self.fmt_out
        }

        fn packetize(&mut self, block_in: Option<&mut Option<VlcFrame>>) -> Vec<VlcFrame> {
            match block_in {
                Some(slot) => {
                    if let Some(frame) = slot.take() {
                        self.queue.push_back(frame.data);
                    }
                }
                None => {
                    self.flush_calls += 1;
                }
            }

            let mut out = Vec::new();
            for _ in 0..self.emit_per_call {
                if let Some(data) = self.queue.pop_front() {
                    out.push(VlcFrame::new(data));
                } else {
                    break;
                }
            }
            out
        }
    }

    #[test]
    fn open_probing_and_force_behavior() {
        let mut bad_stream = MemoryStream::new(vec![0x00, 0x00, 0x01, 0x0d, 0xaa]);
        let err = Vc1Demuxer::open(&mut bad_stream, Vc1Config::default(), TestPacketizer::new(0, 0))
            .unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));

        let mut short_stream = MemoryStream::new(vec![0x00, 0x00, 0x01]);
        assert!(
            Vc1Demuxer::open(&mut short_stream, Vc1Config::default(), TestPacketizer::new(0, 0))
                .is_err()
        );

        let forced = Vc1Demuxer::open(
            &mut bad_stream,
            Vc1Config {
                fps: 0.0001,
                force: true,
            },
            TestPacketizer::new(0, 0),
        )
        .expect("force=true should allow non-VC1 startcode");
        assert_eq!(forced.fps(), 0.0);
        assert_eq!(forced.warnings().len(), 1);
    }

    #[test]
    fn demux_timestamps_with_stream_fps_and_fallback_fps() {
        let mut payload = VC1_SEQUENCE_START_CODE.to_vec();
        payload.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]);

        // Case 1: packetizer sets 30000/1001 (~29.97 fps -> 33366 ticks per frame).
        let mut stream = MemoryStream::new(payload.clone());
        let mut demuxer = Vc1Demuxer::open(
            &mut stream,
            Vc1Config::default(),
            TestPacketizer::new(30_000, 1_001),
        )
        .unwrap();
        let mut out = MemoryEsOut::new();

        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut out), DemuxStatus::Eof);
        assert_eq!(out.streams.len(), 1);
        assert!(out.streams[0].packetized);
        assert_eq!(out.streams[0].codec, VLC_CODEC_VC1);
        assert_eq!(out.frames.len(), 1);
        assert_eq!(out.frames[0].1.dts, VLC_TICK_0);
        assert_eq!(out.pcr_history, vec![VLC_TICK_0]);
        assert_eq!(demuxer.dts(), vlc_tick_from_samples(1_001, 30_000));

        // Case 2: packetizer has no fps, fallback to 50.0 fps (20_000 ticks), then 40 ms default.
        let fmt_no_fps = Vc1EsFormat::new_vc1();
        assert_eq!(compute_frame_duration(&fmt_no_fps, 50.0), 20_000);
        assert_eq!(
            compute_frame_duration(&fmt_no_fps, 0.0),
            VC1_DEFAULT_FRAME_DURATION
        );
    }

    #[test]
    fn demux_handles_rejected_es_out_and_control_queries() {
        let mut payload = VC1_SEQUENCE_START_CODE.to_vec();
        payload.extend_from_slice(&[0xaa; 100]);
        let mut stream = MemoryStream::new(payload);
        let mut demuxer =
            Vc1Demuxer::open(&mut stream, Vc1Config::default(), TestPacketizer::new(25, 1))
                .unwrap();

        // Control queries match vc1.c / demux_vaControlHelper(0, -1, 0, 1)
        assert!(matches!(
            demuxer.control(&mut stream, Vc1ControlQuery::SetTime { time: 100, precise: true }),
            Err(VlcError::Generic(_))
        ));
        assert!(matches!(
            demuxer.control(&mut stream, Vc1ControlQuery::GetLength),
            Err(VlcError::Generic(_))
        ));
        assert_eq!(
            demuxer.control(&mut stream, Vc1ControlQuery::CanSeek).unwrap(),
            Vc1ControlValue::Bool(true)
        );
        demuxer
            .control(
                &mut stream,
                Vc1ControlQuery::SetPosition {
                    pos: 0.5,
                    precise: false,
                },
            )
            .unwrap();
        assert_eq!(stream.tell(), 52);

        // If es_out_Add returns None, demux drops frame and signals EOF
        stream.seek(0).unwrap();
        let mut rejecting_out = MemoryEsOut::new();
        rejecting_out.reject_add = true;
        assert_eq!(
            demuxer.demux(&mut stream, &mut rejecting_out),
            DemuxStatus::Eof
        );
        assert!(rejecting_out.frames.is_empty());

        let _packetizer = demuxer.close();
    }
}
