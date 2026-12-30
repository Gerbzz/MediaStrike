//! Pure-Rust port of `videolan/vlc` `modules/access/pulse.c` (PulseAudio input plugin).
//!
//! Copyright (C) 2011 Rémi Denis-Courmont (upstream C implementation).
//! Pure-Rust port for MediaStrike (`vlc-rust`).
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.
//!
//! You should have received a copy of the GNU Lesser General Public License
//! along with this program; if not, write to the Free Software Foundation,
//! Inc., 51 Franklin Street, Fifth Floor, Boston MA 02110-1301, USA.

use std::collections::VecDeque;

use crate::prelude::*;

/// Module help text matching `HELP_TEXT` in `modules/access/pulse.c`.
pub const HELP_TEXT: &str = "Pass pulse:// to open the default PulseAudio source, \
     or pulse://SOURCE to open a specific source named SOURCE.";

/// Module metadata mirroring `vlc_module_begin()` in `modules/access/pulse.c`.
pub const MODULE_SHORTNAME: &str = "PulseAudio";
pub const MODULE_DESCRIPTION: &str = "PulseAudio input";
pub const MODULE_CAPABILITY: &str = "access";
pub const MODULE_SCORE: i32 = 0;
pub const MODULE_SHORTCUTS: [&str; 3] = ["pulse", "pulseaudio", "pa"];

/// Default `live-caching` in milliseconds when unspecified by configuration.
pub const DEFAULT_LIVE_CACHING_MS: i64 = 300;

/// Discontinuity frame flag (`BLOCK_FLAG_DISCONTINUITY` / `VLC_FRAME_FLAG_DISCONTINUITY`).
pub const BLOCK_FLAG_DISCONTINUITY: u32 = 0x0001;

/// Stereo channel mask (`AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT` = `AOUT_CHANS_STEREO`).
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHAN_FRONT_LEFT | AOUT_CHAN_FRONT_RIGHT;

/// Maximum PulseAudio channels and sample rate constants (`PA_CHANNELS_MAX`, `PA_RATE_MAX`).
pub const PA_CHANNELS_MAX: u8 = 32;
pub const PA_RATE_MAX: u32 = 48_000 * 8;

/// VLC FourCC PCM codec constants from `include/vlc_fourcc.h`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");

/// PulseAudio sample format (`pa_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(usize)]
pub enum PaSampleFormat {
    U8 = 0,
    Alaw = 1,
    Ulaw = 2,
    S16Le = 3,
    S16Be = 4,
    Float32Le = 5,
    Float32Be = 6,
    S32Le = 7,
    S32Be = 8,
    S24Le = 9,
    S24Be = 10,
    S24_32Le = 11,
    S24_32Be = 12,
    Invalid = 13,
}

impl PaSampleFormat {
    /// Native-endian signed 16-bit PCM (`PA_SAMPLE_S16NE`).
    #[cfg(target_endian = "little")]
    pub const S16_NE: Self = Self::S16Le;

    /// Native-endian signed 16-bit PCM (`PA_SAMPLE_S16NE`).
    #[cfg(target_endian = "big")]
    pub const S16_NE: Self = Self::S16Be;

    /// Construct from raw PulseAudio format index.
    pub const fn from_raw(raw: usize) -> Option<Self> {
        match raw {
            0 => Some(Self::U8),
            1 => Some(Self::Alaw),
            2 => Some(Self::Ulaw),
            3 => Some(Self::S16Le),
            4 => Some(Self::S16Be),
            5 => Some(Self::Float32Le),
            6 => Some(Self::Float32Be),
            7 => Some(Self::S32Le),
            8 => Some(Self::S32Be),
            9 => Some(Self::S24Le),
            10 => Some(Self::S24Be),
            11 => Some(Self::S24_32Le),
            12 => Some(Self::S24_32Be),
            _ => None,
        }
    }

    /// Size in bytes of a single sample (`pa_sample_size_of_format`).
    pub const fn sample_size(self) -> usize {
        match self {
            Self::U8 | Self::Alaw | Self::Ulaw => 1,
            Self::S16Le | Self::S16Be => 2,
            Self::S24Le | Self::S24Be => 3,
            Self::Float32Le
            | Self::Float32Be
            | Self::S32Le
            | Self::S32Be
            | Self::S24_32Le
            | Self::S24_32Be => 4,
            Self::Invalid => 0,
        }
    }
}

/// PulseAudio sample (PCM) format to VLC codec lookup table (`fourccs[]` in `pulse.c`).
pub const FOURCCS: [VlcFourcc; 13] = [
    VLC_CODEC_U8,     // PA_SAMPLE_U8
    VLC_CODEC_ALAW,   // PA_SAMPLE_ALAW
    VLC_CODEC_MULAW,  // PA_SAMPLE_ULAW
    VLC_CODEC_S16L,   // PA_SAMPLE_S16LE
    VLC_CODEC_S16B,   // PA_SAMPLE_S16BE
    VLC_CODEC_F32L,   // PA_SAMPLE_FLOAT32LE
    VLC_CODEC_F32B,   // PA_SAMPLE_FLOAT32BE
    VLC_CODEC_S32L,   // PA_SAMPLE_S32LE
    VLC_CODEC_S32B,   // PA_SAMPLE_S32BE
    VLC_CODEC_S24L,   // PA_SAMPLE_S24LE
    VLC_CODEC_S24B,   // PA_SAMPLE_S24BE
    VLC_CODEC_S24L32, // PA_SAMPLE_S24_32LE
    VLC_CODEC_S24B32, // PA_SAMPLE_S24_32BE
];

/// Map a raw PulseAudio format ID to its corresponding VLC FourCC codec.
pub fn pa_format_to_fourcc(raw_format: usize) -> Option<VlcFourcc> {
    let fourcc = FOURCCS.get(raw_format).copied()?;
    if fourcc.0 == 0 {
        None
    } else {
        Some(fourcc)
    }
}

/// Return bits per sample for a linear/PCM VLC FourCC (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(codec: VlcFourcc) -> u16 {
    let id = codec.0;
    if id == VLC_CODEC_U8.0 || id == VLC_CODEC_ALAW.0 || id == VLC_CODEC_MULAW.0 {
        8
    } else if id == VLC_CODEC_S16L.0 || id == VLC_CODEC_S16B.0 {
        16
    } else if id == VLC_CODEC_S24L.0 || id == VLC_CODEC_S24B.0 {
        24
    } else if id == VLC_CODEC_S32L.0
        || id == VLC_CODEC_S32B.0
        || id == VLC_CODEC_F32L.0
        || id == VLC_CODEC_F32B.0
        || id == VLC_CODEC_S24L32.0
        || id == VLC_CODEC_S24B32.0
    {
        32
    } else {
        0
    }
}

/// PulseAudio sample specification (`struct pa_sample_spec`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaSampleSpec {
    pub format: PaSampleFormat,
    pub rate: u32,
    pub channels: u8,
}

impl PaSampleSpec {
    /// Validate sample specification (`pa_sample_spec_valid`).
    pub const fn is_valid(&self) -> bool {
        self.rate > 0
            && self.rate <= PA_RATE_MAX
            && self.channels > 0
            && self.channels <= PA_CHANNELS_MAX
            && self.format.sample_size() > 0
    }

    /// Size of one frame in bytes (`pa_frame_size`).
    pub const fn frame_size(&self) -> usize {
        if !self.is_valid() {
            return 0;
        }
        self.format.sample_size() * (self.channels as usize)
    }

    /// Bytes per second (`pa_bytes_per_second`).
    pub const fn bytes_per_second(&self) -> usize {
        if !self.is_valid() {
            return 0;
        }
        (self.rate as usize) * self.frame_size()
    }

    /// Convert microseconds to frame-aligned byte count (`pa_usec_to_bytes`).
    pub fn usec_to_bytes(&self, t_us: u64) -> usize {
        if !self.is_valid() {
            return 0;
        }
        let fs = self.frame_size();
        let bps = self.bytes_per_second() as u128;
        let raw = ((t_us as u128) * bps) / 1_000_000;
        let bytes = usize::try_from(raw).unwrap_or(usize::MAX);
        bytes - (bytes % fs)
    }
}

/// PulseAudio channel position (`pa_channel_position_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PaChannelPosition {
    #[default]
    Invalid,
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
}

/// PulseAudio channel map (`struct pa_channel_map`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaChannelMap {
    pub channels: u8,
    pub map: [PaChannelPosition; PA_CHANNELS_MAX as usize],
}

impl Default for PaChannelMap {
    fn default() -> Self {
        Self {
            channels: 0,
            map: [PaChannelPosition::Invalid; PA_CHANNELS_MAX as usize],
        }
    }
}

impl PaChannelMap {
    /// Create a default stereo channel map (`FRONT_LEFT`, `FRONT_RIGHT`).
    pub const fn stereo() -> Self {
        let mut map = [PaChannelPosition::Invalid; PA_CHANNELS_MAX as usize];
        map[0] = PaChannelPosition::FrontLeft;
        map[1] = PaChannelPosition::FrontRight;
        Self { channels: 2, map }
    }

    /// Validate channel map (`pa_channel_map_valid`).
    pub fn is_valid(&self) -> bool {
        if self.channels == 0 || self.channels > PA_CHANNELS_MAX {
            return false;
        }
        self.map[..self.channels as usize]
            .iter()
            .all(|&pos| pos != PaChannelPosition::Invalid)
    }
}

/// PulseAudio stream flags (`pa_stream_flags_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct PaStreamFlags(pub u32);

impl PaStreamFlags {
    pub const NOFLAGS: Self = Self(0);
    pub const INTERPOLATE_TIMING: Self = Self(0x0002);
    pub const AUTO_TIMING_UPDATE: Self = Self(0x0008);
    pub const ADJUST_LATENCY: Self = Self(0x2000);
    pub const FIX_FORMAT: Self = Self(0x0040);
    pub const FIX_RATE: Self = Self(0x0080);
    pub const FIX_CHANNELS: Self = Self(0x0100);

    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub const fn contains(self, flag: Self) -> bool {
        (self.0 & flag.0) == flag.0
    }
}

/// PulseAudio stream buffer attributes (`struct pa_buffer_attr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaBufferAttr {
    pub maxlength: u32,
    pub fragsize: u32,
}

impl Default for PaBufferAttr {
    fn default() -> Self {
        Self {
            maxlength: u32::MAX,
            fragsize: u32::MAX,
        }
    }
}

/// PulseAudio stream lifecycle state (`pa_stream_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaStreamState {
    Unconnected,
    Creating,
    Ready,
    Failed,
    Terminated,
}

/// PulseAudio async operation state (`pa_operation_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum PaOperationState {
    Running,
    Done,
    Cancelled,
}

/// PulseAudio callback registration flags matching the 8 callbacks in `pulse.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct StreamCallbacks {
    pub state: bool,
    pub read: bool,
    pub buffer_attr: bool,
    pub moved: bool,
    pub overflow: bool,
    pub started: bool,
    pub suspended: bool,
    pub underflow: bool,
}

impl StreamCallbacks {
    pub const fn all_enabled() -> Self {
        Self {
            state: true,
            read: true,
            buffer_attr: true,
            moved: true,
            overflow: true,
            started: true,
            suspended: true,
            underflow: true,
        }
    }

    pub const fn all_cleared() -> Self {
        Self {
            state: false,
            read: false,
            buffer_attr: false,
            moved: false,
            overflow: false,
            started: false,
            suspended: false,
            underflow: false,
        }
    }
}

/// Log severity emitted by `msg_Dbg`, `msg_Err`, and `vlc_pa_error`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum LogLevel {
    Dbg,
    Err,
}

/// Structured log entry emitted by the PulseAudio input module.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxLogEntry {
    pub level: LogLevel,
    pub message: String,
}

/// Audio format portion of `es_format_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub physical_channels: u16,
    pub channels: u8,
    pub rate: u32,
    pub bitspersample: u16,
    pub blockalign: u16,
}

/// Elementary stream format (`es_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct EsFormat {
    pub cat: EsCategory,
    pub codec: VlcFourcc,
    pub bitrate: u32,
    pub audio: AudioFormat,
}

impl EsFormat {
    /// Initialize an ES format (`es_format_Init`).
    pub fn init(cat: EsCategory, codec: VlcFourcc) -> Self {
        Self {
            cat,
            codec,
            bitrate: 0,
            audio: AudioFormat {
                physical_channels: 0,
                channels: 0,
                rate: 0,
                bitspersample: 0,
                blockalign: 0,
            },
        }
    }
}

/// Opaque elementary stream handle (`es_out_id_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct EsOutId(pub u64);

/// Elementary stream output sink (`es_out_t`).
pub trait EsOut {
    fn set_pcr(&mut self, pts: VlcTick);
    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId>;
    fn send(&mut self, id: EsOutId, frame: VlcFrame);
}

/// In-memory recording `EsOut` implementation useful for verification and tests.
#[derive(Debug, Default)]
pub struct RecordingEsOut {
    next_id: u64,
    pub pcrs: Vec<VlcTick>,
    pub tracks: Vec<(EsOutId, EsFormat)>,
    pub frames: Vec<(EsOutId, VlcFrame)>,
}

impl RecordingEsOut {
    pub fn new() -> Self {
        Self::default()
    }
}

impl EsOut for RecordingEsOut {
    fn set_pcr(&mut self, pts: VlcTick) {
        self.pcrs.push(pts);
    }

    fn add(&mut self, fmt: &EsFormat) -> Option<EsOutId> {
        self.next_id += 1;
        let id = EsOutId(self.next_id);
        self.tracks.push((id, *fmt));
        Some(id)
    }

    fn send(&mut self, id: EsOutId, frame: VlcFrame) {
        self.frames.push((id, frame));
    }
}

/// Demuxer control queries (`enum demux_query_e` subset handled in `pulse.c`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum DemuxQuery {
    GetTime,
    GetPtsDelay,
    HasUnsupportedMeta,
    CanRecord,
    CanPause,
    CanControlPace,
    CanControlRate,
    CanSeek,
    Other(i32),
}

/// Typed result of `PulseDemux::control`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DemuxControlResult {
    Tick(VlcTick),
    Bool(bool),
}

/// Latency reading returned by `pa_stream_get_latency`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct PaLatency {
    pub usec: u64,
    pub negative: bool,
}

/// Abstraction over PulseAudio mainloop, context, and record stream operations.
pub trait PulseBackend {
    /// Connect to PulseAudio (`vlc_pa_connect`).
    fn connect(&mut self) -> VlcResult<()>;

    /// Disconnect from PulseAudio (`vlc_pa_disconnect`).
    fn disconnect(&mut self);

    /// Return current monotonic VLC clock tick (`vlc_tick_now`).
    fn tick_now(&self) -> VlcTick;

    /// Lock threaded mainloop (`pa_threaded_mainloop_lock`).
    fn mainloop_lock(&mut self);

    /// Unlock threaded mainloop (`pa_threaded_mainloop_unlock`).
    fn mainloop_unlock(&mut self);

    /// Wait for a mainloop signal (`pa_threaded_mainloop_wait`).
    fn mainloop_wait(&mut self) -> VlcResult<()>;

    /// Signal mainloop waiters (`pa_threaded_mainloop_signal`).
    fn mainloop_signal(&mut self);

    /// Create a PulseAudio stream (`pa_stream_new`).
    fn stream_new(
        &mut self,
        name: &str,
        ss: &PaSampleSpec,
        map: &PaChannelMap,
    ) -> VlcResult<()>;

    /// Update registered stream callbacks (`pa_stream_set_*_callback`).
    fn stream_set_callbacks(&mut self, callbacks: StreamCallbacks);

    /// Connect record stream (`pa_stream_connect_record`).
    fn stream_connect_record(
        &mut self,
        dev: Option<&str>,
        attr: &PaBufferAttr,
        flags: PaStreamFlags,
    ) -> VlcResult<()>;

    /// Current stream state (`pa_stream_get_state`).
    fn stream_state(&self) -> PaStreamState;

    /// Negotiated stream sample specification (`pa_stream_get_sample_spec`).
    fn stream_sample_spec(&self) -> PaSampleSpec;

    /// Current buffer attributes (`pa_stream_get_buffer_attr`).
    fn stream_buffer_attr(&self) -> PaBufferAttr;

    /// Update buffer attributes (`pa_stream_set_buffer_attr`), returning operation state.
    fn stream_set_buffer_attr(&mut self, attr: &PaBufferAttr) -> VlcResult<PaOperationState>;

    /// Current source device index & name (`pa_stream_get_device_index`, `pa_stream_get_device_name`).
    fn stream_device_info(&self) -> (u32, String);

    /// Peek next available audio fragment (`pa_stream_peek`).
    fn stream_peek(&mut self) -> VlcResult<Vec<u8>>;

    /// Drop peeked audio fragment (`pa_stream_drop`).
    fn stream_drop(&mut self);

    /// Query stream latency (`pa_stream_get_latency`).
    fn stream_latency(&self) -> VlcResult<PaLatency>;

    /// Query stream elapsed time in microseconds (`pa_stream_get_time`).
    fn stream_time_us(&self) -> VlcResult<u64>;

    /// Disconnect stream (`pa_stream_disconnect`).
    fn stream_disconnect(&mut self);

    /// Unref/destroy stream (`pa_stream_unref`).
    fn stream_unref(&mut self);

    /// Describe the last PulseAudio context error (`vlc_pa_error` context string).
    fn last_error(&self) -> String;
}

/// Deterministic in-memory `PulseBackend` implementation for testing and simulation.
#[derive(Debug)]
pub struct SimulatedPulseBackend {
    pub connect_ok: bool,
    pub connect_record_ok: bool,
    pub connected: bool,
    pub mainloop_lock_depth: usize,
    pub signals: usize,
    pub stream_exists: bool,
    pub stream_connected: bool,
    pub callbacks: StreamCallbacks,
    pub state_sequence: VecDeque<PaStreamState>,
    pub current_state: PaStreamState,
    pub negotiated_spec: PaSampleSpec,
    pub buffer_attr: PaBufferAttr,
    pub device_index: u32,
    pub device_name: String,
    pub now_tick: VlcTick,
    pub latency: VlcResult<PaLatency>,
    pub stream_time: VlcResult<u64>,
    pub pending_chunks: VecDeque<VlcResult<Vec<u8>>>,
    pub dropped_chunks: usize,
    pub last_dev_requested: Option<String>,
    pub last_flags_requested: PaStreamFlags,
    pub context_error: String,
}

impl Default for SimulatedPulseBackend {
    fn default() -> Self {
        Self {
            connect_ok: true,
            connect_record_ok: true,
            connected: false,
            mainloop_lock_depth: 0,
            signals: 0,
            stream_exists: false,
            stream_connected: false,
            callbacks: StreamCallbacks::all_cleared(),
            state_sequence: VecDeque::new(),
            current_state: PaStreamState::Ready,
            negotiated_spec: PaSampleSpec {
                format: PaSampleFormat::S16_NE,
                rate: 48_000,
                channels: 2,
            },
            buffer_attr: PaBufferAttr::default(),
            device_index: 0,
            device_name: "alsa_input.pci-0000_00_1f.3.analog-stereo".to_owned(),
            now_tick: 10_000_000,
            latency: Ok(PaLatency {
                usec: 15_000,
                negative: false,
            }),
            stream_time: Ok(250_000),
            pending_chunks: VecDeque::new(),
            dropped_chunks: 0,
            last_dev_requested: None,
            last_flags_requested: PaStreamFlags::NOFLAGS,
            context_error: "OK".to_owned(),
        }
    }
}

impl PulseBackend for SimulatedPulseBackend {
    fn connect(&mut self) -> VlcResult<()> {
        if self.connect_ok {
            self.connected = true;
            Ok(())
        } else {
            self.context_error = "connection refused".to_owned();
            Err(VlcError::Generic(self.context_error.clone()))
        }
    }

    fn disconnect(&mut self) {
        self.connected = false;
    }

    fn tick_now(&self) -> VlcTick {
        self.now_tick
    }

    fn mainloop_lock(&mut self) {
        self.mainloop_lock_depth += 1;
    }

    fn mainloop_unlock(&mut self) {
        self.mainloop_lock_depth = self.mainloop_lock_depth.saturating_sub(1);
    }

    fn mainloop_wait(&mut self) -> VlcResult<()> {
        if let Some(next) = self.state_sequence.pop_front() {
            self.current_state = next;
            Ok(())
        } else {
            Err(VlcError::Timeout)
        }
    }

    fn mainloop_signal(&mut self) {
        self.signals += 1;
    }

    fn stream_new(
        &mut self,
        _name: &str,
        _ss: &PaSampleSpec,
        _map: &PaChannelMap,
    ) -> VlcResult<()> {
        self.stream_exists = true;
        Ok(())
    }

    fn stream_set_callbacks(&mut self, callbacks: StreamCallbacks) {
        self.callbacks = callbacks;
    }

    fn stream_connect_record(
        &mut self,
        dev: Option<&str>,
        attr: &PaBufferAttr,
        flags: PaStreamFlags,
    ) -> VlcResult<()> {
        self.last_dev_requested = dev.map(str::to_owned);
        self.last_flags_requested = flags;
        self.buffer_attr = *attr;
        if self.connect_record_ok {
            self.stream_connected = true;
            Ok(())
        } else {
            self.current_state = PaStreamState::Failed;
            self.context_error = "no such source".to_owned();
            Err(VlcError::NotFound(self.context_error.clone()))
        }
    }

    fn stream_state(&self) -> PaStreamState {
        self.current_state
    }

    fn stream_sample_spec(&self) -> PaSampleSpec {
        self.negotiated_spec
    }

    fn stream_buffer_attr(&self) -> PaBufferAttr {
        self.buffer_attr
    }

    fn stream_set_buffer_attr(&mut self, attr: &PaBufferAttr) -> VlcResult<PaOperationState> {
        self.buffer_attr = *attr;
        Ok(PaOperationState::Done)
    }

    fn stream_device_info(&self) -> (u32, String) {
        (self.device_index, self.device_name.clone())
    }

    fn stream_peek(&mut self) -> VlcResult<Vec<u8>> {
        match self.pending_chunks.pop_front() {
            Some(res) => res,
            None => Err(VlcError::Io("no stream data available".to_owned())),
        }
    }

    fn stream_drop(&mut self) {
        self.dropped_chunks += 1;
    }

    fn stream_latency(&self) -> VlcResult<PaLatency> {
        self.latency.clone()
    }

    fn stream_time_us(&self) -> VlcResult<u64> {
        self.stream_time.clone()
    }

    fn stream_disconnect(&mut self) {
        self.stream_connected = false;
        self.current_state = PaStreamState::Terminated;
    }

    fn stream_unref(&mut self) {
        self.stream_exists = false;
    }

    fn last_error(&self) -> String {
        self.context_error.clone()
    }
}

/// Demuxer private state (`demux_sys_t` in `modules/access/pulse.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct DemuxSys {
    pub has_stream: bool,
    pub has_context: bool,
    pub es: Option<EsOutId>,
    pub discontinuity: bool,
    pub framesize: u32,
    pub caching: VlcTick,
}

/// Pure-Rust PulseAudio access demuxer porting `modules/access/pulse.c`.
pub struct PulseDemux<B: PulseBackend> {
    pub backend: B,
    pub sys: DemuxSys,
    pub logs: Vec<DemuxLogEntry>,
    pub simulate_alloc_failure: bool,
    closed: bool,
}

impl<B: PulseBackend> PulseDemux<B> {
    /// Port of `Open(vlc_object_t *obj)` in `modules/access/pulse.c`.
    ///
    /// `location` corresponds to `demux->psz_location` (everything after `pulse://`).
    /// `live_caching_ms` corresponds to `var_InheritInteger(obj, "live-caching")`.
    pub fn open(
        mut backend: B,
        out: &mut dyn EsOut,
        location: Option<&str>,
        live_caching_ms: i64,
    ) -> VlcResult<Self> {
        backend.connect()?;

        let mut demux = Self {
            backend,
            sys: DemuxSys {
                has_stream: false,
                has_context: true,
                es: None,
                discontinuity: false,
                framesize: 0,
                caching: vlc_tick_from_ms(live_caching_ms),
            },
            logs: Vec::new(),
            simulate_alloc_failure: false,
            closed: false,
        };

        // Stream parameters
        let ss = PaSampleSpec {
            format: PaSampleFormat::S16_NE,
            rate: 48_000,
            channels: 2,
        };
        if !ss.is_valid() {
            demux.close();
            return Err(VlcError::InvalidArg("invalid PulseAudio sample spec".to_owned()));
        }

        let map = PaChannelMap::stereo();
        if !map.is_valid() {
            demux.close();
            return Err(VlcError::InvalidArg("invalid PulseAudio channel map".to_owned()));
        }

        let flags = PaStreamFlags::INTERPOLATE_TIMING
            .union(PaStreamFlags::AUTO_TIMING_UPDATE)
            .union(PaStreamFlags::ADJUST_LATENCY)
            .union(PaStreamFlags::FIX_FORMAT)
            .union(PaStreamFlags::FIX_RATE);

        let dev = location.filter(|s| !s.is_empty());

        let caching_us = u64::try_from(demux.sys.caching.max(0)).unwrap_or(0);
        let mut attr = PaBufferAttr {
            maxlength: u32::MAX,
            fragsize: u32::try_from(ss.usec_to_bytes(caching_us) / 2).unwrap_or(u32::MAX),
        };

        demux.backend.mainloop_lock();

        if let Err(err) = demux.backend.stream_new("audio stream", &ss, &map) {
            demux.backend.mainloop_unlock();
            demux.close();
            return Err(err);
        }
        demux.sys.has_stream = true;

        demux
            .backend
            .stream_set_callbacks(StreamCallbacks::all_enabled());

        if demux.backend.stream_connect_record(dev, &attr, flags).is_err()
            || demux.stream_wait().is_err()
        {
            demux.log_pa_error("cannot connect record stream");
            demux.backend.mainloop_unlock();
            demux.close();
            return Err(VlcError::Generic("cannot connect record stream".to_owned()));
        }

        let pss = demux.backend.stream_sample_spec();
        let raw_format = pss.format as usize;
        if raw_format >= FOURCCS.len() {
            demux.log_err(format!("unknown PulseAudio sample format {raw_format}"));
            demux.backend.mainloop_unlock();
            demux.close();
            return Err(VlcError::Unsupported(format!(
                "unknown PulseAudio sample format {raw_format}"
            )));
        }

        let Some(format) = pa_format_to_fourcc(raw_format) else {
            demux.log_err(format!("unsupported PulseAudio sample format {raw_format}"));
            demux.backend.mainloop_unlock();
            demux.close();
            return Err(VlcError::Unsupported(format!(
                "unsupported PulseAudio sample format {raw_format}"
            )));
        };

        let mut fmt = EsFormat::init(EsCategory::Audio, format);
        fmt.audio.physical_channels = AOUT_CHANS_STEREO;
        fmt.audio.channels = ss.channels;
        fmt.audio.rate = pss.rate;
        fmt.audio.bitspersample = aout_bits_per_sample(format);
        fmt.audio.blockalign = fmt.audio.bitspersample * u16::from(ss.channels) / 8;
        fmt.bitrate = u32::from(fmt.audio.bitspersample) * u32::from(ss.channels) * pss.rate;
        demux.sys.framesize = u32::from(fmt.audio.blockalign);
        demux.sys.es = out.add(&fmt);

        // Update the buffer attributes according to actual format
        attr.fragsize = u32::try_from(pss.usec_to_bytes(caching_us) / 2).unwrap_or(u32::MAX);
        if let Ok(mut op_state) = demux.backend.stream_set_buffer_attr(&attr) {
            while op_state == PaOperationState::Running {
                if demux.backend.mainloop_wait().is_err() {
                    break;
                }
                op_state = PaOperationState::Done;
            }
        }
        demux.stream_buffer_attr_cb();
        demux.backend.mainloop_unlock();

        Ok(demux)
    }

    /// Port of `stream_state_cb`.
    pub fn stream_state_cb(&mut self) {
        match self.backend.stream_state() {
            PaStreamState::Ready | PaStreamState::Failed | PaStreamState::Terminated => {
                self.backend.mainloop_signal();
            }
            PaStreamState::Unconnected | PaStreamState::Creating => {}
        }
    }

    /// Port of `stream_success_cb`.
    pub fn stream_success_cb(&mut self, _success: bool) {
        self.backend.mainloop_signal();
    }

    /// Port of `stream_buffer_attr_cb`.
    pub fn stream_buffer_attr_cb(&mut self) {
        let pba = self.backend.stream_buffer_attr();
        self.log_dbg(format!(
            "using buffer metrics: maxlength={}, fragsize={}",
            pba.maxlength, pba.fragsize
        ));
    }

    /// Port of `stream_moved_cb`.
    pub fn stream_moved_cb(&mut self) {
        let (idx, name) = self.backend.stream_device_info();
        self.log_dbg(format!("connected to source {idx}: {name}"));
        self.stream_buffer_attr_cb();
    }

    /// Port of `stream_overflow_cb`.
    pub fn stream_overflow_cb(&mut self) {
        self.log_err("overflow".to_owned());
    }

    /// Port of `stream_started_cb`.
    pub fn stream_started_cb(&mut self) {
        self.log_dbg("started".to_owned());
    }

    /// Port of `stream_suspended_cb`.
    pub fn stream_suspended_cb(&mut self) {
        self.log_dbg("suspended".to_owned());
    }

    /// Port of `stream_underflow_cb`.
    pub fn stream_underflow_cb(&mut self) {
        self.log_dbg("underflow".to_owned());
    }

    /// Port of `stream_wait`.
    pub fn stream_wait(&mut self) -> VlcResult<()> {
        loop {
            let state = self.backend.stream_state();
            match state {
                PaStreamState::Ready => return Ok(()),
                PaStreamState::Failed | PaStreamState::Terminated => {
                    return Err(VlcError::Generic("stream failed or terminated".to_owned()));
                }
                PaStreamState::Unconnected | PaStreamState::Creating => {
                    self.backend.mainloop_wait()?;
                }
            }
        }
    }

    /// Port of `stream_read_cb(pa_stream *s, size_t length, void *userdata)`.
    pub fn stream_read_cb(&mut self, length: usize, out: &mut dyn EsOut) {
        let framesize = self.sys.framesize as usize;
        let samples = if framesize > 0 {
            u32::try_from(length / framesize).unwrap_or(u32::MAX)
        } else {
            0
        };

        let data = match self.backend.stream_peek() {
            Ok(bytes) => bytes,
            Err(_) => {
                self.log_pa_error("cannot peek stream");
                return;
            }
        };

        let mut pts = self.backend.tick_now();
        let latency = match self.backend.stream_latency() {
            Ok(lat) => lat,
            Err(_) => {
                self.log_pa_error("cannot determine latency");
                return;
            }
        };

        let latency_ticks = i64::try_from(latency.usec).unwrap_or(i64::MAX);
        if latency.negative {
            pts = pts.saturating_add(latency_ticks);
        } else {
            pts = pts.saturating_sub(latency_ticks);
        }

        out.set_pcr(pts);

        if let Some(es_id) = self.sys.es {
            if !self.simulate_alloc_failure {
                let mut frame = VlcFrame::new(data);
                frame.nb_samples = samples;
                frame.dts = pts;
                frame.pts = pts;
                if self.sys.discontinuity {
                    frame.flags |= BLOCK_FLAG_DISCONTINUITY;
                    self.sys.discontinuity = false;
                }
                out.send(es_id, frame);
            } else {
                self.sys.discontinuity = true;
            }
        }

        self.backend.stream_drop();
    }

    /// Port of `Control(demux_t *demux, int query, va_list ap)`.
    pub fn control(&self, query: DemuxQuery) -> VlcResult<DemuxControlResult> {
        match query {
            DemuxQuery::GetTime => {
                let us = self
                    .backend
                    .stream_time_us()
                    .map_err(|_| VlcError::Generic("pa_stream_get_time failed".to_owned()))?;
                let ticks = i64::try_from(us).unwrap_or(i64::MAX);
                Ok(DemuxControlResult::Tick(ticks))
            }
            DemuxQuery::GetPtsDelay => Ok(DemuxControlResult::Tick(self.sys.caching)),
            DemuxQuery::HasUnsupportedMeta
            | DemuxQuery::CanRecord
            | DemuxQuery::CanPause
            | DemuxQuery::CanControlPace
            | DemuxQuery::CanControlRate
            | DemuxQuery::CanSeek => Ok(DemuxControlResult::Bool(false)),
            DemuxQuery::Other(q) => Err(VlcError::Generic(format!("unsupported demux query {q}"))),
        }
    }

    /// Port of `Close(vlc_object_t *obj)`.
    pub fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;

        if self.sys.has_stream {
            self.backend.mainloop_lock();
            self.backend.stream_disconnect();
            self.backend
                .stream_set_callbacks(StreamCallbacks::all_cleared());
            self.backend.stream_unref();
            self.backend.mainloop_unlock();
            self.sys.has_stream = false;
        }

        if self.sys.has_context {
            self.backend.disconnect();
            self.sys.has_context = false;
        }
    }

    fn log_dbg(&mut self, message: String) {
        self.logs.push(DemuxLogEntry {
            level: LogLevel::Dbg,
            message,
        });
    }

    fn log_err(&mut self, message: String) {
        self.logs.push(DemuxLogEntry {
            level: LogLevel::Err,
            message,
        });
    }

    fn log_pa_error(&mut self, prefix: &str) {
        let err = self.backend.last_error();
        self.log_err(format!("{prefix}: {err}"));
    }
}

impl<B: PulseBackend> Drop for PulseDemux<B> {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_format_fourcc_and_bits_mapping() {
        assert_eq!(FOURCCS.len(), 13);
        assert_eq!(pa_format_to_fourcc(PaSampleFormat::U8 as usize), Some(VLC_CODEC_U8));
        assert_eq!(
            pa_format_to_fourcc(PaSampleFormat::S16Le as usize),
            Some(VLC_CODEC_S16L)
        );
        assert_eq!(
            pa_format_to_fourcc(PaSampleFormat::Float32Be as usize),
            Some(VLC_CODEC_F32B)
        );
        assert_eq!(
            pa_format_to_fourcc(PaSampleFormat::S24_32Le as usize),
            Some(VLC_CODEC_S24L32)
        );
        assert_eq!(pa_format_to_fourcc(PaSampleFormat::Invalid as usize), None);

        assert_eq!(aout_bits_per_sample(VLC_CODEC_U8), 8);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S16L), 16);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S24B), 24);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_F32L), 32);
        assert_eq!(aout_bits_per_sample(VLC_CODEC_S24B32), 32);
        assert_eq!(aout_bits_per_sample(VlcFourcc::from_bytes(*b"mp4a")), 0);
    }

    #[test]
    fn sample_spec_and_usec_to_bytes() {
        let ss = PaSampleSpec {
            format: PaSampleFormat::S16_NE,
            rate: 48_000,
            channels: 2,
        };
        assert!(ss.is_valid());
        assert_eq!(ss.frame_size(), 4);
        assert_eq!(ss.bytes_per_second(), 192_000);
        // 300 ms at 192,000 B/s = 57,600 bytes; half is 28,800.
        assert_eq!(ss.usec_to_bytes(300_000), 57_600);
        assert_eq!(ss.usec_to_bytes(300_000) / 2, 28_800);

        let map = PaChannelMap::stereo();
        assert!(map.is_valid());
    }

    #[test]
    fn open_negotiates_format_and_control_queries() {
        let mut backend = SimulatedPulseBackend::default();
        backend.state_sequence.push_back(PaStreamState::Creating);
        backend.state_sequence.push_back(PaStreamState::Ready);
        backend.current_state = PaStreamState::Creating;
        backend.negotiated_spec = PaSampleSpec {
            format: PaSampleFormat::Float32Le,
            rate: 44_100,
            channels: 2,
        };

        let mut es_out = RecordingEsOut::new();
        let mut demux = PulseDemux::open(
            backend,
            &mut es_out,
            Some("alsa_input.usb-mic"),
            DEFAULT_LIVE_CACHING_MS,
        )
        .expect("open should succeed");

        assert_eq!(
            demux.backend.last_dev_requested.as_deref(),
            Some("alsa_input.usb-mic")
        );
        assert_eq!(demux.sys.framesize, 8);
        assert_eq!(demux.sys.caching, vlc_tick_from_ms(300));
        assert_eq!(es_out.tracks.len(), 1);
        let (_, fmt) = es_out.tracks[0];
        assert_eq!(fmt.codec, VLC_CODEC_F32L);
        assert_eq!(fmt.audio.rate, 44_100);
        assert_eq!(fmt.audio.bitspersample, 32);
        assert_eq!(fmt.audio.blockalign, 8);
        assert_eq!(fmt.bitrate, 32 * 2 * 44_100);

        assert_eq!(
            demux.control(DemuxQuery::GetTime),
            Ok(DemuxControlResult::Tick(250_000))
        );
        assert_eq!(
            demux.control(DemuxQuery::GetPtsDelay),
            Ok(DemuxControlResult::Tick(300_000))
        );
        assert_eq!(
            demux.control(DemuxQuery::CanSeek),
            Ok(DemuxControlResult::Bool(false))
        );
        assert!(demux.control(DemuxQuery::Other(999)).is_err());

        demux.close();
        assert!(!demux.backend.stream_exists);
        assert!(!demux.backend.connected);
        assert_eq!(demux.backend.callbacks, StreamCallbacks::all_cleared());
        assert_eq!(demux.backend.mainloop_lock_depth, 0);
    }

    #[test]
    fn read_callback_latency_and_discontinuity() {
        let mut backend = SimulatedPulseBackend::default();
        backend.now_tick = 1_000_000;
        backend.latency = Ok(PaLatency {
            usec: 20_000,
            negative: false,
        });
        backend.pending_chunks.push_back(Ok(vec![1, 2, 3, 4, 5, 6, 7, 8]));
        backend.pending_chunks.push_back(Ok(vec![9, 10, 11, 12]));
        backend.pending_chunks.push_back(Ok(vec![13, 14, 15, 16]));

        let mut es_out = RecordingEsOut::new();
        let mut demux =
            PulseDemux::open(backend, &mut es_out, None, 200).expect("open should succeed");

        // Normal read with positive latency -> pts = now - latency.
        demux.stream_read_cb(8, &mut es_out);
        assert_eq!(es_out.pcrs, vec![980_000]);
        assert_eq!(es_out.frames.len(), 1);
        assert_eq!(es_out.frames[0].1.pts, 980_000);
        assert_eq!(es_out.frames[0].1.nb_samples, 2);
        assert_eq!(es_out.frames[0].1.flags, 0);

        // Allocation failure sets discontinuity flag for the next frame.
        demux.simulate_alloc_failure = true;
        demux.backend.latency = Ok(PaLatency {
            usec: 5_000,
            negative: true,
        });
        demux.stream_read_cb(4, &mut es_out);
        assert!(demux.sys.discontinuity);
        assert_eq!(es_out.frames.len(), 1);

        // Next read recovers, clears discontinuity, and applies negative latency addition.
        demux.simulate_alloc_failure = false;
        demux.stream_read_cb(4, &mut es_out);
        assert!(!demux.sys.discontinuity);
        assert_eq!(es_out.frames.len(), 2);
        assert_eq!(es_out.frames[1].1.pts, 1_005_000);
        assert_eq!(es_out.frames[1].1.flags, BLOCK_FLAG_DISCONTINUITY);
        assert_eq!(demux.backend.dropped_chunks, 3);
    }

    #[test]
    fn open_cleans_up_on_unsupported_format() {
        let mut backend = SimulatedPulseBackend::default();
        backend.negotiated_spec.format = PaSampleFormat::Invalid;

        let mut es_out = RecordingEsOut::new();
        let err = match PulseDemux::open(backend, &mut es_out, Some(""), 300) {
            Ok(_) => panic!("expected unsupported format error"),
            Err(e) => e,
        };
        assert!(matches!(err, VlcError::Unsupported(_)));
        assert!(es_out.tracks.is_empty());
    }
}
