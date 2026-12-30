//! Pure-Rust port of `videolan/vlc` `modules/audio_output/pipewire.c`.
//!
//! Upstream provenance:
//! - Source file: `modules/audio_output/pipewire.c` (PipeWire audio output plugin for VLC)
//! - Copyright (C) 2022 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! This module provides a 100% safe, self-contained Rust port of the VLC PipeWire
//! audio output plugin, including stream timing and latency tracking, startup
//! silence padding, queued audio buffer injection, draining/flushing/pausing,
//! cubic volume scaling with channel balance preservation, channel-map / IEC958
//! passthrough negotiation, and PipeWire registry node hotplug tracking.

use std::collections::{BTreeMap, VecDeque};
use std::fmt;

use crate::prelude::*;

// ---------------------------------------------------------------------------
// Module metadata & PipeWire / SPA constants
// ---------------------------------------------------------------------------

pub const PIPEWIRE_SHORTNAME: &str = "PipeWire";
pub const PIPEWIRE_DESCRIPTION: &str = "PipeWire audio output";
pub const PIPEWIRE_CAPABILITY: &str = "audio output";
pub const PIPEWIRE_PRIORITY: i32 = 200;
pub const PIPEWIRE_SHORTCUTS: [&str; 2] = ["pipewire", "pw"];

pub const PW_KEY_MEDIA_TYPE: &str = "media.type";
pub const PW_KEY_MEDIA_CATEGORY: &str = "media.category";
pub const PW_KEY_MEDIA_ROLE: &str = "media.role";
pub const PW_KEY_NODE_LATENCY: &str = "node.latency";
pub const PW_KEY_TARGET_OBJECT: &str = "target.object";
pub const PW_KEY_OBJECT_SERIAL: &str = "object.serial";
pub const PW_KEY_MEDIA_CLASS: &str = "media.class";
pub const PW_KEY_NODE_DESCRIPTION: &str = "node.description";
pub const PW_TYPE_INTERFACE_NODE: &str = "PipeWire:Interface:Node";

pub const SPA_ID_INVALID: u64 = u32::MAX as u64;
pub const SPA_AUDIO_MAX_CHANNELS: usize = 64;

/// `AOUT_MAX_PTS_ADVANCE` = 40 ms (`AOUT_MIN_PREPARE_TIME` in `vlc_aout.h`).
pub const AOUT_MIN_PREPARE_TIME: VlcTick = vlc_tick_from_ms(40);

// ---------------------------------------------------------------------------
// VLC audio FourCCs & channel layout masks (`vlc_fourcc.h`, `vlc_es.h`, `vlc_aout.h`)
// ---------------------------------------------------------------------------

pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");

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

pub const AOUT_CHANS_2_0: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// VLC WG4 channel order (`pi_vlc_chan_order_wg4` in `vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [u16; 15] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
];

// ---------------------------------------------------------------------------
// Tick / sample conversion helpers (`vlc_tick.h`)
// ---------------------------------------------------------------------------

#[inline]
pub fn vlc_tick_from_ns(ns: i64) -> VlcTick {
    ns / (1_000_000_000 / CLOCK_FREQ)
}

#[inline]
pub fn vlc_tick_from_samples(samples: i64, samp_rate: u32) -> VlcTick {
    if samp_rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as i128 * samples as i128) / samp_rate as i128) as VlcTick
}

#[inline]
pub fn samples_from_vlc_tick(t: VlcTick, samp_rate: u32) -> i64 {
    ((t as i128 * samp_rate as i128) / CLOCK_FREQ as i128) as i64
}

#[inline]
pub fn vlc_tick_from_frac(num: i64, den: i64) -> VlcTick {
    if den == 0 {
        return 0;
    }
    let quot = num / den;
    let rem = num % den;
    vlc_tick_from_sec(quot) + (((CLOCK_FREQ as i128 * rem as i128) / den as i128) as VlcTick)
}

/// Parses an unsigned 64-bit integer with optional radix 0 auto-detection
/// (`spa_atou64` semantics for `0x` hex, `0` octal, or decimal).
pub fn spa_atou64(input: Option<&str>, base: u32) -> Option<u64> {
    let s = input?.trim();
    if s.is_empty() || s.starts_with('-') || s.starts_with('+') {
        return None;
    }
    let (radix, digits) = match base {
        0 => {
            if let Some(rest) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
                (16, rest)
            } else if s.len() > 1 && s.starts_with('0') {
                (8, &s[1..])
            } else {
                (10, s)
            }
        }
        2..=36 => (base, s),
        _ => return None,
    };
    if digits.is_empty() {
        return None;
    }
    u64::from_str_radix(digits, radix).ok()
}

// ---------------------------------------------------------------------------
// SPA / PipeWire types
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpaAudioFormat {
    F64,
    F32,
    S32,
    S16,
    U8,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpaAudioIec958Codec {
    Pcm,
    Ac3,
    Eac3,
    Dts,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpaAudioChannel {
    Fl,
    Fr,
    Sl,
    Sr,
    Rl,
    Rr,
    Rc,
    Flc,
    Frc,
    Fc,
    Lfe,
    Tc,
    Tfc,
    Tfl,
    Tfr,
    Aux(usize),
}

pub const WG4_TO_SPA_CHANNEL: [SpaAudioChannel; 15] = [
    SpaAudioChannel::Fl,
    SpaAudioChannel::Fr,
    SpaAudioChannel::Sl,
    SpaAudioChannel::Sr,
    SpaAudioChannel::Rl,
    SpaAudioChannel::Rr,
    SpaAudioChannel::Rc,
    SpaAudioChannel::Flc,
    SpaAudioChannel::Frc,
    SpaAudioChannel::Fc,
    SpaAudioChannel::Lfe,
    SpaAudioChannel::Tc,
    SpaAudioChannel::Tfc,
    SpaAudioChannel::Tfl,
    SpaAudioChannel::Tfr,
];

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SpaAudioInfoRaw {
    pub format: SpaAudioFormat,
    pub rate: u32,
    pub channels: u32,
    pub position: Vec<SpaAudioChannel>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SpaAudioInfoIec958 {
    pub rate: u32,
    pub codec: SpaAudioIec958Codec,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub enum StreamFormatParams {
    Raw(SpaAudioInfoRaw),
    Iec958(SpaAudioInfoIec958),
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: usize,
    pub frame_length: usize,
    pub channels: u8,
}

impl AudioSampleFormat {
    pub fn new(format: VlcFourcc, rate: u32, physical_channels: u16, channels: u8, bytes_per_frame: usize) -> Self {
        Self {
            format,
            rate,
            physical_channels,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame,
            frame_length: 1,
            channels,
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PwStreamState {
    Error,
    Unconnected,
    Connecting,
    Paused,
    Streaming,
}

impl PwStreamState {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Unconnected => "unconnected",
            Self::Connecting => "connecting",
            Self::Paused => "paused",
            Self::Streaming => "streaming",
        }
    }
}

impl fmt::Display for PwStreamState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PwStreamFlags(pub u32);

impl PwStreamFlags {
    pub const NONE: Self = Self(0);
    pub const AUTOCONNECT: Self = Self(1 << 0);
    pub const MAP_BUFFERS: Self = Self(1 << 1);
    pub const EXCLUSIVE: Self = Self(1 << 2);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum SpaPropId {
    Mute,
    ChannelVolumes,
    Other(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct PwStreamControl {
    pub id: SpaPropId,
    pub name: String,
    pub values: Vec<f32>,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PwTime {
    pub now_ns: i64,
    pub rate: VlcRational,
    pub delay: i64,
    pub buffered: isize,
    pub queued: isize,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct PwBuffer {
    pub data: Vec<u8>,
    pub maxsize: usize,
    pub offset: usize,
    pub stride: usize,
    pub size_bytes: usize,
    pub size_frames: usize,
}

impl PwBuffer {
    pub fn new(maxsize: usize) -> Self {
        Self {
            data: vec![0u8; maxsize],
            maxsize,
            offset: 0,
            stride: 0,
            size_bytes: 0,
            size_frames: 0,
        }
    }
}

#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct PwProperties {
    entries: BTreeMap<String, String>,
}

impl PwProperties {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.entries.insert(key.into(), value.into());
    }

    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(|s| s.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.entries.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

// ---------------------------------------------------------------------------
// VLC Audio Output events & PipeWire context/stream backend traits
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum PwLogLevel {
    Error,
    Warn,
    Debug,
}

/// Callback sink corresponding to `struct vlc_audio_output_events`.
pub trait AoutEvents {
    fn timing_report(&mut self, system_ts: VlcTick, audio_pts: VlcTick);
    fn drained_report(&mut self);
    fn volume_report(&mut self, volume: f32);
    fn mute_report(&mut self, mute: bool);
    fn policy_report(&mut self, cork: bool);
    fn device_report(&mut self, id: &str);
    fn hotplug_report(&mut self, id: &str, name: Option<&str>);
}

/// PipeWire context operations corresponding to `vlc_pipewire.h`.
pub trait PwContext {
    fn log(&mut self, level: PwLogLevel, message: &str);
    fn signal(&mut self);
    fn wait_until_ready(&mut self, backend: &mut dyn PwStreamBackend, passthrough: bool) -> PwStreamState;
}

/// PipeWire stream operations corresponding to `<pipewire/stream.h>`.
pub trait PwStreamBackend {
    fn stream_get_nsec(&self) -> i64;
    fn stream_get_time_n(&self) -> Option<PwTime>;
    fn stream_dequeue_buffer(&mut self) -> Option<PwBuffer>;
    fn stream_queue_buffer(&mut self, buffer: PwBuffer);
    fn stream_flush(&mut self, drain: bool);
    fn stream_set_active(&mut self, active: bool);
    fn stream_get_state(&self) -> PwStreamState;
    fn stream_get_control(&self, id: SpaPropId) -> Option<PwStreamControl>;
    fn stream_set_control(&mut self, id: SpaPropId, values: &[f32]);
    fn stream_update_properties(&mut self, props: &PwProperties);
    fn stream_connect(&mut self, params: &StreamFormatParams, flags: PwStreamFlags);
    fn stream_disconnect(&mut self);
}

// ---------------------------------------------------------------------------
// Stream implementation (`struct vlc_pw_stream`)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
struct QueuedFrame {
    frame: VlcFrame,
    offset: usize,
}

impl QueuedFrame {
    fn remaining(&self) -> usize {
        self.frame.data.len().saturating_sub(self.offset)
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct StreamTiming {
    pub pts: VlcTick,
    pub frames: isize,
    pub rate: u32,
    pub injected: u64,
    pub next_update: VlcTick,
}

/// Port of `struct vlc_pw_stream`.
pub struct VlcPwStream<B: PwStreamBackend> {
    pub backend: B,
    pub stride: usize,
    queue: VecDeque<QueuedFrame>,
    queued_size: usize,
    pub time: StreamTiming,
    pub start: VlcTick,
    pub first_pts: VlcTick,
    pub starting: bool,
    pub draining: bool,
    pub error: bool,
}

impl<B: PwStreamBackend> VlcPwStream<B> {
    pub fn new(backend: B, stride: usize, rate: u32) -> Self {
        Self {
            backend,
            stride,
            queue: VecDeque::new(),
            queued_size: 0,
            time: StreamTiming {
                pts: VLC_TICK_INVALID,
                frames: 0,
                rate,
                injected: 0,
                next_update: VLC_TICK_INVALID,
            },
            start: VLC_TICK_INVALID,
            first_pts: VLC_TICK_INVALID,
            starting: false,
            draining: false,
            error: false,
        }
    }

    pub fn queued_bytes(&self) -> usize {
        self.queued_size
    }

    pub fn queued_frame_count(&self) -> usize {
        self.queue.len()
    }

    /// `stream_control_info` callback.
    pub fn control_info(
        &self,
        ctx: &mut dyn PwContext,
        events: &mut dyn AoutEvents,
        control: &PwStreamControl,
    ) {
        let id_num = match control.id {
            SpaPropId::Mute => 0x10002,
            SpaPropId::ChannelVolumes => 0x10003,
            SpaPropId::Other(v) => v,
        };
        ctx.log(PwLogLevel::Debug, &format!("control {} {}", id_num, control.name));

        match control.id {
            SpaPropId::Mute => {
                let muted = control.values.first().copied().unwrap_or(0.0) != 0.0;
                events.mute_report(muted);
            }
            SpaPropId::ChannelVolumes => {
                let mut vol = 0.0f32;
                for &v in &control.values {
                    vol = vol.max(v);
                }
                // Cubic root as the reciprocal mapping of set_volume()'s
                events.volume_report(vol.cbrt());
            }
            SpaPropId::Other(_) => {}
        }
    }

    /// `stream_state_changed` callback.
    pub fn state_changed(
        &mut self,
        ctx: &mut dyn PwContext,
        old: PwStreamState,
        state: PwStreamState,
        err: Option<&str>,
    ) {
        if state == PwStreamState::Error {
            ctx.log(
                PwLogLevel::Error,
                &format!("stream error: {}", err.unwrap_or("unknown")),
            );
            self.error = true;
        } else {
            ctx.log(PwLogLevel::Debug, &format!("stream {}", state.as_str()));
        }
        if old != state {
            ctx.signal();
        }
    }

    /// `stream_update_latency` helper.
    pub fn update_latency(&mut self) -> Result<VlcTick, VlcTick> {
        let now = vlc_tick_from_ns(self.backend.stream_get_nsec());
        let Some(ts) = self.backend.stream_get_time_n() else {
            return Err(now);
        };
        if ts.rate.den == 0 {
            return Err(now);
        }

        let mut pts = vlc_tick_from_ns(ts.now_ns);
        let delay_num = (ts.delay as i128).saturating_mul(ts.rate.num as i128);
        let den = ts.rate.den as i128;
        let quot = (delay_num / den) as i64;
        let rem = (delay_num % den) as i64;
        pts += vlc_tick_from_sec(quot)
            + (((CLOCK_FREQ as i128 * rem as i128) / den) as VlcTick);

        self.time.pts = pts;
        self.time.frames = ts.buffered + ts.queued;
        Ok(now)
    }

    /// `stream_process` callback.
    pub fn process(&mut self, ctx: &mut dyn PwContext, events: &mut dyn AoutEvents) {
        let (now, latency_ok) = match self.update_latency() {
            Ok(n) => (n, true),
            Err(n) => (n, false),
        };

        if let Some(mut buf) = self.backend.stream_dequeue_buffer() {
            let stride = self.stride.max(1);
            let frame_room = buf.maxsize / stride;
            let mut room = frame_room * stride;
            let mut dst = 0usize;

            buf.offset = 0;
            buf.stride = stride;
            buf.size_bytes = 0;

            // Adjust start time
            if self.starting {
                let pts = if latency_ok { self.time.pts } else { now };
                let gap = self.start - pts;
                let span = vlc_tick_from_samples(frame_room as i64, self.time.rate);
                let skip_frames = if gap >= span {
                    ctx.log(PwLogLevel::Debug, "too early to start, silence");
                    frame_room
                } else if gap >= 0 {
                    ctx.log(
                        PwLogLevel::Debug,
                        if latency_ok {
                            "starting on time"
                        } else {
                            "starting without time"
                        },
                    );
                    self.starting = false;
                    samples_from_vlc_tick(gap, self.time.rate).max(0) as usize
                } else {
                    ctx.log(PwLogLevel::Warn, "starting late");
                    self.starting = false;
                    0
                };

                let skip_bytes = (skip_frames * stride).min(room);
                buf.data[dst..dst + skip_bytes].fill(0);
                dst += skip_bytes;
                room -= skip_bytes;
            }

            if !self.starting
                && self.time.pts != VLC_TICK_INVALID
                && now >= self.time.next_update
                && self.first_pts != VLC_TICK_INVALID
            {
                let elapsed = now - self.time.pts;
                let delay = vlc_tick_from_samples(self.time.frames as i64, self.time.rate) - elapsed;
                let audio_ts =
                    vlc_tick_from_samples(self.time.injected as i64, self.time.rate) + self.first_pts;
                events.timing_report(now + delay, audio_ts);
                if now >= self.start + vlc_tick_from_sec(1) {
                    self.time.next_update = now + vlc_tick_from_sec(1);
                }
            }

            while let Some(front) = self.queue.front_mut() {
                let avail = front.remaining();
                let length = avail.min(room);
                let src_start = front.offset;
                let src_end = src_start + length;

                buf.data[dst..dst + length].copy_from_slice(&front.frame.data[src_start..src_end]);
                front.offset += length;
                dst += length;
                room -= length;
                buf.size_bytes += length;

                let written = length / stride;
                self.time.injected += written as u64;
                self.queued_size -= length;

                if front.remaining() > 0 {
                    break;
                }
                self.queue.pop_front();
            }

            buf.size_frames = buf.size_bytes / stride;
            self.backend.stream_queue_buffer(buf);
        }

        if self.queue.is_empty() && self.draining {
            self.first_pts = VLC_TICK_INVALID;
            self.start = VLC_TICK_INVALID;
            self.starting = false;
            self.draining = false;
            self.backend.stream_flush(true);
        }
    }

    /// `stream_drained` callback.
    pub fn drained(&self, ctx: &mut dyn PwContext, events: &mut dyn AoutEvents) {
        ctx.log(PwLogLevel::Debug, "stream drained");
        events.drained_report();
    }

    /// `stream_trigger_done` callback.
    pub fn trigger_done(&self, ctx: &mut dyn PwContext) {
        ctx.log(PwLogLevel::Debug, "stream trigger done");
    }

    /// `vlc_pw_stream_get_state`.
    pub fn get_state(&self) -> PwStreamState {
        // PW Workaround: The error state can be notified via
        // stream_state_changed() but never returned by pw_stream_get_state()
        if self.error {
            PwStreamState::Error
        } else {
            self.backend.stream_get_state()
        }
    }

    /// `vlc_pw_stream_play`.
    pub fn play(&mut self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        if self.stride == 0 || (block.data.len() % self.stride) != 0 {
            return Err(VlcError::InvalidArg(
                "audio buffer size is not a multiple of frame stride".into(),
            ));
        }

        if self.get_state() == PwStreamState::Error {
            self.draining = false;
            return Ok(());
        }

        if self.start == VLC_TICK_INVALID {
            // Upon flush or drain, the stream is implicitly inactivated. This
            // re-activates it. In other cases, this should be a no-op.
            self.backend.stream_set_active(true);
            self.starting = true;
            self.time.next_update = VLC_TICK_0;
            self.first_pts = block.pts;
        }
        if self.starting {
            let queued_frames = (self.queued_size / self.stride) as i64;
            self.start = date - vlc_tick_from_samples(queued_frames, self.time.rate);
        }

        self.queued_size += block.data.len();
        self.queue.push_back(QueuedFrame {
            frame: block,
            offset: 0,
        });
        self.draining = false;
        Ok(())
    }

    /// `vlc_pw_stream_set_pause`.
    pub fn set_pause(&mut self, paused: bool, date: VlcTick) {
        self.backend.stream_set_active(!paused);
        self.time.pts = VLC_TICK_INVALID;
        if self.starting && self.start != VLC_TICK_INVALID {
            if paused {
                self.start -= date;
            } else {
                self.start += date;
            }
        }
    }

    /// `vlc_pw_stream_flush`.
    pub fn flush(&mut self) {
        self.queue.clear();
        self.queued_size = 0;
        self.time.pts = VLC_TICK_INVALID;
        self.time.injected = 0;
        self.first_pts = VLC_TICK_INVALID;
        self.start = VLC_TICK_INVALID;
        self.starting = false;
        self.draining = false;
        self.error = false;
        self.backend.stream_flush(false);
    }

    /// `vlc_pw_stream_drain`.
    pub fn drain(&mut self, ctx: &mut dyn PwContext, events: &mut dyn AoutEvents) {
        let empty = self.start == VLC_TICK_INVALID;
        self.first_pts = VLC_TICK_INVALID;
        self.start = VLC_TICK_INVALID;
        if self.get_state() == PwStreamState::Error || empty {
            self.drained(ctx, events);
        } else if self.queue.is_empty() {
            self.backend.stream_flush(true);
        } else {
            self.draining = true;
        }
    }

    /// `vlc_pw_stream_set_volume`.
    pub fn set_volume(&mut self, vol: f32) {
        let vol_cubic = vol * vol * vol; // same cubic mapping as VLC's software volume
        if let Some(old) = self.backend.stream_get_control(SpaPropId::ChannelVolumes) {
            let count = old.values.len().min(SPA_AUDIO_MAX_CHANNELS);
            let mut oldvol = 0.0f32;
            for &v in &old.values[..count] {
                oldvol = oldvol.max(v);
            }
            let delta = vol_cubic - oldvol;
            let mut values = Vec::with_capacity(count);
            for &v in &old.values[..count] {
                values.push((v + delta).max(0.0));
            }
            self.backend
                .stream_set_control(SpaPropId::ChannelVolumes, &values);
        }
    }

    /// `vlc_pw_stream_set_mute`.
    pub fn set_mute(&mut self, mute: bool) {
        let value = if mute { 1.0f32 } else { 0.0f32 };
        self.backend.stream_set_control(SpaPropId::Mute, &[value]);
    }

    /// `vlc_pw_stream_select_device`.
    pub fn select_device(&mut self, ctx: &mut dyn PwContext, name: &str) {
        let mut dict = PwProperties::new();
        dict.set(PW_KEY_OBJECT_SERIAL, name);
        ctx.log(PwLogLevel::Debug, &format!("setting object serial: {name}"));
        self.backend.stream_update_properties(&dict);
    }

    /// `vlc_pw_stream_destroy`.
    pub fn destroy(&mut self) {
        self.flush();
        self.backend.stream_disconnect();
    }
}

// ---------------------------------------------------------------------------
// Format & property negotiation helpers (`vlc_pw_stream_create`)
// ---------------------------------------------------------------------------

pub fn capitalize_role(role: &str) -> String {
    let mut chars = role.chars();
    let Some(first) = chars.next() else {
        return String::new();
    };
    let mut out = String::with_capacity(role.len());
    out.push(first.to_ascii_uppercase());
    out.push_str(chars.as_str());
    out
}

/// Maps `audio_sample_format_t` to `StreamFormatParams` and mutates `fmt` for S/PDIF passthrough
/// exactly as `vlc_pw_stream_create` does in `pipewire.c`.
pub fn build_stream_format_params(
    fmt: &mut AudioSampleFormat,
) -> VlcResult<(StreamFormatParams, SpaAudioIec958Codec)> {
    let mut raw_fmt = SpaAudioFormat::F32;
    let mut encoding = SpaAudioIec958Codec::Pcm;

    if fmt.format == VLC_CODEC_FL64 {
        raw_fmt = SpaAudioFormat::F64;
    } else if fmt.format == VLC_CODEC_FL32 {
        raw_fmt = SpaAudioFormat::F32;
    } else if fmt.format == VLC_CODEC_S32N {
        raw_fmt = SpaAudioFormat::S32;
    } else if fmt.format == VLC_CODEC_S16N {
        raw_fmt = SpaAudioFormat::S16;
    } else if fmt.format == VLC_CODEC_U8 {
        raw_fmt = SpaAudioFormat::U8;
    } else if fmt.format == VLC_CODEC_A52 {
        fmt.format = VLC_CODEC_SPDIFL;
        fmt.bytes_per_frame = 4;
        fmt.frame_length = 1;
        fmt.physical_channels = AOUT_CHANS_2_0;
        fmt.channels = 2;
        encoding = SpaAudioIec958Codec::Ac3;
    } else if fmt.format == VLC_CODEC_EAC3 {
        fmt.format = VLC_CODEC_SPDIFL;
        fmt.bytes_per_frame = 4;
        fmt.frame_length = 1;
        fmt.physical_channels = AOUT_CHANS_2_0;
        fmt.channels = 2;
        encoding = SpaAudioIec958Codec::Eac3;
    } else if fmt.format == VLC_CODEC_DTS {
        fmt.format = VLC_CODEC_SPDIFL;
        fmt.bytes_per_frame = 4;
        fmt.frame_length = 1;
        fmt.physical_channels = AOUT_CHANS_2_0;
        fmt.channels = 2;
        encoding = SpaAudioIec958Codec::Dts;
    } else {
        return Err(VlcError::Unsupported(format!("unknown format {}", fmt.format)));
    }

    if encoding == SpaAudioIec958Codec::Pcm {
        let channels = fmt.channels as usize;
        if channels > SPA_AUDIO_MAX_CHANNELS {
            return Err(VlcError::Unsupported("too many channels".into()));
        }

        let mut position = Vec::with_capacity(channels);
        for (idx, &wg4_mask) in PI_VLC_CHAN_ORDER_WG4.iter().enumerate() {
            if (fmt.physical_channels & wg4_mask) != 0 && position.len() < channels {
                position.push(WG4_TO_SPA_CHANNEL[idx]);
            }
        }
        while position.len() < channels {
            let mapped = position.len();
            position.push(SpaAudioChannel::Aux(mapped));
        }

        Ok((
            StreamFormatParams::Raw(SpaAudioInfoRaw {
                format: raw_fmt,
                rate: fmt.rate,
                channels: fmt.channels as u32,
                position,
            }),
            encoding,
        ))
    } else {
        Ok((
            StreamFormatParams::Iec958(SpaAudioInfoIec958 {
                rate: fmt.rate,
                codec: encoding,
            }),
            encoding,
        ))
    }
}

/// Assembles initial PipeWire stream properties (`pw_properties_new`, `role`, ambisonics latency).
pub fn build_stream_properties(fmt: &mut AudioSampleFormat, role: Option<&str>) -> PwProperties {
    let mut props = PwProperties::new();
    props.set(PW_KEY_MEDIA_TYPE, "Audio");
    props.set(PW_KEY_MEDIA_CATEGORY, "Playback");

    if let Some(r) = role {
        if !r.is_empty() {
            props.set(PW_KEY_MEDIA_ROLE, capitalize_role(r));
        }
    }

    if fmt.channel_type == AudioChannelType::Ambisonics {
        fmt.channel_type = AudioChannelType::Bitmap;
        let latency_samples = samples_from_vlc_tick(3 * AOUT_MIN_PREPARE_TIME, fmt.rate);
        props.set(
            PW_KEY_NODE_LATENCY,
            format!("{}/{}", latency_samples, fmt.rate),
        );
    }

    props
}

// ---------------------------------------------------------------------------
// Audio Output & Registry State (`struct vlc_pw_aout`, `struct vlc_pw_node`)
// ---------------------------------------------------------------------------

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct VlcPwNode {
    pub id: u32,
    pub serial: u64,
}

#[derive(Debug, Copy, Clone, PartialEq)]
pub struct InitialControlState {
    pub target: u64,
    pub volume: f32,
    pub mute: Option<bool>,
}

impl Default for InitialControlState {
    fn default() -> Self {
        Self {
            target: SPA_ID_INVALID,
            volume: f32::NAN,
            mute: None,
        }
    }
}

/// Port of `struct vlc_pw_aout`.
pub struct VlcPwAout<B: PwStreamBackend> {
    pub stream: Option<VlcPwStream<B>>,
    pub nodes: BTreeMap<u32, VlcPwNode>,
    pub initial: InitialControlState,
}

impl<B: PwStreamBackend> Default for VlcPwAout<B> {
    fn default() -> Self {
        Self::new()
    }
}

impl<B: PwStreamBackend> VlcPwAout<B> {
    pub fn new() -> Self {
        Self {
            stream: None,
            nodes: BTreeMap::new(),
            initial: InitialControlState::default(),
        }
    }

    /// `Start` + `vlc_pw_stream_create`: creates and connects a stream using a caller-provided
    /// `PwStreamBackend` factory.
    pub fn start<F>(
        &mut self,
        ctx: &mut dyn PwContext,
        fmt: &mut AudioSampleFormat,
        role: Option<&str>,
        mut create_backend: F,
    ) -> VlcResult<()>
    where
        F: FnMut(&PwProperties) -> VlcResult<B>,
    {
        let (params, encoding) = match build_stream_format_params(fmt) {
            Ok(res) => res,
            Err(e) => {
                ctx.log(PwLogLevel::Error, &e.to_string());
                return Err(e);
            }
        };

        let props = build_stream_properties(fmt, role);
        let backend = create_backend(&props)?;
        let mut s = VlcPwStream::new(backend, fmt.bytes_per_frame, fmt.rate);

        if self.initial.target != SPA_ID_INVALID {
            let mut target_props = PwProperties::new();
            target_props.set(PW_KEY_TARGET_OBJECT, self.initial.target.to_string());
            s.backend.stream_update_properties(&target_props);
        }

        let flags = PwStreamFlags::AUTOCONNECT.union(PwStreamFlags::MAP_BUFFERS);
        s.backend.stream_connect(&params, flags);

        let passthrough = encoding != SpaAudioIec958Codec::Pcm;
        let state = ctx.wait_until_ready(&mut s.backend, passthrough);
        match state {
            PwStreamState::Paused | PwStreamState::Streaming => {}
            _ => {
                s.destroy();
                return Err(VlcError::Io("PipeWire stream failed to become ready".into()));
            }
        }

        // Apply initial controls
        self.initial.target = SPA_ID_INVALID;
        if let Some(mute) = self.initial.mute.take() {
            s.set_mute(mute);
        }
        if !self.initial.volume.is_nan() {
            let vol = self.initial.volume;
            self.initial.volume = f32::NAN;
            s.set_volume(vol);
        }

        self.stream = Some(s);
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(mut s) = self.stream.take() {
            s.destroy();
        }
    }

    pub fn play(&mut self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        let Some(s) = self.stream.as_mut() else {
            return Err(VlcError::NoObj);
        };
        s.play(block, date)
    }

    pub fn pause(&mut self, paused: bool, date: VlcTick) {
        if let Some(s) = self.stream.as_mut() {
            s.set_pause(paused, date);
        }
    }

    pub fn flush(&mut self) {
        if let Some(s) = self.stream.as_mut() {
            s.flush();
        }
    }

    pub fn drain(&mut self, ctx: &mut dyn PwContext, events: &mut dyn AoutEvents) {
        if let Some(s) = self.stream.as_mut() {
            s.drain(ctx, events);
        }
    }

    pub fn volume_set(&mut self, events: &mut dyn AoutEvents, volume: f32) -> VlcResult<()> {
        if let Some(s) = self.stream.as_mut() {
            s.set_volume(volume);
            return Ok(());
        }
        self.initial.volume = volume;
        events.volume_report(volume);
        Ok(())
    }

    pub fn mute_set(&mut self, events: &mut dyn AoutEvents, mute: bool) -> VlcResult<()> {
        if let Some(s) = self.stream.as_mut() {
            s.set_mute(mute);
            return Ok(());
        }
        self.initial.mute = Some(mute);
        events.mute_report(mute);
        Ok(())
    }

    pub fn device_select(
        &mut self,
        ctx: &mut dyn PwContext,
        events: &mut dyn AoutEvents,
        name: &str,
    ) -> VlcResult<()> {
        if let Some(s) = self.stream.as_mut() {
            s.select_device(ctx, name);
            return Ok(());
        }
        self.initial.target = name.trim().parse::<u64>().unwrap_or(0);
        events.device_report(name);
        Ok(())
    }

    /// `registry_node` callback.
    pub fn registry_node(
        &mut self,
        events: &mut dyn AoutEvents,
        id: u32,
        _perms: u32,
        _version: u32,
        props: Option<&PwProperties>,
    ) {
        let Some(props) = props else {
            return;
        };
        let Some(class) = props.get(PW_KEY_MEDIA_CLASS) else {
            return;
        };
        if class != "Audio/Sink" && class != "Audio/Duplex" {
            return; // Not an audio output
        }
        let Some(serial) = spa_atou64(props.get(PW_KEY_OBJECT_SERIAL), 0) else {
            return;
        };

        let desc = props.get(PW_KEY_NODE_DESCRIPTION).unwrap_or("???");
        self.nodes.insert(id, VlcPwNode { id, serial });
        let serial_str = serial.to_string();
        events.hotplug_report(&serial_str, Some(desc));
    }

    /// `registry_global` callback.
    pub fn registry_global(
        &mut self,
        events: &mut dyn AoutEvents,
        id: u32,
        perms: u32,
        iface_name: &str,
        version: u32,
        props: Option<&PwProperties>,
    ) {
        if iface_name == PW_TYPE_INTERFACE_NODE {
            self.registry_node(events, id, perms, version, props);
        }
    }

    /// `registry_global_remove` callback.
    pub fn registry_global_remove(&mut self, events: &mut dyn AoutEvents, id: u32) {
        if let Some(node) = self.nodes.remove(&id) {
            let serial_str = node.serial.to_string();
            events.hotplug_report(&serial_str, None);
        }
    }

    /// `Close` cleanup.
    pub fn close(&mut self) {
        self.stop();
        self.nodes.clear();
    }
}

// ---------------------------------------------------------------------------
// Deterministic unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    struct TestCtx {
        logs: Vec<(PwLogLevel, String)>,
        signals: usize,
        target_state: PwStreamState,
    }

    impl TestCtx {
        fn new(target_state: PwStreamState) -> Self {
            Self {
                logs: Vec::new(),
                signals: 0,
                target_state,
            }
        }
    }

    impl PwContext for TestCtx {
        fn log(&mut self, level: PwLogLevel, message: &str) {
            self.logs.push((level, message.to_string()));
        }

        fn signal(&mut self) {
            self.signals += 1;
        }

        fn wait_until_ready(
            &mut self,
            backend: &mut dyn PwStreamBackend,
            _passthrough: bool,
        ) -> PwStreamState {
            let _ = backend;
            self.target_state
        }
    }

    #[derive(Default)]
    struct TestEvents {
        timings: Vec<(VlcTick, VlcTick)>,
        drained: usize,
        volumes: Vec<f32>,
        mutes: Vec<bool>,
        devices: Vec<String>,
        hotplugs: Vec<(String, Option<String>)>,
    }

    impl AoutEvents for TestEvents {
        fn timing_report(&mut self, system_ts: VlcTick, audio_pts: VlcTick) {
            self.timings.push((system_ts, audio_pts));
        }

        fn drained_report(&mut self) {
            self.drained += 1;
        }

        fn volume_report(&mut self, volume: f32) {
            self.volumes.push(volume);
        }

        fn mute_report(&mut self, mute: bool) {
            self.mutes.push(mute);
        }

        fn policy_report(&mut self, _cork: bool) {}

        fn device_report(&mut self, id: &str) {
            self.devices.push(id.to_string());
        }

        fn hotplug_report(&mut self, id: &str, name: Option<&str>) {
            self.hotplugs.push((id.to_string(), name.map(str::to_string)));
        }
    }

    struct TestBackend {
        now_ns: i64,
        time: Option<PwTime>,
        state: PwStreamState,
        active: bool,
        flushes: Vec<bool>,
        dequeue_queue: VecDeque<PwBuffer>,
        queued_buffers: Vec<PwBuffer>,
        controls: Vec<PwStreamControl>,
        props: PwProperties,
        connected: Option<(StreamFormatParams, PwStreamFlags)>,
        disconnected: bool,
    }

    impl TestBackend {
        fn new(state: PwStreamState) -> Self {
            Self {
                now_ns: 0,
                time: None,
                state,
                active: false,
                flushes: Vec::new(),
                dequeue_queue: VecDeque::new(),
                queued_buffers: Vec::new(),
                controls: Vec::new(),
                props: PwProperties::new(),
                connected: None,
                disconnected: false,
            }
        }
    }

    impl PwStreamBackend for TestBackend {
        fn stream_get_nsec(&self) -> i64 {
            self.now_ns
        }

        fn stream_get_time_n(&self) -> Option<PwTime> {
            self.time
        }

        fn stream_dequeue_buffer(&mut self) -> Option<PwBuffer> {
            self.dequeue_queue.pop_front()
        }

        fn stream_queue_buffer(&mut self, buffer: PwBuffer) {
            self.queued_buffers.push(buffer);
        }

        fn stream_flush(&mut self, drain: bool) {
            self.flushes.push(drain);
        }

        fn stream_set_active(&mut self, active: bool) {
            self.active = active;
        }

        fn stream_get_state(&self) -> PwStreamState {
            self.state
        }

        fn stream_get_control(&self, id: SpaPropId) -> Option<PwStreamControl> {
            self.controls.iter().find(|c| c.id == id).cloned()
        }

        fn stream_set_control(&mut self, id: SpaPropId, values: &[f32]) {
            if let Some(c) = self.controls.iter_mut().find(|c| c.id == id) {
                c.values = values.to_vec();
            } else {
                self.controls.push(PwStreamControl {
                    id,
                    name: String::new(),
                    values: values.to_vec(),
                });
            }
        }

        fn stream_update_properties(&mut self, props: &PwProperties) {
            for (k, v) in props.iter() {
                self.props.set(k, v);
            }
        }

        fn stream_connect(&mut self, params: &StreamFormatParams, flags: PwStreamFlags) {
            self.connected = Some((params.clone(), flags));
        }

        fn stream_disconnect(&mut self) {
            self.disconnected = true;
        }
    }

    #[test]
    fn format_mapping_and_channel_order() {
        let mut pcm_fmt = AudioSampleFormat::new(
            VLC_CODEC_FL32,
            48_000,
            AOUT_CHANS_2_0 | AOUT_CHAN_CENTER | AOUT_CHAN_LFE,
            4,
            16,
        );
        let (params, enc) = build_stream_format_params(&mut pcm_fmt).unwrap();
        assert_eq!(enc, SpaAudioIec958Codec::Pcm);
        assert_eq!(
            params,
            StreamFormatParams::Raw(SpaAudioInfoRaw {
                format: SpaAudioFormat::F32,
                rate: 48_000,
                channels: 4,
                position: vec![
                    SpaAudioChannel::Fl,
                    SpaAudioChannel::Fr,
                    SpaAudioChannel::Fc,
                    SpaAudioChannel::Lfe,
                ],
            })
        );

        let mut ac3_fmt = AudioSampleFormat::new(VLC_CODEC_A52, 48_000, 0, 6, 0);
        let (iec_params, iec_enc) = build_stream_format_params(&mut ac3_fmt).unwrap();
        assert_eq!(iec_enc, SpaAudioIec958Codec::Ac3);
        assert_eq!(ac3_fmt.format, VLC_CODEC_SPDIFL);
        assert_eq!(ac3_fmt.channels, 2);
        assert_eq!(ac3_fmt.bytes_per_frame, 4);
        assert_eq!(
            iec_params,
            StreamFormatParams::Iec958(SpaAudioInfoIec958 {
                rate: 48_000,
                codec: SpaAudioIec958Codec::Ac3,
            })
        );
    }

    #[test]
    fn stream_play_padding_timing_and_drain() {
        let mut backend = TestBackend::new(PwStreamState::Streaming);
        // 10 frames of 16-bit stereo (stride = 4 bytes -> 40 bytes buffer)
        backend.now_ns = 1_000_000_000; // 1s -> 1_000_000 ticks
        backend.time = Some(PwTime {
            now_ns: 1_000_000_000,
            rate: VlcRational::new(1, 1000),
            delay: 0,
            buffered: 4,
            queued: 0,
        });
        backend.dequeue_queue.push_back(PwBuffer::new(40));

        let mut stream = VlcPwStream::new(backend, 4, 1000);
        let mut ctx = TestCtx::new(PwStreamState::Streaming);
        let mut events = TestEvents::default();

        // Start 5 ms in the future -> 5 frames of silence padding, 5 frames of audio
        let mut frame = VlcFrame::new((1u8..=40u8).collect());
        frame.pts = VLC_TICK_0 + 500;
        stream.play(frame, 1_005_000).unwrap();
        assert!(stream.backend.active);
        assert!(stream.starting);

        stream.process(&mut ctx, &mut events);
        assert!(!stream.starting);
        assert_eq!(stream.backend.queued_buffers.len(), 1);
        let out = &stream.backend.queued_buffers[0];
        assert_eq!(&out.data[..20], &[0u8; 20]);
        assert_eq!(&out.data[20..40], &(1u8..=20u8).collect::<Vec<u8>>()[..]);
        assert_eq!(out.size_bytes, 20);
        assert_eq!(out.size_frames, 5);
        assert_eq!(events.timings.len(), 1);
        assert_eq!(events.timings[0], (1_004_000, VLC_TICK_0 + 500));

        // Drain with remaining 20 bytes still queued, then process remaining buffer
        stream.drain(&mut ctx, &mut events);
        assert!(stream.draining);
        stream.backend.dequeue_queue.push_back(PwBuffer::new(40));
        stream.process(&mut ctx, &mut events);
        assert_eq!(stream.queued_bytes(), 0);
        assert!(!stream.draining);
        assert_eq!(stream.backend.flushes, vec![true]);
    }

    #[test]
    fn volume_cubic_mapping_preserves_balance() {
        let mut backend = TestBackend::new(PwStreamState::Streaming);
        backend.controls.push(PwStreamControl {
            id: SpaPropId::ChannelVolumes,
            name: "channelVolumes".into(),
            values: vec![0.5, 0.25],
        });
        let mut stream = VlcPwStream::new(backend, 4, 48_000);
        let mut ctx = TestCtx::new(PwStreamState::Streaming);
        let mut events = TestEvents::default();

        stream.set_volume(0.5); // 0.5^3 = 0.125; delta = 0.125 - 0.5 = -0.375
        let ctrl = stream
            .backend
            .stream_get_control(SpaPropId::ChannelVolumes)
            .unwrap();
        assert!((ctrl.values[0] - 0.125).abs() < 1e-6);
        assert!((ctrl.values[1] - 0.0).abs() < 1e-6);

        stream.control_info(
            &mut ctx,
            &mut events,
            &PwStreamControl {
                id: SpaPropId::ChannelVolumes,
                name: "channelVolumes".into(),
                values: vec![0.125, 0.0],
            },
        );
        assert_eq!(events.volumes.len(), 1);
        assert!((events.volumes[0] - 0.5).abs() < 1e-6);
    }

    #[test]
    fn registry_hotplug_and_initial_controls() {
        let mut aout: VlcPwAout<TestBackend> = VlcPwAout::new();
        let mut ctx = TestCtx::new(PwStreamState::Streaming);
        let mut events = TestEvents::default();

        let mut sink_props = PwProperties::new();
        sink_props.set(PW_KEY_MEDIA_CLASS, "Audio/Sink");
        sink_props.set(PW_KEY_OBJECT_SERIAL, "42");
        sink_props.set(PW_KEY_NODE_DESCRIPTION, "Built-in Audio");

        aout.registry_global(&mut events, 7, 0, PW_TYPE_INTERFACE_NODE, 3, Some(&sink_props));
        assert_eq!(aout.nodes.get(&7).map(|n| n.serial), Some(42));
        assert_eq!(
            events.hotplugs,
            vec![("42".to_string(), Some("Built-in Audio".to_string()))]
        );

        aout.device_select(&mut ctx, &mut events, "42").unwrap();
        aout.mute_set(&mut events, true).unwrap();
        aout.volume_set(&mut events, 1.0).unwrap();

        let mut fmt = AudioSampleFormat::new(VLC_CODEC_S16N, 48_000, AOUT_CHANS_2_0, 2, 4);
        fmt.channel_type = AudioChannelType::Ambisonics;
        aout.start(&mut ctx, &mut fmt, Some("music"), |_| {
            let mut b = TestBackend::new(PwStreamState::Streaming);
            b.controls.push(PwStreamControl {
                id: SpaPropId::ChannelVolumes,
                name: "channelVolumes".into(),
                values: vec![0.25, 0.25],
            });
            Ok(b)
        })
        .unwrap();

        let s = aout.stream.as_ref().unwrap();
        assert_eq!(s.backend.props.get(PW_KEY_TARGET_OBJECT), Some("42"));
        assert_eq!(
            s.backend.stream_get_control(SpaPropId::Mute).unwrap().values,
            vec![1.0]
        );
        assert_eq!(
            s.backend
                .stream_get_control(SpaPropId::ChannelVolumes)
                .unwrap()
                .values,
            vec![1.0, 1.0]
        );

        aout.registry_global_remove(&mut events, 7);
        assert!(aout.nodes.is_empty());
        assert_eq!(events.hotplugs.last(), Some(&("42".to_string(), None)));
    }
}
