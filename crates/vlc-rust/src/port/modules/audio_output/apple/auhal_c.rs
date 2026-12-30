//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/auhal.c`.
//!
//! AUHAL and CoreAudio audio output plugin for macOS.
//!
//! Upstream provenance:
//! - Source file: `modules/audio_output/apple/auhal.c`
//! - Copyright (C) 2005 - 2026 VLC authors and VideoLAN
//! - Authors: Derk-Jan Hartman, Felix Paul Kühne, David Fuhrmann
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::collections::{HashMap, HashSet};
use std::sync::{Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

// -----------------------------------------------------------------------------
// Module descriptor & configuration constants
// -----------------------------------------------------------------------------

pub const AUHAL_SHORTNAME: &str = "auhal";
pub const AUHAL_DESCRIPTION: &str = "HAL AudioUnit output";
pub const AUHAL_CAPABILITY: &str = "audio output";
pub const AUHAL_PRIORITY: i32 = 101;

pub const CFG_AUHAL_VOLUME: &str = "auhal-volume";
pub const CFG_AUHAL_AUDIO_DEVICE: &str = "auhal-audio-device";
pub const CFG_AUHAL_WARNED_DEVICES: &str = "auhal-warned-devices";
pub const CFG_VOLUME_SAVE: &str = "volume-save";
pub const CFG_MUTE: &str = "mute";

pub const AOUT_VOLUME_DEFAULT: i64 = 256;
pub const AOUT_VOLUME_MAX: i64 = 512;

/// Bitflag OR'd onto an `AudioDeviceId` to select encoded S/PDIF output.
pub const AOUT_VAR_SPDIF_FLAG: u32 = 0x00f0_0000;

/// S/PDIF frame size in bytes and A/52 samples per frame (from `vlc_aout.h`).
pub const AOUT_SPDIF_SIZE: u32 = 6144;
pub const A52_FRAME_NB: u32 = 1536;

/// Maximum number of warned device IDs retained in `auhal-warned-devices`.
pub const MAX_WARNED_DEVICES: usize = 10;

/// Maximum retry iterations and per-wait timeout when switching stream physical format.
pub const STREAM_FORMAT_CHANGE_MAX_RETRIES: usize = 9;
pub const STREAM_FORMAT_CHANGE_TIMEOUT_MS: u64 = 500;

// -----------------------------------------------------------------------------
// VLC codec FourCCs & audio format helpers
// -----------------------------------------------------------------------------

pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdl");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"trhd");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// `audio_channel_type_t` mirror.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// `audio_sample_format_t` mirror.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u16,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 44_100,
            physical_channels: 0b11,
            channels: 2,
            bytes_per_frame: 8,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

/// Equivalent to VLC's `aout_FormatNbChannels`.
pub fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u16 {
    if fmt.channels != 0 {
        fmt.channels
    } else {
        fmt.physical_channels.count_ones() as u16
    }
}

/// Equivalent to VLC's `AOUT_FMT_SPDIF`.
pub fn aout_fmt_spdif(fmt: &AudioSampleFormat) -> bool {
    matches!(
        fmt.format,
        VLC_CODEC_SPDIFL | VLC_CODEC_SPDIFB | VLC_CODEC_A52 | VLC_CODEC_DTS
    )
}

/// Equivalent to VLC's `AOUT_FMT_HDMI`.
pub fn aout_fmt_hdmi(fmt: &AudioSampleFormat) -> bool {
    matches!(
        fmt.format,
        VLC_CODEC_EAC3 | VLC_CODEC_TRUEHD | VLC_CODEC_MLP | VLC_CODEC_DTSHD
    )
}

/// Equivalent to VLC's `aout_FormatPrepare`.
pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    if fmt.channels == 0 {
        fmt.channels = fmt.physical_channels.count_ones() as u16;
    }
    if fmt.bytes_per_frame == 0 {
        fmt.bytes_per_frame = u32::from(fmt.channels).saturating_mul(4);
    }
    if fmt.frame_length == 0 {
        fmt.frame_length = 1;
    }
}

/// Equivalent to VLC's `vlc_tick_from_samples(samples, samp_rate)`.
pub fn vlc_tick_from_samples(samples: u64, sample_rate: u32) -> VlcTick {
    if sample_rate == 0 {
        return 0;
    }
    let ticks = (u128::from(samples) * (CLOCK_FREQ as u128)) / u128::from(sample_rate);
    ticks.min(i64::MAX as u128) as VlcTick
}

// -----------------------------------------------------------------------------
// CoreAudio / IOKit constants and property types
// -----------------------------------------------------------------------------

pub type AudioObjectId = u32;
pub type AudioDeviceId = AudioObjectId;
pub type AudioStreamId = AudioObjectId;
pub type AudioFormatId = u32;
pub type AudioDeviceIoProcId = u64;
pub type AudioUnitHandle = u64;
pub type OsStatus = i32;

pub const NO_ERR: OsStatus = 0;

pub const fn fourcc_be(b: [u8; 4]) -> u32 {
    u32::from_be_bytes(b)
}

pub const K_AUDIO_OBJECT_SYSTEM_OBJECT: AudioObjectId = 1;

pub const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = fourcc_be(*b"glob");
pub const K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT: u32 = fourcc_be(*b"outp");
pub const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER: u32 = 0;

pub const K_AUDIO_HARDWARE_PROPERTY_DEVICES: u32 = fourcc_be(*b"dev#");
pub const K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE: u32 = fourcc_be(*b"dOut");
pub const K_AUDIO_HARDWARE_PROPERTY_RUN_LOOP: u32 = fourcc_be(*b"rnlp");

pub const K_AUDIO_OBJECT_PROPERTY_NAME: u32 = fourcc_be(*b"lnam");
pub const K_AUDIO_DEVICE_PROPERTY_STREAMS: u32 = fourcc_be(*b"stm#");
pub const K_AUDIO_DEVICE_PROPERTY_DATA_SOURCE: u32 = fourcc_be(*b"ssrc");
pub const K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE: u32 = fourcc_be(*b"livn");
pub const K_AUDIO_DEVICE_PROPERTY_HOG_MODE: u32 = fourcc_be(*b"oink");
pub const K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING: u32 = fourcc_be(*b"mix?");
pub const K_AUDIO_DEVICE_PROPERTY_LATENCY: u32 = fourcc_be(*b"ltnc");
pub const K_AUDIO_DEVICE_PROPERTY_SAFETY_OFFSET: u32 = fourcc_be(*b"saft");
pub const K_AUDIO_DEVICE_PROPERTY_PREFERRED_CHANNEL_LAYOUT: u32 = fourcc_be(*b"srnd");

pub const K_AUDIO_STREAM_PROPERTY_AVAILABLE_PHYSICAL_FORMATS: u32 = fourcc_be(*b"pftA");
pub const K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT: u32 = fourcc_be(*b"pft ");
pub const K_AUDIO_STREAM_PROPERTY_LATENCY: u32 = fourcc_be(*b"ltnc");

pub const K_AUDIO_UNIT_SUB_TYPE_HAL_OUTPUT: u32 = fourcc_be(*b"ahal");
pub const K_HAL_OUTPUT_PARAM_VOLUME: u32 = 14;
pub const K_AUDIO_UNIT_SCOPE_GLOBAL: u32 = 0;
pub const K_AUDIO_UNIT_SCOPE_OUTPUT: u32 = 2;
pub const K_AUDIO_OUTPUT_UNIT_PROPERTY_CURRENT_DEVICE: u32 = 2000;

pub const K_IO_AUDIO_OUTPUT_PORT_SUB_TYPE_HEADPHONES: u32 = fourcc_be(*b"hdpn");
pub const K_IO_AUDIO_OUTPUT_PORT_SUB_TYPE_INTERNAL_SPEAKER: u32 = fourcc_be(*b"ispk");

pub const K_AUDIO_TIME_STAMP_HOST_TIME_VALID: u32 = 1 << 1;
pub const K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN: u32 = 1 << 1;

// Digital CoreAudio FormatIDs
pub const K_AUDIO_FORMAT_IAC3_UPPER: AudioFormatId = fourcc_be(*b"IAC3");
pub const K_AUDIO_FORMAT_IAC3_LOWER: AudioFormatId = fourcc_be(*b"iac3");
pub const K_AUDIO_FORMAT_60958_AC3: AudioFormatId = fourcc_be(*b"cac3");
pub const K_AUDIO_FORMAT_AC3: AudioFormatId = fourcc_be(*b"ac-3");
pub const K_AUDIO_FORMAT_ENHANCED_AC3: AudioFormatId = fourcc_be(*b"ec-3");
pub const K_AUDIO_FORMAT_LINEAR_PCM: AudioFormatId = fourcc_be(*b"lpcm");

/// `AudioObjectPropertyAddress` mirror.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioObjectPropertyAddress {
    pub selector: u32,
    pub scope: u32,
    pub element: u32,
}

impl AudioObjectPropertyAddress {
    pub const fn new(selector: u32, scope: u32, element: u32) -> Self {
        Self {
            selector,
            scope,
            element,
        }
    }

    pub const fn global_elem(selector: u32, scope: u32) -> Self {
        Self {
            selector,
            scope,
            element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER,
        }
    }
}

/// `AudioStreamBasicDescription` mirror.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioStreamBasicDescription {
    pub sample_rate: f64,
    pub format_id: AudioFormatId,
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub bytes_per_frame: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

/// `AudioStreamRangedDescription` mirror.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioStreamRangedDescription {
    pub format: AudioStreamBasicDescription,
    pub sample_rate_min: f64,
    pub sample_rate_max: f64,
}

/// `AudioChannelLayout` mirror.
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioChannelLayout {
    pub channel_layout_tag: u32,
    pub channel_bitmap: u32,
    pub channel_labels: Vec<u32>,
}

/// `AudioTimeStamp` mirror (subset needed by `RenderCallbackSPDIF`).
#[derive(Debug, Copy, Clone, Default)]
pub struct AudioTimeStamp {
    pub sample_time: f64,
    pub host_time: u64,
    pub flags: u32,
}

/// `AudioBuffer` mirror.
#[derive(Debug, Clone, Default)]
pub struct AudioBuffer {
    pub number_channels: u32,
    pub data: Vec<u8>,
}

/// `AudioBufferList` mirror.
#[derive(Debug, Clone, Default)]
pub struct AudioBufferList {
    pub buffers: Vec<AudioBuffer>,
}

/// Sink metadata exposed on `audio_output_t.current_sink_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SinkInfo {
    pub headphones: bool,
}

/// Typed CoreAudio property value returned/accepted by `AuhalBackend`.
#[derive(Debug, Clone, PartialEq)]
pub enum CoreAudioPropertyValue {
    DeviceIds(Vec<AudioDeviceId>),
    StreamIds(Vec<AudioStreamId>),
    ObjectId(AudioObjectId),
    String(String),
    U32(u32),
    I32(i32),
    StreamFormat(AudioStreamBasicDescription),
    StreamRangedFormats(Vec<AudioStreamRangedDescription>),
    ChannelLayout(AudioChannelLayout),
    RunLoopNull,
}

/// CoreAudio property listener kinds registered by `auhal.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PropertyListenerKind {
    Devices,
    DefaultDeviceChanged,
    DeviceAlive,
    StreamsChanged,
    StreamPhysicalFormat,
}

// -----------------------------------------------------------------------------
// Backend abstraction trait (CoreAudio HAL + AudioUnit + VLC aout host)
// -----------------------------------------------------------------------------

/// Abstracts CoreAudio HAL, AudioUnit, coreaudio_common (`ca_*`/`au_*`),
/// and VLC `aout_*` / `var_*` / `config_*` callbacks in safe pure Rust.
pub trait AuhalBackend {
    fn current_pid(&self) -> i32;

    // --- CoreAudio Object Property API ---
    fn has_property(&self, id: AudioObjectId, addr: AudioObjectPropertyAddress) -> bool;
    fn is_property_settable(
        &self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
    ) -> VlcResult<bool>;
    fn get_property(
        &self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
    ) -> VlcResult<CoreAudioPropertyValue>;
    fn set_property(
        &mut self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
        value: CoreAudioPropertyValue,
    ) -> VlcResult<()>;
    fn update_listener(
        &mut self,
        add: bool,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
        kind: PropertyListenerKind,
    ) -> VlcResult<()>;

    // --- AudioUnit & IOProc API ---
    fn au_new_output_instance(&mut self, sub_type: u32) -> VlcResult<AudioUnitHandle>;
    fn au_set_current_device(
        &mut self,
        unit: AudioUnitHandle,
        dev_id: AudioDeviceId,
    ) -> VlcResult<()>;
    fn au_preferred_channel_layout(
        &self,
        unit: AudioUnitHandle,
    ) -> VlcResult<Option<AudioChannelLayout>>;
    fn au_initialize(
        &mut self,
        unit: AudioUnitHandle,
        fmt: &mut AudioSampleFormat,
        layout: Option<&AudioChannelLayout>,
        latency_us: VlcTick,
    ) -> VlcResult<bool>;
    fn au_uninitialize(&mut self, unit: AudioUnitHandle);
    fn au_output_unit_start(&mut self, unit: AudioUnitHandle) -> VlcResult<()>;
    fn au_output_unit_stop(&mut self, unit: AudioUnitHandle) -> VlcResult<()>;
    fn au_component_dispose(&mut self, unit: AudioUnitHandle);
    fn au_set_volume(&mut self, unit: AudioUnitHandle, gain_cubed: f32) -> VlcResult<()>;

    fn device_create_ioproc(&mut self, dev_id: AudioDeviceId) -> VlcResult<AudioDeviceIoProcId>;
    fn device_destroy_ioproc(
        &mut self,
        dev_id: AudioDeviceId,
        proc_id: AudioDeviceIoProcId,
    ) -> VlcResult<()>;
    fn device_start(&mut self, dev_id: AudioDeviceId, proc_id: AudioDeviceIoProcId) -> VlcResult<()>;
    fn device_stop(&mut self, dev_id: AudioDeviceId, proc_id: AudioDeviceIoProcId) -> VlcResult<()>;

    // --- coreaudio_common (`ca_*`) API ---
    fn ca_open(&mut self) -> VlcResult<()>;
    fn ca_initialize(&mut self, fmt: &AudioSampleFormat, latency_us: VlcTick) -> VlcResult<()>;
    fn ca_uninitialize(&mut self);
    fn ca_render(&mut self, host_time: u64, output: &mut [u8]) -> Option<bool>;
    fn ca_mute_set(&mut self, mute: bool);
    fn ca_drain(&mut self);
    fn ca_abort_drain(&mut self);
    fn ca_reset_device_lost(&mut self);

    // --- VLC aout / var / config / dialog API ---
    fn hotplug_report(&mut self, device_id: &str, name: Option<&str>);
    fn device_report(&mut self, device_id: Option<&str>);
    fn volume_report(&mut self, volume: f32);
    fn mute_report(&mut self, mute: bool);
    fn restart_request(&mut self, flush: bool);
    fn dialog_display_error(&mut self, title: &str, text: &str);

    fn var_inherit_bool(&self, name: &str) -> bool;
    fn var_inherit_integer(&self, name: &str) -> i64;
    fn var_inherit_string(&self, name: &str) -> Option<String>;
    fn var_create_get_non_empty_string(&self, name: &str) -> Option<String>;
    fn var_set_string(&mut self, name: &str, value: &str);
    fn config_put_int(&mut self, name: &str, value: i64);
    fn config_put_psz(&mut self, name: &str, value: &str);
    fn current_device_get(&self) -> Option<String>;

    /// Optional hook invoked during `audio_stream_change_format` loop iterations
    /// so deterministic tests can simulate asynchronous format transition completion.
    fn poll_async_format_transition(&mut self, _stream_id: AudioStreamId, _attempt: usize) {}
}

// -----------------------------------------------------------------------------
// Format / stream helper functions (ported directly from `auhal.c`)
// -----------------------------------------------------------------------------

/// Checks whether a CoreAudio `AudioFormatID` represents a compressed/digital bitstream.
pub const fn is_audio_format_digital(id: AudioFormatId) -> bool {
    matches!(
        id,
        K_AUDIO_FORMAT_IAC3_UPPER
            | K_AUDIO_FORMAT_IAC3_LOWER
            | K_AUDIO_FORMAT_60958_AC3
            | K_AUDIO_FORMAT_AC3
            | K_AUDIO_FORMAT_ENHANCED_AC3
    )
}

/// Checks if a single CoreAudio stream supports any digital bitstream format.
pub fn audio_stream_supports_digital(
    backend: &dyn AuhalBackend,
    stream_id: AudioStreamId,
) -> bool {
    let addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_STREAM_PROPERTY_AVAILABLE_PHYSICAL_FORMATS,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
    );
    let Ok(CoreAudioPropertyValue::StreamRangedFormats(formats)) =
        backend.get_property(stream_id, addr)
    else {
        return false;
    };

    formats
        .iter()
        .any(|desc| is_audio_format_digital(desc.format.format_id))
}

/// Checks if any output stream on `dev_id` supports digital bitstreams.
pub fn audio_device_supports_digital(backend: &dyn AuhalBackend, dev_id: AudioDeviceId) -> bool {
    let addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_DEVICE_PROPERTY_STREAMS,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
    );
    let Ok(CoreAudioPropertyValue::StreamIds(streams)) = backend.get_property(dev_id, addr) else {
        return false;
    };

    streams
        .into_iter()
        .any(|sid| audio_stream_supports_digital(backend, sid))
}

/// Checks whether the given device (or current default output device) is a headphone.
///
/// Mirrors `AudioDeviceIsAHeadphone` in `auhal.c`: queries default output device
/// and checks `kAudioDevicePropertyDataSource == 'hdpn'`.
pub fn audio_device_is_a_headphone(backend: &dyn AuhalBackend, mut dev_id: AudioDeviceId) -> bool {
    let default_addr = AudioObjectPropertyAddress::new(
        K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER,
    );
    if let Ok(CoreAudioPropertyValue::ObjectId(default_id)) =
        backend.get_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, default_addr)
    {
        dev_id = default_id;
    }

    let source_addr = AudioObjectPropertyAddress::new(
        K_AUDIO_DEVICE_PROPERTY_DATA_SOURCE,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        K_AUDIO_OBJECT_PROPERTY_ELEMENT_MASTER,
    );
    match backend.get_property(dev_id, source_addr) {
        Ok(CoreAudioPropertyValue::U32(data)) => data == K_IO_AUDIO_OUTPUT_PORT_SUB_TYPE_HEADPHONES,
        _ => false,
    }
}

/// Checks if the audio device has at least one output stream.
pub fn audio_device_has_output(backend: &dyn AuhalBackend, dev_id: AudioDeviceId) -> bool {
    let addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_DEVICE_PROPERTY_STREAMS,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
    );
    match backend.get_property(dev_id, addr) {
        Ok(CoreAudioPropertyValue::StreamIds(streams)) => !streams.is_empty(),
        _ => false,
    }
}

/// Reports a device hotplug event using the decimal string ID expected by VLC.
pub fn report_device(backend: &mut dyn AuhalBackend, id: u32, name: Option<&str>) {
    let device_id = id.to_string();
    backend.hotplug_report(&device_id, name);
}

/// Registers or unregisters `StreamsChangedListener` on every output stream of `dev_id`.
pub fn manage_audio_streams_callback(
    backend: &mut dyn AuhalBackend,
    dev_id: AudioDeviceId,
    register: bool,
) -> VlcResult<()> {
    let streams_addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_DEVICE_PROPERTY_STREAMS,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
    );
    let CoreAudioPropertyValue::StreamIds(streams) =
        backend.get_property(dev_id, streams_addr)?
    else {
        return Err(VlcError::Generic("expected StreamIds".into()));
    };

    let listener_addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_STREAM_PROPERTY_AVAILABLE_PHYSICAL_FORMATS,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
    );
    for stream_id in streams {
        let _ = backend.update_listener(
            register,
            stream_id,
            listener_addr,
            PropertyListenerKind::StreamsChanged,
        );
    }
    Ok(())
}

/// Synchronization waiter used by `audio_stream_change_format` and `stream_listener`.
#[derive(Debug, Default)]
pub struct StreamFormatWaiter {
    state: Mutex<bool>,
    cond: Condvar,
}

impl StreamFormatWaiter {
    pub fn new() -> Self {
        Self::default()
    }

    /// Signals completion when `kAudioStreamPropertyPhysicalFormat` changes.
    pub fn notify(&self) {
        if let Ok(mut signaled) = self.state.lock() {
            *signaled = true;
            self.cond.notify_all();
        }
    }

    /// Waits up to `timeout` for a format change notification; returns `true` on timeout.
    pub fn wait_timeout(&self, timeout: Duration) -> bool {
        let Ok(mut signaled) = self.state.lock() else {
            return true;
        };
        if *signaled {
            *signaled = false;
            return false;
        }
        let Ok((mut guard, wait_res)) = self.cond.wait_timeout(signaled, timeout) else {
            return true;
        };
        *guard = false;
        wait_res.timed_out()
    }
}

/// Mirrors `StreamListener` callback notification.
pub fn stream_listener(
    waiter: &StreamFormatWaiter,
    addresses: &[AudioObjectPropertyAddress],
) -> OsStatus {
    for addr in addresses {
        if addr.selector == K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT {
            waiter.notify();
            break;
        }
    }
    NO_ERR
}

/// Switches `stream_id`'s physical format to `change_format`, waiting up to 9 retries
/// for CoreAudio's asynchronous physical format transition to settle.
pub fn audio_stream_change_format(
    backend: &mut dyn AuhalBackend,
    stream_id: AudioStreamId,
    change_format: AudioStreamBasicDescription,
    wait_timeout: Duration,
) -> bool {
    let phys_addr = AudioObjectPropertyAddress::global_elem(
        K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT,
        K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
    );

    if backend
        .update_listener(
            true,
            stream_id,
            phys_addr,
            PropertyListenerKind::StreamPhysicalFormat,
        )
        .is_err()
    {
        return false;
    }

    let mut ret_value = false;
    if backend
        .set_property(
            stream_id,
            phys_addr,
            CoreAudioPropertyValue::StreamFormat(change_format),
        )
        .is_ok()
    {
        let waiter = StreamFormatWaiter::new();
        for attempt in 0..STREAM_FORMAT_CHANGE_MAX_RETRIES {
            if attempt > 0 {
                backend.poll_async_format_transition(stream_id, attempt);
                if !wait_timeout.is_zero() {
                    let _timed_out = waiter.wait_timeout(wait_timeout);
                }
            }

            let Ok(CoreAudioPropertyValue::StreamFormat(actual)) =
                backend.get_property(stream_id, phys_addr)
            else {
                continue;
            };

            if actual.sample_rate == change_format.sample_rate
                && actual.format_id == change_format.format_id
                && actual.frames_per_packet == change_format.frames_per_packet
            {
                ret_value = true;
                break;
            }
        }
    }

    if backend
        .update_listener(
            false,
            stream_id,
            phys_addr,
            PropertyListenerKind::StreamPhysicalFormat,
        )
        .is_err()
    {
        ret_value = false;
    }

    ret_value
}

/// Computes the updated `auhal-warned-devices` list and whether a warning should be emitted.
///
/// Pure function capturing the exact semicolon-delimited parsing and 10-entry cap
/// from `WarnConfiguration` in `auhal.c`.
pub fn update_warned_devices_list(
    existing: Option<&str>,
    selected_dev: AudioObjectId,
) -> Option<String> {
    let mut dev_is_warned = false;
    let mut dev_count = 0usize;

    if let Some(list) = existing {
        for token in list.split(';').filter(|s| !s.is_empty()) {
            dev_count += 1;
            if let Ok(dev_id) = token.trim().parse::<i64>() {
                if dev_id >= 0 && (dev_id as u32) == selected_dev {
                    dev_is_warned = true;
                    break;
                }
            }
        }
    }

    if dev_is_warned {
        return None;
    }

    let trimmed = match existing {
        Some(list) if !list.is_empty() => {
            if dev_count >= MAX_WARNED_DEVICES {
                match list.rfind(';') {
                    Some(idx) => &list[..idx],
                    None => list,
                }
            } else {
                list
            }
        }
        _ => "",
    };

    if trimmed.is_empty() {
        Some(format!("{selected_dev}"))
    } else {
        Some(format!("{selected_dev};{trimmed}"))
    }
}

/// Selects the best digital `AudioStreamBasicDescription` from `formats` matching
/// `requested_rate` -> `revert_rate` -> highest available digital sample rate.
pub fn select_best_digital_format(
    formats: &[AudioStreamRangedDescription],
    requested_rate: u32,
    revert_rate: f64,
) -> Option<AudioStreamBasicDescription> {
    let mut requested_idx: Option<usize> = None;
    let mut current_idx: Option<usize> = None;
    let mut backup_idx: Option<usize> = None;

    for (j, desc) in formats.iter().enumerate() {
        if !is_audio_format_digital(desc.format.format_id) {
            continue;
        }
        if desc.format.sample_rate == f64::from(requested_rate) {
            requested_idx = Some(j);
            break;
        } else if desc.format.sample_rate == revert_rate {
            current_idx = Some(j);
        } else if backup_idx.is_none_or(|idx| desc.format.sample_rate > formats[idx].format.sample_rate)
        {
            backup_idx = Some(j);
        }
    }

    requested_idx
        .or(current_idx)
        .or(backup_idx)
        .map(|idx| formats[idx].format)
}

// -----------------------------------------------------------------------------
// AuhalSys & AuhalOutput (mirroring `aout_sys_t` and `audio_output_t` lifecycle)
// -----------------------------------------------------------------------------

/// Private audio output descriptor (`aout_sys_t` in `auhal.c`).
#[derive(Debug, Clone)]
pub struct AuhalSys {
    pub selected_dev: AudioObjectId,
    pub new_selected_dev: AudioObjectId,
    pub selected_dev_is_default: bool,

    pub proc_id: Option<AudioDeviceIoProcId>,
    pub digital: bool,
    pub au_unit: Option<AudioUnitHandle>,

    pub hog_pid: i32,
    pub stream_id: AudioStreamId,
    pub stream_index: Option<usize>,
    pub sfmt_revert: AudioStreamBasicDescription,
    pub revert: bool,
    pub changed_mixing: bool,

    pub device_list: Vec<u32>,
    pub volume: f32,
    pub ignore_streams_changed_callback: bool,
}

impl Default for AuhalSys {
    fn default() -> Self {
        Self {
            selected_dev: 0,
            new_selected_dev: 0,
            selected_dev_is_default: false,
            proc_id: None,
            digital: false,
            au_unit: None,
            hog_pid: -1,
            stream_id: 0,
            stream_index: None,
            sfmt_revert: AudioStreamBasicDescription::default(),
            revert: false,
            changed_mixing: false,
            device_list: Vec::new(),
            volume: 1.0,
            ignore_streams_changed_callback: false,
        }
    }
}

/// Complete AUHAL output plugin state (`audio_output_t` + `aout_sys_t`).
#[derive(Debug, Clone)]
pub struct AuhalOutput {
    pub sys: AuhalSys,
    pub current_sink_info: SinkInfo,
    /// Mirrors `device_list_lock` from `aout_sys_t`.
    device_list_guard_count: usize,
    /// Configurable wait timeout for `audio_stream_change_format`.
    pub format_change_wait_timeout: Duration,
}

impl AuhalOutput {
    /// Opens and initializes the AUHAL output module (`Open` in `auhal.c`).
    pub fn open(backend: &mut dyn AuhalBackend) -> VlcResult<Self> {
        backend.ca_open()?;

        let mut out = Self {
            sys: AuhalSys::default(),
            current_sink_info: SinkInfo::default(),
            device_list_guard_count: 0,
            format_change_wait_timeout: Duration::from_millis(STREAM_FORMAT_CHANGE_TIMEOUT_MS),
        };

        // Force own run loop for callbacks.
        let run_loop_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_RUN_LOOP,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.set_property(
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            run_loop_addr,
            CoreAudioPropertyValue::RunLoopNull,
        );

        let devices_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEVICES,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            true,
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            devices_addr,
            PropertyListenerKind::Devices,
        );

        let default_dev_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            true,
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            default_dev_addr,
            PropertyListenerKind::DefaultDeviceChanged,
        );

        if let Some(stored) = backend.var_inherit_string(CFG_AUHAL_AUDIO_DEVICE) {
            let dev_id_int = stored.trim().parse::<i64>().unwrap_or(0);
            let mut dev_id = if dev_id_int < 0 { 0 } else { dev_id_int as u32 };
            out.rebuild_device_list(backend, Some(&mut dev_id));
            out.sys.new_selected_dev = dev_id;
        } else {
            out.rebuild_device_list(backend, None);
            out.sys.new_selected_dev = 0;
        }

        let dev_str = out.sys.new_selected_dev.to_string();
        backend.device_report(Some(&dev_str));

        out.sys.volume =
            backend.var_inherit_integer(CFG_AUHAL_VOLUME) as f32 / AOUT_VOLUME_DEFAULT as f32;
        backend.volume_report(out.sys.volume);
        let mute = backend.var_inherit_bool(CFG_MUTE);
        let _ = out.mute_set(backend, mute);

        Ok(out)
    }

    /// Returns the number of completed device list rebuilds.
    pub fn device_list_rebuilds(&self) -> usize {
        self.device_list_guard_count
    }

    /// Closes the AUHAL output module (`Close` in `auhal.c`).
    pub fn close(mut self, backend: &mut dyn AuhalBackend) {
        let devices_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEVICES,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            false,
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            devices_addr,
            PropertyListenerKind::Devices,
        );

        let default_dev_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            false,
            K_AUDIO_OBJECT_SYSTEM_OBJECT,
            default_dev_addr,
            PropertyListenerKind::DefaultDeviceChanged,
        );

        let device_list_cpy = self.sys.device_list.clone();
        for device_id in device_list_cpy {
            if (device_id & AOUT_VAR_SPDIF_FLAG) == 0 {
                let _ = manage_audio_streams_callback(backend, device_id, false);
            }
        }
        self.sys.device_list.clear();

        if let Some(dev) = backend.current_device_get() {
            backend.config_put_psz(CFG_AUHAL_AUDIO_DEVICE, &dev);
        }
    }

    /// Rebuilds the cached output device list (`RebuildDeviceList` in `auhal.c`).
    pub fn rebuild_device_list(
        &mut self,
        backend: &mut dyn AuhalBackend,
        mut id_exists: Option<&mut u32>,
    ) {
        report_device(backend, 0, Some("System Sound Output Device"));

        let devices_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEVICES,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let Ok(CoreAudioPropertyValue::DeviceIds(devices)) =
            backend.get_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, devices_addr)
        else {
            return;
        };
        if devices.is_empty() {
            return;
        }

        let target_id = id_exists.as_deref().copied().unwrap_or(0);
        if let Some(slot) = id_exists.as_deref_mut() {
            *slot = 0;
        }

        let mut current_list = Vec::new();
        for dev_id in devices {
            let name_addr = AudioObjectPropertyAddress::global_elem(
                K_AUDIO_OBJECT_PROPERTY_NAME,
                K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            );
            let Ok(CoreAudioPropertyValue::String(name)) = backend.get_property(dev_id, name_addr)
            else {
                continue;
            };

            if !audio_device_has_output(backend, dev_id) {
                continue;
            }

            if dev_id == target_id {
                if let Some(slot) = id_exists.as_deref_mut() {
                    *slot = dev_id;
                }
            }

            report_device(backend, dev_id, Some(&name));
            current_list.push(dev_id);

            let _ = manage_audio_streams_callback(backend, dev_id, true);

            if audio_device_supports_digital(backend, dev_id) {
                let encoded_name = format!("{name} (Encoded Output)");
                let spdif_id = dev_id | AOUT_VAR_SPDIF_FLAG;
                report_device(backend, spdif_id, Some(&encoded_name));
                current_list.push(spdif_id);

                if spdif_id == target_id {
                    if let Some(slot) = id_exists.as_deref_mut() {
                        *slot = spdif_id;
                    }
                }
            }
        }

        self.device_list_guard_count += 1;
        for &old_id in &self.sys.device_list {
            if !current_list.contains(&old_id) {
                report_device(backend, old_id, None);
            }
        }
        self.sys.device_list = current_list;
    }

    /// `DeviceAliveListener` handler.
    pub fn on_device_alive_changed(&mut self, backend: &mut dyn AuhalBackend) -> OsStatus {
        backend.ca_abort_drain();
        backend.restart_request(false);
        NO_ERR
    }

    /// `DefaultDeviceChangedListener` handler.
    pub fn on_default_device_changed(&mut self, backend: &mut dyn AuhalBackend) -> OsStatus {
        if !self.sys.selected_dev_is_default {
            return NO_ERR;
        }

        let default_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        let Ok(CoreAudioPropertyValue::ObjectId(default_device_id)) =
            backend.get_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, default_addr)
        else {
            return -1;
        };

        if self.sys.digital {
            return NO_ERR;
        }

        if default_device_id != self.sys.selected_dev {
            backend.restart_request(true);
        }
        NO_ERR
    }

    /// `StreamsChangedListener` handler.
    pub fn on_streams_changed(
        &mut self,
        backend: &mut dyn AuhalBackend,
        stream_object_id: AudioObjectId,
    ) -> OsStatus {
        if self.sys.ignore_streams_changed_callback {
            return NO_ERR;
        }

        self.rebuild_device_list(backend, None);

        if self.sys.selected_dev == 0 {
            return NO_ERR;
        }

        let streams_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_STREAMS,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        let Ok(CoreAudioPropertyValue::StreamIds(streams)) =
            backend.get_property(self.sys.selected_dev, streams_addr)
        else {
            return -1;
        };

        if streams.contains(&stream_object_id) {
            backend.restart_request(true);
        }
        NO_ERR
    }

    /// `DevicesListener` handler.
    pub fn on_devices_changed(&mut self, backend: &mut dyn AuhalBackend) -> OsStatus {
        self.rebuild_device_list(backend, None);

        if !self.sys.device_list.contains(&self.sys.selected_dev) {
            backend.ca_abort_drain();
            backend.restart_request(true);
        }
        NO_ERR
    }

    /// `SwitchAudioDevice` (`device_select` callback).
    pub fn switch_audio_device(
        &mut self,
        backend: &mut dyn AuhalBackend,
        name: Option<&str>,
    ) -> VlcResult<()> {
        self.sys.new_selected_dev = match name {
            Some(s) => s.trim().parse::<i64>().unwrap_or(0).max(0) as u32,
            None => 0,
        };
        backend.device_report(name);
        backend.restart_request(true);
        Ok(())
    }

    /// `VolumeSet` (`volume_set` callback). Applies cubic perceptual curve `volume^3`.
    pub fn volume_set(&mut self, backend: &mut dyn AuhalBackend, volume: f32) -> VlcResult<()> {
        if self.sys.digital {
            return Err(VlcError::Generic("cannot set volume in digital mode".into()));
        }

        self.sys.volume = volume;
        backend.volume_report(volume);

        let unit = self
            .sys
            .au_unit
            .ok_or_else(|| VlcError::Generic("AudioUnit not initialized".into()))?;
        let gain_cubed = volume * volume * volume;
        let res = backend.au_set_volume(unit, gain_cubed);

        if backend.var_inherit_bool(CFG_VOLUME_SAVE) {
            let scaled = (volume * AOUT_VOLUME_DEFAULT as f32).round() as i64;
            backend.config_put_int(CFG_AUHAL_VOLUME, scaled);
        }

        res
    }

    /// `MuteSet` (`mute_set` callback).
    pub fn mute_set(&mut self, backend: &mut dyn AuhalBackend, mute: bool) -> VlcResult<()> {
        backend.ca_mute_set(mute);
        backend.mute_report(mute);
        Ok(())
    }

    /// `RenderCallbackSPDIF` callback.
    pub fn render_callback_spdif(
        &self,
        backend: &mut dyn AuhalBackend,
        out_output_data: &mut AudioBufferList,
        in_output_time: &AudioTimeStamp,
    ) -> OsStatus {
        let Some(idx) = self.sys.stream_index else {
            return -1;
        };
        let Some(buf) = out_output_data.buffers.get_mut(idx) else {
            return -1;
        };
        let host_time = if (in_output_time.flags & K_AUDIO_TIME_STAMP_HOST_TIME_VALID) != 0 {
            in_output_time.host_time
        } else {
            0
        };
        backend.ca_render(host_time, &mut buf.data);
        NO_ERR
    }

    /// `WarnConfiguration` helper.
    pub fn warn_configuration(&self, backend: &mut dyn AuhalBackend) {
        let existing = backend.var_create_get_non_empty_string(CFG_AUHAL_WARNED_DEVICES);
        if let Some(updated) = update_warned_devices_list(existing.as_deref(), self.sys.selected_dev)
        {
            backend.dialog_display_error(
                "Audio device is not configured",
                "You should configure your speaker layout with \"Audio Midi Setup\" in /Applications/Utilities. VLC will output Stereo only.",
            );
            backend.config_put_psz(CFG_AUHAL_WARNED_DEVICES, &updated);
            backend.var_set_string(CFG_AUHAL_WARNED_DEVICES, &updated);
        }
    }

    /// `GetLatency` helper: sums device latency, safety offset, and primary output stream latency.
    pub fn get_latency(&self, backend: &dyn AuhalBackend, fmt: &AudioSampleFormat) -> VlcTick {
        let mut device_latency_us = 0;
        let mut device_offset_us = 0;
        let mut stream_latency_us = 0;

        let dev_lat_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_LATENCY,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        if let Ok(CoreAudioPropertyValue::U32(samples)) =
            backend.get_property(self.sys.selected_dev, dev_lat_addr)
        {
            device_latency_us = vlc_tick_from_samples(u64::from(samples), fmt.rate);
        }

        let safety_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_SAFETY_OFFSET,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        if let Ok(CoreAudioPropertyValue::U32(samples)) =
            backend.get_property(self.sys.selected_dev, safety_addr)
        {
            device_offset_us = vlc_tick_from_samples(u64::from(samples), fmt.rate);
        }

        let streams_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_STREAMS,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        if let Ok(CoreAudioPropertyValue::StreamIds(streams)) =
            backend.get_property(self.sys.selected_dev, streams_addr)
        {
            if let Some(&sid) = streams.first() {
                let strm_lat_addr = AudioObjectPropertyAddress::global_elem(
                    K_AUDIO_STREAM_PROPERTY_LATENCY,
                    K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
                );
                if let Ok(CoreAudioPropertyValue::U32(samples)) =
                    backend.get_property(sid, strm_lat_addr)
                {
                    stream_latency_us = vlc_tick_from_samples(u64::from(samples), fmt.rate);
                }
            }
        }

        device_latency_us + device_offset_us + stream_latency_us
    }

    /// `StartAnalog`: open and setup a HAL AudioUnit to do PCM audio output.
    fn start_analog(
        &mut self,
        backend: &mut dyn AuhalBackend,
        fmt: &mut AudioSampleFormat,
        latency_us: VlcTick,
    ) -> VlcResult<()> {
        if aout_format_nb_channels(fmt) == 0 {
            return Err(VlcError::InvalidArg("0 channels".into()));
        }

        let unit = backend.au_new_output_instance(K_AUDIO_UNIT_SUB_TYPE_HAL_OUTPUT)?;
        self.sys.au_unit = Some(unit);

        self.current_sink_info.headphones =
            audio_device_is_a_headphone(backend, self.sys.selected_dev);

        if let Err(err) = backend.au_set_current_device(unit, self.sys.selected_dev) {
            backend.au_component_dispose(unit);
            self.sys.au_unit = None;
            return Err(err);
        }

        let layout = match backend.au_preferred_channel_layout(unit) {
            Ok(opt) => opt,
            Err(err) => {
                backend.au_component_dispose(unit);
                self.sys.au_unit = None;
                return Err(err);
            }
        };

        let warn_configuration =
            match backend.au_initialize(unit, fmt, layout.as_ref(), latency_us) {
                Ok(warn) => warn,
                Err(err) => {
                    backend.au_component_dispose(unit);
                    self.sys.au_unit = None;
                    return Err(err);
                }
            };

        if let Err(err) = backend.au_output_unit_start(unit) {
            backend.au_uninitialize(unit);
            backend.au_component_dispose(unit);
            self.sys.au_unit = None;
            return Err(err);
        }

        let _ = self.volume_set(backend, self.sys.volume);
        let mute = backend.var_inherit_bool(CFG_MUTE);
        let _ = self.mute_set(backend, mute);

        if warn_configuration {
            self.warn_configuration(backend);
        }

        Ok(())
    }

    /// `StartSPDIF`: setup an encoded digital stream (S/PDIF) output.
    fn start_spdif(
        &mut self,
        backend: &mut dyn AuhalBackend,
        fmt: &mut AudioSampleFormat,
    ) -> VlcResult<()> {
        if !audio_device_supports_digital(backend, self.sys.selected_dev) {
            return Err(VlcError::Unsupported(
                "audio device supports PCM mode only".into(),
            ));
        }

        let hog_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_HOG_MODE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        self.sys.hog_pid = match backend.get_property(self.sys.selected_dev, hog_addr) {
            Ok(CoreAudioPropertyValue::I32(pid)) => pid,
            _ => -1,
        };

        let my_pid = backend.current_pid();
        if self.sys.hog_pid != -1 && self.sys.hog_pid != my_pid {
            backend.dialog_display_error(
                "Audio output failed",
                "The selected audio output device is exclusively in use by another program.",
            );
            return Err(VlcError::Generic("device exclusively hogged".into()));
        }

        let mut desired_stream_format = AudioStreamBasicDescription::default();
        self.sys.digital = true;
        self.sys.hog_pid = my_pid;

        self.sys.ignore_streams_changed_callback = true;
        let set_hog_res = backend.set_property(
            self.sys.selected_dev,
            hog_addr,
            CoreAudioPropertyValue::I32(self.sys.hog_pid),
        );
        self.sys.ignore_streams_changed_callback = false;
        set_hog_res?;

        let mix_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        if backend.has_property(self.sys.selected_dev, mix_addr) {
            let writeable = backend
                .is_property_settable(self.sys.selected_dev, mix_addr)
                .unwrap_or(false);
            let cur_mix = backend.get_property(self.sys.selected_dev, mix_addr);
            if cur_mix.is_ok() && writeable {
                backend.set_property(
                    self.sys.selected_dev,
                    mix_addr,
                    CoreAudioPropertyValue::U32(0),
                )?;
                self.sys.changed_mixing = true;
            } else {
                cur_mix?;
            }
        }

        let streams_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_STREAMS,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
        );
        let CoreAudioPropertyValue::StreamIds(streams) =
            backend.get_property(self.sys.selected_dev, streams_addr)?
        else {
            return Err(VlcError::Generic("expected StreamIds".into()));
        };

        for (i, stream_id) in streams.into_iter().enumerate() {
            if self.sys.stream_index.is_some() {
                break;
            }

            let avail_addr = AudioObjectPropertyAddress::global_elem(
                K_AUDIO_STREAM_PROPERTY_AVAILABLE_PHYSICAL_FORMATS,
                K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            );
            let Ok(CoreAudioPropertyValue::StreamRangedFormats(format_list)) =
                backend.get_property(stream_id, avail_addr)
            else {
                continue;
            };

            let has_digital = format_list
                .iter()
                .any(|d| is_audio_format_digital(d.format.format_id));
            if !has_digital {
                continue;
            }

            if !self.sys.revert {
                let phys_addr = AudioObjectPropertyAddress::global_elem(
                    K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT,
                    K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
                );
                let Ok(CoreAudioPropertyValue::StreamFormat(current_streamformat)) =
                    backend.get_property(stream_id, phys_addr)
                else {
                    continue;
                };

                if !(self.sys.sfmt_revert.format_id > 0
                    && self.sys.sfmt_revert.format_id != current_streamformat.format_id
                    && stream_id == self.sys.stream_id)
                {
                    self.sys.sfmt_revert = current_streamformat;
                }
                self.sys.revert = true;
            }

            self.sys.stream_id = stream_id;
            self.sys.stream_index = Some(i);

            if let Some(best) = select_best_digital_format(
                &format_list,
                fmt.rate,
                self.sys.sfmt_revert.sample_rate,
            ) {
                desired_stream_format = best;
            }
        }

        if !audio_stream_change_format(
            backend,
            self.sys.stream_id,
            desired_stream_format,
            self.format_change_wait_timeout,
        ) {
            return Err(VlcError::Generic(
                "failed to change stream format for SPDIF output".into(),
            ));
        }

        fmt.format = if (desired_stream_format.format_flags & K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN) != 0
        {
            VLC_CODEC_SPDIFB
        } else {
            VLC_CODEC_SPDIFL
        };
        fmt.bytes_per_frame = AOUT_SPDIF_SIZE;
        fmt.frame_length = A52_FRAME_NB;
        fmt.rate = desired_stream_format.sample_rate as u32;
        aout_format_prepare(fmt);

        let proc_id = backend.device_create_ioproc(self.sys.selected_dev)?;
        self.sys.proc_id = Some(proc_id);

        if let Err(err) = backend.ca_initialize(fmt, 0) {
            let _ = backend.device_destroy_ioproc(self.sys.selected_dev, proc_id);
            self.sys.proc_id = None;
            return Err(err);
        }

        if let Err(err) = backend.device_start(self.sys.selected_dev, proc_id) {
            let _ = backend.device_destroy_ioproc(self.sys.selected_dev, proc_id);
            self.sys.proc_id = None;
            return Err(err);
        }

        Ok(())
    }

    /// `Start`: configures and starts either S/PDIF digital output or HAL AudioUnit analog output.
    pub fn start(
        &mut self,
        backend: &mut dyn AuhalBackend,
        fmt: &mut AudioSampleFormat,
    ) -> VlcResult<()> {
        if aout_fmt_hdmi(fmt) {
            return Err(VlcError::Unsupported("HDMI formats not handled by auhal".into()));
        }

        self.sys.stream_index = None;
        self.sys.revert = false;
        self.sys.changed_mixing = false;

        let do_spdif = if aout_fmt_spdif(fmt) {
            if (self.sys.new_selected_dev & AOUT_VAR_SPDIF_FLAG) == 0 {
                return Err(VlcError::Unsupported(
                    "S/PDIF requested on non-encoded device selection".into(),
                ));
            }
            true
        } else {
            false
        };

        backend.ca_reset_device_lost();
        self.sys.selected_dev = self.sys.new_selected_dev & !AOUT_VAR_SPDIF_FLAG;

        let mut alive = false;
        if self.sys.selected_dev > 0 && self.sys.device_list.contains(&self.sys.selected_dev) {
            let alive_addr = AudioObjectPropertyAddress::global_elem(
                K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE,
                K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            );
            if let Ok(CoreAudioPropertyValue::I32(val)) =
                backend.get_property(self.sys.selected_dev, alive_addr)
            {
                alive = val != 0;
            }
        }

        self.sys.selected_dev_is_default = false;
        if !alive || self.sys.selected_dev == 0 {
            self.sys.selected_dev_is_default = true;
            let default_addr = AudioObjectPropertyAddress::global_elem(
                K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE,
                K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
            );
            let CoreAudioPropertyValue::ObjectId(default_device_id) =
                backend.get_property(K_AUDIO_OBJECT_SYSTEM_OBJECT, default_addr)?
            else {
                return Err(VlcError::Generic("failed to get default output device".into()));
            };
            self.sys.selected_dev = default_device_id;
        }

        let alive_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            true,
            self.sys.selected_dev,
            alive_addr,
            PropertyListenerKind::DeviceAlive,
        );

        let latency_us = self.get_latency(backend, fmt);

        let res = if do_spdif {
            self.start_spdif(backend, fmt)
        } else {
            self.start_analog(backend, fmt, latency_us).map(|()| {
                fmt.channel_type = AudioChannelType::Bitmap;
            })
        };

        if res.is_err() {
            let _ = backend.update_listener(
                false,
                self.sys.selected_dev,
                alive_addr,
                PropertyListenerKind::DeviceAlive,
            );
        }
        res
    }

    /// `Stop`: tears down analog AudioUnit or digital S/PDIF stream and restores device state.
    pub fn stop(&mut self, backend: &mut dyn AuhalBackend) {
        if let Some(unit) = self.sys.au_unit.take() {
            let _ = backend.au_output_unit_stop(unit);
            backend.au_uninitialize(unit);
            backend.au_component_dispose(unit);
        } else if self.sys.digital {
            if let Some(proc_id) = self.sys.proc_id.take() {
                let _ = backend.device_stop(self.sys.selected_dev, proc_id);
                let _ = backend.device_destroy_ioproc(self.sys.selected_dev, proc_id);
            }

            if self.sys.revert {
                let _ = audio_stream_change_format(
                    backend,
                    self.sys.stream_id,
                    self.sys.sfmt_revert,
                    self.format_change_wait_timeout,
                );
            }

            if self.sys.changed_mixing && self.sys.sfmt_revert.format_id != K_AUDIO_FORMAT_60958_AC3
            {
                let mix_global = AudioObjectPropertyAddress::global_elem(
                    K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING,
                    K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
                );
                let mix_out = AudioObjectPropertyAddress::global_elem(
                    K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING,
                    K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
                );
                let writeable = backend
                    .is_property_settable(self.sys.selected_dev, mix_global)
                    .unwrap_or(false);
                if backend.get_property(self.sys.selected_dev, mix_out).is_ok() && writeable {
                    let _ = backend.set_property(
                        self.sys.selected_dev,
                        mix_out,
                        CoreAudioPropertyValue::U32(1),
                    );
                }
            }

            backend.ca_uninitialize();

            if self.sys.hog_pid == backend.current_pid() {
                self.sys.hog_pid = -1;
                let hog_addr = AudioObjectPropertyAddress::global_elem(
                    K_AUDIO_DEVICE_PROPERTY_HOG_MODE,
                    K_AUDIO_OBJECT_PROPERTY_SCOPE_OUTPUT,
                );
                self.sys.ignore_streams_changed_callback = true;
                let _ = backend.set_property(
                    self.sys.selected_dev,
                    hog_addr,
                    CoreAudioPropertyValue::I32(self.sys.hog_pid),
                );
                self.sys.ignore_streams_changed_callback = false;
            }

            self.sys.digital = false;
        }

        let alive_addr = AudioObjectPropertyAddress::global_elem(
            K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE,
            K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
        );
        let _ = backend.update_listener(
            false,
            self.sys.selected_dev,
            alive_addr,
            PropertyListenerKind::DeviceAlive,
        );
    }
}

// -----------------------------------------------------------------------------
// Pure-Rust virtual CoreAudio HAL host (for deterministic verification & use)
// -----------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct VirtualAudioStream {
    pub id: AudioStreamId,
    pub physical_format: AudioStreamBasicDescription,
    pub available_formats: Vec<AudioStreamRangedDescription>,
    pub latency_samples: u32,
}

#[derive(Debug, Clone)]
pub struct VirtualAudioDevice {
    pub id: AudioDeviceId,
    pub name: String,
    pub alive: bool,
    pub data_source: u32,
    pub output_streams: Vec<AudioStreamId>,
    pub hog_pid: i32,
    pub supports_mixing: Option<(bool, u32)>,
    pub latency_samples: u32,
    pub safety_offset_samples: u32,
}

#[derive(Debug, Default)]
pub struct VirtualHalBackend {
    pub pid: i32,
    pub default_output_device: AudioDeviceId,
    pub devices: HashMap<AudioDeviceId, VirtualAudioDevice>,
    pub device_order: Vec<AudioDeviceId>,
    pub streams: HashMap<AudioStreamId, VirtualAudioStream>,
    pub listeners: HashSet<(AudioObjectId, u32, PropertyListenerKind)>,

    pub next_unit_handle: AudioUnitHandle,
    pub active_units: HashMap<AudioUnitHandle, AudioDeviceId>,
    pub unit_started: HashSet<AudioUnitHandle>,
    pub last_unit_volume: Option<f32>,
    pub next_ioproc_id: AudioDeviceIoProcId,
    pub active_ioprocs: HashMap<AudioDeviceIoProcId, AudioDeviceId>,
    pub started_ioprocs: HashSet<AudioDeviceIoProcId>,

    pub ca_opened: bool,
    pub ca_initialized: bool,
    pub muted: bool,
    pub warn_on_au_init: bool,

    pub hotplug_events: Vec<(String, Option<String>)>,
    pub reported_device: Option<String>,
    pub reported_volume: Option<f32>,
    pub reported_mute: Option<bool>,
    pub restart_requests: Vec<bool>,
    pub drain_aborted: usize,
    pub rendered_chunks: Vec<(u64, usize)>,
    pub dialogs: Vec<(String, String)>,

    pub vars_bool: HashMap<String, bool>,
    pub vars_int: HashMap<String, i64>,
    pub vars_str: HashMap<String, String>,
    pub config_int: HashMap<String, i64>,
    pub config_str: HashMap<String, String>,
}

impl VirtualHalBackend {
    pub fn new(pid: i32) -> Self {
        Self {
            pid,
            next_unit_handle: 1,
            next_ioproc_id: 1,
            ..Self::default()
        }
    }

    pub fn add_device(&mut self, dev: VirtualAudioDevice, streams: Vec<VirtualAudioStream>) {
        if !self.device_order.contains(&dev.id) {
            self.device_order.push(dev.id);
        }
        self.devices.insert(dev.id, dev);
        for s in streams {
            self.streams.insert(s.id, s);
        }
    }
}

impl AuhalBackend for VirtualHalBackend {
    fn current_pid(&self) -> i32 {
        self.pid
    }

    fn has_property(&self, id: AudioObjectId, addr: AudioObjectPropertyAddress) -> bool {
        if addr.selector == K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING {
            if let Some(dev) = self.devices.get(&id) {
                return dev.supports_mixing.is_some();
            }
        }
        self.get_property(id, addr).is_ok()
    }

    fn is_property_settable(
        &self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
    ) -> VlcResult<bool> {
        if addr.selector == K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING {
            if let Some(dev) = self.devices.get(&id) {
                if let Some((writable, _)) = dev.supports_mixing {
                    return Ok(writable);
                }
            }
        }
        Err(VlcError::NotFound("property not settable".into()))
    }

    fn get_property(
        &self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
    ) -> VlcResult<CoreAudioPropertyValue> {
        if id == K_AUDIO_OBJECT_SYSTEM_OBJECT {
            return match addr.selector {
                K_AUDIO_HARDWARE_PROPERTY_DEVICES => {
                    Ok(CoreAudioPropertyValue::DeviceIds(self.device_order.clone()))
                }
                K_AUDIO_HARDWARE_PROPERTY_DEFAULT_OUTPUT_DEVICE => {
                    Ok(CoreAudioPropertyValue::ObjectId(self.default_output_device))
                }
                _ => Err(VlcError::NotFound("system property".into())),
            };
        }

        if let Some(dev) = self.devices.get(&id) {
            return match addr.selector {
                K_AUDIO_OBJECT_PROPERTY_NAME => {
                    Ok(CoreAudioPropertyValue::String(dev.name.clone()))
                }
                K_AUDIO_DEVICE_PROPERTY_STREAMS => Ok(CoreAudioPropertyValue::StreamIds(
                    dev.output_streams.clone(),
                )),
                K_AUDIO_DEVICE_PROPERTY_DATA_SOURCE => {
                    Ok(CoreAudioPropertyValue::U32(dev.data_source))
                }
                K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE => {
                    Ok(CoreAudioPropertyValue::I32(i32::from(dev.alive)))
                }
                K_AUDIO_DEVICE_PROPERTY_HOG_MODE => Ok(CoreAudioPropertyValue::I32(dev.hog_pid)),
                K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING => dev
                    .supports_mixing
                    .map(|(_, val)| CoreAudioPropertyValue::U32(val))
                    .ok_or_else(|| VlcError::NotFound("mixing".into())),
                K_AUDIO_DEVICE_PROPERTY_LATENCY => {
                    Ok(CoreAudioPropertyValue::U32(dev.latency_samples))
                }
                K_AUDIO_DEVICE_PROPERTY_SAFETY_OFFSET => {
                    Ok(CoreAudioPropertyValue::U32(dev.safety_offset_samples))
                }
                _ => Err(VlcError::NotFound("device property".into())),
            };
        }

        if let Some(strm) = self.streams.get(&id) {
            return match addr.selector {
                K_AUDIO_STREAM_PROPERTY_AVAILABLE_PHYSICAL_FORMATS => Ok(
                    CoreAudioPropertyValue::StreamRangedFormats(strm.available_formats.clone()),
                ),
                K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT => {
                    Ok(CoreAudioPropertyValue::StreamFormat(strm.physical_format))
                }
                K_AUDIO_STREAM_PROPERTY_LATENCY => {
                    Ok(CoreAudioPropertyValue::U32(strm.latency_samples))
                }
                _ => Err(VlcError::NotFound("stream property".into())),
            };
        }

        Err(VlcError::NoObj)
    }

    fn set_property(
        &mut self,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
        value: CoreAudioPropertyValue,
    ) -> VlcResult<()> {
        if id == K_AUDIO_OBJECT_SYSTEM_OBJECT && addr.selector == K_AUDIO_HARDWARE_PROPERTY_RUN_LOOP
        {
            return Ok(());
        }

        if let Some(dev) = self.devices.get_mut(&id) {
            match (addr.selector, value) {
                (K_AUDIO_DEVICE_PROPERTY_HOG_MODE, CoreAudioPropertyValue::I32(pid)) => {
                    dev.hog_pid = pid;
                    return Ok(());
                }
                (K_AUDIO_DEVICE_PROPERTY_SUPPORTS_MIXING, CoreAudioPropertyValue::U32(val)) => {
                    if let Some((writable, slot)) = &mut dev.supports_mixing {
                        if *writable {
                            *slot = val;
                            return Ok(());
                        }
                    }
                    return Err(VlcError::Generic("mixing not writable".into()));
                }
                _ => return Err(VlcError::Unsupported("device set_property".into())),
            }
        }

        if let Some(strm) = self.streams.get_mut(&id) {
            if addr.selector == K_AUDIO_STREAM_PROPERTY_PHYSICAL_FORMAT {
                if let CoreAudioPropertyValue::StreamFormat(fmt) = value {
                    strm.physical_format = fmt;
                    return Ok(());
                }
            }
        }

        Err(VlcError::NoObj)
    }

    fn update_listener(
        &mut self,
        add: bool,
        id: AudioObjectId,
        addr: AudioObjectPropertyAddress,
        kind: PropertyListenerKind,
    ) -> VlcResult<()> {
        let key = (id, addr.selector, kind);
        if add {
            self.listeners.insert(key);
        } else {
            self.listeners.remove(&key);
        }
        Ok(())
    }

    fn au_new_output_instance(&mut self, _sub_type: u32) -> VlcResult<AudioUnitHandle> {
        let handle = self.next_unit_handle;
        self.next_unit_handle += 1;
        self.active_units.insert(handle, 0);
        Ok(handle)
    }

    fn au_set_current_device(
        &mut self,
        unit: AudioUnitHandle,
        dev_id: AudioDeviceId,
    ) -> VlcResult<()> {
        let slot = self
            .active_units
            .get_mut(&unit)
            .ok_or(VlcError::NoObj)?;
        *slot = dev_id;
        Ok(())
    }

    fn au_preferred_channel_layout(
        &self,
        _unit: AudioUnitHandle,
    ) -> VlcResult<Option<AudioChannelLayout>> {
        Ok(None)
    }

    fn au_initialize(
        &mut self,
        _unit: AudioUnitHandle,
        _fmt: &mut AudioSampleFormat,
        _layout: Option<&AudioChannelLayout>,
        _latency_us: VlcTick,
    ) -> VlcResult<bool> {
        self.ca_initialized = true;
        Ok(self.warn_on_au_init)
    }

    fn au_uninitialize(&mut self, _unit: AudioUnitHandle) {
        self.ca_initialized = false;
    }

    fn au_output_unit_start(&mut self, unit: AudioUnitHandle) -> VlcResult<()> {
        self.unit_started.insert(unit);
        Ok(())
    }

    fn au_output_unit_stop(&mut self, unit: AudioUnitHandle) -> VlcResult<()> {
        self.unit_started.remove(&unit);
        Ok(())
    }

    fn au_component_dispose(&mut self, unit: AudioUnitHandle) {
        self.unit_started.remove(&unit);
        self.active_units.remove(&unit);
    }

    fn au_set_volume(&mut self, _unit: AudioUnitHandle, gain_cubed: f32) -> VlcResult<()> {
        self.last_unit_volume = Some(gain_cubed);
        Ok(())
    }

    fn device_create_ioproc(&mut self, dev_id: AudioDeviceId) -> VlcResult<AudioDeviceIoProcId> {
        let id = self.next_ioproc_id;
        self.next_ioproc_id += 1;
        self.active_ioprocs.insert(id, dev_id);
        Ok(id)
    }

    fn device_destroy_ioproc(
        &mut self,
        _dev_id: AudioDeviceId,
        proc_id: AudioDeviceIoProcId,
    ) -> VlcResult<()> {
        self.started_ioprocs.remove(&proc_id);
        self.active_ioprocs.remove(&proc_id);
        Ok(())
    }

    fn device_start(&mut self, _dev_id: AudioDeviceId, proc_id: AudioDeviceIoProcId) -> VlcResult<()> {
        self.started_ioprocs.insert(proc_id);
        Ok(())
    }

    fn device_stop(&mut self, _dev_id: AudioDeviceId, proc_id: AudioDeviceIoProcId) -> VlcResult<()> {
        self.started_ioprocs.remove(&proc_id);
        Ok(())
    }

    fn ca_open(&mut self) -> VlcResult<()> {
        self.ca_opened = true;
        Ok(())
    }

    fn ca_initialize(&mut self, _fmt: &AudioSampleFormat, _latency_us: VlcTick) -> VlcResult<()> {
        self.ca_initialized = true;
        Ok(())
    }

    fn ca_uninitialize(&mut self) {
        self.ca_initialized = false;
    }

    fn ca_render(&mut self, host_time: u64, output: &mut [u8]) -> Option<bool> {
        output.fill(0x5A);
        self.rendered_chunks.push((host_time, output.len()));
        Some(false)
    }

    fn ca_mute_set(&mut self, mute: bool) {
        self.muted = mute;
    }

    fn ca_drain(&mut self) {}

    fn ca_abort_drain(&mut self) {
        self.drain_aborted += 1;
    }

    fn ca_reset_device_lost(&mut self) {}

    fn hotplug_report(&mut self, device_id: &str, name: Option<&str>) {
        self.hotplug_events
            .push((device_id.to_string(), name.map(str::to_string)));
    }

    fn device_report(&mut self, device_id: Option<&str>) {
        self.reported_device = device_id.map(str::to_string);
    }

    fn volume_report(&mut self, volume: f32) {
        self.reported_volume = Some(volume);
    }

    fn mute_report(&mut self, mute: bool) {
        self.reported_mute = Some(mute);
    }

    fn restart_request(&mut self, flush: bool) {
        self.restart_requests.push(flush);
    }

    fn dialog_display_error(&mut self, title: &str, text: &str) {
        self.dialogs.push((title.to_string(), text.to_string()));
    }

    fn var_inherit_bool(&self, name: &str) -> bool {
        self.vars_bool.get(name).copied().unwrap_or(false)
    }

    fn var_inherit_integer(&self, name: &str) -> i64 {
        self.vars_int
            .get(name)
            .copied()
            .unwrap_or(AOUT_VOLUME_DEFAULT)
    }

    fn var_inherit_string(&self, name: &str) -> Option<String> {
        self.vars_str.get(name).cloned()
    }

    fn var_create_get_non_empty_string(&self, name: &str) -> Option<String> {
        self.vars_str.get(name).filter(|s| !s.is_empty()).cloned()
    }

    fn var_set_string(&mut self, name: &str, value: &str) {
        self.vars_str.insert(name.to_string(), value.to_string());
    }

    fn config_put_int(&mut self, name: &str, value: i64) {
        self.config_int.insert(name.to_string(), value);
    }

    fn config_put_psz(&mut self, name: &str, value: &str) {
        self.config_str.insert(name.to_string(), value.to_string());
    }

    fn current_device_get(&self) -> Option<String> {
        self.reported_device.clone()
    }
}

// -----------------------------------------------------------------------------
// Unit tests (deterministic, < 5ms total)
// -----------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm_desc(rate: f64) -> AudioStreamBasicDescription {
        AudioStreamBasicDescription {
            sample_rate: rate,
            format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            format_flags: 0,
            bytes_per_packet: 8,
            frames_per_packet: 1,
            bytes_per_frame: 8,
            channels_per_frame: 2,
            bits_per_channel: 32,
        }
    }

    fn ac3_desc(rate: f64, big_endian: bool) -> AudioStreamBasicDescription {
        AudioStreamBasicDescription {
            sample_rate: rate,
            format_id: K_AUDIO_FORMAT_60958_AC3,
            format_flags: if big_endian {
                K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN
            } else {
                0
            },
            bytes_per_packet: 6144,
            frames_per_packet: 1536,
            bytes_per_frame: 6144,
            channels_per_frame: 2,
            bits_per_channel: 16,
        }
    }

    #[test]
    fn test_digital_format_detection_and_selection() {
        assert!(is_audio_format_digital(K_AUDIO_FORMAT_IAC3_UPPER));
        assert!(is_audio_format_digital(K_AUDIO_FORMAT_IAC3_LOWER));
        assert!(is_audio_format_digital(K_AUDIO_FORMAT_60958_AC3));
        assert!(is_audio_format_digital(K_AUDIO_FORMAT_AC3));
        assert!(is_audio_format_digital(K_AUDIO_FORMAT_ENHANCED_AC3));
        assert!(!is_audio_format_digital(K_AUDIO_FORMAT_LINEAR_PCM));

        let formats = vec![
            AudioStreamRangedDescription {
                format: pcm_desc(48_000.0),
                sample_rate_min: 48_000.0,
                sample_rate_max: 48_000.0,
            },
            AudioStreamRangedDescription {
                format: ac3_desc(44_100.0, false),
                sample_rate_min: 44_100.0,
                sample_rate_max: 44_100.0,
            },
            AudioStreamRangedDescription {
                format: ac3_desc(48_000.0, true),
                sample_rate_min: 48_000.0,
                sample_rate_max: 48_000.0,
            },
        ];

        // Exact match wins
        let exact = select_best_digital_format(&formats, 44_100, 48_000.0).unwrap();
        assert_eq!(exact.sample_rate, 44_100.0);

        // Falls back to revert rate when requested rate unavailable
        let revert = select_best_digital_format(&formats, 96_000, 44_100.0).unwrap();
        assert_eq!(revert.sample_rate, 44_100.0);

        // Falls back to highest digital rate when neither matches
        let backup = select_best_digital_format(&formats, 96_000, 32_000.0).unwrap();
        assert_eq!(backup.sample_rate, 48_000.0);
        assert_ne!(backup.format_flags & K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN, 0);
    }

    #[test]
    fn test_warned_devices_list_update_and_cap() {
        assert_eq!(
            update_warned_devices_list(None, 42).as_deref(),
            Some("42")
        );
        // Already warned -> None
        assert_eq!(update_warned_devices_list(Some("10;42;7"), 42), None);
        // Cap at 10 drops the oldest trailing entry
        let full = "1;2;3;4;5;6;7;8;9;10";
        assert_eq!(
            update_warned_devices_list(Some(full), 99).as_deref(),
            Some("99;1;2;3;4;5;6;7;8;9")
        );
    }

    #[test]
    fn test_analog_lifecycle_volume_latency_and_headphone() {
        let mut backend = VirtualHalBackend::new(1001);
        backend.default_output_device = 10;
        backend.vars_bool.insert(CFG_VOLUME_SAVE.into(), true);
        backend.vars_int.insert(CFG_AUHAL_VOLUME.into(), 256);

        backend.add_device(
            VirtualAudioDevice {
                id: 10,
                name: "Built-in Output".into(),
                alive: true,
                data_source: K_IO_AUDIO_OUTPUT_PORT_SUB_TYPE_HEADPHONES,
                output_streams: vec![100],
                hog_pid: -1,
                supports_mixing: Some((true, 1)),
                latency_samples: 441,
                safety_offset_samples: 441,
            },
            vec![VirtualAudioStream {
                id: 100,
                physical_format: pcm_desc(44_100.0),
                available_formats: vec![AudioStreamRangedDescription {
                    format: pcm_desc(44_100.0),
                    sample_rate_min: 44_100.0,
                    sample_rate_max: 44_100.0,
                }],
                latency_samples: 441,
            }],
        );
        // Input-only device should be skipped from device_list
        backend.add_device(
            VirtualAudioDevice {
                id: 20,
                name: "Built-in Mic".into(),
                alive: true,
                data_source: 0,
                output_streams: vec![],
                hog_pid: -1,
                supports_mixing: None,
                latency_samples: 0,
                safety_offset_samples: 0,
            },
            vec![],
        );

        let mut aout = AuhalOutput::open(&mut backend).unwrap();
        assert_eq!(aout.sys.device_list, vec![10]);

        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut backend, &mut fmt).unwrap();
        assert!(aout.current_sink_info.headphones);
        assert_eq!(aout.get_latency(&backend, &fmt), 30_000); // 3 * 441 / 44100 s = 30ms

        aout.volume_set(&mut backend, 0.5).unwrap();
        assert!((backend.last_unit_volume.unwrap() - 0.125).abs() < 1e-6);
        assert_eq!(backend.config_int.get(CFG_AUHAL_VOLUME), Some(&128));

        aout.stop(&mut backend);
        aout.close(&mut backend);
        assert!(!backend.ca_initialized);
    }

    #[test]
    fn test_spdif_hog_mixing_render_and_revert() {
        let mut backend = VirtualHalBackend::new(2026);
        backend.default_output_device = 30;
        let spdif_dev_str = (30 | AOUT_VAR_SPDIF_FLAG).to_string();
        backend
            .vars_str
            .insert(CFG_AUHAL_AUDIO_DEVICE.into(), spdif_dev_str);

        let initial_pcm = pcm_desc(48_000.0);
        let digital_ac3 = ac3_desc(48_000.0, true);
        backend.add_device(
            VirtualAudioDevice {
                id: 30,
                name: "Optical Out".into(),
                alive: true,
                data_source: K_IO_AUDIO_OUTPUT_PORT_SUB_TYPE_INTERNAL_SPEAKER,
                output_streams: vec![300],
                hog_pid: -1,
                supports_mixing: Some((true, 1)),
                latency_samples: 0,
                safety_offset_samples: 0,
            },
            vec![VirtualAudioStream {
                id: 300,
                physical_format: initial_pcm,
                available_formats: vec![
                    AudioStreamRangedDescription {
                        format: initial_pcm,
                        sample_rate_min: 48_000.0,
                        sample_rate_max: 48_000.0,
                    },
                    AudioStreamRangedDescription {
                        format: digital_ac3,
                        sample_rate_min: 48_000.0,
                        sample_rate_max: 48_000.0,
                    },
                ],
                latency_samples: 0,
            }],
        );

        let mut aout = AuhalOutput::open(&mut backend).unwrap();
        aout.format_change_wait_timeout = Duration::ZERO;
        assert_eq!(aout.sys.new_selected_dev, 30 | AOUT_VAR_SPDIF_FLAG);

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_A52,
            rate: 48_000,
            ..AudioSampleFormat::default()
        };
        aout.start(&mut backend, &mut fmt).unwrap();
        assert!(aout.sys.digital);
        assert_eq!(fmt.format, VLC_CODEC_SPDIFB);
        assert_eq!(fmt.bytes_per_frame, AOUT_SPDIF_SIZE);
        assert_eq!(fmt.frame_length, A52_FRAME_NB);
        assert_eq!(backend.devices[&30].hog_pid, 2026);
        assert_eq!(backend.devices[&30].supports_mixing, Some((true, 0)));
        // Volume changes are disallowed in digital mode
        assert!(aout.volume_set(&mut backend, 0.8).is_err());

        let mut abl = AudioBufferList {
            buffers: vec![AudioBuffer {
                number_channels: 2,
                data: vec![0u8; 64],
            }],
        };
        let ts = AudioTimeStamp {
            sample_time: 0.0,
            host_time: 987_654,
            flags: K_AUDIO_TIME_STAMP_HOST_TIME_VALID,
        };
        assert_eq!(aout.render_callback_spdif(&mut backend, &mut abl, &ts), NO_ERR);
        assert_eq!(backend.rendered_chunks, vec![(987_654, 64)]);

        aout.stop(&mut backend);
        // Hog, mixing, and original PCM stream format are all restored cleanly
        assert_eq!(backend.devices[&30].hog_pid, -1);
        assert_eq!(backend.devices[&30].supports_mixing, Some((true, 1)));
        assert_eq!(backend.streams[&300].physical_format, initial_pcm);
        aout.close(&mut backend);
    }
}
