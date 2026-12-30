//! Pure-Rust port of `videolan/vlc` `modules/demux/mjpeg.c` (`M-JPEG camera demuxer`).
//!
//! Original C module:
//! - Upstream path: `modules/demux/mjpeg.c` (with inline `IsMxpeg` from `modules/demux/mxpeg_helper.h`)
//! - Copyright (C) 2004 VLC authors and VideoLAN
//!   Authors: Henry Jen (slowhog), Derk-Jan Hartman (thedj), Sigmund Augdal (Dnumgis), Laurent Aimar
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::VecDeque;

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin ()` in `modules/demux/mjpeg.c`.
pub const MODULE_SHORTNAME: &str = "MJPEG";
pub const MODULE_DESCRIPTION: &str = "M-JPEG camera demuxer";
pub const MODULE_CAPABILITY: &str = "demux";
pub const MODULE_SCORE: i32 = 7;

/// Configuration option name and help strings from `modules/demux/mjpeg.c`.
pub const CFG_MJPEG_FPS: &str = "mjpeg-fps";
pub const FPS_TEXT: &str = "Frames per Second";
pub const FPS_LONGTEXT: &str = "This is the desired frame rate when playing MJPEG from a file. \
    Use 0 (this is the default value) for a live stream (from a camera).";

/// MJPEG codec FourCC (`VLC_CODEC_MJPG`).
pub const VLC_CODEC_MJPG: VlcFourcc = VlcFourcc::from_bytes(*b"MJPG");

/// Initial peek buffer size estimate (`15 * 1024` bytes).
pub const DEFAULT_FRAME_SIZE_ESTIMATE: usize = 15 * 1024;

/// Incremental peek expansion step (`5120` bytes).
pub const PEEK_GROWTH_STEP: usize = 5120;

/// Minimum bytes required to inspect a potential MIME boundary or JPEG stream header.
pub const MIN_MIME_PEEK_BYTES: usize = 5;

/// Minimum bytes required to scan for a raw JPEG EOI after SOI.
pub const MIN_MJPG_PEEK_BYTES: usize = 4;

/// JPEG marker constants.
pub const JPEG_MARKER_PREFIX: u8 = 0xFF;
pub const JPEG_MARKER_SOI: u8 = 0xD8;
pub const JPEG_MARKER_EOI: u8 = 0xD9;
pub const JPEG_MARKER_APP0: u8 = 0xE0;
pub const JPEG_MARKER_COM: u8 = 0xFE;

/// MXPEG marker payload identifier (`MXF\0`).
pub const MXPEG_HEADER_MAGIC: &[u8; 4] = b"MXF\0";

/// Demuxer step return status mirroring `VLC_DEMUXER_*`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum DemuxStatus {
    Error = -1,
    Eof = 0,
    Success = 1,
}

/// Active demuxing mode selected in `Open`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxMode {
    /// Multipart MIME `image/jpeg` stream (`MimeDemux`).
    Mime,
    /// Raw concatenated JPEG stream (`MjpgDemux`).
    Mjpg,
}

/// Elementary stream format descriptor (`es_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub id: i32,
}

impl EsFormat {
    pub fn init(category: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            category,
            codec,
            id: 0,
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub usize);

/// Configuration parameters corresponding to VLC object flags and variables.
#[derive(Debug, Clone, PartialEq)]
pub struct MjpegConfig {
    /// Mirrors `p_demux->obj.force`: bypasses MXPEG deferral when `true`.
    pub force: bool,
    /// Mirrors `var_InheritFloat(p_demux, "mjpeg-fps")`.
    pub fps: f32,
}

impl Default for MjpegConfig {
    fn default() -> Self {
        Self {
            force: false,
            fps: 0.0,
        }
    }
}

/// Log severity emitted by the demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Captured diagnostic message.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct LogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Stream abstraction mirroring `stream_t` operations used by `mjpeg.c` and `mxpeg_helper.h`.
pub trait MjpegStream {
    /// Peeks up to `len` bytes from the current stream offset without advancing it.
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]>;

    /// Reads up to `len` bytes from the current stream offset and advances the offset.
    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>>;

    /// Skips up to `len` bytes (`vlc_stream_Read(s, NULL, len)`), returning bytes skipped.
    fn skip(&mut self, len: usize) -> VlcResult<usize>;

    /// Returns the stream MIME `Content-Type` header if known (`stream_ContentType`).
    fn content_type(&self) -> Option<&str> {
        None
    }

    /// Returns the stream file path or URL path if known (`demux_IsPathExtension`).
    fn path(&self) -> Option<&str> {
        None
    }

    /// Returns current byte offset in the stream.
    fn tell(&self) -> u64 {
        0
    }

    /// Returns total byte size of the stream if known.
    fn size(&self) -> Option<u64> {
        None
    }

    /// Returns whether arbitrary seeking is supported.
    fn can_seek(&self) -> bool {
        false
    }

    /// Returns whether fast seeking is supported.
    fn can_fast_seek(&self) -> bool {
        false
    }

    /// Seeks to an absolute byte position in the stream.
    fn seek(&mut self, _pos: u64) -> VlcResult<()> {
        Err(VlcError::Unsupported("stream is not seekable".into()))
    }
}

/// In-memory byte stream implementing `MjpegStream`.
#[derive(Debug, Clone, Default)]
pub struct MemoryStream {
    data: Vec<u8>,
    pos: usize,
    content_type: Option<String>,
    path: Option<String>,
    seekable: bool,
    fast_seek: bool,
    max_chunk_peek: Option<usize>,
    peek_window: usize,
}

impl MemoryStream {
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data,
            pos: 0,
            content_type: None,
            path: None,
            seekable: true,
            fast_seek: true,
            max_chunk_peek: None,
            peek_window: 0,
        }
    }

    pub fn with_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    pub fn with_path(mut self, path: impl Into<String>) -> Self {
        self.path = Some(path.into());
        self
    }

    pub fn with_seekable(mut self, seekable: bool, fast_seek: bool) -> Self {
        self.seekable = seekable;
        self.fast_seek = fast_seek;
        self
    }

    /// Optional per-peek incremental step to simulate chunked network arrival.
    pub fn with_max_chunk_peek(mut self, max_chunk_peek: Option<usize>) -> Self {
        self.max_chunk_peek = max_chunk_peek;
        self.peek_window = 0;
        self
    }

    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }
}

impl MjpegStream for MemoryStream {
    fn peek(&mut self, len: usize) -> VlcResult<&[u8]> {
        let avail = self.remaining();
        let capped = match self.max_chunk_peek {
            Some(step) if step > 0 => {
                self.peek_window = self.peek_window.saturating_add(step);
                len.min(self.peek_window)
            }
            _ => len,
        };
        let end = self.pos + avail.min(capped);
        Ok(&self.data[self.pos..end])
    }

    fn read(&mut self, len: usize) -> VlcResult<Vec<u8>> {
        let n = self.remaining().min(len);
        let out = self.data[self.pos..self.pos + n].to_vec();
        self.pos += n;
        self.peek_window = 0;
        Ok(out)
    }

    fn skip(&mut self, len: usize) -> VlcResult<usize> {
        let n = self.remaining().min(len);
        self.pos += n;
        self.peek_window = 0;
        Ok(n)
    }

    fn content_type(&self) -> Option<&str> {
        self.content_type.as_deref()
    }

    fn path(&self) -> Option<&str> {
        self.path.as_deref()
    }

    fn tell(&self) -> u64 {
        self.pos as u64
    }

    fn size(&self) -> Option<u64> {
        Some(self.data.len() as u64)
    }

    fn can_seek(&self) -> bool {
        self.seekable
    }

    fn can_fast_seek(&self) -> bool {
        self.fast_seek
    }

    fn seek(&mut self, pos: u64) -> VlcResult<()> {
        if !self.seekable {
            return Err(VlcError::Unsupported("stream is not seekable".into()));
        }
        let target = usize::try_from(pos)
            .map_err(|_| VlcError::InvalidArg("seek position overflow".into()))?;
        if target > self.data.len() {
            return Err(VlcError::Eof);
        }
        self.pos = target;
        self.peek_window = 0;
        Ok(())
    }
}

/// Elementary stream output sink mirroring `es_out_t`.
pub trait EsOut {
    fn add(&mut self, fmt: EsFormat) -> VlcResult<EsOutId>;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()>;
}

/// Recording elementary stream output sink for standalone operation and testing.
#[derive(Debug, Default, Clone)]
pub struct VecEsOut {
    pub formats: Vec<EsFormat>,
    pub pcrs: Vec<VlcTick>,
    pub frames: VecDeque<(EsOutId, VlcFrame)>,
}

impl VecEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EsOut for VecEsOut {
    fn add(&mut self, fmt: EsFormat) -> VlcResult<EsOutId> {
        let id = EsOutId(self.formats.len());
        self.formats.push(fmt);
        Ok(id)
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) -> VlcResult<()> {
        if id.0 >= self.formats.len() {
            return Err(VlcError::InvalidArg("unknown ES id".into()));
        }
        self.frames.push_back((id, frame));
        Ok(())
    }
}

/// Clock abstraction for `vlc_tick_now` and `vlc_tick_wait`.
pub trait MjpegClock {
    fn now(&mut self) -> VlcTick;
    fn wait_until(&mut self, deadline: VlcTick);
}

/// Deterministic virtual clock advancing only when waited on or explicitly stepped.
#[derive(Debug, Clone)]
pub struct VirtualClock {
    current: VlcTick,
    step_per_query: VlcTick,
}

impl VirtualClock {
    pub fn new(initial: VlcTick) -> Self {
        Self {
            current: initial,
            step_per_query: 0,
        }
    }

    pub fn with_step(mut self, step: VlcTick) -> Self {
        self.step_per_query = step;
        self
    }

    pub fn advance(&mut self, delta: VlcTick) {
        self.current = self.current.saturating_add(delta);
    }
}

impl Default for VirtualClock {
    fn default() -> Self {
        Self::new(VLC_TICK_0)
    }
}

impl MjpegClock for VirtualClock {
    fn now(&mut self) -> VlcTick {
        let t = self.current;
        self.current = self.current.saturating_add(self.step_per_query);
        t
    }

    fn wait_until(&mut self, deadline: VlcTick) {
        if deadline > self.current {
            self.current = deadline;
        }
    }
}

/// Monotonic wall clock backed by `std::time::Instant`.
#[derive(Debug, Clone)]
pub struct MonotonicClock {
    start: std::time::Instant,
}

impl MonotonicClock {
    pub fn new() -> Self {
        Self {
            start: std::time::Instant::now(),
        }
    }
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl MjpegClock for MonotonicClock {
    fn now(&mut self) -> VlcTick {
        let elapsed = self.start.elapsed();
        let micros = i64::try_from(elapsed.as_micros()).unwrap_or(i64::MAX);
        VLC_TICK_0.saturating_add(micros)
    }

    fn wait_until(&mut self, deadline: VlcTick) {
        let now = self.now();
        if deadline > now {
            let delta = (deadline - now) as u64;
            std::thread::sleep(std::time::Duration::from_micros(delta));
        }
    }
}

/// Demuxer control queries mirroring `demux_query_e` / `demux_vaControlHelper`.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlQuery {
    CanSeek,
    CanFastSeek,
    CanPause,
    CanControlPace,
    GetPosition,
    SetPosition(f64),
    GetLength,
    GetTime,
    SetTime(VlcTick),
    GetFps,
    GetPtsDelay,
}

/// Demuxer control query response.
#[derive(Debug, Copy, Clone, PartialEq)]
pub enum DemuxControlResponse {
    Bool(bool),
    Position(f64),
    Tick(VlcTick),
    Fps(f64),
    Ack,
}

/// Converts a frame rate (frames per second) into a frame duration in `VlcTick`,
/// matching `vlc_tick_rate_duration(float frame_rate)`.
pub fn vlc_tick_rate_duration(frame_rate: f32) -> VlcTick {
    if !frame_rate.is_finite() || frame_rate <= 0.0 {
        return VLC_TICK_INVALID;
    }
    let dur = (CLOCK_FREQ as f64) / f64::from(frame_rate);
    if dur >= i64::MAX as f64 {
        i64::MAX
    } else {
        dur as VlcTick
    }
}

/// Case-insensitive extension check matching `demux_IsPathExtension`.
pub fn is_path_extension(path: Option<&str>, ext: &str) -> bool {
    let Some(path) = path else {
        return false;
    };
    let clean = path.split(['?', '#']).next().unwrap_or(path);
    if clean.len() < ext.len() {
        return false;
    }
    clean[clean.len() - ext.len()..].eq_ignore_ascii_case(ext)
}

/// Extracts `boundary=` from a `Content-Type` header string, stripping optional matching quotes,
/// mirroring the `boundary=` extraction in `Open()` (`modules/demux/mjpeg.c`).
pub fn extract_mime_boundary(content_type: &str) -> Option<String> {
    let idx = content_type.find("boundary=")?;
    let mut boundary = &content_type[idx + "boundary=".len()..];
    if boundary.len() > 2 && boundary.starts_with('"') && boundary.ends_with('"') {
        boundary = &boundary[1..boundary.len() - 1];
    }
    Some(boundary.to_string())
}

/// Finds the next `FF XX` (where `XX != 0xFF`) JPEG marker in `data[..size]` starting at `*position`.
/// Mirrors `find_jpeg_marker` from `modules/demux/mxpeg_helper.h`.
pub fn find_jpeg_marker(position: &mut usize, data: &[u8], size: usize) -> u8 {
    let limit = size.min(data.len());
    let mut i = *position;
    while i + 1 < limit {
        if data[i] != JPEG_MARKER_PREFIX {
            i += 1;
            continue;
        }
        if data[i + 1] != JPEG_MARKER_PREFIX {
            *position = i + 2;
            return data[i + 1];
        }
        i += 1;
    }
    JPEG_MARKER_PREFIX
}

/// Detects Mobotix MXPEG streams (`FF D8 ... FF E0 <len> ... FF FE <len> "MXF\0"`),
/// mirroring `IsMxpeg` from `modules/demux/mxpeg_helper.h`.
pub fn is_mxpeg<S: MjpegStream>(stream: &mut S) -> bool {
    let mut position = 0usize;
    let app0_size = {
        let header = match stream.peek(256) {
            Ok(b) if b.len() >= 8 => b,
            _ => return false,
        };
        let header_len = header.len();
        if find_jpeg_marker(&mut position, header, header_len) != JPEG_MARKER_SOI
            || position + 2 > header_len
        {
            return false;
        }
        let app0_limit = position + 2;
        if find_jpeg_marker(&mut position, header, app0_limit) != JPEG_MARKER_APP0 {
            return false;
        }
        if position + 2 > header_len {
            return false;
        }
        u16::from_be_bytes([header[position], header[position + 1]]) as usize
    };
    position = match position.checked_add(app0_size) {
        Some(p) => p,
        None => return false,
    };

    let needed = match position.checked_add(8) {
        Some(n) => n,
        None => return false,
    };
    let com_header_size = {
        let header = match stream.peek(needed.max(256)) {
            Ok(b) if b.len() >= needed => b,
            _ => return false,
        };
        if header[position] != JPEG_MARKER_PREFIX || header[position + 1] != JPEG_MARKER_COM {
            return false;
        }
        if &header[position + 4..position + 8] == MXPEG_HEADER_MAGIC {
            return true;
        }
        u16::from_be_bytes([header[position + 2], header[position + 3]]) as usize
    };

    let next_pos = match position.checked_add(2).and_then(|p| p.checked_add(com_header_size)) {
        Some(p) => p,
        None => return false,
    };
    let total_needed = match next_pos.checked_add(8) {
        Some(n) => n,
        None => return false,
    };

    let header = match stream.peek(total_needed) {
        Ok(b) if b.len() >= total_needed => b,
        _ => return false,
    };
    if header[next_pos] != JPEG_MARKER_PREFIX || header[next_pos + 1] != JPEG_MARKER_COM {
        return false;
    }
    &header[next_pos + 4..next_pos + 8] == MXPEG_HEADER_MAGIC
}

/// Internal state matching `demux_sys_t` in `modules/demux/mjpeg.c`.
#[derive(Debug, Clone)]
pub struct DemuxSys {
    pub fmt: EsFormat,
    pub es_id: Option<EsOutId>,
    pub b_still: bool,
    pub i_still_end: VlcTick,
    pub i_time: VlcTick,
    pub i_frame_length: VlcTick,
    pub separator: Option<String>,
    pub i_frame_size_estimate: usize,
    pub peek_buf: Vec<u8>,
    pub i_level: i32,
}

impl Default for DemuxSys {
    fn default() -> Self {
        Self {
            fmt: EsFormat::init(EsCategory::Video, VLC_CODEC_MJPG),
            es_id: None,
            b_still: false,
            i_still_end: VLC_TICK_INVALID,
            i_time: VLC_TICK_0,
            i_frame_length: VLC_TICK_INVALID,
            separator: None,
            i_frame_size_estimate: DEFAULT_FRAME_SIZE_ESTIMATE,
            peek_buf: Vec::new(),
            i_level: 0,
        }
    }
}

/// Pure-Rust M-JPEG / Multipart-MIME camera demuxer (`modules/demux/mjpeg.c`).
#[derive(Debug, Clone)]
pub struct MjpegDemuxer {
    sys: DemuxSys,
    mode: DemuxMode,
    fps: f32,
    logs: Vec<LogEntry>,
}

impl MjpegDemuxer {
    /// Opens and probes an MJPEG or multipart MIME `image/jpeg` stream (`Open()`).
    pub fn open<S: MjpegStream, O: EsOut>(
        stream: &mut S,
        es_out: &mut O,
        config: &MjpegConfig,
    ) -> VlcResult<Self> {
        if is_mxpeg(stream) && !config.force {
            return Err(VlcError::Generic(
                "MXPEG stream detected; deferring to avformat".into(),
            ));
        }

        let mut demuxer = Self {
            sys: DemuxSys::default(),
            mode: DemuxMode::Mjpg,
            fps: 0.0,
            logs: Vec::new(),
        };

        if let Some(content_type) = stream.content_type().map(str::to_owned) {
            if let Some(boundary) = extract_mime_boundary(&content_type) {
                demuxer.sys.separator = Some(boundary);
            }
        }

        let (matched, header_size) = demuxer.check_mime_header(stream);
        if matched {
            demuxer.mode = DemuxMode::Mime;
            let skip_len = usize::try_from(header_size)
                .map_err(|_| VlcError::Generic("negative MIME header size".into()))?;
            let skipped = stream.skip(skip_len)?;
            if skipped != skip_len {
                return Err(VlcError::Generic("failed to skip initial MIME header".into()));
            }
        } else if header_size == 0 {
            if demuxer.sys.peek_buf.len() >= 2
                && demuxer.sys.peek_buf[0] == JPEG_MARKER_PREFIX
                && demuxer.sys.peek_buf[1] == JPEG_MARKER_SOI
            {
                demuxer.log(LogLevel::Debug, "JPEG SOI marker detected");
                demuxer.mode = DemuxMode::Mjpg;
                demuxer.sys.i_level += 1;
            } else {
                return Err(VlcError::Generic("JPEG SOI marker not found".into()));
            }
        } else {
            return Err(VlcError::Generic("invalid or non-JPEG MIME header".into()));
        }

        let mut f_fps = config.fps;
        demuxer.sys.i_still_end = VLC_TICK_INVALID;
        let path = stream.path();
        if is_path_extension(path, ".jpeg") || is_path_extension(path, ".jpg") {
            demuxer.sys.b_still = true;
            if f_fps == 0.0 {
                f_fps = 1.0;
            }
        } else {
            demuxer.sys.b_still = false;
        }
        demuxer.fps = f_fps;
        demuxer.sys.i_frame_length = if f_fps != 0.0 {
            vlc_tick_rate_duration(f_fps)
        } else {
            VLC_TICK_INVALID
        };

        demuxer.sys.fmt = EsFormat::init(EsCategory::Video, VLC_CODEC_MJPG);
        demuxer.sys.fmt.id = 0;
        let es_id = es_out.add(demuxer.sys.fmt.clone())?;
        demuxer.sys.es_id = Some(es_id);

        Ok(demuxer)
    }

    /// Runs one demux step (`pf_demux`: `MimeDemux` or `MjpgDemux`).
    pub fn demux<S: MjpegStream, O: EsOut, C: MjpegClock>(
        &mut self,
        stream: &mut S,
        es_out: &mut O,
        clock: &mut C,
    ) -> DemuxStatus {
        match self.mode {
            DemuxMode::Mjpg => self.mjpg_demux(stream, es_out, clock),
            DemuxMode::Mime => self.mime_demux(stream, es_out, clock),
        }
    }

    /// Handles demuxer control queries (`Control` -> `demux_vaControlHelper`).
    pub fn control<S: MjpegStream>(
        &self,
        stream: &mut S,
        query: DemuxControlQuery,
    ) -> VlcResult<DemuxControlResponse> {
        match query {
            DemuxControlQuery::CanSeek => Ok(DemuxControlResponse::Bool(stream.can_seek())),
            DemuxControlQuery::CanFastSeek => {
                Ok(DemuxControlResponse::Bool(stream.can_fast_seek()))
            }
            DemuxControlQuery::CanPause => Ok(DemuxControlResponse::Bool(true)),
            DemuxControlQuery::CanControlPace => Ok(DemuxControlResponse::Bool(true)),
            DemuxControlQuery::GetPosition => {
                let pos = match stream.size() {
                    Some(sz) if sz > 0 => stream.tell() as f64 / sz as f64,
                    _ => 0.0,
                };
                Ok(DemuxControlResponse::Position(pos))
            }
            DemuxControlQuery::SetPosition(ratio) => {
                let Some(sz) = stream.size() else {
                    return Err(VlcError::Unsupported("unknown stream size".into()));
                };
                if sz == 0 || !stream.can_seek() {
                    return Err(VlcError::Unsupported("stream cannot seek".into()));
                }
                let clamped = ratio.clamp(0.0, 1.0);
                let byte_pos = (sz as f64 * clamped) as u64;
                stream.seek(byte_pos)?;
                Ok(DemuxControlResponse::Ack)
            }
            DemuxControlQuery::GetLength => Ok(DemuxControlResponse::Tick(0)),
            DemuxControlQuery::GetTime => Ok(DemuxControlResponse::Tick(0)),
            DemuxControlQuery::SetTime(_) => {
                Err(VlcError::Unsupported("time seek unsupported without bitrate".into()))
            }
            DemuxControlQuery::GetFps => {
                if self.fps > 0.0 {
                    Ok(DemuxControlResponse::Fps(f64::from(self.fps)))
                } else {
                    Err(VlcError::Unsupported("frame rate not set".into()))
                }
            }
            DemuxControlQuery::GetPtsDelay => {
                Ok(DemuxControlResponse::Tick(vlc_tick_from_ms(300)))
            }
        }
    }

    pub fn mode(&self) -> DemuxMode {
        self.mode
    }

    pub fn sys(&self) -> &DemuxSys {
        &self.sys
    }

    pub fn logs(&self) -> &[LogEntry] {
        &self.logs
    }

    fn log(&mut self, level: LogLevel, message: impl Into<String>) {
        self.logs.push(LogEntry {
            level,
            message: message.into(),
        });
    }

    /// Mirrors `Peek(demux_t *, bool b_first)`.
    fn peek<S: MjpegStream>(&mut self, stream: &mut S, first: bool) -> bool {
        if first {
            self.sys.peek_buf.clear();
        } else if self.sys.peek_buf.len() == self.sys.i_frame_size_estimate {
            self.sys.i_frame_size_estimate =
                self.sys.i_frame_size_estimate.saturating_add(PEEK_GROWTH_STEP);
        }

        let prev_len = self.sys.peek_buf.len();
        let data = match stream.peek(self.sys.i_frame_size_estimate) {
            Ok(slice) => slice,
            Err(_) => {
                self.log(LogLevel::Warn, "cannot peek data");
                return false;
            }
        };

        if data.len() == prev_len {
            self.log(LogLevel::Warn, "no more data");
            return false;
        }
        if data.is_empty() {
            self.log(LogLevel::Warn, "cannot peek data");
            return false;
        }

        self.sys.peek_buf.clear();
        self.sys.peek_buf.extend_from_slice(data);
        true
    }

    /// Mirrors `GetLine(demux_t *, int *p_pos)`.
    fn get_line<S: MjpegStream>(&mut self, stream: &mut S, pos: &mut usize) -> Option<String> {
        while *pos >= self.sys.peek_buf.len() {
            if !self.peek(stream, false) {
                return None;
            }
        }

        let mut i = 0usize;
        loop {
            let avail = self.sys.peek_buf.len() - *pos;
            if i == avail {
                if !self.peek(stream, false) {
                    return None;
                }
                continue;
            }
            if self.sys.peek_buf[*pos + i] == b'\n' {
                break;
            }
            i += 1;
        }

        let start = *pos;
        *pos = start + i + 1;

        let line_len = if i > 0 && self.sys.peek_buf[start + i - 1] == b'\r' {
            i - 1
        } else {
            i
        };
        Some(String::from_utf8_lossy(&self.sys.peek_buf[start..start + line_len]).into_owned())
    }

    /// Mirrors `CheckMimeHeader(demux_t *, int *p_header_size)`.
    /// Returns `(b_jpeg, header_size)` where `header_size == 0` means no MIME header present,
    /// `header_size > 0` is the MIME header byte length, and `header_size < 0` indicates error.
    fn check_mime_header<S: MjpegStream>(&mut self, stream: &mut S) -> (bool, i32) {
        let mut b_jpeg = false;

        if !self.peek(stream, true) {
            self.log(LogLevel::Error, "cannot peek");
            return (false, -1);
        }
        if self.sys.peek_buf.len() < MIN_MIME_PEEK_BYTES {
            self.log(LogLevel::Error, "data shortage");
            return (false, -1);
        }

        let mut pos = if self.sys.peek_buf.starts_with(b"--") {
            2usize
        } else if self.sys.peek_buf.starts_with(b"\r\n--") {
            4usize
        } else {
            return (false, 0);
        };

        let Some(sep_line) = self.get_line(stream, &mut pos) else {
            self.log(LogLevel::Error, "no EOL");
            return (false, -1);
        };

        if let Some(existing) = &self.sys.separator {
            if existing != &sep_line {
                self.log(
                    LogLevel::Warn,
                    format!("separator {sep_line} does not match {existing}"),
                );
            }
        } else {
            self.log(
                LogLevel::Debug,
                format!("Multipart MIME detected, using separator: {sep_line}"),
            );
            self.sys.separator = Some(sep_line);
        }

        loop {
            let Some(line) = self.get_line(stream, &mut pos) else {
                self.log(LogLevel::Error, "no EOL");
                return (false, -1);
            };
            if line.is_empty() {
                break;
            }

            if line.len() >= 13 && line[..13].eq_ignore_ascii_case("Content-Type:") {
                let rest = line[13..].trim_start_matches([' ', '\t']);
                if rest.len() >= 10 && rest[..10].eq_ignore_ascii_case("image/jpeg") {
                    b_jpeg = true;
                } else {
                    self.log(
                        LogLevel::Warn,
                        format!("{line}, image/jpeg is expected"),
                    );
                    b_jpeg = false;
                }
            } else {
                self.log(LogLevel::Debug, format!("discard MIME header: {line}"));
            }
        }

        (b_jpeg, pos as i32)
    }

    /// Mirrors `SendBlock(demux_t *, int i)`.
    fn send_block<S: MjpegStream, O: EsOut, C: MjpegClock>(
        &mut self,
        stream: &mut S,
        es_out: &mut O,
        clock: &mut C,
        size: usize,
    ) -> DemuxStatus {
        let data = match stream.read(size) {
            Ok(buf) if buf.len() == size => buf,
            _ => {
                self.log(LogLevel::Warn, "cannot read data");
                return DemuxStatus::Eof;
            }
        };

        let Some(es_id) = self.sys.es_id else {
            self.log(LogLevel::Error, "missing elementary stream");
            return DemuxStatus::Error;
        };

        let pts = if self.sys.i_frame_length != VLC_TICK_INVALID {
            let t = self.sys.i_time;
            self.sys.i_time = self.sys.i_time.saturating_add(self.sys.i_frame_length);
            t
        } else {
            clock.now()
        };

        let mut frame = VlcFrame::new(data);
        frame.pts = pts;
        frame.dts = pts;

        es_out.set_pcr(pts);
        if es_out.send(es_id, frame).is_err() {
            return DemuxStatus::Error;
        }

        if self.sys.b_still {
            self.sys.i_still_end = clock.now().saturating_add(self.sys.i_frame_length);
        }

        DemuxStatus::Success
    }

    /// Mirrors `MjpgDemux(demux_t *)`.
    fn mjpg_demux<S: MjpegStream, O: EsOut, C: MjpegClock>(
        &mut self,
        stream: &mut S,
        es_out: &mut O,
        clock: &mut C,
    ) -> DemuxStatus {
        if self.sys.b_still && self.sys.i_still_end != VLC_TICK_INVALID {
            clock.wait_until(self.sys.i_still_end);
            self.sys.i_still_end = VLC_TICK_INVALID;
            return DemuxStatus::Success;
        }

        if !self.peek(stream, true) {
            self.log(LogLevel::Warn, "cannot peek data");
            return DemuxStatus::Eof;
        }
        if self.sys.peek_buf.len() < MIN_MJPG_PEEK_BYTES {
            self.log(LogLevel::Warn, "data shortage");
            return DemuxStatus::Eof;
        }

        let mut i = 3usize;
        loop {
            loop {
                if i >= self.sys.peek_buf.len() {
                    let peeked_len = self.sys.peek_buf.len();
                    self.log(
                        LogLevel::Debug,
                        format!("did not find JPEG EOI in {peeked_len} bytes"),
                    );
                    if !self.peek(stream, false) {
                        self.log(LogLevel::Warn, "no more data is available at the moment");
                        return DemuxStatus::Eof;
                    }
                    continue;
                }
                if self.sys.peek_buf[i - 1] == JPEG_MARKER_PREFIX
                    && self.sys.peek_buf[i] == JPEG_MARKER_EOI
                {
                    break;
                }
                i += 1;
            }

            i += 1;
            self.log(LogLevel::Debug, format!("JPEG EOI detected at {i}"));
            self.sys.i_level -= 1;

            if self.sys.i_level <= 0 {
                break;
            }
        }

        self.send_block(stream, es_out, clock, i)
    }

    /// Mirrors `MimeDemux(demux_t *)`.
    fn mime_demux<S: MjpegStream, O: EsOut, C: MjpegClock>(
        &mut self,
        stream: &mut S,
        es_out: &mut O,
        clock: &mut C,
    ) -> DemuxStatus {
        let (mut b_match, header_size) = self.check_mime_header(stream);
        if header_size > 0 {
            let skip_len = header_size as usize;
            match stream.skip(skip_len) {
                Ok(n) if n == skip_len => {}
                _ => return DemuxStatus::Eof,
            }
        } else if header_size < 0 {
            return DemuxStatus::Eof;
        } else {
            b_match = true;
        }

        if !self.peek(stream, true) {
            self.log(LogLevel::Warn, "cannot peek data");
            return DemuxStatus::Eof;
        }

        let sep = match self.sys.separator.as_deref() {
            Some(s) => s.as_bytes().to_vec(),
            None => {
                self.log(LogLevel::Error, "missing MIME separator");
                return DemuxStatus::Eof;
            }
        };
        let sep_len = sep.len();
        let mut i = 0usize;
        let mut i_size = sep_len + 2;
        if self.sys.peek_buf.len() < i_size {
            self.log(LogLevel::Warn, "data shortage");
            return DemuxStatus::Eof;
        }

        loop {
            loop {
                if i + 1 >= self.sys.peek_buf.len() || i_size >= self.sys.peek_buf.len() {
                    let peeked_len = self.sys.peek_buf.len();
                    self.log(
                        LogLevel::Debug,
                        format!("MIME boundary not found in {peeked_len} bytes of data"),
                    );
                    if !self.peek(stream, false) {
                        self.log(LogLevel::Warn, "no more data is available at the moment");
                        return DemuxStatus::Eof;
                    }
                    continue;
                }
                if self.sys.peek_buf[i] == b'-' && self.sys.peek_buf[i + 1] == b'-' {
                    break;
                }
                i += 1;
                i_size += 1;
            }

            while i + 2 + sep_len > self.sys.peek_buf.len() {
                if !self.peek(stream, false) {
                    self.log(LogLevel::Warn, "data shortage");
                    return DemuxStatus::Eof;
                }
            }

            let standard_match = &self.sys.peek_buf[i + 2..i + 2 + sep_len] == sep.as_slice();
            let old_style_match = sep_len > 4
                && sep.starts_with(b"--")
                && &self.sys.peek_buf[i..i + sep_len] == sep.as_slice();

            if standard_match || old_style_match {
                break;
            }

            i += 1;
            i_size += 1;
        }

        if !b_match {
            self.log(LogLevel::Error, "discard non-JPEG part");
            return DemuxStatus::Eof;
        }

        self.send_block(stream, es_out, clock, i)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_jpeg(payload_tag: u8, extra_pad: usize) -> Vec<u8> {
        let mut v = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, payload_tag, 0x00];
        v.extend(std::iter::repeat_n(0x42, extra_pad));
        v.extend_from_slice(&[0xFF, 0xD9]);
        v
    }

    #[test]
    fn demux_raw_mjpeg_frames_and_control() {
        let f1 = fake_jpeg(1, 8);
        let f2 = fake_jpeg(2, 12);
        let mut data = Vec::new();
        data.extend_from_slice(&f1);
        data.extend_from_slice(&f2);

        let mut stream = MemoryStream::new(data).with_path("http://cam.local/video.mjpg");
        let mut es_out = VecEsOut::new();
        let mut clock = VirtualClock::new(VLC_TICK_0);
        let cfg = MjpegConfig {
            force: false,
            fps: 25.0,
        };

        let mut demuxer = MjpegDemuxer::open(&mut stream, &mut es_out, &cfg).unwrap();
        assert_eq!(demuxer.mode(), DemuxMode::Mjpg);
        assert_eq!(es_out.formats.len(), 1);
        assert_eq!(es_out.formats[0].codec, VLC_CODEC_MJPG);
        assert_eq!(demuxer.sys().i_frame_length, 40_000);

        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Eof);

        assert_eq!(es_out.frames.len(), 2);
        assert_eq!(es_out.frames[0].1.data, f1);
        assert_eq!(es_out.frames[0].1.pts, VLC_TICK_0);
        assert_eq!(es_out.frames[1].1.data, f2);
        assert_eq!(es_out.frames[1].1.pts, VLC_TICK_0 + 40_000);

        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::GetFps).unwrap(),
            DemuxControlResponse::Fps(25.0)
        );
        assert_eq!(
            demuxer.control(&mut stream, DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlResponse::Bool(true)
        );
    }

    #[test]
    fn demux_multipart_mime_stream_and_old_style_boundary() {
        let f1 = fake_jpeg(0x11, 6);
        let f2 = fake_jpeg(0x22, 10);

        let mut body = Vec::new();
        body.extend_from_slice(b"--myboundary\r\nContent-Type: image/jpeg\r\nContent-Length: 16\r\n\r\n");
        body.extend_from_slice(&f1);
        body.extend_from_slice(b"\r\n--myboundary\r\nContent-Type:   IMAGE/JPEG\r\n\r\n");
        body.extend_from_slice(&f2);
        body.extend_from_slice(b"\r\n--myboundary--\r\n");

        let mut stream = MemoryStream::new(body)
            .with_content_type("multipart/x-mixed-replace; boundary=\"myboundary\"")
            .with_max_chunk_peek(Some(24));
        let mut es_out = VecEsOut::new();
        let mut clock = VirtualClock::new(1000).with_step(10_000);

        let mut demuxer =
            MjpegDemuxer::open(&mut stream, &mut es_out, &MjpegConfig::default()).unwrap();
        assert_eq!(demuxer.mode(), DemuxMode::Mime);
        assert_eq!(demuxer.sys().separator.as_deref(), Some("myboundary"));

        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Eof);

        assert_eq!(es_out.frames.len(), 2);
        let mut expected_f1 = f1;
        expected_f1.extend_from_slice(b"\r\n");
        let mut expected_f2 = f2;
        expected_f2.extend_from_slice(b"\r\n");
        assert_eq!(es_out.frames[0].1.data, expected_f1);
        assert_eq!(es_out.frames[0].1.pts, 1000);
        assert_eq!(es_out.frames[1].1.data, expected_f2);
        assert_eq!(es_out.frames[1].1.pts, 11_000);

        // Old-style boundary where Content-Type boundary already includes leading "--".
        let old_f = fake_jpeg(0x44, 5);
        let mut old_body = Vec::new();
        old_body.extend_from_slice(b"--oldbnd\r\nContent-Type: image/jpeg\r\n\r\n");
        old_body.extend_from_slice(&old_f);
        old_body.extend_from_slice(b"\r\n--oldbnd--\r\n");
        let mut old_stream =
            MemoryStream::new(old_body).with_content_type("multipart/x-mixed-replace; boundary=--oldbnd");
        let mut old_out = VecEsOut::new();
        let mut old_clock = VirtualClock::new(2000);
        let mut old_demuxer =
            MjpegDemuxer::open(&mut old_stream, &mut old_out, &MjpegConfig::default()).unwrap();
        assert_eq!(old_demuxer.demux(&mut old_stream, &mut old_out, &mut old_clock), DemuxStatus::Success);
        assert_eq!(old_out.frames.len(), 1);
    }

    #[test]
    fn still_jpeg_defaults_to_1fps_and_waits_between_frames() {
        let img = fake_jpeg(0x33, 4);
        let mut stream = MemoryStream::new(img.clone()).with_path("/tmp/photo.JPG");
        let mut es_out = VecEsOut::new();
        let mut clock = VirtualClock::new(5_000);

        let mut demuxer =
            MjpegDemuxer::open(&mut stream, &mut es_out, &MjpegConfig::default()).unwrap();
        assert!(demuxer.sys().b_still);
        assert_eq!(demuxer.sys().i_frame_length, CLOCK_FREQ);

        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.frames[0].1.data, img);
        assert_eq!(demuxer.sys().i_still_end, 5_000 + CLOCK_FREQ);

        // Next demux call waits until i_still_end without reading EOF yet.
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Success);
        assert_eq!(clock.now(), 5_000 + CLOCK_FREQ);
        assert_eq!(demuxer.sys().i_still_end, VLC_TICK_INVALID);

        // Following demux call sees EOF.
        assert_eq!(demuxer.demux(&mut stream, &mut es_out, &mut clock), DemuxStatus::Eof);
    }

    #[test]
    fn mxpeg_is_deferred_unless_forced() {
        // FF D8 FF E0 00 04 00 00 FF FE 00 08 'M' 'X' 'F' 00
        let mxpeg = vec![
            0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x04, 0x00, 0x00, 0xFF, 0xFE, 0x00, 0x08, b'M', b'X',
            b'F', 0x00, 0xFF, 0xD9,
        ];

        let mut stream = MemoryStream::new(mxpeg.clone());
        let mut es_out = VecEsOut::new();
        assert!(MjpegDemuxer::open(&mut stream, &mut es_out, &MjpegConfig::default()).is_err());

        let forced = MjpegConfig {
            force: true,
            fps: 0.0,
        };
        let demuxer = MjpegDemuxer::open(&mut stream, &mut es_out, &forced).unwrap();
        assert_eq!(demuxer.mode(), DemuxMode::Mjpg);
    }

    #[test]
    fn rejects_non_jpeg_mime_content_type() {
        let mut stream = MemoryStream::new(
            b"--bnd\r\nContent-Type: text/plain\r\n\r\nhello\r\n--bnd--\r\n".to_vec(),
        );
        let mut es_out = VecEsOut::new();
        assert!(MjpegDemuxer::open(&mut stream, &mut es_out, &MjpegConfig::default()).is_err());
    }
}
