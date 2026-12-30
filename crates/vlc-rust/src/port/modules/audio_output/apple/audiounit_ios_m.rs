//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/audiounit_ios.m`
//! (AudioUnit output plugin for iOS).
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/apple/audiounit_ios.m`
//! - Copyright (C) 2012 - 2017 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Module descriptor metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "audiounit_ios";
pub const MODULE_DESCRIPTION: &str = "AudioUnit output for iOS";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 99;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_AUDIO_AOUT";
pub const MODULE_ADD_SW_GAIN: bool = true;

/// CoreAudio / AudioUnit constants used by `audiounit_ios.m`.
pub const NO_ERR: OsStatus = 0;
/// `kAudioUnitSubType_RemoteIO` (`'rioc'`).
pub const K_AUDIO_UNIT_SUB_TYPE_REMOTE_IO: u32 = u32::from_be_bytes(*b"rioc");
/// `kAudioOutputUnitProperty_EnableIO`.
pub const K_AUDIO_OUTPUT_UNIT_PROPERTY_ENABLE_IO: u32 = 2003;
/// `kAudioUnitScope_Output`.
pub const K_AUDIO_UNIT_SCOPE_OUTPUT: u32 = 2;
/// `AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation`.
pub const AV_AUDIO_SESSION_SET_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION: usize = 1;
/// Maximum channel count supported by VLC coreaudio common (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// FourCC codes commonly tested by `AOUT_FMT_HDMI` / `AOUT_FMT_SPDIF`.
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdl");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");

/// Apple `OSStatus` result code.
pub type OsStatus = i32;

/// Opaque handle representing an instantiated CoreAudio `AudioUnit`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioUnitHandle(pub u64);

/// Audio device mode (`enum au_dev`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AuDev {
    #[default]
    Pcm,
    Encoded,
}

/// Static descriptor entry mirroring `au_devs[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AuDeviceDesc {
    pub id: &'static str,
    pub name: &'static str,
    pub dev: AuDev,
}

/// Supported AudioUnit output device modes (`au_devs[]`).
pub const AU_DEVS: [AuDeviceDesc; 2] = [
    AuDeviceDesc {
        id: "pcm",
        name: "Up to 9 channels PCM output",
        dev: AuDev::Pcm,
    },
    AuDeviceDesc {
        id: "encoded",
        name: "Encoded output if available (via HDMI/SPDIF) or PCM output",
        dev: AuDev::Encoded,
    },
];

/// AVAudioSession output port classification (`enum port_type` from `avaudiosession_common.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PortType {
    #[default]
    Default,
    Usb,
    Hdmi,
    Headphones,
}

impl PortType {
    /// Human-readable port label matching the debug log in `Start()`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hdmi => "HDMI",
            Self::Usb => "USB",
            Self::Headphones => "Headphones",
            Self::Default => "Default",
        }
    }
}

/// `AVAudioSessionRouteChangeReason` values handled by `audioSessionRouteChange:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum RouteChangeReason {
    Unknown(isize),
    NewDeviceAvailable,
    OldDeviceUnavailable,
    CategoryChange,
    Override,
    WakeFromSleep,
    NoSuitableRouteForCategory,
    RouteConfigurationChange,
}

impl RouteChangeReason {
    /// Converts raw `NSInteger` reason values from `AVAudioSessionRouteChangeReasonKey`.
    pub const fn from_raw(raw: isize) -> Self {
        match raw {
            1 => Self::NewDeviceAvailable,
            2 => Self::OldDeviceUnavailable,
            3 => Self::CategoryChange,
            4 => Self::Override,
            6 => Self::WakeFromSleep,
            7 => Self::NoSuitableRouteForCategory,
            8 => Self::RouteConfigurationChange,
            other => Self::Unknown(other),
        }
    }

    pub const fn as_raw(self) -> isize {
        match self {
            Self::NewDeviceAvailable => 1,
            Self::OldDeviceUnavailable => 2,
            Self::CategoryChange => 3,
            Self::Override => 4,
            Self::WakeFromSleep => 6,
            Self::NoSuitableRouteForCategory => 7,
            Self::RouteConfigurationChange => 8,
            Self::Unknown(v) => v,
        }
    }
}

/// `AVAudioSessionInterruptionType` values handled by `handleInterruption:`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum InterruptionType {
    Ended,
    Began,
}

impl InterruptionType {
    /// Converts raw `NSUInteger` values from `AVAudioSessionInterruptionTypeKey`.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::Ended),
            1 => Some(Self::Began),
            _ => None,
        }
    }
}

/// Parsed notification payload for `AVAudioSessionInterruptionNotification`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct InterruptionNotification {
    pub interruption_type: Option<InterruptionType>,
    pub should_resume: bool,
}

/// Channel layout representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t` subset needed by `audiounit_ios.m`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u32,
    pub channel_type: AudioChannelType,
    pub is_hdmi: bool,
    pub is_spdif: bool,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::from_bytes(*b"f32l"),
            rate: 48_000,
            physical_channels: 0b11,
            channels: 2,
            channel_type: AudioChannelType::Bitmap,
            is_hdmi: false,
            is_spdif: false,
        }
    }
}

impl AudioSampleFormat {
    /// Returns channel count (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        if self.channels != 0 {
            self.channels
        } else {
            self.physical_channels.count_ones()
        }
    }

    /// Mirrors `AOUT_FMT_HDMI(fmt)`.
    pub const fn is_hdmi(&self) -> bool {
        self.is_hdmi
            || self.format.0 == VLC_CODEC_EAC3.0
            || self.format.0 == VLC_CODEC_MLP.0
            || self.format.0 == VLC_CODEC_TRUEHD.0
    }

    /// Mirrors `AOUT_FMT_SPDIF(fmt)`.
    pub const fn is_spdif(&self) -> bool {
        self.is_spdif
            || self.format.0 == VLC_CODEC_SPDIFL.0
            || self.format.0 == VLC_CODEC_SPDIFB.0
            || self.format.0 == VLC_CODEC_A52.0
            || self.format.0 == VLC_CODEC_DTS.0
    }

    /// Formats channel summary (`aout_FormatPrintChannels` approximation).
    pub fn channels_description(&self) -> String {
        format!("{}ch@{}Hz", self.nb_channels(), self.rate)
    }
}

/// Sink capability flags on `audio_output_t::current_sink_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SinkInfo {
    pub headphones: bool,
}

/// Common CoreAudio state (`struct aout_sys_common` from `coreaudio_common.h`).
#[derive(Debug, Clone, PartialEq)]
pub struct AoutSysCommon {
    pub underrun_size: usize,
    pub started: bool,
    pub b_paused: bool,
    pub b_muted: bool,
    pub b_draining: bool,
    pub b_device_lost: bool,
    pub drain_ticks: VlcTick,
    pub b_played: bool,
    pub out_size: usize,
    pub total_bytes: u64,
    pub first_pts: VlcTick,
    pub first_play_date: VlcTick,
    pub timing_report_last_written_bytes: usize,
    pub timing_report_delay_bytes: usize,
    pub au_latency_ticks: VlcTick,
    pub rate: i32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub dev_latency_ticks: VlcTick,
}

impl Default for AoutSysCommon {
    fn default() -> Self {
        Self {
            underrun_size: 0,
            started: false,
            b_paused: false,
            b_muted: false,
            b_draining: false,
            b_device_lost: false,
            drain_ticks: VLC_TICK_INVALID,
            b_played: false,
            out_size: 0,
            total_bytes: 0,
            first_pts: VLC_TICK_INVALID,
            first_play_date: VLC_TICK_INVALID,
            timing_report_last_written_bytes: 0,
            timing_report_delay_bytes: 0,
            au_latency_ticks: 0,
            rate: 0,
            bytes_per_frame: 0,
            frame_length: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            dev_latency_ticks: 0,
        }
    }
}

/// Private audio output descriptor (`aout_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct AoutSys {
    pub c: AoutSysCommon,
    pub au_unit: Option<AudioUnitHandle>,
    pub b_muted: bool,
    pub b_stopped: bool,
    pub au_dev: AuDev,
    pub output_latency_ticks: VlcTick,
    pub io_buffer_duration_ticks: VlcTick,
    pub soft_gain: f32,
    pub soft_mute: bool,
    pub current_sink_info: SinkInfo,
    pub observers_registered: bool,
    pub is_started: bool,
    pub logs: Vec<String>,
}

impl Default for AoutSys {
    fn default() -> Self {
        Self {
            c: AoutSysCommon::default(),
            au_unit: None,
            b_muted: false,
            b_stopped: false,
            au_dev: AuDev::Pcm,
            output_latency_ticks: 0,
            io_buffer_duration_ticks: 0,
            soft_gain: 1.0,
            soft_mute: false,
            current_sink_info: SinkInfo::default(),
            observers_registered: false,
            is_started: false,
            logs: Vec::new(),
        }
    }
}

/// Converts floating-point seconds (`NSTimeInterval` / `Float64`) into `VlcTick`.
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    if !sec.is_finite() {
        return 0;
    }
    (sec * (CLOCK_FREQ as f64)) as VlcTick
}

/// Formats CoreAudio `ca_LogErr` / `ca_LogWarn` messages consistently.
pub fn format_ca_osstatus_log(msg: &str, err: OsStatus) -> String {
    format!("{msg}, OSStatus: {err}")
}

/// Pure-Rust platform/coreaudio abstraction required by `audiounit_ios.m`.
///
/// Implementations bridge to iOS `AVAudioSession`, `AudioUnit`, `coreaudio_common`,
/// and VLC `aout_*` reporting primitives, or provide deterministic test doubles.
pub trait IosAudioBackend {
    fn ca_open(&mut self) -> VlcResult<()>;
    fn ca_pause(&mut self, pause: bool, date: VlcTick);
    fn ca_mute_set(&mut self, mute: bool);
    fn ca_play(&mut self, frame: VlcFrame, date: VlcTick);
    fn ca_set_alive_state(&mut self, alive: bool);
    fn ca_reset_device_latency(&mut self);

    fn avas_set_active(&mut self, active: bool, options: usize) -> VlcResult<()>;
    fn avas_prepare_format(&mut self, fmt: &mut AudioSampleFormat, spatial_audio: bool);
    fn avas_get_port_type(&self) -> VlcResult<PortType>;
    fn av_output_latency_sec(&self) -> f64;
    fn av_io_buffer_duration_sec(&self) -> f64;
    fn av_output_number_of_channels(&self) -> isize;

    fn register_observers(&mut self);
    fn remove_observers(&mut self);

    fn au_new_output_instance(&mut self, comp_sub_type: u32) -> Option<AudioUnitHandle>;
    fn audio_unit_set_enable_io(
        &mut self,
        unit: AudioUnitHandle,
        scope: u32,
        element: u32,
        enable: u32,
    ) -> OsStatus;
    fn au_initialize(
        &mut self,
        unit: AudioUnitHandle,
        fmt: &mut AudioSampleFormat,
        dev_latency_ticks: VlcTick,
    ) -> VlcResult<()>;
    fn au_uninitialize(&mut self, unit: AudioUnitHandle);
    fn audio_output_unit_start(&mut self, unit: AudioUnitHandle) -> OsStatus;
    fn audio_output_unit_stop(&mut self, unit: AudioUnitHandle) -> OsStatus;
    fn audio_component_instance_dispose(&mut self, unit: AudioUnitHandle) -> OsStatus;

    fn aout_restart_request(&mut self, restart_output: bool);
    fn aout_mute_report(&mut self, mute: bool);
    fn aout_device_report(&mut self, id: Option<&str>);
    fn aout_hotplug_report(&mut self, id: &str, name: &str);
    fn aout_soft_volume_init(&mut self);
    fn aout_soft_volume_start(&mut self);
}

/// Pure-Rust representation of the `audiounit_ios` `audio_output_t` + `AoutWrapper` instance.
pub struct AudioUnitIosOutput<B: IosAudioBackend> {
    pub sys: AoutSys,
    pub backend: B,
}

impl<B: IosAudioBackend + fmt::Debug> fmt::Debug for AudioUnitIosOutput<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioUnitIosOutput")
            .field("sys", &self.sys)
            .field("backend", &self.backend)
            .finish()
    }
}

impl<B: IosAudioBackend> AudioUnitIosOutput<B> {
    /// Ports `Open(vlc_object_t *obj)`.
    pub fn open(mut backend: B, spdif_enabled: bool) -> VlcResult<Self> {
        backend.ca_open()?;

        let mut sys = AoutSys {
            b_muted: false,
            au_dev: if spdif_enabled {
                AuDev::Encoded
            } else {
                AuDev::Pcm
            },
            ..AoutSys::default()
        };

        backend.aout_soft_volume_init();

        for dev in AU_DEVS {
            backend.aout_hotplug_report(dev.id, dev.name);
        }

        sys.logs.push(format!(
            "opened {MODULE_SHORTNAME} with default device {:?}",
            sys.au_dev
        ));

        Ok(Self { sys, backend })
    }

    /// Ports `Close(vlc_object_t *obj)`.
    pub fn close(mut self) {
        if self.sys.observers_registered {
            self.backend.remove_observers();
            self.sys.observers_registered = false;
        }
    }

    /// Ports `GetLatency(audio_output_t *p_aout)`.
    pub fn get_latency(&mut self) -> VlcTick {
        let mut latency_us: VlcTick = 0;
        let mut changed = false;

        let output_us = vlc_tick_from_sec_f64(self.backend.av_output_latency_sec());
        if output_us != self.sys.output_latency_ticks {
            self.sys.logs.push(format!(
                "Current device has a new outputLatency of {output_us}us"
            ));
            self.sys.output_latency_ticks = output_us;
            changed = true;
        }
        latency_us = latency_us.saturating_add(output_us);

        let buffer_us = vlc_tick_from_sec_f64(self.backend.av_io_buffer_duration_sec());
        if buffer_us != self.sys.io_buffer_duration_ticks {
            self.sys.logs.push(format!(
                "Current device has a new IOBufferDuration of {buffer_us}us"
            ));
            self.sys.io_buffer_duration_ticks = buffer_us;
            changed = true;
        }
        // IOBufferDuration is intentionally not added to latency_us because it is
        // already handled by the CoreAudio render callback.

        if changed {
            self.sys.logs.push(format!(
                "Current device has a new total latency of {latency_us}us"
            ));
        }

        latency_us
    }

    /// Ports `-[AoutWrapper audioSessionRouteChange:]`.
    pub fn audio_session_route_change(&mut self, reason: RouteChangeReason) {
        self.sys
            .logs
            .push(format!("Audio route changed: {}", reason.as_raw()));

        match reason {
            RouteChangeReason::NewDeviceAvailable | RouteChangeReason::OldDeviceUnavailable => {
                self.backend.aout_restart_request(false);
            }
            _ => {
                self.backend.ca_reset_device_latency();
            }
        }
    }

    /// Ports `-[AoutWrapper handleInterruption:]`.
    pub fn handle_interruption(&mut self, notification: &InterruptionNotification) {
        let Some(interruption_type) = notification.interruption_type else {
            return;
        };

        match interruption_type {
            InterruptionType::Began => {
                self.backend.ca_set_alive_state(false);
            }
            InterruptionType::Ended if notification.should_resume => {
                self.backend.ca_set_alive_state(true);
            }
            InterruptionType::Ended => {}
        }
    }

    /// Ports `Pause(audio_output_t *p_aout, bool pause, vlc_tick_t date)`.
    pub fn pause(&mut self, pause: bool, date: VlcTick) {
        // Start / stop the AudioUnit on pause so iOS accurately tracks playback state
        // across interruptions, lock screen, and multitasking views.
        if pause == self.sys.b_stopped {
            return;
        }

        let Some(au_unit) = self.sys.au_unit else {
            return;
        };

        if pause {
            let err = self.backend.audio_output_unit_stop(au_unit);
            if err != NO_ERR {
                self.sys
                    .logs
                    .push(format_ca_osstatus_log("AudioOutputUnitStop failed", err));
            }
            let _ = self.backend.avas_set_active(false, 0);
        } else if self.backend.avas_set_active(true, 0).is_ok() {
            let err = self.backend.audio_output_unit_start(au_unit);
            if err != NO_ERR {
                self.sys
                    .logs
                    .push(format_ca_osstatus_log("AudioOutputUnitStart failed", err));
                let _ = self.backend.avas_set_active(false, 0);
                // Do not un-pause: the render callback won't run and ca_Play would deadlock.
                return;
            }
        }

        self.sys.b_stopped = pause;
        self.backend.ca_pause(pause, date);
    }

    /// Ports `MuteSet(audio_output_t *p_aout, bool mute)`.
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        self.sys.b_muted = mute;
        self.backend.ca_mute_set(mute);
        self.backend.aout_mute_report(mute);
        Ok(())
    }

    /// Ports `Play(audio_output_t *p_aout, block_t *p_block, vlc_tick_t date)`.
    pub fn play(&mut self, frame: VlcFrame, date: VlcTick) {
        self.backend.ca_play(frame, date);
    }

    /// Ports `Start(audio_output_t *p_aout, audio_sample_format_t *restrict fmt)`.
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if fmt.nb_channels() == 0 || fmt.is_hdmi() {
            return Err(VlcError::Generic(
                "unsupported channel count or HDMI format".to_string(),
            ));
        }

        // No more passthrough since iOS 11.
        if fmt.is_spdif() {
            return Err(VlcError::Generic(
                "SPDIF passthrough is unsupported on iOS".to_string(),
            ));
        }

        self.sys.logs.push(format!(
            "VLC is looking for: {} {}",
            fmt.format,
            fmt.channels_description()
        ));

        self.sys.au_unit = None;
        self.sys.output_latency_ticks = 0;
        self.sys.io_buffer_duration_ticks = 0;

        self.backend.register_observers();
        self.sys.observers_registered = true;

        if self.backend.avas_set_active(true, 0).is_err() {
            self.backend.remove_observers();
            self.sys.observers_registered = false;
            return Err(VlcError::Generic(
                "failed to activate AVAudioSession".to_string(),
            ));
        }

        self.backend.avas_prepare_format(fmt, false);

        let port_type = match self.backend.avas_get_port_type() {
            Ok(pt) => pt,
            Err(err) => {
                self.cleanup_start_error();
                return Err(err);
            }
        };

        let out_channels = self.backend.av_output_number_of_channels();
        self.sys.logs.push(format!(
            "Output on {}, channel count: {out_channels}",
            port_type.as_str()
        ));

        self.sys.current_sink_info.headphones = port_type == PortType::Headphones;

        let Some(au_unit) = self
            .backend
            .au_new_output_instance(K_AUDIO_UNIT_SUB_TYPE_REMOTE_IO)
        else {
            self.cleanup_start_error();
            return Err(VlcError::Generic(
                "failed to create RemoteIO AudioUnit".to_string(),
            ));
        };
        self.sys.au_unit = Some(au_unit);

        let err = self.backend.audio_unit_set_enable_io(
            au_unit,
            K_AUDIO_UNIT_SCOPE_OUTPUT,
            0,
            1,
        );
        if err != NO_ERR {
            self.sys
                .logs
                .push(format_ca_osstatus_log("failed to set IO mode", err));
        }

        if let Err(init_err) = self.backend.au_initialize(au_unit, fmt, 0) {
            self.cleanup_start_error();
            return Err(init_err);
        }

        let start_err = self.backend.audio_output_unit_start(au_unit);
        if start_err != NO_ERR {
            self.sys.logs.push(format_ca_osstatus_log(
                "AudioOutputUnitStart failed",
                start_err,
            ));
            self.backend.au_uninitialize(au_unit);
            self.cleanup_start_error();
            return Err(VlcError::Generic(
                "AudioOutputUnitStart failed".to_string(),
            ));
        }

        fmt.channel_type = AudioChannelType::Bitmap;
        self.sys.b_stopped = false;
        self.sys.is_started = true;
        self.backend.aout_soft_volume_start();

        self.sys.logs.push(format!(
            "analog AudioUnit output successfully opened for {} {}",
            fmt.format,
            fmt.channels_description()
        ));

        Ok(())
    }

    fn cleanup_start_error(&mut self) {
        if let Some(au_unit) = self.sys.au_unit.take() {
            let _ = self.backend.audio_component_instance_dispose(au_unit);
        }
        let _ = self.backend.avas_set_active(
            false,
            AV_AUDIO_SESSION_SET_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION,
        );
        if self.sys.observers_registered {
            self.backend.remove_observers();
            self.sys.observers_registered = false;
        }
        self.sys.is_started = false;
        self.sys
            .logs
            .push("opening AudioUnit output failed".to_string());
    }

    /// Ports `Stop(audio_output_t *p_aout)`.
    pub fn stop(&mut self) {
        if self.sys.observers_registered {
            self.backend.remove_observers();
            self.sys.observers_registered = false;
        }

        if let Some(au_unit) = self.sys.au_unit.take() {
            if !self.sys.b_stopped {
                let err = self.backend.audio_output_unit_stop(au_unit);
                if err != NO_ERR {
                    self.sys
                        .logs
                        .push(format_ca_osstatus_log("AudioOutputUnitStop failed", err));
                }
            }

            self.backend.au_uninitialize(au_unit);

            let err = self.backend.audio_component_instance_dispose(au_unit);
            if err != NO_ERR {
                self.sys.logs.push(format_ca_osstatus_log(
                    "AudioComponentInstanceDispose failed",
                    err,
                ));
            }
        }

        let _ = self.backend.avas_set_active(
            false,
            AV_AUDIO_SESSION_SET_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION,
        );
        self.sys.is_started = false;
        self.sys.b_stopped = true;
    }

    /// Ports `DeviceSelect(audio_output_t *p_aout, const char *psz_id)`.
    pub fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
        let mut au_dev = AuDev::Pcm;

        if let Some(dev_id) = id {
            for entry in AU_DEVS {
                if entry.id == dev_id {
                    au_dev = entry.dev;
                    break;
                }
            }
        }

        if au_dev != self.sys.au_dev {
            self.sys.au_dev = au_dev;
            self.backend.aout_restart_request(true);
            self.sys.logs.push(format!(
                "selected audiounit device: {}",
                id.unwrap_or("(null)")
            ));
        }

        self.backend.aout_device_report(id);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockIosBackend {
        ca_open_fail: bool,
        avas_active: bool,
        avas_last_options: usize,
        avas_set_active_fail_on_activate: bool,
        port_type: PortType,
        port_type_fail: bool,
        output_latency_sec: f64,
        io_buffer_duration_sec: f64,
        output_channels: isize,
        observers_count: usize,
        next_unit_id: u64,
        au_new_fail: bool,
        au_init_fail: bool,
        au_start_status: OsStatus,
        au_stop_status: OsStatus,
        au_dispose_status: OsStatus,
        started_units: Vec<AudioUnitHandle>,
        stopped_units: Vec<AudioUnitHandle>,
        uninitialized_units: Vec<AudioUnitHandle>,
        disposed_units: Vec<AudioUnitHandle>,
        restart_requests: Vec<bool>,
        alive_states: Vec<bool>,
        latency_resets: usize,
        pause_calls: Vec<(bool, VlcTick)>,
        mute_reports: Vec<bool>,
        device_reports: Vec<Option<String>>,
        hotplug_reports: Vec<(String, String)>,
        soft_volume_init_called: bool,
        soft_volume_start_called: bool,
    }

    impl IosAudioBackend for MockIosBackend {
        fn ca_open(&mut self) -> VlcResult<()> {
            if self.ca_open_fail {
                Err(VlcError::Generic("ca_Open failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn ca_pause(&mut self, pause: bool, date: VlcTick) {
            self.pause_calls.push((pause, date));
        }

        fn ca_mute_set(&mut self, _mute: bool) {}

        fn ca_play(&mut self, _frame: VlcFrame, _date: VlcTick) {}

        fn ca_set_alive_state(&mut self, alive: bool) {
            self.alive_states.push(alive);
        }

        fn ca_reset_device_latency(&mut self) {
            self.latency_resets += 1;
        }

        fn avas_set_active(&mut self, active: bool, options: usize) -> VlcResult<()> {
            if active && self.avas_set_active_fail_on_activate {
                return Err(VlcError::Generic("AVAudioSession activation failed".to_string()));
            }
            self.avas_active = active;
            self.avas_last_options = options;
            Ok(())
        }

        fn avas_prepare_format(&mut self, _fmt: &mut AudioSampleFormat, _spatial_audio: bool) {}

        fn avas_get_port_type(&self) -> VlcResult<PortType> {
            if self.port_type_fail {
                Err(VlcError::Generic("port lookup failed".to_string()))
            } else {
                Ok(self.port_type)
            }
        }

        fn av_output_latency_sec(&self) -> f64 {
            self.output_latency_sec
        }

        fn av_io_buffer_duration_sec(&self) -> f64 {
            self.io_buffer_duration_sec
        }

        fn av_output_number_of_channels(&self) -> isize {
            self.output_channels
        }

        fn register_observers(&mut self) {
            self.observers_count += 1;
        }

        fn remove_observers(&mut self) {
            self.observers_count = self.observers_count.saturating_sub(1);
        }

        fn au_new_output_instance(&mut self, _comp_sub_type: u32) -> Option<AudioUnitHandle> {
            if self.au_new_fail {
                return None;
            }
            self.next_unit_id += 1;
            Some(AudioUnitHandle(self.next_unit_id))
        }

        fn audio_unit_set_enable_io(
            &mut self,
            _unit: AudioUnitHandle,
            _scope: u32,
            _element: u32,
            _enable: u32,
        ) -> OsStatus {
            NO_ERR
        }

        fn au_initialize(
            &mut self,
            _unit: AudioUnitHandle,
            _fmt: &mut AudioSampleFormat,
            _dev_latency_ticks: VlcTick,
        ) -> VlcResult<()> {
            if self.au_init_fail {
                Err(VlcError::Generic("au_Initialize failed".to_string()))
            } else {
                Ok(())
            }
        }

        fn au_uninitialize(&mut self, unit: AudioUnitHandle) {
            self.uninitialized_units.push(unit);
        }

        fn audio_output_unit_start(&mut self, unit: AudioUnitHandle) -> OsStatus {
            if self.au_start_status == NO_ERR {
                self.started_units.push(unit);
            }
            self.au_start_status
        }

        fn audio_output_unit_stop(&mut self, unit: AudioUnitHandle) -> OsStatus {
            if self.au_stop_status == NO_ERR {
                self.stopped_units.push(unit);
            }
            self.au_stop_status
        }

        fn audio_component_instance_dispose(&mut self, unit: AudioUnitHandle) -> OsStatus {
            self.disposed_units.push(unit);
            self.au_dispose_status
        }

        fn aout_restart_request(&mut self, restart_output: bool) {
            self.restart_requests.push(restart_output);
        }

        fn aout_mute_report(&mut self, mute: bool) {
            self.mute_reports.push(mute);
        }

        fn aout_device_report(&mut self, id: Option<&str>) {
            self.device_reports.push(id.map(str::to_string));
        }

        fn aout_hotplug_report(&mut self, id: &str, name: &str) {
            self.hotplug_reports
                .push((id.to_string(), name.to_string()));
        }

        fn aout_soft_volume_init(&mut self) {
            self.soft_volume_init_called = true;
        }

        fn aout_soft_volume_start(&mut self) {
            self.soft_volume_start_called = true;
        }
    }

    #[test]
    fn open_start_stop_and_headphones_sink() {
        let mut backend = MockIosBackend::default();
        backend.port_type = PortType::Headphones;
        backend.output_channels = 2;

        let mut aout = AudioUnitIosOutput::open(backend, false).expect("open succeeds");
        assert_eq!(aout.sys.au_dev, AuDev::Pcm);
        assert!(aout.backend.soft_volume_init_called);
        assert_eq!(aout.backend.hotplug_reports.len(), 2);

        let mut fmt = AudioSampleFormat {
            channel_type: AudioChannelType::Ambisonics,
            ..AudioSampleFormat::default()
        };
        aout.start(&mut fmt).expect("start succeeds");

        assert!(aout.sys.is_started);
        assert!(aout.sys.current_sink_info.headphones);
        assert_eq!(fmt.channel_type, AudioChannelType::Bitmap);
        assert!(aout.backend.avas_active);
        assert_eq!(aout.backend.observers_count, 1);
        assert!(aout.backend.soft_volume_start_called);

        aout.stop();
        assert!(!aout.sys.is_started);
        assert!(!aout.backend.avas_active);
        assert_eq!(
            aout.backend.avas_last_options,
            AV_AUDIO_SESSION_SET_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION
        );
        assert_eq!(aout.backend.observers_count, 0);
        assert_eq!(aout.backend.stopped_units.len(), 1);
        assert_eq!(aout.backend.uninitialized_units.len(), 1);
        assert_eq!(aout.backend.disposed_units.len(), 1);
    }

    #[test]
    fn get_latency_excludes_io_buffer_duration_from_total() {
        let mut backend = MockIosBackend::default();
        backend.output_latency_sec = 0.025;
        backend.io_buffer_duration_sec = 0.005;

        let mut aout = AudioUnitIosOutput::open(backend, false).expect("open succeeds");
        let latency = aout.get_latency();
        assert_eq!(latency, 25_000);
        assert_eq!(aout.sys.output_latency_ticks, 25_000);
        assert_eq!(aout.sys.io_buffer_duration_ticks, 5_000);

        // Calling again with unchanged values still returns outputLatency only.
        assert_eq!(aout.get_latency(), 25_000);
    }

    #[test]
    fn pause_resume_and_start_failure_keep_stopped_state_consistent() {
        let backend = MockIosBackend::default();
        let mut aout = AudioUnitIosOutput::open(backend, true).expect("open succeeds");
        assert_eq!(aout.sys.au_dev, AuDev::Encoded);

        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt).expect("start succeeds");

        aout.pause(true, 1_000);
        assert!(aout.sys.b_stopped);
        assert!(!aout.backend.avas_active);
        assert_eq!(aout.backend.pause_calls, vec![(true, 1_000)]);

        // If AudioOutputUnitStart fails when unpausing, b_stopped must remain true.
        aout.backend.au_start_status = -50;
        aout.pause(false, 2_000);
        assert!(aout.sys.b_stopped);
        assert!(!aout.backend.avas_active);
        assert_eq!(aout.backend.pause_calls.len(), 1);

        // Succeeding unpause restores running state.
        aout.backend.au_start_status = NO_ERR;
        aout.pause(false, 3_000);
        assert!(!aout.sys.b_stopped);
        assert!(aout.backend.avas_active);
        assert_eq!(aout.backend.pause_calls, vec![(true, 1_000), (false, 3_000)]);
    }

    #[test]
    fn route_change_interruption_and_device_select_behavior() {
        let backend = MockIosBackend::default();
        let mut aout = AudioUnitIosOutput::open(backend, false).expect("open succeeds");

        aout.audio_session_route_change(RouteChangeReason::NewDeviceAvailable);
        aout.audio_session_route_change(RouteChangeReason::CategoryChange);
        assert_eq!(aout.backend.restart_requests, vec![false]);
        assert_eq!(aout.backend.latency_resets, 1);

        aout.handle_interruption(&InterruptionNotification {
            interruption_type: Some(InterruptionType::Began),
            should_resume: false,
        });
        aout.handle_interruption(&InterruptionNotification {
            interruption_type: Some(InterruptionType::Ended),
            should_resume: false,
        });
        aout.handle_interruption(&InterruptionNotification {
            interruption_type: Some(InterruptionType::Ended),
            should_resume: true,
        });
        assert_eq!(aout.backend.alive_states, vec![false, true]);

        aout.device_select(Some("encoded")).expect("device_select ok");
        assert_eq!(aout.sys.au_dev, AuDev::Encoded);
        assert_eq!(aout.backend.restart_requests, vec![false, true]);
        assert_eq!(
            aout.backend.device_reports,
            vec![Some("encoded".to_string())]
        );
    }

    #[test]
    fn start_rejects_spdif_and_cleans_up_on_unit_start_error() {
        let mut backend = MockIosBackend::default();
        backend.au_start_status = -10863;
        let mut aout = AudioUnitIosOutput::open(backend, false).expect("open succeeds");

        let mut spdif_fmt = AudioSampleFormat {
            format: VLC_CODEC_A52,
            ..AudioSampleFormat::default()
        };
        assert!(aout.start(&mut spdif_fmt).is_err());

        let mut pcm_fmt = AudioSampleFormat::default();
        assert!(aout.start(&mut pcm_fmt).is_err());
        assert!(!aout.sys.is_started);
        assert!(aout.sys.au_unit.is_none());
        assert_eq!(aout.backend.observers_count, 0);
        assert_eq!(aout.backend.uninitialized_units.len(), 1);
        assert_eq!(aout.backend.disposed_units.len(), 1);
    }
}
