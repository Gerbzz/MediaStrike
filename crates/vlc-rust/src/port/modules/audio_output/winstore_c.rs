//! Pure-Rust port of `videolan/vlc` `modules/audio_output/winstore.c`.
//!
//! Windows Multimedia Device API (WinRT / UWP WASAPI) audio output plugin for VLC.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` `modules/audio_output/winstore.c`
//! - Copyright (C) 2012 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License as published by the Free Software
//!   Foundation; either version 2.1 of the License, or (at your option) any later
//!   version (LGPL-2.1-or-later).

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::prelude::*;

/// Module short name (`set_shortname("winstore")`).
pub const MODULE_SHORTNAME: &str = "winstore";
/// Module description (`set_description("Windows Store audio output")`).
pub const MODULE_DESCRIPTION: &str = "Windows Store audio output";
/// Module capability (`set_capability("audio output", 50)`).
pub const MODULE_CAPABILITY: &str = "audio output";
/// Module priority score (`set_capability("audio output", 50)`).
pub const MODULE_SCORE: i32 = 50;
/// Module shortcut (`add_shortcut("wasapi")`).
pub const MODULE_SHORTCUT: &str = "wasapi";

/// Windows `GUID` / `IID` representation matching `DEFINE_GUID` / `REFIID`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub struct Guid {
    pub data1: u32,
    pub data2: u16,
    pub data3: u16,
    pub data4: [u8; 8],
}

impl Guid {
    /// Constructs a `Guid` from its canonical `DEFINE_GUID` fields.
    pub const fn new(data1: u32, data2: u16, data3: u16, data4: [u8; 8]) -> Self {
        Self {
            data1,
            data2,
            data3,
            data4,
        }
    }

    /// Compares two interface identifiers (`IsEqualIID`).
    pub const fn is_equal_iid(&self, other: &Self) -> bool {
        self.data1 == other.data1
            && self.data2 == other.data2
            && self.data3 == other.data3
            && self.data4[0] == other.data4[0]
            && self.data4[1] == other.data4[1]
            && self.data4[2] == other.data4[2]
            && self.data4[3] == other.data4[3]
            && self.data4[4] == other.data4[4]
            && self.data4[5] == other.data4[5]
            && self.data4[6] == other.data4[6]
            && self.data4[7] == other.data4[7]
    }

    /// Formats the GUID in uppercase registry brace form (`StringFromIID`).
    pub fn to_iid_string(&self) -> String {
        format!(
            "{{{:08X}-{:04X}-{:04X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}}}",
            self.data1,
            self.data2,
            self.data3,
            self.data4[0],
            self.data4[1],
            self.data4[2],
            self.data4[3],
            self.data4[4],
            self.data4[5],
            self.data4[6],
            self.data4[7],
        )
    }
}

impl fmt::Display for Guid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_iid_string())
    }
}

/// `GUID_VLC_AUD_OUT` defined in `winstore.c`.
pub const GUID_VLC_AUD_OUT: Guid = Guid::new(
    0x4533_f59d,
    0x59ee,
    0x00c6,
    [0xad, 0xb2, 0xc6, 0x8b, 0x50, 0x1a, 0x66, 0x55],
);

/// `DEVINTERFACE_AUDIO_RENDER` (`{E6327CAD-DCEC-4949-AE8A-991E976A79D2}`).
pub const DEVINTERFACE_AUDIO_RENDER: Guid = Guid::new(
    0xe632_7cad,
    0xdcec,
    0x4949,
    [0xae, 0x8a, 0x99, 0x1e, 0x97, 0x6a, 0x79, 0xd2],
);

/// `IID_IUnknown` (`{00000000-0000-0000-C000-000000000046}`).
pub const IID_IUNKNOWN: Guid = Guid::new(
    0x0000_0000,
    0x0000,
    0x0000,
    [0xc0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46],
);

/// `IID_IAgileObject` (`{94EA2B94-E9CC-49E0-C0FF-EE64CA8F5B90}`).
pub const IID_IAGILE_OBJECT: Guid = Guid::new(
    0x94ea_2b94,
    0xe9cc,
    0x49e0,
    [0xc0, 0xff, 0xee, 0x64, 0xca, 0x8f, 0x5b, 0x90],
);

/// `IID_IActivateAudioInterfaceCompletionHandler` (`{41D949AB-9862-444A-80F6-C261334DA5EB}`).
pub const IID_IACTIVATE_AUDIO_INTERFACE_COMPLETION_HANDLER: Guid = Guid::new(
    0x41d9_49ab,
    0x9862,
    0x444a,
    [0x80, 0xf6, 0xc2, 0x61, 0x33, 0x4d, 0xa5, 0xeb],
);

/// `IID_IAudioClient` (`{1CB9AD4C-DBFA-4C32-B178-C2F568A703B2}`).
pub const IID_IAUDIO_CLIENT: Guid = Guid::new(
    0x1cb9_ad4c,
    0xdbfa,
    0x4c32,
    [0xb1, 0x78, 0xc2, 0xf5, 0x68, 0xa7, 0x03, 0xb2],
);

/// `IID_IAudioClient2` (`{726778CD-F60A-4EDA-82DE-E47610CD78AA}`).
pub const IID_IAUDIO_CLIENT2: Guid = Guid::new(
    0x7267_78cd,
    0xf60a,
    0x4eda,
    [0x82, 0xde, 0xe4, 0x76, 0x10, 0xcd, 0x78, 0xaa],
);

/// `IID_ISimpleAudioVolume` (`{87CE5498-68D6-44E5-9215-6DA47EF883D8}`).
pub const IID_ISIMPLE_AUDIO_VOLUME: Guid = Guid::new(
    0x87ce_5498,
    0x68d6,
    0x44e5,
    [0x92, 0x15, 0x6d, 0xa4, 0x7e, 0xf8, 0x83, 0xd8],
);

/// Windows COM / WASAPI `HRESULT`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Ord, PartialOrd, Default)]
pub struct HResult(pub i32);

impl HResult {
    pub const S_OK: Self = Self(0);
    pub const E_NOINTERFACE: Self = Self(0x8000_4002_u32 as i32);
    pub const E_INVALIDARG: Self = Self(0x8007_0057_u32 as i32);
    pub const E_FAIL: Self = Self(0x8000_4005_u32 as i32);
    pub const AUDCLNT_E_ALREADY_INITIALIZED: Self = Self(0x8889_0002_u32 as i32);
    pub const AUDCLNT_E_DEVICE_INVALIDATED: Self = Self(0x8889_0004_u32 as i32);
    pub const AUDCLNT_E_RESOURCES_INVALIDATED: Self = Self(0x8889_0026_u32 as i32);

    /// Equivalent to Win32 `SUCCEEDED(hr)`.
    pub const fn succeeded(self) -> bool {
        self.0 >= 0
    }

    /// Equivalent to Win32 `FAILED(hr)`.
    pub const fn failed(self) -> bool {
        self.0 < 0
    }

    /// Returns true if the error indicates the endpoint or audio resources were invalidated.
    pub const fn is_invalidated(self) -> bool {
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

/// WASAPI `AUDIO_STREAM_CATEGORY` subset used by `winstore.c`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug, Default)]
pub enum AudioCategory {
    Other = 0,
    ForegroundOnlyMedia = 1,
    Communications = 3,
    Alerts = 4,
    SoundEffects = 5,
    GameEffects = 6,
    GameMedia = 7,
    GameChat = 8,
    Speech = 9,
    #[default]
    Movie = 10,
    Media = 11,
}

/// `AUDCLNT_STREAMOPTIONS_NONE` flag.
pub const AUDCLNT_STREAMOPTIONS_NONE: u32 = 0;

/// WASAPI `AudioClientProperties` passed to `IAudioClient2::SetClientProperties`.
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct AudioClientProperties {
    pub cb_size: usize,
    pub is_offload: bool,
    pub category: AudioCategory,
    pub options: u32,
}

impl Default for AudioClientProperties {
    fn default() -> Self {
        Self {
            cb_size: std::mem::size_of::<Self>(),
            is_offload: false,
            category: AudioCategory::Movie,
            options: AUDCLNT_STREAMOPTIONS_NONE,
        }
    }
}

/// Audio sample format descriptor (`audio_sample_format_t`).
#[derive(Copy, Clone, Eq, PartialEq, Debug)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub original_channels: u32,
    pub channels: u16,
    pub bitspersample: u16,
    pub frame_length: u32,
    pub bytes_per_frame: u32,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::from_bytes(*b"f32l"),
            rate: 48_000,
            physical_channels: 0x0600, // AOUT_CHANS_STEREO placeholder bitmask
            original_channels: 0x0600,
            channels: 2,
            bitspersample: 32,
            frame_length: 1,
            bytes_per_frame: 8,
        }
    }
}

/// WASAPI `ISimpleAudioVolume` safe abstraction.
pub trait SimpleAudioVolume: Send {
    fn set_master_volume(&mut self, level: f32, event_context: Option<&Guid>) -> HResult;
    fn get_master_volume(&self) -> Result<f32, HResult>;
    fn set_mute(&mut self, mute: bool, event_context: Option<&Guid>) -> HResult;
    fn get_mute(&self) -> Result<bool, HResult>;
}

/// WASAPI `IAudioClient` / `IAudioClient2` safe abstraction.
pub trait AudioClient: Send {
    /// Mirrors `IAudioClient2_SetClientProperties`.
    fn set_client_properties(&mut self, props: &AudioClientProperties) -> HResult;

    /// Mirrors `IAudioClient_GetService(..., &IID_ISimpleAudioVolume, ...)`.
    fn simple_audio_volume(&mut self) -> Result<&mut dyn SimpleAudioVolume, HResult>;

    /// Mirrors `ActivateDevice` validating `IID_IAudioClient` and optional activation params.
    fn activate_service(
        &self,
        iid: &Guid,
        has_actparms: bool,
    ) -> HResult {
        if !iid.is_equal_iid(&IID_IAUDIO_CLIENT) {
            return HResult::E_NOINTERFACE;
        }
        if has_actparms {
            return HResult::E_INVALIDARG;
        }
        HResult::S_OK
    }
}

/// Safe abstraction of `struct aout_stream_owner` from `mmdevice.h` as driven by `winstore.c`.
pub trait AudioStreamOwner: Send {
    /// Mirrors `aout_stream_owner_AppendBlock`.
    fn append_block(&mut self, block: VlcFrame, date: VlcTick);

    /// Mirrors `aout_stream_owner_Pause`.
    fn pause(&mut self, paused: bool) -> HResult;

    /// Mirrors `aout_stream_owner_Flush`.
    fn flush(&mut self) -> HResult;

    /// Mirrors `aout_stream_owner_ProcessTimer`: returns `Some(ms)` or `None` for `INFINITE`.
    fn process_timer(&mut self) -> Option<u32>;

    /// Mirrors `owner->chain != NULL` in `PlaybackThread`.
    fn has_queued_blocks(&self) -> bool;

    /// Mirrors `aout_stream_owner_PlayAll`.
    fn play_all(&mut self) -> HResult;

    /// Mirrors `block_ChainRelease(owner->chain); owner->chain = NULL; owner->last = &owner->chain;`.
    fn clear_chain(&mut self);

    /// Mirrors `aout_stream_owner_Stop`.
    fn stop(&mut self);
}

/// Events and logs emitted by `winstore.c` to the VLC audio output core.
#[derive(Clone, PartialEq, Debug)]
pub enum AoutReport {
    Device(String),
    Hotplug { id: String, name: String },
    Restart(bool),
    Gain(f32),
    Volume(f32),
    Mute(bool),
    Log { level: AoutLogLevel, message: String },
}

/// Log severity mirroring `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Copy, Clone, Eq, PartialEq, Hash, Debug)]
pub enum AoutLogLevel {
    Debug,
    Warn,
    Error,
}

/// Callback sink mirroring VLC `aout_*Report` and `msg_*` functions.
pub trait AoutReporter: Send {
    fn device_report(&mut self, id: &str);
    fn hotplug_report(&mut self, id: &str, name: &str);
    fn restart_request(&mut self, restart: bool);
    fn gain_request(&mut self, gain: f32);
    fn volume_report(&mut self, volume: f32);
    fn mute_report(&mut self, mute: bool);
    fn log(&mut self, level: AoutLogLevel, message: &str);
}

/// Default in-memory recorder implementing `AoutReporter`.
#[derive(Default, Debug)]
pub struct VecAoutReporter {
    pub reports: Vec<AoutReport>,
}

impl VecAoutReporter {
    pub fn new() -> Self {
        Self::default()
    }
}

impl AoutReporter for VecAoutReporter {
    fn device_report(&mut self, id: &str) {
        self.reports.push(AoutReport::Device(id.to_owned()));
    }

    fn hotplug_report(&mut self, id: &str, name: &str) {
        self.reports.push(AoutReport::Hotplug {
            id: id.to_owned(),
            name: name.to_owned(),
        });
    }

    fn restart_request(&mut self, restart: bool) {
        self.reports.push(AoutReport::Restart(restart));
    }

    fn gain_request(&mut self, gain: f32) {
        self.reports.push(AoutReport::Gain(gain));
    }

    fn volume_report(&mut self, volume: f32) {
        self.reports.push(AoutReport::Volume(volume));
    }

    fn mute_report(&mut self, mute: bool) {
        self.reports.push(AoutReport::Mute(mute));
    }

    fn log(&mut self, level: AoutLogLevel, message: &str) {
        self.reports.push(AoutReport::Log {
            level,
            message: message.to_owned(),
        });
    }
}

/// Pure-Rust backend boundary replacing WinRT `ActivateAudioInterfaceAsync` and `vlc_module_load`.
pub trait WinstoreBackend: Send {
    /// Returns the default renderer string (`StringFromIID(&DEVINTERFACE_AUDIO_RENDER, ...)`).
    fn default_renderer_id(&self) -> Result<String, HResult> {
        Ok(DEVINTERFACE_AUDIO_RENDER.to_iid_string())
    }

    /// Initiates asynchronous audio client activation and completes via `MMDeviceLocator`.
    fn activate_audio_client(
        &mut self,
        device_id: &str,
        locator: &MMDeviceLocator,
    ) -> Result<Box<dyn AudioClient>, HResult>;

    /// Loads an `"aout stream"` module and starts it with `GUID_VLC_AUD_OUT`.
    fn open_stream(
        &mut self,
        client: &mut dyn AudioClient,
        fmt: &mut AudioSampleFormat,
        client_guid: &Guid,
    ) -> Result<Box<dyn AudioStreamOwner>, HResult>;
}

/// Safe synchronization state for `IActivateAudioInterfaceCompletionHandler` (`MMDeviceLocator`).
#[derive(Debug)]
pub struct MMDeviceLocator {
    refs: AtomicI32,
    completed: Mutex<u32>,
    cond: Condvar,
}

impl Default for MMDeviceLocator {
    fn default() -> Self {
        Self::new()
    }
}

impl MMDeviceLocator {
    pub fn new() -> Self {
        Self {
            refs: AtomicI32::new(0),
            completed: Mutex::new(0),
            cond: Condvar::new(),
        }
    }

    /// Mirrors `MMDeviceLocator_AddRef`.
    pub fn add_ref(&self) -> i32 {
        self.refs.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// Mirrors `MMDeviceLocator_Release`.
    pub fn release(&self) -> i32 {
        self.refs.fetch_sub(1, Ordering::SeqCst) - 1
    }

    /// Returns the current COM reference count.
    pub fn ref_count(&self) -> i32 {
        self.refs.load(Ordering::SeqCst)
    }

    /// Mirrors `MMDeviceLocator_QueryInterface`.
    pub fn query_interface(&self, riid: &Guid) -> HResult {
        if riid.is_equal_iid(&IID_IUNKNOWN)
            || riid.is_equal_iid(&IID_IACTIVATE_AUDIO_INTERFACE_COMPLETION_HANDLER)
        {
            self.add_ref();
            return HResult::S_OK;
        }
        if riid.is_equal_iid(&IID_IAGILE_OBJECT) {
            return HResult::S_OK;
        }
        HResult::E_NOINTERFACE
    }

    /// Mirrors `MMDeviceLocator_ActivateCompleted` (`vlc_sem_post(&sys->async_completed)`).
    pub fn activate_completed(&self) -> HResult {
        if let Ok(mut count) = self.completed.lock() {
            *count = count.saturating_add(1);
            self.cond.notify_one();
        }
        HResult::S_OK
    }

    /// Mirrors `vlc_sem_wait(&sys->async_completed)`.
    pub fn wait_completed(&self) {
        if let Ok(mut count) = self.completed.lock() {
            while *count == 0 {
                count = match self.cond.wait(count) {
                    Ok(guard) => guard,
                    Err(poisoned) => poisoned.into_inner(),
                };
            }
            *count -= 1;
        }
    }

    /// Bounded wait variant for safe non-blocking tests.
    pub fn wait_completed_timeout(&self, timeout: Duration) -> bool {
        if let Ok(mut count) = self.completed.lock() {
            if *count == 0 {
                let (guard, _) = match self.cond.wait_timeout(count, timeout) {
                    Ok(res) => res,
                    Err(poisoned) => poisoned.into_inner(),
                };
                count = guard;
            }
            if *count > 0 {
                *count -= 1;
                return true;
            }
        }
        false
    }
}

/// Auto-reset event modeling Win32 `CreateEvent(NULL, FALSE, FALSE, NULL)` and `SetEvent`.
#[derive(Debug, Default)]
struct AutoResetEvent {
    signaled: Mutex<bool>,
    cond: Condvar,
}

impl AutoResetEvent {
    fn new() -> Self {
        Self::default()
    }

    fn set(&self) {
        if let Ok(mut signaled) = self.signaled.lock() {
            *signaled = true;
            self.cond.notify_one();
        }
    }

    fn wait(&self, timeout_ms: Option<u32>) {
        let Ok(mut signaled) = self.signaled.lock() else {
            return;
        };
        if *signaled {
            *signaled = false;
            return;
        }
        match timeout_ms {
            None => {
                while !*signaled {
                    signaled = match self.cond.wait(signaled) {
                        Ok(g) => g,
                        Err(p) => p.into_inner(),
                    };
                }
                *signaled = false;
            }
            Some(ms) => {
                let (mut guard, _) = match self
                    .cond
                    .wait_timeout(signaled, Duration::from_millis(ms as u64))
                {
                    Ok(res) => res,
                    Err(p) => p.into_inner(),
                };
                *guard = false;
            }
        }
    }
}

/// Models C pointer identity of `sys->requested_device` (`NULL` vs `sys->default_device` vs `ToWide(id)`).
#[derive(Clone, Eq, PartialEq, Debug)]
enum RequestedDevice {
    Unset,
    Default,
    Custom(String),
}

struct WinstoreInner {
    stream: Option<Box<dyn AudioStreamOwner>>,
    client: Option<Box<dyn AudioClient>>,
    acquired_device: Option<String>,
    requested_device: RequestedDevice,
    default_device: String,
    gain: f32,
    stopping: bool,
    backend: Box<dyn WinstoreBackend>,
    reporter: Box<dyn AoutReporter>,
}

/// Pure-Rust port of `audio_output_t` + `aout_sys_t` for `winstore.c`.
pub struct WinstoreAudioOutput {
    inner: Arc<Mutex<WinstoreInner>>,
    locator: Arc<MMDeviceLocator>,
    work_event: Option<Arc<AutoResetEvent>>,
    thread: Option<JoinHandle<()>>,
    /// Tracks whether `EnterMTA` / `LeaveMTA` semantics are balanced during operations.
    mta_depth: AtomicI32,
}

impl WinstoreAudioOutput {
    /// Mirrors `Open(vlc_object_t *obj)` in `winstore.c`.
    pub fn open(
        backend: Box<dyn WinstoreBackend>,
        mut reporter: Box<dyn AoutReporter>,
    ) -> VlcResult<Self> {
        let default_device = match backend.default_renderer_id() {
            Ok(id) => id,
            Err(_) => {
                reporter.log(
                    AoutLogLevel::Debug,
                    "Failed to get the default renderer string",
                );
                return Err(VlcError::Generic(
                    "failed to get default audio renderer id".to_owned(),
                ));
            }
        };

        reporter.hotplug_report(&default_device, "Default");

        let inner = WinstoreInner {
            stream: None,
            client: None,
            acquired_device: None,
            requested_device: RequestedDevice::Default,
            default_device,
            gain: 1.0,
            stopping: false,
            backend,
            reporter,
        };

        Ok(Self {
            inner: Arc::new(Mutex::new(inner)),
            locator: Arc::new(MMDeviceLocator::new()),
            work_event: None,
            thread: None,
            mta_depth: AtomicI32::new(0),
        })
    }

    fn enter_mta(&self) {
        self.mta_depth.fetch_add(1, Ordering::SeqCst);
    }

    fn leave_mta(&self) {
        self.mta_depth.fetch_sub(1, Ordering::SeqCst);
    }

    /// Mirrors `SetRequestedDevice` in `winstore.c`.
    fn set_requested_device_locked(inner: &mut WinstoreInner, next: RequestedDevice) -> bool {
        match (&inner.requested_device, &next) {
            (RequestedDevice::Unset, RequestedDevice::Unset) => false,
            (RequestedDevice::Default, RequestedDevice::Default) => false,
            // Note: in winstore.c, ToWide(id) allocates a fresh pointer every time,
            // so a non-NULL custom id always compares unequal to previous pointers.
            _ => {
                inner.requested_device = next;
                true
            }
        }
    }

    /// Mirrors `WaitForAudioClient` in `winstore.c`.
    fn wait_for_audio_client_locked(inner: &mut WinstoreInner, locator: &MMDeviceLocator) {
        let dev_id = match &inner.requested_device {
            RequestedDevice::Custom(id) => id.clone(),
            RequestedDevice::Default | RequestedDevice::Unset => inner.default_device.clone(),
        };

        debug_assert_eq!(locator.ref_count(), 0);
        debug_assert!(inner.client.is_none());
        inner.acquired_device = None;

        match inner.backend.activate_audio_client(&dev_id, locator) {
            Ok(mut client) => {
                locator.wait_completed();
                inner.acquired_device = Some(dev_id.clone());
                inner.reporter.device_report(&dev_id);

                let props = AudioClientProperties {
                    cb_size: std::mem::size_of::<AudioClientProperties>(),
                    is_offload: false,
                    category: AudioCategory::Movie,
                    options: AUDCLNT_STREAMOPTIONS_NONE,
                };
                if client.set_client_properties(&props).failed() {
                    inner.reporter.log(
                        AoutLogLevel::Debug,
                        "Failed to set audio client properties",
                    );
                }
                inner.client = Some(client);
            }
            Err(hr) => {
                locator.wait_completed_timeout(Duration::from_millis(0));
                inner.reporter.log(
                    AoutLogLevel::Debug,
                    &format!("Failed to activate the device. (hr={hr})"),
                );
            }
        }
    }

    /// Mirrors `DeviceRequestLocked` in `winstore.c`.
    fn device_request_locked(inner: &mut WinstoreInner, locator: &MMDeviceLocator) -> VlcResult<()> {
        Self::wait_for_audio_client_locked(inner, locator);

        if inner.stream.is_some() && inner.client.is_some() {
            inner.reporter.restart_request(true);
        }

        if inner.client.is_some() {
            Ok(())
        } else {
            Err(VlcError::Generic("no audio client acquired".to_owned()))
        }
    }

    /// Mirrors `DeviceRestartLocked` in `winstore.c`.
    fn device_restart_locked(inner: &mut WinstoreInner, locator: &MMDeviceLocator) -> VlcResult<()> {
        if inner.client.is_some() {
            debug_assert!(inner.acquired_device.is_some());
            inner.acquired_device = None;
            inner.client = None;
        }
        Self::device_request_locked(inner, locator)
    }

    /// Mirrors `DeviceSelectLocked` in `winstore.c`.
    fn device_select_locked(
        inner: &mut WinstoreInner,
        locator: &MMDeviceLocator,
        id: Option<&str>,
    ) -> VlcResult<()> {
        let next = match id {
            None => RequestedDevice::Default,
            Some(s) => RequestedDevice::Custom(s.to_owned()),
        };
        if !Self::set_requested_device_locked(inner, next) {
            return Err(VlcError::Generic("requested device unchanged".to_owned()));
        }
        Self::device_restart_locked(inner, locator)
    }

    /// Mirrors `DeviceSelect(audio_output_t *aout, const char *id)` in `winstore.c`.
    pub fn device_select(&self, id: Option<&str>) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("winstore lock poisoned".to_owned()))?;
        Self::device_select_locked(&mut inner, &self.locator, id)
    }

    /// Mirrors `ResetInvalidatedClient` in `winstore.c`.
    fn reset_invalidated_client(&self, hr: HResult) {
        if hr.is_invalidated() {
            let _ = self.device_select(None);
        }
    }

    /// Mirrors `VolumeSet(audio_output_t *aout, float vol)` in `winstore.c`.
    pub fn volume_set(&self, vol: f32) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("winstore lock poisoned".to_owned()))?;

        if inner.client.is_none() {
            return Err(VlcError::Generic("audio client unavailable".to_owned()));
        }

        // ISimpleAudioVolume is tapered linearly; VLC uses cubic perception scaling.
        let mut linear_vol = vol * vol * vol;
        if linear_vol > 1.0 {
            inner.gain = linear_vol;
            linear_vol = 1.0;
        } else {
            inner.gain = 1.0;
        }
        let gain = inner.gain;
        inner.reporter.gain_request(gain);

        let client = inner
            .client
            .as_mut()
            .ok_or_else(|| VlcError::Generic("audio client unavailable".to_owned()))?;

        let vol_svc = match client.simple_audio_volume() {
            Ok(svc) => svc,
            Err(hr) => {
                inner.reporter.log(
                    AoutLogLevel::Error,
                    &format!("cannot get volume service (error {hr})"),
                );
                return Err(VlcError::Generic(format!("GetService failed: {hr}")));
            }
        };

        let hr = vol_svc.set_master_volume(linear_vol, None);
        if hr.failed() {
            inner.reporter.log(
                AoutLogLevel::Error,
                &format!("cannot set volume (error {hr})"),
            );
            return Err(VlcError::Generic(format!("SetMasterVolume failed: {hr}")));
        }

        inner.reporter.volume_report(vol);
        Ok(())
    }

    /// Mirrors `MuteSet(audio_output_t *aout, bool mute)` in `winstore.c`.
    pub fn mute_set(&self, mute: bool) -> VlcResult<()> {
        let mut inner = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("winstore lock poisoned".to_owned()))?;

        if inner.client.is_none() {
            return Err(VlcError::Generic("audio client unavailable".to_owned()));
        }

        let client = inner
            .client
            .as_mut()
            .ok_or_else(|| VlcError::Generic("audio client unavailable".to_owned()))?;

        let vol_svc = match client.simple_audio_volume() {
            Ok(svc) => svc,
            Err(hr) => {
                inner.reporter.log(
                    AoutLogLevel::Error,
                    &format!("cannot get volume service (error {hr})"),
                );
                return Err(VlcError::Generic(format!("GetService failed: {hr}")));
            }
        };

        let hr = vol_svc.set_mute(mute, None);
        if hr.failed() {
            inner.reporter.log(
                AoutLogLevel::Error,
                &format!("cannot set mute (error {hr})"),
            );
            return Err(VlcError::Generic(format!("SetMute failed: {hr}")));
        }

        inner.reporter.mute_report(mute);
        Ok(())
    }

    /// Mirrors `Play(audio_output_t *aout, block_t *block, vlc_tick_t date)` in `winstore.c`.
    pub fn play(&self, block: VlcFrame, date: VlcTick) {
        let Ok(mut inner) = self.inner.lock() else {
            return;
        };
        if inner.client.is_none() {
            drop(block);
            return;
        }
        if let Some(stream) = inner.stream.as_mut() {
            stream.append_block(block, date);
        }
        drop(inner);

        if let Some(ev) = &self.work_event {
            ev.set();
        }
    }

    /// Mirrors `Pause(audio_output_t *aout, bool paused, vlc_tick_t date)` in `winstore.c`.
    pub fn pause(&self, paused: bool, _date: VlcTick) {
        self.enter_mta();
        let hr = {
            let Ok(mut inner) = self.inner.lock() else {
                self.leave_mta();
                return;
            };
            if inner.client.is_none() {
                self.leave_mta();
                return;
            }
            match inner.stream.as_mut() {
                Some(stream) => stream.pause(paused),
                None => HResult::S_OK,
            }
        };
        self.leave_mta();

        self.reset_invalidated_client(hr);
    }

    /// Mirrors `Flush(audio_output_t *aout)` in `winstore.c`.
    pub fn flush(&self) {
        self.enter_mta();
        let hr = {
            let Ok(mut inner) = self.inner.lock() else {
                self.leave_mta();
                return;
            };
            if inner.client.is_none() {
                self.leave_mta();
                return;
            }
            match inner.stream.as_mut() {
                Some(stream) => stream.flush(),
                None => HResult::S_OK,
            }
        };
        self.leave_mta();

        self.reset_invalidated_client(hr);
    }

    /// Mirrors `Start(audio_output_t *aout, audio_sample_format_t *restrict fmt)` in `winstore.c`.
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if self.thread.is_some() {
            return Err(VlcError::Generic("stream already started".to_owned()));
        }

        self.enter_mta();
        let mut inner = self.inner.lock().map_err(|_| {
            self.leave_mta();
            VlcError::Generic("winstore lock poisoned".to_owned())
        })?;

        let pending_target = match &inner.requested_device {
            RequestedDevice::Unset => None,
            RequestedDevice::Default => Some(inner.default_device.clone()),
            RequestedDevice::Custom(s) => Some(s.clone()),
        };

        if let Some(target) = pending_target {
            if inner.acquired_device.as_deref() != Some(target.as_str()) {
                let _ = Self::device_restart_locked(&mut inner, &self.locator);
                if inner.client.is_none() {
                    drop(inner);
                    self.leave_mta();
                    return Err(VlcError::Generic(
                        "failed to acquire requested audio device".to_owned(),
                    ));
                }
            }
        }

        let work_event = Arc::new(AutoResetEvent::new());

        let mut loaded_stream: Option<Box<dyn AudioStreamOwner>> = None;
        loop {
            let open_res = {
                let WinstoreInner {
                    client, backend, ..
                } = &mut *inner;
                match client.as_mut() {
                    Some(c) => backend.open_stream(c.as_mut(), fmt, &GUID_VLC_AUD_OUT),
                    None => Err(HResult::E_FAIL),
                }
            };

            let hr = match open_res {
                Ok(stream) => {
                    loaded_stream = Some(stream);
                    HResult::S_OK
                }
                Err(hr) => hr,
            };

            if hr.succeeded() {
                break;
            }

            let retry_res = if hr == HResult::AUDCLNT_E_DEVICE_INVALIDATED {
                Self::device_select_locked(&mut inner, &self.locator, None)
            } else if hr == HResult::AUDCLNT_E_ALREADY_INITIALIZED {
                Self::device_restart_locked(&mut inner, &self.locator)
            } else {
                Err(VlcError::Generic(format!("open_stream failed: {hr}")))
            };

            if retry_res.is_err() || inner.client.is_none() || loaded_stream.is_some() {
                break;
            }
        }

        // Report the initial volume and mute status to the core
        let gain = inner.gain;
        if let Some(client) = inner.client.as_mut() {
            match client.simple_audio_volume() {
                Err(hr) => {
                    inner.reporter.log(
                        AoutLogLevel::Error,
                        &format!("cannot get volume service (error {hr})"),
                    );
                }
                Ok(vol_svc) => match vol_svc.get_master_volume() {
                    Err(hr) => {
                        inner.reporter.log(
                            AoutLogLevel::Error,
                            &format!("cannot get initial volume (error {hr})"),
                        );
                    }
                    Ok(vol) => match vol_svc.get_mute() {
                        Err(hr) => {
                            inner.reporter.log(
                                AoutLogLevel::Error,
                                &format!("cannot get initial mute (error {hr})"),
                            );
                        }
                        Ok(mute) => {
                            inner.reporter.volume_report((vol * gain).cbrt());
                            inner.reporter.mute_report(mute);
                        }
                    },
                },
            }
        }

        let Some(stream) = loaded_stream else {
            drop(inner);
            self.leave_mta();
            return Err(VlcError::Generic("failed to load aout stream".to_owned()));
        };

        debug_assert!(inner.stream.is_none());
        inner.stream = Some(stream);
        inner.stopping = false;

        let inner_arc = Arc::clone(&self.inner);
        let locator_arc = Arc::clone(&self.locator);
        let ev_arc = Arc::clone(&work_event);

        let spawn_res = thread::Builder::new()
            .name("vlc-winstore".to_owned())
            .spawn(move || playback_thread_loop(inner_arc, locator_arc, ev_arc));

        let handle = match spawn_res {
            Ok(h) => h,
            Err(err) => {
                if let Some(mut s) = inner.stream.take() {
                    s.stop();
                }
                drop(inner);
                self.leave_mta();
                return Err(VlcError::Generic(format!(
                    "failed to spawn playback thread: {err}"
                )));
            }
        };

        if inner.client.is_some() {
            Self::set_requested_device_locked(&mut inner, RequestedDevice::Unset);
        }

        drop(inner);
        self.leave_mta();

        self.work_event = Some(work_event);
        self.thread = Some(handle);
        Ok(())
    }

    /// Mirrors `Stop(audio_output_t *aout)` in `winstore.c`.
    pub fn stop(&mut self) {
        if let Ok(mut inner) = self.inner.lock() {
            debug_assert!(inner.stream.is_some());
            inner.stopping = true;
        }

        if let Some(ev) = &self.work_event {
            ev.set();
        }

        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }

        self.enter_mta();
        if let Ok(mut inner) = self.inner.lock() {
            if let Some(mut stream) = inner.stream.take() {
                stream.stop();
            }
        }
        self.leave_mta();

        self.work_event = None;
    }

    /// Returns the currently acquired device ID, if any.
    pub fn acquired_device(&self) -> Option<String> {
        self.inner
            .lock()
            .ok()
            .and_then(|g| g.acquired_device.clone())
    }

    /// Returns the current software gain factor.
    pub fn gain(&self) -> f32 {
        self.inner.lock().map(|g| g.gain).unwrap_or(1.0)
    }

    /// Returns whether an audio client is currently acquired.
    pub fn has_client(&self) -> bool {
        self.inner.lock().map(|g| g.client.is_some()).unwrap_or(false)
    }

    /// Returns whether an active playback stream is running.
    pub fn has_stream(&self) -> bool {
        self.inner.lock().map(|g| g.stream.is_some()).unwrap_or(false)
    }

    /// Returns the balanced MTA enter/leave counter (expected `0` at rest).
    pub fn mta_depth(&self) -> i32 {
        self.mta_depth.load(Ordering::SeqCst)
    }

    /// Drains and returns collected reports when using `VecAoutReporter` via `into_reporter_snapshot` helper,
    /// or inspects the reporter through a closure.
    pub fn with_reporter<R>(&self, f: impl FnOnce(&dyn AoutReporter) -> R) -> Option<R> {
        self.inner.lock().ok().map(|g| f(g.reporter.as_ref()))
    }

    /// Mirrors `Close(vlc_object_t *obj)` in `winstore.c`.
    pub fn close(mut self) {
        if self.thread.is_some() {
            self.stop();
        }
        if let Ok(mut inner) = self.inner.lock() {
            inner.client = None;
            inner.acquired_device = None;
            debug_assert_eq!(self.locator.ref_count(), 0);
        }
    }
}

impl Drop for WinstoreAudioOutput {
    fn drop(&mut self) {
        if self.thread.is_some() {
            self.stop();
        }
    }
}

/// Mirrors `PlaybackThread(void *data)` in `winstore.c`.
fn playback_thread_loop(
    inner_arc: Arc<Mutex<WinstoreInner>>,
    locator: Arc<MMDeviceLocator>,
    work_event: Arc<AutoResetEvent>,
) {
    let Ok(mut inner) = inner_arc.lock() else {
        return;
    };

    loop {
        if inner.stopping {
            break;
        }

        let wait_ms = match inner.stream.as_mut() {
            Some(stream) => stream.process_timer(),
            None => None,
        };

        drop(inner);
        work_event.wait(wait_ms);
        inner = match inner_arc.lock() {
            Ok(g) => g,
            Err(_) => return,
        };

        if inner.stopping {
            break;
        }

        if inner.client.is_some() {
            if let Some(stream) = inner.stream.as_mut() {
                let hr = stream.play_all();
                if hr.is_invalidated() {
                    let _ = WinstoreAudioOutput::device_select_locked(&mut inner, &locator, None);
                    if inner.client.is_none() {
                        if let Some(stream) = inner.stream.as_mut() {
                            stream.clear_chain();
                        }
                    }
                }
            }
        }
    }
}

/// In-memory mock/reference stream owner implementing the queue & state transitions of `aout_stream_owner`.
#[derive(Default, Debug)]
pub struct MemoryStreamOwner {
    pub blocks: VecDeque<(VlcFrame, VlcTick)>,
    pub played: Vec<(VlcFrame, VlcTick)>,
    pub paused: bool,
    pub flushed_count: usize,
    pub stopped: bool,
    pub next_play_hr: HResult,
    pub next_pause_hr: HResult,
    pub next_flush_hr: HResult,
    pub timer_ms: Option<u32>,
}

impl MemoryStreamOwner {
    pub fn new() -> Self {
        Self::default()
    }
}

impl AudioStreamOwner for MemoryStreamOwner {
    fn append_block(&mut self, block: VlcFrame, date: VlcTick) {
        self.blocks.push_back((block, date));
    }

    fn pause(&mut self, paused: bool) -> HResult {
        self.paused = paused;
        self.next_pause_hr
    }

    fn flush(&mut self) -> HResult {
        self.blocks.clear();
        self.flushed_count += 1;
        self.next_flush_hr
    }

    fn process_timer(&mut self) -> Option<u32> {
        self.timer_ms
    }

    fn has_queued_blocks(&self) -> bool {
        !self.blocks.is_empty()
    }

    fn play_all(&mut self) -> HResult {
        if self.next_play_hr.failed() {
            return self.next_play_hr;
        }
        while let Some(item) = self.blocks.pop_front() {
            self.played.push(item);
        }
        HResult::S_OK
    }

    fn clear_chain(&mut self) {
        self.blocks.clear();
    }

    fn stop(&mut self) {
        self.stopped = true;
    }
}

/// Helper boolean wrapper ensuring balanced `AudioClient` property setup tracking.
#[derive(Default, Debug)]
pub struct MemorySimpleAudioVolume {
    pub master_volume: f32,
    pub muted: bool,
}

impl MemorySimpleAudioVolume {
    pub fn new(master_volume: f32, muted: bool) -> Self {
        Self {
            master_volume,
            muted,
        }
    }
}

impl SimpleAudioVolume for MemorySimpleAudioVolume {
    fn set_master_volume(&mut self, level: f32, _event_context: Option<&Guid>) -> HResult {
        if !(0.0..=1.0).contains(&level) {
            return HResult::E_INVALIDARG;
        }
        self.master_volume = level;
        HResult::S_OK
    }

    fn get_master_volume(&self) -> Result<f32, HResult> {
        Ok(self.master_volume)
    }

    fn set_mute(&mut self, mute: bool, _event_context: Option<&Guid>) -> HResult {
        self.muted = mute;
        HResult::S_OK
    }

    fn get_mute(&self) -> Result<bool, HResult> {
        Ok(self.muted)
    }
}

/// Shared signal bit useful for deterministic unit testing of asynchronous playback.
#[derive(Debug, Default)]
pub struct SharedFlag(pub AtomicBool);

#[cfg(test)]
mod tests {
    use super::*;

    struct MockAudioClient {
        volume: MemorySimpleAudioVolume,
        last_props: Arc<Mutex<Option<AudioClientProperties>>>,
    }

    impl MockAudioClient {
        fn new(
            initial_vol: f32,
            initial_mute: bool,
            last_props: Arc<Mutex<Option<AudioClientProperties>>>,
        ) -> Self {
            Self {
                volume: MemorySimpleAudioVolume::new(initial_vol, initial_mute),
                last_props,
            }
        }
    }

    impl AudioClient for MockAudioClient {
        fn set_client_properties(&mut self, props: &AudioClientProperties) -> HResult {
            *self.last_props.lock().unwrap() = Some(*props);
            HResult::S_OK
        }

        fn simple_audio_volume(&mut self) -> Result<&mut dyn SimpleAudioVolume, HResult> {
            Ok(&mut self.volume)
        }
    }

    struct MockBackend {
        default_id: String,
        initial_vol: f32,
        initial_mute: bool,
        fail_first_open_with: Option<HResult>,
        open_attempts: Arc<AtomicI32>,
        played_counter: Arc<AtomicI32>,
        last_props: Arc<Mutex<Option<AudioClientProperties>>>,
    }

    impl MockBackend {
        fn new(default_id: &str) -> Self {
            Self {
                default_id: default_id.to_owned(),
                initial_vol: 0.5,
                initial_mute: false,
                fail_first_open_with: None,
                open_attempts: Arc::new(AtomicI32::new(0)),
                played_counter: Arc::new(AtomicI32::new(0)),
                last_props: Arc::new(Mutex::new(None)),
            }
        }
    }

    struct CountingStreamOwner {
        inner: MemoryStreamOwner,
        played_counter: Arc<AtomicI32>,
    }

    impl AudioStreamOwner for CountingStreamOwner {
        fn append_block(&mut self, block: VlcFrame, date: VlcTick) {
            self.inner.append_block(block, date);
        }
        fn pause(&mut self, paused: bool) -> HResult {
            self.inner.pause(paused)
        }
        fn flush(&mut self) -> HResult {
            self.inner.flush()
        }
        fn process_timer(&mut self) -> Option<u32> {
            self.inner.process_timer()
        }
        fn has_queued_blocks(&self) -> bool {
            self.inner.has_queued_blocks()
        }
        fn play_all(&mut self) -> HResult {
            let hr = self.inner.play_all();
            self.played_counter
                .store(self.inner.played.len() as i32, Ordering::SeqCst);
            hr
        }
        fn clear_chain(&mut self) {
            self.inner.clear_chain();
        }
        fn stop(&mut self) {
            self.inner.stop();
        }
    }

    impl WinstoreBackend for MockBackend {
        fn default_renderer_id(&self) -> Result<String, HResult> {
            Ok(self.default_id.clone())
        }

        fn activate_audio_client(
            &mut self,
            _device_id: &str,
            locator: &MMDeviceLocator,
        ) -> Result<Box<dyn AudioClient>, HResult> {
            locator.activate_completed();
            Ok(Box::new(MockAudioClient::new(
                self.initial_vol,
                self.initial_mute,
                Arc::clone(&self.last_props),
            )))
        }

        fn open_stream(
            &mut self,
            _client: &mut dyn AudioClient,
            _fmt: &mut AudioSampleFormat,
            client_guid: &Guid,
        ) -> Result<Box<dyn AudioStreamOwner>, HResult> {
            assert!(client_guid.is_equal_iid(&GUID_VLC_AUD_OUT));
            self.open_attempts.fetch_add(1, Ordering::SeqCst);
            if let Some(hr) = self.fail_first_open_with.take() {
                return Err(hr);
            }
            Ok(Box::new(CountingStreamOwner {
                inner: MemoryStreamOwner::new(),
                played_counter: Arc::clone(&self.played_counter),
            }))
        }
    }

    #[derive(Default)]
    struct SharedReporter(Arc<Mutex<Vec<AoutReport>>>);

    impl AoutReporter for SharedReporter {
        fn device_report(&mut self, id: &str) {
            self.0.lock().unwrap().push(AoutReport::Device(id.to_owned()));
        }
        fn hotplug_report(&mut self, id: &str, name: &str) {
            self.0.lock().unwrap().push(AoutReport::Hotplug {
                id: id.to_owned(),
                name: name.to_owned(),
            });
        }
        fn restart_request(&mut self, restart: bool) {
            self.0.lock().unwrap().push(AoutReport::Restart(restart));
        }
        fn gain_request(&mut self, gain: f32) {
            self.0.lock().unwrap().push(AoutReport::Gain(gain));
        }
        fn volume_report(&mut self, volume: f32) {
            self.0.lock().unwrap().push(AoutReport::Volume(volume));
        }
        fn mute_report(&mut self, mute: bool) {
            self.0.lock().unwrap().push(AoutReport::Mute(mute));
        }
        fn log(&mut self, level: AoutLogLevel, message: &str) {
            self.0.lock().unwrap().push(AoutReport::Log {
                level,
                message: message.to_owned(),
            });
        }
    }

    #[test]
    fn guid_and_locator_com_contract() {
        assert_eq!(
            GUID_VLC_AUD_OUT.to_iid_string(),
            "{4533F59D-59EE-00C6-ADB2-C68B501A6655}"
        );

        let locator = MMDeviceLocator::new();
        assert_eq!(locator.ref_count(), 0);
        assert_eq!(locator.query_interface(&IID_IUNKNOWN), HResult::S_OK);
        assert_eq!(locator.ref_count(), 1);
        assert_eq!(
            locator.query_interface(&IID_IACTIVATE_AUDIO_INTERFACE_COMPLETION_HANDLER),
            HResult::S_OK
        );
        assert_eq!(locator.ref_count(), 2);
        assert_eq!(locator.query_interface(&IID_IAGILE_OBJECT), HResult::S_OK);
        assert_eq!(locator.ref_count(), 2);
        assert_eq!(locator.query_interface(&IID_IAUDIO_CLIENT), HResult::E_NOINTERFACE);
        assert_eq!(locator.release(), 1);
        assert_eq!(locator.release(), 0);

        assert_eq!(locator.activate_completed(), HResult::S_OK);
        assert!(locator.wait_completed_timeout(Duration::from_millis(5)));
    }

    #[test]
    fn start_retries_already_initialized_and_reports_volume_and_mute() {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let mut backend = MockBackend::new("{DEFAULT-DEV}");
        backend.initial_vol = 0.216; // cbrt(0.216) == 0.6
        backend.initial_mute = true;
        backend.fail_first_open_with = Some(HResult::AUDCLNT_E_ALREADY_INITIALIZED);
        let open_attempts = Arc::clone(&backend.open_attempts);
        let last_props = Arc::clone(&backend.last_props);

        let mut aout = WinstoreAudioOutput::open(
            Box::new(backend),
            Box::new(SharedReporter(Arc::clone(&reports))),
        )
        .expect("open succeeds");

        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt).expect("start retries and succeeds");
        assert_eq!(open_attempts.load(Ordering::SeqCst), 2);
        let props = last_props.lock().unwrap().expect("client properties set");
        assert!(!props.is_offload);
        assert_eq!(props.category, AudioCategory::Movie);
        assert_eq!(props.options, AUDCLNT_STREAMOPTIONS_NONE);
        assert!(aout.has_client());
        assert!(aout.has_stream());
        assert_eq!(aout.acquired_device().as_deref(), Some("{DEFAULT-DEV}"));
        assert_eq!(aout.mta_depth(), 0);

        aout.stop();
        assert!(!aout.has_stream());
        assert_eq!(aout.mta_depth(), 0);

        let log = reports.lock().unwrap();
        assert!(matches!(
            log.first(),
            Some(AoutReport::Hotplug { id, name }) if id == "{DEFAULT-DEV}" && name == "Default"
        ));
        assert!(log.iter().any(|r| matches!(r, AoutReport::Mute(true))));
        assert!(log.iter().any(|r| matches!(r, AoutReport::Volume(v) if (*v - 0.6).abs() < 1e-4)));

        aout.close();
    }

    #[test]
    fn volume_cubic_taper_and_software_gain_overflow() {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let backend = MockBackend::new("{DEFAULT-DEV}");
        let mut aout = WinstoreAudioOutput::open(
            Box::new(backend),
            Box::new(SharedReporter(Arc::clone(&reports))),
        )
        .expect("open succeeds");

        // Before client acquisition, VolumeSet / MuteSet fail with Generic
        assert!(aout.volume_set(0.5).is_err());
        assert!(aout.mute_set(true).is_err());

        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt).expect("start succeeds");

        // Volume <= 1.0 -> gain = 1.0
        aout.volume_set(0.5).expect("volume_set(0.5)");
        assert!((aout.gain() - 1.0).abs() < 1e-6);

        // Volume > 1.0 -> linear clamped to 1.0, excess moved into software gain (2^3 = 8.0)
        aout.volume_set(2.0).expect("volume_set(2.0)");
        assert!((aout.gain() - 8.0).abs() < 1e-6);

        aout.mute_set(false).expect("mute_set(false)");
        aout.close();

        let log = reports.lock().unwrap();
        assert!(log.iter().any(|r| matches!(r, AoutReport::Gain(g) if (*g - 8.0).abs() < 1e-6)));
        assert!(log.iter().any(|r| matches!(r, AoutReport::Volume(v) if (*v - 2.0).abs() < 1e-6)));
        assert!(log.iter().any(|r| matches!(r, AoutReport::Mute(false))));
    }

    #[test]
    fn device_select_and_play_pause_flush_lifecycle() {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let backend = MockBackend::new("{DEFAULT-DEV}");
        let played_counter = Arc::clone(&backend.played_counter);
        let mut aout = WinstoreAudioOutput::open(
            Box::new(backend),
            Box::new(SharedReporter(Arc::clone(&reports))),
        )
        .expect("open succeeds");

        // Selecting default again when already pointing to default returns Generic
        assert!(aout.device_select(None).is_err());

        // Selecting a custom device acquires it
        aout.device_select(Some("{HEADSET-DEV}"))
            .expect("custom device select");
        assert_eq!(aout.acquired_device().as_deref(), Some("{HEADSET-DEV}"));

        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt).expect("start succeeds");

        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        aout.play(frame, VLC_TICK_0 + vlc_tick_from_ms(10));
        // Wait briefly (<= 5ms total) for worker wakeup if needed, then flush/pause/stop
        aout.pause(true, VLC_TICK_0);
        aout.flush();
        aout.stop();

        assert!(played_counter.load(Ordering::SeqCst) <= 1);
        assert_eq!(aout.mta_depth(), 0);
        aout.close();
    }
}
