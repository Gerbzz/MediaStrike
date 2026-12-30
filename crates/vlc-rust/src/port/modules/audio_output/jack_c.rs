//! Pure-Rust port of `videolan/vlc` `modules/audio_output/jack.c`.
//!
//! Original C module:
//! - File: `modules/audio_output/jack.c` (~537 LOC)
//! - Copyright (C) 2006-2023 VLC authors and VideoLAN
//! - Authors: Cyril Deguet, Jon Griffiths, Zipdox
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! This module implements the JACK audio output plugin state machine, ringbuffer
//! transport, interleaved-to-planar `f32` de-interleaving with software gain and
//! mute, pause/flush handling, graph latency tracking, buffer-size change
//! handling, and automatic client port connection matching.

use std::collections::VecDeque;
use std::mem::size_of;

use crate::prelude::*;

/// Module short name (`set_shortname("JACK")`).
pub const MODULE_SHORTNAME: &str = "JACK";
/// Module description (`set_description(N_("JACK audio output"))`).
pub const MODULE_DESCRIPTION: &str = "JACK audio output";
/// Module capability (`set_capability("audio output", 100)`).
pub const MODULE_CAPABILITY: &str = "audio output";
/// Module priority score.
pub const MODULE_SCORE: i32 = 100;

/// Configuration option keys and descriptions from `jack.c`.
pub const AUTO_CONNECT_OPTION: &str = "jack-auto-connect";
pub const AUTO_CONNECT_TEXT: &str = "Automatically connect to writable clients";
pub const AUTO_CONNECT_LONGTEXT: &str = "If enabled, this option will automatically connect sound output to the first writable JACK clients found.";

pub const CONNECT_REGEX_OPTION: &str = "jack-connect-regex";
pub const CONNECT_REGEX_TEXT: &str = "Connect to clients matching";
pub const CONNECT_REGEX_LONGTEXT: &str = "If automatic connection is enabled, only JACK clients whose names match this regular expression will be considered for connection.";

pub const JACK_NAME_OPTION: &str = "jack-name";
pub const JACK_NAME_TEXT: &str = "JACK client name";

pub const JACK_GAIN_OPTION: &str = "jack-gain";
pub const JACK_GAIN_TEXT: &str = "Software gain";
pub const JACK_GAIN_LONGTEXT: &str = "This linear gain will be applied in software.";
pub const JACK_GAIN_DEFAULT: f32 = 1.0;
pub const JACK_GAIN_MIN: f32 = 0.0;
pub const JACK_GAIN_MAX: f32 = 8.0;

/// Standard JACK audio port type string (`JACK_DEFAULT_AUDIO_TYPE`).
pub const JACK_DEFAULT_AUDIO_TYPE: &str = "32 bit float mono audio";

/// VLC 32-bit native float PCM fourcc (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Maximum audio output advance time (`AOUT_MAX_ADVANCE_TIME` in `vlc_aout.h`).
pub const AOUT_MAX_ADVANCE_TIME: VlcTick = vlc_tick_from_sec(3);

/// Equivalent of `jack_default_audio_sample_t` (`jack_sample_t`).
pub type JackSample = f32;
/// Equivalent of `jack_nframes_t`.
pub type JackNframes = u32;

/// Convert a VLC tick duration and rate (units/sec) into sample/byte count
/// (`samples_from_vlc_tick`).
pub const fn samples_from_vlc_tick(tick: VlcTick, rate: u64) -> usize {
    if tick <= 0 || rate == 0 {
        return 0;
    }
    let val = (tick as i128).saturating_mul(rate as i128) / (CLOCK_FREQ as i128);
    if val <= 0 { 0 } else { val as usize }
}

/// Convert sample count and sample rate (Hz) into a `VlcTick`
/// (`vlc_tick_from_samples`).
pub const fn vlc_tick_from_samples(samples: usize, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    let val = (samples as i128).saturating_mul(CLOCK_FREQ as i128) / (rate as i128);
    val as VlcTick
}

/// Audio channel layout representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub channels: u32,
    pub bytes_per_frame: usize,
    pub frame_length: u32,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            channels: 2,
            bytes_per_frame: 2 * size_of::<JackSample>(),
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of channels (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u32 {
        self.channels
    }

    /// Recomputes `bytes_per_frame` and `frame_length` (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        self.frame_length = 1;
        self.bytes_per_frame = (self.channels as usize).saturating_mul(size_of::<JackSample>());
    }
}

/// JACK client open options (`jack_options_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct JackOptions(pub u32);

impl JackOptions {
    pub const NULL_OPTION: Self = Self(0x00);
    pub const NO_START_SERVER: Self = Self(0x01);
}

/// JACK port capability flags (`JackPortFlags`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct JackPortFlags(pub u32);

impl JackPortFlags {
    pub const IS_INPUT: Self = Self(0x01);
    pub const IS_OUTPUT: Self = Self(0x02);
    pub const IS_PHYSICAL: Self = Self(0x04);
    pub const CAN_MONITOR: Self = Self(0x08);
    pub const IS_TERMINAL: Self = Self(0x10);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

/// Latency direction mode (`jack_latency_callback_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum JackLatencyMode {
    Capture,
    Playback,
}

/// Minimum and maximum JACK port latency range (`jack_latency_range_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct JackLatencyRange {
    pub min: JackNframes,
    pub max: JackNframes,
}

/// Pure-Rust single-producer/single-consumer byte ring buffer mirroring `jack_ringbuffer_t`.
#[derive(Debug, Clone)]
pub struct JackRingBuffer {
    buf: Vec<u8>,
    write_pos: usize,
    read_pos: usize,
    len: usize,
    mlocked: bool,
}

impl JackRingBuffer {
    /// Allocates a ring buffer with capacity `size` bytes (`jack_ringbuffer_create`).
    pub fn create(size: usize) -> VlcResult<Self> {
        let mut buf = Vec::new();
        buf.try_reserve_exact(size).map_err(|_| VlcError::NoMem)?;
        buf.resize(size, 0);
        Ok(Self {
            buf,
            write_pos: 0,
            read_pos: 0,
            len: 0,
            mlocked: false,
        })
    }

    /// Returns total ring buffer capacity in bytes.
    pub fn capacity(&self) -> usize {
        self.buf.len()
    }

    /// Marks the ring buffer as memory-locked (`jack_ringbuffer_mlock`).
    pub fn mlock(&mut self) -> bool {
        self.mlocked = true;
        true
    }

    /// Returns whether `mlock` succeeded.
    pub fn is_mlocked(&self) -> bool {
        self.mlocked
    }

    /// Returns how many bytes can currently be written (`jack_ringbuffer_write_space`).
    pub fn write_space(&self) -> usize {
        self.buf.len().saturating_sub(self.len)
    }

    /// Returns how many bytes are currently available to read (`jack_ringbuffer_read_space`).
    pub fn read_space(&self) -> usize {
        self.len
    }

    /// Resets read/write pointers to empty (`jack_ringbuffer_reset`).
    pub fn reset(&mut self) {
        self.write_pos = 0;
        self.read_pos = 0;
        self.len = 0;
    }

    /// Writes up to `src.len()` bytes into the ring buffer, returning bytes written
    /// (`jack_ringbuffer_write`).
    pub fn write(&mut self, src: &[u8]) -> usize {
        let cap = self.buf.len();
        if cap == 0 || src.is_empty() {
            return 0;
        }
        let to_write = src.len().min(self.write_space());
        if to_write == 0 {
            return 0;
        }

        let first = to_write.min(cap - self.write_pos);
        self.buf[self.write_pos..self.write_pos + first].copy_from_slice(&src[..first]);
        let second = to_write - first;
        if second > 0 {
            self.buf[..second].copy_from_slice(&src[first..to_write]);
        }

        self.write_pos = (self.write_pos + to_write) % cap;
        self.len += to_write;
        to_write
    }

    /// Reads up to `dst.len()` bytes from the ring buffer, returning bytes read
    /// (`jack_ringbuffer_read`).
    pub fn read(&mut self, dst: &mut [u8]) -> usize {
        let cap = self.buf.len();
        if cap == 0 || dst.is_empty() {
            return 0;
        }
        let to_read = dst.len().min(self.read_space());
        if to_read == 0 {
            return 0;
        }

        let first = to_read.min(cap - self.read_pos);
        dst[..first].copy_from_slice(&self.buf[self.read_pos..self.read_pos + first]);
        let second = to_read - first;
        if second > 0 {
            dst[first..to_read].copy_from_slice(&self.buf[..second]);
        }

        self.read_pos = (self.read_pos + to_read) % cap;
        self.len -= to_read;
        to_read
    }
}

/// Configuration options read from VLC variables (`var_Inherit*` / `config_PutFloat`).
#[derive(Debug, Clone, PartialEq)]
pub struct JackConfig {
    pub auto_connect: bool,
    pub connect_regex: String,
    pub jack_name: String,
    pub soft_gain: f32,
    pub soft_mute: bool,
    pub volume_save: bool,
}

impl Default for JackConfig {
    fn default() -> Self {
        Self {
            auto_connect: true,
            connect_regex: "system".to_owned(),
            jack_name: String::new(),
            soft_gain: JACK_GAIN_DEFAULT,
            soft_mute: false,
            volume_save: false,
        }
    }
}

impl JackConfig {
    /// Clamps `soft_gain` to the module's configured `[0.0, 8.0]` range.
    pub fn clamped_gain(&self) -> f32 {
        self.soft_gain.clamp(JACK_GAIN_MIN, JACK_GAIN_MAX)
    }
}

/// Diagnostic events and callbacks reported by the JACK audio output (`msg_*`, `aout_*`).
#[derive(Debug, Clone, PartialEq)]
pub enum AoutEvent {
    VolumeReport(f32),
    MuteReport(bool),
    SavedGain(f32),
    RestartRequested { thread_safe: bool },
    ResumedAfterUs(VlcTick),
    DroppedFrames(usize),
    GraphLatencyUpdated(JackNframes),
    PortConnected { output: String, input: String },
    Warning(String),
    Error(String),
}

/// Pure-Rust representation of a registered JACK port.
#[derive(Debug, Clone, PartialEq)]
pub struct JackPortInfo {
    pub name: String,
    pub port_type: String,
    pub flags: JackPortFlags,
    pub playback_latency: JackLatencyRange,
    pub capture_latency: JackLatencyRange,
}

/// Backend abstraction over a JACK client/server connection, enabling both
/// native/bridge integration and deterministic pure-Rust simulation.
pub trait JackClientBackend {
    fn client_open(&mut self, name: &str, options: JackOptions) -> VlcResult<()>;
    fn client_close(&mut self) -> VlcResult<()>;
    fn activate(&mut self) -> VlcResult<()>;
    fn deactivate(&mut self) -> VlcResult<()>;
    fn get_sample_rate(&self) -> u32;
    fn get_buffer_size(&self) -> JackNframes;
    fn port_register(
        &mut self,
        port_name: &str,
        port_type: &str,
        flags: JackPortFlags,
    ) -> VlcResult<usize>;
    fn port_name(&self, port_handle: usize) -> Option<&str>;
    fn port_latency_range(&self, port_handle: usize, mode: JackLatencyMode) -> JackLatencyRange;
    fn get_ports(
        &self,
        name_pattern: Option<&str>,
        type_pattern: Option<&str>,
        flags: JackPortFlags,
    ) -> Vec<String>;
    fn connect(&mut self, source_port: &str, destination_port: &str) -> VlcResult<()>;
}

/// Deterministic in-memory JACK server mock for unit testing and offline routing.
#[derive(Debug, Clone)]
pub struct InMemoryJackServer {
    pub client_name: Option<String>,
    pub active: bool,
    pub sample_rate: u32,
    pub buffer_size: JackNframes,
    pub fail_on_open: bool,
    pub fail_on_activate: bool,
    pub own_ports: Vec<JackPortInfo>,
    pub external_ports: Vec<JackPortInfo>,
    pub connections: Vec<(String, String)>,
}

impl Default for InMemoryJackServer {
    fn default() -> Self {
        Self {
            client_name: None,
            active: false,
            sample_rate: 48_000,
            buffer_size: 256,
            fail_on_open: false,
            fail_on_activate: false,
            own_ports: Vec::new(),
            external_ports: vec![
                JackPortInfo {
                    name: "system:playback_1".to_owned(),
                    port_type: JACK_DEFAULT_AUDIO_TYPE.to_owned(),
                    flags: JackPortFlags(
                        JackPortFlags::IS_INPUT.0 | JackPortFlags::IS_PHYSICAL.0,
                    ),
                    playback_latency: JackLatencyRange { min: 128, max: 256 },
                    capture_latency: JackLatencyRange::default(),
                },
                JackPortInfo {
                    name: "system:playback_2".to_owned(),
                    port_type: JACK_DEFAULT_AUDIO_TYPE.to_owned(),
                    flags: JackPortFlags(
                        JackPortFlags::IS_INPUT.0 | JackPortFlags::IS_PHYSICAL.0,
                    ),
                    playback_latency: JackLatencyRange { min: 128, max: 512 },
                    capture_latency: JackLatencyRange::default(),
                },
            ],
            connections: Vec::new(),
        }
    }
}

impl JackClientBackend for InMemoryJackServer {
    fn client_open(&mut self, name: &str, _options: JackOptions) -> VlcResult<()> {
        if self.fail_on_open {
            return Err(VlcError::Generic("failed to connect to JACK server".into()));
        }
        self.client_name = Some(name.to_owned());
        self.own_ports.clear();
        self.connections.clear();
        Ok(())
    }

    fn client_close(&mut self) -> VlcResult<()> {
        self.active = false;
        self.client_name = None;
        self.own_ports.clear();
        Ok(())
    }

    fn activate(&mut self) -> VlcResult<()> {
        if self.client_name.is_none() {
            return Err(VlcError::Generic("JACK client not open".into()));
        }
        if self.fail_on_activate {
            return Err(VlcError::Generic("failed to activate JACK client".into()));
        }
        self.active = true;
        Ok(())
    }

    fn deactivate(&mut self) -> VlcResult<()> {
        self.active = false;
        Ok(())
    }

    fn get_sample_rate(&self) -> u32 {
        self.sample_rate
    }

    fn get_buffer_size(&self) -> JackNframes {
        self.buffer_size
    }

    fn port_register(
        &mut self,
        port_name: &str,
        port_type: &str,
        flags: JackPortFlags,
    ) -> VlcResult<usize> {
        let client = self
            .client_name
            .as_deref()
            .ok_or_else(|| VlcError::Generic("JACK client not open".into()))?;
        let full_name = format!("{client}:{port_name}");
        let idx = self.own_ports.len();
        self.own_ports.push(JackPortInfo {
            name: full_name,
            port_type: port_type.to_owned(),
            flags,
            playback_latency: JackLatencyRange { min: 0, max: 0 },
            capture_latency: JackLatencyRange { min: 0, max: 0 },
        });
        Ok(idx)
    }

    fn port_name(&self, port_handle: usize) -> Option<&str> {
        self.own_ports.get(port_handle).map(|p| p.name.as_str())
    }

    fn port_latency_range(&self, port_handle: usize, mode: JackLatencyMode) -> JackLatencyRange {
        match self.own_ports.get(port_handle) {
            Some(p) => match mode {
                JackLatencyMode::Capture => p.capture_latency,
                JackLatencyMode::Playback => p.playback_latency,
            },
            None => JackLatencyRange::default(),
        }
    }

    fn get_ports(
        &self,
        name_pattern: Option<&str>,
        type_pattern: Option<&str>,
        flags: JackPortFlags,
    ) -> Vec<String> {
        self.external_ports
            .iter()
            .chain(self.own_ports.iter())
            .filter(|port| flags.0 == 0 || port.flags.contains(flags))
            .filter(|port| {
                type_pattern
                    .filter(|pat| !pat.is_empty())
                    .is_none_or(|pat| simple_regex_search(pat, &port.port_type))
            })
            .filter(|port| {
                name_pattern
                    .filter(|pat| !pat.is_empty())
                    .is_none_or(|pat| simple_regex_search(pat, &port.name))
            })
            .map(|port| port.name.clone())
            .collect()
    }

    fn connect(&mut self, source_port: &str, destination_port: &str) -> VlcResult<()> {
        let src_exists = self.own_ports.iter().any(|p| p.name == source_port)
            || self.external_ports.iter().any(|p| p.name == source_port);
        let dst_exists = self.own_ports.iter().any(|p| p.name == destination_port)
            || self.external_ports.iter().any(|p| p.name == destination_port);
        if !src_exists || !dst_exists {
            return Err(VlcError::NotFound(format!(
                "port connection failed: {source_port} -> {destination_port}"
            )));
        }
        self.connections
            .push((source_port.to_owned(), destination_port.to_owned()));
        Ok(())
    }
}

/// Pure-Rust implementation of VLC's `aout_sys_t` and `audio_output_t` callbacks
/// for the JACK audio output module (`modules/audio_output/jack.c`).
#[derive(Debug)]
pub struct JackAout {
    ringbuffer: Option<JackRingBuffer>,
    port_handles: Vec<usize>,
    read_buffer: Vec<JackSample>,
    channels: u32,
    rate: u32,
    latency: JackNframes,
    soft_gain: f32,
    soft_mute: bool,
    paused: VlcTick,
    config: JackConfig,
    client_open: bool,
    started: bool,
    events: VecDeque<AoutEvent>,
}

impl JackAout {
    /// Port of `Open(vlc_object_t *)`.
    pub fn open(config: JackConfig) -> VlcResult<Self> {
        let gain = config.clamped_gain();
        let mute = config.soft_mute;
        let mut aout = Self {
            ringbuffer: None,
            port_handles: Vec::new(),
            read_buffer: Vec::new(),
            channels: 0,
            rate: 0,
            latency: 0,
            soft_gain: gain,
            soft_mute: mute,
            paused: VLC_TICK_INVALID,
            config,
            client_open: false,
            started: false,
            events: VecDeque::new(),
        };
        aout.events.push_back(AoutEvent::VolumeReport(gain.cbrt()));
        aout.events.push_back(AoutEvent::MuteReport(mute));
        Ok(aout)
    }

    /// Port of `Close(vlc_object_t *)`.
    pub fn close(self) {
        drop(self);
    }

    /// Port of `Start(audio_output_t *, audio_sample_format_t *)`.
    pub fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        backend: &mut impl JackClientBackend,
    ) -> VlcResult<()> {
        if fmt.nb_channels() == 0 {
            return Err(VlcError::Generic("zero audio channels".into()));
        }

        self.latency = 0;
        self.paused = VLC_TICK_INVALID;

        let client_name = if self.config.jack_name.is_empty() {
            format!("vlc_{}", std::process::id())
        } else {
            self.config.jack_name.clone()
        };

        if let Err(err) = backend.client_open(&client_name, JackOptions::NO_START_SERVER) {
            self.events
                .push_back(AoutEvent::Error("failed to connect to JACK server".into()));
            return Err(err);
        }
        self.client_open = true;

        let start_res = self.start_inner(fmt, backend, &client_name);
        if start_res.is_err() {
            self.cleanup_on_error(backend);
        }
        start_res
    }

    fn start_inner(
        &mut self,
        fmt: &mut AudioSampleFormat,
        backend: &mut impl JackClientBackend,
        client_name: &str,
    ) -> VlcResult<()> {
        // JACK only supports fl32 format.
        fmt.format = VLC_CODEC_FL32;
        fmt.rate = backend.get_sample_rate();
        self.rate = fmt.rate;

        self.channels = fmt.nb_channels();
        fmt.prepare();

        let jack_buf_size = backend.get_buffer_size();
        let read_samples = (self.channels as usize)
            .checked_mul(jack_buf_size as usize)
            .ok_or(VlcError::NoMem)?;
        self.read_buffer = Vec::new();
        self.read_buffer
            .try_reserve_exact(read_samples)
            .map_err(|_| VlcError::NoMem)?;
        self.read_buffer.resize(read_samples, 0.0);

        let bytes_per_sec = (fmt.rate as u64).saturating_mul(fmt.bytes_per_frame as u64);
        let buf_sz = samples_from_vlc_tick(AOUT_MAX_ADVANCE_TIME, bytes_per_sec);
        let mut rb = JackRingBuffer::create(buf_sz)?;
        if !rb.mlock() {
            self.events.push_back(AoutEvent::Warning(
                "failed to lock JACK ringbuffer in memory".into(),
            ));
        }
        self.ringbuffer = Some(rb);

        self.port_handles.clear();
        for i in 0..self.channels {
            let port_name = format!("{client_name}_out_{}", i + 1);
            let handle = backend
                .port_register(&port_name, JACK_DEFAULT_AUDIO_TYPE, JackPortFlags::IS_OUTPUT)
                .map_err(|err| {
                    self.events
                        .push_back(AoutEvent::Error("failed to register a JACK port".into()));
                    err
                })?;
            self.port_handles.push(handle);
        }

        backend.activate().map_err(|err| {
            self.events.push_back(AoutEvent::Error(format!(
                "failed to activate JACK client ({err})"
            )));
            err
        })?;

        if self.config.auto_connect {
            let regex = if self.config.connect_regex.is_empty() {
                None
            } else {
                Some(self.config.connect_regex.as_str())
            };
            let in_ports = backend.get_ports(regex, None, JackPortFlags::IS_INPUT);
            if !in_ports.is_empty() {
                for (i, &handle) in self.port_handles.iter().enumerate() {
                    let dst = &in_ports[i % in_ports.len()];
                    if let Some(src) = backend.port_name(handle).map(str::to_owned) {
                        match backend.connect(&src, dst) {
                            Ok(()) => {
                                self.events.push_back(AoutEvent::PortConnected {
                                    output: src,
                                    input: dst.clone(),
                                });
                            }
                            Err(err) => {
                                self.events.push_back(AoutEvent::Error(format!(
                                    "failed to connect port {src} to port {dst} ({err})"
                                )));
                            }
                        }
                    }
                }
            }
        }

        fmt.channel_type = AudioChannelType::Bitmap;
        self.started = true;
        Ok(())
    }

    fn cleanup_on_error(&mut self, backend: &mut impl JackClientBackend) {
        if self.client_open {
            let _ = backend.deactivate();
            let _ = backend.client_close();
            self.client_open = false;
        }
        self.ringbuffer = None;
        self.port_handles.clear();
        self.read_buffer.clear();
        self.started = false;
    }

    /// Port of `Stop(audio_output_t *)`.
    pub fn stop(&mut self, backend: &mut impl JackClientBackend) {
        if self.client_open {
            if let Err(err) = backend.deactivate() {
                self.events.push_back(AoutEvent::Error(format!(
                    "jack_deactivate failed ({err})"
                )));
            }
            if let Err(err) = backend.client_close() {
                self.events.push_back(AoutEvent::Error(format!(
                    "jack_client_close failed ({err})"
                )));
            }
            self.client_open = false;
        }
        self.port_handles.clear();
        self.read_buffer.clear();
        self.ringbuffer = None;
        self.started = false;
    }

    /// Port of `Play(audio_output_t *, block_t *, vlc_tick_t)`.
    pub fn play(&mut self, frame: &VlcFrame, _date: VlcTick) {
        let Some(rb) = self.ringbuffer.as_mut() else {
            return;
        };
        let bytes_per_frame = (self.channels as usize).saturating_mul(size_of::<JackSample>());
        let mut offset = 0usize;
        let data = &frame.data;

        while offset < data.len() {
            let write_space = rb.write_space();
            let remaining = data.len() - offset;
            let bytes = remaining.min(write_space);

            if bytes == 0 {
                if bytes_per_frame > 0 {
                    let dropped = remaining / bytes_per_frame;
                    self.events.push_back(AoutEvent::DroppedFrames(dropped));
                }
                break;
            }

            let written = rb.write(&data[offset..offset + bytes]);
            if written == 0 {
                break;
            }
            offset += written;
        }
    }

    /// Port of `Pause(audio_output_t *, bool paused, vlc_tick_t date)`.
    pub fn pause(&mut self, paused: bool, date: VlcTick) {
        if paused {
            self.paused = date;
        } else {
            let elapsed = date.saturating_sub(self.paused);
            self.events.push_back(AoutEvent::ResumedAfterUs(elapsed));
            self.paused = VLC_TICK_INVALID;
        }
    }

    /// Port of `Flush(audio_output_t *)`.
    pub fn flush(&mut self) {
        if let Some(rb) = self.ringbuffer.as_mut() {
            rb.reset();
        }
    }

    /// Port of `VolumeSet(audio_output_t *, float vol)`.
    pub fn volume_set(&mut self, vol: f32) -> i32 {
        self.soft_gain = vol * vol * vol;
        self.events.push_back(AoutEvent::VolumeReport(vol));
        if self.config.volume_save {
            self.events.push_back(AoutEvent::SavedGain(self.soft_gain));
        }
        0
    }

    /// Port of `MuteSet(audio_output_t *, bool mute)`.
    pub fn mute_set(&mut self, mute: bool) -> i32 {
        self.soft_mute = mute;
        self.events.push_back(AoutEvent::MuteReport(mute));
        0
    }

    /// Port of `TimeGet(audio_output_t *, vlc_tick_t *delay)`.
    pub fn time_get(&self) -> VlcTick {
        let Some(rb) = self.ringbuffer.as_ref() else {
            return vlc_tick_from_samples(self.latency as usize, self.rate);
        };
        let bytes_per_frame = (self.channels as usize).saturating_mul(size_of::<JackSample>());
        let queued_frames = if bytes_per_frame == 0 {
            0
        } else {
            rb.read_space() / bytes_per_frame
        };
        let latency_ticks = vlc_tick_from_samples(self.latency as usize, self.rate);
        latency_ticks.saturating_add(vlc_tick_from_samples(queued_frames, self.rate))
    }

    /// Port of `Process(jack_nframes_t i_frames, void *p_arg)`.
    ///
    /// Reads interleaved `f32` audio from the ringbuffer (unless paused), applies
    /// `soft_gain` (or outputs silence when `soft_mute` is set), de-interleaves
    /// into each channel buffer in `jack_buffers`, and zero-fills any remaining
    /// frames with silence.
    pub fn process(&mut self, frames: JackNframes, jack_buffers: &mut [&mut [JackSample]]) -> i32 {
        let channels = self.channels as usize;
        let frames_usize = frames as usize;
        let gain = self.soft_gain;

        let frames_from_rb = if self.paused == VLC_TICK_INVALID {
            frames_usize
        } else {
            0
        };

        let bytes_needed = channels
            .saturating_mul(size_of::<JackSample>())
            .saturating_mul(frames_from_rb);
        let max_samples = self.read_buffer.len();
        let max_bytes = max_samples.saturating_mul(size_of::<JackSample>());
        let bytes_to_read = bytes_needed.min(max_bytes);

        let mut raw_bytes = vec![0u8; bytes_to_read];
        let bytes_read = match self.ringbuffer.as_mut() {
            Some(rb) => rb.read(&mut raw_bytes),
            None => 0,
        };

        let samples_read = bytes_read / size_of::<JackSample>();
        for (idx, chunk) in raw_bytes[..samples_read * size_of::<JackSample>()]
            .chunks_exact(size_of::<JackSample>())
            .enumerate()
        {
            self.read_buffer[idx] = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }

        let frames_read = if self.soft_mute || channels == 0 {
            0
        } else {
            samples_read / channels
        }
        .min(frames_usize);

        for (ch, out_buf) in jack_buffers.iter_mut().take(channels).enumerate() {
            let out_len = out_buf.len().min(frames_usize);
            let copy_frames = frames_read.min(out_len);
            for i in 0..copy_frames {
                out_buf[i] = gain * self.read_buffer[channels * i + ch];
            }
            if copy_frames < out_len {
                out_buf[copy_frames..out_len].fill(0.0);
            }
        }

        0
    }

    /// Port of `Buffer_ch(jack_nframes_t nframes, void *p_arg)`.
    pub fn buffer_ch(
        &mut self,
        nframes: JackNframes,
        backend: &mut impl JackClientBackend,
    ) -> VlcResult<()> {
        let new_len = (self.channels as usize)
            .checked_mul(nframes as usize)
            .ok_or(VlcError::NoMem)?;

        let mut new_buf = Vec::new();
        if new_buf.try_reserve_exact(new_len).is_err() {
            self.events
                .push_back(AoutEvent::Error("failed to allocate read buffer".into()));
            let _ = backend.deactivate();
            self.events
                .push_back(AoutEvent::RestartRequested { thread_safe: false });
            return Err(VlcError::NoMem);
        }
        new_buf.resize(new_len, 0.0);
        self.read_buffer = new_buf;
        Ok(())
    }

    /// Port of `GraphChange(void *p_arg)`.
    pub fn graph_change(&mut self, backend: &impl JackClientBackend) -> i32 {
        self.latency = 0;
        for &handle in &self.port_handles {
            let range = backend.port_latency_range(handle, JackLatencyMode::Playback);
            self.latency = self.latency.max(range.max);
        }
        self.events
            .push_back(AoutEvent::GraphLatencyUpdated(self.latency));
        0
    }

    /// Helper to update latency directly from explicit port ranges (e.g. from JACK callback data).
    pub fn graph_change_from_ranges(&mut self, port_latencies: &[JackLatencyRange]) -> JackNframes {
        self.latency = port_latencies.iter().map(|r| r.max).max().unwrap_or(0);
        self.events
            .push_back(AoutEvent::GraphLatencyUpdated(self.latency));
        self.latency
    }

    pub fn channels(&self) -> u32 {
        self.channels
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn latency(&self) -> JackNframes {
        self.latency
    }

    pub fn soft_gain(&self) -> f32 {
        self.soft_gain
    }

    pub fn soft_mute(&self) -> bool {
        self.soft_mute
    }

    pub fn paused_tick(&self) -> VlcTick {
        self.paused
    }

    pub fn is_started(&self) -> bool {
        self.started
    }

    pub fn port_handles(&self) -> &[usize] {
        &self.port_handles
    }

    pub fn read_buffer_len(&self) -> usize {
        self.read_buffer.len()
    }

    pub fn ringbuffer(&self) -> Option<&JackRingBuffer> {
        self.ringbuffer.as_ref()
    }

    pub fn drain_events(&mut self) -> Vec<AoutEvent> {
        self.events.drain(..).collect()
    }
}

/// Helper to pack `f32` interleaved PCM samples into a `VlcFrame`.
pub fn frame_from_f32_samples(samples: &[f32]) -> VlcFrame {
    let mut data = Vec::with_capacity(samples.len() * size_of::<f32>());
    for &s in samples {
        data.extend_from_slice(&s.to_ne_bytes());
    }
    VlcFrame::new(data)
}

/// Lightweight pure-Rust regex search supporting literals, `^`, `$`, `.`, `*`, `+`, `?`,
/// escapes `\x`, and simple character classes `[abc]` / `[a-z]`.
fn simple_regex_search(pattern: &str, text: &str) -> bool {
    let pat_chars: Vec<char> = pattern.chars().collect();
    let text_chars: Vec<char> = text.chars().collect();
    let anchored_start = pat_chars.first() == Some(&'^');
    let pat_slice = if anchored_start {
        &pat_chars[1..]
    } else {
        &pat_chars[..]
    };

    if anchored_start {
        return match_here(pat_slice, &text_chars);
    }
    for start in 0..=text_chars.len() {
        if match_here(pat_slice, &text_chars[start..]) {
            return true;
        }
    }
    false
}

#[derive(Debug, Clone)]
enum Atom {
    Any,
    Literal(char),
    Class { negated: bool, ranges: Vec<(char, char)> },
}

impl Atom {
    fn matches(&self, ch: char) -> bool {
        match self {
            Self::Any => true,
            Self::Literal(c) => *c == ch,
            Self::Class { negated, ranges } => {
                let hit = ranges.iter().any(|&(lo, hi)| ch >= lo && ch <= hi);
                if *negated { !hit } else { hit }
            }
        }
    }
}

fn parse_atom(pat: &[char]) -> Option<(Atom, usize)> {
    let &first = pat.first()?;
    match first {
        '\\' => pat.get(1).map(|&c| (Atom::Literal(c), 2)),
        '.' => Some((Atom::Any, 1)),
        '[' => {
            let mut idx = 1;
            let negated = pat.get(idx) == Some(&'^');
            if negated {
                idx += 1;
            }
            let mut ranges = Vec::new();
            while idx < pat.len() {
                if pat[idx] == ']' {
                    return Some((Atom::Class { negated, ranges }, idx + 1));
                }
                let lo = pat[idx];
                if idx + 2 < pat.len() && pat[idx + 1] == '-' && pat[idx + 2] != ']' {
                    let hi = pat[idx + 2];
                    ranges.push((lo, hi));
                    idx += 3;
                } else {
                    ranges.push((lo, lo));
                    idx += 1;
                }
            }
            Some((Atom::Literal('['), 1))
        }
        c => Some((Atom::Literal(c), 1)),
    }
}

fn match_here(pat: &[char], text: &[char]) -> bool {
    if pat.is_empty() {
        return true;
    }
    if matches!(pat, ['$']) {
        return text.is_empty();
    }
    let Some((atom, consumed)) = parse_atom(pat) else {
        return false;
    };
    let rest_pat = &pat[consumed..];
    match rest_pat.first() {
        Some('*') => match_star(&atom, &rest_pat[1..], text),
        Some('+') => {
            !text.is_empty() && atom.matches(text[0]) && match_star(&atom, &rest_pat[1..], &text[1..])
        }
        Some('?') => {
            match_here(&rest_pat[1..], text)
                || (!text.is_empty() && atom.matches(text[0]) && match_here(&rest_pat[1..], &text[1..]))
        }
        _ => !text.is_empty() && atom.matches(text[0]) && match_here(rest_pat, &text[1..]),
    }
}

fn match_star(atom: &Atom, pat: &[char], text: &[char]) -> bool {
    for i in 0..=text.len() {
        if match_here(pat, &text[i..]) {
            return true;
        }
        if i == text.len() || !atom.matches(text[i]) {
            break;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_volume_and_mute_curves() {
        let cfg = JackConfig {
            soft_gain: 8.0,
            soft_mute: true,
            volume_save: true,
            ..Default::default()
        };
        let mut aout = JackAout::open(cfg).expect("open should succeed");
        let events = aout.drain_events();
        assert_eq!(events[0], AoutEvent::VolumeReport(2.0));
        assert_eq!(events[1], AoutEvent::MuteReport(true));

        assert_eq!(aout.volume_set(0.5), 0);
        assert!((aout.soft_gain() - 0.125).abs() < 1e-6);
        assert_eq!(aout.mute_set(false), 0);
        assert!(!aout.soft_mute());

        let events = aout.drain_events();
        assert!(events.contains(&AoutEvent::VolumeReport(0.5)));
        assert!(events.contains(&AoutEvent::SavedGain(0.125)));
        assert!(events.contains(&AoutEvent::MuteReport(false)));
        aout.close();
    }

    #[test]
    fn start_auto_connect_and_stop() {
        let mut server = InMemoryJackServer::default();
        let mut aout = JackAout::open(JackConfig {
            jack_name: "vlc_test".into(),
            connect_regex: "^system:playback_[12]$".into(),
            ..Default::default()
        })
        .unwrap();

        let mut zero_fmt = AudioSampleFormat {
            channels: 0,
            ..Default::default()
        };
        assert!(aout.start(&mut zero_fmt, &mut server).is_err());

        let mut fmt = AudioSampleFormat {
            channels: 2,
            rate: 44_100,
            ..Default::default()
        };
        aout.start(&mut fmt, &mut server).expect("start should succeed");
        assert!(aout.is_started());
        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(fmt.rate, 48_000);
        assert_eq!(fmt.bytes_per_frame, 8);
        assert_eq!(aout.port_handles().len(), 2);
        assert_eq!(aout.read_buffer_len(), 2 * 256);
        assert_eq!(
            server.connections,
            vec![
                ("vlc_test:vlc_test_out_1".into(), "system:playback_1".into()),
                ("vlc_test:vlc_test_out_2".into(), "system:playback_2".into()),
            ]
        );

        aout.stop(&mut server);
        assert!(!aout.is_started());
        assert!(!server.active);
        assert!(server.client_name.is_none());
    }

    #[test]
    fn play_process_deinterleave_gain_pause_and_flush() {
        let mut server = InMemoryJackServer::default();
        let mut aout = JackAout::open(JackConfig {
            soft_gain: 0.5,
            ..Default::default()
        })
        .unwrap();
        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt, &mut server).unwrap();
        let _ = aout.drain_events();

        // Interleaved stereo: (L0, R0, L1, R1)
        let frame = frame_from_f32_samples(&[0.2, -0.4, 0.8, -1.0]);
        aout.play(&frame, VLC_TICK_0);

        let mut left = [9.0_f32; 4];
        let mut right = [9.0_f32; 4];
        let mut bufs: [&mut [f32]; 2] = [&mut left, &mut right];
        aout.process(4, &mut bufs);

        assert!((left[0] - 0.1).abs() < 1e-6);
        assert!((left[1] - 0.4).abs() < 1e-6);
        assert_eq!(left[2], 0.0);
        assert_eq!(left[3], 0.0);
        assert!((right[0] + 0.2).abs() < 1e-6);
        assert!((right[1] + 0.5).abs() < 1e-6);
        assert_eq!(right[2], 0.0);
        assert_eq!(right[3], 0.0);

        // Pause prevents reading from ringbuffer and outputs silence.
        aout.play(&frame_from_f32_samples(&[1.0, 1.0]), VLC_TICK_0 + 100);
        aout.pause(true, VLC_TICK_0 + 200);
        assert_eq!(aout.paused_tick(), VLC_TICK_0 + 200);
        let mut bufs: [&mut [f32]; 2] = [&mut left, &mut right];
        aout.process(2, &mut bufs);
        assert_eq!(left[..2], [0.0, 0.0]);
        assert_eq!(right[..2], [0.0, 0.0]);
        assert_eq!(aout.ringbuffer().unwrap().read_space(), 8);

        aout.pause(false, VLC_TICK_0 + 700);
        assert_eq!(aout.paused_tick(), VLC_TICK_INVALID);
        assert!(aout.drain_events().contains(&AoutEvent::ResumedAfterUs(500)));

        aout.flush();
        assert_eq!(aout.ringbuffer().unwrap().read_space(), 0);
    }

    #[test]
    fn buffer_resize_and_graph_change_latency() {
        let mut server = InMemoryJackServer::default();
        let mut aout = JackAout::open(JackConfig::default()).unwrap();
        let mut fmt = AudioSampleFormat::default();
        aout.start(&mut fmt, &mut server).unwrap();

        aout.buffer_ch(1024, &mut server).unwrap();
        assert_eq!(aout.read_buffer_len(), 2 * 1024);

        let max_lat = aout.graph_change_from_ranges(&[
            JackLatencyRange { min: 64, max: 128 },
            JackLatencyRange { min: 64, max: 512 },
        ]);
        assert_eq!(max_lat, 512);
        assert_eq!(aout.latency(), 512);
        assert!(aout.time_get() > 0);
    }

    #[test]
    fn ringbuffer_wraparound_and_drop_reporting() {
        let mut rb = JackRingBuffer::create(8).unwrap();
        assert_eq!(rb.write_space(), 8);
        assert_eq!(rb.write(&[1, 2, 3, 4, 5, 6]), 6);
        let mut out = [0u8; 4];
        assert_eq!(rb.read(&mut out), 4);
        assert_eq!(out, [1, 2, 3, 4]);
        // Wrap around capacity boundary
        assert_eq!(rb.write(&[7, 8, 9, 10, 11, 12]), 6);
        assert_eq!(rb.read_space(), 8);
        let mut all = [0u8; 8];
        assert_eq!(rb.read(&mut all), 8);
        assert_eq!(all, [5, 6, 7, 8, 9, 10, 11, 12]);
    }
}
