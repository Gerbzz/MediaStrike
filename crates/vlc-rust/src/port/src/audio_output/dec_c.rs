//! Audio output API towards decoders.
//!
//! Pure-Rust port of `videolan/vlc` `src/audio_output/dec.c`.
//!
//! Upstream provenance:
//! - File: `src/audio_output/dec.c`
//! - Copyright (C) 2002-2019 VLC authors, VideoLAN and Videolabs SAS
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, AtomicU8, Ordering};
use std::sync::Mutex;

use crate::prelude::*;

/// Frame flag indicating a PTS discontinuity (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Bit shift for core-private frame flags (`BLOCK_FLAG_CORE_PRIVATE_SHIFT`).
pub const BLOCK_FLAG_CORE_PRIVATE_SHIFT: u32 = 16;

/// Core-private flag marking a frame that has already passed through audio filters
/// (`BLOCK_FLAG_CORE_PRIVATE_FILTERED`).
pub const BLOCK_FLAG_CORE_PRIVATE_FILTERED: u32 = 1 << BLOCK_FLAG_CORE_PRIVATE_SHIFT;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Maximum number of unmapped input channels (`INPUT_CHAN_MAX`).
pub const INPUT_CHAN_MAX: usize = 64;

/// Minimum supported audio sample rate in Hz.
pub const AOUT_MIN_SAMPLE_RATE: u32 = 4_000;

/// Maximum supported audio sample rate in Hz.
pub const AOUT_MAX_SAMPLE_RATE: u32 = 768_000;

/// Maximum advance of actual audio playback time to coded PTS before downsampling (`AOUT_MAX_PTS_ADVANCE`).
pub const AOUT_MAX_PTS_ADVANCE: VlcTick = vlc_tick_from_ms(40);

/// Maximum delay of actual audio playback time from coded PTS before upsampling (`AOUT_MAX_PTS_DELAY`).
pub const AOUT_MAX_PTS_DELAY: VlcTick = vlc_tick_from_ms(60);

/// Restart flag: rebuild audio filter pipeline (`AOUT_RESTART_FILTERS`).
pub const AOUT_RESTART_FILTERS: u8 = 0x1;

/// Restart flag: reopen audio output and filter pipeline (`AOUT_RESTART_OUTPUT`).
pub const AOUT_RESTART_OUTPUT: u8 = AOUT_RESTART_FILTERS | 0x2;

/// Restart flag: reopen output and notify decoder of format change (`AOUT_RESTART_OUTPUT_DEC`).
pub const AOUT_RESTART_OUTPUT_DEC: u8 = AOUT_RESTART_OUTPUT | 0x4;

/// Return code constant matching `AOUT_DEC_SUCCESS`.
pub const AOUT_DEC_SUCCESS: i32 = 0;

/// Return code constant matching `AOUT_DEC_CHANGED`.
pub const AOUT_DEC_CHANGED: i32 = 1;

/// Return code constant matching `AOUT_DEC_FAILED`.
pub const AOUT_DEC_FAILED: i32 = -1;

/// Convert a sample count at `samp_rate` Hz into `VlcTick` (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        0
    } else {
        CLOCK_FREQ.saturating_mul(samples) / (samp_rate as i64)
    }
}

/// Convert a `VlcTick` duration into a sample count at `samp_rate` Hz (`samples_from_vlc_tick`).
pub const fn samples_from_vlc_tick(tick: VlcTick, samp_rate: u32) -> i64 {
    tick.saturating_mul(samp_rate as i64) / CLOCK_FREQ
}

/// Status returned by `vlc_aout_stream_Play` (`AOUT_DEC_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
pub enum AoutDecStatus {
    /// Frame processed successfully.
    Success = AOUT_DEC_SUCCESS,
    /// Output format changed; decoder may re-negotiate codec.
    Changed = AOUT_DEC_CHANGED,
    /// Audio output pipeline failed unrecoverably.
    Failed = AOUT_DEC_FAILED,
}

/// Resampling drift-correction direction (`AOUT_RESAMPLING_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum ResamplingMode {
    /// No active drift-correction resampling.
    #[default]
    None = 0,
    /// Playback is late; upsampling to catch up.
    Up = 1,
    /// Playback is early; downsampling to slow down.
    Down = 2,
}

/// Audio channel layout classification (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    /// Standard speaker bitmap (`i_physical_channels`).
    #[default]
    Bitmap,
    /// Ambisonics channels.
    Ambisonics,
}

/// Audio sample format descriptor (`audio_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    /// Sample or compressed bitstream fourcc (`i_format`). `VlcFourcc(0)` means inactive.
    pub format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Physical channel bitmask (`i_physical_channels`).
    pub physical_channels: u16,
    /// Channel mode flags (`i_chan_mode`).
    pub chan_mode: u16,
    /// Channel type (`channel_type`).
    pub channel_type: AudioChannelType,
    /// Bytes per compressed frame (`i_bytes_per_frame`).
    pub bytes_per_frame: u32,
    /// Sample frames per compressed frame (`i_frame_length`).
    pub frame_length: u32,
    /// Bits per sample (`i_bitspersample`).
    pub bits_per_sample: u32,
    /// Block alignment in bytes (`i_blockalign`).
    pub block_align: u32,
    /// Channel count (`i_channels`).
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc(0),
            rate: 48_000,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 4,
            frame_length: 1,
            bits_per_sample: 16,
            block_align: 4,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of mapped physical channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> usize {
        self.physical_channels.count_ones() as usize
    }

    /// Returns `true` if a non-zero format fourcc is configured.
    pub const fn is_active(&self) -> bool {
        self.format.0 != 0
    }
}

/// Filter chain configuration (`aout_filters_cfg_t`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AoutFiltersCfg {
    /// Whether headphone/binaural spatialization is enabled.
    pub headphones: bool,
    /// Remixed output channel mask override, if any.
    pub remap: [u32; AOUT_CHAN_MAX],
}

/// 3D audio spatialization viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct Viewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for Viewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// ReplayGain metadata (`audio_replay_gain_t`).
#[derive(Debug, Copy, Clone, Default, PartialEq)]
pub struct AudioReplayGain {
    pub pb_gain: [bool; 2],
    pub gain: [f32; 2],
    pub pb_peak: [bool; 2],
    pub peak: [f32; 2],
}

/// Stream initialization configuration (`struct vlc_aout_stream_cfg`).
#[derive(Debug, Clone)]
pub struct VlcAoutStreamCfg {
    /// Input audio sample format.
    pub fmt: AudioSampleFormat,
    /// Audio codec profile.
    pub profile: i32,
    /// Optional stream identifier for tracing.
    pub str_id: Option<String>,
    /// Optional replay gain parameters.
    pub replay_gain: Option<AudioReplayGain>,
}

/// Clock source and synchronization interface (`vlc_clock_t` + `vlc_tick_now`).
pub trait AoutClock {
    /// Current monotonic system timestamp (`vlc_tick_now`).
    fn now(&self) -> VlcTick;

    /// Resets the clock (`vlc_clock_Reset`).
    fn reset(&mut self);

    /// Sets stream delay and returns the positive delta if silence insertion is needed (`vlc_clock_SetDelay`).
    fn set_delay(&mut self, delay: VlcTick) -> VlcTick;

    /// Converts a media PTS to a system play date, returning `(play_date, clock_id)` (`vlc_clock_ConvertToSystem`).
    fn convert_to_system(&mut self, system_now: VlcTick, pts: VlcTick, rate: f32) -> (VlcTick, u32);

    /// Updates clock drift with a new timing point (`vlc_clock_Update`).
    fn update(&mut self, system_ts: VlcTick, audio_ts: VlcTick, rate: f32) -> VlcTick;
}

/// Software audio filter chain interface (`aout_filters_t`).
pub trait AoutFilters {
    /// Flushes queued filter state (`aout_FiltersFlush`).
    fn flush(&mut self);

    /// Resets the slave visualization clock (`aout_FiltersResetClock`).
    fn reset_clock(&mut self);

    /// Propagates delay changes to the filter clock (`aout_FiltersSetClockDelay`).
    fn set_clock_delay(&mut self, delay: VlcTick);

    /// Returns whether the filter chain supports dynamic resampling (`aout_FiltersCanResample`).
    fn can_resample(&self) -> bool;

    /// Adjusts resampling ratio by `delta` (`aout_FiltersAdjustResampling`).
    /// Returns `true` if resampling remains active, `false` when back to nominal rate.
    fn adjust_resampling(&mut self, delta: i32) -> bool;

    /// Updates spatialization viewpoint (`aout_FiltersChangeViewpoint`).
    fn change_viewpoint(&mut self, vp: &Viewpoint);

    /// Filters a decoded frame (`aout_FiltersPlay`).
    fn play(&mut self, frame: VlcFrame, rate: f32) -> Option<VlcFrame>;

    /// Drains any buffered samples from the filter chain (`aout_FiltersDrain`).
    fn drain(&mut self) -> Option<VlcFrame>;
}

/// Software volume/amplification interface (`aout_volume_t`).
pub trait AoutVolume {
    /// Configures the volume processor sample format (`aout_volume_SetFormat`).
    fn set_format(&mut self, format: VlcFourcc) -> VlcResult<()>;

    /// Sets linear software gain (`aout_volume_SetVolume`).
    fn set_volume(&mut self, gain: f32);

    /// Amplifies audio samples in place (`aout_volume_Amplify`).
    fn amplify(&mut self, frame: &mut VlcFrame) -> VlcResult<()>;
}

/// Audio level/loudness meter interface (`struct vlc_audio_meter`).
pub trait AoutMeter {
    /// Resets meter state for the given format or `None` when stopped (`vlc_audio_meter_Reset`).
    fn reset(&mut self, fmt: Option<&AudioSampleFormat>);

    /// Flushes buffered meter measurements (`vlc_audio_meter_Flush`).
    fn flush(&mut self);

    /// Processes a played frame (`vlc_audio_meter_Process`).
    fn process(&mut self, frame: &VlcFrame, play_date: VlcTick);
}

/// Event tracer interface (`struct vlc_tracer`).
pub trait AoutTracer {
    /// Emits a render lifecycle event (`vlc_tracer_TraceEvent`).
    fn trace_event(&mut self, category: &str, stream_id: &str, event: &str);

    /// Emits a drift measurement in nanoseconds (`vlc_tracer_Trace` with `VLC_TRACE_TICK_NS`).
    fn trace_drift(&mut self, category: &str, stream_id: &str, drift: VlcTick);
}

/// Audio output backend interface (`audio_output_t` + `aout_OutputNew`/`aout_OutputDelete`).
pub trait AoutOutput {
    /// Starts or re-opens the output stream (`aout_OutputNew`).
    fn output_new(
        &mut self,
        mixer_fmt: &mut AudioSampleFormat,
        input_profile: i32,
        filter_fmt: &mut AudioSampleFormat,
        filters_cfg: &mut AoutFiltersCfg,
    ) -> VlcResult<()>;

    /// Stops and tears down the output stream (`aout_OutputDelete`).
    fn output_delete(&mut self);

    /// Queues a non-empty frame for playback at `date` (`aout->play`).
    fn play(&mut self, frame: VlcFrame, date: VlcTick);

    /// Whether the backend implements native pause/resume (`aout->pause != NULL`).
    fn supports_pause(&self) -> bool;

    /// Pauses or resumes output playback (`aout->pause`).
    fn pause(&mut self, paused: bool, date: VlcTick);

    /// Flushes queued samples (`aout->flush`).
    fn flush(&mut self);

    /// Whether the backend implements asynchronous drain notifications (`aout->drain != NULL`).
    fn supports_drain(&self) -> bool;

    /// Initiates asynchronous drain (`aout->drain`).
    fn drain(&mut self);

    /// Builds a filter chain for the given filter/mixer formats (`aout_FiltersNewWithClock`).
    fn create_filters(
        &mut self,
        filter_fmt: &AudioSampleFormat,
        mixer_fmt: &AudioSampleFormat,
        cfg: &AoutFiltersCfg,
    ) -> Option<Box<dyn AoutFilters>>;

    /// Builds a software volume processor (`aout_volume_New`).
    fn create_volume(&mut self, replay_gain: Option<&AudioReplayGain>) -> Option<Box<dyn AoutVolume>>;
}

/// Shared owner state mirrored from `aout_owner_t`.
#[derive(Debug)]
pub struct AoutOwnerState {
    /// Whether bit-exact passthrough mode is active (bypasses volume & filters).
    pub bitexact: bool,
    /// Pending viewpoint update flag (`owner->vp.update`).
    pub vp_update: AtomicBool,
    /// Guarded viewpoint value (`owner->vp.lock` / `owner->vp.value`).
    pub viewpoint: Mutex<Viewpoint>,
}

impl Default for AoutOwnerState {
    fn default() -> Self {
        Self {
            bitexact: false,
            vp_update: AtomicBool::new(true),
            viewpoint: Mutex::new(Viewpoint::default()),
        }
    }
}

#[derive(Debug, Default)]
struct DiscontinuityState {
    draining: bool,
    fifo: VecDeque<VlcFrame>,
}

impl DiscontinuityState {
    fn chain_properties(&self) -> (usize, VlcTick) {
        let count = self.fifo.len();
        let length = self
            .fifo
            .iter()
            .fold(0i64, |acc, f| acc.saturating_add(f.length));
        (count, length)
    }
}

#[derive(Debug)]
struct SyncState {
    clock_id: u32,
    rate: f32,
    resamp_start_drift: VlcTick,
    resamp_type: ResamplingMode,
    played: bool,
    request_delay: VlcTick,
    delay: VlcTick,
}

impl Default for SyncState {
    fn default() -> Self {
        Self {
            clock_id: 0,
            rate: 1.0,
            resamp_start_drift: 0,
            resamp_type: ResamplingMode::None,
            played: false,
            request_delay: 0,
            delay: 0,
        }
    }
}

#[derive(Debug)]
struct TimingState {
    last_drift: VlcTick,
    first_pts: VlcTick,
    played_samples: i64,
    rate_system_ts: VlcTick,
    rate_audio_ts: VlcTick,
    system_ts: VlcTick,
    audio_ts: VlcTick,
    pause_date: VlcTick,
    rate: f32,
}

impl Default for TimingState {
    fn default() -> Self {
        Self {
            last_drift: VLC_TICK_INVALID,
            first_pts: VLC_TICK_INVALID,
            played_samples: 0,
            rate_system_ts: VLC_TICK_INVALID,
            rate_audio_ts: VLC_TICK_INVALID,
            system_ts: VLC_TICK_INVALID,
            audio_ts: VLC_TICK_INVALID,
            pause_date: VLC_TICK_INVALID,
            rate: 1.0,
        }
    }
}

impl TimingState {
    fn reset_timings(&mut self) {
        self.first_pts = VLC_TICK_INVALID;
        self.last_drift = VLC_TICK_INVALID;
        self.system_ts = VLC_TICK_INVALID;
        self.audio_ts = VLC_TICK_INVALID;
        self.pause_date = VLC_TICK_INVALID;
        self.played_samples = 0;
    }

    fn get_delay(&self, sample_rate: u32, system_now: VlcTick) -> Option<VlcTick> {
        let system_ts = self.system_ts;
        let audio_ts = self.audio_ts;
        if system_ts == VLC_TICK_INVALID {
            return None;
        }
        let played_length = vlc_tick_from_samples(self.played_samples, sample_rate);
        let last_pts = self.first_pts + played_length;
        let play_date = last_pts - audio_ts + system_ts;
        Some(play_date - system_now)
    }
}

/// Decoder-facing audio output stream (`struct vlc_aout_stream`).
pub struct VlcAoutStream<O, C, M, T>
where
    O: AoutOutput,
    C: AoutClock,
    M: AoutMeter,
    T: AoutTracer,
{
    aout: O,
    clock: C,
    meter: M,
    tracer: Option<T>,
    owner: AoutOwnerState,

    volume: Option<Box<dyn AoutVolume>>,
    filters: Option<Box<dyn AoutFilters>>,
    filters_cfg: AoutFiltersCfg,

    drained: AtomicBool,
    drain_deadline: AtomicI64,

    discontinuity: DiscontinuityState,
    sync: SyncState,
    timing: Mutex<TimingState>,

    str_id: Option<String>,
    input_profile: i32,
    input_format: AudioSampleFormat,
    filter_format: AudioSampleFormat,
    mixer_format: AudioSampleFormat,

    restart: AtomicU8,
    buffers_lost: AtomicU32,
    buffers_played: AtomicU32,
}

impl<O, C, M, T> VlcAoutStream<O, C, M, T>
where
    O: AoutOutput,
    C: AoutClock,
    M: AoutMeter,
    T: AoutTracer,
{
    /// Creates a new audio output stream (`vlc_aout_stream_New`).
    pub fn new(
        mut aout: O,
        clock: C,
        mut meter: M,
        tracer: Option<T>,
        owner: AoutOwnerState,
        cfg: &VlcAoutStreamCfg,
    ) -> VlcResult<Self> {
        let fmt = &cfg.fmt;

        if fmt.bits_per_sample > 0 {
            let map_channels = fmt.nb_channels();
            if (map_channels == 0 && fmt.channels == 0)
                || map_channels > AOUT_CHAN_MAX
                || (fmt.channels as usize) > INPUT_CHAN_MAX
            {
                return Err(VlcError::InvalidArg(
                    "invalid audio channels count".to_string(),
                ));
            }
        }

        if fmt.rate > AOUT_MAX_SAMPLE_RATE {
            return Err(VlcError::InvalidArg(format!(
                "excessive audio sample frequency ({})",
                fmt.rate
            )));
        }
        if fmt.rate < AOUT_MIN_SAMPLE_RATE {
            return Err(VlcError::InvalidArg(format!(
                "too low audio sample frequency ({})",
                fmt.rate
            )));
        }

        let mut volume = if !owner.bitexact {
            aout.create_volume(cfg.replay_gain.as_ref())
        } else {
            None
        };

        owner.vp_update.store(true, Ordering::Relaxed);

        let input_format = *fmt;
        let mut filter_format = *fmt;
        let mut mixer_format = *fmt;
        let mut filters_cfg = AoutFiltersCfg::default();

        if let Err(err) = aout.output_new(
            &mut mixer_format,
            cfg.profile,
            &mut filter_format,
            &mut filters_cfg,
        ) {
            return Err(err);
        }

        meter.reset(Some(&mixer_format));

        let filters = if !owner.bitexact {
            if let Some(vol) = volume.as_mut() {
                let _ = vol.set_format(mixer_format.format);
            }
            match aout.create_filters(&filter_format, &mixer_format, &filters_cfg) {
                Some(f) => Some(f),
                None => {
                    aout.output_delete();
                    meter.reset(None);
                    return Err(VlcError::Generic(
                        "failed to create audio output filters".to_string(),
                    ));
                }
            }
        } else {
            None
        };

        Ok(Self {
            aout,
            clock,
            meter,
            tracer,
            owner,
            volume,
            filters,
            filters_cfg,
            drained: AtomicBool::new(false),
            drain_deadline: AtomicI64::new(VLC_TICK_INVALID),
            discontinuity: DiscontinuityState::default(),
            sync: SyncState::default(),
            timing: Mutex::new(TimingState::default()),
            str_id: cfg.str_id.clone(),
            input_profile: cfg.profile,
            input_format,
            filter_format,
            mixer_format,
            restart: AtomicU8::new(0),
            buffers_lost: AtomicU32::new(0),
            buffers_played: AtomicU32::new(0),
        })
    }

    /// Stops all plugins involved in the audio output (`vlc_aout_stream_Delete`).
    pub fn delete(mut self) {
        if self.mixer_format.is_active() {
            self.meter.reset(None);
            self.filters = None;
            self.aout.output_delete();
            self.clock.reset();
        }
        self.volume = None;
        if self.discontinuity.draining {
            self.reset_discontinuity();
        }
    }

    /// Returns the active input format.
    pub const fn input_format(&self) -> &AudioSampleFormat {
        &self.input_format
    }

    /// Returns the active filter format.
    pub const fn filter_format(&self) -> &AudioSampleFormat {
        &self.filter_format
    }

    /// Returns the active mixer format.
    pub const fn mixer_format(&self) -> &AudioSampleFormat {
        &self.mixer_format
    }

    /// Returns the current resampling mode.
    pub const fn resampling_mode(&self) -> ResamplingMode {
        self.sync.resamp_type
    }

    /// Returns whether the stream is currently draining a discontinuity.
    pub const fn is_discontinuity_draining(&self) -> bool {
        self.discontinuity.draining
    }

    /// Marks the audio output for restart (`vlc_aout_stream_RequestRestart`).
    pub fn request_restart(&self, mode: u8) {
        self.restart.fetch_or(mode, Ordering::Release);
    }

    /// Atomically reads and resets `(lost, played)` buffer statistics (`vlc_aout_stream_GetResetStats`).
    pub fn get_reset_stats(&self) -> (u32, u32) {
        let lost = self.buffers_lost.swap(0, Ordering::Relaxed);
        let played = self.buffers_played.swap(0, Ordering::Relaxed);
        (lost, played)
    }

    /// Notifies the stream of a new hardware timing point (`vlc_aout_stream_NotifyTiming`).
    pub fn notify_timing(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
        let mut timing = self.timing.lock().expect("timing mutex poisoned");

        let rate_audio_ts = timing.rate_audio_ts;
        let rate_system_ts = timing.rate_system_ts;

        let mut clock_audio_ts = audio_ts;
        if rate_audio_ts != VLC_TICK_INVALID {
            if system_ts < rate_system_ts {
                return;
            }
            let delta = (system_ts - rate_system_ts) as f64 * (timing.rate as f64);
            clock_audio_ts = rate_audio_ts + (delta as VlcTick);
        }

        timing.system_ts = system_ts;
        timing.audio_ts = audio_ts;
        timing.last_drift = self.clock.update(system_ts, clock_audio_ts, timing.rate);
    }

    /// Filters, amplifies, synchronizes, and outputs a decoded audio frame (`vlc_aout_stream_Play`).
    pub fn play(&mut self, mut frame: VlcFrame) -> AoutDecStatus {
        assert!(frame.pts != VLC_TICK_INVALID);
        {
            let timing = self.timing.lock().expect("timing mutex poisoned");
            assert!(timing.pause_date == VLC_TICK_INVALID);
        }

        frame.length = vlc_tick_from_samples(frame.nb_samples as i64, self.input_format.rate);

        if self.discontinuity.draining {
            return self.handle_discontinuity(frame);
        }

        if (frame.flags & BLOCK_FLAG_DISCONTINUITY) != 0 && self.sync.played {
            return self.start_discontinuity(frame);
        }

        let ret = self.check_ready();
        if ret == AoutDecStatus::Failed {
            self.reset_timings();
            self.buffers_lost.fetch_add(1, Ordering::Relaxed);
            return ret;
        }

        let mut play_date = VLC_TICK_INVALID;
        let mut system_now = VLC_TICK_INVALID;

        if self.sync.request_delay != self.sync.delay {
            self.sync.delay = self.sync.request_delay;
            let delta = self.clock.set_delay(self.sync.delay);
            if let Some(filters) = self.filters.as_mut() {
                filters.set_clock_delay(self.sync.delay);
            }
            if delta > 0 {
                self.silence(delta, frame.pts);
            }
        }

        if self.filters.is_some() && (frame.flags & BLOCK_FLAG_CORE_PRIVATE_FILTERED) == 0 {
            system_now = self.clock.now();
            let prefilter_pts = frame.pts;

            play_date = self.clock_convert(system_now, frame.pts);
            if play_date == VLC_TICK_INVALID {
                return self.start_discontinuity(frame);
            }

            if self.owner.vp_update.load(Ordering::Relaxed) {
                let vp = *self
                    .owner
                    .viewpoint
                    .lock()
                    .expect("viewpoint mutex poisoned");
                if let Some(filters) = self.filters.as_mut() {
                    filters.change_viewpoint(&vp);
                }
                self.owner.vp_update.store(false, Ordering::Relaxed);
            }

            let filtered = match self.filters.as_mut() {
                Some(filters) => filters.play(frame, self.sync.rate),
                None => None,
            };
            match filtered {
                Some(f) => frame = f,
                None => return ret,
            }
            assert!(frame.pts != VLC_TICK_INVALID);

            if prefilter_pts != frame.pts {
                play_date = VLC_TICK_INVALID;
            }
        }

        if let Some(volume) = self.volume.as_mut() {
            let _ = volume.amplify(&mut frame);
        }

        if play_date == VLC_TICK_INVALID {
            system_now = self.clock.now();
            play_date = self.clock_convert(system_now, frame.pts);
            if play_date == VLC_TICK_INVALID {
                frame.flags |= BLOCK_FLAG_CORE_PRIVATE_FILTERED;
                return self.start_discontinuity(frame);
            }
        }

        self.synchronize(system_now, play_date, frame.pts);

        self.meter.process(&frame, play_date);

        self.sync.played = true;
        {
            let mut timing = self.timing.lock().expect("timing mutex poisoned");
            timing.played_samples += frame.nb_samples as i64;
        }
        self.stream_play(frame, play_date);

        self.buffers_played.fetch_add(1, Ordering::Relaxed);
        ret
    }

    /// Pauses or resumes audio playback (`vlc_aout_stream_ChangePause`).
    pub fn change_pause(&mut self, paused: bool, date: VlcTick) {
        if !self.mixer_format.is_active() {
            return;
        }

        self.trace_event(if paused { "paused" } else { "resumed" });

        {
            let mut timing = self.timing.lock().expect("timing mutex poisoned");
            if paused {
                assert!(timing.pause_date == VLC_TICK_INVALID);
                timing.pause_date = date;
            } else if timing.pause_date != VLC_TICK_INVALID {
                if timing.system_ts != VLC_TICK_INVALID {
                    timing.system_ts += date - timing.pause_date;
                }
                timing.pause_date = VLC_TICK_INVALID;
            }
        }

        if self.aout.supports_pause() {
            self.aout.pause(paused, date);
        } else if paused {
            self.flush();
        }

        if !paused {
            let rate_audio_ts = {
                let timing = self.timing.lock().expect("timing mutex poisoned");
                timing.rate_audio_ts
            };
            if rate_audio_ts != VLC_TICK_INVALID {
                let (play_date, _) = self.clock.convert_to_system(date, rate_audio_ts, self.sync.rate);
                let mut timing = self.timing.lock().expect("timing mutex poisoned");
                timing.rate_system_ts = play_date;
            }
        }
    }

    /// Changes playback speed rate (`vlc_aout_stream_ChangeRate`).
    pub fn change_rate(&mut self, rate: f32) {
        self.sync.rate = rate;
    }

    /// Requests a new audio delay offset (`vlc_aout_stream_ChangeDelay`).
    pub fn change_delay(&mut self, delay: VlcTick) {
        self.sync.request_delay = delay;
    }

    /// Flushes the audio output and resets stream timing (`vlc_aout_stream_Flush`).
    pub fn flush(&mut self) {
        self.trace_event("flushed");

        if self.mixer_format.is_active() {
            self.aout.flush();
        }
        self.reset();
    }

    /// Sets software replay/user gain (`vlc_aout_stream_NotifyGain`).
    pub fn notify_gain(&mut self, gain: f32) {
        if let Some(volume) = self.volume.as_mut() {
            volume.set_volume(gain);
        }
    }

    /// Marks the stream as drained from an output callback (`vlc_aout_stream_NotifyDrained`).
    pub fn notify_drained(&self) {
        self.drained.store(true, Ordering::Relaxed);
    }

    /// Returns whether the stream has completed draining (`vlc_aout_stream_IsDrained`).
    ///
    /// Returns `false` while an internal discontinuity drain is in progress.
    pub fn is_drained(&self) -> bool {
        if self.discontinuity.draining {
            return false;
        }
        self.stream_is_drained()
    }

    /// Drains the filter chain and audio output (`vlc_aout_stream_Drain`).
    pub fn drain(&mut self) {
        if !self.mixer_format.is_active() {
            return;
        }

        if self.discontinuity.draining {
            self.reset_discontinuity();
            return;
        }

        self.trace_event("drain");

        if let Some(filters) = self.filters.as_mut() {
            if let Some(frame) = filters.drain() {
                assert!(frame.pts != VLC_TICK_INVALID);
                {
                    let mut timing = self.timing.lock().expect("timing mutex poisoned");
                    timing.played_samples += frame.nb_samples as i64;
                }
                let now = self.clock.now();
                self.stream_play(frame, now);
            }
        }

        if self.aout.supports_drain() {
            assert!(!self.drained.load(Ordering::Relaxed));
            self.aout.drain();
        } else {
            assert!(self.drain_deadline.load(Ordering::Relaxed) == VLC_TICK_INVALID);
            let now = self.clock.now();
            let mut drain_deadline = now;
            {
                let timing = self.timing.lock().expect("timing mutex poisoned");
                if let Some(delay) = timing.get_delay(self.mixer_format.rate, now) {
                    drain_deadline += delay;
                }
            }
            self.drain_deadline.store(drain_deadline, Ordering::Relaxed);
        }
    }

    fn trace_event(&mut self, event: &str) {
        if let (Some(tracer), Some(str_id)) = (self.tracer.as_mut(), self.str_id.as_deref()) {
            tracer.trace_event("RENDER", str_id, event);
        }
    }

    fn trace_drift(&mut self, drift: VlcTick) {
        if let (Some(tracer), Some(str_id)) = (self.tracer.as_mut(), self.str_id.as_deref()) {
            tracer.trace_drift("RENDER", str_id, drift);
        }
    }

    fn stream_is_drained(&self) -> bool {
        if !self.aout.supports_drain() {
            let drain_deadline = self.drain_deadline.load(Ordering::Relaxed);
            drain_deadline != VLC_TICK_INVALID && self.clock.now() >= drain_deadline
        } else {
            self.drained.load(Ordering::Relaxed)
        }
    }

    fn start_discontinuity(&mut self, mut frame: VlcFrame) -> AoutDecStatus {
        assert!(!self.discontinuity.draining);

        self.trace_event("discontinuity_start");

        self.drain();
        self.discontinuity.draining = true;
        self.discontinuity.fifo.clear();

        frame.flags &= !BLOCK_FLAG_DISCONTINUITY;
        self.discontinuity.fifo.push_back(frame);

        AoutDecStatus::Success
    }

    fn reset_discontinuity(&mut self) {
        self.discontinuity.fifo.clear();
        self.discontinuity.draining = false;
    }

    fn handle_discontinuity(&mut self, frame: VlcFrame) -> AoutDecStatus {
        self.discontinuity.fifo.push_back(frame);

        if !self.stream_is_drained() {
            return AoutDecStatus::Success;
        }

        let (_count, _length) = self.discontinuity.chain_properties();
        let queued: VecDeque<VlcFrame> = self.discontinuity.fifo.drain(..).collect();

        self.trace_event("discontinuity_flush");

        self.discontinuity.draining = false;
        self.flush();

        self.trace_event("discontinuity_play");

        for blk in queued {
            let _ = self.play(blk);
        }

        self.trace_event("discontinuity_end");
        AoutDecStatus::Success
    }

    fn reset_timings(&mut self) {
        self.sync.played = false;
        let mut timing = self.timing.lock().expect("timing mutex poisoned");
        timing.reset_timings();
    }

    fn reset(&mut self) {
        if self.mixer_format.is_active() {
            self.meter.flush();

            if let Some(filters) = self.filters.as_mut() {
                filters.flush();
                filters.adjust_resampling(0);
            }
            self.sync.resamp_type = ResamplingMode::None;

            self.clock.reset();
            if let Some(filters) = self.filters.as_mut() {
                filters.reset_clock();
            }

            if self.sync.delay > 0 {
                self.clock.set_delay(0);
                if let Some(filters) = self.filters.as_mut() {
                    filters.set_clock_delay(0);
                }
                self.sync.request_delay = self.sync.delay;
                self.sync.delay = 0;
            }

            if self.discontinuity.draining {
                self.reset_discontinuity();
            }
        }

        {
            let mut timing = self.timing.lock().expect("timing mutex poisoned");
            timing.rate_audio_ts = VLC_TICK_INVALID;
            timing.rate = 1.0;
        }

        self.drained.store(false, Ordering::Relaxed);
        self.drain_deadline
            .store(VLC_TICK_INVALID, Ordering::Relaxed);

        self.reset_timings();
    }

    fn check_ready(&mut self) -> AoutDecStatus {
        let mut status = AoutDecStatus::Success;
        let restart = self.restart.swap(0, Ordering::Acquire);

        if restart != 0 {
            self.filters = None;

            if (restart & AOUT_RESTART_OUTPUT) != 0 {
                self.trace_event("restart");

                if self.mixer_format.is_active() {
                    self.aout.output_delete();
                }
                self.filter_format = self.input_format;
                self.mixer_format = self.input_format;
                self.filters_cfg = AoutFiltersCfg::default();

                self.reset();

                if self
                    .aout
                    .output_new(
                        &mut self.mixer_format,
                        self.input_profile,
                        &mut self.filter_format,
                        &mut self.filters_cfg,
                    )
                    .is_err()
                {
                    self.mixer_format.format = VlcFourcc(0);
                }
                if let Some(volume) = self.volume.as_mut() {
                    let _ = volume.set_format(self.mixer_format.format);
                }

                if (restart & AOUT_RESTART_OUTPUT_DEC) == AOUT_RESTART_OUTPUT_DEC {
                    status = AoutDecStatus::Changed;
                }
            } else {
                self.trace_event("filters_restart");
            }

            self.sync.resamp_type = ResamplingMode::None;

            if self.mixer_format.is_active() && !self.owner.bitexact {
                let created = self.aout.create_filters(
                    &self.filter_format,
                    &self.mixer_format,
                    &self.filters_cfg,
                );
                match created {
                    Some(mut filters) => {
                        filters.set_clock_delay(self.sync.delay);
                        self.filters = Some(filters);
                    }
                    None => {
                        self.aout.output_delete();
                        self.mixer_format.format = VlcFourcc(0);
                    }
                }
            }

            let meter_fmt = if self.mixer_format.is_active() {
                Some(&self.mixer_format)
            } else {
                None
            };
            self.meter.reset(meter_fmt);
        }

        if self.mixer_format.is_active() {
            status
        } else {
            AoutDecStatus::Failed
        }
    }

    fn stop_resampling(&mut self) {
        assert!(self.filters.is_some());
        self.sync.resamp_type = ResamplingMode::None;
        if let Some(filters) = self.filters.as_mut() {
            filters.adjust_resampling(0);
        }
    }

    fn stream_play(&mut self, frame: VlcFrame, date: VlcTick) {
        assert!(!frame.data.is_empty());
        self.aout.play(frame, date);
    }

    fn silence(&mut self, length: VlcTick, pts: VlcTick) {
        assert!(length > 0);
        let fmt = self.mixer_format;
        let frames = samples_from_vlc_tick(length, fmt.rate);
        if frames <= 0 || fmt.frame_length == 0 {
            return;
        }
        let size = (frames as usize).saturating_mul(fmt.bytes_per_frame as usize)
            / (fmt.frame_length as usize);
        if size == 0 {
            return;
        }

        let mut frame = VlcFrame::new(vec![0u8; size]);
        frame.nb_samples = frames as u32;
        frame.pts = pts;
        frame.dts = pts;
        frame.length = length;

        let system_now = self.clock.now();
        let (system_pts, _) = self
            .clock
            .convert_to_system(system_now, pts, self.sync.rate);

        {
            let mut timing = self.timing.lock().expect("timing mutex poisoned");
            timing.played_samples += frame.nb_samples as i64;
        }
        self.stream_play(frame, system_pts);
    }

    fn handle_drift(&mut self, drift: VlcTick, audio_ts: VlcTick) {
        assert!(self.sync.played);

        let rate = self.sync.rate;
        if self.owner.bitexact || rate <= 0.0 {
            return;
        }

        self.trace_drift(drift);

        let mut drift = -drift;

        let late_threshold = ((3 * AOUT_MAX_PTS_DELAY) as f32 / rate).round() as VlcTick;
        if drift > late_threshold {
            self.trace_event("late_flush");
            self.flush();
            self.stop_resampling();
            return;
        }

        let early_threshold = ((-3 * AOUT_MAX_PTS_ADVANCE) as f32 / rate).round() as VlcTick;
        if drift < early_threshold {
            self.trace_event("early_silence");
            self.silence(-drift, audio_ts);
            self.stop_resampling();
            drift = 0;
        }

        let can_resample = self
            .filters
            .as_ref()
            .is_some_and(|filters| filters.can_resample());
        if !can_resample {
            return;
        }

        if drift > AOUT_MAX_PTS_DELAY && self.sync.resamp_type != ResamplingMode::Up {
            self.trace_event("late_upsampling");
            self.sync.resamp_type = ResamplingMode::Up;
            self.sync.resamp_start_drift = drift;
        }
        if drift < -AOUT_MAX_PTS_ADVANCE && self.sync.resamp_type != ResamplingMode::Down {
            self.trace_event("early_downsampling");
            self.sync.resamp_type = ResamplingMode::Down;
            self.sync.resamp_start_drift = -drift;
        }

        if self.sync.resamp_type == ResamplingMode::None {
            return;
        }

        if drift.abs() > 2 * self.sync.resamp_start_drift {
            self.trace_event("timing_screwed");
            self.stop_resampling();
            return;
        }

        let mut adj: i32 = if self.sync.resamp_type == ResamplingMode::Up {
            2
        } else {
            -2
        };

        if 2 * drift.abs() <= self.sync.resamp_start_drift {
            adj = -adj;
        }

        let still_resampling = self
            .filters
            .as_mut()
            .is_some_and(|filters| filters.adjust_resampling(adj));
        if !still_resampling {
            self.sync.resamp_type = ResamplingMode::None;
            self.trace_event("stop_resampling");
        }
    }

    fn synchronize(&mut self, system_now: VlcTick, play_date: VlcTick, dec_pts: VlcTick) {
        assert!(system_now != VLC_TICK_INVALID);

        let delay = {
            let now = self.clock.now();
            let mut timing = self.timing.lock().expect("timing mutex poisoned");
            if self.sync.rate != timing.rate {
                timing.rate_system_ts = play_date;
                timing.rate_audio_ts = dec_pts;
                timing.rate = self.sync.rate;
            }

            if timing.first_pts == VLC_TICK_INVALID {
                timing.first_pts = dec_pts;
            }

            if timing.last_drift == VLC_TICK_INVALID {
                return;
            }

            timing.get_delay(self.mixer_format.rate, now)
        };

        let Some(delay) = delay else {
            return;
        };

        let drift = play_date - system_now - delay;
        self.handle_drift(drift, dec_pts);
    }

    fn clock_convert(&mut self, system_now: VlcTick, pts: VlcTick) -> VlcTick {
        let (play_date, clock_id) = self
            .clock
            .convert_to_system(system_now, pts, self.sync.rate);

        if clock_id != self.sync.clock_id {
            self.sync.clock_id = clock_id;
            if self.sync.played {
                return VLC_TICK_INVALID;
            }
        }
        play_date
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockShared {
        now: VlcTick,
        clock_id: u32,
        clock_delay: VlcTick,
        clock_delay_delta: VlcTick,
        last_drift_to_report: VlcTick,
        played_frames: Vec<(VlcFrame, VlcTick)>,
        flushes: usize,
        pauses: Vec<(bool, VlcTick)>,
        drains: usize,
        supports_drain: bool,
        supports_pause: bool,
        resampling_adj: Vec<i32>,
        resampling_active: bool,
        events: Vec<String>,
        gain_history: Vec<f32>,
        output_deletes: usize,
        output_news: usize,
    }

    struct MockClock(Rc<RefCell<MockShared>>);
    impl AoutClock for MockClock {
        fn now(&self) -> VlcTick {
            self.0.borrow().now
        }
        fn reset(&mut self) {}
        fn set_delay(&mut self, delay: VlcTick) -> VlcTick {
            let mut s = self.0.borrow_mut();
            s.clock_delay = delay;
            s.clock_delay_delta
        }
        fn convert_to_system(
            &mut self,
            _system_now: VlcTick,
            pts: VlcTick,
            _rate: f32,
        ) -> (VlcTick, u32) {
            let s = self.0.borrow();
            (pts + s.clock_delay, s.clock_id)
        }
        fn update(&mut self, _system_ts: VlcTick, _audio_ts: VlcTick, _rate: f32) -> VlcTick {
            self.0.borrow().last_drift_to_report
        }
    }

    struct MockFilters {
        shared: Rc<RefCell<MockShared>>,
        can_resample: bool,
    }
    impl AoutFilters for MockFilters {
        fn flush(&mut self) {}
        fn reset_clock(&mut self) {}
        fn set_clock_delay(&mut self, _delay: VlcTick) {}
        fn can_resample(&self) -> bool {
            self.can_resample
        }
        fn adjust_resampling(&mut self, delta: i32) -> bool {
            let mut s = self.shared.borrow_mut();
            s.resampling_adj.push(delta);
            s.resampling_active
        }
        fn change_viewpoint(&mut self, _vp: &Viewpoint) {}
        fn play(&mut self, frame: VlcFrame, _rate: f32) -> Option<VlcFrame> {
            Some(frame)
        }
        fn drain(&mut self) -> Option<VlcFrame> {
            None
        }
    }

    struct MockVolume(Rc<RefCell<MockShared>>);
    impl AoutVolume for MockVolume {
        fn set_format(&mut self, _format: VlcFourcc) -> VlcResult<()> {
            Ok(())
        }
        fn set_volume(&mut self, gain: f32) {
            self.0.borrow_mut().gain_history.push(gain);
        }
        fn amplify(&mut self, _frame: &mut VlcFrame) -> VlcResult<()> {
            Ok(())
        }
    }

    struct MockMeter;
    impl AoutMeter for MockMeter {
        fn reset(&mut self, _fmt: Option<&AudioSampleFormat>) {}
        fn flush(&mut self) {}
        fn process(&mut self, _frame: &VlcFrame, _play_date: VlcTick) {}
    }

    struct MockTracer(Rc<RefCell<MockShared>>);
    impl AoutTracer for MockTracer {
        fn trace_event(&mut self, _category: &str, _stream_id: &str, event: &str) {
            self.0.borrow_mut().events.push(event.to_string());
        }
        fn trace_drift(&mut self, _category: &str, _stream_id: &str, _drift: VlcTick) {}
    }

    struct MockOutput(Rc<RefCell<MockShared>>);
    impl AoutOutput for MockOutput {
        fn output_new(
            &mut self,
            _mixer_fmt: &mut AudioSampleFormat,
            _input_profile: i32,
            _filter_fmt: &mut AudioSampleFormat,
            _filters_cfg: &mut AoutFiltersCfg,
        ) -> VlcResult<()> {
            self.0.borrow_mut().output_news += 1;
            Ok(())
        }
        fn output_delete(&mut self) {
            self.0.borrow_mut().output_deletes += 1;
        }
        fn play(&mut self, frame: VlcFrame, date: VlcTick) {
            self.0.borrow_mut().played_frames.push((frame, date));
        }
        fn supports_pause(&self) -> bool {
            self.0.borrow().supports_pause
        }
        fn pause(&mut self, paused: bool, date: VlcTick) {
            self.0.borrow_mut().pauses.push((paused, date));
        }
        fn flush(&mut self) {
            self.0.borrow_mut().flushes += 1;
        }
        fn supports_drain(&self) -> bool {
            self.0.borrow().supports_drain
        }
        fn drain(&mut self) {
            self.0.borrow_mut().drains += 1;
        }
        fn create_filters(
            &mut self,
            _filter_fmt: &AudioSampleFormat,
            _mixer_fmt: &AudioSampleFormat,
            _cfg: &AoutFiltersCfg,
        ) -> Option<Box<dyn AoutFilters>> {
            Some(Box::new(MockFilters {
                shared: Rc::clone(&self.0),
                can_resample: true,
            }))
        }
        fn create_volume(
            &mut self,
            _replay_gain: Option<&AudioReplayGain>,
        ) -> Option<Box<dyn AoutVolume>> {
            Some(Box::new(MockVolume(Rc::clone(&self.0))))
        }
    }

    fn test_fmt() -> AudioSampleFormat {
        AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 48_000,
            physical_channels: 0b110,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 4,
            frame_length: 1,
            bits_per_sample: 16,
            block_align: 4,
            channels: 2,
        }
    }

    fn make_frame(pts: VlcTick, nb_samples: u32) -> VlcFrame {
        let mut f = VlcFrame::new(vec![1u8; (nb_samples as usize) * 4]);
        f.pts = pts;
        f.dts = pts;
        f.nb_samples = nb_samples;
        f
    }

    fn make_stream(
        shared: &Rc<RefCell<MockShared>>,
    ) -> VlcAoutStream<MockOutput, MockClock, MockMeter, MockTracer> {
        let cfg = VlcAoutStreamCfg {
            fmt: test_fmt(),
            profile: 0,
            str_id: Some("audio/0".to_string()),
            replay_gain: None,
        };
        VlcAoutStream::new(
            MockOutput(Rc::clone(shared)),
            MockClock(Rc::clone(shared)),
            MockMeter,
            Some(MockTracer(Rc::clone(shared))),
            AoutOwnerState::default(),
            &cfg,
        )
        .expect("stream should initialize")
    }

    #[test]
    fn test_format_validation_and_tick_sample_math() {
        assert_eq!(vlc_tick_from_samples(48_000, 48_000), CLOCK_FREQ);
        assert_eq!(samples_from_vlc_tick(vlc_tick_from_ms(40), 48_000), 1920);

        let shared = Rc::new(RefCell::new(MockShared::default()));
        let mut low_rate = test_fmt();
        low_rate.rate = 3_999;
        let err = VlcAoutStream::new(
            MockOutput(Rc::clone(&shared)),
            MockClock(Rc::clone(&shared)),
            MockMeter,
            None::<MockTracer>,
            AoutOwnerState::default(),
            &VlcAoutStreamCfg {
                fmt: low_rate,
                profile: 0,
                str_id: None,
                replay_gain: None,
            },
        );
        assert!(matches!(err, Err(VlcError::InvalidArg(_))));

        let mut bad_chans = test_fmt();
        bad_chans.physical_channels = 0;
        bad_chans.channels = 0;
        let err2 = VlcAoutStream::new(
            MockOutput(Rc::clone(&shared)),
            MockClock(Rc::clone(&shared)),
            MockMeter,
            None::<MockTracer>,
            AoutOwnerState::default(),
            &VlcAoutStreamCfg {
                fmt: bad_chans,
                profile: 0,
                str_id: None,
                replay_gain: None,
            },
        );
        assert!(matches!(err2, Err(VlcError::InvalidArg(_))));
    }

    #[test]
    fn test_discontinuity_drains_flushes_and_replays_fifo() {
        let shared = Rc::new(RefCell::new(MockShared {
            now: vlc_tick_from_ms(100),
            supports_drain: true,
            ..Default::default()
        }));
        let mut stream = make_stream(&shared);

        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(100), 480)),
            AoutDecStatus::Success
        );
        assert_eq!(shared.borrow().played_frames.len(), 1);

        let mut disc = make_frame(vlc_tick_from_ms(200), 480);
        disc.flags |= BLOCK_FLAG_DISCONTINUITY;
        assert_eq!(stream.play(disc), AoutDecStatus::Success);
        assert!(stream.is_discontinuity_draining());
        assert!(!stream.is_drained());
        assert_eq!(shared.borrow().drains, 1);

        // Queued while waiting for drain.
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(210), 480)),
            AoutDecStatus::Success
        );
        assert_eq!(shared.borrow().played_frames.len(), 1);

        // Drain completes, next frame triggers flush and replays all queued frames.
        stream.notify_drained();
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(220), 480)),
            AoutDecStatus::Success
        );
        assert!(!stream.is_discontinuity_draining());
        assert!(!stream.is_drained());
        assert_eq!(shared.borrow().flushes, 1);
        assert_eq!(shared.borrow().played_frames.len(), 4);
        assert_eq!(shared.borrow().played_frames[1].1, vlc_tick_from_ms(200));
        assert_eq!(shared.borrow().played_frames[2].1, vlc_tick_from_ms(210));
        assert_eq!(shared.borrow().played_frames[3].1, vlc_tick_from_ms(220));
    }

    #[test]
    fn test_drift_resampling_and_late_flush() {
        let shared = Rc::new(RefCell::new(MockShared {
            now: vlc_tick_from_ms(1000),
            last_drift_to_report: 1,
            resampling_active: true,
            ..Default::default()
        }));
        let mut stream = make_stream(&shared);

        // Prime first_pts & timing point.
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(1000), 480)),
            AoutDecStatus::Success
        );
        // Report timing where playback is 80ms late relative to next play_date:
        // stream_GetDelay computes play_date - now; setting system_ts later produces +90ms delay
        // so drift = play_date - now - delay is -80ms -> negated drift is +80ms (> 60ms, <= 180ms).
        stream.notify_timing(vlc_tick_from_ms(1080), vlc_tick_from_ms(1000));
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(1010), 480)),
            AoutDecStatus::Success
        );
        assert_eq!(stream.resampling_mode(), ResamplingMode::Up);
        assert_eq!(shared.borrow().resampling_adj, vec![2]);

        // Now push timing > 180ms late -> triggers late_flush and stops resampling.
        stream.notify_timing(vlc_tick_from_ms(1250), vlc_tick_from_ms(1000));
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(1020), 480)),
            AoutDecStatus::Success
        );
        assert_eq!(stream.resampling_mode(), ResamplingMode::None);
        assert_eq!(shared.borrow().flushes, 1);
    }

    #[test]
    fn test_pause_resume_delay_silence_and_restart() {
        let shared = Rc::new(RefCell::new(MockShared {
            now: vlc_tick_from_ms(500),
            supports_pause: true,
            clock_delay_delta: vlc_tick_from_ms(20),
            ..Default::default()
        }));
        let mut stream = make_stream(&shared);

        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(500), 480)),
            AoutDecStatus::Success
        );
        stream.change_pause(true, vlc_tick_from_ms(510));
        stream.change_pause(false, vlc_tick_from_ms(610));
        assert_eq!(
            shared.borrow().pauses,
            vec![(true, vlc_tick_from_ms(510)), (false, vlc_tick_from_ms(610))]
        );

        // Positive delay delta inserts silence before the frame.
        stream.change_delay(vlc_tick_from_ms(20));
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(620), 480)),
            AoutDecStatus::Success
        );
        assert_eq!(shared.borrow().played_frames.len(), 3);
        assert_eq!(shared.borrow().played_frames[1].0.nb_samples, 960);

        // Restart with AOUT_RESTART_OUTPUT_DEC returns AoutDecStatus::Changed.
        stream.request_restart(AOUT_RESTART_OUTPUT_DEC);
        assert_eq!(
            stream.play(make_frame(vlc_tick_from_ms(630), 480)),
            AoutDecStatus::Changed
        );
        assert_eq!(stream.get_reset_stats(), (0, 3));
        assert_eq!(stream.get_reset_stats(), (0, 0));

        stream.notify_gain(0.75);
        assert_eq!(shared.borrow().gain_history, vec![0.75]);

        // Fallback deadline drain when supports_drain() == false.
        stream.drain();
        assert!(stream.is_drained());
        stream.delete();
        assert!(shared.borrow().output_deletes >= 2);
    }
}
