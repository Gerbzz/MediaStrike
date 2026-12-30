//! Pure-Rust port of `videolan/vlc` `modules/access/oss.c` (OSS audio input access/demux module).
//!
//! Upstream provenance:
//! - Source file: `modules/access/oss.c` (~433 LOC)
//! - Copyright (C) 2002-2009 VLC authors and VideoLAN
//! - Authors: Benjamin Pracht, Richard Hosking, Antoine Cellerier, Dennis Lou
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later) as distributed in VLC.
//!
//! This module provides a 100% safe, self-contained pure-Rust implementation of VLC's Open Sound
//! System (OSS) audio capture module: module metadata and option descriptors, OSS format and
//! capability constants, `audio_buf_info` kernel buffer accounting, device probing and parameter
//! negotiation (`AFMT_S16_LE`, stereo/mono, sample rate), pre-allocated frame reuse (`p_block`),
//! kernel-buffer-compensated PTS/DTS/PCR timestamping, input-slave catch-up demux looping, and
//! `DEMUX_*` control handling.

use std::collections::VecDeque;
use std::fmt;
use std::time::Instant;

use crate::prelude::*;

// ============================================================================
// Module metadata & option definitions (vlc_module_begin / vlc_module_end)
// ============================================================================

/// Option label for `"oss-stereo"`.
pub const STEREO_TEXT: &str = "Stereo";

/// Option long description for `"oss-stereo"`.
pub const STEREO_LONGTEXT: &str = "Capture the audio stream in stereo.";

/// Option label for `"oss-samplerate"`.
pub const SAMPLERATE_TEXT: &str = "Samplerate";

/// Option long description for `"oss-samplerate"`.
pub const SAMPLERATE_LONGTEXT: &str =
    "Samplerate of the captured audio stream, in Hz (eg: 11025, 22050, 44100, 48000)";

/// Default OSS device path (`OSS_DEFAULT`).
pub const OSS_DEFAULT: &str = "/dev/dsp";

/// Configuration prefix (`CFG_PREFIX`).
pub const CFG_PREFIX: &str = "oss-";

pub const MODULE_SHORTNAME: &str = "OSS";
pub const MODULE_DESCRIPTION: &str = "OSS input";
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_INPUT_ACCESS";
pub const MODULE_SHORTCUT: &str = "oss";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;

pub const DEFAULT_OSS_STEREO: bool = true;
pub const DEFAULT_OSS_SAMPLERATE: u32 = 48_000;
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Maximum read frame size in bytes (`6 * 1024` in `OpenAudioDevOss`).
pub const OSS_MAX_FRAME_SIZE: usize = 6 * 1024;

/// Poll timeout in milliseconds (`10` ms in `Demux`).
pub const OSS_POLL_TIMEOUT_MS: i32 = 10;

/// VLC S16LE audio FourCC (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// Descriptor mirroring `vlc_module_begin()` in `modules/access/oss.c`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssModuleDescriptor {
    pub shortname: &'static str,
    pub description: &'static str,
    pub subcategory: &'static str,
    pub shortcut: &'static str,
    pub capability: &'static str,
    pub score: i32,
    pub cfg_prefix: &'static str,
    pub default_device: &'static str,
    pub default_stereo: bool,
    pub default_samplerate: u32,
    pub stereo_text: &'static str,
    pub stereo_longtext: &'static str,
    pub samplerate_text: &'static str,
    pub samplerate_longtext: &'static str,
}

/// Returns the static VLC module descriptor for `modules/access/oss.c`.
pub const fn module_descriptor() -> OssModuleDescriptor {
    OssModuleDescriptor {
        shortname: MODULE_SHORTNAME,
        description: MODULE_DESCRIPTION,
        subcategory: MODULE_SUBCATEGORY,
        shortcut: MODULE_SHORTCUT,
        capability: MODULE_CAPABILITY,
        score: MODULE_SCORE,
        cfg_prefix: CFG_PREFIX,
        default_device: OSS_DEFAULT,
        default_stereo: DEFAULT_OSS_STEREO,
        default_samplerate: DEFAULT_OSS_SAMPLERATE,
        stereo_text: STEREO_TEXT,
        stereo_longtext: STEREO_LONGTEXT,
        samplerate_text: SAMPLERATE_TEXT,
        samplerate_longtext: SAMPLERATE_LONGTEXT,
    }
}

// ============================================================================
// OSS <sys/soundcard.h> & <poll.h> constants and structures
// ============================================================================

/// Standard OSS audio sample format bitmasks (`AFMT_*` from `<sys/soundcard.h>`).
pub const AFMT_QUERY: i32 = 0x0000_0000;
pub const AFMT_MU_LAW: i32 = 0x0000_0001;
pub const AFMT_A_LAW: i32 = 0x0000_0002;
pub const AFMT_IMA_ADPCM: i32 = 0x0000_0004;
pub const AFMT_U8: i32 = 0x0000_0008;
pub const AFMT_S16_LE: i32 = 0x0000_0010;
pub const AFMT_S16_BE: i32 = 0x0000_0020;
pub const AFMT_S8: i32 = 0x0000_0040;
pub const AFMT_U16_LE: i32 = 0x0000_0080;
pub const AFMT_U16_BE: i32 = 0x0000_0100;
pub const AFMT_MPEG: i32 = 0x0000_0200;
pub const AFMT_AC3: i32 = 0x0000_0400;

/// Standard OSS DSP capability bits (`DSP_CAP_*` from `<sys/soundcard.h>`).
pub const DSP_CAP_REVISION: u32 = 0x0000_00ff;
pub const DSP_CAP_DUPLEX: u32 = 0x0000_0100;
pub const DSP_CAP_REALTIME: u32 = 0x0000_0200;
pub const DSP_CAP_BATCH: u32 = 0x0000_0400;
pub const DSP_CAP_COPROC: u32 = 0x0000_0800;
pub const DSP_CAP_TRIGGER: u32 = 0x0000_1000;
pub const DSP_CAP_MMAP: u32 = 0x0000_2000;

/// Poll event masks (`POLLIN` / `POLLPRI` from `<poll.h>`).
pub const POLLIN: u16 = 0x0001;
pub const POLLPRI: u16 = 0x0002;

/// Pure-Rust representation of `struct buffer_t` from `modules/access/oss.c`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OssBuffer {
    pub data: Vec<u8>,
    pub length: usize,
}

impl OssBuffer {
    /// Creates an empty buffer of `length` bytes.
    pub fn new(length: usize) -> Self {
        Self {
            data: vec![0u8; length],
            length,
        }
    }
}

/// Kernel audio buffer status returned by `SNDCTL_DSP_GETISPACE` (`struct audio_buf_info`).
#[derive(Debug, Copy, Clone, Default, PartialEq, Eq)]
pub struct AudioBufInfo {
    /// Number of available fragments that can be read without blocking.
    pub fragments: i32,
    /// Total number of fragments allocated.
    pub fragstotal: i32,
    /// Size of a fragment in bytes.
    pub fragsize: i32,
    /// Number of bytes that can be read without blocking.
    pub bytes: i32,
}

// ============================================================================
// Elementary stream & demux control abstractions
// ============================================================================

/// Audio elementary stream format matching VLC's `es_format_t` setup in `OpenAudioDev`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssEsFormat {
    pub category: EsCategory,
    pub codec: VlcFourcc,
    pub channels: u8,
    pub rate: u32,
    pub bits_per_sample: u16,
    pub block_align: u16,
    pub bitrate: u32,
}

impl OssEsFormat {
    /// Constructs an `S16L` PCM audio format for the given channel mode and sample rate.
    pub fn new_s16l(stereo: bool, sample_rate: u32) -> Self {
        let channels: u8 = if stereo { 2 } else { 1 };
        let bits_per_sample: u16 = 16;
        let block_align = (channels as u16) * bits_per_sample / 8;
        let bitrate = (channels as u32)
            .saturating_mul(sample_rate)
            .saturating_mul(bits_per_sample as u32);
        Self {
            category: EsCategory::Audio,
            codec: VLC_CODEC_S16L,
            channels,
            rate: sample_rate,
            bits_per_sample,
            block_align,
            bitrate,
        }
    }
}

/// Opaque identifier returned when adding an elementary stream to an [`EsOut`].
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub u64);

/// Sink interface mirroring VLC's `es_out_t` callbacks used by `oss.c`.
pub trait EsOut {
    /// Registers a new elementary stream (`es_out_Add`).
    fn add(&mut self, fmt: OssEsFormat) -> EsOutId;

    /// Reports the current Program Clock Reference (`es_out_SetPCR`).
    fn set_pcr(&mut self, pcr: VlcTick);

    /// Sends a captured audio frame (`es_out_Send`).
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// In-memory [`EsOut`] collector useful for pipelines and unit tests.
#[derive(Debug, Clone, Default)]
pub struct MemoryEsOut {
    next_id: u64,
    pub streams: Vec<(EsOutId, OssEsFormat)>,
    pub pcrs: Vec<VlcTick>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
}

impl MemoryEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EsOut for MemoryEsOut {
    fn add(&mut self, fmt: OssEsFormat) -> EsOutId {
        self.next_id += 1;
        let id = EsOutId(self.next_id);
        self.streams.push((id, fmt));
        id
    }

    fn set_pcr(&mut self, pcr: VlcTick) {
        self.pcrs.push(pcr);
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.frames.push((id, frame));
    }
}

/// Demux control queries handled by `DemuxControl` in `modules/access/oss.c`.
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DemuxControlQuery {
    CanPause,
    CanSeek,
    CanControlPace,
    GetPtsDelay,
    GetTime,
    SetNextDemuxTime(VlcTick),
    Other(i32),
}

/// Responses returned by [`OssDemux::control`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DemuxControlReply {
    Bool(bool),
    Tick(VlcTick),
    Ack,
}

/// Result status returned by [`OssDemux::demux`].
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum DemuxStatus {
    /// `1` (`VLC_DEMUXER_SUCCESS`): frame(s) processed or poll cycle completed.
    Success,
}

/// Configuration options read via `var_Inherit*` in `DemuxOpen` and `DemuxControl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssOptions {
    /// MRL location (`p_demux->psz_location`); empty falls back to `OSS_DEFAULT` (`"/dev/dsp"`).
    pub location: Option<String>,
    /// `"oss-stereo"` (`true` by default).
    pub stereo: bool,
    /// `"oss-samplerate"` (`48000` by default).
    pub sample_rate: u32,
    /// `"live-caching"` in milliseconds (`300` ms by default).
    pub live_caching_ms: i64,
}

impl Default for OssOptions {
    fn default() -> Self {
        Self {
            location: None,
            stereo: DEFAULT_OSS_STEREO,
            sample_rate: DEFAULT_OSS_SAMPLERATE,
            live_caching_ms: DEFAULT_LIVE_CACHING_MS,
        }
    }
}

impl OssOptions {
    /// Resolves the target OSS device path using the exact fallback logic of `DemuxOpen`.
    pub fn resolved_device(&self) -> &str {
        match self.location.as_deref() {
            Some(loc) if !loc.is_empty() => loc,
            _ => OSS_DEFAULT,
        }
    }
}

// ============================================================================
// Clock abstraction (vlc_tick_now) & timestamp calculation
// ============================================================================

/// Monotonic tick clock corresponding to VLC's `vlc_tick_now()`.
pub trait TickClock {
    fn now(&self) -> VlcTick;
}

/// Real monotonic clock backed by `std::time::Instant`.
#[derive(Debug, Clone)]
pub struct MonotonicClock {
    origin: Instant,
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self::new()
    }
}

impl MonotonicClock {
    pub fn new() -> Self {
        Self {
            origin: Instant::now(),
        }
    }
}

impl TickClock for MonotonicClock {
    fn now(&self) -> VlcTick {
        let elapsed_us = self.origin.elapsed().as_micros();
        let clamped = elapsed_us.min((i64::MAX - VLC_TICK_0) as u128) as i64;
        VLC_TICK_0.saturating_add(clamped)
    }
}

/// Deterministic clock for reproducible unit testing.
#[derive(Debug, Clone)]
pub struct ManualClock {
    pub current: VlcTick,
}

impl ManualClock {
    pub const fn new(initial: VlcTick) -> Self {
        Self { current: initial }
    }

    pub fn advance(&mut self, delta: VlcTick) {
        self.current = self.current.saturating_add(delta);
    }
}

impl TickClock for ManualClock {
    fn now(&self) -> VlcTick {
        self.current
    }
}

/// Computes the buffering delay in VLC ticks matching `oss.c`:
/// `vlc_tick_from_samples(i_correct, 2 * (b_stereo ? 2 : 1) * i_sample_rate)`.
///
/// Each 16-bit sample occupies 2 bytes per channel, so `2 * channels * sample_rate`
/// is the byte rate in bytes/second.
pub fn vlc_tick_from_pcm_bytes(bytes: i64, stereo: bool, sample_rate: u32) -> VlcTick {
    let channels: i128 = if stereo { 2 } else { 1 };
    let bytes_per_sec: i128 = 2 * channels * (sample_rate as i128);
    if bytes_per_sec <= 0 {
        return 0;
    }
    let ticks = (bytes as i128) * (CLOCK_FREQ as i128) / bytes_per_sec;
    ticks.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
}

// ============================================================================
// OSS device backend abstraction (safe replacement for open/ioctl/poll/read)
// ============================================================================

/// Outcome of polling the OSS file descriptor (`poll(&fd, 1, 10)`).
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
pub enum OssPollOutcome {
    /// Timed out with no events (`poll` returned `0`).
    Timeout,
    /// Interrupted by signal (`errno == EINTR`).
    Interrupted,
    /// Ready events (`revents` bitmask, e.g., `POLLIN | POLLPRI`).
    Ready(u16),
}

/// Safe device abstraction mirroring the POSIX/OSS syscalls used in `modules/access/oss.c`.
pub trait OssDevice {
    /// Opens the OSS device read-only and non-blocking (`vlc_open(path, O_RDONLY | O_NONBLOCK)`).
    /// Returns a non-negative descriptor handle on success.
    fn open(&mut self, device_path: &str) -> VlcResult<i32>;

    /// Closes an open descriptor handle (`vlc_close`).
    fn close(&mut self, fd: i32);

    /// Probes OSS audio capabilities (`ioctl(fd, SNDCTL_DSP_GETCAPS, &caps)`).
    fn get_caps(&mut self, fd: i32) -> VlcResult<u32>;

    /// Negotiates the sample format (`ioctl(fd, SNDCTL_DSP_SETFMT, &fmt)`), returning the
    /// format actually selected by the driver.
    fn set_format(&mut self, fd: i32, format: i32) -> VlcResult<i32>;

    /// Negotiates mono/stereo mode (`ioctl(fd, SNDCTL_DSP_STEREO, &stereo)`), returning the
    /// mode actually selected by the driver.
    fn set_stereo(&mut self, fd: i32, stereo: bool) -> VlcResult<bool>;

    /// Negotiates sample rate (`ioctl(fd, SNDCTL_DSP_SPEED, &rate)`), returning the rate
    /// actually selected by the driver.
    fn set_speed(&mut self, fd: i32, sample_rate: u32) -> VlcResult<u32>;

    /// Polls the descriptor for `POLLIN | POLLPRI` up to `timeout_ms`.
    fn poll(&mut self, fd: i32, events: u16, timeout_ms: i32) -> VlcResult<OssPollOutcome>;

    /// Reads up to `buf.len()` bytes from the device (`read(fd, buf, len)`).
    /// Returning `0` indicates no data currently available (`<= 0` in `GrabAudio`).
    fn read(&mut self, fd: i32, buf: &mut [u8]) -> VlcResult<usize>;

    /// Queries kernel input buffer fill (`ioctl(fd, SNDCTL_DSP_GETISPACE, &buf_info)`).
    fn get_ispace(&mut self, fd: i32) -> VlcResult<AudioBufInfo>;
}

/// Scripted or in-memory [`OssDevice`] implementation for deterministic pure-Rust tests.
#[derive(Debug, Clone)]
pub struct MemoryOssDevice {
    pub allowed_device: Option<String>,
    pub is_audio_device: bool,
    pub caps: u32,
    pub supported_formats: Vec<i32>,
    pub negotiated_format_override: Option<i32>,
    pub force_mono: bool,
    pub negotiated_rate_override: Option<u32>,
    pub open_count: usize,
    pub close_count: usize,
    pub is_open: bool,
    pub active_fd: i32,
    pub configured_format: Option<i32>,
    pub configured_stereo: Option<bool>,
    pub configured_rate: Option<u32>,
    pub poll_script: VecDeque<OssPollOutcome>,
    pub read_chunks: VecDeque<Vec<u8>>,
    pub ispace_bytes: Option<i32>,
}

impl Default for MemoryOssDevice {
    fn default() -> Self {
        Self {
            allowed_device: None,
            is_audio_device: true,
            caps: DSP_CAP_REALTIME | DSP_CAP_DUPLEX,
            supported_formats: vec![AFMT_S16_LE],
            negotiated_format_override: None,
            force_mono: false,
            negotiated_rate_override: None,
            open_count: 0,
            close_count: 0,
            is_open: false,
            active_fd: -1,
            configured_format: None,
            configured_stereo: None,
            configured_rate: None,
            poll_script: VecDeque::new(),
            read_chunks: VecDeque::new(),
            ispace_bytes: Some(0),
        }
    }
}

impl MemoryOssDevice {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push_audio_chunk(&mut self, data: Vec<u8>) {
        self.read_chunks.push_back(data);
        self.poll_script.push_back(OssPollOutcome::Ready(POLLIN));
    }

    fn validate_fd(&self, fd: i32) -> VlcResult<()> {
        if !self.is_open || fd < 0 || fd != self.active_fd {
            return Err(VlcError::Io("invalid OSS file descriptor".to_owned()));
        }
        Ok(())
    }
}

impl OssDevice for MemoryOssDevice {
    fn open(&mut self, device_path: &str) -> VlcResult<i32> {
        if let Some(expected) = &self.allowed_device {
            if expected != device_path {
                return Err(VlcError::NotFound(format!(
                    "cannot open device '{device_path}'"
                )));
            }
        }
        self.open_count += 1;
        self.is_open = true;
        self.active_fd = self.open_count as i32 + 2;
        Ok(self.active_fd)
    }

    fn close(&mut self, fd: i32) {
        if self.is_open && fd == self.active_fd {
            self.is_open = false;
            self.active_fd = -1;
            self.close_count += 1;
        }
    }

    fn get_caps(&mut self, fd: i32) -> VlcResult<u32> {
        self.validate_fd(fd)?;
        if !self.is_audio_device {
            return Err(VlcError::Io("ENOTTY: not an OSS audio device".to_owned()));
        }
        Ok(self.caps)
    }

    fn set_format(&mut self, fd: i32, format: i32) -> VlcResult<i32> {
        self.validate_fd(fd)?;
        if let Some(forced) = self.negotiated_format_override {
            self.configured_format = Some(forced);
            return Ok(forced);
        }
        if !self.supported_formats.contains(&format) {
            return Err(VlcError::Unsupported(format!(
                "unsupported OSS sample format 0x{format:x}"
            )));
        }
        self.configured_format = Some(format);
        Ok(format)
    }

    fn set_stereo(&mut self, fd: i32, stereo: bool) -> VlcResult<bool> {
        self.validate_fd(fd)?;
        let actual = if self.force_mono { false } else { stereo };
        self.configured_stereo = Some(actual);
        Ok(actual)
    }

    fn set_speed(&mut self, fd: i32, sample_rate: u32) -> VlcResult<u32> {
        self.validate_fd(fd)?;
        if sample_rate == 0 {
            return Err(VlcError::InvalidArg("sample rate must be > 0".to_owned()));
        }
        let actual = self.negotiated_rate_override.unwrap_or(sample_rate);
        self.configured_rate = Some(actual);
        Ok(actual)
    }

    fn poll(&mut self, fd: i32, events: u16, _timeout_ms: i32) -> VlcResult<OssPollOutcome> {
        self.validate_fd(fd)?;
        match self.poll_script.pop_front() {
            Some(OssPollOutcome::Ready(revents)) => {
                if (revents & events) != 0 {
                    Ok(OssPollOutcome::Ready(revents & events))
                } else {
                    Ok(OssPollOutcome::Timeout)
                }
            }
            Some(other) => Ok(other),
            None => {
                if !self.read_chunks.is_empty() && (events & POLLIN) != 0 {
                    Ok(OssPollOutcome::Ready(POLLIN))
                } else {
                    Ok(OssPollOutcome::Timeout)
                }
            }
        }
    }

    fn read(&mut self, fd: i32, buf: &mut [u8]) -> VlcResult<usize> {
        self.validate_fd(fd)?;
        let Some(chunk) = self.read_chunks.front_mut() else {
            return Ok(0);
        };
        let n = chunk.len().min(buf.len());
        buf[..n].copy_from_slice(&chunk[..n]);
        if n == chunk.len() {
            self.read_chunks.pop_front();
        } else {
            chunk.drain(..n);
        }
        Ok(n)
    }

    fn get_ispace(&mut self, fd: i32) -> VlcResult<AudioBufInfo> {
        self.validate_fd(fd)?;
        let Some(bytes) = self.ispace_bytes else {
            return Err(VlcError::Unsupported(
                "SNDCTL_DSP_GETISPACE unsupported".to_owned(),
            ));
        };
        Ok(AudioBufInfo {
            fragments: 1,
            fragstotal: 4,
            fragsize: OSS_MAX_FRAME_SIZE as i32,
            bytes,
        })
    }
}

// ============================================================================
// Demux state & lifecycle (DemuxOpen / DemuxClose / DemuxControl / Demux)
// ============================================================================

/// Diagnostic log entry emitted during OSS probe/open/capture operations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OssLogLevel {
    Debug,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OssLogRecord {
    pub level: OssLogLevel,
    pub message: String,
}

impl fmt::Display for OssLogRecord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tag = match self.level {
            OssLogLevel::Debug => "dbg",
            OssLogLevel::Warn => "warn",
            OssLogLevel::Error => "err",
        };
        write!(f, "[{tag}] {}", self.message)
    }
}

/// Internal state mirroring `demux_sys_t` in `modules/access/oss.c`.
#[derive(Debug, Clone)]
pub struct OssDemuxState {
    pub device: String,
    pub fd: i32,
    pub sample_rate: u32,
    pub stereo: bool,
    pub max_frame_size: usize,
    pub pending_block: Option<VlcFrame>,
    pub es_id: Option<EsOutId>,
    pub next_demux_date: VlcTick,
    pub live_caching_ms: i64,
}

/// Pure-Rust OSS access/demux instance corresponding to `demux_t` + `demux_sys_t`.
pub struct OssDemux<D: OssDevice, C: TickClock> {
    dev: D,
    clock: C,
    sys: OssDemuxState,
    closed: bool,
    pub logs: Vec<OssLogRecord>,
}

impl<D: OssDevice, C: TickClock> OssDemux<D, C> {
    fn log(logs: &mut Vec<OssLogRecord>, level: OssLogLevel, message: String) {
        logs.push(OssLogRecord { level, message });
    }

    /// Opens and initializes the OSS demux module (`DemuxOpen` in `modules/access/oss.c`).
    pub fn open<E: EsOut>(
        mut dev: D,
        clock: C,
        out: Option<&mut E>,
        options: OssOptions,
    ) -> VlcResult<Self> {
        let Some(es_out) = out else {
            return Err(VlcError::Generic("missing es_out".to_owned()));
        };

        let device = options.resolved_device().to_owned();
        let mut sys = OssDemuxState {
            device,
            fd: -1,
            sample_rate: options.sample_rate,
            stereo: options.stereo,
            max_frame_size: 0,
            pending_block: None,
            es_id: None,
            next_demux_date: -1,
            live_caching_ms: options.live_caching_ms,
        };
        let mut logs = Vec::new();

        if Self::find_main_device(&mut dev, &mut sys, es_out, &mut logs).is_err() {
            if sys.fd >= 0 {
                dev.close(sys.fd);
                sys.fd = -1;
            }
            sys.pending_block = None;
            return Err(VlcError::Generic(format!(
                "cannot initialize OSS device '{}'",
                sys.device
            )));
        }

        Ok(Self {
            dev,
            clock,
            sys,
            closed: false,
            logs,
        })
    }

    /// Returns a read-only reference to the internal `demux_sys_t` state.
    pub fn state(&self) -> &OssDemuxState {
        &self.sys
    }

    /// Returns a reference to the underlying device backend.
    pub fn device(&self) -> &D {
        &self.dev
    }

    /// Returns a mutable reference to the underlying device backend.
    pub fn device_mut(&mut self) -> &mut D {
        &mut self.dev
    }

    /// Returns a reference to the clock.
    pub fn clock(&self) -> &C {
        &self.clock
    }

    /// Returns a mutable reference to the clock.
    pub fn clock_mut(&mut self) -> &mut C {
        &mut self.clock
    }

    /// Probes and opens the main OSS audio device (`FindMainDevice`).
    fn find_main_device<E: EsOut>(
        dev: &mut D,
        sys: &mut OssDemuxState,
        es_out: &mut E,
        logs: &mut Vec<OssLogRecord>,
    ) -> VlcResult<()> {
        Self::log(
            logs,
            OssLogLevel::Debug,
            format!("opening device '{}'", sys.device),
        );

        if Self::probe_audio_dev_oss(dev, &sys.device, logs) {
            Self::log(
                logs,
                OssLogLevel::Debug,
                format!("'{}' is an audio device", sys.device),
            );
            if let Ok(fd) = Self::open_audio_dev(dev, sys, es_out, logs) {
                sys.fd = fd;
            }
        }

        if sys.fd < 0 {
            return Err(VlcError::Generic(format!(
                "failed to open OSS audio device '{}'",
                sys.device
            )));
        }
        Ok(())
    }

    /// Probes whether `device_path` is a valid OSS audio device (`ProbeAudioDevOss`).
    pub fn probe_audio_dev_oss(
        dev: &mut D,
        device_path: &str,
        logs: &mut Vec<OssLogRecord>,
    ) -> bool {
        let fd = match dev.open(device_path) {
            Ok(fd) if fd >= 0 => fd,
            Ok(_) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot open device {device_path} for OSS audio (invalid fd)"),
                );
                return false;
            }
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot open device {device_path} for OSS audio ({err})"),
                );
                return false;
            }
        };

        let result = match dev.get_caps(fd) {
            Ok(_caps) => true,
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot get audio caps ({err})"),
                );
                false
            }
        };

        dev.close(fd);
        result
    }

    /// Opens and configures the OSS audio device parameters (`OpenAudioDevOss`).
    fn open_audio_dev_oss(
        dev: &mut D,
        sys: &mut OssDemuxState,
        logs: &mut Vec<OssLogRecord>,
    ) -> VlcResult<i32> {
        let fd = match dev.open(&sys.device) {
            Ok(fd) if fd >= 0 => fd,
            Ok(_) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    "cannot open OSS audio device (invalid fd)".to_owned(),
                );
                return Err(VlcError::Io("invalid fd".to_owned()));
            }
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot open OSS audio device ({err})"),
                );
                return Err(err);
            }
        };

        let fmt_res = dev.set_format(fd, AFMT_S16_LE);
        match fmt_res {
            Ok(actual) if actual == AFMT_S16_LE => {}
            Ok(actual) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!(
                        "cannot set audio format (16b little endian) (got 0x{actual:x})"
                    ),
                );
                dev.close(fd);
                return Err(VlcError::Unsupported(
                    "OSS device rejected AFMT_S16_LE".to_owned(),
                ));
            }
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot set audio format (16b little endian) ({err})"),
                );
                dev.close(fd);
                return Err(err);
            }
        }

        match dev.set_stereo(fd, sys.stereo) {
            Ok(actual_stereo) => sys.stereo = actual_stereo,
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot set audio channels count ({err})"),
                );
                dev.close(fd);
                return Err(err);
            }
        }

        match dev.set_speed(fd, sys.sample_rate) {
            Ok(actual_rate) => sys.sample_rate = actual_rate,
            Err(err) => {
                Self::log(
                    logs,
                    OssLogLevel::Error,
                    format!("cannot set audio sample rate ({err})"),
                );
                dev.close(fd);
                return Err(err);
            }
        }

        sys.max_frame_size = OSS_MAX_FRAME_SIZE;
        Ok(fd)
    }

    /// Opens the OSS device and creates the audio elementary stream (`OpenAudioDev`).
    fn open_audio_dev<E: EsOut>(
        dev: &mut D,
        sys: &mut OssDemuxState,
        es_out: &mut E,
        logs: &mut Vec<OssLogRecord>,
    ) -> VlcResult<i32> {
        let fd = Self::open_audio_dev_oss(dev, sys, logs)?;

        Self::log(
            logs,
            OssLogLevel::Debug,
            format!(
                "opened adev=`{}' {} {}Hz",
                sys.device,
                if sys.stereo { "stereo" } else { "mono" },
                sys.sample_rate
            ),
        );

        let fmt = OssEsFormat::new_s16l(sys.stereo, sys.sample_rate);
        Self::log(
            logs,
            OssLogLevel::Debug,
            format!("new audio es {} channels {}Hz", fmt.channels, fmt.rate),
        );

        sys.es_id = Some(es_out.add(fmt));
        Ok(fd)
    }

    /// Handles demux control queries (`DemuxControl` in `modules/access/oss.c`).
    pub fn control(&mut self, query: DemuxControlQuery) -> VlcResult<DemuxControlReply> {
        match query {
            DemuxControlQuery::CanPause
            | DemuxControlQuery::CanSeek
            | DemuxControlQuery::CanControlPace => Ok(DemuxControlReply::Bool(false)),
            DemuxControlQuery::GetPtsDelay => {
                Ok(DemuxControlReply::Tick(vlc_tick_from_ms(self.sys.live_caching_ms)))
            }
            DemuxControlQuery::GetTime => Ok(DemuxControlReply::Tick(self.clock.now())),
            DemuxControlQuery::SetNextDemuxTime(date) => {
                self.sys.next_demux_date = date;
                Ok(DemuxControlReply::Ack)
            }
            DemuxControlQuery::Other(code) => Err(VlcError::Unsupported(format!(
                "unsupported demux control query {code}"
            ))),
        }
    }

    /// Grabs a single audio frame from the OSS device (`GrabAudio` in `modules/access/oss.c`).
    ///
    /// Reuses `sys.pending_block` across empty reads so buffers are not reallocated unnecessarily.
    pub fn grab_audio(&mut self) -> Option<VlcFrame> {
        if self.closed || self.sys.fd < 0 {
            return None;
        }

        let mut frame = match self.sys.pending_block.take() {
            Some(mut cached) => {
                cached.data.resize(self.sys.max_frame_size, 0);
                cached
            }
            None => VlcFrame::new(vec![0u8; self.sys.max_frame_size]),
        };

        let bytes_read = match self.dev.read(self.sys.fd, &mut frame.data) {
            Ok(n) if n > 0 => n,
            _ => {
                self.sys.pending_block = Some(frame);
                return None;
            }
        };

        frame.data.truncate(bytes_read);
        let bytes_per_sample = 2 * if self.sys.stereo { 2 } else { 1 };
        frame.nb_samples = (bytes_read / bytes_per_sample) as u32;

        // Correct the date because of kernel buffering.
        let mut i_correct = bytes_read as i64;
        if let Ok(buf_info) = self.dev.get_ispace(self.sys.fd) {
            i_correct = i_correct.saturating_add(buf_info.bytes as i64);
        }

        let delay = vlc_tick_from_pcm_bytes(i_correct, self.sys.stereo, self.sys.sample_rate);
        let pts = self.clock.now().saturating_sub(delay);
        frame.pts = pts;
        frame.dts = pts;

        Some(frame)
    }

    /// Polls and emits audio frames to `es_out` (`Demux` in `modules/access/oss.c`).
    ///
    /// Matches upstream's `do { ... } while( p_block && i_next_demux_date > 0 && p_block->i_pts < i_next_demux_date )`
    /// catch-up behavior for `oss://` as an `input-slave`.
    pub fn demux<E: EsOut>(&mut self, es_out: &mut E) -> DemuxStatus {
        let Some(es_id) = self.sys.es_id else {
            return DemuxStatus::Success;
        };
        if self.closed || self.sys.fd < 0 {
            return DemuxStatus::Success;
        }

        let mut pending: Option<VlcFrame> = None;

        loop {
            if let Some(frame) = pending.take() {
                es_out.send(es_id, frame);
            }

            match self
                .dev
                .poll(self.sys.fd, POLLIN | POLLPRI, OSS_POLL_TIMEOUT_MS)
            {
                Ok(OssPollOutcome::Ready(revents)) if (revents & (POLLIN | POLLPRI)) != 0 => {
                    pending = self.grab_audio();
                    if let Some(ref frame) = pending {
                        es_out.set_pcr(frame.pts);
                    }
                }
                Ok(OssPollOutcome::Interrupted) => {
                    // In upstream `oss.c`: `if( errno == EINTR ) continue;` at the end of `do..while`
                    // evaluates `p_block && ...` where `p_block` is NULL, exiting the loop.
                    break;
                }
                Ok(_) | Err(_) => {
                    break;
                }
            }

            let should_continue = match pending.as_ref() {
                Some(frame) => {
                    self.sys.next_demux_date > 0 && frame.pts < self.sys.next_demux_date
                }
                None => false,
            };
            if !should_continue {
                break;
            }
        }

        if let Some(frame) = pending {
            es_out.send(es_id, frame);
        }

        DemuxStatus::Success
    }

    /// Closes the OSS device and releases cached frame resources (`DemuxClose`).
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        if self.sys.fd >= 0 {
            self.dev.close(self.sys.fd);
            self.sys.fd = -1;
        }
        self.sys.pending_block = None;
    }
}

impl<D: OssDevice, C: TickClock> Drop for OssDemux<D, C> {
    fn drop(&mut self) {
        self.close();
    }
}

// ============================================================================
// Unit tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_descriptor_and_option_defaults() {
        let desc = module_descriptor();
        assert_eq!(desc.shortname, "OSS");
        assert_eq!(desc.description, "OSS input");
        assert_eq!(desc.shortcut, "oss");
        assert_eq!(desc.capability, "access");
        assert_eq!(desc.default_device, "/dev/dsp");
        assert!(desc.default_stereo);
        assert_eq!(desc.default_samplerate, 48_000);

        let default_opts = OssOptions::default();
        assert_eq!(default_opts.resolved_device(), "/dev/dsp");

        let empty_loc = OssOptions {
            location: Some(String::new()),
            ..Default::default()
        };
        assert_eq!(empty_loc.resolved_device(), "/dev/dsp");

        let custom_loc = OssOptions {
            location: Some("/dev/dsp1".to_owned()),
            ..Default::default()
        };
        assert_eq!(custom_loc.resolved_device(), "/dev/dsp1");
    }

    #[test]
    fn open_probe_rejects_non_audio_or_missing_es_out() {
        let mut es_out = MemoryEsOut::new();
        let mut non_audio = MemoryOssDevice::new();
        non_audio.is_audio_device = false;

        let err = OssDemux::open(
            non_audio,
            ManualClock::new(VLC_TICK_0),
            Some(&mut es_out),
            OssOptions::default(),
        )
        .err()
        .expect("non-audio device must fail probe");
        assert!(matches!(err, VlcError::Generic(_)));
        assert!(es_out.streams.is_empty());

        let missing_out = OssDemux::open(
            MemoryOssDevice::new(),
            ManualClock::new(VLC_TICK_0),
            None::<&mut MemoryEsOut>,
            OssOptions::default(),
        );
        assert!(missing_out.is_err());
    }

    #[test]
    fn open_negotiates_device_creates_es_and_handles_controls() {
        let mut dev = MemoryOssDevice::new();
        dev.force_mono = true;
        dev.negotiated_rate_override = Some(44_100);

        let mut es_out = MemoryEsOut::new();
        let clock = ManualClock::new(vlc_tick_from_sec(12));
        let mut demux = OssDemux::open(
            dev,
            clock,
            Some(&mut es_out),
            OssOptions {
                location: Some("/dev/dsp2".to_owned()),
                stereo: true,
                sample_rate: 48_000,
                live_caching_ms: 250,
            },
        )
        .expect("OSS demux should open");

        assert_eq!(demux.state().device, "/dev/dsp2");
        assert!(!demux.state().stereo);
        assert_eq!(demux.state().sample_rate, 44_100);
        assert_eq!(demux.state().max_frame_size, 6144);
        assert_eq!(demux.state().next_demux_date, -1);

        assert_eq!(es_out.streams.len(), 1);
        let (_, ref fmt) = es_out.streams[0];
        assert_eq!(fmt.category, EsCategory::Audio);
        assert_eq!(fmt.codec, VLC_CODEC_S16L);
        assert_eq!(fmt.channels, 1);
        assert_eq!(fmt.rate, 44_100);
        assert_eq!(fmt.bits_per_sample, 16);
        assert_eq!(fmt.block_align, 2);
        assert_eq!(fmt.bitrate, 44_100 * 16);

        assert_eq!(
            demux.control(DemuxControlQuery::CanPause).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::CanSeek).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::CanControlPace).unwrap(),
            DemuxControlReply::Bool(false)
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetPtsDelay).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_ms(250))
        );
        assert_eq!(
            demux.control(DemuxControlQuery::GetTime).unwrap(),
            DemuxControlReply::Tick(vlc_tick_from_sec(12))
        );
        assert!(demux.control(DemuxControlQuery::Other(999)).is_err());

        demux.close();
        assert!(!demux.device().is_open);
        assert_eq!(demux.device().close_count, 2); // 1 from probe + 1 from DemuxClose
    }

    #[test]
    fn grab_audio_and_demux_timestamping_and_pending_block_reuse() {
        let mut dev = MemoryOssDevice::new();
        // 48000 Hz stereo S16L => 192,000 bytes/sec => 1920 bytes = 10 ms = 10_000 ticks.
        dev.ispace_bytes = Some(1920);
        dev.poll_script.push_back(OssPollOutcome::Ready(POLLIN));
        // No chunk queued for first read -> tests pending_block caching on 0-byte read.

        let mut es_out = MemoryEsOut::new();
        let now = vlc_tick_from_sec(100);
        let mut demux = OssDemux::open(
            dev,
            ManualClock::new(now),
            Some(&mut es_out),
            OssOptions::default(),
        )
        .expect("OSS demux should open");

        assert_eq!(demux.demux(&mut es_out), DemuxStatus::Success);
        assert!(demux.state().pending_block.is_some());
        assert!(es_out.frames.is_empty());
        assert!(es_out.pcrs.is_empty());

        // Now push 1920 bytes (10 ms) + 1920 bytes in kernel buffer (10 ms) = 20 ms total delay.
        demux.device_mut().push_audio_chunk(vec![0x55u8; 1920]);
        assert_eq!(demux.demux(&mut es_out), DemuxStatus::Success);
        assert!(demux.state().pending_block.is_none());
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.pcrs.len(), 1);

        let expected_pts = now - vlc_tick_from_ms(20);
        assert_eq!(es_out.pcrs[0], expected_pts);
        assert_eq!(es_out.frames[0].1.pts, expected_pts);
        assert_eq!(es_out.frames[0].1.dts, expected_pts);
        assert_eq!(es_out.frames[0].1.data.len(), 1920);
        assert_eq!(es_out.frames[0].1.nb_samples, 480);
    }

    #[test]
    fn demux_catches_up_to_next_demux_date_for_input_slave() {
        let mut dev = MemoryOssDevice::new();
        dev.ispace_bytes = Some(0);
        dev.push_audio_chunk(vec![1u8; 1920]);
        dev.push_audio_chunk(vec![2u8; 1920]);
        dev.push_audio_chunk(vec![3u8; 1920]);

        let mut es_out = MemoryEsOut::new();
        let t0 = vlc_tick_from_sec(10);
        let mut demux = OssDemux::open(
            dev,
            ManualClock::new(t0),
            Some(&mut es_out),
            OssOptions::default(),
        )
        .expect("OSS demux should open");

        // Set next_demux_date to t0 - 5ms; each 1920-byte frame at t0 has pts = t0 - 10ms
        // (< next_demux_date), so demux() drains all 3 queued frames until poll times out.
        demux
            .control(DemuxControlQuery::SetNextDemuxTime(t0 - vlc_tick_from_ms(5)))
            .unwrap();

        assert_eq!(demux.demux(&mut es_out), DemuxStatus::Success);
        assert_eq!(es_out.frames.len(), 3);
        assert_eq!(es_out.pcrs.len(), 3);
    }
}
