//! Pure-Rust port of `videolan/vlc` `modules/audio_output/mmdevice.c`.
//!
//! Windows Multimedia Device API (MMDevice) audio output plugin for VLC.
//!
//! Upstream provenance:
//! - Original file: `modules/audio_output/mmdevice.c` (~1591 LOC) and companion
//!   header definitions from `modules/audio_output/mmdevice.h`
//! - Copyright (C) 2012-2017 Rémi Denis-Courmont
//! - Licensed under GNU Lesser General Public License v2.1 or later
//!   (LGPL-2.1-or-later) / GPL-2.0-or-later.
//!
//! Implements the MMDevice audio output lifecycle (`Open`, `Close`, `Start`,
//! `Stop`, `Play`, `Pause`, `Flush`, `VolumeSet`, `MuteSet`, `DeviceSelect`),
//! the background MTA session control thread (`MMThread`, `MMSession`,
//! `MMSessionMainloop`), cubic volume tapering with software gain overflow,
//! COM notification handlers (`IMMNotificationClient`, `IAudioSessionEvents`,
//! `IAudioVolumeDuckNotification`), stream owner queueing/timer scheduling,
//! S/PDIF & HDMI passthrough gating, and device enumeration (`ReloadAudioDevices`).

use std::collections::VecDeque;
use std::fmt;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::prelude::*;

/// Module short name (`set_shortname("MMDevice")`).
pub const MODULE_SHORTNAME: &str = "MMDevice";
/// Module description (`set_description(N_("Windows Multimedia Device output"))`).
pub const MODULE_DESCRIPTION: &str = "Windows Multimedia Device output";
/// Module capability (`set_capability("audio output", 150)`).
pub const MODULE_CAPABILITY: &str = "audio output";
/// Module capability priority score (`150`).
pub const MODULE_SCORE: i32 = 150;
/// Module subcategory (`SUBCAT_AUDIO_AOUT`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_AUDIO_AOUT";

/// Empty sentinel string representing the default Windows audio output device (`default_device_b`).
pub const DEFAULT_DEVICE_ID: &str = "";
/// Localized fallback label for the default device (`_("Default")`).
pub const DEFAULT_DEVICE_DISPLAY: &str = "Default";

/// Configuration variable name for the stream backend (`"mmdevice-backend"`).
pub const CFG_MMDEVICE_BACKEND: &str = "mmdevice-backend";
/// Default stream backend (`"any"`).
pub const CFG_MMDEVICE_BACKEND_DEFAULT: &str = "any";
/// Configuration variable name for HDMI/SPDIF passthrough (`"mmdevice-passthrough"`).
pub const CFG_MMDEVICE_PASSTHROUGH: &str = "mmdevice-passthrough";
/// Configuration variable name for selected output device (`"mmdevice-audio-device"`).
pub const CFG_MMDEVICE_AUDIO_DEVICE: &str = "mmdevice-audio-device";
/// Configuration variable name for initial volume (`"mmdevice-volume"`).
pub const CFG_MMDEVICE_VOLUME: &str = "mmdevice-volume";
/// Configuration variable name for persistent volume GUID (`"volume-save"`).
pub const CFG_VOLUME_SAVE: &str = "volume-save";
/// Configuration variable name for session display name (`"user-agent"`).
pub const CFG_USER_AGENT: &str = "user-agent";

/// Default volume (`1.0f`).
pub const MM_VOLUME_DEFAULT: f32 = 1.0;
/// Minimum allowed volume (`0.0f`).
pub const MM_VOLUME_MIN: f32 = 0.0;
/// Maximum allowed volume (`1.25f`).
pub const MM_VOLUME_MAX: f32 = 1.25;

/// `MM_PASSTHROUGH_DISABLED` from `mmdevice.h`.
pub const MM_PASSTHROUGH_DISABLED: i64 = 0;
/// `MM_PASSTHROUGH_ENABLED` from `mmdevice.h`.
pub const MM_PASSTHROUGH_ENABLED: i64 = 1;
/// `MM_PASSTHROUGH_ENABLED_HD` from `mmdevice.h`.
pub const MM_PASSTHROUGH_ENABLED_HD: i64 = 2;
/// `MM_PASSTHROUGH_DEFAULT` from `mmdevice.h`.
pub const MM_PASSTHROUGH_DEFAULT: i64 = MM_PASSTHROUGH_DISABLED;

/// `pi_mmdevice_passthrough_values` from `mmdevice.c`.
pub const MM_PASSTHROUGH_VALUES: [i64; 3] = [
    MM_PASSTHROUGH_DISABLED,
    MM_PASSTHROUGH_ENABLED,
    MM_PASSTHROUGH_ENABLED_HD,
];

/// `ppsz_mmdevice_passthrough_texts` from `mmdevice.c`.
pub const MM_PASSTHROUGH_TEXTS: [&str; 3] = [
    "Disabled",
    "Enabled (AC3/DTS only)",
    "Enabled",
];

// Audio codec FourCCs used by `AOUT_FMT_SPDIF` and `AOUT_FMT_HDMI`.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// Windows GUID representation (`GUID`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }
}

/// Windows `PROPERTYKEY` structure (`fmtid` + `pid`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct PropertyKey {
    pub fmtid: Guid,
    pub pid: u32,
}

/// `GUID_VLC_AUD_OUT` defined in `mmdevice.c`:
/// `{4533f59d-59ee-00c6-adb2-c68b501a6655}`.
pub const GUID_VLC_AUD_OUT: Guid = Guid::new(
    0x4533_f59d,
    0x59ee,
    0x00c6,
    [0xad, 0xb2, 0xc6, 0x8b, 0x50, 0x1a, 0x66, 0x55],
);

/// `PKEY_Device_FriendlyName` defined in `mmdevice.c`.
pub const PKEY_DEVICE_FRIENDLY_NAME: PropertyKey = PropertyKey {
    fmtid: Guid::new(
        0xa45c_254e,
        0xdf1c,
        0x4efd,
        [0x80, 0x20, 0x67, 0xd1, 0x46, 0xa8, 0x50, 0xe0],
    ),
    pid: 14,
};

/// `PKEY_AudioEndpoint_FormFactor` used in `Start()` to detect headphones/headsets.
pub const PKEY_AUDIO_ENDPOINT_FORM_FACTOR: PropertyKey = PropertyKey {
    fmtid: Guid::new(
        0x1da5_d803,
        0xd492,
        0x4edd,
        [0x8c, 0x23, 0xe0, 0xc0, 0xff, 0xee, 0x7f, 0x0e],
    ),
    pid: 0,
};

/// Windows `HRESULT` status code wrapper.
#[derive(Copy, Clone, Eq, PartialEq, Hash)]
pub struct HResult(pub i32);

impl HResult {
    pub const S_OK: Self = Self(0);
    pub const S_FALSE: Self = Self(1);
    pub const E_NOINTERFACE: Self = Self(0x8000_4002_u32 as i32);
    pub const E_FAIL: Self = Self(0x8000_4005_u32 as i32);
    pub const E_OUTOFMEMORY: Self = Self(0x8007_000E_u32 as i32);
    pub const RPC_E_CHANGED_MODE: Self = Self(0x8001_0106_u32 as i32);
    pub const AUDCLNT_E_ALREADY_INITIALIZED: Self = Self(0x8889_0002_u32 as i32);
    pub const AUDCLNT_E_DEVICE_INVALIDATED: Self = Self(0x8889_0004_u32 as i32);
    pub const AUDCLNT_E_RESOURCES_INVALIDATED: Self = Self(0x8889_0026_u32 as i32);

    /// Equivalent to `SUCCEEDED(hr)`.
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Equivalent to `FAILED(hr)`.
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Returns `true` for invalidated device/resource WASAPI errors.
    pub const fn is_device_invalidated(self) -> bool {
        self.0 == Self::AUDCLNT_E_DEVICE_INVALIDATED.0
            || self.0 == Self::AUDCLNT_E_RESOURCES_INVALIDATED.0
    }
}

impl fmt::Debug for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "HResult(0x{:08X})", self.0 as u32)
    }
}

impl fmt::Display for HResult {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "0x{:08X}", self.0 as u32)
    }
}

/// Passthrough policy (`mmdevice-passthrough`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i64)]
pub enum PassthroughMode {
    #[default]
    Disabled = MM_PASSTHROUGH_DISABLED,
    Enabled = MM_PASSTHROUGH_ENABLED,
    EnabledHd = MM_PASSTHROUGH_ENABLED_HD,
}

impl PassthroughMode {
    /// Parses an integer configuration value into `PassthroughMode`.
    pub const fn from_i64(val: i64) -> Option<Self> {
        match val {
            MM_PASSTHROUGH_DISABLED => Some(Self::Disabled),
            MM_PASSTHROUGH_ENABLED => Some(Self::Enabled),
            MM_PASSTHROUGH_ENABLED_HD => Some(Self::EnabledHd),
            _ => None,
        }
    }
}

/// Windows `EDataFlow` endpoint direction.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DataFlow {
    Render,
    Capture,
    All,
}

/// Windows `ERole` audio endpoint role.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Role {
    Console,
    Multimedia,
    Communications,
}

/// Windows `DEVICE_STATE_*` bitflags.
pub const DEVICE_STATE_ACTIVE: u32 = 0x0000_0001;
pub const DEVICE_STATE_DISABLED: u32 = 0x0000_0002;
pub const DEVICE_STATE_NOTPRESENT: u32 = 0x0000_0004;
pub const DEVICE_STATE_UNPLUGGED: u32 = 0x0000_0008;

/// Windows `DeviceState` enumeration for notification events.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DeviceState {
    Active,
    Disabled,
    NotPresent,
    Unplugged,
    Unknown(u32),
}

impl DeviceState {
    pub const fn from_raw(raw: u32) -> Self {
        match raw {
            DEVICE_STATE_ACTIVE => Self::Active,
            DEVICE_STATE_DISABLED => Self::Disabled,
            DEVICE_STATE_NOTPRESENT => Self::NotPresent,
            DEVICE_STATE_UNPLUGGED => Self::Unplugged,
            other => Self::Unknown(other),
        }
    }
}

/// Windows `EndpointFormFactor` enumeration.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum EndpointFormFactor {
    RemoteNetworkDevice = 0,
    #[default]
    Speakers = 1,
    LineLevel = 2,
    Headphones = 3,
    Microphone = 4,
    Headset = 5,
    Handset = 6,
    UnknownDigitalPassthrough = 7,
    Spdif = 8,
    DigitalAudioDisplayDevice = 9,
    UnknownFormFactor = 10,
}

impl EndpointFormFactor {
    /// Returns `true` when the endpoint represents headphones or a headset
    /// (`Headphones` / `Headset` in `Start()`).
    pub const fn is_headphones(self) -> bool {
        matches!(self, Self::Headphones | Self::Headset)
    }
}

/// Windows `AudioSessionState`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioSessionState {
    Inactive = 0,
    Active = 1,
    Expired = 2,
}

/// Windows `AudioSessionDisconnectReason`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioSessionDisconnectReason {
    DeviceRemoval,
    ServerShutdown,
    FormatChanged,
    SessionLogoff,
    SessionDisconnected,
    ExclusiveModeOverride,
    Unknown(i32),
}

impl AudioSessionDisconnectReason {
    /// Returns `(is_error, description)` matching `vlc_AudioSessionEvents_OnSessionDisconnected`.
    pub fn describe(self) -> (bool, &'static str) {
        match self {
            Self::DeviceRemoval => (false, "device removed"),
            Self::ServerShutdown => (true, "service stopped"),
            Self::FormatChanged => (false, "format changed"),
            Self::SessionLogoff => (true, "user logged off"),
            Self::SessionDisconnected => (true, "session disconnected"),
            Self::ExclusiveModeOverride => (true, "stream overridden"),
            Self::Unknown(_) => (false, "unknown reason"),
        }
    }
}

/// Device acquisition state machine (`enum device_acquisition_status` in `mmdevice.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DeviceAcquisitionStatus {
    Pending,
    InitialisationFailed,
    AcquisitionFailed,
    Acquired,
}

/// Audio sample format description (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: 0x06,
            bytes_per_frame: 8,
            frame_length: 1,
            bits_per_sample: 32,
            block_align: 8,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Equivalent to `AOUT_FMT_SPDIF(fmt)`.
    pub const fn is_spdif(&self) -> bool {
        matches!(
            self.format.0,
            x if x == VLC_CODEC_A52.0
                || x == VLC_CODEC_DTS.0
                || x == VLC_CODEC_SPDIFL.0
                || x == VLC_CODEC_SPDIFB.0
        )
    }

    /// Equivalent to `AOUT_FMT_HDMI(fmt)`.
    pub const fn is_hdmi(&self) -> bool {
        matches!(
            self.format.0,
            x if x == VLC_CODEC_EAC3.0
                || x == VLC_CODEC_DTSHD.0
                || x == VLC_CODEC_MLP.0
                || x == VLC_CODEC_TRUEHD.0
        )
    }

    /// Evaluates the passthrough gate in `Start()` against `mmdevice-passthrough`.
    pub const fn passthrough_allowed(&self, mode: PassthroughMode) -> bool {
        let spdif = self.is_spdif();
        let hdmi = self.is_hdmi();
        if !spdif && !hdmi {
            return true;
        }
        match mode {
            PassthroughMode::Disabled => false,
            PassthroughMode::Enabled => !hdmi,
            PassthroughMode::EnabledHd => true,
        }
    }
}

/// Configuration for `MmDeviceOutput` corresponding to VLC `var_Inherit*` options.
#[derive(Debug, Clone, PartialEq)]
pub struct MmDeviceConfig {
    pub backend: String,
    pub passthrough: PassthroughMode,
    pub audio_device: Option<String>,
    pub volume: f32,
    pub volume_save: bool,
    pub user_agent: Option<String>,
}

impl Default for MmDeviceConfig {
    fn default() -> Self {
        Self {
            backend: CFG_MMDEVICE_BACKEND_DEFAULT.to_owned(),
            passthrough: PassthroughMode::Disabled,
            audio_device: None,
            volume: MM_VOLUME_DEFAULT,
            volume_save: false,
            user_agent: None,
        }
    }
}

/// Log severity level for `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Host sink receiving VLC `aout_*` reports and diagnostics.
pub trait AoutHost: Send + Sync {
    fn hotplug_report(&self, id: &str, name: Option<&str>);
    fn device_report(&self, id: &str);
    fn volume_report(&self, volume: f32);
    fn mute_report(&self, mute: bool);
    fn gain_request(&self, gain: f32);
    fn policy_report(&self, ducked: bool);
    fn restart_request(&self, restart_decoder: bool);
    fn timing_report(&self, system_ts: VlcTick, audio_ts: VlcTick);
    fn set_headphones(&self, headphones: bool);
    fn log(&self, _level: LogLevel, _msg: &str) {}
}

/// Default no-op `AoutHost`.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopAoutHost;

impl AoutHost for NoopAoutHost {
    fn hotplug_report(&self, _id: &str, _name: Option<&str>) {}
    fn device_report(&self, _id: &str) {}
    fn volume_report(&self, _volume: f32) {}
    fn mute_report(&self, _mute: bool) {}
    fn gain_request(&self, _gain: f32) {}
    fn policy_report(&self, _ducked: bool) {}
    fn restart_request(&self, _restart_decoder: bool) {}
    fn timing_report(&self, _system_ts: VlcTick, _audio_ts: VlcTick) {}
    fn set_headphones(&self, _headphones: bool) {}
}

/// Safe Rust abstraction over Windows `IAudioSessionControl` (+ `IAudioSessionControl2`).
pub trait AudioSessionControl: Send {
    fn set_display_name(&mut self, name: &str) -> HResult;
    fn set_ducking_preference(&mut self, _opt_out: bool) -> HResult {
        HResult::S_OK
    }
    fn session_instance_identifier(&mut self) -> Option<String> {
        None
    }
}

/// Safe Rust abstraction over Windows `ISimpleAudioVolume`.
pub trait SimpleAudioVolume: Send {
    fn set_master_volume(&mut self, level: f32) -> HResult;
    fn get_master_volume(&mut self) -> Result<f32, HResult>;
    fn set_mute(&mut self, mute: bool) -> HResult;
    fn get_mute(&mut self) -> Result<bool, HResult>;
}

/// Safe Rust abstraction over Windows `IAudioSessionManager` (+ `IAudioSessionManager2`).
pub trait AudioSessionManager: Send {
    fn get_audio_session_control(
        &mut self,
        session_guid: Option<Guid>,
    ) -> Result<Box<dyn AudioSessionControl>, HResult>;
    fn get_simple_audio_volume(
        &mut self,
        session_guid: Option<Guid>,
        cross_process: bool,
    ) -> Result<Box<dyn SimpleAudioVolume>, HResult>;
    fn register_duck_notification(&mut self, _session_id: Option<&str>) -> HResult {
        HResult::S_OK
    }
    fn unregister_duck_notification(&mut self) -> HResult {
        HResult::S_OK
    }
}

/// Safe Rust abstraction over Windows `IAudioEndpointVolume`.
pub trait AudioEndpointVolume: Send {
    fn get_volume_range(&mut self) -> Result<(f32, f32, f32), HResult>;
}

/// Safe Rust abstraction over Windows `IMMDevice` + `IMMEndpoint` + `IPropertyStore`.
pub trait MmDevice: Send + Sync {
    fn id(&self) -> Result<String, HResult>;
    fn friendly_name(&self) -> Option<String>;
    fn data_flow(&self) -> Result<DataFlow, HResult>;
    fn state(&self) -> Result<DeviceState, HResult>;
    fn form_factor(&self) -> Option<EndpointFormFactor> {
        None
    }
    fn activate_session_manager(&self) -> Result<Box<dyn AudioSessionManager>, HResult>;
    fn activate_endpoint_volume(&self) -> Result<Box<dyn AudioEndpointVolume>, HResult>;

    /// Equivalent to `DeviceIsRender(IMMDevice *dev)` in `mmdevice.c`.
    fn is_render(&self) -> bool {
        matches!(self.data_flow(), Ok(DataFlow::Render))
            && matches!(self.state(), Ok(DeviceState::Active))
    }
}

/// Safe Rust abstraction over Windows `IMMDeviceEnumerator`.
pub trait MmDeviceEnumerator: Send + Sync {
    fn enum_audio_endpoints(
        &self,
        flow: DataFlow,
        state_mask: u32,
    ) -> Result<Vec<Arc<dyn MmDevice>>, HResult>;

    fn get_device(&self, id: &str) -> Result<Arc<dyn MmDevice>, HResult>;

    fn get_default_audio_endpoint(
        &self,
        flow: DataFlow,
        role: Role,
    ) -> Result<Arc<dyn MmDevice>, HResult>;
}

/// Simplified Windows audio stream interface (`aout_stream_t` in `mmdevice.h`).
pub trait AoutStream: Send {
    fn stop(&mut self);
    fn play(&mut self, block: VlcFrame, date: VlcTick) -> HResult;
    fn pause(&mut self, paused: bool) -> HResult;
    fn flush(&mut self) -> HResult;
}

/// Factory creating an `aout stream` module instance (`vlc_module_load(..., "aout stream", ...)`).
pub trait AoutStreamFactory: Send + Sync {
    fn start_stream(
        &self,
        backend: &str,
        device: &dyn MmDevice,
        fmt: &mut AudioSampleFormat,
        session_guid: Option<Guid>,
    ) -> Result<Box<dyn AoutStream>, HResult>;
}

/// Timer callback invoked when `AoutStreamOwner` deadline expires.
pub type StreamTimerCallback = Box<dyn FnMut(&mut dyn AoutStream) + Send>;

/// Rust equivalent of `struct aout_stream_owner` from `mmdevice.h`.
pub struct AoutStreamOwner {
    stream: Box<dyn AoutStream>,
    chain: VecDeque<(VlcFrame, VlcTick)>,
    timer_deadline: Option<VlcTick>,
    timer_callback: Option<StreamTimerCallback>,
}

impl AoutStreamOwner {
    /// Creates a new stream owner wrapping an opened `AoutStream`.
    pub fn new(stream: Box<dyn AoutStream>) -> Self {
        Self {
            stream,
            chain: VecDeque::new(),
            timer_deadline: None,
            timer_callback: None,
        }
    }

    /// Stops the underlying stream (`aout_stream_owner_Stop`).
    pub fn stop(&mut self) {
        self.stream.stop();
    }

    /// Pauses or resumes the underlying stream (`aout_stream_owner_Pause`).
    pub fn pause(&mut self, paused: bool) -> HResult {
        self.stream.pause(paused)
    }

    /// Releases queued blocks and flushes the underlying stream (`aout_stream_owner_Flush`).
    pub fn flush(&mut self) -> HResult {
        self.chain.clear();
        self.stream.flush()
    }

    /// Appends a block and its play date (`aout_stream_owner_AppendBlock`).
    pub fn append_block(&mut self, mut block: VlcFrame, date: VlcTick) {
        block.dts = date;
        self.chain.push_back((block, date));
    }

    /// Returns `true` when queued blocks remain in the FIFO (`sys->stream->chain != NULL`).
    pub fn has_pending_blocks(&self) -> bool {
        !self.chain.is_empty()
    }

    /// Plays all queued blocks until empty, `S_FALSE`, or failure (`aout_stream_owner_PlayAll`).
    pub fn play_all(&mut self) -> HResult {
        while let Some((mut block, date)) = self.chain.pop_front() {
            block.dts = VLC_TICK_INVALID;
            let hr = self.stream.play(block.clone(), date);
            if hr == HResult::S_FALSE {
                block.dts = date;
                self.chain.push_front((block, date));
                return hr;
            }
            if hr.failed() {
                return hr;
            }
        }
        HResult::S_OK
    }

    /// Arms a timer deadline (`aout_stream_TriggerTimer`).
    pub fn trigger_timer(&mut self, deadline: VlcTick, callback: StreamTimerCallback) {
        self.timer_deadline = Some(deadline);
        self.timer_callback = Some(callback);
    }

    /// Disarms any active timer (`aout_stream_DisarmTimer`).
    pub fn disarm_timer(&mut self) {
        self.timer_deadline = None;
        self.timer_callback = None;
    }

    /// Processes any armed timer relative to `now` (`aout_stream_owner_ProcessTimer`).
    ///
    /// Returns `Some(wait_ms)` when a deadline remains active, or `None` (`INFINITE`).
    pub fn process_timer(&mut self, now: VlcTick) -> Option<u64> {
        let deadline = self.timer_deadline?;
        let lead = vlc_tick_from_ms(1);
        if now >= deadline.saturating_sub(lead) {
            self.timer_deadline = None;
            if let Some(mut cb) = self.timer_callback.take() {
                cb(self.stream.as_mut());
            }
            if let Some(next_deadline) = self.timer_deadline {
                let rem_ms = ms_from_vlc_tick(next_deadline.saturating_sub(now)).max(0) as u64;
                return Some(rem_ms);
            }
            return None;
        }
        let rem_ms = ms_from_vlc_tick(deadline.saturating_sub(now)).max(0) as u64;
        Some(rem_ms)
    }
}

/// Device list returned by `reload_audio_devices` (`ReloadAudioDevices`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct MmDeviceList {
    pub ids: Vec<String>,
    pub names: Vec<String>,
}

/// Enumerates active audio render endpoints (`DevicesEnum` in `mmdevice.c`).
pub fn devices_enum<F>(enumerator: &dyn MmDeviceEnumerator, mut added_cb: F) -> HResult
where
    F: FnMut(&str, &dyn MmDevice),
{
    let devs = match enumerator.enum_audio_endpoints(DataFlow::Render, DEVICE_STATE_ACTIVE) {
        Ok(d) => d,
        Err(hr) => return hr,
    };

    for dev in devs {
        if !dev.is_render() {
            continue;
        }
        if let Ok(dev_id) = dev.id() {
            added_cb(&dev_id, dev.as_ref());
        }
    }
    HResult::S_OK
}

/// Reports a hotplugged or updated audio device to `AoutHost` (`DeviceHotplugReport`).
pub fn device_hotplug_report(host: &dyn AoutHost, id: &str, dev: &dyn MmDevice) {
    let name = dev.friendly_name();
    let display = name.as_deref().unwrap_or(id);
    host.hotplug_report(id, Some(display));
}

/// Enumerates available output devices including the leading `("", "Default")` entry
/// (`ReloadAudioDevices` in `mmdevice.c`).
pub fn reload_audio_devices(enumerator: &dyn MmDeviceEnumerator) -> Result<MmDeviceList, HResult> {
    let mut list = MmDeviceList {
        ids: vec![DEFAULT_DEVICE_ID.to_owned()],
        names: vec![DEFAULT_DEVICE_DISPLAY.to_owned()],
    };

    let hr = devices_enum(enumerator, |id, dev| {
        let name = dev.friendly_name().unwrap_or_else(|| id.to_owned());
        list.ids.push(id.to_owned());
        list.names.push(name);
    });

    if hr.failed() && list.ids.len() <= 1 {
        return Err(hr);
    }
    Ok(list)
}

/// Computes tapered WASAPI volume `[0.0, 1.0]` and software gain `>= 1.0`
/// matching `VolumeSetLocked` (`vol^3` taper).
pub fn compute_tapered_volume(vol: f32) -> (f32, f32) {
    let cubed = vol * vol * vol;
    if cubed > 1.0 {
        (1.0, cubed)
    } else {
        (cubed.max(0.0), 1.0)
    }
}

/// Reconstructs user-facing VLC volume from WASAPI `level` and software `gain`
/// matching `cbrtf(level * sys->gain)`.
pub fn restore_user_volume(level: f32, gain: f32) -> f32 {
    (level * gain).max(0.0).cbrt()
}

/// Shared synchronization primitives mirroring `sys->work_event`, `sys->ready`,
/// and `sys->init_passed`.
struct SyncPrimitives {
    ready_cv: Condvar,
    work_cv: Condvar,
    init_cv: Condvar,
}

impl SyncPrimitives {
    fn new() -> Self {
        Self {
            ready_cv: Condvar::new(),
            work_cv: Condvar::new(),
            init_cv: Condvar::new(),
        }
    }

    fn set_work_event_locked(&self, inner: &mut MmDeviceInner) {
        inner.work_signaled = true;
        self.work_cv.notify_all();
    }

    fn signal_init_passed_locked(&self, inner: &mut MmDeviceInner) {
        inner.init_done = true;
        self.init_cv.notify_all();
    }
}

/// Internal state protected by `sys->lock` (`aout_sys_t` in `mmdevice.c`).
struct MmDeviceInner {
    stream: Option<AoutStreamOwner>,
    it_active: bool,
    dev: Option<Arc<dyn MmDevice>>,
    ducks: u32,
    gain: f32,
    requested_volume: f32,
    requested_mute: Option<bool>,
    device_status: DeviceAcquisitionStatus,
    device_name: Option<String>,
    default_device_changed: bool,
    session_volume_changed: bool,
    work_signaled: bool,
    init_done: bool,
    epoch: Instant,
}

impl MmDeviceInner {
    fn current_tick(&self) -> VlcTick {
        let elapsed = self.epoch.elapsed();
        let us = elapsed.as_micros().min(i64::MAX as u128) as i64;
        VLC_TICK_0.saturating_add(us)
    }

    fn volume_set_locked(&mut self, vol: f32) {
        let (tapered, gain) = compute_tapered_volume(vol);
        self.gain = gain;
        self.requested_volume = tapered;
    }
}

/// Notification receiver for `IMMNotificationClient`, `IAudioSessionEvents`,
/// and `IAudioVolumeDuckNotification` callbacks in `mmdevice.c`.
#[derive(Clone)]
pub struct MmNotificationSink {
    inner: Arc<Mutex<MmDeviceInner>>,
    sync: Arc<SyncPrimitives>,
    host: Arc<dyn AoutHost>,
    enumerator: Arc<dyn MmDeviceEnumerator>,
}

impl MmNotificationSink {
    /// `vlc_AudioSessionEvents_OnDisplayNameChanged`
    pub fn on_display_name_changed(&self, name: &str) {
        self.host
            .log(LogLevel::Debug, &format!("display name changed: {name}"));
    }

    /// `vlc_AudioSessionEvents_OnIconPathChanged`
    pub fn on_icon_path_changed(&self, path: &str) {
        self.host
            .log(LogLevel::Debug, &format!("icon path changed: {path}"));
    }

    /// `vlc_AudioSessionEvents_OnSimpleVolumeChanged`
    pub fn on_simple_volume_changed(&self, vol: f32, mute: bool) -> HResult {
        self.host.log(
            LogLevel::Debug,
            &format!(
                "simple volume changed: {vol}, muting {}abled",
                if mute { "en" } else { "dis" }
            ),
        );
        if let Ok(mut guard) = self.inner.lock() {
            guard.session_volume_changed = true;
            self.sync.set_work_event_locked(&mut guard);
        }
        HResult::S_OK
    }

    /// `vlc_AudioSessionEvents_OnChannelVolumeChanged`
    pub fn on_channel_volume_changed(&self, vols: &[f32], changed: Option<usize>) -> HResult {
        if let Some(idx) = changed {
            if let Some(val) = vols.get(idx) {
                self.host.log(
                    LogLevel::Debug,
                    &format!("channel volume {idx} of {} changed: {val}", vols.len()),
                );
            }
        } else {
            self.host.log(
                LogLevel::Debug,
                &format!("{} channels volume changed", vols.len()),
            );
        }
        HResult::S_OK
    }

    /// `vlc_AudioSessionEvents_OnGroupingParamChanged`
    pub fn on_grouping_param_changed(&self) -> HResult {
        self.host
            .log(LogLevel::Debug, "grouping parameter changed");
        HResult::S_OK
    }

    /// `vlc_AudioSessionEvents_OnStateChanged`
    pub fn on_state_changed(&self, state: AudioSessionState) -> HResult {
        self.host
            .log(LogLevel::Debug, &format!("state changed: {:?}", state));
        HResult::S_OK
    }

    /// `vlc_AudioSessionEvents_OnSessionDisconnected`
    pub fn on_session_disconnected(&self, reason: AudioSessionDisconnectReason) -> HResult {
        let (is_err, desc) = reason.describe();
        let level = if is_err {
            LogLevel::Error
        } else {
            LogLevel::Warn
        };
        self.host
            .log(level, &format!("session disconnected: {desc}"));
        HResult::S_OK
    }

    /// `vlc_AudioVolumeDuckNotification_OnVolumeDuckNotification`
    pub fn on_volume_duck_notification(&self, sid: &str, count: u32) -> HResult {
        self.host.log(
            LogLevel::Debug,
            &format!("volume ducked by {sid} of {count} sessions"),
        );
        if let Ok(mut guard) = self.inner.lock() {
            guard.ducks = guard.ducks.saturating_add(1);
        }
        self.host.policy_report(true);
        HResult::S_OK
    }

    /// `vlc_AudioVolumeDuckNotification_OnVolumeUnduckNotification`
    pub fn on_volume_unduck_notification(&self, sid: &str) -> HResult {
        self.host
            .log(LogLevel::Debug, &format!("volume unducked by {sid}"));
        let still_ducked = if let Ok(mut guard) = self.inner.lock() {
            guard.ducks = guard.ducks.saturating_sub(1);
            guard.ducks != 0
        } else {
            false
        };
        self.host.policy_report(still_ducked);
        HResult::S_OK
    }

    /// `vlc_MMNotificationClient_OnDefaultDeviceChange`
    pub fn on_default_device_change(
        &self,
        flow: DataFlow,
        role: Role,
        wid: Option<&str>,
    ) -> HResult {
        if flow != DataFlow::Render || role != Role::Console {
            return HResult::S_OK;
        }
        let using_default = if let Ok(mut guard) = self.inner.lock() {
            if guard.device_name.is_none() {
                guard.default_device_changed = true;
                true
            } else {
                false
            }
        } else {
            false
        };
        if using_default {
            self.host.restart_request(true);
        }
        self.host.log(
            LogLevel::Debug,
            &format!(
                "default device changed: {}",
                wid.unwrap_or("(disabled)")
            ),
        );
        HResult::S_OK
    }

    fn device_updated(&self, wid: &str) -> HResult {
        let dev = match self.enumerator.get_device(wid) {
            Ok(d) => d,
            Err(hr) => return hr,
        };
        if !dev.is_render() {
            return HResult::S_OK;
        }
        device_hotplug_report(self.host.as_ref(), wid, dev.as_ref());
        HResult::S_OK
    }

    /// `vlc_MMNotificationClient_OnDeviceAdded`
    pub fn on_device_added(&self, wid: &str) -> HResult {
        self.host
            .log(LogLevel::Debug, &format!("device {wid} added"));
        self.device_updated(wid)
    }

    /// `vlc_MMNotificationClient_OnDeviceRemoved`
    pub fn on_device_removed(&self, wid: &str) -> HResult {
        self.host
            .log(LogLevel::Debug, &format!("device {wid} removed"));
        self.host.hotplug_report(wid, None);
        HResult::S_OK
    }

    /// `vlc_MMNotificationClient_OnDeviceStateChanged`
    pub fn on_device_state_changed(&self, wid: &str, state: DeviceState) -> HResult {
        match state {
            DeviceState::Unplugged => {
                self.host.log(
                    LogLevel::Debug,
                    &format!("device {wid} state changed: unplugged"),
                );
            }
            DeviceState::Active => {
                self.host
                    .log(LogLevel::Debug, &format!("device {wid} state changed: active"));
                return self.device_updated(wid);
            }
            DeviceState::Disabled => {
                self.host.log(
                    LogLevel::Debug,
                    &format!("device {wid} state changed: disabled"),
                );
            }
            DeviceState::NotPresent => {
                self.host.log(
                    LogLevel::Debug,
                    &format!("device {wid} state changed: not present"),
                );
            }
            DeviceState::Unknown(raw) => {
                self.host.log(
                    LogLevel::Debug,
                    &format!("device {wid} state changed: unknown: {raw:08x}"),
                );
                return HResult::E_FAIL;
            }
        }
        self.host.hotplug_report(wid, None);
        HResult::S_OK
    }

    /// `vlc_MMNotificationClient_OnPropertyValueChanged`
    pub fn on_property_value_changed(&self, wid: &str, key: PropertyKey) -> HResult {
        if key.pid == PKEY_DEVICE_FRIENDLY_NAME.pid {
            self.host
                .log(LogLevel::Debug, &format!("device {wid} name changed"));
            return self.device_updated(wid);
        }
        HResult::S_OK
    }
}

/// Pure-Rust representation of the `mmdevice.c` audio output module.
pub struct MmDeviceOutput {
    config: MmDeviceConfig,
    enumerator: Arc<dyn MmDeviceEnumerator>,
    stream_factory: Arc<dyn AoutStreamFactory>,
    host: Arc<dyn AoutHost>,
    inner: Arc<Mutex<MmDeviceInner>>,
    sync: Arc<SyncPrimitives>,
    notifications: MmNotificationSink,
    thread: Option<JoinHandle<()>>,
    closed: bool,
}

impl MmDeviceOutput {
    /// Opens the MMDevice audio output plugin and launches `MMThread` (`Open` in `mmdevice.c`).
    pub fn open(
        config: MmDeviceConfig,
        enumerator: Arc<dyn MmDeviceEnumerator>,
        stream_factory: Arc<dyn AoutStreamFactory>,
        host: Arc<dyn AoutHost>,
    ) -> VlcResult<Self> {
        let mut inner = MmDeviceInner {
            stream: None,
            it_active: true,
            dev: None,
            ducks: 0,
            gain: 1.0,
            requested_volume: -1.0,
            requested_mute: None,
            device_status: DeviceAcquisitionStatus::Pending,
            device_name: None,
            default_device_changed: false,
            session_volume_changed: false,
            work_signaled: false,
            init_done: false,
            epoch: Instant::now(),
        };

        if !config.volume_save {
            inner.volume_set_locked(config.volume);
        }

        host.hotplug_report(DEFAULT_DEVICE_ID, Some(DEFAULT_DEVICE_DISPLAY));

        if let Some(ref saved) = config.audio_device {
            if saved != DEFAULT_DEVICE_ID {
                inner.device_name = Some(saved.clone());
            }
        }

        let inner = Arc::new(Mutex::new(inner));
        let sync = Arc::new(SyncPrimitives::new());
        let notifications = MmNotificationSink {
            inner: Arc::clone(&inner),
            sync: Arc::clone(&sync),
            host: Arc::clone(&host),
            enumerator: Arc::clone(&enumerator),
        };

        let thread_inner = Arc::clone(&inner);
        let thread_sync = Arc::clone(&sync);
        let thread_host = Arc::clone(&host);
        let thread_enum = Arc::clone(&enumerator);
        let thread_cfg = config.clone();

        let handle = thread::Builder::new()
            .name("vlc-mmdevice".to_owned())
            .spawn(move || {
                mm_thread_main(
                    &thread_cfg,
                    thread_enum,
                    thread_host,
                    thread_inner,
                    thread_sync,
                );
            })
            .map_err(|e| VlcError::Generic(format!("failed to spawn MMThread: {e}")))?;

        // Wait for `init_passed` (`vlc_sem_wait(&sys->init_passed)`).
        {
            let mut g = inner
                .lock()
                .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
            while !g.init_done {
                g = sync
                    .init_cv
                    .wait(g)
                    .map_err(|_| VlcError::Generic("mmdevice init condvar poisoned".to_owned()))?;
            }
            if g.device_status == DeviceAcquisitionStatus::InitialisationFailed {
                drop(g);
                let _ = handle.join();
                return Err(VlcError::Generic(
                    "MMDevice initialization failed".to_owned(),
                ));
            }
        }

        Ok(Self {
            config,
            enumerator,
            stream_factory,
            host,
            inner,
            sync,
            notifications,
            thread: Some(handle),
            closed: false,
        })
    }

    /// Returns a handle to the notification sink for delivering device/session/ducking events.
    pub fn notification_sink(&self) -> &MmNotificationSink {
        &self.notifications
    }

    /// Returns the current device acquisition status.
    pub fn device_status(&self) -> VlcResult<DeviceAcquisitionStatus> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        Ok(guard.device_status)
    }

    /// Returns the current software gain (`sys->gain`).
    pub fn current_gain(&self) -> VlcResult<f32> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        Ok(guard.gain)
    }

    /// Converts an `HResult` to `VlcResult<()>`, restarting default device on invalidation
    /// (`vlc_FromHR` in `mmdevice.c`).
    fn vlc_from_hr(&self, hr: HResult) -> VlcResult<()> {
        if hr.is_device_invalidated() {
            let _ = self.device_select(None);
        }
        if hr.succeeded() {
            Ok(())
        } else {
            Err(VlcError::Generic(format!("MMDevice error {hr}")))
        }
    }

    fn wait_ready_locked<'a>(
        &self,
        mut guard: std::sync::MutexGuard<'a, MmDeviceInner>,
    ) -> VlcResult<(std::sync::MutexGuard<'a, MmDeviceInner>, bool)> {
        guard.default_device_changed = false;
        self.sync.set_work_event_locked(&mut guard);
        while guard.device_status == DeviceAcquisitionStatus::Pending && guard.it_active {
            guard = self
                .sync
                .ready_cv
                .wait(guard)
                .map_err(|_| VlcError::Generic("ready condvar poisoned".to_owned()))?;
        }
        let has_stream_and_dev = guard.stream.is_some() && guard.dev.is_some();
        let has_dev = guard.dev.is_some();
        if has_stream_and_dev {
            self.host.restart_request(true);
        }
        Ok((guard, has_dev))
    }

    fn device_select_locked<'a>(
        &self,
        mut guard: std::sync::MutexGuard<'a, MmDeviceInner>,
        id: Option<&str>,
    ) -> VlcResult<(std::sync::MutexGuard<'a, MmDeviceInner>, bool)> {
        guard.device_status = DeviceAcquisitionStatus::Pending;
        guard.device_name = match id {
            Some(s) if s != DEFAULT_DEVICE_ID => Some(s.to_owned()),
            _ => None,
        };
        self.wait_ready_locked(guard)
    }

    fn device_restart_locked<'a>(
        &self,
        mut guard: std::sync::MutexGuard<'a, MmDeviceInner>,
    ) -> VlcResult<(std::sync::MutexGuard<'a, MmDeviceInner>, bool)> {
        guard.device_status = DeviceAcquisitionStatus::Pending;
        self.wait_ready_locked(guard)
    }

    /// Selects an audio output device by Windows endpoint ID or `None`/`""` for default
    /// (`DeviceSelect` in `mmdevice.c`).
    pub fn device_select(&self, id: Option<&str>) -> VlcResult<()> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        let (_guard, ok) = self.device_select_locked(guard, id)?;
        if ok {
            Ok(())
        } else {
            Err(VlcError::Generic("failed to acquire audio device".to_owned()))
        }
    }

    /// Starts an audio output stream on the active MMDevice (`Start` in `mmdevice.c`).
    pub fn start(&self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if !fmt.passthrough_allowed(self.config.passthrough) {
            return Err(VlcError::Unsupported(
                "passthrough mode disallows compressed format".to_owned(),
            ));
        }

        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;

        while guard.device_status == DeviceAcquisitionStatus::Pending && guard.it_active {
            guard = self
                .sync
                .ready_cv
                .wait(guard)
                .map_err(|_| VlcError::Generic("ready condvar poisoned".to_owned()))?;
        }

        if guard.default_device_changed {
            let (next_guard, ok) = self.device_restart_locked(guard)?;
            guard = next_guard;
            if !ok {
                return Err(VlcError::Generic("device restart failed".to_owned()));
            }
        }

        if guard.dev.is_none() {
            return Err(VlcError::Generic("no audio device acquired".to_owned()));
        }

        let session_guid = if self.config.volume_save {
            Some(GUID_VLC_AUD_OUT)
        } else {
            None
        };

        let mut started_stream: Option<Box<dyn AoutStream>> = None;
        loop {
            let dev = match guard.dev.clone() {
                Some(d) => d,
                None => break,
            };

            match self.stream_factory.start_stream(
                &self.config.backend,
                dev.as_ref(),
                fmt,
                session_guid,
            ) {
                Ok(s) => {
                    started_stream = Some(s);
                    break;
                }
                Err(hr) if hr == HResult::AUDCLNT_E_ALREADY_INITIALIZED => {
                    let (next_guard, ok) = self.device_restart_locked(guard)?;
                    guard = next_guard;
                    if !ok {
                        break;
                    }
                }
                Err(hr) if hr == HResult::AUDCLNT_E_DEVICE_INVALIDATED => {
                    let (next_guard, ok) = self.device_select_locked(guard, None)?;
                    guard = next_guard;
                    if !ok {
                        break;
                    }
                }
                Err(_) => break,
            }
        }

        let stream = started_stream
            .ok_or_else(|| VlcError::Generic("cannot start aout stream backend".to_owned()))?;

        if let Some(ref dev) = guard.dev {
            if let Some(ff) = dev.form_factor() {
                if ff.is_headphones() {
                    self.host.set_headphones(true);
                }
            }
        }

        guard.stream = Some(AoutStreamOwner::new(stream));
        let gain = guard.gain;
        drop(guard);

        self.host.gain_request(gain);
        Ok(())
    }

    /// Stops and destroys the active audio output stream (`Stop` in `mmdevice.c`).
    pub fn stop(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        if let Some(mut owner) = guard.stream.take() {
            owner.stop();
        }
        self.sync.set_work_event_locked(&mut guard);
        Ok(())
    }

    /// Queues an audio block for playback (`Play` in `mmdevice.c`).
    pub fn play(&self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        if let Some(ref mut owner) = guard.stream {
            owner.append_block(block, date);
        }
        self.sync.set_work_event_locked(&mut guard);
        Ok(())
    }

    /// Pauses or resumes the active audio stream (`Pause` in `mmdevice.c`).
    pub fn pause(&self, paused: bool, _date: VlcTick) -> VlcResult<()> {
        let hr = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
            match guard.stream {
                Some(ref mut owner) => owner.pause(paused),
                None => HResult::S_OK,
            }
        };
        self.vlc_from_hr(hr)
    }

    /// Flushes queued blocks and resets the active audio stream (`Flush` in `mmdevice.c`).
    pub fn flush(&self) -> VlcResult<()> {
        let hr = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
            match guard.stream {
                Some(ref mut owner) => owner.flush(),
                None => HResult::S_OK,
            }
        };
        self.vlc_from_hr(hr)
    }

    /// Sets the requested volume using cubic tapering (`VolumeSet` in `mmdevice.c`).
    pub fn volume_set(&self, vol: f32) -> VlcResult<()> {
        let gain = {
            let mut guard = self
                .inner
                .lock()
                .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
            guard.volume_set_locked(vol);
            let gain = guard.gain;
            self.sync.set_work_event_locked(&mut guard);
            gain
        };
        self.host.gain_request(gain);
        Ok(())
    }

    /// Sets the requested mute state (`MuteSet` in `mmdevice.c`).
    pub fn mute_set(&self, mute: bool) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("mmdevice mutex poisoned".to_owned()))?;
        guard.requested_mute = Some(mute);
        self.sync.set_work_event_locked(&mut guard);
        Ok(())
    }

    /// Enumerates active audio render devices via `reload_audio_devices`.
    pub fn reload_devices(&self) -> Result<MmDeviceList, HResult> {
        reload_audio_devices(self.enumerator.as_ref())
    }

    /// Shuts down `MMThread` and releases session resources (`Close` in `mmdevice.c`).
    pub fn close(mut self) {
        self.shutdown_internal();
    }

    fn shutdown_internal(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        if let Ok(mut guard) = self.inner.lock() {
            guard.device_name = None;
            guard.device_status = DeviceAcquisitionStatus::Pending;
            guard.it_active = false;
            if let Some(mut owner) = guard.stream.take() {
                owner.stop();
            }
            self.sync.ready_cv.notify_all();
            self.sync.set_work_event_locked(&mut guard);
        } else {
            self.sync.ready_cv.notify_all();
            self.sync.work_cv.notify_all();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for MmDeviceOutput {
    fn drop(&mut self) {
        self.shutdown_internal();
    }
}

/// Background worker thread entry point (`MMThread` in `mmdevice.c`).
fn mm_thread_main(
    config: &MmDeviceConfig,
    enumerator: Arc<dyn MmDeviceEnumerator>,
    host: Arc<dyn AoutHost>,
    inner: Arc<Mutex<MmDeviceInner>>,
    sync: Arc<SyncPrimitives>,
) {
    let hr = devices_enum(enumerator.as_ref(), |wid, dev| {
        device_hotplug_report(host.as_ref(), wid, dev);
    });
    if hr.failed() {
        host.log(
            LogLevel::Warn,
            &format!("cannot enumerate audio endpoints (error {hr})"),
        );
    }

    let mut guard = match inner.lock() {
        Ok(g) => g,
        Err(_) => return,
    };

    loop {
        if !guard.it_active {
            break;
        }

        let (next_guard, hr) = if guard.device_status == DeviceAcquisitionStatus::Pending {
            match mm_session(
                config,
                enumerator.as_ref(),
                host.as_ref(),
                &inner,
                guard,
                &sync,
            ) {
                Some(pair) => pair,
                None => return,
            }
        } else {
            (guard, HResult::S_OK)
        };
        guard = next_guard;

        if !guard.it_active {
            break;
        }

        let need_wait = guard.device_status != DeviceAcquisitionStatus::Pending || hr.failed();
        if need_wait {
            while !std::mem::take(&mut guard.work_signaled) {
                if !guard.it_active {
                    break;
                }
                guard = match sync.work_cv.wait(guard) {
                    Ok(g) => g,
                    Err(_) => return,
                };
            }
        }
    }
}

/// Single device session lifetime (`MMSession` + `MMSessionMainloop` in `mmdevice.c`).
fn mm_session<'a>(
    config: &MmDeviceConfig,
    enumerator: &dyn MmDeviceEnumerator,
    host: &dyn AoutHost,
    inner: &'a Mutex<MmDeviceInner>,
    mut guard: std::sync::MutexGuard<'a, MmDeviceInner>,
    sync: &SyncPrimitives,
) -> Option<(std::sync::MutexGuard<'a, MmDeviceInner>, HResult)> {
    let mut current = guard.device_name.clone();
    let mut hr: HResult;

    if let Some(ref dev_id) = current {
        match enumerator.get_device(dev_id) {
            Ok(dev) => {
                host.log(LogLevel::Debug, &format!("using selected device {dev_id}"));
                guard.dev = Some(dev);
                guard.device_status = DeviceAcquisitionStatus::Acquired;
                hr = HResult::S_OK;
            }
            Err(err) => {
                host.log(
                    LogLevel::Error,
                    &format!("cannot get selected device {dev_id} (error {err})"),
                );
                hr = HResult::AUDCLNT_E_DEVICE_INVALIDATED;
            }
        }
    } else {
        hr = HResult::AUDCLNT_E_DEVICE_INVALIDATED;
    }

    if hr == HResult::AUDCLNT_E_DEVICE_INVALIDATED {
        host.log(LogLevel::Debug, "using default device");
        guard.device_name = None;
        current = None;
        match enumerator.get_default_audio_endpoint(DataFlow::Render, Role::Console) {
            Ok(dev) => {
                guard.dev = Some(dev);
                guard.device_status = DeviceAcquisitionStatus::Acquired;
                hr = HResult::S_OK;
            }
            Err(err) => {
                host.log(
                    LogLevel::Error,
                    &format!("cannot get default device (error {err})"),
                );
                guard.device_status = DeviceAcquisitionStatus::AcquisitionFailed;
                hr = err;
            }
        }
    }

    sync.ready_cv.notify_all();
    sync.signal_init_passed_locked(&mut guard);

    if hr.failed() {
        host.log(
            LogLevel::Error,
            &format!("cannot get device identifier (error {hr})"),
        );
        return Some((guard, hr));
    }

    let dev = match guard.dev.clone() {
        Some(d) => d,
        None => return Some((guard, HResult::E_FAIL)),
    };

    if current.is_none() {
        host.device_report(DEFAULT_DEVICE_ID);
    } else if let Ok(dev_id) = dev.id() {
        host.device_report(&dev_id);
    }

    let session_guid = if config.volume_save {
        Some(GUID_VLC_AUD_OUT)
    } else {
        None
    };

    let mut manager = match dev.activate_session_manager() {
        Ok(m) => Some(m),
        Err(err) => {
            host.log(
                LogLevel::Error,
                &format!("cannot activate session manager (error {err})"),
            );
            None
        }
    };

    let mut control = None;
    let mut volume = None;

    if let Some(ref mut mgr) = manager {
        match mgr.get_audio_session_control(session_guid) {
            Ok(mut ctrl) => {
                if let Some(ref ua) = config.user_agent {
                    let _ = ctrl.set_display_name(ua);
                }
                let _ = ctrl.set_ducking_preference(false);
                let siid = ctrl.session_instance_identifier();
                let _ = mgr.register_duck_notification(siid.as_deref());
                control = Some(ctrl);
            }
            Err(err) => {
                host.log(
                    LogLevel::Error,
                    &format!("cannot get session control (error {err})"),
                );
            }
        }

        match mgr.get_simple_audio_volume(session_guid, false) {
            Ok(vol) => volume = Some(vol),
            Err(err) => {
                host.log(
                    LogLevel::Error,
                    &format!("cannot get simple volume (error {err})"),
                );
            }
        }
    }

    let endpoint = match dev.activate_endpoint_volume() {
        Ok(mut ep) => {
            match ep.get_volume_range() {
                Ok((min, max, inc)) => host.log(
                    LogLevel::Debug,
                    &format!("volume from {min:+} dB to {max:+} dB with {inc} dB increments"),
                ),
                Err(err) => host.log(
                    LogLevel::Error,
                    &format!("cannot get volume range (error {err})"),
                ),
            }
            Some(ep)
        }
        Err(err) => {
            host.log(
                LogLevel::Error,
                &format!("cannot activate endpoint volume (error {err})"),
            );
            None
        }
    };

    guard = mm_session_mainloop(host, guard, sync, volume.as_deref_mut())?;

    // Deregister callbacks without holding `sys->lock`, matching `mmdevice.c`.
    drop(guard);
    drop(endpoint);
    if let Some(ref mut mgr) = manager {
        let _ = mgr.unregister_duck_notification();
    }
    drop(volume);
    drop(control);
    drop(manager);

    let mut guard = inner.lock().ok()?;
    guard.dev = None;

    Some((guard, HResult::S_OK))
}

/// Inner session loop (`MMSessionMainloop` in `mmdevice.c`).
fn mm_session_mainloop<'a, 'v>(
    host: &dyn AoutHost,
    mut guard: std::sync::MutexGuard<'a, MmDeviceInner>,
    sync: &SyncPrimitives,
    mut volume: Option<&mut (dyn SimpleAudioVolume + 'v)>,
) -> Option<std::sync::MutexGuard<'a, MmDeviceInner>> {
    let mut report_volume = true;
    let mut report_mute = true;

    while guard.device_status != DeviceAcquisitionStatus::Pending && guard.it_active {
        if let Some(ref mut vol_iface) = volume {
            if std::mem::take(&mut guard.session_volume_changed) {
                report_volume = true;
                report_mute = true;
            }

            if guard.requested_volume >= 0.0 {
                let hr = vol_iface.set_master_volume(guard.requested_volume);
                if hr.failed() {
                    host.log(
                        LogLevel::Error,
                        &format!("cannot set master volume (error {hr})"),
                    );
                }
                report_volume = true;
                guard.requested_volume = -1.0;
            }

            if report_volume {
                match vol_iface.get_master_volume() {
                    Ok(level) => host.volume_report(restore_user_volume(level, guard.gain)),
                    Err(err) => host.log(
                        LogLevel::Error,
                        &format!("cannot get master volume (error {err})"),
                    ),
                }
                report_volume = false;
            }

            if let Some(mute) = guard.requested_mute.take() {
                let hr = vol_iface.set_mute(mute);
                if hr.failed() {
                    host.log(
                        LogLevel::Error,
                        &format!("cannot set mute (error {hr})"),
                    );
                }
                report_mute = true;
            }

            if report_mute {
                match vol_iface.get_mute() {
                    Ok(mute) => host.mute_report(mute),
                    Err(err) => host.log(
                        LogLevel::Error,
                        &format!("cannot get mute (error {err})"),
                    ),
                }
                report_mute = false;
            }
        }

        let now = guard.current_tick();
        let wait_ms = if let Some(ref mut owner) = guard.stream {
            owner.process_timer(now)
        } else {
            None
        };

        if !std::mem::take(&mut guard.work_signaled) {
            if !guard.it_active || guard.device_status == DeviceAcquisitionStatus::Pending {
                break;
            }
            if let Some(ms) = wait_ms {
                let (next_guard, _) = sync
                    .work_cv
                    .wait_timeout(guard, Duration::from_millis(ms))
                    .ok()?;
                guard = next_guard;
                guard.work_signaled = false;
            } else {
                while !std::mem::take(&mut guard.work_signaled) {
                    if !guard.it_active || guard.device_status == DeviceAcquisitionStatus::Pending
                    {
                        break;
                    }
                    guard = sync.work_cv.wait(guard).ok()?;
                }
            }
        }

        if !guard.it_active || guard.device_status == DeviceAcquisitionStatus::Pending {
            break;
        }

        if let Some(ref mut owner) = guard.stream {
            let hr = owner.play_all();
            if hr.is_device_invalidated() {
                guard.device_name = None;
                guard.device_status = DeviceAcquisitionStatus::Pending;
            }
        }
    }

    Some(guard)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

    #[derive(Default)]
    struct RecordingHost {
        hotplugs: Mutex<Vec<(String, Option<String>)>>,
        devices: Mutex<Vec<String>>,
        volumes: Mutex<Vec<f32>>,
        mutes: Mutex<Vec<bool>>,
        gains: Mutex<Vec<f32>>,
        policies: Mutex<Vec<bool>>,
        restarts: Mutex<Vec<bool>>,
        headphones: Mutex<Vec<bool>>,
    }

    impl AoutHost for RecordingHost {
        fn hotplug_report(&self, id: &str, name: Option<&str>) {
            self.hotplugs
                .lock()
                .expect("lock")
                .push((id.to_owned(), name.map(str::to_owned)));
        }
        fn device_report(&self, id: &str) {
            self.devices.lock().expect("lock").push(id.to_owned());
        }
        fn volume_report(&self, volume: f32) {
            self.volumes.lock().expect("lock").push(volume);
        }
        fn mute_report(&self, mute: bool) {
            self.mutes.lock().expect("lock").push(mute);
        }
        fn gain_request(&self, gain: f32) {
            self.gains.lock().expect("lock").push(gain);
        }
        fn policy_report(&self, ducked: bool) {
            self.policies.lock().expect("lock").push(ducked);
        }
        fn restart_request(&self, restart_decoder: bool) {
            self.restarts.lock().expect("lock").push(restart_decoder);
        }
        fn timing_report(&self, _system_ts: VlcTick, _audio_ts: VlcTick) {}
        fn set_headphones(&self, headphones: bool) {
            self.headphones.lock().expect("lock").push(headphones);
        }
    }

    struct MockSessionControl {
        display_name: Arc<Mutex<Option<String>>>,
    }

    impl AudioSessionControl for MockSessionControl {
        fn set_display_name(&mut self, name: &str) -> HResult {
            *self.display_name.lock().expect("lock") = Some(name.to_owned());
            HResult::S_OK
        }
        fn session_instance_identifier(&mut self) -> Option<String> {
            Some("mock-siid-1".to_owned())
        }
    }

    struct MockSimpleVolume {
        level: Arc<Mutex<f32>>,
        mute: Arc<Mutex<bool>>,
    }

    impl SimpleAudioVolume for MockSimpleVolume {
        fn set_master_volume(&mut self, level: f32) -> HResult {
            *self.level.lock().expect("lock") = level;
            HResult::S_OK
        }
        fn get_master_volume(&mut self) -> Result<f32, HResult> {
            Ok(*self.level.lock().expect("lock"))
        }
        fn set_mute(&mut self, mute: bool) -> HResult {
            *self.mute.lock().expect("lock") = mute;
            HResult::S_OK
        }
        fn get_mute(&mut self) -> Result<bool, HResult> {
            Ok(*self.mute.lock().expect("lock"))
        }
    }

    struct MockSessionManager {
        display_name: Arc<Mutex<Option<String>>>,
        level: Arc<Mutex<f32>>,
        mute: Arc<Mutex<bool>>,
    }

    impl AudioSessionManager for MockSessionManager {
        fn get_audio_session_control(
            &mut self,
            _session_guid: Option<Guid>,
        ) -> Result<Box<dyn AudioSessionControl>, HResult> {
            Ok(Box::new(MockSessionControl {
                display_name: Arc::clone(&self.display_name),
            }))
        }
        fn get_simple_audio_volume(
            &mut self,
            _session_guid: Option<Guid>,
            _cross_process: bool,
        ) -> Result<Box<dyn SimpleAudioVolume>, HResult> {
            Ok(Box::new(MockSimpleVolume {
                level: Arc::clone(&self.level),
                mute: Arc::clone(&self.mute),
            }))
        }
    }

    struct MockEndpointVolume;
    impl AudioEndpointVolume for MockEndpointVolume {
        fn get_volume_range(&mut self) -> Result<(f32, f32, f32), HResult> {
            Ok((-65.25, 0.0, 0.5))
        }
    }

    struct MockDevice {
        id: String,
        name: Option<String>,
        flow: DataFlow,
        state: DeviceState,
        form: EndpointFormFactor,
        display_name: Arc<Mutex<Option<String>>>,
        level: Arc<Mutex<f32>>,
        mute: Arc<Mutex<bool>>,
    }

    impl MockDevice {
        fn new_render(id: &str, name: Option<&str>, form: EndpointFormFactor) -> Self {
            Self {
                id: id.to_owned(),
                name: name.map(str::to_owned),
                flow: DataFlow::Render,
                state: DeviceState::Active,
                form,
                display_name: Arc::new(Mutex::new(None)),
                level: Arc::new(Mutex::new(1.0)),
                mute: Arc::new(Mutex::new(false)),
            }
        }
    }

    impl MmDevice for MockDevice {
        fn id(&self) -> Result<String, HResult> {
            Ok(self.id.clone())
        }
        fn friendly_name(&self) -> Option<String> {
            self.name.clone()
        }
        fn data_flow(&self) -> Result<DataFlow, HResult> {
            Ok(self.flow)
        }
        fn state(&self) -> Result<DeviceState, HResult> {
            Ok(self.state)
        }
        fn form_factor(&self) -> Option<EndpointFormFactor> {
            Some(self.form)
        }
        fn activate_session_manager(&self) -> Result<Box<dyn AudioSessionManager>, HResult> {
            Ok(Box::new(MockSessionManager {
                display_name: Arc::clone(&self.display_name),
                level: Arc::clone(&self.level),
                mute: Arc::clone(&self.mute),
            }))
        }
        fn activate_endpoint_volume(&self) -> Result<Box<dyn AudioEndpointVolume>, HResult> {
            Ok(Box::new(MockEndpointVolume))
        }
    }

    struct MockEnumerator {
        devices: Vec<Arc<dyn MmDevice>>,
        default_id: String,
    }

    impl MmDeviceEnumerator for MockEnumerator {
        fn enum_audio_endpoints(
            &self,
            _flow: DataFlow,
            _state_mask: u32,
        ) -> Result<Vec<Arc<dyn MmDevice>>, HResult> {
            Ok(self.devices.clone())
        }
        fn get_device(&self, id: &str) -> Result<Arc<dyn MmDevice>, HResult> {
            self.devices
                .iter()
                .find(|d| d.id().ok().as_deref() == Some(id))
                .cloned()
                .ok_or(HResult::E_FAIL)
        }
        fn get_default_audio_endpoint(
            &self,
            _flow: DataFlow,
            _role: Role,
        ) -> Result<Arc<dyn MmDevice>, HResult> {
            self.get_device(&self.default_id)
        }
    }

    struct MockStream {
        played: Arc<Mutex<Vec<(Vec<u8>, VlcTick)>>>,
        paused: Arc<Mutex<Option<bool>>>,
        flushed: Arc<AtomicUsize>,
        stopped: Arc<AtomicUsize>,
        reject_first_with_s_false: bool,
    }

    impl AoutStream for MockStream {
        fn stop(&mut self) {
            self.stopped.fetch_add(1, Ordering::SeqCst);
        }
        fn play(&mut self, block: VlcFrame, date: VlcTick) -> HResult {
            if self.reject_first_with_s_false {
                self.reject_first_with_s_false = false;
                return HResult::S_FALSE;
            }
            self.played.lock().expect("lock").push((block.data, date));
            HResult::S_OK
        }
        fn pause(&mut self, paused: bool) -> HResult {
            *self.paused.lock().expect("lock") = Some(paused);
            HResult::S_OK
        }
        fn flush(&mut self) -> HResult {
            self.flushed.fetch_add(1, Ordering::SeqCst);
            HResult::S_OK
        }
    }

    struct MockStreamFactory {
        played: Arc<Mutex<Vec<(Vec<u8>, VlcTick)>>>,
        paused: Arc<Mutex<Option<bool>>>,
        flushed: Arc<AtomicUsize>,
        stopped: Arc<AtomicUsize>,
    }

    impl AoutStreamFactory for MockStreamFactory {
        fn start_stream(
            &self,
            _backend: &str,
            _device: &dyn MmDevice,
            _fmt: &mut AudioSampleFormat,
            _session_guid: Option<Guid>,
        ) -> Result<Box<dyn AoutStream>, HResult> {
            Ok(Box::new(MockStream {
                played: Arc::clone(&self.played),
                paused: Arc::clone(&self.paused),
                flushed: Arc::clone(&self.flushed),
                stopped: Arc::clone(&self.stopped),
                reject_first_with_s_false: false,
            }))
        }
    }

    #[test]
    fn test_volume_cubic_taper_and_gain_math() {
        let (vol0, gain0) = compute_tapered_volume(0.0);
        assert_eq!(vol0, 0.0);
        assert_eq!(gain0, 1.0);

        let (vol_half, gain_half) = compute_tapered_volume(0.5);
        assert!((vol_half - 0.125).abs() < 1e-6);
        assert_eq!(gain_half, 1.0);
        assert!((restore_user_volume(vol_half, gain_half) - 0.5).abs() < 1e-6);

        let (vol_max, gain_max) = compute_tapered_volume(1.25);
        assert_eq!(vol_max, 1.0);
        assert!((gain_max - 1.953125).abs() < 1e-6);
        assert!((restore_user_volume(vol_max, gain_max) - 1.25).abs() < 1e-6);
    }

    #[test]
    fn test_passthrough_policy_and_format_detection() {
        let pcm = AudioSampleFormat::default();
        assert!(!pcm.is_spdif());
        assert!(!pcm.is_hdmi());
        assert!(pcm.passthrough_allowed(PassthroughMode::Disabled));

        let ac3 = AudioSampleFormat {
            format: VLC_CODEC_A52,
            ..Default::default()
        };
        assert!(ac3.is_spdif());
        assert!(!ac3.is_hdmi());
        assert!(!ac3.passthrough_allowed(PassthroughMode::Disabled));
        assert!(ac3.passthrough_allowed(PassthroughMode::Enabled));
        assert!(ac3.passthrough_allowed(PassthroughMode::EnabledHd));

        let eac3 = AudioSampleFormat {
            format: VLC_CODEC_EAC3,
            ..Default::default()
        };
        assert!(!eac3.is_spdif());
        assert!(eac3.is_hdmi());
        assert!(!eac3.passthrough_allowed(PassthroughMode::Disabled));
        assert!(!eac3.passthrough_allowed(PassthroughMode::Enabled));
        assert!(eac3.passthrough_allowed(PassthroughMode::EnabledHd));
    }

    #[test]
    fn test_reload_audio_devices_list() {
        let d_render = Arc::new(MockDevice::new_render(
            "{dev-1}",
            Some("Speakers"),
            EndpointFormFactor::Speakers,
        ));
        let d_unnamed = Arc::new(MockDevice::new_render(
            "{dev-2}",
            None,
            EndpointFormFactor::Headphones,
        ));
        let d_capture = Arc::new(MockDevice {
            id: "{mic-1}".to_owned(),
            name: Some("Mic".to_owned()),
            flow: DataFlow::Capture,
            state: DeviceState::Active,
            form: EndpointFormFactor::Microphone,
            display_name: Arc::new(Mutex::new(None)),
            level: Arc::new(Mutex::new(1.0)),
            mute: Arc::new(Mutex::new(false)),
        });

        let enumerator = MockEnumerator {
            devices: vec![d_render, d_unnamed, d_capture],
            default_id: "{dev-1}".to_owned(),
        };

        let list = reload_audio_devices(&enumerator).expect("reload");
        assert_eq!(list.ids, vec!["", "{dev-1}", "{dev-2}"]);
        assert_eq!(list.names, vec!["Default", "Speakers", "{dev-2}"]);
    }

    #[test]
    fn test_stream_owner_queue_timer_and_flush() {
        let played = Arc::new(Mutex::new(Vec::new()));
        let paused = Arc::new(Mutex::new(None));
        let flushed = Arc::new(AtomicUsize::new(0));
        let stopped = Arc::new(AtomicUsize::new(0));

        let stream = Box::new(MockStream {
            played: Arc::clone(&played),
            paused: Arc::clone(&paused),
            flushed: Arc::clone(&flushed),
            stopped: Arc::clone(&stopped),
            reject_first_with_s_false: true,
        });
        let mut owner = AoutStreamOwner::new(stream);

        owner.append_block(VlcFrame::new(vec![1, 2, 3]), VLC_TICK_0 + 100);
        assert!(owner.has_pending_blocks());

        // First call returns S_FALSE and preserves the queued block.
        assert_eq!(owner.play_all(), HResult::S_FALSE);
        assert!(owner.has_pending_blocks());

        // Second call drains the block.
        assert_eq!(owner.play_all(), HResult::S_OK);
        assert!(!owner.has_pending_blocks());
        assert_eq!(played.lock().expect("lock").len(), 1);

        // Timer fires 1ms before deadline.
        let fired = Arc::new(AtomicBool::new(false));
        let fired_cb = Arc::clone(&fired);
        let deadline = VLC_TICK_0 + vlc_tick_from_ms(10);
        owner.trigger_timer(
            deadline,
            Box::new(move |_| {
                fired_cb.store(true, Ordering::SeqCst);
            }),
        );
        assert_eq!(
            owner.process_timer(VLC_TICK_0 + vlc_tick_from_ms(5)),
            Some(5)
        );
        assert!(!fired.load(Ordering::SeqCst));
        assert_eq!(
            owner.process_timer(VLC_TICK_0 + vlc_tick_from_ms(9)),
            None
        );
        assert!(fired.load(Ordering::SeqCst));

        // Flush clears queued items and invokes stream flush.
        owner.append_block(VlcFrame::new(vec![9]), VLC_TICK_0 + 200);
        assert_eq!(owner.flush(), HResult::S_OK);
        assert!(!owner.has_pending_blocks());
        assert_eq!(flushed.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn test_mmdevice_open_play_volume_device_select_and_close() {
        let dev1 = Arc::new(MockDevice::new_render(
            "{dev-1}",
            Some("Headphones Out"),
            EndpointFormFactor::Headphones,
        ));
        let dev2 = Arc::new(MockDevice::new_render(
            "{dev-2}",
            Some("Desk Speakers"),
            EndpointFormFactor::Speakers,
        ));

        let enumerator = Arc::new(MockEnumerator {
            devices: vec![dev1, dev2],
            default_id: "{dev-1}".to_owned(),
        });

        let played = Arc::new(Mutex::new(Vec::new()));
        let paused = Arc::new(Mutex::new(None));
        let flushed = Arc::new(AtomicUsize::new(0));
        let stopped = Arc::new(AtomicUsize::new(0));
        let factory = Arc::new(MockStreamFactory {
            played: Arc::clone(&played),
            paused: Arc::clone(&paused),
            flushed: Arc::clone(&flushed),
            stopped: Arc::clone(&stopped),
        });
        let host = Arc::new(RecordingHost::default());

        let cfg = MmDeviceConfig {
            volume: 1.25,
            user_agent: Some("VLC media player".to_owned()),
            ..Default::default()
        };

        let out = MmDeviceOutput::open(cfg, enumerator, factory, Arc::clone(&host) as Arc<dyn AoutHost>)
            .expect("open mmdevice");
        assert_eq!(
            out.device_status().expect("status"),
            DeviceAcquisitionStatus::Acquired
        );
        assert!((out.current_gain().expect("gain") - 1.953125).abs() < 1e-6);

        let mut fmt = AudioSampleFormat::default();
        out.start(&mut fmt).expect("start stream");
        assert_eq!(host.headphones.lock().expect("lock").as_slice(), &[true]);

        out.play(VlcFrame::new(vec![42, 43]), VLC_TICK_0 + 500)
            .expect("play");
        out.pause(true, VLC_TICK_0 + 600).expect("pause");
        assert_eq!(*paused.lock().expect("lock"), Some(true));

        out.mute_set(true).expect("mute");
        out.volume_set(0.5).expect("volume");

        // Ducking / unducking notifications.
        let sink = out.notification_sink().clone();
        assert_eq!(
            sink.on_volume_duck_notification("call-app", 1),
            HResult::S_OK
        );
        assert_eq!(
            sink.on_volume_unduck_notification("call-app"),
            HResult::S_OK
        );
        assert_eq!(host.policies.lock().expect("lock").as_slice(), &[true, false]);

        // Switch device to {dev-2} and verify restart request.
        out.device_select(Some("{dev-2}")).expect("select dev-2");
        assert!(host
            .devices
            .lock()
            .expect("lock")
            .iter()
            .any(|id| id == "{dev-2}"));

        out.flush().expect("flush");
        assert_eq!(flushed.load(Ordering::SeqCst), 1);

        out.stop().expect("stop");
        assert_eq!(stopped.load(Ordering::SeqCst), 1);

        out.close();
    }
}
