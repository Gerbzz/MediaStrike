//! Pure-Rust port of `videolan/vlc` `modules/audio_output/kai.c`
//! (K Audio Interface audio output plugin for VLC on OS/2).
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/kai.c`
//! - Copyright (C) 2010-2013 VLC authors and VideoLAN
//! - Author: KO Myung-Hun <komh@chollian.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// Preferred KAI callback frame count (`#define FRAME_SIZE 2048`).
pub const FRAME_SIZE: usize = 2048;

/// Maximum audio output advance time in VLC (`AOUT_MAX_ADVANCE_TIME`, 3 seconds).
pub const AOUT_MAX_ADVANCE_TIME: VlcTick = vlc_tick_from_sec(3);

/// Ring buffer duration in seconds (`AUDIO_BUFFER_SIZE_IN_SECONDS`).
pub const AUDIO_BUFFER_SIZE_IN_SECONDS: i64 = sec_from_vlc_tick(AOUT_MAX_ADVANCE_TIME);

/// Module descriptor metadata mirroring `vlc_module_begin()`.
pub const MODULE_SHORTNAME: &str = "KAI";
pub const MODULE_DESCRIPTION: &str = "K Audio Interface audio output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 100;

pub const KAI_AUDIO_DEVICE_OPT: &str = "kai-audio-device";
pub const KAI_AUDIO_EXCLUSIVE_MODE_OPT: &str = "kai-audio-exclusive-mode";

pub const KAI_AUDIO_DEVICES: [&str; 3] = ["auto", "dart", "uniaud"];
pub const KAI_AUDIO_DEVICE_TEXTS: [&str; 3] = ["Auto", "DART", "UNIAUD"];

/// Channel bitmask constants matching `<vlc_aout.h>`.
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Native-endian signed 16-bit PCM fourcc (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VlcFourcc::from_bytes(*b"s16b")
} else {
    VlcFourcc::from_bytes(*b"s16l")
};

/// KAI initialization modes (`KAIM_*`).
pub const KAIM_AUTO: u32 = 0;
pub const KAIM_DART: u32 = 1;
pub const KAIM_UNIAUD: u32 = 2;

/// KAI stream / format constants from `<kai.h>`.
pub const KAIT_PLAY: u32 = 0;
pub const BPS_16: u32 = 16;
pub const MCI_WAVE_FORMAT_PCM: u32 = 0x0001;

/// Handle to an opened KAI audio device (`HKAI`).
pub type Hkai = u32;

/// Typed representation of `KAIM_*` audio backend selection.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u32)]
pub enum KaiMode {
    #[default]
    Auto = KAIM_AUTO,
    Dart = KAIM_DART,
    Uniaud = KAIM_UNIAUD,
}

impl KaiMode {
    /// Parses `"kai-audio-device"` option strings (`"auto"`, `"dart"`, `"uniaud"`).
    pub fn from_option_str(s: &str) -> Self {
        match s {
            "dart" => Self::Dart,
            "uniaud" => Self::Uniaud,
            _ => Self::Auto,
        }
    }

    /// Returns the canonical option string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Dart => "dart",
            Self::Uniaud => "uniaud",
        }
    }
}

/// Audio channel layout classification (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Sample format descriptor mirroring `audio_sample_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u32,
    pub i_original_channels: u32,
    pub i_channels: u8,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u8,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            i_format: VLC_CODEC_S16N,
            i_rate: 44_100,
            i_physical_channels: AOUT_CHANS_STEREO,
            i_original_channels: AOUT_CHANS_STEREO,
            i_channels: 2,
            i_bytes_per_frame: 4,
            i_frame_length: 1,
            i_bitspersample: 16,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

/// Counts active physical channels (`aout_FormatNbChannels`).
pub const fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

/// Updates derived sample layout fields (`aout_FormatPrepare`).
pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    let channels = aout_format_nb_channels(fmt).min(u8::MAX as u32) as u8;
    fmt.i_channels = channels;
    fmt.i_bitspersample = if fmt.i_format == VLC_CODEC_S16N { 16 } else { 0 };
    fmt.i_frame_length = 1;
    let bytes_per_sample = u32::from(fmt.i_bitspersample) / 8;
    fmt.i_bytes_per_frame = u32::from(channels) * bytes_per_sample;
}

/// Converts sample count at `rate` Hz to `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((samples as i128 * CLOCK_FREQ as i128) / rate as i128) as VlcTick
}

/// KAI device specification (`KAISPEC`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct KaiSpec {
    pub us_device_index: u16,
    pub ul_type: u32,
    pub ul_bits_per_sample: u32,
    pub ul_sampling_rate: u32,
    pub ul_data_format: u32,
    pub ul_channels: u32,
    pub ul_num_buffers: u32,
    pub ul_buffer_size: u32,
    pub f_shareable: bool,
}

/// Configuration variables read by `Start()` (`kai-audio-device`, `kai-audio-exclusive-mode`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct KaiConfig {
    pub device: String,
    pub exclusive_mode: bool,
}

impl Default for KaiConfig {
    fn default() -> Self {
        Self {
            device: KAI_AUDIO_DEVICES[0].to_string(),
            exclusive_mode: false,
        }
    }
}

/// Timing report emitted to VLC's audio output core (`aout_TimingReport`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AoutTimingReport {
    pub system_ts: VlcTick,
    pub audio_pts: VlcTick,
}

/// Host sink receiving timing and drain notifications from the audio output.
pub trait AoutEventSink {
    fn timing_report(&mut self, system_ts: VlcTick, audio_pts: VlcTick);
    fn drained_report(&mut self);
}

/// Default recording sink for inspecting emitted timing and drain events.
#[derive(Debug, Default, Clone, Eq, PartialEq)]
pub struct RecordingAoutSink {
    pub timing_reports: Vec<AoutTimingReport>,
    pub drained_count: usize,
}

impl AoutEventSink for RecordingAoutSink {
    fn timing_report(&mut self, system_ts: VlcTick, audio_pts: VlcTick) {
        self.timing_reports.push(AoutTimingReport {
            system_ts,
            audio_pts,
        });
    }

    fn drained_report(&mut self) {
        self.drained_count += 1;
    }
}

/// Abstraction over OS/2 KAI driver calls (`kaiInit`, `kaiDone`, `kaiOpen`, ...).
pub trait KaiBackend {
    fn kai_init(&mut self, mode: KaiMode) -> VlcResult<()>;
    fn kai_done(&mut self);
    fn kai_open(&mut self, wanted: &KaiSpec) -> VlcResult<(KaiSpec, Hkai)>;
    fn kai_close(&mut self, hkai: Hkai) -> VlcResult<()>;
    fn kai_play(&mut self, hkai: Hkai) -> VlcResult<()>;
    fn kai_pause(&mut self, hkai: Hkai) -> VlcResult<()>;
    fn kai_resume(&mut self, hkai: Hkai) -> VlcResult<()>;
}

/// Playback lifecycle state of the simulated pure-Rust KAI backend.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum KaiDeviceState {
    Closed,
    Opened,
    Playing,
    Paused,
}

/// Pure-Rust in-memory KAI backend tracking lifecycle and negotiated parameters.
#[derive(Debug, Clone)]
pub struct SimulatedKaiBackend {
    pub initialized: bool,
    pub mode: Option<KaiMode>,
    pub active_handle: Option<Hkai>,
    pub next_handle: Hkai,
    pub device_state: KaiDeviceState,
    pub obtained_spec: Option<KaiSpec>,
    pub fail_init: bool,
    pub fail_open: bool,
    pub done_calls: usize,
    pub play_calls: usize,
}

impl Default for SimulatedKaiBackend {
    fn default() -> Self {
        Self {
            initialized: false,
            mode: None,
            active_handle: None,
            next_handle: 1,
            device_state: KaiDeviceState::Closed,
            obtained_spec: None,
            fail_init: false,
            fail_open: false,
            done_calls: 0,
            play_calls: 0,
        }
    }
}

impl KaiBackend for SimulatedKaiBackend {
    fn kai_init(&mut self, mode: KaiMode) -> VlcResult<()> {
        if self.fail_init {
            return Err(VlcError::Generic("cannot initialize KAI".to_string()));
        }
        self.initialized = true;
        self.mode = Some(mode);
        Ok(())
    }

    fn kai_done(&mut self) {
        self.initialized = false;
        self.mode = None;
        self.done_calls += 1;
    }

    fn kai_open(&mut self, wanted: &KaiSpec) -> VlcResult<(KaiSpec, Hkai)> {
        if !self.initialized || self.fail_open {
            return Err(VlcError::Generic("cannot open KAI device".to_string()));
        }
        let hkai = self.next_handle;
        self.next_handle = self.next_handle.wrapping_add(1).max(1);
        let obtained = *wanted;
        self.active_handle = Some(hkai);
        self.obtained_spec = Some(obtained);
        self.device_state = KaiDeviceState::Opened;
        Ok((obtained, hkai))
    }

    fn kai_close(&mut self, hkai: Hkai) -> VlcResult<()> {
        if self.active_handle != Some(hkai) {
            return Err(VlcError::InvalidArg("invalid HKAI handle".to_string()));
        }
        self.active_handle = None;
        self.obtained_spec = None;
        self.device_state = KaiDeviceState::Closed;
        Ok(())
    }

    fn kai_play(&mut self, hkai: Hkai) -> VlcResult<()> {
        if self.active_handle != Some(hkai) {
            return Err(VlcError::InvalidArg("invalid HKAI handle".to_string()));
        }
        self.device_state = KaiDeviceState::Playing;
        self.play_calls += 1;
        Ok(())
    }

    fn kai_pause(&mut self, hkai: Hkai) -> VlcResult<()> {
        if self.active_handle != Some(hkai) {
            return Err(VlcError::InvalidArg("invalid HKAI handle".to_string()));
        }
        self.device_state = KaiDeviceState::Paused;
        Ok(())
    }

    fn kai_resume(&mut self, hkai: Hkai) -> VlcResult<()> {
        if self.active_handle != Some(hkai) {
            return Err(VlcError::InvalidArg("invalid HKAI handle".to_string()));
        }
        self.device_state = KaiDeviceState::Playing;
        Ok(())
    }
}

/// Clock source abstraction matching `vlc_tick_now()`.
pub trait TickClock {
    fn now(&self) -> VlcTick;
}

/// Standard system clock mapped to `VlcTick`.
#[derive(Debug, Default, Copy, Clone)]
pub struct SystemTickClock;

impl TickClock for SystemTickClock {
    fn now(&self) -> VlcTick {
        let elapsed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        let us = elapsed.as_micros();
        VLC_TICK_0.saturating_add(us.min(i64::MAX as u128) as i64)
    }
}

#[derive(Debug)]
struct AudioBufferInner {
    data: Vec<u8>,
    read_pos: usize,
    write_pos: usize,
    length: usize,
    size: usize,
}

/// Thread-safe circular audio sample buffer (`audio_buffer_t`).
#[derive(Debug)]
pub struct AudioBuffer {
    inner: Mutex<AudioBufferInner>,
}

impl AudioBuffer {
    /// Allocates a new circular buffer (`CreateBuffer`).
    pub fn new(size: usize) -> VlcResult<Self> {
        if size == 0 {
            return Err(VlcError::InvalidArg(
                "audio buffer size must be non-zero".to_string(),
            ));
        }
        Ok(Self {
            inner: Mutex::new(AudioBufferInner {
                data: vec![0u8; size],
                read_pos: 0,
                write_pos: 0,
                length: 0,
                size,
            }),
        })
    }

    /// Returns the number of buffered bytes currently queued.
    pub fn len(&self) -> usize {
        self.inner.lock().map(|g| g.length).unwrap_or(0)
    }

    /// Returns true if no buffered bytes are queued.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Returns the allocated ring buffer capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.inner.lock().map(|g| g.size).unwrap_or(0)
    }

    /// Discards all buffered audio (`Flush`).
    pub fn flush(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.read_pos = g.write_pos;
            g.length = 0;
        }
    }

    /// Reads up to `out.len()` bytes from the ring buffer (`ReadBuffer`).
    pub fn read(&self, out: &mut [u8]) -> usize {
        let Ok(mut g) = self.inner.lock() else {
            return 0;
        };

        let total_len = g.length.min(out.len());
        if total_len == 0 {
            return 0;
        }

        let mut first_len = total_len;
        let mut remain_len = 0usize;
        if g.read_pos + first_len > g.size {
            first_len = g.size - g.read_pos;
            remain_len = total_len - first_len;
        }

        let rpos = g.read_pos;
        out[..first_len].copy_from_slice(&g.data[rpos..rpos + first_len]);
        if remain_len > 0 {
            out[first_len..total_len].copy_from_slice(&g.data[..remain_len]);
        }

        g.read_pos = (g.read_pos + total_len) % g.size;
        g.length -= total_len;

        total_len
    }

    /// Writes `data` into the ring buffer, growing in `delta` increments if needed (`WriteBuffer`).
    pub fn write(&self, data: &[u8], delta: usize) -> usize {
        let Ok(mut g) = self.inner.lock() else {
            return 0;
        };

        let size = data.len();
        if size == 0 {
            return 0;
        }

        if g.length + size > g.size {
            let step = delta.max(1);
            let needed = g.length + size;
            let new_size = needed.div_ceil(step) * step;

            // Linearize wrapped unread bytes before extending capacity so the FIFO remains contiguous.
            if g.length > 0 && g.read_pos >= g.write_pos {
                let mut linearized = vec![0u8; new_size];
                let tail_len = g.size - g.read_pos;
                linearized[..tail_len].copy_from_slice(&g.data[g.read_pos..g.size]);
                linearized[tail_len..g.length].copy_from_slice(&g.data[..g.write_pos]);
                g.data = linearized;
                g.read_pos = 0;
                g.write_pos = g.length;
            } else {
                g.data.resize(new_size, 0);
            }
            g.size = new_size;
        }

        let mut first_len = size;
        let mut remain_len = 0usize;
        if g.write_pos + first_len > g.size {
            first_len = g.size - g.write_pos;
            remain_len = size - first_len;
        }

        let wpos = g.write_pos;
        g.data[wpos..wpos + first_len].copy_from_slice(&data[..first_len]);
        if remain_len > 0 {
            g.data[..remain_len].copy_from_slice(&data[first_len..]);
        }

        g.write_pos = (g.write_pos + size) % g.size;
        g.length += size;

        size
    }
}

/// Private state descriptor for the KAI audio output module (`aout_sys_t`).
#[derive(Debug)]
pub struct KaiSys {
    pub buffer: Option<AudioBuffer>,
    pub hkai: Option<Hkai>,
    pub soft_gain: f32,
    pub soft_mute: bool,
    pub format: AudioSampleFormat,
    pub latency: VlcTick,
    pub first_play_date: VlcTick,
    pub last_timing_date: VlcTick,
    pub paused_date: VlcTick,
    pub draining: AtomicBool,
}

impl Default for KaiSys {
    fn default() -> Self {
        Self {
            buffer: None,
            hkai: None,
            soft_gain: 1.0,
            soft_mute: false,
            format: AudioSampleFormat::default(),
            latency: 0,
            first_play_date: VLC_TICK_INVALID,
            last_timing_date: VLC_TICK_INVALID,
            paused_date: VLC_TICK_INVALID,
            draining: AtomicBool::new(false),
        }
    }
}

/// Pure-Rust KAI audio output instance (`Open` / `Close` / `Start` / `Stop` / `Play` / ...).
pub struct KaiAudioOutput<B: KaiBackend, C: TickClock> {
    pub sys: KaiSys,
    pub backend: B,
    pub clock: C,
    pub config: KaiConfig,
    pub started: bool,
}

impl<B: KaiBackend, C: TickClock> KaiAudioOutput<B, C> {
    /// Opens the KAI audio output instance (`Open`).
    pub fn open(backend: B, clock: C, config: KaiConfig) -> Self {
        Self {
            sys: KaiSys::default(),
            backend,
            clock,
            config,
            started: false,
        }
    }

    /// Initializes and opens the KAI device for `fmt` (`Start`).
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if aout_format_nb_channels(fmt) == 0 {
            return Err(VlcError::Generic("zero audio channels".to_string()));
        }

        let kai_mode = KaiMode::from_option_str(&self.config.device);

        let mut format = *fmt;
        let mut nb_channels = aout_format_nb_channels(&format);
        if nb_channels >= 2 {
            // KAI doesn't support more than two channels.
            nb_channels = 2;
            format.i_physical_channels = AOUT_CHANS_STEREO;
        } else {
            format.i_physical_channels = AOUT_CHANS_MONO;
        }

        // Support S16 only.
        format.i_format = VLC_CODEC_S16N;
        aout_format_prepare(&mut format);

        let bytes_per_frame = format.i_bytes_per_frame;
        if bytes_per_frame == 0 || format.i_rate == 0 {
            return Err(VlcError::InvalidArg(
                "invalid sample rate or frame size".to_string(),
            ));
        }

        self.backend.kai_init(kai_mode)?;

        let ks_wanted = KaiSpec {
            us_device_index: 0,
            ul_type: KAIT_PLAY,
            ul_bits_per_sample: BPS_16,
            ul_sampling_rate: format.i_rate,
            ul_data_format: MCI_WAVE_FORMAT_PCM,
            ul_channels: nb_channels,
            ul_num_buffers: 2,
            ul_buffer_size: (FRAME_SIZE as u32) * bytes_per_frame,
            f_shareable: !self.config.exclusive_mode,
        };

        let (ks_obtained, hkai) = match self.backend.kai_open(&ks_wanted) {
            Ok(res) => res,
            Err(err) => {
                self.backend.kai_done();
                return Err(err);
            }
        };

        // Latency to play all buffers.
        let total_samples =
            (u64::from(ks_obtained.ul_buffer_size) * u64::from(ks_obtained.ul_num_buffers))
                / u64::from(bytes_per_frame);
        self.sys.latency = vlc_tick_from_samples(total_samples as i64, format.i_rate);

        format.channel_type = AudioChannelType::Bitmap;
        self.sys.format = format;
        *fmt = format;

        let buf_bytes = (AUDIO_BUFFER_SIZE_IN_SECONDS as usize)
            .saturating_mul(format.i_rate as usize)
            .saturating_mul(format.i_bytes_per_frame as usize);
        self.sys.buffer = Some(AudioBuffer::new(buf_bytes)?);
        self.sys.hkai = Some(hkai);
        self.sys.first_play_date = VLC_TICK_INVALID;
        self.sys.last_timing_date = VLC_TICK_INVALID;
        self.sys.paused_date = VLC_TICK_INVALID;
        self.sys.draining.store(false, Ordering::Relaxed);
        self.started = true;

        Ok(())
    }

    /// Queues a decoded PCM audio frame and reports timing to the sink (`Play`).
    pub fn play<S: AoutEventSink>(
        &mut self,
        block: VlcFrame,
        date: VlcTick,
        sink: &mut S,
    ) -> VlcResult<()> {
        let Some(buffer) = self.sys.buffer.as_ref() else {
            return Err(VlcError::Generic("audio buffer not initialized".to_string()));
        };
        let Some(hkai) = self.sys.hkai else {
            return Err(VlcError::Generic("KAI handle not open".to_string()));
        };

        let audio_pts = block.pts;
        let bytes_per_frame = self.sys.format.i_bytes_per_frame.max(1) as usize;
        let delay = vlc_tick_from_samples(
            (buffer.len() / bytes_per_frame) as i64,
            self.sys.format.i_rate,
        );

        let delta = (AUDIO_BUFFER_SIZE_IN_SECONDS as usize)
            .saturating_mul(self.sys.format.i_rate as usize)
            .saturating_mul(bytes_per_frame);
        buffer.write(&block.data, delta);

        if self.sys.first_play_date == VLC_TICK_INVALID {
            self.sys.first_play_date = date;
        }

        let system_ts = self.clock.now();
        if system_ts < self.sys.first_play_date {
            return Ok(());
        }

        self.backend.kai_play(hkai)?;

        if self.sys.last_timing_date == VLC_TICK_INVALID
            || system_ts - self.sys.last_timing_date >= vlc_tick_from_sec(1)
        {
            self.sys.last_timing_date = system_ts;
            sink.timing_report(system_ts + self.sys.latency + delay, audio_pts);
        }

        Ok(())
    }

    /// Stops playback, closes the KAI handle, and tears down the buffer (`Stop`).
    pub fn stop(&mut self) {
        self.sys.draining.store(false, Ordering::Relaxed);

        if let Some(hkai) = self.sys.hkai.take() {
            let _ = self.backend.kai_close(hkai);
        }
        self.backend.kai_done();
        self.sys.buffer = None;
        self.started = false;
    }

    /// Closes the KAI audio output module (`Close`).
    pub fn close(mut self) {
        if self.started {
            self.stop();
        }
    }

    /// Pauses or resumes KAI playback while keeping `first_play_date` aligned (`Pause`).
    pub fn pause(&mut self, pause: bool, date: VlcTick) -> VlcResult<()> {
        let Some(hkai) = self.sys.hkai else {
            return Err(VlcError::Generic("KAI handle not open".to_string()));
        };

        if pause {
            self.backend.kai_pause(hkai)?;
            self.sys.paused_date = date;
        } else {
            self.backend.kai_resume(hkai)?;
            if self.sys.first_play_date != VLC_TICK_INVALID
                && self.sys.paused_date != VLC_TICK_INVALID
            {
                self.sys.first_play_date -= self.sys.paused_date - date;
            }
            self.sys.paused_date = VLC_TICK_INVALID;
        }
        Ok(())
    }

    /// Flushes queued samples and resets timing state (`Flush`).
    pub fn flush(&mut self) {
        self.sys.draining.store(false, Ordering::Relaxed);
        if let Some(buffer) = self.sys.buffer.as_ref() {
            buffer.flush();
        }
        self.sys.first_play_date = VLC_TICK_INVALID;
        self.sys.last_timing_date = VLC_TICK_INVALID;
        self.sys.paused_date = VLC_TICK_INVALID;
    }

    /// Marks the stream as draining so the next empty callback triggers `drained_report` (`Drain`).
    pub fn drain(&mut self) {
        self.sys.draining.store(true, Ordering::Relaxed);
    }

    /// Updates software gain/mute state (`aout_SoftVolumeStart` integration).
    pub fn set_soft_volume(&mut self, gain: f32, mute: bool) {
        self.sys.soft_gain = gain.max(0.0);
        self.sys.soft_mute = mute;
    }

    /// Audio driver callback filling `out_buf` with queued PCM samples (`KaiCallback`).
    pub fn kai_callback<S: AoutEventSink>(&self, out_buf: &mut [u8], sink: &mut S) -> usize {
        let read_len = match self.sys.buffer.as_ref() {
            Some(buffer) => buffer.read(out_buf),
            None => 0,
        };

        if read_len < out_buf.len() {
            out_buf[read_len..].fill(0);
        }

        if self.sys.draining.load(Ordering::Relaxed) && read_len == 0 {
            self.sys.draining.store(false, Ordering::Relaxed);
            sink.drained_report();
        }

        out_buf.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct ManualClock {
        now_tick: Cell<VlcTick>,
    }

    impl ManualClock {
        fn new(initial: VlcTick) -> Self {
            Self {
                now_tick: Cell::new(initial),
            }
        }

        fn advance(&self, delta: VlcTick) {
            self.now_tick.set(self.now_tick.get() + delta);
        }
    }

    impl TickClock for ManualClock {
        fn now(&self) -> VlcTick {
            self.now_tick.get()
        }
    }

    #[test]
    fn mode_parsing_and_channel_clamping() {
        assert_eq!(KaiMode::from_option_str("auto"), KaiMode::Auto);
        assert_eq!(KaiMode::from_option_str("dart"), KaiMode::Dart);
        assert_eq!(KaiMode::from_option_str("uniaud"), KaiMode::Uniaud);
        assert_eq!(KaiMode::from_option_str("unknown"), KaiMode::Auto);

        let backend = SimulatedKaiBackend::default();
        let clock = ManualClock::new(vlc_tick_from_sec(10));
        let mut aout = KaiAudioOutput::open(
            backend,
            clock,
            KaiConfig {
                device: "dart".to_string(),
                exclusive_mode: true,
            },
        );

        let mut bad_fmt = AudioSampleFormat {
            i_physical_channels: 0,
            ..Default::default()
        };
        assert!(aout.start(&mut bad_fmt).is_err());

        // 5.0 channel mask must be clamped to stereo S16N.
        let mut surround_fmt = AudioSampleFormat {
            i_rate: 48_000,
            i_physical_channels: 0b1_1111,
            i_format: VlcFourcc::from_bytes(*b"f32l"),
            ..Default::default()
        };
        aout.start(&mut surround_fmt).unwrap();
        assert_eq!(surround_fmt.i_physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(surround_fmt.i_channels, 2);
        assert_eq!(surround_fmt.i_bytes_per_frame, 4);
        assert_eq!(surround_fmt.i_format, VLC_CODEC_S16N);
        assert_eq!(aout.backend.mode, Some(KaiMode::Dart));
        assert_eq!(aout.backend.obtained_spec.unwrap().f_shareable, false);
        aout.close();
    }

    #[test]
    fn ring_buffer_wraparound_and_enlargement() {
        let buf = AudioBuffer::new(8).unwrap();
        assert_eq!(buf.write(&[1, 2, 3, 4, 5, 6], 8), 6);

        let mut out = [0u8; 4];
        assert_eq!(buf.read(&mut out), 4);
        assert_eq!(out, [1, 2, 3, 4]);
        assert_eq!(buf.len(), 2);

        // Wrap write_pos past end of 8-byte buffer (read_pos=4, write_pos=6 -> write 4 bytes -> write_pos=2).
        assert_eq!(buf.write(&[7, 8, 9, 10], 8), 4);
        assert_eq!(buf.len(), 6);

        // Trigger enlargement while wrapped (6 + 6 > 8, delta = 8 => new_size = 16).
        assert_eq!(buf.write(&[11, 12, 13, 14, 15, 16], 8), 6);
        assert_eq!(buf.capacity(), 16);
        assert_eq!(buf.len(), 12);

        let mut drained = [0u8; 12];
        assert_eq!(buf.read(&mut drained), 12);
        assert_eq!(drained, [5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16]);
        assert!(buf.is_empty());
    }

    #[test]
    fn play_pause_flush_drain_lifecycle() {
        let backend = SimulatedKaiBackend::default();
        let clock = ManualClock::new(vlc_tick_from_sec(100));
        let mut aout = KaiAudioOutput::open(backend, clock, KaiConfig::default());
        let mut fmt = AudioSampleFormat {
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_MONO,
            ..Default::default()
        };
        aout.start(&mut fmt).unwrap();
        assert_eq!(fmt.i_channels, 1);
        assert_eq!(fmt.i_bytes_per_frame, 2);

        let mut sink = RecordingAoutSink::default();

        // First block scheduled in the future: queued without calling kai_play yet.
        let mut frame1 = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x44]);
        frame1.pts = vlc_tick_from_sec(105);
        aout.play(frame1, vlc_tick_from_sec(102), &mut sink).unwrap();
        assert_eq!(aout.backend.play_calls, 0);
        assert!(sink.timing_reports.is_empty());

        // Advance clock past first_play_date: plays and emits initial timing report.
        aout.clock.advance(vlc_tick_from_sec(3));
        let mut frame2 = VlcFrame::new(vec![0x55, 0x66]);
        frame2.pts = vlc_tick_from_sec(106);
        aout.play(frame2, vlc_tick_from_sec(103), &mut sink).unwrap();
        assert_eq!(aout.backend.play_calls, 1);
        assert_eq!(sink.timing_reports.len(), 1);

        // Pause and resume shifts first_play_date by paused duration.
        let pause_ts = vlc_tick_from_sec(103);
        let resume_ts = vlc_tick_from_sec(105);
        aout.pause(true, pause_ts).unwrap();
        assert_eq!(aout.backend.device_state, KaiDeviceState::Paused);
        aout.pause(false, resume_ts).unwrap();
        assert_eq!(aout.backend.device_state, KaiDeviceState::Playing);
        assert_eq!(aout.sys.first_play_date, vlc_tick_from_sec(104));

        // Drain and verify callback zero-pads remainder and triggers drained_report on empty read.
        aout.drain();
        let mut cb_buf = [0xffu8; 10];
        aout.kai_callback(&mut cb_buf, &mut sink);
        assert_eq!(cb_buf, [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0, 0, 0, 0]);
        assert_eq!(sink.drained_count, 0);

        aout.kai_callback(&mut cb_buf, &mut sink);
        assert_eq!(cb_buf, [0u8; 10]);
        assert_eq!(sink.drained_count, 1);

        aout.flush();
        assert_eq!(aout.sys.first_play_date, VLC_TICK_INVALID);
        aout.stop();
        assert_eq!(aout.backend.device_state, KaiDeviceState::Closed);
        assert!(!aout.backend.initialized);
    }

    #[test]
    fn start_calls_kai_done_when_open_fails() {
        let mut backend = SimulatedKaiBackend::default();
        backend.fail_open = true;
        let clock = ManualClock::new(VLC_TICK_0);
        let mut aout = KaiAudioOutput::open(backend, clock, KaiConfig::default());
        let mut fmt = AudioSampleFormat::default();

        assert!(aout.start(&mut fmt).is_err());
        assert!(!aout.backend.initialized);
        assert_eq!(aout.backend.done_calls, 1);
    }
}
