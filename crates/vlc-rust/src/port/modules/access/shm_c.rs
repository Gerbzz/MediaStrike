//! Pure-Rust port of `videolan/vlc` `modules/access/shm.c`
//! (Shared memory framebuffer access / demux module).
//!
//! Upstream provenance:
//! - Source: `modules/access/shm.c`
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (`LGPL-2.1-or-later`)

use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, RwLock};
use std::time::Instant;

use crate::prelude::*;

/// Upstream module descriptor metadata (`vlc_module_begin` / `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "Framebuffer input";
pub const MODULE_DESCRIPTION: &str = "Shared memory framebuffer";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUT: &str = "shm";

/// Configuration variable names and help strings from `modules/access/shm.c`.
pub const OPT_SHM_FPS: &str = "shm-fps";
pub const FPS_TEXT: &str = "Frame rate";
pub const FPS_LONGTEXT: &str = "How many times the screen content should be refreshed per second.";
pub const DEFAULT_SHM_FPS: f32 = 10.0;

pub const OPT_SHM_DEPTH: &str = "shm-depth";
pub const DEPTH_TEXT: &str = "Frame buffer depth";
pub const DEPTH_LONGTEXT: &str = "Pixel depth of the frame buffer, or zero for XWD file";
pub const DEFAULT_SHM_DEPTH: i64 = 0;

pub const OPT_SHM_WIDTH: &str = "shm-width";
pub const WIDTH_TEXT: &str = "Frame buffer width";
pub const WIDTH_LONGTEXT: &str = "Pixel width of the frame buffer (ignored for XWD file)";
pub const DEFAULT_SHM_WIDTH: i64 = 800;

pub const OPT_SHM_HEIGHT: &str = "shm-height";
pub const HEIGHT_TEXT: &str = "Frame buffer height";
pub const HEIGHT_LONGTEXT: &str = "Pixel height of the frame buffer (ignored for XWD file)";
pub const DEFAULT_SHM_HEIGHT: i64 = 480;

pub const MAX_SHM_DIMENSION: i64 = 65535;

pub const OPT_SHM_FILE: &str = "shm-file";
pub const FILE_TEXT: &str = "Frame buffer file";
pub const FILE_LONGTEXT: &str = "Path of the memory mapped file of the frame buffer";

pub const OPT_SHM_ID: &str = "shm-id";
pub const ID_TEXT: &str = "Frame buffer segment ID";
pub const ID_LONGTEXT: &str = "System V shared memory segment ID of the frame buffer (this is ignored if --shm-file is specified).";

/// Sentinel matching System V `IPC_PRIVATE` (`0`).
pub const IPC_PRIVATE: i64 = 0;

/// Default live-caching variable (`--live-caching`, 300 ms in VLC core).
pub const OPT_LIVE_CACHING: &str = "live-caching";
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Supported framebuffer pixel depths (`depths` in `modules/access/shm.c`).
pub const DEPTHS: [i64; 6] = [0, 8, 15, 16, 24, 32];

/// Human-readable labels for [`DEPTHS`] (`depth_texts` in `modules/access/shm.c`).
pub const DEPTH_TEXTS: [&str; 6] = [
    "XWD file (autodetect)",
    "8 bits",
    "15 bits",
    "16 bits",
    "24 bits",
    "32 bits",
];

/// Video chroma FourCC constants used by `Open` (from `include/vlc_fourcc.h`).
pub const VLC_CODEC_XRGB: VlcFourcc = VlcFourcc::from_bytes(*b"RV32");
pub const VLC_CODEC_RGB24: VlcFourcc = VlcFourcc::from_bytes(*b"RV24");
pub const VLC_CODEC_RGB565BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB16");
pub const VLC_CODEC_RGB565LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV16");
pub const VLC_CODEC_RGB555BE: VlcFourcc = VlcFourcc::from_bytes(*b"RB15");
pub const VLC_CODEC_RGB555LE: VlcFourcc = VlcFourcc::from_bytes(*b"RV15");
pub const VLC_CODEC_RGB233: VlcFourcc = VlcFourcc::from_bytes(*b"RGB8");
pub const VLC_CODEC_XWD: VlcFourcc = VlcFourcc::from_bytes(*b"XWD ");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB565: VlcFourcc = VLC_CODEC_RGB565LE;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555BE;
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_RGB555: VlcFourcc = VLC_CODEC_RGB555LE;

/// Maps an `shm-depth` integer to `(chroma, bits_per_pixel)` (`Open` in `modules/access/shm.c`).
pub fn resolve_depth(depth: i64) -> VlcResult<(VlcFourcc, u8)> {
    match depth {
        32 => Ok((VLC_CODEC_XRGB, 32)),
        24 => Ok((VLC_CODEC_RGB24, 24)),
        16 => Ok((VLC_CODEC_RGB565, 16)),
        15 => Ok((VLC_CODEC_RGB555, 16)),
        8 => Ok((VLC_CODEC_RGB233, 8)),
        0 => Ok((VLC_CODEC_XWD, 0)),
        _ => Err(VlcError::Generic(format!("unsupported shm-depth: {depth}"))),
    }
}

/// Configuration values inherited by `Open` and `Control` in `modules/access/shm.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct ShmConfig {
    pub fps: f32,
    pub depth: i64,
    pub width: i64,
    pub height: i64,
    pub file: Option<PathBuf>,
    pub id: i64,
    pub live_caching_ms: i64,
}

impl Default for ShmConfig {
    fn default() -> Self {
        Self {
            fps: DEFAULT_SHM_FPS,
            depth: DEFAULT_SHM_DEPTH,
            width: DEFAULT_SHM_WIDTH,
            height: DEFAULT_SHM_HEIGHT,
            file: None,
            id: IPC_PRIVATE,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

impl ShmConfig {
    /// Builds a [`ShmConfig`] from VLC object variables (`var_Inherit*` equivalents).
    pub fn from_vlc_vars(vars: &HashMap<String, VlcValue>) -> Self {
        let mut cfg = Self::default();

        if let Some(VlcValue::Float(fps)) = vars.get(OPT_SHM_FPS) {
            cfg.fps = *fps;
        } else if let Some(VlcValue::Int(fps)) = vars.get(OPT_SHM_FPS) {
            cfg.fps = *fps as f32;
        }

        if let Some(VlcValue::Int(depth)) = vars.get(OPT_SHM_DEPTH) {
            cfg.depth = *depth;
        }
        if let Some(VlcValue::Int(width)) = vars.get(OPT_SHM_WIDTH) {
            cfg.width = *width;
        }
        if let Some(VlcValue::Int(height)) = vars.get(OPT_SHM_HEIGHT) {
            cfg.height = *height;
        }
        if let Some(VlcValue::String(path)) = vars.get(OPT_SHM_FILE) {
            if !path.is_empty() {
                cfg.file = Some(PathBuf::from(path));
            }
        }
        if let Some(VlcValue::Int(id)) = vars.get(OPT_SHM_ID) {
            cfg.id = *id;
        }
        if let Some(VlcValue::Int(caching)) = vars.get(OPT_LIVE_CACHING) {
            cfg.live_caching_ms = *caching;
        }

        cfg
    }
}

/// Elementary stream video format configured in `Open` (`es_format_t` / `video_format_t`).
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct ShmVideoFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub width: u16,
    pub height: u16,
    pub visible_width: u16,
    pub visible_height: u16,
    pub sar: VlcRational,
    pub frame_rate: u32,
    pub frame_rate_base: u32,
    pub bpp: u8,
}

/// Safe pure-Rust abstraction for an attached System V / shared-memory segment (`shmat`/`shmdt`).
pub trait ShmMemorySegment: Send + Sync {
    /// Total accessible byte length of the shared memory segment.
    fn len(&self) -> usize;

    /// Returns `true` when the segment has zero length.
    fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Copies exactly `dst.len()` bytes from the start of the shared memory segment.
    fn read_into(&self, dst: &mut [u8]) -> VlcResult<()>;
}

/// Thread-safe in-memory framebuffer implementing [`ShmMemorySegment`].
#[derive(Debug, Clone)]
pub struct SharedMemoryBuffer {
    data: Arc<RwLock<Vec<u8>>>,
}

impl SharedMemoryBuffer {
    /// Allocates a shared memory buffer initialized to `data`.
    pub fn new(data: Vec<u8>) -> Self {
        Self {
            data: Arc::new(RwLock::new(data)),
        }
    }

    /// Replaces or updates the framebuffer bytes in place.
    pub fn write_frame(&self, bytes: &[u8]) -> VlcResult<()> {
        let mut guard = self
            .data
            .write()
            .map_err(|_| VlcError::Generic("shared memory lock poisoned".into()))?;
        if guard.len() != bytes.len() {
            guard.resize(bytes.len(), 0);
        }
        guard.copy_from_slice(bytes);
        Ok(())
    }
}

impl ShmMemorySegment for SharedMemoryBuffer {
    fn len(&self) -> usize {
        self.data.read().map(|g| g.len()).unwrap_or(0)
    }

    fn read_into(&self, dst: &mut [u8]) -> VlcResult<()> {
        let guard = self
            .data
            .read()
            .map_err(|_| VlcError::Generic("shared memory lock poisoned".into()))?;
        if guard.len() < dst.len() {
            return Err(VlcError::Generic(format!(
                "shared memory segment truncated: expected {} bytes, got {}",
                dst.len(),
                guard.len()
            )));
        }
        dst.copy_from_slice(&guard[..dst.len()]);
        Ok(())
    }
}

/// Demux control queries handled by `Control` in `modules/access/shm.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxQuery {
    GetPosition,
    GetLength,
    GetTime,
    GetPtsDelay,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
    SetPauseState(bool),
    Unsupported(i32),
}

/// Typed reply returned by [`ShmDemux::control`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DemuxControlValue {
    Position(f32),
    Tick(VlcTick),
    Bool(bool),
    Ack,
}

/// Active backing mode of the `shm` demuxer.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ShmMode {
    File,
    Ipc,
    Closed,
}

/// Packet produced by a single `DemuxFile` / `DemuxIPC` capture tick.
#[derive(Debug, Clone, PartialEq)]
pub struct ShmDemuxPacket {
    pub pcr: VlcTick,
    pub es_id: usize,
    pub frame: VlcFrame,
}

/// Optional elementary stream output sink matching `es_out_Add`, `es_out_SetPCR`, and `es_out_Send`.
pub trait ShmEsOut {
    fn add_es(&mut self, fmt: &ShmVideoFormat) -> usize;
    fn set_pcr(&mut self, pcr: VlcTick);
    fn send(&mut self, es_id: usize, frame: VlcFrame);
}

enum ShmBacking {
    File {
        file: File,
    },
    Ipc {
        segment: Arc<dyn ShmMemorySegment>,
        length: usize,
    },
}

/// Shared memory framebuffer demuxer (`demux_sys_t` + `demux_t` state in `modules/access/shm.c`).
pub struct ShmDemux {
    backing: Option<ShmBacking>,
    format: ShmVideoFormat,
    es_id: usize,
    interval: VlcTick,
    live_caching_ms: i64,
    start_instant: Instant,
}

impl ShmDemux {
    /// Opens a file-backed framebuffer capture demuxer (`Open` in `modules/access/shm.c`).
    ///
    /// When `config.file` is `None`, System V IPC shared memory requires an attached segment
    /// via [`ShmDemux::open_with_ipc`]; calling `open` without `shm-file` validates parameters
    /// and returns an error matching the `#ifndef HAVE_SYS_SHM_H` fallback path.
    pub fn open(config: ShmConfig) -> VlcResult<Self> {
        Self::open_internal(config, None)
    }

    /// Opens either a file-backed (`shm-file`) or IPC-backed (`shm-id`) framebuffer capture demuxer.
    pub fn open_with_ipc(
        config: ShmConfig,
        segment: Arc<dyn ShmMemorySegment>,
    ) -> VlcResult<Self> {
        Self::open_internal(config, Some(segment))
    }

    fn open_internal(
        config: ShmConfig,
        ipc_segment: Option<Arc<dyn ShmMemorySegment>>,
    ) -> VlcResult<Self> {
        let (chroma, bpp) = resolve_depth(config.depth)?;

        let (width, height) = if bpp != 0 {
            if config.width < 0 || config.width > MAX_SHM_DIMENSION {
                return Err(VlcError::InvalidArg(format!(
                    "shm-width out of range (0..={MAX_SHM_DIMENSION}): {}",
                    config.width
                )));
            }
            if config.height < 0 || config.height > MAX_SHM_DIMENSION {
                return Err(VlcError::InvalidArg(format!(
                    "shm-height out of range (0..={MAX_SHM_DIMENSION}): {}",
                    config.height
                )));
            }
            (config.width as u16, config.height as u16)
        } else {
            (0_u16, 0_u16)
        };

        let backing = match config.file {
            Some(path) => {
                let file = File::open(&path).map_err(|err| {
                    VlcError::Io(format!("cannot open file {}: {err}", path.display()))
                })?;
                ShmBacking::File { file }
            }
            None => {
                let bytes_per_pixel = (bpp >> 3) as usize;
                let mem_length = (width as usize)
                    .checked_mul(height as usize)
                    .and_then(|pixels| pixels.checked_mul(bytes_per_pixel))
                    .ok_or_else(|| {
                        VlcError::Generic("shared memory frame size overflow".into())
                    })?;
                if mem_length == 0 {
                    return Err(VlcError::Generic(
                        "shared memory frame length must be non-zero".into(),
                    ));
                }
                if config.id == IPC_PRIVATE {
                    return Err(VlcError::Generic(
                        "cannot attach IPC_PRIVATE shared memory segment".into(),
                    ));
                }
                let segment = ipc_segment.ok_or_else(|| {
                    VlcError::Unsupported(format!(
                        "cannot attach segment {}: no System V shared memory provider attached",
                        config.id
                    ))
                })?;
                if segment.len() < mem_length {
                    return Err(VlcError::Generic(format!(
                        "shared memory segment {} too small: need {} bytes, got {}",
                        config.id,
                        mem_length,
                        segment.len()
                    )));
                }
                ShmBacking::Ipc {
                    segment,
                    length: mem_length,
                }
            }
        };

        let rate = config.fps;
        if !rate.is_finite() || rate <= 0.0 {
            return Err(VlcError::Generic(format!("invalid shm-fps: {rate}")));
        }

        let raw_interval = (CLOCK_FREQ as f32 / rate).round();
        if !raw_interval.is_finite() || raw_interval < 1.0 || raw_interval > i64::MAX as f32 {
            return Err(VlcError::Generic(format!(
                "invalid timer interval for shm-fps: {rate}"
            )));
        }
        let interval = raw_interval as VlcTick;
        if interval == 0 {
            return Err(VlcError::Generic("timer interval cannot be zero".into()));
        }

        let scaled_rate = 1000.0_f32 * rate;
        let frame_rate = if scaled_rate.is_finite() && scaled_rate >= 0.0 {
            scaled_rate.min(u32::MAX as f32) as u32
        } else {
            return Err(VlcError::Generic(format!("frame rate overflow: {rate}")));
        };

        let format = ShmVideoFormat {
            category: EsCategory::Video,
            codec: chroma,
            width,
            height,
            visible_width: width,
            visible_height: height,
            sar: VlcRational::new(1, 1),
            frame_rate,
            frame_rate_base: 1000,
            bpp,
        };

        Ok(Self {
            backing: Some(backing),
            format,
            es_id: 1,
            interval,
            live_caching_ms: config.live_caching_ms,
            start_instant: Instant::now(),
        })
    }

    /// Registers this demuxer's elementary stream with an [`ShmEsOut`] sink and updates `es_id`.
    pub fn attach_es_out(&mut self, out: &mut dyn ShmEsOut) -> usize {
        let id = out.add_es(&self.format);
        self.es_id = id;
        id
    }

    /// Returns the configured video elementary stream format.
    pub fn format(&self) -> &ShmVideoFormat {
        &self.format
    }

    /// Returns the frame capture timer interval in VLC ticks (`CLOCK_FREQ / fps`).
    pub fn interval(&self) -> VlcTick {
        self.interval
    }

    /// Returns the assigned elementary stream identifier.
    pub fn es_id(&self) -> usize {
        self.es_id
    }

    /// Returns the active backing mode, or [`ShmMode::Closed`] after [`ShmDemux::close`].
    pub fn mode(&self) -> ShmMode {
        match &self.backing {
            Some(ShmBacking::File { .. }) => ShmMode::File,
            Some(ShmBacking::Ipc { .. }) => ShmMode::Ipc,
            None => ShmMode::Closed,
        }
    }

    /// Returns `true` if the demuxer is still open.
    pub fn is_open(&self) -> bool {
        self.backing.is_some()
    }

    /// Handles demux control queries (`Control` in `modules/access/shm.c`).
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlValue> {
        match query {
            DemuxQuery::GetPosition => Ok(DemuxControlValue::Position(0.0)),
            DemuxQuery::GetLength | DemuxQuery::GetTime => Ok(DemuxControlValue::Tick(0)),
            DemuxQuery::GetPtsDelay => Ok(DemuxControlValue::Tick(vlc_tick_from_ms(
                self.live_caching_ms,
            ))),
            DemuxQuery::CanPause
            | DemuxQuery::CanControlPace
            | DemuxQuery::CanControlRate
            | DemuxQuery::CanSeek => Ok(DemuxControlValue::Bool(false)),
            DemuxQuery::SetPauseState(_) => Ok(DemuxControlValue::Ack),
            DemuxQuery::Unsupported(code) => {
                Err(VlcError::Generic(format!("unsupported demux query: {code}")))
            }
        }
    }

    /// Captures a single frame using `now` as both `pts` and `dts`
    /// (`DemuxFile` / `DemuxIPC` in `modules/access/shm.c`).
    ///
    /// Returns `Ok(None)` when the backing file is currently empty, matching `block_File`
    /// returning `NULL` and skipping delivery for that tick.
    pub fn demux_frame_at(&mut self, now: VlcTick) -> VlcResult<Option<ShmDemuxPacket>> {
        let backing = self
            .backing
            .as_mut()
            .ok_or_else(|| VlcError::Generic("shm demux is closed".into()))?;

        let data = match backing {
            ShmBacking::File { file } => {
                file.seek(SeekFrom::Start(0))
                    .map_err(|err| VlcError::Io(format!("shm file seek failed: {err}")))?;
                let mut buf = Vec::new();
                file.read_to_end(&mut buf)
                    .map_err(|err| VlcError::Io(format!("shm file read failed: {err}")))?;
                if buf.is_empty() {
                    return Ok(None);
                }
                buf
            }
            ShmBacking::Ipc { segment, length } => {
                let mut buf = vec![0_u8; *length];
                segment.read_into(&mut buf)?;
                buf
            }
        };

        let mut frame = VlcFrame::new(data);
        frame.pts = now;
        frame.dts = now;

        Ok(Some(ShmDemuxPacket {
            pcr: now,
            es_id: self.es_id,
            frame,
        }))
    }

    /// Captures a single frame using monotonic elapsed time since [`ShmDemux::open`].
    pub fn demux_frame(&mut self) -> VlcResult<Option<ShmDemuxPacket>> {
        let elapsed_us = self.start_instant.elapsed().as_micros();
        let now = VLC_TICK_0.saturating_add(elapsed_us.min(i64::MAX as u128) as i64);
        self.demux_frame_at(now)
    }

    /// Captures a frame at `now` and emits PCR + frame into `out` (`es_out_SetPCR` + `es_out_Send`).
    pub fn poll_into(&mut self, out: &mut dyn ShmEsOut, now: VlcTick) -> VlcResult<bool> {
        match self.demux_frame_at(now)? {
            Some(packet) => {
                out.set_pcr(packet.pcr);
                out.send(packet.es_id, packet.frame);
                Ok(true)
            }
            None => Ok(false),
        }
    }

    /// Releases the underlying file descriptor or shared memory segment (`Close` / `CloseFile` / `CloseIPC`).
    pub fn close(&mut self) {
        self.backing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    struct TestTempFile {
        path: PathBuf,
    }

    impl TestTempFile {
        fn new(name: &str, bytes: &[u8]) -> Self {
            let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "vlc_rust_shm_test_{}_{}_{}.bin",
                std::process::id(),
                seq,
                name
            ));
            fs::write(&path, bytes).expect("failed to write test shm file");
            Self { path }
        }
    }

    impl Drop for TestTempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
        }
    }

    #[derive(Default)]
    struct MockEsOut {
        pcrs: Vec<VlcTick>,
        frames: Vec<(usize, VlcFrame)>,
    }

    impl ShmEsOut for MockEsOut {
        fn add_es(&mut self, _fmt: &ShmVideoFormat) -> usize {
            7
        }

        fn set_pcr(&mut self, pcr: VlcTick) {
            self.pcrs.push(pcr);
        }

        fn send(&mut self, es_id: usize, frame: VlcFrame) {
            self.frames.push((es_id, frame));
        }
    }

    #[test]
    fn depth_mapping_matches_upstream() {
        assert_eq!(resolve_depth(32).unwrap(), (VLC_CODEC_XRGB, 32));
        assert_eq!(resolve_depth(24).unwrap(), (VLC_CODEC_RGB24, 24));
        assert_eq!(resolve_depth(16).unwrap(), (VLC_CODEC_RGB565, 16));
        assert_eq!(resolve_depth(15).unwrap(), (VLC_CODEC_RGB555, 16));
        assert_eq!(resolve_depth(8).unwrap(), (VLC_CODEC_RGB233, 8));
        assert_eq!(resolve_depth(0).unwrap(), (VLC_CODEC_XWD, 0));
        assert!(resolve_depth(12).is_err());
    }

    #[test]
    fn ipc_validation_and_frame_capture() {
        // Depth 0 (XWD) has mem.length == 0 and must be rejected for IPC mode.
        let bad_xwd = ShmConfig {
            depth: 0,
            id: 42,
            ..Default::default()
        };
        assert!(ShmDemux::open(bad_xwd).is_err());

        // IPC_PRIVATE must be rejected even when buffer size is non-zero.
        let seg = Arc::new(SharedMemoryBuffer::new(vec![0xAA; 4 * 2 * 4]));
        let priv_cfg = ShmConfig {
            depth: 32,
            width: 4,
            height: 2,
            id: IPC_PRIVATE,
            ..Default::default()
        };
        assert!(ShmDemux::open_with_ipc(priv_cfg, seg.clone()).is_err());

        let valid_cfg = ShmConfig {
            fps: 25.0,
            depth: 32,
            width: 4,
            height: 2,
            id: 1234,
            live_caching_ms: 450,
            ..Default::default()
        };
        let mut demux = ShmDemux::open_with_ipc(valid_cfg, seg.clone()).unwrap();
        assert_eq!(demux.mode(), ShmMode::Ipc);
        assert_eq!(demux.interval(), 40_000);
        assert_eq!(demux.format().codec, VLC_CODEC_XRGB);
        assert_eq!(demux.format().frame_rate, 25_000);
        assert_eq!(demux.format().frame_rate_base, 1000);

        let mut out = MockEsOut::default();
        assert_eq!(demux.attach_es_out(&mut out), 7);
        assert!(demux.poll_into(&mut out, 1_000_000).unwrap());

        seg.write_frame(&vec![0x55; 32]).unwrap();
        assert!(demux.poll_into(&mut out, 1_040_000).unwrap());

        assert_eq!(out.pcrs, vec![1_000_000, 1_040_000]);
        assert_eq!(out.frames.len(), 2);
        assert_eq!(out.frames[0].0, 7);
        assert_eq!(out.frames[0].1.data, vec![0xAA; 32]);
        assert_eq!(out.frames[1].1.data, vec![0x55; 32]);
        assert_eq!(out.frames[1].1.pts, 1_040_000);
        assert_eq!(out.frames[1].1.dts, 1_040_000);

        demux.close();
        assert_eq!(demux.mode(), ShmMode::Closed);
        assert!(!demux.is_open());
        assert!(demux.demux_frame_at(1_080_000).is_err());
    }

    #[test]
    fn file_backing_rewinds_and_reads_updates() {
        let temp = TestTempFile::new("frame", &[1, 2, 3, 4]);
        let cfg = ShmConfig {
            fps: 10.0,
            depth: 0,
            width: 800,
            height: 480,
            file: Some(temp.path.clone()),
            ..Default::default()
        };
        let mut demux = ShmDemux::open(cfg).unwrap();
        assert_eq!(demux.mode(), ShmMode::File);
        // XWD (bpp == 0) ignores width/height in format setup.
        assert_eq!(demux.format().codec, VLC_CODEC_XWD);
        assert_eq!(demux.format().width, 0);
        assert_eq!(demux.format().height, 0);

        let pkt1 = demux.demux_frame_at(500).unwrap().unwrap();
        assert_eq!(pkt1.frame.data, vec![1, 2, 3, 4]);
        assert_eq!(pkt1.frame.pts, 500);

        fs::write(&temp.path, [9, 8, 7]).unwrap();
        let pkt2 = demux.demux_frame_at(100_500).unwrap().unwrap();
        assert_eq!(pkt2.frame.data, vec![9, 8, 7]);
        assert_eq!(pkt2.pcr, 100_500);

        fs::write(&temp.path, []).unwrap();
        assert!(demux.demux_frame_at(200_500).unwrap().is_none());
    }

    #[test]
    fn control_queries_and_var_inheritance() {
        let temp = TestTempFile::new("ctrl", &[0xFF]);
        let mut vars = HashMap::new();
        vars.insert(OPT_SHM_FPS.into(), VlcValue::Float(30.0));
        vars.insert(OPT_SHM_DEPTH.into(), VlcValue::Int(24));
        vars.insert(OPT_SHM_WIDTH.into(), VlcValue::Int(640));
        vars.insert(OPT_SHM_HEIGHT.into(), VlcValue::Int(360));
        vars.insert(
            OPT_SHM_FILE.into(),
            VlcValue::String(temp.path.to_string_lossy().into_owned()),
        );
        vars.insert(OPT_LIVE_CACHING.into(), VlcValue::Int(150));

        let cfg = ShmConfig::from_vlc_vars(&vars);
        let demux = ShmDemux::open(cfg).unwrap();

        assert_eq!(
            demux.control(DemuxQuery::GetPosition).unwrap(),
            DemuxControlValue::Position(0.0)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetLength).unwrap(),
            DemuxControlValue::Tick(0)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetTime).unwrap(),
            DemuxControlValue::Tick(0)
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay).unwrap(),
            DemuxControlValue::Tick(vlc_tick_from_ms(150))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanPause).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanControlPace).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanControlRate).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek).unwrap(),
            DemuxControlValue::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxQuery::SetPauseState(true)).unwrap(),
            DemuxControlValue::Ack
        );
        assert!(demux.control(DemuxQuery::Unsupported(999)).is_err());
    }
}
