//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/audiotrack.c`.
//!
//! Upstream source: `modules/audio_output/android/audiotrack.c`
//! Copyright © 2012-2015 VLC authors and VideoLAN, VideoLabs
//! Authors: Thomas Guillem <thomas@gllm.fr>, Ming Hu <tewilove@gmail.com>
//!
//! License: LGPL-2.1-or-later (and GPL-2.0-or-later where applicable in MediaStrike).
//!
//! This module implements the Android `AudioTrack` audio output state machine,
//! format negotiation (PCM and IEC 61937 / encoded passthrough), 32-bit
//! playback-head / `AudioTimestamp` wrap tracking, IEC 61937 burst unwrapping,
//! channel reordering, cubic volume / `DynamicsProcessing` gain routing,
//! timing reporting, and error/dead-object recovery in 100% safe pure Rust.

use std::collections::VecDeque;

use crate::prelude::*;

// ============================================================================
// Constants & FourCC / Channel Definitions
// ============================================================================

/// Number of samples used by legacy smoothed position tracking.
pub const SMOOTHPOS_SAMPLE_COUNT: usize = 10;
/// Polling interval for smoothed position tracking (30 ms).
pub const SMOOTHPOS_INTERVAL_US: VlcTick = vlc_tick_from_ms(30);
/// Minimum interval between `AudioTimestamp` queries (500 ms).
pub const AUDIOTIMESTAMP_INTERVAL_US: VlcTick = vlc_tick_from_ms(500);
/// Maximum AudioTrack internal buffer duration (750 ms).
pub const AUDIOTRACK_MAX_BUFFER_US: VlcTick = vlc_tick_from_ms(750);
/// Delay between periodic timing reports once streaming stabilizes (1000 ms).
pub const TIMING_REPORT_DELAY_TICKS: VlcTick = vlc_tick_from_ms(1000);
/// Size of the staging JNI transfer buffer in playback time (50 ms).
pub const JARRAY_SIZE_US: VlcTick = vlc_tick_from_ms(50);
/// Minimum wait duration when the AudioTrack buffer is full (10 ms).
pub const MIN_WAIT_US: VlcTick = 10_000;
/// Default VLC thread name for AudioTrack operations.
pub const THREAD_NAME: &str = "android_audiotrack";
/// Maximum channel count supported by Android audio devices (`ANDROID_AUDIO_DEVICE_MAX_CHANNELS`).
pub const ANDROID_AUDIO_DEVICE_MAX_CHANNELS: u32 = 8;
/// Maximum number of mapped VLC channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;
/// IEC 61937 S/PDIF burst header size in bytes.
pub const SPDIF_HEADER_SIZE: usize = 8;

// Audio channel bitmasks from `include/vlc_es.h`.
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

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Android channel order matching `android_channel_order[]` in `modules/audio_output/android/device.h`.
pub const ANDROID_CHANNEL_ORDER: [u16; 15] = [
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
];

// Audio FourCCs from `include/vlc_fourcc.h` and `include/vlc_aout.h`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");

/// Sorted list of VLC `"role"` values that map to `AudioAttributes.CONTENT_TYPE_MOVIE`.
pub const VIDEO_ROLES: [&str; 3] = ["production", "test", "video"];

// ============================================================================
// Android JNI Constant & Capability Mirrors (`jfields`)
// ============================================================================

/// Mirrors `jfields.AudioTrack` constants and method availability flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrackJniFields {
    pub has_ctor_21: bool,
    pub has_write_v23: bool,
    pub has_write_short_v23: bool,
    pub has_write_float: bool,
    pub has_get_buffer_size_in_frames: bool,
    pub has_get_latency: bool,
    pub has_get_timestamp: bool,
    pub has_get_native_output_sample_rate: bool,
    pub has_set_volume: bool,
    pub state_initialized: i32,
    pub mode_stream: i32,
    pub error: i32,
    pub error_bad_value: i32,
    pub error_invalid_operation: i32,
    pub write_non_blocking: i32,
}

impl Default for AudioTrackJniFields {
    fn default() -> Self {
        Self {
            has_ctor_21: true,
            has_write_v23: true,
            has_write_short_v23: true,
            has_write_float: false,
            has_get_buffer_size_in_frames: true,
            has_get_latency: true,
            has_get_timestamp: true,
            has_get_native_output_sample_rate: true,
            has_set_volume: true,
            state_initialized: 1,
            mode_stream: 1,
            error: -1,
            error_bad_value: -2,
            error_invalid_operation: -3,
            write_non_blocking: 1,
        }
    }
}

/// Mirrors `jfields.AudioAttributes` constants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioAttributesJniFields {
    pub usage_media: i32,
    pub content_type_movie: i32,
    pub content_type_music: i32,
}

impl Default for AudioAttributesJniFields {
    fn default() -> Self {
        Self {
            usage_media: 1,
            content_type_movie: 3,
            content_type_music: 2,
        }
    }
}

/// Mirrors `jfields.AudioFormat` constants and capability flags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFormatJniFields {
    pub encoding_pcm_8bit: i32,
    pub encoding_pcm_16bit: i32,
    pub encoding_pcm_float: i32,
    pub has_encoding_pcm_float: bool,
    pub encoding_iec61937: i32,
    pub has_encoding_iec61937: bool,
    pub encoding_ac3: i32,
    pub has_encoding_ac3: bool,
    pub encoding_e_ac3: i32,
    pub has_encoding_e_ac3: bool,
    pub encoding_dts: i32,
    pub has_encoding_dts: bool,
    pub encoding_dts_hd: i32,
    pub has_encoding_dts_hd: bool,
    pub encoding_dolby_truehd: i32,
    pub has_encoding_dolby_truehd: bool,
    pub channel_out_mono: i32,
    pub channel_out_stereo: i32,
    pub channel_out_front_left: i32,
    pub channel_out_front_right: i32,
    pub channel_out_back_left: i32,
    pub channel_out_back_right: i32,
    pub channel_out_front_center: i32,
    pub channel_out_low_frequency: i32,
    pub channel_out_back_center: i32,
    pub channel_out_5point1: i32,
    pub channel_out_side_left: i32,
    pub channel_out_side_right: i32,
    pub has_channel_out_side: bool,
}

impl Default for AudioFormatJniFields {
    fn default() -> Self {
        Self {
            encoding_pcm_8bit: 3,
            encoding_pcm_16bit: 2,
            encoding_pcm_float: 4,
            has_encoding_pcm_float: false,
            encoding_iec61937: 13,
            has_encoding_iec61937: true,
            encoding_ac3: 5,
            has_encoding_ac3: true,
            encoding_e_ac3: 6,
            has_encoding_e_ac3: true,
            encoding_dts: 7,
            has_encoding_dts: true,
            encoding_dts_hd: 8,
            has_encoding_dts_hd: true,
            encoding_dolby_truehd: 14,
            has_encoding_dolby_truehd: true,
            channel_out_mono: 0x4,
            channel_out_stereo: 0xC,
            channel_out_front_left: 0x4,
            channel_out_front_right: 0x8,
            channel_out_back_left: 0x40,
            channel_out_back_right: 0x80,
            channel_out_front_center: 0x10,
            channel_out_low_frequency: 0x20,
            channel_out_back_center: 0x400,
            channel_out_5point1: 0xFC,
            channel_out_side_left: 0x800,
            channel_out_side_right: 0x1000,
            has_channel_out_side: true,
        }
    }
}

/// Mirrors `jfields.AudioManager` constants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioManagerJniFields {
    pub error_dead_object: i32,
    pub has_error_dead_object: bool,
    pub stream_music: i32,
}

impl Default for AudioManagerJniFields {
    fn default() -> Self {
        Self {
            error_dead_object: -6,
            has_error_dead_object: true,
            stream_music: 3,
        }
    }
}

/// Combined Android audio JNI capability & constant descriptor (`jfields`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrackJniEnv {
    pub audio_track: AudioTrackJniFields,
    pub audio_attributes: AudioAttributesJniFields,
    pub audio_format: AudioFormatJniFields,
    pub audio_manager: AudioManagerJniFields,
    pub has_audio_timestamp_class: bool,
}

impl Default for AudioTrackJniEnv {
    fn default() -> Self {
        Self {
            audio_track: AudioTrackJniFields::default(),
            audio_attributes: AudioAttributesJniFields::default(),
            audio_format: AudioFormatJniFields::default(),
            audio_manager: AudioManagerJniFields::default(),
            has_audio_timestamp_class: true,
        }
    }
}

// ============================================================================
// Core Audio & Device Types
// ============================================================================

/// Mirrors `enum android_audio_device_type` from `device.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AndroidAudioDeviceType {
    #[default]
    Stereo = 0,
    Pcm = 1,
    Encoded = 2,
}

/// Mirrors `audio_channel_type_t` from `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Mirrors `audio_sample_format_t` (`struct audio_format_t`) from `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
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
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 4,
            frame_length: 1,
            bitspersample: 16,
            blockalign: 4,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of channels implied by `physical_channels` (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u8 {
        self.physical_channels.count_ones() as u8
    }

    /// Returns `true` if `format` is a linear PCM sample format (`AOUT_FMT_LINEAR`).
    pub fn is_linear(&self) -> bool {
        aout_bits_per_sample(self.format) != 0
    }

    /// Populates derived channel/sample-size fields (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        self.channels = self.nb_channels();
        let bps = aout_bits_per_sample(self.format);
        if bps != 0 {
            self.bitspersample = bps;
            self.blockalign = (bps / 8) * (self.channels as u32);
            self.bytes_per_frame = self.blockalign;
            self.frame_length = 1;
        }
    }
}

/// Returns bits per sample for linear PCM formats supported by AudioTrack, or `0` for non-linear.
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == VLC_CODEC_U8 {
        8
    } else if format == VLC_CODEC_S16L || format == VLC_CODEC_S16B {
        16
    } else if format == VLC_CODEC_F32L || format == VLC_CODEC_F32B {
        32
    } else {
        0
    }
}

/// Mirrors `AudioTrack.write` strategy (`aout_sys_t::i_write_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum WriteType {
    ByteArray,
    ByteArrayV23,
    ShortArrayV23,
    FloatArray,
}

/// Saved parameters used when creating or recreating an Android `AudioTrack`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioTrackArgs {
    pub rate: u32,
    pub channel_config: i32,
    pub format: i32,
    pub size: usize,
}

/// Construction arguments passed to [`AudioTrackBackend::create_track`].
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioTrackCreateConfig {
    pub rate: u32,
    pub channel_config: i32,
    pub format: i32,
    pub buffer_size: usize,
    pub session_id: i32,
    pub use_api21_builder: bool,
    pub usage: i32,
    pub content_type: i32,
    pub mode: i32,
    pub legacy_stream_type: i32,
}

/// Timestamp snapshot returned by Android `AudioTrack.getTimestamp(AudioTimestamp)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioTimestampData {
    pub frame_position: i64,
    pub nano_time: i64,
}

/// Tracks 32-bit wrap-around for `AudioTrack.getPlaybackHeadPosition()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct HeadPosTracker {
    pub wrap_count: u64,
    pub last: u32,
}

impl HeadPosTracker {
    /// Updates tracker with raw signed 32-bit JNI position and returns extended 64-bit frames.
    pub fn update(&mut self, raw_pos: i32) -> u64 {
        let pos = raw_pos as u32;
        if self.last > pos {
            self.wrap_count = self.wrap_count.saturating_add(1);
        }
        self.last = pos;
        (self.last as u64) + (self.wrap_count << 32)
    }

    pub fn reset(&mut self) {
        self.last = 0;
        self.wrap_count = 0;
    }
}

/// Tracks 32-bit wrap-around for `AudioTimestamp.framePosition`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct TimestampTracker {
    pub enabled: bool,
    pub frame_post_last: i64,
    pub frame_wrap_count: u64,
}

impl TimestampTracker {
    /// Updates tracker with `framePosition` from `AudioTimestamp`. Returns `None` when `0`.
    pub fn update(&mut self, frame_post_last: i64) -> Option<u64> {
        if frame_post_last == 0 {
            return None;
        }
        if self.frame_post_last > frame_post_last {
            self.frame_wrap_count = self.frame_wrap_count.saturating_add(1);
        }
        self.frame_post_last = frame_post_last;
        let pos = (frame_post_last as u64).wrapping_add(self.frame_wrap_count << 32);
        Some(pos)
    }

    pub fn reset(&mut self) {
        self.frame_post_last = 0;
        self.frame_wrap_count = 0;
    }
}

/// Typed staging array mirroring `aout_sys_t::jbuffer`.
#[derive(Debug, Clone, PartialEq)]
pub enum StagingArray {
    None,
    Bytes(Vec<u8>),
    Shorts(Vec<i16>),
    Floats(Vec<f32>),
}

/// Staging transfer buffer mirroring `aout_sys_t::jbuffer`.
#[derive(Debug, Clone, PartialEq)]
pub struct StagingBuffer {
    pub offset: usize,
    pub size: usize,
    pub maxsize: usize,
    pub array: StagingArray,
}

impl Default for StagingBuffer {
    fn default() -> Self {
        Self {
            offset: 0,
            size: 0,
            maxsize: 0,
            array: StagingArray::None,
        }
    }
}

/// Queued audio frame with non-destructive front read offset.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedFrame {
    pub frame: VlcFrame,
    pub read_offset: usize,
}

impl QueuedFrame {
    pub fn new(frame: VlcFrame) -> Self {
        Self {
            frame,
            read_offset: 0,
        }
    }

    pub fn remaining(&self) -> &[u8] {
        &self.frame.data[self.read_offset..]
    }

    pub fn remaining_len(&self) -> usize {
        self.frame.data.len().saturating_sub(self.read_offset)
    }
}

// ============================================================================
// Pure-Rust Backend Abstraction (replaces JNI + DynamicsProcessing + aout callbacks)
// ============================================================================

/// Platform/JNI abstraction for Android `AudioTrack`, `DynamicsProcessing`, and `aout_stream`
/// events, enabling deterministic pure-Rust execution and unit testing.
pub trait AudioTrackBackend {
    fn jni_env(&self) -> &AudioTrackJniEnv;

    /// Returns VLC configuration string `"role"` (if set).
    fn inherit_role(&self) -> Option<String> {
        None
    }

    /// Returns VLC configuration integer `"audiotrack-session-id"` (default `0`).
    fn inherit_session_id(&self) -> i32 {
        0
    }

    fn create_track(&mut self, config: &AudioTrackCreateConfig) -> VlcResult<()>;
    fn release_track(&mut self);
    fn play(&mut self) -> VlcResult<()>;
    fn pause(&mut self) -> VlcResult<()>;
    fn stop(&mut self) -> VlcResult<()>;
    fn flush(&mut self) -> VlcResult<()>;

    fn get_min_buffer_size(&self, rate: u32, channel_config: i32, format: i32) -> i32;
    fn get_native_output_sample_rate(&self, stream_type: i32) -> Option<u32>;
    fn get_buffer_size_in_frames(&self) -> Option<u32>;
    fn get_playback_head_position(&self) -> i32;
    fn get_timestamp(&mut self) -> Option<AudioTimestampData>;
    fn get_latency_ms(&self) -> Option<i32>;
    fn get_audio_session_id(&self) -> i32;

    /// Writes `data` to AudioTrack, returning bytes written or negative Android error code.
    fn write_bytes(&mut self, data: &[u8], non_blocking: bool) -> i32;
    /// Writes `data` shorts to AudioTrack, returning shorts written or negative error code.
    fn write_shorts(&mut self, data: &[i16], non_blocking: bool) -> i32;
    /// Writes `data` floats to AudioTrack, returning floats written or negative error code.
    fn write_floats(&mut self, data: &[f32], non_blocking: bool) -> i32;

    fn set_volume(&mut self, volume: f32) -> VlcResult<()>;
    fn set_stereo_volume(&mut self, left: f32, right: f32) -> VlcResult<()>;

    fn dynamics_processing_new(&mut self, session_id: i32) -> bool;
    fn dynamics_processing_set_volume(&mut self, gain: f32) -> VlcResult<()>;
    fn dynamics_processing_disable(&mut self);
    fn dynamics_processing_delete(&mut self);

    fn on_timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick);
    fn on_gain_request(&mut self, gain: f32);
}

// ============================================================================
// Pure Helper Functions (Math, Role Lookup, IEC 61937, Channel Reorder)
// ============================================================================

/// Converts a frame count to VLC ticks (`vlc_tick_from_samples` / `FRAMES_TO_US`).
pub const fn frames_to_us(nb_frames: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((CLOCK_FREQ as u128 * nb_frames as u128) / rate as u128) as VlcTick
}

/// Converts VLC ticks to frame count (`samples_from_vlc_tick` / `US_TO_FRAMES`).
pub const fn us_to_frames(us: VlcTick, rate: u32) -> u64 {
    if us <= 0 || rate == 0 {
        return 0;
    }
    ((us as u128 * rate as u128) / CLOCK_FREQ as u128) as u64
}

/// Converts a byte count to frames (`BYTES_TO_FRAMES`).
pub const fn bytes_to_frames(bytes: usize, fmt: &AudioSampleFormat) -> u64 {
    if fmt.bytes_per_frame == 0 {
        return 0;
    }
    (bytes as u64 * fmt.frame_length as u64) / fmt.bytes_per_frame as u64
}

/// Converts a frame count to bytes (`FRAMES_TO_BYTES`).
pub const fn frames_to_bytes(frames: u64, fmt: &AudioSampleFormat) -> usize {
    if fmt.frame_length == 0 {
        return 0;
    }
    ((frames * fmt.bytes_per_frame as u64) / fmt.frame_length as u64) as usize
}

/// Converts a byte count to VLC ticks (`BYTES_TO_US`).
pub const fn bytes_to_us(bytes: usize, fmt: &AudioSampleFormat) -> VlcTick {
    frames_to_us(bytes_to_frames(bytes, fmt), fmt.rate)
}

/// Converts VLC ticks to byte count (`US_TO_BYTES`).
pub const fn us_to_bytes(us: VlcTick, fmt: &AudioSampleFormat) -> usize {
    frames_to_bytes(us_to_frames(us, fmt.rate), fmt)
}

/// Mirrors `RoleHasVideoContent` using binary search over [`VIDEO_ROLES`].
pub fn role_has_video_content(role: &str) -> bool {
    VIDEO_ROLES.binary_search(&role).is_ok()
}

/// Mirrors `vlc_android_AudioFormat_FourCCToEncoding` for legacy Android passthrough.
pub fn fourcc_to_android_encoding(
    format: VlcFourcc,
    af: &AudioFormatJniFields,
) -> VlcResult<i32> {
    if format == VLC_CODEC_A52 {
        if !af.has_encoding_ac3 {
            return Err(VlcError::Unsupported("ENCODING_AC3 unavailable".into()));
        }
        Ok(af.encoding_ac3)
    } else if format == VLC_CODEC_EAC3 {
        if !af.has_encoding_e_ac3 {
            return Err(VlcError::Unsupported("ENCODING_E_AC3 unavailable".into()));
        }
        Ok(af.encoding_e_ac3)
    } else if format == VLC_CODEC_DTS {
        if !af.has_encoding_dts {
            return Err(VlcError::Unsupported("ENCODING_DTS unavailable".into()));
        }
        Ok(af.encoding_dts)
    } else {
        Err(VlcError::Unsupported(format!(
            "unsupported passthrough codec {format}"
        )))
    }
}

/// Mirrors `GetPassthroughFmt`: computes AudioTrack encoding and adjusted `AudioSampleFormat`.
pub fn get_passthrough_fmt(
    compat: bool,
    fmt: &mut AudioSampleFormat,
    af: &AudioFormatJniFields,
) -> VlcResult<i32> {
    if !compat && af.has_encoding_iec61937 {
        let at_format = af.encoding_iec61937;
        if fmt.format == VLC_CODEC_TRUEHD || fmt.format == VLC_CODEC_MLP {
            fmt.rate = 192_000;
            fmt.bytes_per_frame = 16;
            // AudioFormat.ENCODING_IEC61937 documentation says stereo,
            // but TrueHD requires 7.1 layout on Android.
            fmt.physical_channels = AOUT_CHANS_7_1;
        } else if fmt.format == VLC_CODEC_DTS {
            fmt.bytes_per_frame = 4;
            fmt.physical_channels = AOUT_CHANS_STEREO;
        } else if fmt.format == VLC_CODEC_DTSHD {
            fmt.physical_channels = AOUT_CHANS_STEREO;
            fmt.rate = 192_000;
            fmt.bytes_per_frame = 16;
        } else if fmt.format == VLC_CODEC_EAC3 {
            fmt.rate = 192_000;
            fmt.physical_channels = AOUT_CHANS_STEREO;
            fmt.bytes_per_frame = 4;
        } else if fmt.format == VLC_CODEC_A52 {
            fmt.physical_channels = AOUT_CHANS_STEREO;
            fmt.bytes_per_frame = 4;
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported IEC61937 codec {}",
                fmt.format
            )));
        }
        fmt.frame_length = 1;
        fmt.channels = fmt.nb_channels();
        fmt.format = VLC_CODEC_SPDIFL;
        Ok(at_format)
    } else {
        let at_format = fourcc_to_android_encoding(fmt.format, af)?;
        fmt.bytes_per_frame = 4;
        fmt.frame_length = 1;
        fmt.physical_channels = AOUT_CHANS_STEREO;
        fmt.channels = 2;
        fmt.format = VLC_CODEC_SPDIFB;
        Ok(at_format)
    }
}

/// Mirrors `ConvertFromIEC61937`: strips the 8-byte IEC 61937 S/PDIF burst header
/// and truncates `frame.data` to the payload length for Android API 23 encoded playback.
pub fn convert_from_iec61937(frame: &mut VlcFrame) -> VlcResult<()> {
    if frame.data.len() < SPDIF_HEADER_SIZE {
        return Err(VlcError::InvalidArg(
            "IEC 61937 buffer shorter than 8-byte S/PDIF header".into(),
        ));
    }

    let burst_type = u16::from_be_bytes([frame.data[4], frame.data[5]]) & 0xFF;
    let length_mul: usize = match burst_type {
        0x01 => 8, // IEC61937_AC3
        0x15 => 1, // IEC61937_EAC3
        0x0B | 0x0C | 0x0D => 8, // IEC61937_DTS1..DTS3
        0x11 => 1, // IEC61937_DTSHD
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unknown IEC 61937 burst type 0x{burst_type:02x}"
            )));
        }
    };

    let raw_length = u16::from_be_bytes([frame.data[6], frame.data[7]]) as usize;
    if raw_length == 0 {
        return Err(VlcError::InvalidArg("zero IEC 61937 payload length".into()));
    }

    let payload_len = raw_length / length_mul;
    if payload_len > frame.data.len() - SPDIF_HEADER_SIZE {
        return Err(VlcError::InvalidArg(
            "IEC 61937 payload length exceeds frame size".into(),
        ));
    }

    frame.data.drain(..SPDIF_HEADER_SIZE);
    frame.data.truncate(payload_len);
    Ok(())
}

/// Computes VLC-to-Android channel reorder table (`aout_CheckChannelReorder`).
/// Returns the number of channels if reordering is needed, or `0` if already in order.
pub fn check_channel_reorder(
    physical_channels: u16,
    chan_table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    // VLC internal order follows ascending bit order in `physical_channels`.
    let mut vlc_chans = [0u16; AOUT_CHAN_MAX];
    let mut nb_chans = 0usize;
    for bit in 0..AOUT_CHAN_MAX {
        let mask = 1u16 << bit;
        if (physical_channels & mask) != 0 {
            vlc_chans[nb_chans] = mask;
            nb_chans += 1;
        }
    }

    let mut out_idx = 0usize;
    let mut needs_reorder = false;
    for &target_chan in &ANDROID_CHANNEL_ORDER {
        if (physical_channels & target_chan) != 0 {
            if let Some(src_idx) = vlc_chans[..nb_chans].iter().position(|&c| c == target_chan) {
                chan_table[src_idx] = out_idx as u8;
                if src_idx != out_idx {
                    needs_reorder = true;
                }
                out_idx += 1;
            }
        }
    }

    if needs_reorder {
        nb_chans as u8
    } else {
        0
    }
}

/// Reorders interleaved PCM samples in-place (`aout_ChannelReorder`).
pub fn channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chan_table: &[u8; AOUT_CHAN_MAX],
    format: VlcFourcc,
) {
    let ch = channels as usize;
    if ch == 0 || ch > AOUT_CHAN_MAX {
        return;
    }
    let sample_size = (aout_bits_per_sample(format) / 8) as usize;
    if sample_size == 0 {
        return;
    }
    let frame_bytes = ch * sample_size;
    if frame_bytes == 0 {
        return;
    }

    let mut tmp = [0u8; AOUT_CHAN_MAX * 4];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        tmp[..frame_bytes].copy_from_slice(frame);
        for src_ch in 0..ch {
            let dst_ch = chan_table[src_ch] as usize;
            if dst_ch < ch {
                let src_off = src_ch * sample_size;
                let dst_off = dst_ch * sample_size;
                frame[dst_off..dst_off + sample_size]
                    .copy_from_slice(&tmp[src_off..src_off + sample_size]);
            }
        }
    }
}

/// Maps VLC physical channel mask to Android `AudioFormat.CHANNEL_OUT_*` bitmask.
pub fn channel_mask_to_android(
    physical_channels: u16,
    af: &AudioFormatJniFields,
) -> VlcResult<i32> {
    match physical_channels {
        AOUT_CHANS_7_1 => Ok(af.channel_out_5point1
            | af.channel_out_side_left
            | af.channel_out_side_right),
        AOUT_CHANS_5_1 => Ok(af.channel_out_5point1),
        AOUT_CHAN_LEFT => Ok(af.channel_out_mono),
        AOUT_CHANS_STEREO => Ok(af.channel_out_stereo),
        other => Err(VlcError::InvalidArg(format!(
            "unsupported physical channel mask 0x{other:04x}"
        ))),
    }
}

// ============================================================================
// AudioTrack Stream State (`aout_sys_t` + lifecycle)
// ============================================================================

/// Mirrors `aout_sys_t` state and AudioTrack stream lifecycle from `audiotrack.c`.
#[derive(Debug, Clone)]
pub struct AudioTrackStreamState {
    pub has_audiotrack: bool,
    pub has_dp: bool,
    pub volume: f32,
    pub mute: bool,
    pub fmt: AudioSampleFormat,
    pub audiotrack_args: AudioTrackArgs,
    pub headpos: HeadPosTracker,
    pub timestamp: TimestampTracker,
    pub max_audiotrack_samples: u32,
    pub encoding_flags: i64,
    pub passthrough: bool,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    pub write_type: WriteType,
    pub thread_running: bool,
    pub thread_paused: bool,
    pub samples_written: u64,
    pub audiotrack_exception: bool,
    pub error: bool,
    pub jbuffer: StagingBuffer,
    pub frame_queue: VecDeque<QueuedFrame>,
    pub timing_report_last_written_bytes: usize,
    pub timing_report_delay_bytes: usize,
    pub first_pts: VlcTick,
    pub last_time_blocked: VlcTick,
    pub last_gain_requested: f32,
}

impl Default for AudioTrackStreamState {
    fn default() -> Self {
        Self {
            has_audiotrack: false,
            has_dp: false,
            volume: 1.0,
            mute: false,
            fmt: AudioSampleFormat::default(),
            audiotrack_args: AudioTrackArgs::default(),
            headpos: HeadPosTracker::default(),
            timestamp: TimestampTracker::default(),
            max_audiotrack_samples: 0,
            encoding_flags: 0,
            passthrough: false,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            write_type: WriteType::ByteArray,
            thread_running: false,
            thread_paused: false,
            samples_written: 0,
            audiotrack_exception: false,
            error: false,
            jbuffer: StagingBuffer::default(),
            frame_queue: VecDeque::new(),
            timing_report_last_written_bytes: 0,
            timing_report_delay_bytes: 0,
            first_pts: VLC_TICK_INVALID,
            last_time_blocked: 0,
            last_gain_requested: 1.0,
        }
    }
}

/// Complete pure-Rust controller pairing [`AudioTrackStreamState`] with an [`AudioTrackBackend`].
pub struct AudioTrackOutput<B: AudioTrackBackend> {
    pub sys: AudioTrackStreamState,
    pub backend: B,
}

impl<B: AudioTrackBackend> AudioTrackOutput<B> {
    pub fn new(backend: B) -> Self {
        Self {
            sys: AudioTrackStreamState::default(),
            backend,
        }
    }

    /// Mirrors `AudioTrack_getPlaybackHeadPosition`.
    pub fn get_playback_head_position(&mut self) -> u64 {
        let raw = self.backend.get_playback_head_position();
        self.sys.headpos.update(raw)
    }

    /// Mirrors `AudioTrack_ResetWrapCount`.
    pub fn reset_wrap_count(&mut self) {
        self.sys.headpos.reset();
        self.sys.timestamp.reset();
    }

    /// Mirrors `AudioTrack_Reset`.
    pub fn reset(&mut self) {
        self.reset_wrap_count();
        self.sys.samples_written = 0;
        self.sys.timing_report_last_written_bytes = 0;
        self.sys.timing_report_delay_bytes = 0;
        self.sys.first_pts = VLC_TICK_INVALID;
    }

    /// Mirrors `AudioTrack_GetLatencyUs`.
    pub fn get_latency_us(&self) -> VlcTick {
        if !self.backend.jni_env().audio_track.has_get_latency {
            return 0;
        }
        if let Some(latency_ms) = self.backend.get_latency_ms() {
            if latency_ms > 0 {
                let latency_us = vlc_tick_from_ms(latency_ms as i64)
                    - frames_to_us(self.sys.max_audiotrack_samples as u64, self.sys.fmt.rate);
                return latency_us.max(0);
            }
        }
        0
    }

    /// Mirrors `AudioTrack_New` (supporting both API 21 Builder and Legacy constructors).
    fn new_audiotrack(
        &mut self,
        rate: u32,
        channel_config: i32,
        format: i32,
        size: usize,
    ) -> VlcResult<()> {
        let jni = self.backend.jni_env().clone();
        let mut session_id = self.backend.inherit_session_id();
        let has_video = self
            .backend
            .inherit_role()
            .as_deref()
            .map(role_has_video_content)
            .unwrap_or(false);

        let config = AudioTrackCreateConfig {
            rate,
            channel_config,
            format,
            buffer_size: size,
            session_id,
            use_api21_builder: jni.audio_track.has_ctor_21,
            usage: jni.audio_attributes.usage_media,
            content_type: if has_video {
                jni.audio_attributes.content_type_movie
            } else {
                jni.audio_attributes.content_type_music
            },
            mode: jni.audio_track.mode_stream,
            legacy_stream_type: jni.audio_manager.stream_music,
        };

        if let Err(err) = self.backend.create_track(&config) {
            self.sys.audiotrack_exception = true;
            return Err(err);
        }
        self.sys.has_audiotrack = true;
        self.sys.audiotrack_exception = false;

        if !self.sys.passthrough {
            if session_id == 0 {
                session_id = self.backend.get_audio_session_id();
            }
            if session_id != 0 {
                self.sys.has_dp = self.backend.dynamics_processing_new(session_id);
            }
        }
        Ok(())
    }

    /// Mirrors `AudioTrack_Recreate`.
    pub fn recreate_audiotrack(&mut self) -> VlcResult<()> {
        if self.sys.has_audiotrack {
            self.backend.release_track();
            self.sys.has_audiotrack = false;
        }
        let args = self.sys.audiotrack_args;
        self.new_audiotrack(args.rate, args.channel_config, args.format, args.size)?;
        self.volume_set(self.sys.volume);
        if self.sys.mute {
            self.mute_set(true);
        }
        Ok(())
    }

    /// Mirrors `AudioTrack_Create`.
    pub fn create_audiotrack(
        &mut self,
        rate: u32,
        format: i32,
        physical_channels: u16,
    ) -> VlcResult<()> {
        let channel_config =
            channel_mask_to_android(physical_channels, &self.backend.jni_env().audio_format)?;

        let min_buffer_size = self
            .backend
            .get_min_buffer_size(rate, channel_config, format);
        if min_buffer_size <= 0 {
            return Err(VlcError::Generic(
                "getMinBufferSize returned an invalid size".into(),
            ));
        }

        let mut size = (min_buffer_size as usize).saturating_mul(2);
        let max_size = us_to_bytes(AUDIOTRACK_MAX_BUFFER_US, &self.sys.fmt);
        if max_size > 0 && size > max_size {
            size = max_size;
        }

        self.new_audiotrack(rate, channel_config, format, size)?;
        self.sys.audiotrack_args = AudioTrackArgs {
            rate,
            channel_config,
            format,
            size,
        };
        Ok(())
    }

    /// Mirrors `StartPassthrough`.
    fn start_passthrough(&mut self) -> VlcResult<()> {
        let af = self.backend.jni_env().audio_format.clone();
        let nb_fmt = if af.has_encoding_iec61937 { 2 } else { 1 };
        let orig_fmt = self.sys.fmt;

        for i in 0..nb_fmt {
            let compat = i == 1;
            let mut fmt = orig_fmt;
            let at_format = get_passthrough_fmt(compat, &mut fmt, &af)?;
            self.sys.passthrough = true;
            // Temporarily update sys.fmt so `US_TO_BYTES(AUDIOTRACK_MAX_BUFFER_US)` uses `fmt`.
            self.sys.fmt = fmt;
            if self
                .create_audiotrack(fmt.rate, at_format, fmt.physical_channels)
                .is_ok()
            {
                self.sys.chans_to_reorder = 0;
                return Ok(());
            }
        }

        self.sys.fmt = orig_fmt;
        self.sys.passthrough = false;
        Err(VlcError::Generic("SPDIF configuration failed".into()))
    }

    /// Mirrors `StartPCM`.
    fn start_pcm(&mut self, max_channels: u32) -> VlcResult<()> {
        let jni = self.backend.jni_env().clone();
        if jni.audio_track.has_get_native_output_sample_rate {
            if let Some(native_rate) = self
                .backend
                .get_native_output_sample_rate(jni.audio_manager.stream_music)
            {
                self.sys.fmt.rate = native_rate;
            }
        } else {
            self.sys.fmt.rate = self.sys.fmt.rate.clamp(4000, 48_000);
        }

        loop {
            let at_format = if self.sys.fmt.format == VLC_CODEC_U8 {
                jni.audio_format.encoding_pcm_8bit
            } else if self.sys.fmt.format == VLC_CODEC_S16N {
                jni.audio_format.encoding_pcm_16bit
            } else if self.sys.fmt.format == VLC_CODEC_FL32 {
                if jni.audio_format.has_encoding_pcm_float {
                    jni.audio_format.encoding_pcm_float
                } else {
                    self.sys.fmt.format = VLC_CODEC_S16N;
                    jni.audio_format.encoding_pcm_16bit
                }
            } else {
                self.sys.fmt.format = VLC_CODEC_S16N;
                jni.audio_format.encoding_pcm_16bit
            };

            let mut nb_channels = self.sys.fmt.nb_channels() as u32;
            if nb_channels == 0 {
                return Err(VlcError::InvalidArg("zero channels".into()));
            }
            if self.sys.fmt.is_linear() {
                nb_channels = nb_channels.min(max_channels);
            }

            if nb_channels > 5 {
                if nb_channels > 7 && jni.audio_format.has_channel_out_side {
                    self.sys.fmt.physical_channels = AOUT_CHANS_7_1;
                } else {
                    self.sys.fmt.physical_channels = AOUT_CHANS_5_1;
                }
            } else if nb_channels == 1 {
                self.sys.fmt.physical_channels = AOUT_CHAN_LEFT;
            } else {
                self.sys.fmt.physical_channels = AOUT_CHANS_STEREO;
            }

            let rate = self.sys.fmt.rate;
            let phys = self.sys.fmt.physical_channels;
            match self.create_audiotrack(rate, at_format, phys) {
                Ok(()) => break,
                Err(_) => {
                    if self.sys.fmt.format == VLC_CODEC_FL32 {
                        self.sys.fmt.format = VLC_CODEC_S16N;
                    } else if (self.sys.fmt.physical_channels & AOUT_CHANS_5_1) == AOUT_CHANS_5_1 {
                        self.sys.fmt.physical_channels = AOUT_CHANS_STEREO;
                    } else {
                        return Err(VlcError::Generic(
                            "AudioTrack PCM configuration failed".into(),
                        ));
                    }
                }
            }
        }

        self.sys.chans_to_reorder =
            check_channel_reorder(self.sys.fmt.physical_channels, &mut self.sys.chan_table);
        self.sys.fmt.prepare();
        Ok(())
    }

    /// Allocates the staging array (`AudioTrack_AllocJArray`).
    fn alloc_jarray(&mut self, sample_size: usize, kind: WriteType) {
        let len = us_to_bytes(JARRAY_SIZE_US, &self.sys.fmt) / sample_size.max(1);
        let len = len.max(1);
        let array = match kind {
            WriteType::ByteArray | WriteType::ByteArrayV23 => StagingArray::Bytes(vec![0u8; len]),
            WriteType::ShortArrayV23 => StagingArray::Shorts(vec![0i16; len]),
            WriteType::FloatArray => StagingArray::Floats(vec![0.0f32; len]),
        };
        self.sys.jbuffer = StagingBuffer {
            offset: 0,
            size: 0,
            maxsize: len,
            array,
        };
    }

    /// Mirrors `Start`: negotiates output format, creates AudioTrack, allocates staging buffer,
    /// and starts playback.
    pub fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        adev: AndroidAudioDeviceType,
    ) -> VlcResult<()> {
        let (try_passthrough, max_channels) = match adev {
            AndroidAudioDeviceType::Encoded => (true, ANDROID_AUDIO_DEVICE_MAX_CHANNELS),
            AndroidAudioDeviceType::Stereo => (false, 2),
            AndroidAudioDeviceType::Pcm => (false, ANDROID_AUDIO_DEVICE_MAX_CHANNELS),
        };

        self.sys = AudioTrackStreamState {
            fmt: *fmt,
            volume: 1.0,
            mute: false,
            ..AudioTrackStreamState::default()
        };

        if self.sys.fmt.channel_type == AudioChannelType::Ambisonics {
            self.sys.fmt.channel_type = AudioChannelType::Bitmap;
            self.sys.fmt.physical_channels = AOUT_CHANS_STEREO;
            self.sys.fmt.prepare();
        }

        if self.sys.fmt.is_linear() {
            self.start_pcm(max_channels)?;
        } else if try_passthrough {
            self.start_passthrough()?;
        } else {
            return Err(VlcError::Unsupported(
                "encoded format requested on non-encoded device".into(),
            ));
        }

        let jni = self.backend.jni_env().clone();
        self.sys.max_audiotrack_samples = if jni.audio_track.has_get_buffer_size_in_frames {
            self.backend
                .get_buffer_size_in_frames()
                .unwrap_or_else(|| bytes_to_frames(self.sys.audiotrack_args.size, &self.sys.fmt) as u32)
        } else {
            bytes_to_frames(self.sys.audiotrack_args.size, &self.sys.fmt) as u32
        };

        self.sys.timestamp.enabled = jni.has_audio_timestamp_class;
        self.sys.frame_queue.clear();
        self.reset();

        if self.sys.fmt.format == VLC_CODEC_FL32 {
            self.sys.write_type = WriteType::FloatArray;
            self.alloc_jarray(4, WriteType::FloatArray);
        } else if self.sys.fmt.format == VLC_CODEC_SPDIFL {
            self.sys.write_type = WriteType::ShortArrayV23;
            self.alloc_jarray(2, WriteType::ShortArrayV23);
        } else if jni.audio_track.has_write_v23 {
            self.sys.write_type = WriteType::ByteArrayV23;
            self.alloc_jarray(1, WriteType::ByteArrayV23);
        } else {
            self.sys.write_type = WriteType::ByteArray;
            self.alloc_jarray(1, WriteType::ByteArray);
        }

        self.sys.thread_running = true;
        self.sys.thread_paused = false;

        if let Err(err) = self.backend.play() {
            self.sys.audiotrack_exception = true;
            self.stop();
            return Err(err);
        }

        *fmt = self.sys.fmt;
        Ok(())
    }

    /// Mirrors `Stop`.
    pub fn stop(&mut self) {
        self.sys.thread_running = false;
        self.sys.frame_queue.clear();
        self.sys.jbuffer = StagingBuffer::default();

        if self.sys.has_audiotrack {
            if !self.sys.audiotrack_exception {
                if self.backend.stop().is_ok() {
                    self.backend.release_track();
                } else {
                    self.sys.audiotrack_exception = true;
                    self.sys.error = true;
                }
            }
            self.sys.has_audiotrack = false;
        }

        if self.sys.has_dp {
            self.backend.dynamics_processing_delete();
            self.sys.has_dp = false;
        }
        self.sys.timestamp.enabled = false;
    }

    /// Mirrors `AudioTrack_ConsumeFrame`.
    fn consume_front_frame(&mut self, size: usize) {
        if let Some(front) = self.sys.frame_queue.front_mut() {
            let consume = size.min(front.remaining_len());
            front.read_offset += consume;
            if front.remaining_len() == 0 {
                self.sys.frame_queue.pop_front();
            }
        }
    }

    /// Stages byte data from `frame_queue` into `jbuffer` if empty.
    fn fill_byte_jbuffer_if_empty(&mut self) {
        if self.sys.jbuffer.size != 0 {
            return;
        }
        let maxsize = self.sys.jbuffer.maxsize;
        let Some(front) = self.sys.frame_queue.front() else {
            return;
        };
        let remaining = front.remaining();
        let size = remaining.len().min(maxsize);
        if let StagingArray::Bytes(ref mut buf) = self.sys.jbuffer.array {
            buf[..size].copy_from_slice(&remaining[..size]);
        }
        self.sys.jbuffer.size = size;
        self.sys.jbuffer.offset = 0;
        self.consume_front_frame(size);
    }

    /// Mirrors `AudioTrack_WriteByteArray`.
    fn write_byte_array(&mut self, force: bool) -> i32 {
        self.fill_byte_jbuffer_if_empty();
        if self.sys.jbuffer.size == 0 || self.sys.jbuffer.size <= self.sys.jbuffer.offset {
            return 0;
        }

        let audiotrack_pos = self.get_playback_head_position();
        if audiotrack_pos > self.sys.samples_written {
            self.sys.samples_written = 0;
            self.sys.error = true;
            return 0;
        }
        let mut samples_pending = self.sys.samples_written - audiotrack_pos;
        let max_samples = self.sys.max_audiotrack_samples as u64;

        if force {
            samples_pending = 0;
        } else if samples_pending >= max_samples {
            return 0;
        }

        let avail_samples = max_samples - samples_pending;
        let staged_samples = bytes_to_frames(
            self.sys.jbuffer.size - self.sys.jbuffer.offset,
            &self.sys.fmt,
        );
        let samples = avail_samples.min(staged_samples);
        let byte_len = frames_to_bytes(samples, &self.sys.fmt);

        let ret = if let StagingArray::Bytes(ref buf) = self.sys.jbuffer.array {
            let start = self.sys.jbuffer.offset;
            let end = (start + byte_len).min(self.sys.jbuffer.size);
            self.backend.write_bytes(&buf[start..end], false)
        } else {
            self.backend.jni_env().audio_track.error
        };

        if ret > 0 {
            self.sys.jbuffer.offset += ret as usize;
            if self.sys.jbuffer.offset >= self.sys.jbuffer.size {
                self.sys.jbuffer.size = 0;
            }
        }
        ret
    }

    /// Mirrors `AudioTrack_WriteByteArrayV23`.
    fn write_byte_array_v23(&mut self) -> i32 {
        self.fill_byte_jbuffer_if_empty();
        if self.sys.jbuffer.size == 0 || self.sys.jbuffer.size <= self.sys.jbuffer.offset {
            return 0;
        }

        let ret = if let StagingArray::Bytes(ref buf) = self.sys.jbuffer.array {
            self.backend
                .write_bytes(&buf[self.sys.jbuffer.offset..self.sys.jbuffer.size], true)
        } else {
            self.backend.jni_env().audio_track.error
        };

        if ret > 0 {
            self.sys.jbuffer.offset += ret as usize;
            if self.sys.jbuffer.offset >= self.sys.jbuffer.size {
                self.sys.jbuffer.size = 0;
            }
        }
        ret
    }

    /// Mirrors `AudioTrack_WriteShortArrayV23`.
    fn write_short_array_v23(&mut self) -> i32 {
        if self.sys.jbuffer.size == 0 {
            let maxsize = self.sys.jbuffer.maxsize;
            if let Some(front) = self.sys.frame_queue.front() {
                let remaining = front.remaining();
                let count = (remaining.len() / 2).min(maxsize);
                if let StagingArray::Shorts(ref mut buf) = self.sys.jbuffer.array {
                    for (dst, chunk) in buf[..count].iter_mut().zip(remaining.chunks_exact(2)) {
                        *dst = i16::from_ne_bytes([chunk[0], chunk[1]]);
                    }
                }
                self.sys.jbuffer.size = count;
                self.sys.jbuffer.offset = 0;
                self.consume_front_frame(count * 2);
            }
        }
        if self.sys.jbuffer.size == 0 || self.sys.jbuffer.size <= self.sys.jbuffer.offset {
            return 0;
        }

        let mut ret = if let StagingArray::Shorts(ref buf) = self.sys.jbuffer.array {
            self.backend
                .write_shorts(&buf[self.sys.jbuffer.offset..self.sys.jbuffer.size], true)
        } else {
            self.backend.jni_env().audio_track.error
        };

        if ret > 0 {
            self.sys.jbuffer.offset += ret as usize;
            if self.sys.jbuffer.offset >= self.sys.jbuffer.size {
                self.sys.jbuffer.size = 0;
            }
            ret *= 2;
        }
        ret
    }

    /// Mirrors `AudioTrack_WriteFloatArray`.
    fn write_float_array(&mut self) -> i32 {
        if self.sys.jbuffer.size == 0 {
            let maxsize = self.sys.jbuffer.maxsize;
            if let Some(front) = self.sys.frame_queue.front() {
                let remaining = front.remaining();
                let count = (remaining.len() / 4).min(maxsize);
                if let StagingArray::Floats(ref mut buf) = self.sys.jbuffer.array {
                    for (dst, chunk) in buf[..count].iter_mut().zip(remaining.chunks_exact(4)) {
                        *dst = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
                    }
                }
                self.sys.jbuffer.size = count;
                self.sys.jbuffer.offset = 0;
                self.consume_front_frame(count * 4);
            }
        }
        if self.sys.jbuffer.size == 0 || self.sys.jbuffer.size <= self.sys.jbuffer.offset {
            return 0;
        }

        let mut ret = if let StagingArray::Floats(ref buf) = self.sys.jbuffer.array {
            self.backend
                .write_floats(&buf[self.sys.jbuffer.offset..self.sys.jbuffer.size], true)
        } else {
            self.backend.jni_env().audio_track.error
        };

        if ret > 0 {
            self.sys.jbuffer.offset += ret as usize;
            if self.sys.jbuffer.offset >= self.sys.jbuffer.size {
                self.sys.jbuffer.size = 0;
            }
            ret *= 4;
        }
        ret
    }

    /// Mirrors `AudioTrack_Write`.
    pub fn write_step(&mut self, force: bool) -> i32 {
        let mut ret = match self.sys.write_type {
            WriteType::ByteArrayV23 => self.write_byte_array_v23(),
            WriteType::ShortArrayV23 => self.write_short_array_v23(),
            WriteType::ByteArray => self.write_byte_array(force),
            WriteType::FloatArray => self.write_float_array(),
        };

        if ret < 0 {
            let am = self.backend.jni_env().audio_manager.clone();
            if am.has_error_dead_object && ret == am.error_dead_object {
                if self.recreate_audiotrack().is_ok() {
                    self.reset();
                    if self.backend.play().is_err() {
                        self.sys.audiotrack_exception = true;
                        self.sys.error = true;
                    }
                    ret = 0;
                }
            } else {
                self.sys.error = true;
            }
        } else {
            self.sys.samples_written += bytes_to_frames(ret as usize, &self.sys.fmt);
        }
        ret
    }

    /// Mirrors `AudioTrack_ReportTiming`.
    pub fn report_timing(&mut self, now: VlcTick) -> VlcResult<()> {
        if self.sys.timestamp.enabled {
            if let Some(ts) = self.backend.get_timestamp() {
                let frame_date_us = ts.nano_time / 1_000;
                if let Some(frame_pos) = self.sys.timestamp.update(ts.frame_position) {
                    let audio_ts =
                        frames_to_us(frame_pos, self.sys.fmt.rate) + self.sys.first_pts;
                    self.backend.on_timing_report(frame_date_us, audio_ts);
                    return Ok(());
                }
                return Err(VlcError::Generic(
                    "AudioTimestamp returned framePosition == 0".into(),
                ));
            }
        }

        let head_frames = self.get_playback_head_position();
        let mut frame_us = frames_to_us(head_frames, self.sys.fmt.rate);
        if frame_us == 0 {
            return Err(VlcError::Generic("playback head position is zero".into()));
        }
        frame_us -= self.get_latency_us();
        if frame_us <= 0 {
            return Err(VlcError::Generic(
                "playback timestamp after latency subtraction <= 0".into(),
            ));
        }

        self.backend
            .on_timing_report(now, frame_us + self.sys.first_pts);
        Ok(())
    }

    /// Computes the next wait deadline when AudioTrack's internal buffer is full.
    pub fn play_deadline(&self, now: VlcTick) -> VlcTick {
        let fifth_us = frames_to_us((self.sys.max_audiotrack_samples / 5) as u64, self.sys.fmt.rate);
        now + fifth_us.max(MIN_WAIT_US)
    }

    /// Executes one deterministic iteration of `AudioTrack_Thread`.
    /// Returns `Some(written_bytes)` when work was attempted, or `None` if idle/paused/stopped.
    pub fn process_write_cycle(&mut self, now: VlcTick) -> Option<i32> {
        if !self.sys.thread_running || self.sys.error {
            return None;
        }
        if self.sys.thread_paused {
            self.sys.last_time_blocked = 0;
            return None;
        }
        if self.sys.jbuffer.size == 0 && self.sys.frame_queue.is_empty() {
            return None;
        }

        let forced = if self.sys.last_time_blocked != 0 {
            (now - self.sys.last_time_blocked)
                > frames_to_us(self.sys.max_audiotrack_samples as u64, self.sys.fmt.rate) * 2
        } else {
            false
        };

        let ret = self.write_step(forced);
        if ret == 0 {
            if self.sys.write_type == WriteType::ByteArray && self.sys.last_time_blocked == 0 {
                self.sys.last_time_blocked = now;
            }
        } else if ret > 0 {
            self.sys.last_time_blocked = 0;
            if !self.sys.passthrough {
                self.sys.timing_report_last_written_bytes += ret as usize;
                if self.sys.timing_report_last_written_bytes >= self.sys.timing_report_delay_bytes
                    && self.report_timing(now).is_ok()
                {
                    self.sys.timing_report_last_written_bytes = 0;
                    self.sys.timing_report_delay_bytes =
                        us_to_bytes(TIMING_REPORT_DELAY_TICKS, &self.sys.fmt);
                }
            }
        }

        Some(ret)
    }

    /// Mirrors `Play`.
    pub fn play(&mut self, mut frame: VlcFrame, _date: VlcTick) -> VlcResult<()> {
        if self.sys.passthrough && self.sys.fmt.format == VLC_CODEC_SPDIFB {
            convert_from_iec61937(&mut frame)?;
        }
        if self.sys.error || !self.sys.has_audiotrack {
            return Err(VlcError::Generic("AudioTrack stream in error or closed".into()));
        }

        if self.sys.chans_to_reorder != 0 {
            channel_reorder(
                &mut frame.data,
                self.sys.chans_to_reorder,
                &self.sys.chan_table,
                self.sys.fmt.format,
            );
        }

        if self.sys.first_pts == VLC_TICK_INVALID {
            self.sys.first_pts = frame.pts;
        }

        self.sys.frame_queue.push_back(QueuedFrame::new(frame));
        Ok(())
    }

    /// Mirrors `Pause`.
    pub fn pause(&mut self, paused: bool, _date: VlcTick) {
        if self.sys.error || !self.sys.has_audiotrack {
            return;
        }
        if paused {
            self.sys.thread_paused = true;
            if self.backend.pause().is_err() {
                self.sys.audiotrack_exception = true;
                self.sys.error = true;
            }
        } else {
            self.sys.thread_paused = false;
            if self.backend.play().is_err() {
                self.sys.audiotrack_exception = true;
                self.sys.error = true;
            }
        }
    }

    /// Mirrors `Flush`.
    pub fn flush(&mut self) {
        self.sys.jbuffer.size = 0;
        self.sys.jbuffer.offset = 0;
        self.sys.frame_queue.clear();

        if self.sys.error || !self.sys.has_audiotrack {
            return;
        }

        if self.backend.pause().is_err() {
            self.sys.audiotrack_exception = true;
            self.sys.error = true;
            return;
        }
        if self.backend.flush().is_err() {
            self.sys.audiotrack_exception = true;
            self.sys.error = true;
            return;
        }

        // Before Android 4.4 (no AudioTimestamp class), head position is not reset on flush.
        if !self.backend.jni_env().has_audio_timestamp_class && self.sys.samples_written > 0 {
            if self.recreate_audiotrack().is_err() {
                self.sys.error = true;
                return;
            }
        }

        self.reset();
        if self.backend.play().is_err() {
            self.sys.audiotrack_exception = true;
            self.sys.error = true;
        }
    }

    /// Applies volume via `AudioTrack.setVolume` or `AudioTrack.setStereoVolume`.
    fn set_audiotrack_volume(&mut self, volume: f32) {
        let res = if self.backend.jni_env().audio_track.has_set_volume {
            self.backend.set_volume(volume)
        } else {
            self.backend.set_stereo_volume(volume, volume)
        };
        if res.is_err() {
            self.sys.audiotrack_exception = true;
            self.sys.error = true;
        }
    }

    /// Mirrors `VolumeSet`: clamps AudioTrack volume to `1.0` and applies `volume^3` gain
    /// via `DynamicsProcessing` or software gain request.
    pub fn volume_set(&mut self, mut volume: f32) {
        let mut gain = 1.0f32;
        self.sys.volume = volume;
        if volume > 1.0 {
            gain = volume * volume * volume;
            volume = 1.0;
        }

        if !self.sys.error && self.sys.has_audiotrack {
            self.set_audiotrack_volume(volume);
            if self.sys.has_dp {
                if gain <= 1.0 {
                    self.backend.dynamics_processing_disable();
                } else if self.backend.dynamics_processing_set_volume(gain).is_ok() {
                    gain = 1.0;
                }
            }
        }

        self.sys.last_gain_requested = gain;
        self.backend.on_gain_request(gain);
    }

    /// Mirrors `MuteSet`.
    pub fn mute_set(&mut self, mute: bool) {
        self.sys.mute = mute;
        if !self.sys.error && self.sys.has_audiotrack {
            let target = if mute { 0.0 } else { self.sys.volume };
            self.set_audiotrack_volume(target);
        }
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct MockBackend {
        env: AudioTrackJniEnv,
        role: Option<String>,
        session_id_cfg: i32,
        native_rate: Option<u32>,
        min_buffer_size: i32,
        buffer_frames: Option<u32>,
        head_pos: i32,
        latency_ms: Option<i32>,
        timestamp: Option<AudioTimestampData>,
        created_configs: Vec<AudioTrackCreateConfig>,
        written_bytes: Vec<u8>,
        written_shorts: Vec<i16>,
        written_floats: Vec<f32>,
        fail_next_write_code: Option<i32>,
        fail_51_create: bool,
        fail_fl32_create: bool,
        dp_available: bool,
        dp_enabled: bool,
        dp_gain: Option<f32>,
        volumes: Vec<f32>,
        stereo_volumes: Vec<(f32, f32)>,
        timing_reports: Vec<(VlcTick, VlcTick)>,
        gain_requests: Vec<f32>,
        plays: usize,
        pauses: usize,
        flushes: usize,
        stops: usize,
        releases: usize,
    }

    impl MockBackend {
        fn new() -> Self {
            Self {
                min_buffer_size: 4096,
                buffer_frames: Some(2048),
                native_rate: Some(48_000),
                dp_available: true,
                ..Self::default()
            }
        }
    }

    impl AudioTrackBackend for MockBackend {
        fn jni_env(&self) -> &AudioTrackJniEnv {
            &self.env
        }
        fn inherit_role(&self) -> Option<String> {
            self.role.clone()
        }
        fn inherit_session_id(&self) -> i32 {
            self.session_id_cfg
        }
        fn create_track(&mut self, config: &AudioTrackCreateConfig) -> VlcResult<()> {
            if self.fail_fl32_create && config.format == self.env.audio_format.encoding_pcm_float {
                return Err(VlcError::Unsupported("FL32 rejected".into()));
            }
            if self.fail_51_create && config.channel_config == self.env.audio_format.channel_out_5point1 {
                return Err(VlcError::Unsupported("5.1 rejected".into()));
            }
            self.created_configs.push(config.clone());
            Ok(())
        }
        fn release_track(&mut self) {
            self.releases += 1;
        }
        fn play(&mut self) -> VlcResult<()> {
            self.plays += 1;
            Ok(())
        }
        fn pause(&mut self) -> VlcResult<()> {
            self.pauses += 1;
            Ok(())
        }
        fn stop(&mut self) -> VlcResult<()> {
            self.stops += 1;
            Ok(())
        }
        fn flush(&mut self) -> VlcResult<()> {
            self.flushes += 1;
            Ok(())
        }
        fn get_min_buffer_size(&self, _rate: u32, _channel_config: i32, _format: i32) -> i32 {
            self.min_buffer_size
        }
        fn get_native_output_sample_rate(&self, _stream_type: i32) -> Option<u32> {
            self.native_rate
        }
        fn get_buffer_size_in_frames(&self) -> Option<u32> {
            self.buffer_frames
        }
        fn get_playback_head_position(&self) -> i32 {
            self.head_pos
        }
        fn get_timestamp(&mut self) -> Option<AudioTimestampData> {
            self.timestamp
        }
        fn get_latency_ms(&self) -> Option<i32> {
            self.latency_ms
        }
        fn get_audio_session_id(&self) -> i32 {
            42
        }
        fn write_bytes(&mut self, data: &[u8], _non_blocking: bool) -> i32 {
            if let Some(code) = self.fail_next_write_code.take() {
                return code;
            }
            self.written_bytes.extend_from_slice(data);
            data.len() as i32
        }
        fn write_shorts(&mut self, data: &[i16], _non_blocking: bool) -> i32 {
            if let Some(code) = self.fail_next_write_code.take() {
                return code;
            }
            self.written_shorts.extend_from_slice(data);
            data.len() as i32
        }
        fn write_floats(&mut self, data: &[f32], _non_blocking: bool) -> i32 {
            if let Some(code) = self.fail_next_write_code.take() {
                return code;
            }
            self.written_floats.extend_from_slice(data);
            data.len() as i32
        }
        fn set_volume(&mut self, volume: f32) -> VlcResult<()> {
            self.volumes.push(volume);
            Ok(())
        }
        fn set_stereo_volume(&mut self, left: f32, right: f32) -> VlcResult<()> {
            self.stereo_volumes.push((left, right));
            Ok(())
        }
        fn dynamics_processing_new(&mut self, _session_id: i32) -> bool {
            self.dp_available
        }
        fn dynamics_processing_set_volume(&mut self, gain: f32) -> VlcResult<()> {
            self.dp_enabled = true;
            self.dp_gain = Some(gain);
            Ok(())
        }
        fn dynamics_processing_disable(&mut self) {
            self.dp_enabled = false;
        }
        fn dynamics_processing_delete(&mut self) {
            self.dp_enabled = false;
        }
        fn on_timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
            self.timing_reports.push((system_ts, audio_ts));
        }
        fn on_gain_request(&mut self, gain: f32) {
            self.gain_requests.push(gain);
        }
    }

    #[test]
    fn conversions_and_wrap_tracking() {
        let fmt = AudioSampleFormat::default();
        assert_eq!(frames_to_us(48_000, 48_000), CLOCK_FREQ);
        assert_eq!(us_to_frames(vlc_tick_from_ms(50), 48_000), 2_400);
        assert_eq!(bytes_to_frames(9_600, &fmt), 2_400);
        assert_eq!(frames_to_bytes(2_400, &fmt), 9_600);

        let mut head = HeadPosTracker::default();
        assert_eq!(head.update(0x7FFF_FFFFu32 as i32), 0x7FFF_FFFF);
        assert_eq!(head.update(0x8000_0000u32 as i32), 0x8000_0000);
        assert_eq!(head.update(100), (1u64 << 32) + 100);
        head.reset();
        assert_eq!(head.update(50), 50);

        let mut ts = TimestampTracker::default();
        assert_eq!(ts.update(0), None);
        assert_eq!(ts.update(500), Some(500));
        assert_eq!(ts.update(10), Some((1u64 << 32) + 10));
    }

    #[test]
    fn iec61937_unwrap_and_passthrough_formats() {
        // AC-3 burst: type 0x01 (mul = 8), bit length = 800 bits -> 100 bytes
        let mut raw = vec![0x72, 0xF8, 0x1F, 0x4E, 0x00, 0x01, 0x03, 0x20];
        raw.extend(std::iter::repeat_n(0xAA, 100));
        raw.extend([0x00, 0x00]); // trailing padding
        let mut frame = VlcFrame::new(raw);
        convert_from_iec61937(&mut frame).unwrap();
        assert_eq!(frame.data.len(), 100);
        assert!(frame.data.iter().all(|&b| b == 0xAA));

        // E-AC3 burst: type 0x15 (mul = 1), byte length = 16
        let mut eac3 = vec![0x72, 0xF8, 0x1F, 0x4E, 0x00, 0x15, 0x00, 0x10];
        eac3.extend(std::iter::repeat_n(0x55, 16));
        let mut eac3_frame = VlcFrame::new(eac3);
        convert_from_iec61937(&mut eac3_frame).unwrap();
        assert_eq!(eac3_frame.data.len(), 16);

        let mut short_frame = VlcFrame::new(vec![0; 6]);
        assert!(convert_from_iec61937(&mut short_frame).is_err());

        let af = AudioFormatJniFields::default();
        let mut thd = AudioSampleFormat {
            format: VLC_CODEC_TRUEHD,
            rate: 48_000,
            ..AudioSampleFormat::default()
        };
        let enc = get_passthrough_fmt(false, &mut thd, &af).unwrap();
        assert_eq!(enc, af.encoding_iec61937);
        assert_eq!(thd.rate, 192_000);
        assert_eq!(thd.physical_channels, AOUT_CHANS_7_1);
        assert_eq!(thd.format, VLC_CODEC_SPDIFL);

        let mut a52 = AudioSampleFormat {
            format: VLC_CODEC_A52,
            rate: 48_000,
            ..AudioSampleFormat::default()
        };
        let compat_enc = get_passthrough_fmt(true, &mut a52, &af).unwrap();
        assert_eq!(compat_enc, af.encoding_ac3);
        assert_eq!(a52.format, VLC_CODEC_SPDIFB);
        assert!(role_has_video_content("video"));
        assert!(!role_has_video_content("music"));
    }

    #[test]
    fn start_pcm_fallbacks_and_role_content_type() {
        let mut backend = MockBackend::new();
        backend.role = Some("video".to_string());
        backend.env.audio_format.has_encoding_pcm_float = true;
        backend.env.audio_track.has_write_float = true;
        backend.fail_fl32_create = true;
        backend.fail_51_create = true;

        let mut out = AudioTrackOutput::new(backend);
        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 44_100,
            physical_channels: AOUT_CHANS_5_1,
            channel_type: AudioChannelType::Bitmap,
            ..AudioSampleFormat::default()
        };
        fmt.prepare();

        out.start(&mut fmt, AndroidAudioDeviceType::Pcm).unwrap();
        assert_eq!(fmt.format, VLC_CODEC_S16N);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(fmt.channels, 2);
        assert_eq!(fmt.rate, 48_000);
        assert_eq!(out.sys.write_type, WriteType::ByteArrayV23);
        assert_eq!(
            out.backend.created_configs.last().unwrap().content_type,
            out.backend.jni_env().audio_attributes.content_type_movie
        );
        out.stop();
        assert_eq!(out.backend.stops, 1);
        assert_eq!(out.backend.releases, 1);
    }

    #[test]
    fn playback_flush_dead_object_and_timing_report() {
        let mut backend = MockBackend::new();
        backend.env.has_audio_timestamp_class = false;
        backend.env.audio_track.has_get_latency = true;
        backend.latency_ms = Some(100);

        let mut out = AudioTrackOutput::new(backend);
        let mut fmt = AudioSampleFormat::default();
        fmt.prepare();
        out.start(&mut fmt, AndroidAudioDeviceType::Stereo).unwrap();

        let mut frame = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]);
        frame.pts = vlc_tick_from_ms(200);
        out.play(frame, vlc_tick_from_ms(200)).unwrap();

        // Simulate ERROR_DEAD_OBJECT recovery on first write, then successful write.
        out.backend.fail_next_write_code = Some(out.backend.jni_env().audio_manager.error_dead_object);
        let res = out.process_write_cycle(vlc_tick_from_ms(210));
        assert_eq!(res, Some(0));
        assert_eq!(out.backend.created_configs.len(), 2);

        // Enqueue again after dead-object reset and write.
        let mut frame2 = VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        frame2.pts = vlc_tick_from_ms(300);
        out.play(frame2, vlc_tick_from_ms(300)).unwrap();
        out.backend.head_pos = 4_800; // 100 ms of frames at 48 kHz
        let res2 = out.process_write_cycle(vlc_tick_from_ms(310));
        assert_eq!(res2, Some(8));
        assert_eq!(out.sys.samples_written, 2);
        assert_eq!(out.backend.timing_reports.len(), 1);

        // Pre-API19 flush recreates AudioTrack when samples_written > 0.
        out.flush();
        assert_eq!(out.backend.created_configs.len(), 3);
        assert_eq!(out.sys.samples_written, 0);
        assert_eq!(out.sys.first_pts, VLC_TICK_INVALID);
    }

    #[test]
    fn volume_cubic_gain_and_mute() {
        let backend = MockBackend::new();
        let mut out = AudioTrackOutput::new(backend);
        let mut fmt = AudioSampleFormat::default();
        fmt.prepare();
        out.start(&mut fmt, AndroidAudioDeviceType::Stereo).unwrap();

        out.volume_set(2.0);
        assert_eq!(out.backend.volumes.last().copied(), Some(1.0));
        assert_eq!(out.backend.dp_gain, Some(8.0));
        assert_eq!(out.backend.gain_requests.last().copied(), Some(1.0));

        out.mute_set(true);
        assert_eq!(out.backend.volumes.last().copied(), Some(0.0));
        out.mute_set(false);
        assert_eq!(out.backend.volumes.last().copied(), Some(2.0));

        out.volume_set(0.5);
        assert!(!out.backend.dp_enabled);
        assert_eq!(out.backend.volumes.last().copied(), Some(0.5));
    }
}
