//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/aaudio.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_output/android/aaudio.c` (~978 LOC)
//! - Copyright © 2018-2022 VLC authors, VideoLAN and VideoLabs
//! - Authors: Romain Vimont <rom1v@videolabs.io>, Thomas Guillem <thomas@gllm.fr>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use crate::prelude::*;

/// Module metadata matching the upstream `vlc_module_begin()` descriptor.
pub const MODULE_SHORTNAME: &str = "AAudio";
pub const MODULE_DESCRIPTION: &str = "Android AAudio output";
pub const MODULE_CAPABILITY: &str = "aout android stream";
pub const MODULE_SCORE: i32 = 190;

/// Delay between timing reports (`TIMING_REPORT_DELAY_TICKS = VLC_TICK_FROM_MS(1000)`).
pub const TIMING_REPORT_DELAY_TICKS: VlcTick = vlc_tick_from_ms(1000);

/// State-change wait timeout (`WAIT_TIMEOUT = VLC_TICK_FROM_SEC(2)`).
pub const WAIT_TIMEOUT_TICKS: VlcTick = vlc_tick_from_sec(2);

/// Unspecified AAudio device ID (`AAUDIO_UNSPECIFIED`).
pub const AAUDIO_UNSPECIFIED: i32 = 0;

/// Session ID sentinel requesting no DynamicsProcessing session (`AAUDIO_SESSION_ID_NONE`).
pub const AAUDIO_SESSION_ID_NONE: i32 = -1;

/// Session ID sentinel requesting AAudio allocate a new session (`AAUDIO_SESSION_ID_ALLOCATE`).
pub const AAUDIO_SESSION_ID_ALLOCATE: i32 = 0;

/// Maximum number of audio channels in VLC's reorder table (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 9;

/// VLC FourCC for signed 16-bit PCM (`VLC_CODEC_S16N`, little-endian on Android).
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");

/// VLC FourCC for 32-bit float PCM (`VLC_CODEC_FL32`, little-endian on Android).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");

/// VLC channel bitmask constants (`AOUT_CHAN_*`).
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 0x2000;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 0x4000;
pub const AOUT_CHAN_TOP_CENTER: u32 = 0x8000;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 0x1_0000;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 0x2_0000;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 0x4_0000;

/// Standard VLC stereo channel mask (`AOUT_CHANS_STEREO`).
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Standard VLC 5.1 channel mask (`AOUT_CHANS_5_1`).
pub const AOUT_CHANS_5_1: u32 =
    AOUT_CHANS_STEREO | AOUT_CHAN_CENTER | AOUT_CHAN_LFE | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;

/// Standard VLC 7.1 channel mask (`AOUT_CHANS_7_1`).
pub const AOUT_CHANS_7_1: u32 =
    AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;

/// Standard Android/AAudio channel output order (`android_channel_order`).
pub const ANDROID_CHANNEL_ORDER: [u32; 9] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARCENTER,
];

/// AAudio channel mask bits (`AAUDIO_CHANNEL_*`).
pub const AAUDIO_CHANNEL_FRONT_LEFT: u32 = 1 << 0;
pub const AAUDIO_CHANNEL_FRONT_RIGHT: u32 = 1 << 1;
pub const AAUDIO_CHANNEL_FRONT_CENTER: u32 = 1 << 2;
pub const AAUDIO_CHANNEL_LOW_FREQUENCY: u32 = 1 << 3;
pub const AAUDIO_CHANNEL_BACK_LEFT: u32 = 1 << 4;
pub const AAUDIO_CHANNEL_BACK_RIGHT: u32 = 1 << 5;
pub const AAUDIO_CHANNEL_FRONT_LEFT_OF_CENTER: u32 = 1 << 6;
pub const AAUDIO_CHANNEL_FRONT_RIGHT_OF_CENTER: u32 = 1 << 7;
pub const AAUDIO_CHANNEL_BACK_CENTER: u32 = 1 << 8;
pub const AAUDIO_CHANNEL_SIDE_LEFT: u32 = 1 << 9;
pub const AAUDIO_CHANNEL_SIDE_RIGHT: u32 = 1 << 10;
pub const AAUDIO_CHANNEL_TOP_CENTER: u32 = 1 << 11;
pub const AAUDIO_CHANNEL_TOP_FRONT_LEFT: u32 = 1 << 12;
pub const AAUDIO_CHANNEL_TOP_FRONT_CENTER: u32 = 1 << 13;
pub const AAUDIO_CHANNEL_TOP_FRONT_RIGHT: u32 = 1 << 14;

/// AAudio sample format (`aaudio_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AaudioFormat {
    #[default]
    Unspecified,
    PcmI16,
    PcmFloat,
    Invalid,
}

/// AAudio performance mode (`aaudio_performance_mode_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AaudioPerformanceMode {
    #[default]
    None,
    PowerSaving,
    LowLatency,
}

/// AAudio audio usage (`aaudio_usage_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AaudioUsage {
    #[default]
    Media,
    VoiceCommunication,
    NotificationEvent,
    AssistanceAccessibility,
    AssistanceSonification,
    Game,
}

/// AAudio stream lifecycle state (`aaudio_stream_state_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AaudioStreamState {
    #[default]
    Uninitialized,
    Unknown,
    Open,
    Starting,
    Started,
    Pausing,
    Paused,
    Flushing,
    Flushed,
    Stopping,
    Stopped,
    Closing,
    Closed,
    Disconnected,
}

/// AAudio data callback continuation signal (`aaudio_data_callback_result_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AaudioDataCallbackResult {
    Continue,
    Stop,
}

/// AAudio result / error code (`aaudio_result_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AaudioResult {
    Ok,
    ErrorBase,
    ErrorDisconnected,
    ErrorIllegalArgument,
    ErrorInternal,
    ErrorInvalidState,
    ErrorInvalidHandle,
    ErrorUnimplemented,
    ErrorUnavailable,
    ErrorNoFreeHandles,
    ErrorNoMemory,
    ErrorNull,
    ErrorTimeout,
    ErrorWouldBlock,
    ErrorInvalidFormat,
    ErrorOutOfRange,
    ErrorNoService,
    ErrorInvalidRate,
}

impl AaudioResult {
    /// Human-readable description mirroring `AAudio_convertResultToText`.
    pub const fn as_text(self) -> &'static str {
        match self {
            Self::Ok => "AAUDIO_OK",
            Self::ErrorBase => "AAUDIO_ERROR_BASE",
            Self::ErrorDisconnected => "AAUDIO_ERROR_DISCONNECTED",
            Self::ErrorIllegalArgument => "AAUDIO_ERROR_ILLEGAL_ARGUMENT",
            Self::ErrorInternal => "AAUDIO_ERROR_INTERNAL",
            Self::ErrorInvalidState => "AAUDIO_ERROR_INVALID_STATE",
            Self::ErrorInvalidHandle => "AAUDIO_ERROR_INVALID_HANDLE",
            Self::ErrorUnimplemented => "AAUDIO_ERROR_UNIMPLEMENTED",
            Self::ErrorUnavailable => "AAUDIO_ERROR_UNAVAILABLE",
            Self::ErrorNoFreeHandles => "AAUDIO_ERROR_NO_FREE_HANDLES",
            Self::ErrorNoMemory => "AAUDIO_ERROR_NO_MEMORY",
            Self::ErrorNull => "AAUDIO_ERROR_NULL",
            Self::ErrorTimeout => "AAUDIO_ERROR_TIMEOUT",
            Self::ErrorWouldBlock => "AAUDIO_ERROR_WOULD_BLOCK",
            Self::ErrorInvalidFormat => "AAUDIO_ERROR_INVALID_FORMAT",
            Self::ErrorOutOfRange => "AAUDIO_ERROR_OUT_OF_RANGE",
            Self::ErrorNoService => "AAUDIO_ERROR_NO_SERVICE",
            Self::ErrorInvalidRate => "AAUDIO_ERROR_INVALID_RATE",
        }
    }
}

/// Android audio output device type (`enum android_audio_device_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AndroidAudioDeviceType {
    #[default]
    Default,
    Stereo,
    Pcm,
    Encoded,
}

/// VLC channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// VLC audio sample format (`audio_sample_format_t` subset used by `aaudio.c`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u8,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub channel_type: AudioChannelType,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            bytes_per_frame: 8,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        }
    }
}

impl AudioSampleFormat {
    /// Checks whether the sample format is linear PCM (`AOUT_FMT_LINEAR`).
    pub fn is_linear(&self) -> bool {
        self.format == VLC_CODEC_S16N || self.format == VLC_CODEC_FL32
    }

    /// Counts channels enabled in `physical_channels` (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }

    /// Recomputes derived `channels` and `bytes_per_frame` (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let count = self.nb_channels().max(1);
        self.channels = count as u8;
        let sample_size = if self.format == VLC_CODEC_S16N { 2 } else { 4 };
        self.bytes_per_frame = sample_size * count;
        if self.frame_length == 0 {
            self.frame_length = 1;
        }
    }
}

/// Stream configuration resolved in `PrepareAudioFormat` and updated on stream open.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AaudioConfig {
    pub format: AaudioFormat,
    pub session_id: i32,
    pub device_id: i32,
    pub low_latency: bool,
}

impl Default for AaudioConfig {
    fn default() -> Self {
        Self {
            format: AaudioFormat::PcmFloat,
            session_id: AAUDIO_SESSION_ID_ALLOCATE,
            device_id: AAUDIO_UNSPECIFIED,
            low_latency: false,
        }
    }
}

/// Sorted role-to-usage lookup table from `aaudio.c` (`roles[]`).
const ROLES: [(&str, AaudioUsage); 9] = [
    ("accessibility", AaudioUsage::AssistanceAccessibility),
    ("animation", AaudioUsage::AssistanceSonification),
    ("communication", AaudioUsage::VoiceCommunication),
    ("game", AaudioUsage::Game),
    ("music", AaudioUsage::Media),
    ("notification", AaudioUsage::NotificationEvent),
    ("production", AaudioUsage::Media),
    ("test", AaudioUsage::Media),
    ("video", AaudioUsage::Media),
];

/// Maps a VLC `"role"` string to `AaudioUsage` via binary search (`GetUsageFromVLCRole`).
pub fn get_usage_from_vlc_role(vlc_role: &str) -> AaudioUsage {
    match ROLES.binary_search_by_key(&vlc_role, |(name, _)| *name) {
        Ok(idx) => ROLES[idx].1,
        Err(_) => AaudioUsage::Media,
    }
}

/// Converts a VLC channel bitmask into an AAudio channel mask (`VLCMaskToAaudio`).
pub const fn vlc_mask_to_aaudio(vlc_mask: u32) -> u32 {
    let mut mask = 0u32;
    if (vlc_mask & AOUT_CHAN_CENTER) != 0 {
        mask |= AAUDIO_CHANNEL_FRONT_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_LEFT) != 0 {
        mask |= AAUDIO_CHANNEL_FRONT_LEFT;
    }
    if (vlc_mask & AOUT_CHAN_RIGHT) != 0 {
        mask |= AAUDIO_CHANNEL_FRONT_RIGHT;
    }
    if (vlc_mask & AOUT_CHAN_REARCENTER) != 0 {
        mask |= AAUDIO_CHANNEL_BACK_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_REARLEFT) != 0 {
        mask |= AAUDIO_CHANNEL_BACK_LEFT;
    }
    if (vlc_mask & AOUT_CHAN_REARRIGHT) != 0 {
        mask |= AAUDIO_CHANNEL_BACK_RIGHT;
    }
    if (vlc_mask & AOUT_CHAN_MIDDLELEFT) != 0 {
        mask |= AAUDIO_CHANNEL_SIDE_LEFT;
    }
    if (vlc_mask & AOUT_CHAN_MIDDLERIGHT) != 0 {
        mask |= AAUDIO_CHANNEL_SIDE_RIGHT;
    }
    if (vlc_mask & AOUT_CHAN_LFE) != 0 {
        mask |= AAUDIO_CHANNEL_LOW_FREQUENCY;
    }
    if (vlc_mask & AOUT_CHAN_FRONT_LEFT_CENTER) != 0 {
        mask |= AAUDIO_CHANNEL_FRONT_LEFT_OF_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_FRONT_RIGHT_CENTER) != 0 {
        mask |= AAUDIO_CHANNEL_FRONT_RIGHT_OF_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_TOP_CENTER) != 0 {
        mask |= AAUDIO_CHANNEL_TOP_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_TOP_FRONT_LEFT) != 0 {
        mask |= AAUDIO_CHANNEL_TOP_FRONT_LEFT;
    }
    if (vlc_mask & AOUT_CHAN_TOP_FRONT_CENTER) != 0 {
        mask |= AAUDIO_CHANNEL_TOP_FRONT_CENTER;
    }
    if (vlc_mask & AOUT_CHAN_TOP_FRONT_RIGHT) != 0 {
        mask |= AAUDIO_CHANNEL_TOP_FRONT_RIGHT;
    }
    mask
}

/// Computes a channel reorder table from VLC layout to `ANDROID_CHANNEL_ORDER`
/// (`aout_CheckChannelReorder`). Returns the number of channels if reordering is required.
pub fn check_channel_reorder(physical_channels: u32) -> (u8, [u8; AOUT_CHAN_MAX]) {
    let mut src_chans = [0u32; AOUT_CHAN_MAX];
    let mut dst_chans = [0u32; AOUT_CHAN_MAX];
    let mut nb_src = 0usize;
    let mut nb_dst = 0usize;

    // VLC canonical order for standard surround channels.
    const VLC_CANONICAL_ORDER: [u32; 9] = [
        AOUT_CHAN_LEFT,
        AOUT_CHAN_RIGHT,
        AOUT_CHAN_MIDDLELEFT,
        AOUT_CHAN_MIDDLERIGHT,
        AOUT_CHAN_REARLEFT,
        AOUT_CHAN_REARRIGHT,
        AOUT_CHAN_REARCENTER,
        AOUT_CHAN_CENTER,
        AOUT_CHAN_LFE,
    ];

    for &ch in &VLC_CANONICAL_ORDER {
        if (physical_channels & ch) != 0 && nb_src < AOUT_CHAN_MAX {
            src_chans[nb_src] = ch;
            nb_src += 1;
        }
    }
    for &ch in &ANDROID_CHANNEL_ORDER {
        if (physical_channels & ch) != 0 && nb_dst < AOUT_CHAN_MAX {
            dst_chans[nb_dst] = ch;
            nb_dst += 1;
        }
    }

    let mut table = [0u8; AOUT_CHAN_MAX];
    if nb_src == 0 || nb_src != nb_dst {
        return (0, table);
    }

    let mut differs = false;
    for (src_idx, &src_ch) in src_chans[..nb_src].iter().enumerate() {
        if let Some(dst_idx) = dst_chans[..nb_dst].iter().position(|&c| c == src_ch) {
            table[src_idx] = dst_idx as u8;
            if src_idx != dst_idx {
                differs = true;
            }
        }
    }

    if differs {
        (nb_src as u8, table)
    } else {
        (0, table)
    }
}

/// Reorders interleaved PCM samples in place (`aout_ChannelReorder`).
pub fn channel_reorder(
    buf: &mut [u8],
    channels: u8,
    table: &[u8; AOUT_CHAN_MAX],
    format: VlcFourcc,
) {
    let ch = channels as usize;
    if ch == 0 || ch > AOUT_CHAN_MAX {
        return;
    }
    let sample_bytes = if format == VLC_CODEC_S16N {
        2usize
    } else if format == VLC_CODEC_FL32 {
        4usize
    } else {
        return;
    };
    let frame_bytes = ch * sample_bytes;
    if frame_bytes == 0 {
        return;
    }

    let mut scratch = [0u8; AOUT_CHAN_MAX * 4];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        scratch[..frame_bytes].copy_from_slice(frame);
        for src_idx in 0..ch {
            let dst_idx = table[src_idx] as usize;
            if dst_idx < ch {
                let src_off = src_idx * sample_bytes;
                let dst_off = dst_idx * sample_bytes;
                frame[dst_off..dst_off + sample_bytes]
                    .copy_from_slice(&scratch[src_off..src_off + sample_bytes]);
            }
        }
    }
}

/// Converts byte count to frame count (`BytesToFrames`).
pub fn bytes_to_frames(fmt: &AudioSampleFormat, bytes: usize) -> u64 {
    if fmt.bytes_per_frame == 0 {
        return 0;
    }
    (bytes as u64) * (fmt.frame_length as u64) / (fmt.bytes_per_frame as u64)
}

/// Converts frame count to VLC ticks (`FramesToTicks`).
pub fn frames_to_ticks(fmt: &AudioSampleFormat, frames: i64) -> VlcTick {
    if fmt.rate == 0 {
        return 0;
    }
    frames.saturating_mul(CLOCK_FREQ) / (fmt.rate as i64)
}

/// Converts byte count to VLC ticks (`BytesToTicks`).
pub fn bytes_to_ticks(fmt: &AudioSampleFormat, bytes: usize) -> VlcTick {
    frames_to_ticks(fmt, bytes_to_frames(fmt, bytes) as i64)
}

/// Converts frame count to byte count (`FramesToBytes`).
pub fn frames_to_bytes(fmt: &AudioSampleFormat, frames: u64) -> usize {
    if fmt.frame_length == 0 {
        return 0;
    }
    ((frames * (fmt.bytes_per_frame as u64)) / (fmt.frame_length as u64)) as usize
}

/// Converts VLC ticks to frame count (`TicksToFrames`).
pub fn ticks_to_frames(fmt: &AudioSampleFormat, ticks: VlcTick) -> i64 {
    ticks.saturating_mul(fmt.rate as i64) / CLOCK_FREQ
}

/// Converts VLC ticks to byte count (`TicksToBytes`).
pub fn ticks_to_bytes(fmt: &AudioSampleFormat, ticks: VlcTick) -> usize {
    let frames = ticks_to_frames(fmt, ticks);
    if frames <= 0 {
        0
    } else {
        frames_to_bytes(fmt, frames as u64)
    }
}

/// Converts nanoseconds to VLC ticks (`VLC_TICK_FROM_NS`).
pub const fn vlc_tick_from_ns(ns: i64) -> VlcTick {
    ns / 1_000
}

/// Stream builder parameters captured during `OpenAAudioStream`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AaudioBuilderConfig {
    pub format: AaudioFormat,
    pub channel_mask: Option<u32>,
    pub channel_count: u8,
    pub session_id: i32,
    pub usage: AaudioUsage,
    pub performance_mode: Option<AaudioPerformanceMode>,
    pub device_id: i32,
}

/// Stream-level environment options matching VLC `var_Inherit*` queries in `aaudio.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct StreamOptions {
    pub role: Option<String>,
    pub audiotrack_session_id: i32,
    pub low_delay: bool,
}

impl Default for StreamOptions {
    fn default() -> Self {
        Self {
            role: None,
            audiotrack_session_id: 0,
            low_delay: false,
        }
    }
}

/// Diagnostic log severity matching `msg_Dbg` / `msg_Warn` / `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Host callbacks corresponding to `aout_stream_*` and `msg_*` in `aaudio.c`.
pub trait StreamHost: Send + Sync {
    fn log(&self, level: LogLevel, msg: &str);
    fn timing_report(&self, system_ts: VlcTick, delay_pts: VlcTick);
    fn drained_report(&self);
    fn restart_request(&self, flush: bool);
    fn now_ticks(&self) -> VlcTick;
}

/// DynamicsProcessing JNI volume-control abstraction (`dynamicsprocessing_jni.h`).
pub trait DynamicsProcessingControl: Send + Sync {
    fn set_volume(&self, vol: f32) -> VlcResult<()>;
}

/// Backend handle representing a live `AAudioStream` instance.
pub trait AaudioStreamHandle: Send + Sync {
    fn request_start(&self) -> AaudioResult;
    fn request_stop(&self) -> AaudioResult;
    fn request_pause(&self) -> AaudioResult;
    fn request_flush(&self) -> AaudioResult;
    fn get_state(&self) -> AaudioStreamState;
    fn wait_for_state_change(
        &self,
        current_state: AaudioStreamState,
        timeout_ticks: VlcTick,
    ) -> Result<AaudioStreamState, AaudioResult>;
    fn get_sample_rate(&self) -> i32;
    fn get_session_id(&self) -> i32;
    fn get_device_id(&self) -> i32;
    fn get_timestamp_monotonic(&self) -> Result<(i64, i64), AaudioResult>;
    fn close(&self) -> AaudioResult;
}

/// Abstract AAudio + DynamicsProcessing platform backend (replaces `dlopen`/`dlsym` symbols).
pub trait AaudioBackend: Send + Sync {
    /// Whether `AAudioStreamBuilder_setChannelMask` is available (Android 12+ / API 32+).
    fn supports_channel_mask(&self) -> bool;

    /// Loads `libaaudio.so` and resolves required symbols (`LoadSymbols`).
    fn load_symbols(&self) -> VlcResult<()>;

    /// Builds and opens an `AAudioStream` (`OpenAAudioStream`).
    fn open_stream(&self, cfg: &AaudioBuilderConfig) -> Result<Arc<dyn AaudioStreamHandle>, AaudioResult>;

    /// Attaches a `DynamicsProcessing` effect to `session_id` (`DynamicsProcessing_New`).
    fn attach_dynamics_processing(&self, session_id: i32) -> Option<Arc<dyn DynamicsProcessingControl>>;
}

/// Frame FIFO entry tracking partially consumed front buffers cleanly without shifting `Vec`s.
#[derive(Debug, Clone)]
struct QueuedFrame {
    frame: VlcFrame,
    offset: usize,
}

impl QueuedFrame {
    fn remaining(&self) -> usize {
        self.frame.data.len().saturating_sub(self.offset)
    }

    fn slice(&self) -> &[u8] {
        &self.frame.data[self.offset..]
    }
}

/// Protected FIFO and timing state corresponding to fields under `sys->lock`.
#[derive(Debug)]
struct LockedState {
    frame_chain: VecDeque<QueuedFrame>,
    frames_total_bytes: usize,
    start_silence_bytes: usize,
    underrun_warn_bytes: usize,
    underrun_total_bytes: usize,
    first_play_date: VlcTick,
    started: bool,
    draining: bool,
    timing_report_last_written_bytes: usize,
    timing_report_delay_bytes: usize,
    first_pts: VlcTick,
}

impl Default for LockedState {
    fn default() -> Self {
        Self {
            frame_chain: VecDeque::new(),
            frames_total_bytes: 0,
            start_silence_bytes: 0,
            underrun_warn_bytes: 0,
            underrun_total_bytes: 0,
            first_play_date: VLC_TICK_INVALID,
            started: false,
            draining: false,
            timing_report_last_written_bytes: 0,
            timing_report_delay_bytes: 0,
            first_pts: VLC_TICK_INVALID,
        }
    }
}

/// Core Android AAudio stream state machine (`struct sys` + `aout_stream_t` methods).
pub struct AaudioStream {
    cfg: AaudioConfig,
    fmt: AudioSampleFormat,
    options: StreamOptions,
    backend: Arc<dyn AaudioBackend>,
    host: Arc<dyn StreamHost>,
    stream: Option<Arc<dyn AaudioStreamHandle>>,
    dp: Option<Arc<dyn DynamicsProcessingControl>>,
    volume: f32,
    muted: bool,
    error: bool,
    chans_to_reorder: u8,
    chan_table: [u8; AOUT_CHAN_MAX],
    locked: Mutex<LockedState>,
}

impl AaudioStream {
    /// Opens and configures an AAudio output stream (`Start`).
    pub fn start(
        fmt: &mut AudioSampleFormat,
        adev: AndroidAudioDeviceType,
        options: StreamOptions,
        backend: Arc<dyn AaudioBackend>,
        host: Arc<dyn StreamHost>,
    ) -> VlcResult<Self> {
        if !fmt.is_linear() {
            return Err(VlcError::Generic("AAudio requires linear PCM format".into()));
        }

        backend.load_symbols()?;

        if adev == AndroidAudioDeviceType::Stereo {
            fmt.physical_channels = AOUT_CHANS_STEREO;
            fmt.prepare();
        }

        let mut this = Self {
            cfg: AaudioConfig::default(),
            fmt: fmt.clone(),
            options,
            backend,
            host,
            stream: None,
            dp: None,
            volume: 1.0,
            muted: false,
            error: false,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            locked: Mutex::new(LockedState::default()),
        };

        this.prepare_audio_format(fmt);
        this.open_aaudio_stream()?;

        let handle = this
            .stream
            .as_ref()
            .ok_or_else(|| VlcError::Generic("AAudio stream missing after open".into()))?;

        let sample_rate = handle.get_sample_rate();
        if sample_rate <= 0 {
            this.close_aaudio_stream();
            return Err(VlcError::Generic("AAudio returned invalid sample rate".into()));
        }
        this.fmt.rate = sample_rate as u32;
        fmt.rate = sample_rate as u32;

        this.cfg.session_id = handle.get_session_id();
        if this.cfg.session_id != AAUDIO_SESSION_ID_NONE {
            this.dp = this.backend.attach_dynamics_processing(this.cfg.session_id);
        }
        if this.dp.is_none() {
            this.host.log(
                LogLevel::Warn,
                "failed to attach DynamicsProcessing to the stream",
            );
        }

        this.cfg.device_id = handle.get_device_id();
        this.host.log(LogLevel::Debug, "using AAudio API");
        Ok(this)
    }

    /// Returns the active resolved configuration.
    pub fn config(&self) -> &AaudioConfig {
        &self.cfg
    }

    /// Returns the active resolved sample format.
    pub fn format(&self) -> &AudioSampleFormat {
        &self.fmt
    }

    /// Returns the current linear volume factor (cubic-scaled if > 1.0).
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Returns whether the stream is currently muted.
    pub fn is_muted(&self) -> bool {
        self.muted
    }

    /// Returns whether the stream has encountered an unrecovered AAudio error.
    pub fn has_error(&self) -> bool {
        self.error
    }

    fn log_aaudio_error(&self, msg: &str, result: AaudioResult) {
        self.host
            .log(LogLevel::Error, &format!("{msg}: {}", result.as_text()));
    }

    fn get_state(&self) -> AaudioStreamState {
        if self.error {
            return AaudioStreamState::Uninitialized;
        }
        match &self.stream {
            Some(as_handle) => as_handle.get_state(),
            None => AaudioStreamState::Uninitialized,
        }
    }

    fn wait_state(&mut self, target_state: AaudioStreamState) -> VlcResult<()> {
        if self.error {
            return Err(VlcError::Generic("stream in error state".into()));
        }
        let as_handle = self
            .stream
            .as_ref()
            .ok_or_else(|| VlcError::Generic("no active AAudio stream".into()))?;

        let mut current_state = as_handle.get_state();
        while current_state != target_state {
            match as_handle.wait_for_state_change(current_state, WAIT_TIMEOUT_TICKS) {
                Ok(next_state) => current_state = next_state,
                Err(_) => {
                    self.error = true;
                    return Err(VlcError::Timeout);
                }
            }
        }
        Ok(())
    }

    fn request_start(&mut self) -> VlcResult<()> {
        let res = self
            .stream
            .as_ref()
            .map_or(AaudioResult::ErrorInvalidHandle, |s| s.request_start());
        if res == AaudioResult::Ok {
            return Ok(());
        }
        self.log_aaudio_error("Failed to start AAudio stream", res);
        self.error = true;
        Err(VlcError::Generic(res.as_text().to_string()))
    }

    fn request_stop(&mut self) -> VlcResult<()> {
        let res = self
            .stream
            .as_ref()
            .map_or(AaudioResult::ErrorInvalidHandle, |s| s.request_stop());
        if res == AaudioResult::Ok {
            return Ok(());
        }
        self.log_aaudio_error("Failed to stop AAudio stream", res);
        self.error = true;
        Err(VlcError::Generic(res.as_text().to_string()))
    }

    fn request_pause(&mut self) -> VlcResult<()> {
        let res = self
            .stream
            .as_ref()
            .map_or(AaudioResult::ErrorInvalidHandle, |s| s.request_pause());
        if res == AaudioResult::Ok {
            return Ok(());
        }
        self.log_aaudio_error("Failed to pause AAudio stream", res);
        self.error = true;
        Err(VlcError::Generic(res.as_text().to_string()))
    }

    fn request_flush(&mut self) -> VlcResult<()> {
        let res = self
            .stream
            .as_ref()
            .map_or(AaudioResult::ErrorInvalidHandle, |s| s.request_flush());
        if res == AaudioResult::Ok {
            return Ok(());
        }
        self.log_aaudio_error("Failed to flush AAudio stream", res);
        self.error = true;
        Err(VlcError::Generic(res.as_text().to_string()))
    }

    fn prepare_audio_format(&mut self, fmt: &mut AudioSampleFormat) {
        self.cfg.device_id = AAUDIO_UNSPECIFIED;
        self.cfg.session_id = if self.options.audiotrack_session_id == 0 {
            AAUDIO_SESSION_ID_ALLOCATE
        } else {
            self.options.audiotrack_session_id
        };

        if !self.backend.supports_channel_mask() {
            let channels = self.fmt.nb_channels();
            if channels > 7 {
                self.fmt.physical_channels = AOUT_CHANS_7_1;
            } else if channels > 5 {
                self.fmt.physical_channels = AOUT_CHANS_5_1;
            } else if channels == 1 {
                self.fmt.physical_channels = AOUT_CHAN_LEFT;
            } else {
                self.fmt.physical_channels = AOUT_CHANS_STEREO;
            }
            fmt.physical_channels = self.fmt.physical_channels;
            fmt.prepare();
        }

        if fmt.format == VLC_CODEC_S16N {
            self.cfg.format = AaudioFormat::PcmI16;
        } else {
            if fmt.format != VLC_CODEC_FL32 {
                fmt.format = VLC_CODEC_FL32;
                fmt.bytes_per_frame = 4 * fmt.channels as u32;
            }
            self.cfg.format = AaudioFormat::PcmFloat;
        }

        if fmt.channel_type == AudioChannelType::Ambisonics {
            fmt.channel_type = AudioChannelType::Bitmap;
            self.cfg.low_latency = true;
        } else {
            self.cfg.low_latency = self.options.low_delay;
        }

        self.fmt = fmt.clone();
    }

    fn open_aaudio_stream(&mut self) -> VlcResult<()> {
        let (chans_to_reorder, chan_table) = check_channel_reorder(self.fmt.physical_channels);
        self.chans_to_reorder = chans_to_reorder;
        self.chan_table = chan_table;

        let channel_mask = if self.backend.supports_channel_mask() {
            Some(vlc_mask_to_aaudio(self.fmt.physical_channels))
        } else {
            None
        };

        let usage = self
            .options
            .role
            .as_deref()
            .map(get_usage_from_vlc_role)
            .unwrap_or(AaudioUsage::Media);

        let performance_mode = if self.cfg.low_latency {
            Some(AaudioPerformanceMode::LowLatency)
        } else {
            None
        };

        let builder_cfg = AaudioBuilderConfig {
            format: self.cfg.format,
            channel_mask,
            channel_count: self.fmt.channels,
            session_id: self.cfg.session_id,
            usage,
            performance_mode,
            device_id: self.cfg.device_id,
        };

        match self.backend.open_stream(&builder_cfg) {
            Ok(as_handle) => {
                self.stream = Some(as_handle);
                Ok(())
            }
            Err(res) => {
                self.log_aaudio_error("Failed to open AAudio stream", res);
                Err(VlcError::Generic(res.as_text().to_string()))
            }
        }
    }

    fn close_aaudio_stream(&mut self) {
        if !self.error {
            let _ = self.request_stop();
            if self.wait_state(AaudioStreamState::Stopped).is_err() {
                self.host
                    .log(LogLevel::Warn, "Error waiting for stopped state");
            }
        }
        if let Some(as_handle) = self.stream.take() {
            let _ = as_handle.close();
        }
        self.error = false;
    }

    fn get_frame_timestamp_locked(&self) -> Result<(i64, VlcTick), ()> {
        let Some(as_handle) = &self.stream else {
            return Err(());
        };
        match as_handle.get_timestamp_monotonic() {
            Ok((pos_frames, time_ns)) => {
                if pos_frames <= 0 {
                    return Err(());
                }
                Ok((pos_frames, vlc_tick_from_ns(time_ns)))
            }
            Err(res) => {
                self.log_aaudio_error("AAudioStream_getTimestamp failed", res);
                Err(())
            }
        }
    }

    /// Enqueues an audio frame for playback (`Play`).
    pub fn play(&mut self, mut frame: VlcFrame, date: VlcTick) {
        let state = self.get_state();
        if state == AaudioStreamState::Open {
            if self.request_start().is_err() {
                return;
            }
        } else if state != AaudioStreamState::Starting && state != AaudioStreamState::Started {
            return;
        }

        if self.chans_to_reorder > 0 {
            channel_reorder(
                &mut frame.data,
                self.chans_to_reorder,
                &self.chan_table,
                self.fmt.format,
            );
        }

        let underrun_bytes = {
            let mut guard = match self.locked.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };

            if !guard.started {
                let now = self.host.now_ticks();
                guard.first_play_date = date - bytes_to_ticks(&self.fmt, guard.frames_total_bytes);
                if guard.first_pts == VLC_TICK_INVALID {
                    guard.first_pts = frame.pts;
                }
                let delta = guard.first_play_date - now;
                if guard.first_play_date > now {
                    self.host
                        .log(LogLevel::Debug, &format!("deferring start ({delta} us)"));
                } else {
                    self.host
                        .log(LogLevel::Debug, &format!("starting late ({delta} us)"));
                }
            }

            let frame_len = frame.data.len();
            guard
                .frame_chain
                .push_back(QueuedFrame { frame, offset: 0 });
            guard.frames_total_bytes += frame_len;

            let underrun = guard.underrun_warn_bytes;
            guard.underrun_warn_bytes = 0;
            underrun
        };

        if underrun_bytes > 0 {
            let us = bytes_to_ticks(&self.fmt, underrun_bytes);
            self.host
                .log(LogLevel::Warn, &format!("underflow of {us} us"));
        }
    }

    /// Pulls `num_frames` of audio into `out_buf` (`DataCallback`).
    pub fn data_callback(&self, out_buf: &mut [u8], num_frames: i32) -> AaudioDataCallbackResult {
        if num_frames <= 0 {
            return AaudioDataCallbackResult::Continue;
        }
        let target_bytes = frames_to_bytes(&self.fmt, num_frames as u64).min(out_buf.len());
        let mut cursor = 0usize;
        let mut pending_timing: Option<(VlcTick, VlcTick)> = None;
        let mut emit_drained = false;
        let mut result = AaudioDataCallbackResult::Continue;

        {
            let mut guard = match self.locked.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            let locked = &mut *guard;
            let state = self.get_state();

            if !locked.started {
                let tocopy = if locked.first_play_date == VLC_TICK_INVALID {
                    target_bytes
                } else {
                    let now = self.host.now_ticks();
                    let silence_ticks = locked.first_play_date - now;
                    if silence_ticks > 0 {
                        ticks_to_bytes(&self.fmt, silence_ticks).min(target_bytes)
                    } else {
                        0
                    }
                };

                if tocopy > 0 {
                    out_buf[cursor..cursor + tocopy].fill(0);
                    cursor += tocopy;
                    locked.start_silence_bytes += tocopy;
                }
            }

            while cursor < target_bytes {
                let remaining_bytes = target_bytes - cursor;
                let Some(front) = locked.frame_chain.front_mut() else {
                    if !locked.draining {
                        locked.underrun_warn_bytes += remaining_bytes;
                        locked.underrun_total_bytes += remaining_bytes;
                        result = AaudioDataCallbackResult::Continue;
                    } else {
                        result = AaudioDataCallbackResult::Stop;
                        emit_drained = true;
                    }
                    out_buf[cursor..target_bytes].fill(0);
                    break;
                };

                let avail = front.remaining();
                let tocopy = avail.min(remaining_bytes);

                locked.started = true;
                locked.frames_total_bytes = locked.frames_total_bytes.saturating_sub(tocopy);
                locked.timing_report_last_written_bytes += tocopy;

                if state == AaudioStreamState::Started
                    && locked.timing_report_last_written_bytes >= locked.timing_report_delay_bytes
                {
                    if let Ok((pos_frames, mut system_ts)) = self.get_frame_timestamp_locked() {
                        let mut pos_ticks = frames_to_ticks(&self.fmt, pos_frames);
                        let underrun_ticks = bytes_to_ticks(&self.fmt, locked.underrun_total_bytes);
                        if pos_ticks > underrun_ticks {
                            pos_ticks -= underrun_ticks;
                            locked.timing_report_last_written_bytes = 0;
                            locked.timing_report_delay_bytes =
                                ticks_to_bytes(&self.fmt, TIMING_REPORT_DELAY_TICKS);
                            system_ts += bytes_to_ticks(&self.fmt, locked.start_silence_bytes);
                            pending_timing = Some((system_ts, pos_ticks + locked.first_pts));
                        }
                    }
                }

                let src = &front.slice()[..tocopy];
                out_buf[cursor..cursor + tocopy].copy_from_slice(src);
                cursor += tocopy;
                front.offset += tocopy;

                if front.remaining() == 0 {
                    locked.frame_chain.pop_front();
                }
            }
        }

        if let Some((system_ts, delay_pts)) = pending_timing {
            self.host.timing_report(system_ts, delay_pts);
        }
        if emit_drained {
            self.host.drained_report();
        }
        result
    }

    /// Handles an asynchronous AAudio stream error/disconnect (`ErrorCallback`).
    pub fn error_callback(&self, error: AaudioResult) {
        self.log_aaudio_error("AAudio stream error or disconnected:", error);
        self.host.restart_request(false);
    }

    /// Pauses or resumes the stream (`Pause`).
    pub fn pause(&mut self, pause: bool, _pause_date: VlcTick) {
        let state = self.get_state();
        if state == AaudioStreamState::Flushed {
            return;
        }

        if pause {
            if state == AaudioStreamState::Starting || state == AaudioStreamState::Started {
                let _ = self.request_pause();
            }
            let state = self.get_state();
            if state == AaudioStreamState::Pausing
                && self.wait_state(AaudioStreamState::Paused).is_err()
            {
                let mut guard = match self.locked.lock() {
                    Ok(g) => g,
                    Err(poisoned) => poisoned.into_inner(),
                };
                guard.started = false;
            }
        } else if state == AaudioStreamState::Pausing || state == AaudioStreamState::Paused {
            let _ = self.request_start();
        }
    }

    /// Flushes queued audio and reopens the AAudio stream (`Flush`).
    pub fn flush(&mut self) {
        let state = self.get_state();
        if state == AaudioStreamState::Uninitialized {
            self.reopen_after_flush();
            return;
        }
        if state == AaudioStreamState::Open {
            return;
        }

        if state != AaudioStreamState::Pausing
            && state != AaudioStreamState::Paused
            && self.request_pause().is_err()
        {
            self.reopen_after_flush();
            return;
        }

        let state = self.get_state();
        if state == AaudioStreamState::Pausing && self.wait_state(AaudioStreamState::Paused).is_err()
        {
            self.reopen_after_flush();
            return;
        }

        if self.request_flush().is_err() {
            self.reopen_after_flush();
            return;
        }

        let _ = self.wait_state(AaudioStreamState::Flushed);
        self.reopen_after_flush();
    }

    fn reopen_after_flush(&mut self) {
        self.close_aaudio_stream();

        {
            let mut guard = match self.locked.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.frame_chain.clear();
            guard.frames_total_bytes = 0;
            guard.started = false;
            guard.draining = false;
            guard.first_pts = VLC_TICK_INVALID;
            guard.first_play_date = VLC_TICK_INVALID;
            guard.start_silence_bytes = 0;
            guard.timing_report_last_written_bytes = 0;
            guard.timing_report_delay_bytes = 0;
            guard.underrun_warn_bytes = 0;
            guard.underrun_total_bytes = 0;
        }

        if self.open_aaudio_stream().is_err() {
            self.error = true;
            return;
        }

        if let Some(as_handle) = &self.stream {
            let new_rate = as_handle.get_sample_rate();
            if new_rate > 0 && new_rate as u32 != self.fmt.rate {
                self.host.log(
                    LogLevel::Error,
                    &format!(
                        "rate changed after flush, from {} to {}",
                        self.fmt.rate, new_rate
                    ),
                );
                self.host.restart_request(false);
            }
        }
    }

    /// Marks the stream as draining so the callback stops once FIFO empties (`Drain`).
    pub fn drain(&self) {
        let first_play_invalid = {
            let mut guard = match self.locked.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.draining = true;
            guard.first_play_date == VLC_TICK_INVALID
        };

        if first_play_invalid {
            self.host.drained_report();
        }
    }

    /// Updates software/DynamicsProcessing gain (`VolumeSet`).
    pub fn volume_set(&mut self, mut vol: f32) {
        if vol > 1.0 {
            vol = vol * vol * vol;
        }
        self.volume = vol;

        if self.muted {
            return;
        }
        if let Some(dp) = &self.dp {
            if dp.set_volume(vol).is_err() {
                self.host.log(
                    LogLevel::Warn,
                    "failed to set the volume via DynamicsProcessing",
                );
            }
        }
    }

    /// Mutes or unmutes output via DynamicsProcessing (`MuteSet`).
    pub fn mute_set(&mut self, mute: bool) {
        self.muted = mute;
        if let Some(dp) = &self.dp {
            let target = if mute { 0.0 } else { self.volume };
            if dp.set_volume(target).is_err() {
                self.host
                    .log(LogLevel::Warn, "failed to mute via DynamicsProcessing");
            }
        }
    }

    /// Stops and releases the AAudio stream and queued frames (`Stop`).
    pub fn stop(mut self) {
        if self.stream.is_some() {
            self.close_aaudio_stream();
        }
        self.dp = None;
        if let Ok(mut guard) = self.locked.lock() {
            guard.frame_chain.clear();
            guard.frames_total_bytes = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};

    struct MockHost {
        now: AtomicI64,
        timings: Mutex<Vec<(VlcTick, VlcTick)>>,
        drained_count: AtomicUsize,
        restart_count: AtomicUsize,
    }

    impl MockHost {
        fn new(now: VlcTick) -> Self {
            Self {
                now: AtomicI64::new(now),
                timings: Mutex::new(Vec::new()),
                drained_count: AtomicUsize::new(0),
                restart_count: AtomicUsize::new(0),
            }
        }
    }

    impl StreamHost for MockHost {
        fn log(&self, _level: LogLevel, _msg: &str) {}

        fn timing_report(&self, system_ts: VlcTick, delay_pts: VlcTick) {
            self.timings.lock().unwrap().push((system_ts, delay_pts));
        }

        fn drained_report(&self) {
            self.drained_count.fetch_add(1, Ordering::SeqCst);
        }

        fn restart_request(&self, _flush: bool) {
            self.restart_count.fetch_add(1, Ordering::SeqCst);
        }

        fn now_ticks(&self) -> VlcTick {
            self.now.load(Ordering::SeqCst)
        }
    }

    struct MockStreamHandle {
        state: Mutex<AaudioStreamState>,
        sample_rate: i32,
        session_id: i32,
        device_id: i32,
        timestamp: Mutex<(i64, i64)>,
        closed: AtomicBool,
    }

    impl MockStreamHandle {
        fn new(rate: i32) -> Self {
            Self {
                state: Mutex::new(AaudioStreamState::Open),
                sample_rate: rate,
                session_id: 42,
                device_id: 7,
                timestamp: Mutex::new((48_000, 5_000_000_000)),
                closed: AtomicBool::new(false),
            }
        }
    }

    impl AaudioStreamHandle for MockStreamHandle {
        fn request_start(&self) -> AaudioResult {
            *self.state.lock().unwrap() = AaudioStreamState::Started;
            AaudioResult::Ok
        }

        fn request_stop(&self) -> AaudioResult {
            *self.state.lock().unwrap() = AaudioStreamState::Stopped;
            AaudioResult::Ok
        }

        fn request_pause(&self) -> AaudioResult {
            *self.state.lock().unwrap() = AaudioStreamState::Paused;
            AaudioResult::Ok
        }

        fn request_flush(&self) -> AaudioResult {
            *self.state.lock().unwrap() = AaudioStreamState::Flushed;
            AaudioResult::Ok
        }

        fn get_state(&self) -> AaudioStreamState {
            *self.state.lock().unwrap()
        }

        fn wait_for_state_change(
            &self,
            _current_state: AaudioStreamState,
            _timeout_ticks: VlcTick,
        ) -> Result<AaudioStreamState, AaudioResult> {
            Ok(*self.state.lock().unwrap())
        }

        fn get_sample_rate(&self) -> i32 {
            self.sample_rate
        }

        fn get_session_id(&self) -> i32 {
            self.session_id
        }

        fn get_device_id(&self) -> i32 {
            self.device_id
        }

        fn get_timestamp_monotonic(&self) -> Result<(i64, i64), AaudioResult> {
            Ok(*self.timestamp.lock().unwrap())
        }

        fn close(&self) -> AaudioResult {
            self.closed.store(true, Ordering::SeqCst);
            AaudioResult::Ok
        }
    }

    struct MockDp {
        last_volume: Mutex<Option<f32>>,
    }

    impl DynamicsProcessingControl for MockDp {
        fn set_volume(&self, vol: f32) -> VlcResult<()> {
            *self.last_volume.lock().unwrap() = Some(vol);
            Ok(())
        }
    }

    struct MockBackend {
        supports_mask: bool,
        rate: i32,
        dp: Arc<MockDp>,
    }

    impl AaudioBackend for MockBackend {
        fn supports_channel_mask(&self) -> bool {
            self.supports_mask
        }

        fn load_symbols(&self) -> VlcResult<()> {
            Ok(())
        }

        fn open_stream(
            &self,
            _cfg: &AaudioBuilderConfig,
        ) -> Result<Arc<dyn AaudioStreamHandle>, AaudioResult> {
            Ok(Arc::new(MockStreamHandle::new(self.rate)))
        }

        fn attach_dynamics_processing(
            &self,
            _session_id: i32,
        ) -> Option<Arc<dyn DynamicsProcessingControl>> {
            Some(self.dp.clone())
        }
    }

    #[test]
    fn test_role_usage_and_channel_mask_mapping() {
        assert_eq!(
            get_usage_from_vlc_role("communication"),
            AaudioUsage::VoiceCommunication
        );
        assert_eq!(get_usage_from_vlc_role("game"), AaudioUsage::Game);
        assert_eq!(
            get_usage_from_vlc_role("notification"),
            AaudioUsage::NotificationEvent
        );
        assert_eq!(get_usage_from_vlc_role("unknown_role"), AaudioUsage::Media);

        let aaudio_51 = vlc_mask_to_aaudio(AOUT_CHANS_5_1);
        assert_eq!(
            aaudio_51,
            AAUDIO_CHANNEL_FRONT_LEFT
                | AAUDIO_CHANNEL_FRONT_RIGHT
                | AAUDIO_CHANNEL_FRONT_CENTER
                | AAUDIO_CHANNEL_LOW_FREQUENCY
                | AAUDIO_CHANNEL_BACK_LEFT
                | AAUDIO_CHANNEL_BACK_RIGHT
        );
    }

    #[test]
    fn test_ticks_frames_bytes_conversions() {
        let fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            bytes_per_frame: 4,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        };

        assert_eq!(frames_to_bytes(&fmt, 480), 1920);
        assert_eq!(bytes_to_frames(&fmt, 1920), 480);
        assert_eq!(frames_to_ticks(&fmt, 48_000), CLOCK_FREQ);
        assert_eq!(ticks_to_frames(&fmt, vlc_tick_from_ms(10)), 480);
        assert_eq!(ticks_to_bytes(&fmt, vlc_tick_from_ms(10)), 1920);
    }

    #[test]
    fn test_play_silence_padding_callback_and_drain() {
        let dp = Arc::new(MockDp {
            last_volume: Mutex::new(None),
        });
        let backend = Arc::new(MockBackend {
            supports_mask: true,
            rate: 48_000,
            dp: dp.clone(),
        });
        let host = Arc::new(MockHost::new(vlc_tick_from_ms(100)));

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 44_100,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
            bytes_per_frame: 4,
            frame_length: 1,
            channel_type: AudioChannelType::Bitmap,
        };

        let mut stream = AaudioStream::start(
            &mut fmt,
            AndroidAudioDeviceType::Default,
            StreamOptions::default(),
            backend,
            host.clone(),
        )
        .expect("start succeeds");

        // Sample rate is overridden to native device rate (48000 Hz).
        assert_eq!(fmt.rate, 48_000);

        // Schedule playback 5 ms in the future (240 frames = 960 bytes of initial silence).
        let payload = vec![0x5Au8; 1920];
        let mut frame = VlcFrame::new(payload);
        frame.pts = vlc_tick_from_ms(200);
        stream.play(frame, vlc_tick_from_ms(105));

        let mut out = vec![0xFFu8; 3840];
        let res = stream.data_callback(&mut out, 960);
        assert_eq!(res, AaudioDataCallbackResult::Continue);
        // First 960 bytes are zeroed silence, next 1920 bytes are PCM, last 960 bytes are underrun silence.
        assert!(out[..960].iter().all(|&b| b == 0));
        assert!(out[960..2880].iter().all(|&b| b == 0x5A));
        assert!(out[2880..].iter().all(|&b| b == 0));
        assert_eq!(host.timings.lock().unwrap().len(), 1);

        // Draining an empty FIFO stops callback and emits DrainedReport.
        stream.drain();
        let res2 = stream.data_callback(&mut out, 240);
        assert_eq!(res2, AaudioDataCallbackResult::Stop);
        assert_eq!(host.drained_count.load(Ordering::SeqCst), 1);

        stream.volume_set(2.0);
        assert_eq!(*dp.last_volume.lock().unwrap(), Some(8.0));
        stream.mute_set(true);
        assert_eq!(*dp.last_volume.lock().unwrap(), Some(0.0));
        stream.stop();
    }

    #[test]
    fn test_flush_and_rate_change_triggers_restart() {
        let dp = Arc::new(MockDp {
            last_volume: Mutex::new(None),
        });
        let backend = Arc::new(MockBackend {
            supports_mask: false,
            rate: 48_000,
            dp,
        });
        let host = Arc::new(MockHost::new(vlc_tick_from_ms(50)));
        let mut fmt = AudioSampleFormat::default();

        let mut stream = AaudioStream::start(
            &mut fmt,
            AndroidAudioDeviceType::Stereo,
            StreamOptions::default(),
            backend,
            host.clone(),
        )
        .expect("start succeeds");

        stream.play(VlcFrame::new(vec![1u8; 64]), vlc_tick_from_ms(50));
        stream.flush();
        assert_eq!(host.restart_count.load(Ordering::SeqCst), 0);

        // Flushing an already-open stream before playback resumes is a no-op; start playback
        // again with a mismatched sample rate to verify reopen detects the rate change.
        stream.fmt.rate = 44_100;
        stream.flush();
        assert_eq!(host.restart_count.load(Ordering::SeqCst), 0);

        stream.play(VlcFrame::new(vec![1u8; 64]), vlc_tick_from_ms(60));
        stream.flush();
        assert_eq!(host.restart_count.load(Ordering::SeqCst), 1);
        stream.stop();
    }
}
