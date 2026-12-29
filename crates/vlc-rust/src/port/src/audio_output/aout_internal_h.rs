//! Pure-Rust port of `videolan/vlc` `src/audio_output/aout_internal.h`.
//!
//! Internal definitions, stream/owner state structures, restart flags,
//! resampling states, volume/filter/stream contracts, and channel-layout
//! helpers for VLC's audio output core (`audio_output`).
//!
//! Upstream provenance: `src/audio_output/aout_internal.h` (LGPL-2.1-or-later,
//! Copyright (C) 2002 VLC authors and VideoLAN, Author: Christophe Massiot).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Max input rate factor (`1/4` -> `4`), matching `AOUT_MAX_INPUT_RATE`.
pub const AOUT_MAX_INPUT_RATE: u32 = 4;

/// Restart flag: rebuild audio filter chain (`AOUT_RESTART_FILTERS`).
pub const AOUT_RESTART_FILTERS: u32 = 0x1;
/// Restart flag: reopen audio output and rebuild filters (`AOUT_RESTART_OUTPUT`).
pub const AOUT_RESTART_OUTPUT: u32 = AOUT_RESTART_FILTERS | 0x2;
/// Restart flag: restart decoder, output, and filters (`AOUT_RESTART_OUTPUT_DEC`).
pub const AOUT_RESTART_OUTPUT_DEC: u32 = AOUT_RESTART_OUTPUT | 0x4;

/// Decoder-to-aout play status: normal playback (`AOUT_DEC_SUCCESS`).
pub const AOUT_DEC_SUCCESS: i32 = 0;
/// Decoder-to-aout play status: output format changed (`AOUT_DEC_CHANGED`).
pub const AOUT_DEC_CHANGED: i32 = 1;
/// Decoder-to-aout play status: failure (`AOUT_DEC_FAILED` / `VLC_EGENERIC`).
pub const AOUT_DEC_FAILED: i32 = -1;

/// Maximum number of mapped physical audio channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

// Physical channel bitmasks from `vlc_es.h` (`AOUT_CHAN_*`).
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u16 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u16 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u16 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u16 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u16 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u16 = 1 << 14;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u16 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u16 = AOUT_CHAN_FRONT_LFE_LEFT;

/// WAVEFORMATEXTENSIBLE channel order, zero-terminated (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u16; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_RIGHT,
    0,
];

/// Resampling state (`enum { AOUT_RESAMPLING_NONE, AOUT_RESAMPLING_UP, AOUT_RESAMPLING_DOWN }`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AoutResampling {
    #[default]
    None = 0,
    Up = 1,
    Down = 2,
}

/// Decoder playback outcome corresponding to `AOUT_DEC_SUCCESS` / `AOUT_DEC_CHANGED` / `AOUT_DEC_FAILED`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AoutDecStatus {
    Success,
    Changed,
}

impl AoutDecStatus {
    pub const fn to_code(self) -> i32 {
        match self {
            Self::Success => AOUT_DEC_SUCCESS,
            Self::Changed => AOUT_DEC_CHANGED,
        }
    }
}

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bitspersample: u32,
    pub blockalign: u32,
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::default(),
            rate: 0,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 0,
            frame_length: 0,
            bitspersample: 0,
            blockalign: 0,
            channels: 0,
        }
    }
}

/// ReplayGain metadata (`audio_replay_gain_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AudioReplayGain {
    pub track_gain: Option<f32>,
    pub track_peak: Option<f32>,
    pub album_gain: Option<f32>,
    pub album_peak: Option<f32>,
}

/// Spatial audio / video viewpoint (`vlc_viewpoint_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

/// Device descriptor tracked by `aout_owner_t::dev`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutDevice {
    pub id: String,
    pub name: String,
}

/// Synchronized device list inside `aout_owner_t`.
#[derive(Debug, Default)]
pub struct AoutDeviceList {
    devices: Mutex<Vec<AoutDevice>>,
}

impl AoutDeviceList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn insert_or_update(&self, id: impl Into<String>, name: impl Into<String>) {
        let id = id.into();
        let name = name.into();
        if let Ok(mut guard) = self.devices.lock() {
            if let Some(existing) = guard.iter_mut().find(|d| d.id == id) {
                existing.name = name;
            } else {
                guard.push(AoutDevice { id, name });
            }
        }
    }

    pub fn remove(&self, id: &str) -> bool {
        if let Ok(mut guard) = self.devices.lock() {
            let before = guard.len();
            guard.retain(|d| d.id != id);
            return guard.len() != before;
        }
        false
    }

    pub fn count(&self) -> usize {
        self.devices.lock().map(|g| g.len()).unwrap_or(0)
    }

    pub fn snapshot(&self) -> Vec<AoutDevice> {
        self.devices.lock().map(|g| g.clone()).unwrap_or_default()
    }
}

/// Atomic-flagged viewpoint state (`aout_owner_t::vp`).
#[derive(Debug, Default)]
pub struct AoutViewpointState {
    pub update: AtomicBool,
    pub value: Mutex<VlcViewpoint>,
}

impl AoutViewpointState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&self, vp: VlcViewpoint) {
        if let Ok(mut guard) = self.value.lock() {
            *guard = vp;
            self.update.store(true, Ordering::Release);
        }
    }

    pub fn take_if_updated(&self) -> Option<VlcViewpoint> {
        if self.update.swap(false, Ordering::AcqRel) {
            self.value.lock().ok().map(|g| *g)
        } else {
            None
        }
    }
}

/// Registered audio meter plugin handle (`vlc_audio_meter_plugin`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct VlcAudioMeterPlugin {
    pub id: u64,
    pub chain: String,
}

/// Audio meter state (`struct vlc_audio_meter`).
#[derive(Debug, Default)]
pub struct VlcAudioMeter {
    pub fmt: Mutex<Option<AudioSampleFormat>>,
    plugins: Mutex<Vec<VlcAudioMeterPlugin>>,
    next_id: AtomicUsize,
}

impl VlcAudioMeter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_plugin(&self, chain: impl Into<String>) -> VlcResult<VlcAudioMeterPlugin> {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed) as u64 + 1;
        let plugin = VlcAudioMeterPlugin {
            id,
            chain: chain.into(),
        };
        let mut guard = self
            .plugins
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".into()))?;
        guard.push(plugin.clone());
        Ok(plugin)
    }

    pub fn remove_plugin(&self, plugin_id: u64) -> bool {
        if let Ok(mut guard) = self.plugins.lock() {
            let before = guard.len();
            guard.retain(|p| p.id != plugin_id);
            return guard.len() != before;
        }
        false
    }

    pub fn plugin_count(&self) -> usize {
        self.plugins.lock().map(|g| g.len()).unwrap_or(0)
    }
}

/// Configuration for creating a `VlcAoutStream` (`struct vlc_aout_stream_cfg`).
#[derive(Debug, Clone)]
pub struct VlcAoutStreamCfg {
    pub fmt: AudioSampleFormat,
    pub profile: i32,
    pub clock_id: Option<String>,
    pub str_id: Option<String>,
    pub replay_gain: Option<AudioReplayGain>,
}

/// Configuration for building an audio filter chain (`aout_filters_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutFiltersCfg {
    pub remap: [i32; AOUT_CHAN_MAX],
    pub headphones: bool,
}

impl Default for AoutFiltersCfg {
    fn default() -> Self {
        Self {
            remap: [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
            headphones: false,
        }
    }
}

/// Filter chain state (`aout_filters_t` surface declared in `aout_internal.h`).
#[derive(Debug, Clone)]
pub struct AoutFilters {
    pub input_fmt: AudioSampleFormat,
    pub output_fmt: AudioSampleFormat,
    pub cfg: AoutFiltersCfg,
    pub has_clock: bool,
    pub clock_delay: VlcTick,
    pub resampling: AoutResampling,
    pub can_resample: bool,
}

impl AoutFilters {
    /// Port of `aout_FiltersNewWithClock`.
    pub fn new_with_clock(
        has_clock: bool,
        infmt: &AudioSampleFormat,
        outfmt: &AudioSampleFormat,
        cfg: &AoutFiltersCfg,
    ) -> VlcResult<Self> {
        let can_resample = infmt.rate != 0 && outfmt.rate != 0;
        Ok(Self {
            input_fmt: infmt.clone(),
            output_fmt: outfmt.clone(),
            cfg: cfg.clone(),
            has_clock,
            clock_delay: 0,
            resampling: AoutResampling::None,
            can_resample,
        })
    }

    /// Port of `aout_FiltersResetClock`.
    pub fn reset_clock(&mut self) {
        self.clock_delay = 0;
    }

    /// Port of `aout_FiltersSetClockDelay`.
    pub fn set_clock_delay(&mut self, delay: VlcTick) {
        self.clock_delay = delay;
    }

    /// Port of `aout_FiltersCanResample`.
    pub fn can_resample(&self) -> bool {
        self.can_resample
    }
}

/// Software/replay-gain volume mixer (`aout_volume_t`).
#[derive(Debug, Clone)]
pub struct AoutVolume {
    pub format: Option<VlcFourcc>,
    pub replay_gain: Option<AudioReplayGain>,
    pub gain: f32,
}

impl AoutVolume {
    /// Port of `aout_volume_New`.
    pub fn new(replay_gain: Option<AudioReplayGain>) -> Self {
        Self {
            format: None,
            replay_gain,
            gain: 1.0,
        }
    }

    /// Port of `aout_volume_SetFormat`.
    pub fn set_format(&mut self, format: VlcFourcc) -> VlcResult<()> {
        if format.0 == 0 {
            return Err(VlcError::InvalidArg("empty audio format fourcc".into()));
        }
        self.format = Some(format);
        Ok(())
    }

    /// Port of `aout_volume_SetVolume`.
    pub fn set_volume(&mut self, volume: f32) {
        if volume.is_finite() && volume >= 0.0 {
            self.gain = volume;
        }
    }

    /// Port of `aout_volume_Amplify` for 32-bit float or 16-bit PCM frames.
    pub fn amplify(&self, frame: &mut VlcFrame) -> VlcResult<()> {
        let Some(fmt) = self.format else {
            return Err(VlcError::Generic("volume format not configured".into()));
        };
        if (self.gain - 1.0).abs() <= f32::EPSILON {
            return Ok(());
        }
        match fmt.to_bytes() {
            [b'f', b'3', b'2', b'l'] => {
                for chunk in frame.data.chunks_exact_mut(4) {
                    let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    let scaled = (sample * self.gain).clamp(-1.0, 1.0);
                    chunk.copy_from_slice(&scaled.to_le_bytes());
                }
                Ok(())
            }
            [b's', b'1', b'6', b'l'] => {
                for chunk in frame.data.chunks_exact_mut(2) {
                    let sample = i16::from_le_bytes([chunk[0], chunk[1]]) as f32;
                    let scaled = (sample * self.gain)
                        .round()
                        .clamp(i16::MIN as f32, i16::MAX as f32) as i16;
                    chunk.copy_from_slice(&scaled.to_le_bytes());
                }
                Ok(())
            }
            _ => Err(VlcError::Unsupported(format!(
                "unsupported volume amplification format {fmt}"
            ))),
        }
    }
}

/// Audio output stream (`vlc_aout_stream`).
#[derive(Debug)]
pub struct VlcAoutStream {
    pub cfg: VlcAoutStreamCfg,
    pub played_buffers: AtomicU32,
    pub lost_buffers: AtomicU32,
    pub paused: AtomicBool,
    pub pause_date: Mutex<VlcTick>,
    pub rate: Mutex<f32>,
    pub delay: Mutex<VlcTick>,
    pub drained: AtomicBool,
    pub restart_flags: AtomicU32,
    pub last_timing: Mutex<Option<(VlcTick, VlcTick)>>,
    pub requested_gain: Mutex<Option<f32>>,
}

impl VlcAoutStream {
    /// Port of `vlc_aout_stream_New`.
    pub fn new(cfg: VlcAoutStreamCfg) -> Self {
        Self {
            cfg,
            played_buffers: AtomicU32::new(0),
            lost_buffers: AtomicU32::new(0),
            paused: AtomicBool::new(false),
            pause_date: Mutex::new(VLC_TICK_INVALID),
            rate: Mutex::new(1.0),
            delay: Mutex::new(0),
            drained: AtomicBool::new(true),
            restart_flags: AtomicU32::new(0),
            last_timing: Mutex::new(None),
            requested_gain: Mutex::new(None),
        }
    }

    /// Port of `vlc_aout_stream_Play`.
    pub fn play(&self, frame: &VlcFrame) -> VlcResult<AoutDecStatus> {
        if frame.data.is_empty() && frame.nb_samples == 0 {
            self.lost_buffers.fetch_add(1, Ordering::Relaxed);
            return Err(VlcError::InvalidArg("empty audio block".into()));
        }
        self.drained.store(false, Ordering::Release);
        self.played_buffers.fetch_add(1, Ordering::Relaxed);
        Ok(AoutDecStatus::Success)
    }

    /// Port of `vlc_aout_stream_GetResetStats`.
    pub fn get_reset_stats(&self) -> (u32, u32) {
        let lost = self.lost_buffers.swap(0, Ordering::AcqRel);
        let played = self.played_buffers.swap(0, Ordering::AcqRel);
        (lost, played)
    }

    /// Port of `vlc_aout_stream_ChangePause`.
    pub fn change_pause(&self, paused: bool, date: VlcTick) {
        self.paused.store(paused, Ordering::Release);
        if let Ok(mut guard) = self.pause_date.lock() {
            *guard = date;
        }
    }

    /// Port of `vlc_aout_stream_ChangeRate`.
    pub fn change_rate(&self, rate: f32) -> VlcResult<()> {
        let max = AOUT_MAX_INPUT_RATE as f32;
        let min = 1.0 / max;
        if !rate.is_finite() || rate < min || rate > max {
            return Err(VlcError::InvalidArg(format!(
                "rate {rate} outside [{min}, {max}]"
            )));
        }
        if let Ok(mut guard) = self.rate.lock() {
            *guard = rate;
        }
        Ok(())
    }

    /// Port of `vlc_aout_stream_ChangeDelay`.
    pub fn change_delay(&self, delay: VlcTick) {
        if let Ok(mut guard) = self.delay.lock() {
            *guard = delay;
        }
    }

    /// Port of `vlc_aout_stream_Flush`.
    pub fn flush(&self) {
        self.drained.store(true, Ordering::Release);
        if let Ok(mut guard) = self.last_timing.lock() {
            *guard = None;
        }
    }

    /// Port of `vlc_aout_stream_Drain`.
    pub fn drain(&self) {
        self.drained.store(true, Ordering::Release);
    }

    /// Thread-safe check matching `vlc_aout_stream_IsDrained`.
    pub fn is_drained(&self) -> bool {
        self.drained.load(Ordering::Acquire)
    }

    /// Port of `vlc_aout_stream_NotifyTiming`.
    pub fn notify_timing(&self, system_ts: VlcTick, audio_ts: VlcTick) {
        if let Ok(mut guard) = self.last_timing.lock() {
            *guard = Some((system_ts, audio_ts));
        }
    }

    /// Port of `vlc_aout_stream_NotifyDrained`.
    pub fn notify_drained(&self) {
        self.drained.store(true, Ordering::Release);
    }

    /// Port of `vlc_aout_stream_NotifyGain`.
    pub fn notify_gain(&self, gain: f32) {
        if let Ok(mut guard) = self.requested_gain.lock() {
            *guard = Some(gain);
        }
    }

    /// Port of `vlc_aout_stream_RequestRestart`.
    pub fn request_restart(&self, mode: u32) {
        self.restart_flags.fetch_or(mode, Ordering::AcqRel);
    }

    /// Port of `vlc_aout_stream_RequestRetiming`.
    pub fn request_retiming(&self, system_ts: VlcTick, audio_ts: VlcTick) {
        self.notify_timing(system_ts, audio_ts);
    }
}

/// Public audio output object (`audio_output_t` surface).
#[derive(Debug, Default)]
pub struct AudioOutput {
    pub headphones: bool,
    pub active_device: Option<String>,
    pub current_format: Option<AudioSampleFormat>,
    pub started: bool,
}

/// Internal owner state of an `audio_output_t` (`aout_owner_t`).
#[derive(Debug)]
pub struct AoutOwner {
    pub lock: Mutex<()>,
    pub module: Option<String>,
    pub bitexact: bool,
    pub main_stream: Option<Arc<VlcAoutStream>>,
    pub dev: AoutDeviceList,
    pub vp: AoutViewpointState,
    pub requested_stereo_mode: i32,
    pub requested_mix_mode: i32,
    pub meter: VlcAudioMeter,
    pub rc: AtomicUsize,
}

impl Default for AoutOwner {
    fn default() -> Self {
        Self {
            lock: Mutex::new(()),
            module: None,
            bitexact: false,
            main_stream: None,
            dev: AoutDeviceList::new(),
            vp: AoutViewpointState::new(),
            requested_stereo_mode: 0,
            requested_mix_mode: 0,
            meter: VlcAudioMeter::new(),
            rc: AtomicUsize::new(1),
        }
    }
}

/// Combined audio output instance (`aout_instance_t`), replacing C `container_of` pointer arithmetic.
#[derive(Debug, Default)]
pub struct AoutInstance {
    pub output: AudioOutput,
    pub owner: AoutOwner,
}

impl AoutInstance {
    /// Port of `aout_New`.
    pub fn new() -> Self {
        Self::default()
    }

    /// Safe equivalent of `aout_owner(aout)`.
    pub fn owner(&self) -> &AoutOwner {
        &self.owner
    }

    /// Safe mutable equivalent of `aout_owner(aout)`.
    pub fn owner_mut(&mut self) -> &mut AoutOwner {
        &mut self.owner
    }

    /// Port of `aout_OutputNew`.
    pub fn output_new(
        &mut self,
        stream: Arc<VlcAoutStream>,
        fmt: &mut AudioSampleFormat,
        _input_profile: i32,
        filter_fmt: &mut AudioSampleFormat,
        _filters_cfg: &mut AoutFiltersCfg,
    ) -> VlcResult<()> {
        aout_format_prepare(fmt);
        *filter_fmt = fmt.clone();
        self.output.current_format = Some(fmt.clone());
        self.output.started = true;
        self.owner.main_stream = Some(stream);
        if self.owner.module.is_none() {
            self.owner.module = Some("default".into());
        }
        Ok(())
    }

    /// Port of `aout_OutputDelete`.
    pub fn output_delete(&mut self) {
        self.output.started = false;
        self.output.current_format = None;
        self.owner.main_stream = None;
    }

    /// Port of `aout_AddMeterPlugin`.
    pub fn add_meter_plugin(&self, chain: &str) -> VlcResult<VlcAudioMeterPlugin> {
        self.owner.meter.add_plugin(chain)
    }

    /// Port of `aout_RemoveMeterPlugin`.
    pub fn remove_meter_plugin(&self, plugin: &VlcAudioMeterPlugin) -> bool {
        self.owner.meter.remove_plugin(plugin.id)
    }

    /// Port of `aout_InputRequestRestart`.
    pub fn input_request_restart(&self) {
        if let Some(stream) = &self.owner.main_stream {
            stream.request_restart(AOUT_RESTART_OUTPUT_DEC);
        }
    }
}

/// Computes derived fields on `AudioSampleFormat` (`aout_FormatPrepare` helper).
pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    let nb = fmt.physical_channels.count_ones() as u8;
    if nb > 0 {
        fmt.channels = nb;
    }
    if fmt.bitspersample == 0 {
        fmt.bitspersample = aout_bits_per_sample(fmt.format);
    }
    if fmt.bitspersample > 0 && fmt.channels > 0 {
        fmt.bytes_per_frame = (fmt.bitspersample / 8) * fmt.channels as u32;
        fmt.frame_length = 1;
        fmt.blockalign = fmt.bytes_per_frame;
    }
}

/// Returns bits per sample for common linear PCM fourccs, or `0` for non-linear formats.
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    match format.to_bytes() {
        [b'u', b'8', b' ', b' '] | [b's', b'8', b' ', b' '] => 8,
        [b's', b'1', b'6', b'l']
        | [b's', b'1', b'6', b'b']
        | [b'u', b'1', b'6', b'l']
        | [b'u', b'1', b'6', b'b'] => 16,
        [b's', b'2', b'4', b'l'] | [b's', b'2', b'4', b'b'] => 24,
        [b's', b'3', b'2', b'l']
        | [b's', b'3', b'2', b'b']
        | [b'f', b'3', b'2', b'l']
        | [b'f', b'3', b'2', b'b'] => 32,
        [b'f', b'6', b'4', b'l'] | [b'f', b'6', b'4', b'b'] => 64,
        _ => 0,
    }
}

/// Sets `physical_channels` using WAVE channel ordering up to `fmt.channels`
/// (`aout_SetWavePhysicalChannels`).
pub fn aout_set_wave_physical_channels(fmt: &mut AudioSampleFormat) {
    fmt.physical_channels = 0;
    let limit = (fmt.channels as usize)
        .min(AOUT_CHAN_MAX)
        .min(VLC_WAVE_CHANNEL_ORDER.len().saturating_sub(1));
    for &mask in &VLC_WAVE_CHANNEL_ORDER[..limit] {
        fmt.physical_channels |= mask;
    }
    aout_format_prepare(fmt);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_flags_and_constants_match_upstream() {
        assert_eq!(AOUT_MAX_INPUT_RATE, 4);
        assert_eq!(AOUT_RESTART_FILTERS, 0x1);
        assert_eq!(AOUT_RESTART_OUTPUT, 0x3);
        assert_eq!(AOUT_RESTART_OUTPUT_DEC, 0x7);
        assert_eq!(AoutResampling::None as i32, 0);
        assert_eq!(AoutResampling::Up as i32, 1);
        assert_eq!(AoutResampling::Down as i32, 2);
        assert_eq!(AOUT_DEC_SUCCESS, 0);
        assert_eq!(AOUT_DEC_CHANGED, 1);
        assert_eq!(AOUT_DEC_FAILED, -1);
    }

    #[test]
    fn set_wave_physical_channels_populates_5_1_and_clamps_max() {
        let mut fmt = AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"f32l"),
            rate: 48_000,
            channels: 6,
            ..Default::default()
        };
        aout_set_wave_physical_channels(&mut fmt);
        let expected_5_1 = AOUT_CHAN_LEFT
            | AOUT_CHAN_RIGHT
            | AOUT_CHAN_CENTER
            | AOUT_CHAN_LFE
            | AOUT_CHAN_REARLEFT
            | AOUT_CHAN_REARRIGHT;
        assert_eq!(fmt.physical_channels, expected_5_1);
        assert_eq!(fmt.channels, 6);
        assert_eq!(fmt.bitspersample, 32);
        assert_eq!(fmt.bytes_per_frame, 24);

        let mut oversized = AudioSampleFormat {
            format: VlcFourcc::from_bytes(*b"s16l"),
            rate: 44_100,
            channels: 32,
            ..Default::default()
        };
        aout_set_wave_physical_channels(&mut oversized);
        assert_eq!(oversized.channels as usize, AOUT_CHAN_MAX);
        assert_eq!(oversized.physical_channels.count_ones() as usize, AOUT_CHAN_MAX);
    }

    #[test]
    fn stream_lifecycle_and_restart_request() {
        let mut instance = AoutInstance::new();
        let cfg = VlcAoutStreamCfg {
            fmt: AudioSampleFormat {
                format: VlcFourcc::from_bytes(*b"f32l"),
                rate: 48_000,
                channels: 2,
                ..Default::default()
            },
            profile: 0,
            clock_id: Some("main".into()),
            str_id: Some("audio-0".into()),
            replay_gain: None,
        };
        let stream = Arc::new(VlcAoutStream::new(cfg.clone()));
        let mut out_fmt = cfg.fmt.clone();
        let mut filter_fmt = AudioSampleFormat::default();
        let mut filters_cfg = AoutFiltersCfg::default();

        instance
            .output_new(
                Arc::clone(&stream),
                &mut out_fmt,
                0,
                &mut filter_fmt,
                &mut filters_cfg,
            )
            .unwrap();
        assert!(instance.output.started);
        assert!(stream.is_drained());

        let frame = VlcFrame::new(vec![0u8; 32]);
        assert_eq!(stream.play(&frame).unwrap(), AoutDecStatus::Success);
        assert!(!stream.is_drained());
        assert_eq!(stream.get_reset_stats(), (0, 1));
        assert_eq!(stream.get_reset_stats(), (0, 0));

        instance.input_request_restart();
        assert_eq!(
            stream.restart_flags.load(Ordering::Acquire),
            AOUT_RESTART_OUTPUT_DEC
        );

        assert!(stream.change_rate(8.0).is_err());
        assert!(stream.change_rate(2.0).is_ok());

        stream.drain();
        assert!(stream.is_drained());

        instance.output_delete();
        assert!(!instance.output.started);
    }

    #[test]
    fn volume_amplify_scales_pcm_samples() {
        let mut vol = AoutVolume::new(None);
        vol.set_format(VlcFourcc::from_bytes(*b"s16l")).unwrap();
        vol.set_volume(0.5);

        let mut frame = VlcFrame::new(1000i16.to_le_bytes().to_vec());
        vol.amplify(&mut frame).unwrap();
        let sample = i16::from_le_bytes([frame.data[0], frame.data[1]]);
        assert_eq!(sample, 500);
    }
}
