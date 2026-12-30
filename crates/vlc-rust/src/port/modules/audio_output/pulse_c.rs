//! Pure-Rust port of `videolan/vlc` `modules/audio_output/pulse.c`.
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/pulse.c` (~1322 LOC)
//! - Copyright (C) 2008 VLC authors and VideoLAN
//! - Copyright (C) 2009-2011 Rémi Denis-Courmont
//! - Authors: Martin Hamrle
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later
//!
//! This module provides a self-contained, 100% safe pure-Rust state machine and
//! model of VLC's PulseAudio audio output plugin (`pulseaudio` / `pa`),
//! including module descriptor constants, sample format & IEC-61937
//! pass-through negotiation, WG4/PulseAudio channel mapping, media role
//! mapping, FIFO buffering with partial-frame consumption, leading silence
//! synchronization, latency interpolation, cork/uncork pause control, flush,
//! lossy drain emulation, volume/balance preservation, mute, sink hotplugging,
//! and PipeWire distro-kludge detection.

use std::collections::VecDeque;

use crate::prelude::*;

/// Distro kludge priority boost and PipeWire refusal gate from `pulse.c`.
pub const DISTRO_KLUDGE: i32 = 50;

/// Plugin descriptor metadata matching `vlc_module_begin ()` in `pulse.c`.
pub const MODULE_SHORTNAME: &str = "PulseAudio";
pub const MODULE_DESCRIPTION: &str = "Pulseaudio audio output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_PRIORITY: i32 = 160 + DISTRO_KLUDGE;
pub const MODULE_SHORTCUTS: &[&str] = &["pulseaudio", "pa"];

/// Default minimum preparation time (`AOUT_MIN_PREPARE_TIME`, 40 ms).
pub const AOUT_MIN_PREPARE_TIME: VlcTick = vlc_tick_from_ms(40);

/// Expected count of directional physical channels mapped before `AUX*`.
pub const AOUT_CHAN_MAX: usize = 15;

/// PulseAudio normalized unity volume (`PA_VOLUME_NORM = 0x10000`).
pub const PA_VOLUME_NORM: u32 = 0x0001_0000;
/// PulseAudio maximum valid software volume (`PA_VOLUME_MAX = UINT32_MAX / 2`).
pub const PA_VOLUME_MAX: u32 = u32::MAX / 2;
/// Sentinel representing an invalid/unset PulseAudio volume (`PA_VOLUME_INVALID`).
pub const PA_VOLUME_INVALID: u32 = u32::MAX;
/// Maximum number of channels in `PaChannelMap` / `PaCVolume` (`PA_CHANNELS_MAX`).
pub const PA_CHANNELS_MAX: usize = 32;

/// VLC audio physical channel bitflags (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x200;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 0x400;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 0x800;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHAN_TOP_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x4000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x8000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x10000;
pub const AOUT_CHANS_2_0: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// VLC audio codec FourCC identifiers referenced by `pulse.c`.
pub const VLC_CODEC_FL64: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S24N: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdl");

/// PulseAudio stream flags (`pa_stream_flags_t`).
pub const PA_STREAM_NOFLAGS: u32 = 0x0000;
pub const PA_STREAM_START_CORKED: u32 = 0x0001;
pub const PA_STREAM_NOT_MONOTONIC: u32 = 0x0004;
pub const PA_STREAM_AUTO_TIMING_UPDATE: u32 = 0x0008;
pub const PA_STREAM_ADJUST_LATENCY: u32 = 0x2000;
pub const PA_STREAM_START_MUTED: u32 = 0x1000;
pub const PA_STREAM_START_UNMUTED: u32 = 0x1_0000;
pub const PA_STREAM_FIX_FORMAT: u32 = 0x0040;
pub const PA_STREAM_FIX_RATE: u32 = 0x0080;
pub const PA_STREAM_FIX_CHANNELS: u32 = 0x0100;

/// PulseAudio stream event names.
pub const PA_STREAM_EVENT_REQUEST_CORK: &str = "request-cork";
pub const PA_STREAM_EVENT_REQUEST_UNCORK: &str = "request-uncork";
pub const PA_STREAM_EVENT_FORMAT_LOST: &str = "format-lost";

/// PulseAudio stream property key for media role (`PA_PROP_MEDIA_ROLE`).
pub const PA_PROP_MEDIA_ROLE: &str = "media.role";

/// Sorted lookup table mapping VLC `"role"` values to PulseAudio `media.role`.
pub const ROLE_MAP: &[(&str, &str)] = &[
    ("accessibility", "a11y"),
    ("animation", "animation"),
    ("communication", "phone"),
    ("game", "game"),
    ("music", "music"),
    ("notification", "event"),
    ("production", "production"),
    ("test", "test"),
    ("video", "video"),
];

/// Binary-search `ROLE_MAP` identically to `str_map` in `pulse.c`.
pub fn map_media_role(key: &str) -> Option<&'static str> {
    ROLE_MAP
        .binary_search_by_key(&key, |&(k, _)| k)
        .ok()
        .map(|idx| ROLE_MAP[idx].1)
}

/// VLC channel representation type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// VLC audio sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u8,
    pub physical_channels: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub channel_type: AudioChannelType,
}

impl AudioSampleFormat {
    /// Returns true if `format` is one of the linear PCM formats supported by `pulse.c` fallback.
    pub fn is_linear(&self) -> bool {
        matches!(
            self.format,
            VLC_CODEC_FL64
                | VLC_CODEC_FL32
                | VLC_CODEC_S32N
                | VLC_CODEC_S24N
                | VLC_CODEC_S16N
                | VLC_CODEC_S8
                | VLC_CODEC_U8
        )
    }

    /// Returns the number of channels (`i_channels` or popcount of `i_physical_channels`).
    pub fn nb_channels(&self) -> u8 {
        if self.channels > 0 {
            self.channels
        } else {
            self.physical_channels.count_ones() as u8
        }
    }
}

/// PulseAudio sample format (`pa_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaSampleFormat {
    #[default]
    Invalid,
    U8,
    S16Ne,
    S32Ne,
    Float32Ne,
}

impl PaSampleFormat {
    /// Byte size per single channel sample.
    pub const fn sample_size(self) -> usize {
        match self {
            Self::Invalid => 0,
            Self::U8 => 1,
            Self::S16Ne => 2,
            Self::S32Ne | Self::Float32Ne => 4,
        }
    }
}

/// PulseAudio stream encoding (`pa_encoding_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaEncoding {
    #[default]
    Pcm,
    Ac3Iec61937,
    Eac3Iec61937,
    DtsIec61937,
}

/// PulseAudio channel positions (`pa_channel_position_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaChannelPosition {
    Mono,
    FrontLeft,
    FrontRight,
    FrontCenter,
    RearCenter,
    RearLeft,
    RearRight,
    Lfe,
    FrontLeftOfCenter,
    FrontRightOfCenter,
    SideLeft,
    SideRight,
    TopCenter,
    TopFrontLeft,
    TopFrontRight,
    TopFrontCenter,
    Aux(u8),
}

/// PulseAudio channel map (`pa_channel_map`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PaChannelMap {
    pub positions: Vec<PaChannelPosition>,
}

impl PaChannelMap {
    /// Validates channel count (`1..=PA_CHANNELS_MAX`) and `Aux` indices (`0..32`).
    pub fn is_valid(&self) -> bool {
        !self.positions.is_empty()
            && self.positions.len() <= PA_CHANNELS_MAX
            && self.positions.iter().all(|pos| match pos {
                PaChannelPosition::Aux(idx) => *idx < 32,
                _ => true,
            })
    }

    /// Returns a human-readable map name matching standard PulseAudio layouts when known.
    pub fn to_name(&self) -> Option<&'static str> {
        use PaChannelPosition::*;
        match self.positions.as_slice() {
            [Mono] => Some("mono"),
            [FrontLeft, FrontRight] => Some("stereo"),
            [FrontLeft, FrontRight, FrontCenter, Lfe, RearLeft, RearRight] => Some("surround-51"),
            [FrontLeft, FrontRight, SideLeft, SideRight, RearLeft, RearRight, FrontCenter, Lfe] => {
                Some("surround-71")
            }
            _ if self.is_valid() => Some("custom"),
            _ => None,
        }
    }
}

/// PulseAudio sample specification (`pa_sample_spec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaSampleSpec {
    pub format: PaSampleFormat,
    pub rate: u32,
    pub channels: u8,
}

impl PaSampleSpec {
    /// Returns true if format, sample rate (`1..=384000`), and channels (`1..=PA_CHANNELS_MAX`) are valid.
    pub fn is_valid(&self) -> bool {
        self.format != PaSampleFormat::Invalid
            && self.rate > 0
            && self.rate <= 384_000
            && self.channels > 0
            && (self.channels as usize) <= PA_CHANNELS_MAX
    }

    /// Byte size of one multi-channel audio frame.
    pub const fn frame_size(&self) -> usize {
        self.format.sample_size() * (self.channels as usize)
    }

    /// Equivalent to `pa_bytes_to_usec(bytes, &ss)`.
    pub fn bytes_to_usec(&self, bytes: u64) -> u64 {
        let fs = self.frame_size() as u128;
        if fs == 0 || self.rate == 0 {
            return 0;
        }
        ((bytes as u128 * CLOCK_FREQ as u128) / (self.rate as u128 * fs)) as u64
    }

    /// Equivalent to `pa_usec_to_bytes(usec, &ss)`, aligned to whole frames.
    pub fn usec_to_bytes(&self, usec: u64) -> usize {
        let fs = self.frame_size() as u128;
        if fs == 0 || self.rate == 0 {
            return 0;
        }
        let frames = (usec as u128 * self.rate as u128) / CLOCK_FREQ as u128;
        (frames * fs) as usize
    }
}

/// PulseAudio buffer metrics (`pa_buffer_attr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaBufferAttr {
    pub maxlength: u32,
    pub tlength: u32,
    pub prebuf: u32,
    pub minreq: u32,
    pub fragsize: u32,
}

/// PulseAudio per-channel volume structure (`pa_cvolume`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PaCVolume {
    pub values: Vec<u32>,
}

impl PaCVolume {
    /// Initializes an empty/invalid `PaCVolume` (`pa_cvolume_init`).
    pub fn init(&mut self) {
        self.values.clear();
    }

    /// Sets `channels` channels to `volume` (`pa_cvolume_set`).
    pub fn set(&mut self, channels: u8, volume: u32) {
        let clamped = volume.min(PA_VOLUME_MAX);
        self.values.clear();
        self.values.resize(channels as usize, clamped);
    }

    /// Returns true if channel count and all per-channel values are valid (`pa_cvolume_valid`).
    pub fn is_valid(&self) -> bool {
        !self.values.is_empty()
            && self.values.len() <= PA_CHANNELS_MAX
            && self.values.iter().all(|&v| v <= PA_VOLUME_MAX)
    }

    /// Maximum channel volume (`pa_cvolume_max`).
    pub fn max(&self) -> u32 {
        self.values.iter().copied().max().unwrap_or(0)
    }

    /// Scales all channels so the loudest channel equals `max_vol` (`pa_cvolume_scale`).
    pub fn scale(&mut self, max_vol: u32) {
        let target = max_vol.min(PA_VOLUME_MAX);
        let current_max = self.max();
        if current_max == 0 {
            for v in &mut self.values {
                *v = target;
            }
            return;
        }
        for v in &mut self.values {
            let scaled = (*v as u64 * target as u64) / current_max as u64;
            *v = (scaled as u32).min(PA_VOLUME_MAX);
        }
    }

    /// Multiplies each channel by scalar software volume `volume` (`pa_sw_cvolume_multiply_scalar`).
    pub fn sw_multiply_scalar(&self, volume: u32) -> Self {
        let b = volume.min(PA_VOLUME_MAX) as u64;
        let norm = PA_VOLUME_NORM as u64;
        let values = self
            .values
            .iter()
            .map(|&a| {
                let prod = (a as u64 * b + norm / 2) / norm;
                prod.min(PA_VOLUME_MAX as u64) as u32
            })
            .collect();
        Self { values }
    }
}

/// Negotiated PulseAudio stream format information (`pa_format_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaFormatInfo {
    pub encoding: PaEncoding,
    pub rate: u32,
    pub sample_format: Option<PaSampleFormat>,
    pub channels: u8,
    pub channel_map: Option<PaChannelMap>,
}

/// PulseAudio stream lifecycle state (`pa_stream_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaStreamState {
    #[default]
    Unconnected,
    Creating,
    Ready,
    Failed,
    Terminated,
}

/// PulseAudio timing snapshot (`pa_timing_info`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaTimingInfo {
    pub playing: bool,
    pub write_index_corrupt: bool,
    pub read_index_corrupt: bool,
    pub read_index: u64,
    pub timestamp_us: VlcTick,
}

/// PulseAudio server information (`pa_server_info`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct PaServerInfo {
    pub server_name: String,
    pub server_version: String,
    pub user_name: String,
    pub host_name: String,
}

/// PulseAudio sink descriptor (`pa_sink_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaSinkInfo {
    pub index: u32,
    pub name: String,
    pub description: String,
}

/// PulseAudio sink input descriptor (`pa_sink_input_info`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PaSinkInputInfo {
    pub index: u32,
    pub volume: PaCVolume,
    pub mute: bool,
}

/// Subscription facility (`PA_SUBSCRIPTION_EVENT_FACILITY_MASK`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaSubscriptionFacility {
    Sink,
    SinkInput,
}

/// Subscription event type (`PA_SUBSCRIPTION_EVENT_TYPE_MASK`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaSubscriptionEventType {
    New,
    Change,
    Remove,
}

/// Locally cached sink entry (`struct sink` in `pulse.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SinkEntry {
    pub index: u32,
    pub name: String,
}

/// FIFO of pending audio frames with partial-head read tracking.
#[derive(Debug, Default)]
pub struct AudioFifo {
    pub size: usize,
    pub blocks: VecDeque<VlcFrame>,
    pub head_offset: usize,
}

impl AudioFifo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn append(&mut self, frame: VlcFrame) {
        self.size += frame.data.len();
        self.blocks.push_back(frame);
    }

    pub fn clear(&mut self) {
        self.blocks.clear();
        self.size = 0;
        self.head_offset = 0;
    }

    /// Consumes up to `nbytes` into `out`, advancing `head_offset` on partial frames.
    pub fn consume_into(&mut self, nbytes: usize, out: &mut Vec<u8>) -> usize {
        let mut remaining = nbytes;
        let mut written = 0;

        while remaining > 0 {
            let Some(front) = self.blocks.front() else {
                break;
            };
            let avail = front.data.len().saturating_sub(self.head_offset);
            if remaining >= avail {
                out.extend_from_slice(&front.data[self.head_offset..]);
                self.blocks.pop_front();
                self.head_offset = 0;
                remaining -= avail;
                written += avail;
                self.size -= avail;
            } else {
                let end = self.head_offset + remaining;
                out.extend_from_slice(&front.data[self.head_offset..end]);
                self.head_offset = end;
                written += remaining;
                self.size -= remaining;
                remaining = 0;
            }
        }
        written
    }
}

/// Events emitted by `PulseAudioOutput` toward VLC's `aout_*Report` callbacks.
#[derive(Debug, Clone, PartialEq)]
pub enum AoutEvent {
    Hotplug {
        id: String,
        name: Option<String>,
    },
    Volume(f32),
    Mute(bool),
    Device(String),
    Drained,
    Timing {
        system_ts: VlcTick,
        audio_ts: VlcTick,
    },
    Policy {
        cork: bool,
    },
    Restart {
        hard: bool,
    },
    Log(String),
}

/// Active PulseAudio playback stream state (`pa_stream`).
#[derive(Debug, Clone, PartialEq)]
pub struct PulseStream {
    pub index: u32,
    pub state: PaStreamState,
    pub corked: bool,
    pub latency_callback_active: bool,
    pub sample_spec: PaSampleSpec,
    pub format_info: PaFormatInfo,
    pub buffer_attr: PaBufferAttr,
    pub flags: u32,
    pub device_name: String,
    pub media_role: Option<String>,
    pub volume: Option<PaCVolume>,
    pub mute: bool,
    pub written_bytes: Vec<u8>,
    pub silence_bytes_written: usize,
    pub flushed_count: u32,
    pub triggered_count: u32,
    pub drain_requested: bool,
}

/// Pure-Rust state machine matching `aout_sys_t` in `modules/audio_output/pulse.c`.
#[derive(Debug)]
pub struct PulseAudioOutput {
    pub stream: Option<PulseStream>,
    pub drain_trigger_at: Option<VlcTick>,
    pub draining: bool,
    pub is_pipewire: bool,
    pub cvolume: PaCVolume,
    pub start_date_reached: bool,
    pub start_date: VlcTick,
    pub total_silence_bytes: usize,
    pub fifo: AudioFifo,
    pub flush_rt: u64,
    pub first_pts: VlcTick,
    pub volume_force: u32,
    pub flags_force: u32,
    pub sink_force: Option<String>,
    pub sinks: Vec<SinkEntry>,
    pub timing_system_ts: VlcTick,
    pub known_latency_us: VlcTick,
    pub subscribed: bool,
    pub events: Vec<AoutEvent>,
}

impl PulseAudioOutput {
    /// Opens the PulseAudio output plugin (`Open` in `pulse.c`).
    ///
    /// When `DISTRO_KLUDGE > 0`, `!force`, the server name contains `"pipewire"`
    /// (case-insensitive), and `pipewire_module_exists` is true, returns
    /// `Err(VlcError::Unsupported)` to defer to `aout_pipewire`.
    pub fn open(
        force: bool,
        server_info: Option<&PaServerInfo>,
        pipewire_module_exists: bool,
        initial_sinks: &[PaSinkInfo],
    ) -> VlcResult<Self> {
        let mut out = Self {
            stream: None,
            drain_trigger_at: None,
            draining: false,
            is_pipewire: false,
            cvolume: PaCVolume::default(),
            start_date_reached: false,
            start_date: VLC_TICK_INVALID,
            total_silence_bytes: 0,
            fifo: AudioFifo::new(),
            flush_rt: 0,
            first_pts: VLC_TICK_INVALID,
            volume_force: PA_VOLUME_INVALID,
            flags_force: PA_STREAM_NOFLAGS,
            sink_force: None,
            sinks: Vec::new(),
            timing_system_ts: VLC_TICK_INVALID,
            known_latency_us: VLC_TICK_INVALID,
            subscribed: false,
            events: Vec::new(),
        };

        if let Some(info) = server_info {
            out.server_info_cb(info);
            if DISTRO_KLUDGE > 0 && !force && out.is_pipewire && pipewire_module_exists {
                out.events
                    .push(AoutEvent::Log("refusing to use PipeWire".to_string()));
                return Err(VlcError::Unsupported(
                    "refusing to use PipeWire when aout_pipewire exists".to_string(),
                ));
            }
        }

        for sink in initial_sinks {
            out.sink_add_cb(sink);
        }
        out.subscribed = true;
        Ok(out)
    }

    /// Closes the output plugin (`Close` in `pulse.c`).
    pub fn close(&mut self) {
        if self.stream.is_some() {
            self.stop();
        }
        self.subscribed = false;
        self.sinks.clear();
        self.sink_force = None;
        self.fifo.clear();
    }

    /// Handles `server_info_cb` and sets `is_pipewire`.
    pub fn server_info_cb(&mut self, info: &PaServerInfo) {
        self.events.push(AoutEvent::Log(format!(
            "server {} version {} on {}@{}",
            info.server_name, info.server_version, info.user_name, info.host_name
        )));
        if DISTRO_KLUDGE > 0 {
            self.is_pipewire = info.server_name.to_ascii_lowercase().contains("pipewire");
        }
    }

    /// Builds a PulseAudio channel map in VLC's WG4 channel order (`Start` in `pulse.c`).
    pub fn build_channel_map(
        &mut self,
        physical_channels: u32,
        channels: u8,
    ) -> VlcResult<PaChannelMap> {
        const _: () = assert!(AOUT_CHAN_MAX == 15);
        let mut positions = Vec::with_capacity(channels as usize);

        if physical_channels & AOUT_CHAN_LEFT != 0 {
            positions.push(PaChannelPosition::FrontLeft);
        }
        if physical_channels & AOUT_CHAN_RIGHT != 0 {
            positions.push(PaChannelPosition::FrontRight);
        }
        if physical_channels & AOUT_CHAN_MIDDLELEFT != 0 {
            positions.push(PaChannelPosition::SideLeft);
        }
        if physical_channels & AOUT_CHAN_MIDDLERIGHT != 0 {
            positions.push(PaChannelPosition::SideRight);
        }
        if physical_channels & AOUT_CHAN_REARLEFT != 0 {
            positions.push(PaChannelPosition::RearLeft);
        }
        if physical_channels & AOUT_CHAN_REARRIGHT != 0 {
            positions.push(PaChannelPosition::RearRight);
        }
        if physical_channels & AOUT_CHAN_REARCENTER != 0 {
            positions.push(PaChannelPosition::RearCenter);
        }
        if physical_channels & AOUT_CHAN_FRONT_LEFT_CENTER != 0 {
            positions.push(PaChannelPosition::FrontLeftOfCenter);
        }
        if physical_channels & AOUT_CHAN_FRONT_RIGHT_CENTER != 0 {
            positions.push(PaChannelPosition::FrontRightOfCenter);
        }
        if physical_channels & AOUT_CHAN_CENTER != 0 {
            if channels == 1 {
                positions.push(PaChannelPosition::Mono);
            } else {
                positions.push(PaChannelPosition::FrontCenter);
            }
        }
        if physical_channels & AOUT_CHAN_LFE != 0 {
            positions.push(PaChannelPosition::Lfe);
        }
        if physical_channels & AOUT_CHAN_TOP_CENTER != 0 {
            positions.push(PaChannelPosition::TopCenter);
        }
        if physical_channels & AOUT_CHAN_TOP_FRONT_CENTER != 0 {
            positions.push(PaChannelPosition::TopFrontCenter);
        }
        if physical_channels & AOUT_CHAN_TOP_FRONT_LEFT != 0 {
            positions.push(PaChannelPosition::TopFrontLeft);
        }
        if physical_channels & AOUT_CHAN_TOP_FRONT_RIGHT != 0 {
            positions.push(PaChannelPosition::TopFrontRight);
        }

        let mut aux_idx: u8 = 0;
        while positions.len() < channels as usize {
            positions.push(PaChannelPosition::Aux(aux_idx));
            self.events.push(AoutEvent::Log(format!(
                "mapping channel {} to AUX{}",
                positions.len(),
                aux_idx
            )));
            aux_idx = aux_idx.saturating_add(1);
        }

        let map = PaChannelMap { positions };
        if !map.is_valid() {
            return Err(VlcError::Generic("unsupported channel map".to_string()));
        }
        let map_name = map.to_name().unwrap_or("?");
        self.events
            .push(AoutEvent::Log(format!("using {map_name} channel map")));
        Ok(map)
    }

    /// Creates and connects a PulseAudio playback stream (`Start` in `pulse.c`).
    pub fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        role: Option<&str>,
        connected_sink: &str,
        have_fpu: bool,
    ) -> VlcResult<()> {
        let mut ss = PaSampleSpec::default();
        let mut encoding = PaEncoding::Pcm;

        match fmt.format {
            f if f == VLC_CODEC_FL64 => {
                fmt.format = VLC_CODEC_FL32;
                ss.format = PaSampleFormat::Float32Ne;
            }
            f if f == VLC_CODEC_FL32 => {
                ss.format = PaSampleFormat::Float32Ne;
            }
            f if f == VLC_CODEC_S32N => {
                ss.format = PaSampleFormat::S32Ne;
            }
            f if f == VLC_CODEC_S16N => {
                ss.format = PaSampleFormat::S16Ne;
            }
            f if f == VLC_CODEC_U8 => {
                ss.format = PaSampleFormat::U8;
            }
            f if f == VLC_CODEC_A52 => {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.bytes_per_frame = 4;
                fmt.frame_length = 1;
                fmt.physical_channels = AOUT_CHANS_2_0;
                fmt.channels = 2;
                encoding = PaEncoding::Ac3Iec61937;
                ss.format = PaSampleFormat::S16Ne;
            }
            f if f == VLC_CODEC_EAC3 => {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.bytes_per_frame = 4;
                fmt.frame_length = 1;
                fmt.physical_channels = AOUT_CHANS_2_0;
                fmt.channels = 2;
                encoding = PaEncoding::Eac3Iec61937;
                ss.format = PaSampleFormat::S16Ne;
            }
            f if f == VLC_CODEC_DTS => {
                fmt.format = VLC_CODEC_SPDIFL;
                fmt.bytes_per_frame = 4;
                fmt.frame_length = 1;
                fmt.physical_channels = AOUT_CHANS_2_0;
                fmt.channels = 2;
                encoding = PaEncoding::DtsIec61937;
                ss.format = PaSampleFormat::S16Ne;
            }
            _ => {
                if !fmt.is_linear() || fmt.nb_channels() == 0 {
                    return Err(VlcError::Generic("unsupported audio format".to_string()));
                }
                if have_fpu {
                    fmt.format = VLC_CODEC_FL32;
                    ss.format = PaSampleFormat::Float32Ne;
                } else {
                    fmt.format = VLC_CODEC_S16N;
                    ss.format = PaSampleFormat::S16Ne;
                }
            }
        }

        ss.rate = fmt.rate;
        ss.channels = fmt.channels;
        if !ss.is_valid() {
            self.events
                .push(AoutEvent::Log("unsupported sample specification".to_string()));
            return Err(VlcError::Generic(
                "unsupported sample specification".to_string(),
            ));
        }

        let mut flags = self.flags_force
            | PA_STREAM_START_CORKED
            | PA_STREAM_NOT_MONOTONIC
            | PA_STREAM_AUTO_TIMING_UPDATE
            | PA_STREAM_FIX_RATE;

        let minreq = ss.usec_to_bytes(AOUT_MIN_PREPARE_TIME as u64) as u32;
        let mut attr = PaBufferAttr {
            maxlength: u32::MAX,
            tlength: ss.usec_to_bytes(3 * AOUT_MIN_PREPARE_TIME as u64) as u32,
            prebuf: 0,
            minreq,
            fragsize: 0,
        };

        let mut forced_cvolume = None;
        if self.volume_force <= PA_VOLUME_MAX {
            let mut cv = PaCVolume::default();
            cv.set(ss.channels, self.volume_force);
            forced_cvolume = Some(cv);
        }

        self.drain_trigger_at = None;
        self.draining = false;
        self.cvolume.init();
        self.flush_rt = 0;
        self.first_pts = VLC_TICK_INVALID;

        self.start_date_reached = false;
        self.start_date = VLC_TICK_INVALID;
        self.total_silence_bytes = 0;
        self.timing_system_ts = VLC_TICK_INVALID;
        self.fifo.clear();

        if fmt.channel_type == AudioChannelType::Ambisonics {
            fmt.channel_type = AudioChannelType::Bitmap;
            flags |= PA_STREAM_ADJUST_LATENCY;
            attr.tlength = ss.usec_to_bytes(3 * AOUT_MIN_PREPARE_TIME as u64) as u32;
        }

        let channel_map = if encoding != PaEncoding::Pcm {
            flags &= !(PA_STREAM_FIX_FORMAT | PA_STREAM_FIX_RATE | PA_STREAM_FIX_CHANNELS);
            None
        } else {
            Some(self.build_channel_map(fmt.physical_channels, ss.channels)?)
        };

        let media_role = role.and_then(map_media_role).map(str::to_string);
        let device_name = self
            .sink_force
            .take()
            .unwrap_or_else(|| connected_sink.to_string());

        let format_info = PaFormatInfo {
            encoding,
            rate: ss.rate,
            sample_format: (ss.format != PaSampleFormat::Invalid).then_some(ss.format),
            channels: ss.channels,
            channel_map,
        };

        let start_muted = (flags & PA_STREAM_START_MUTED) != 0;
        let stream = PulseStream {
            index: 1,
            state: PaStreamState::Ready,
            corked: (flags & PA_STREAM_START_CORKED) != 0,
            latency_callback_active: true,
            sample_spec: ss,
            format_info,
            buffer_attr: attr,
            flags,
            device_name,
            media_role,
            volume: forced_cvolume,
            mute: start_muted,
            written_bytes: Vec::new(),
            silence_bytes_written: 0,
            flushed_count: 0,
            triggered_count: 0,
            drain_requested: false,
        };

        self.volume_force = PA_VOLUME_INVALID;
        self.flags_force = PA_STREAM_NOFLAGS;
        if encoding == PaEncoding::Pcm {
            fmt.rate = stream.sample_spec.rate;
        }
        self.stream = Some(stream);
        self.stream_buffer_attr_cb();
        self.stream_moved_cb();
        Ok(())
    }

    /// Removes the active PulseAudio playback stream (`Stop` in `pulse.c`).
    pub fn stop(&mut self) {
        self.drain_trigger_at = None;
        self.stream = None;
    }

    /// Computes interpolated stream latency (`stream_get_interpolated_latency`).
    pub fn stream_get_interpolated_latency(&self, system_date: VlcTick) -> VlcTick {
        if self.timing_system_ts == VLC_TICK_INVALID {
            return 0;
        }
        if self.known_latency_us == VLC_TICK_INVALID {
            return 0;
        }
        self.known_latency_us + self.timing_system_ts - system_date
    }

    /// Reports cached max volume (`VolumeReport`).
    pub fn volume_report(&mut self) {
        let vol = self.cvolume.max();
        self.events
            .push(AoutEvent::Volume(vol as f32 / PA_VOLUME_NORM as f32));
    }

    /// Handles `sink_add_cb`.
    pub fn sink_add_cb(&mut self, info: &PaSinkInfo) {
        self.events.push(AoutEvent::Log(format!(
            "adding sink {}: {} ({})",
            info.index, info.name, info.description
        )));
        self.events.push(AoutEvent::Hotplug {
            id: info.name.clone(),
            name: Some(info.description.clone()),
        });
        self.sinks.insert(
            0,
            SinkEntry {
                index: info.index,
                name: info.name.clone(),
            },
        );
    }

    /// Handles `sink_mod_cb`.
    pub fn sink_mod_cb(&mut self, info: &PaSinkInfo) {
        self.events.push(AoutEvent::Log(format!(
            "changing sink {}: {} ({})",
            info.index, info.name, info.description
        )));
        self.events.push(AoutEvent::Hotplug {
            id: info.name.clone(),
            name: Some(info.description.clone()),
        });
    }

    /// Handles `sink_del`.
    pub fn sink_del(&mut self, index: u32) {
        self.events
            .push(AoutEvent::Log(format!("removing sink {index}")));
        let mut i = 0;
        while i < self.sinks.len() {
            if self.sinks[i].index == index {
                let removed = self.sinks.remove(i);
                self.events.push(AoutEvent::Hotplug {
                    id: removed.name,
                    name: None,
                });
            } else {
                i += 1;
            }
        }
    }

    /// Handles `context_cb`, dispatching sink and sink-input events.
    pub fn context_cb(
        &mut self,
        facility: PaSubscriptionFacility,
        event_type: PaSubscriptionEventType,
        idx: u32,
        sink_info: Option<&PaSinkInfo>,
        sink_input_info: Option<&PaSinkInputInfo>,
    ) {
        match facility {
            PaSubscriptionFacility::Sink => match event_type {
                PaSubscriptionEventType::New => {
                    if let Some(info) = sink_info {
                        self.sink_add_cb(info);
                    }
                }
                PaSubscriptionEventType::Change => {
                    if let Some(info) = sink_info {
                        self.sink_mod_cb(info);
                    }
                }
                PaSubscriptionEventType::Remove => self.sink_del(idx),
            },
            PaSubscriptionFacility::SinkInput => {
                let matches_stream = self.stream.as_ref().is_some_and(|s| s.index == idx);
                if matches_stream {
                    match event_type {
                        PaSubscriptionEventType::Remove => {
                            self.events
                                .push(AoutEvent::Log("sink input killed!".to_string()));
                        }
                        PaSubscriptionEventType::New | PaSubscriptionEventType::Change => {
                            if let Some(info) = sink_input_info {
                                self.cvolume = info.volume.clone();
                                self.volume_report();
                                self.events.push(AoutEvent::Mute(info.mute));
                            }
                        }
                    }
                }
            }
        }
    }

    fn stream_start_now(&mut self) {
        if let Some(s) = &mut self.stream {
            s.corked = false;
            s.triggered_count += 1;
        }
    }

    fn stream_stop(&mut self) {
        if let Some(s) = &mut self.stream {
            s.corked = true;
        }
    }

    /// Queues one audio frame to the playback stream (`Play` in `pulse.c`).
    pub fn play(&mut self, frame: VlcFrame, date: VlcTick, now: VlcTick) {
        let Some(ss) = self.stream.as_ref().map(|s| s.sample_spec) else {
            return;
        };

        if !self.start_date_reached {
            if self.first_pts == VLC_TICK_INVALID {
                self.first_pts = frame.pts;
            }
            self.start_date = date - ss.bytes_to_usec(self.fifo.size as u64) as VlcTick;
            if self.start_date > now {
                self.events.push(AoutEvent::Log(format!(
                    "deferring start ({} us)",
                    self.start_date - now
                )));
            } else {
                self.events.push(AoutEvent::Log(format!(
                    "starting late ({} us)",
                    self.start_date - now
                )));
            }
            if self.stream.as_ref().is_some_and(|s| s.corked) {
                self.stream_start_now();
            }
        }

        self.fifo.append(frame);
    }

    /// Corks or uncorks the playback stream (`Pause` in `pulse.c`).
    pub fn pause(&mut self, paused: bool, _date: VlcTick) {
        if let Some(s) = &mut self.stream {
            s.latency_callback_active = !paused;
        }
        if paused {
            self.stream_stop();
        } else {
            self.stream_start_now();
        }
    }

    /// Flushes queued samples and resets timing state (`Flush` in `pulse.c`).
    pub fn flush(&mut self, timing: Option<&PaTimingInfo>) {
        self.drain_trigger_at = None;
        self.draining = false;

        if let Some(s) = &mut self.stream {
            s.flushed_count += 1;
            s.drain_requested = false;
        }
        self.stream_stop();
        self.fifo.clear();

        self.start_date_reached = false;
        self.start_date = VLC_TICK_INVALID;
        self.total_silence_bytes = 0;
        self.timing_system_ts = VLC_TICK_INVALID;

        if let (Some(s), Some(ti)) = (&self.stream, timing) {
            if !ti.read_index_corrupt {
                self.flush_rt = s.sample_spec.bytes_to_usec(ti.read_index);
            }
        }
        self.first_pts = VLC_TICK_INVALID;
    }

    /// Begins draining the playback stream (`Drain` in `pulse.c`).
    pub fn drain(&mut self, now: VlcTick) {
        self.draining = true;
        if self.fifo.is_empty() {
            self.stream_drain(now);
        }
    }

    fn stream_drain(&mut self, now: VlcTick) {
        if !self.draining || self.drain_trigger_at.is_some() {
            return;
        }
        if let Some(s) = &mut self.stream {
            s.drain_requested = true;
        }
        self.flush_rt = 0;
        let delay = self.stream_get_interpolated_latency(now);
        self.drain_trigger_at = Some(now + delay);
    }

    /// Fires the scheduled drain timer (`drain_trigger_cb` in `pulse.c`).
    pub fn drain_trigger_cb(&mut self) {
        if self.drain_trigger_at.take().is_some() {
            self.events.push(AoutEvent::Drained);
        }
    }

    /// Pulls up to `nbytes` of silence/audio into the stream (`stream_write_cb` in `pulse.c`).
    pub fn stream_write_cb(&mut self, mut nbytes: usize, now: VlcTick) -> usize {
        let Some(s) = &self.stream else {
            return 0;
        };
        if s.corked {
            return 0;
        }
        let ss = s.sample_spec;
        let mut total_written = 0;

        if !self.start_date_reached {
            let silence_bytes = if self.start_date != VLC_TICK_INVALID {
                let latency = self.stream_get_interpolated_latency(now);
                let silence = self.start_date - now - latency;
                if silence <= 0 {
                    0
                } else {
                    ss.usec_to_bytes(silence as u64).min(nbytes)
                }
            } else {
                nbytes
            };

            if silence_bytes != 0 {
                if let Some(stream) = &mut self.stream {
                    stream
                        .written_bytes
                        .resize(stream.written_bytes.len() + silence_bytes, 0);
                    stream.silence_bytes_written += silence_bytes;
                }
                nbytes -= silence_bytes;
                self.total_silence_bytes += silence_bytes;
                total_written += silence_bytes;
            }

            if nbytes == 0 {
                return total_written;
            }
            self.start_date_reached = true;
        }

        if let Some(stream) = &mut self.stream {
            total_written += self.fifo.consume_into(nbytes, &mut stream.written_bytes);
        }

        if self.fifo.is_empty() && self.draining {
            self.stream_drain(now);
        }
        total_written
    }

    /// Updates lip-sync timing from PulseAudio timing info (`stream_latency_cb`).
    pub fn stream_latency_cb(&mut self, now: VlcTick, ti: &PaTimingInfo, rt: u64) {
        let Some(s) = &self.stream else {
            return;
        };
        if !s.latency_callback_active || !ti.playing || self.draining || s.corked || rt == 0 {
            return;
        }
        if ti.write_index_corrupt {
            self.events
                .push(AoutEvent::Log("write index corrupt".to_string()));
            return;
        }

        let ti_age_us = now.saturating_sub(ti.timestamp_us);
        self.timing_system_ts = now - ti_age_us;

        let silence_us = s.sample_spec.bytes_to_usec(self.total_silence_bytes as u64);
        if self.start_date_reached && rt >= self.flush_rt + silence_us {
            let audio_ts = self.first_pts + (rt - self.flush_rt - silence_us) as VlcTick;
            self.events.push(AoutEvent::Timing {
                system_ts: self.timing_system_ts,
                audio_ts,
            });
        }
    }

    /// Handles `stream_buffer_attr_cb`.
    pub fn stream_buffer_attr_cb(&mut self) {
        if let Some(s) = &self.stream {
            let pba = s.buffer_attr;
            self.events.push(AoutEvent::Log(format!(
                "changed buffer metrics: maxlength={}, tlength={}, prebuf={}, minreq={}",
                pba.maxlength, pba.tlength, pba.prebuf, pba.minreq
            )));
        }
    }

    /// Handles `stream_moved_cb`.
    pub fn stream_moved_cb(&mut self) {
        if let Some(s) = &self.stream {
            let name = s.device_name.clone();
            self.events
                .push(AoutEvent::Log(format!("connected to sink {name}")));
            self.events.push(AoutEvent::Device(name));
        }
    }

    /// Handles `stream_event_cb`.
    pub fn stream_event_cb(&mut self, name: &str) {
        match name {
            PA_STREAM_EVENT_REQUEST_CORK => {
                self.events.push(AoutEvent::Policy { cork: true });
            }
            PA_STREAM_EVENT_REQUEST_UNCORK => {
                self.events.push(AoutEvent::Policy { cork: false });
            }
            PA_STREAM_EVENT_FORMAT_LOST => {
                self.events.push(AoutEvent::Log("format lost".to_string()));
                self.events.push(AoutEvent::Restart { hard: true });
            }
            other => {
                self.events
                    .push(AoutEvent::Log(format!("unhandled stream event \"{other}\"")));
            }
        }
    }

    /// Handles `stream_started_cb`, `stream_suspended_cb`, `stream_underflow_cb`, `stream_overflow_cb`.
    pub fn stream_started_cb(&mut self) {
        self.events.push(AoutEvent::Log("started".to_string()));
    }

    pub fn stream_suspended_cb(&mut self) {
        self.events.push(AoutEvent::Log("suspended".to_string()));
    }

    pub fn stream_underflow_cb(&mut self) {
        self.events.push(AoutEvent::Log("underflow".to_string()));
    }

    pub fn stream_overflow_cb(&mut self) {
        self.events.push(AoutEvent::Log("overflow".to_string()));
    }

    /// Sets software volume preserving channel balance (`VolumeSet` in `pulse.c`).
    pub fn volume_set(&mut self, vol: f32) -> VlcResult<()> {
        let scaled = vol * PA_VOLUME_NORM as f32;
        let volume = if !scaled.is_finite() || scaled <= 0.0 {
            0
        } else if scaled >= PA_VOLUME_MAX as f32 {
            PA_VOLUME_MAX
        } else {
            scaled.round() as u32
        };

        let Some(s) = &mut self.stream else {
            self.volume_force = volume;
            self.events
                .push(AoutEvent::Volume(volume as f32 / PA_VOLUME_NORM as f32));
            return Ok(());
        };

        if !self.cvolume.is_valid() {
            self.events
                .push(AoutEvent::Log("balance clobbered by volume change".to_string()));
            self.cvolume.set(s.sample_spec.channels, PA_VOLUME_NORM);
        }

        let mut cvolume = self.cvolume.clone();
        cvolume.scale(PA_VOLUME_NORM);
        let cvolume = cvolume.sw_multiply_scalar(volume);
        self.cvolume = cvolume.clone();
        s.volume = Some(cvolume);
        self.volume_report();
        Ok(())
    }

    /// Sets mute state (`MuteSet` in `pulse.c`).
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let Some(s) = &mut self.stream else {
            self.flags_force &= !(PA_STREAM_START_MUTED | PA_STREAM_START_UNMUTED);
            self.flags_force |= if mute {
                PA_STREAM_START_MUTED
            } else {
                PA_STREAM_START_UNMUTED
            };
            self.events.push(AoutEvent::Mute(mute));
            return Ok(());
        };
        s.mute = mute;
        self.events.push(AoutEvent::Mute(mute));
        Ok(())
    }

    /// Moves stream to sink `name` or stores `sink_force` (`StreamMove` in `pulse.c`).
    pub fn stream_move(&mut self, name: &str) -> VlcResult<()> {
        let Some(s) = &mut self.stream else {
            self.events
                .push(AoutEvent::Log(format!("will connect to sink {name}")));
            self.sink_force = Some(name.to_string());
            self.events.push(AoutEvent::Device(name.to_string()));
            return Ok(());
        };
        s.device_name = name.to_string();
        self.events
            .push(AoutEvent::Log(format!("moving to sink {name}")));
        self.events.push(AoutEvent::Device(name.to_string()));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm_stereo_fmt(rate: u32) -> AudioSampleFormat {
        AudioSampleFormat {
            format: VLC_CODEC_FL64,
            rate,
            channels: 2,
            physical_channels: AOUT_CHANS_2_0,
            bytes_per_frame: 16,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        }
    }

    #[test]
    fn open_pipewire_kludge_and_sink_hotplug() {
        let pw_server = PaServerInfo {
            server_name: "PulseAudio (on PipeWire 1.0.5)".to_string(),
            server_version: "15.0.0".to_string(),
            user_name: "user".to_string(),
            host_name: "host".to_string(),
        };
        assert!(matches!(
            PulseAudioOutput::open(false, Some(&pw_server), true, &[]),
            Err(VlcError::Unsupported(_))
        ));

        let sinks = [PaSinkInfo {
            index: 7,
            name: "alsa_output.pci".to_string(),
            description: "Built-in Audio".to_string(),
        }];
        let mut out = PulseAudioOutput::open(true, Some(&pw_server), true, &sinks).unwrap();
        assert!(out.is_pipewire);
        assert_eq!(out.sinks.len(), 1);
        out.context_cb(
            PaSubscriptionFacility::Sink,
            PaSubscriptionEventType::Remove,
            7,
            None,
            None,
        );
        assert!(out.sinks.is_empty());
        assert!(out.events.contains(&AoutEvent::Hotplug {
            id: "alsa_output.pci".to_string(),
            name: None,
        }));
    }

    #[test]
    fn start_negotiation_spdif_ambisonics_and_roles() {
        assert_eq!(map_media_role("communication"), Some("phone"));
        assert_eq!(map_media_role("notification"), Some("event"));
        assert_eq!(map_media_role("nonexistent"), None);

        let mut out = PulseAudioOutput::open(false, None, false, &[]).unwrap();
        let mut fmt = pcm_stereo_fmt(48_000);
        fmt.channel_type = AudioChannelType::Ambisonics;
        out.start(&mut fmt, Some("video"), "default_sink", true)
            .unwrap();

        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(fmt.channel_type, AudioChannelType::Bitmap);
        let stream = out.stream.as_ref().unwrap();
        assert_eq!(stream.media_role.as_deref(), Some("video"));
        assert_ne!(stream.flags & PA_STREAM_ADJUST_LATENCY, 0);
        assert_eq!(
            stream.format_info.channel_map.as_ref().unwrap().to_name(),
            Some("stereo")
        );
        out.stop();

        let mut ac3 = AudioSampleFormat {
            format: VLC_CODEC_A52,
            rate: 48_000,
            channels: 6,
            physical_channels: AOUT_CHANS_2_0,
            bytes_per_frame: 0,
            frame_length: 0,
            channel_type: AudioChannelType::Bitmap,
        };
        out.start(&mut ac3, None, "hdmi", true).unwrap();
        assert_eq!(ac3.format, VLC_CODEC_SPDIFL);
        assert_eq!(ac3.channels, 2);
        let stream = out.stream.as_ref().unwrap();
        assert_eq!(stream.format_info.encoding, PaEncoding::Ac3Iec61937);
        assert_eq!(stream.flags & PA_STREAM_FIX_RATE, 0);
    }

    #[test]
    fn play_silence_partial_fifo_timing_flush_and_drain() {
        let mut out = PulseAudioOutput::open(false, None, false, &[]).unwrap();
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 1_000,
            channels: 1,
            physical_channels: AOUT_CHAN_CENTER,
            bytes_per_frame: 2,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        };
        out.start(&mut fmt, None, "sink0", true).unwrap();
        out.known_latency_us = 0;

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4, 5, 6]);
        frame.pts = 10_000;
        out.play(frame, 5_000, 1_000);
        assert!(!out.stream.as_ref().unwrap().corked);

        // 4000 us silence at 1000 Hz mono s16 = 8 bytes; request 10 bytes -> 8 silence + 2 audio.
        let wrote = out.stream_write_cb(10, 1_000);
        assert_eq!(wrote, 10);
        assert_eq!(out.total_silence_bytes, 8);
        assert!(out.start_date_reached);
        assert_eq!(out.fifo.size, 4);

        let ti = PaTimingInfo {
            playing: true,
            write_index_corrupt: false,
            read_index_corrupt: false,
            read_index: 20,
            timestamp_us: 6_000,
        };
        out.stream_latency_cb(6_000, &ti, 5_000);
        assert!(out.events.contains(&AoutEvent::Timing {
            system_ts: 6_000,
            audio_ts: 11_000,
        }));

        // Drain consumes remaining 4 bytes and triggers drain callback.
        out.drain(6_000);
        let wrote2 = out.stream_write_cb(4, 6_000);
        assert_eq!(wrote2, 4);
        assert!(out.drain_trigger_at.is_some());
        out.drain_trigger_cb();
        assert!(out.events.contains(&AoutEvent::Drained));

        out.flush(Some(&ti));
        assert!(!out.draining);
        assert_eq!(out.flush_rt, 10_000);
        assert_eq!(out.first_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn volume_balance_preservation_and_prestream_forces() {
        let mut out = PulseAudioOutput::open(false, None, false, &[]).unwrap();
        out.volume_set(0.5).unwrap();
        out.mute_set(true).unwrap();
        out.stream_move("usb_dac").unwrap();

        let mut fmt = pcm_stereo_fmt(48_000);
        out.start(&mut fmt, None, "default", true).unwrap();
        let stream = out.stream.as_ref().unwrap();
        assert_eq!(stream.device_name, "usb_dac");
        assert!(stream.mute);
        assert_eq!(
            stream.volume.as_ref().unwrap().values,
            vec![PA_VOLUME_NORM / 2, PA_VOLUME_NORM / 2]
        );

        // Simulate 50% L / 100% R sink-input balance, then set volume to 50%.
        out.cvolume = PaCVolume {
            values: vec![PA_VOLUME_NORM / 2, PA_VOLUME_NORM],
        };
        out.volume_set(0.5).unwrap();
        assert_eq!(
            out.cvolume.values,
            vec![PA_VOLUME_NORM / 4, PA_VOLUME_NORM / 2]
        );
    }
}
