//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/avsamplebuffer.m`.
//!
//! AVSampleBufferAudioRenderer audio output plugin for Apple platforms (iOS, macOS,
//! tvOS, watchOS, visionOS), ported to 100% safe self-contained Rust.
//!
//! # Upstream Provenance
//! - Source: `videolan/vlc` — `modules/audio_output/apple/avsamplebuffer.m` (~862 LOC)
//! - Copyright (C) 2024-2026 VLC authors, VideoLAN and VideoLABS
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

use crate::prelude::*;

/// VLC module metadata matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "avsample";
pub const MODULE_DESCRIPTION: &str = "AVSampleBufferAudioRenderer output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 100;
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_AUDIO_AOUT";

/// Minimum OS versions required for `setRate:time:atHostTime:` and AVSampleBuffer APIs.
pub const MIN_MACOS: (u32, u32) = (11, 3);
pub const MIN_IOS: (u32, u32) = (14, 5);
pub const MIN_TVOS: (u32, u32) = (14, 5);
pub const MIN_WATCHOS: (u32, u32) = (7, 4);
pub const MIN_VISIONOS: (u32, u32) = (1, 0);

/// Minimum OS versions for `AVSampleBufferAudioRendererOutputConfigurationDidChangeNotification`.
pub const OUTPUT_CONFIG_NOTIF_MIN_MACOS: (u32, u32) = (12, 0);
pub const OUTPUT_CONFIG_NOTIF_MIN_IOS: (u32, u32) = (15, 0);
pub const OUTPUT_CONFIG_NOTIF_MIN_TVOS: (u32, u32) = (15, 0);
pub const OUTPUT_CONFIG_NOTIF_MIN_WATCHOS: (u32, u32) = (8, 0);

/// Minimum OS versions for `AVAudioSession` activation lifecycle notifications.
pub const AVAS_ACTIVATION_LIFECYCLE_MIN_VERSION: (u32, u32) = (27, 0);

/// CoreAudio Linear PCM format ID (`'lpcm'`).
pub const K_AUDIO_FORMAT_LINEAR_PCM: u32 = u32::from_be_bytes(*b"lpcm");
/// CoreAudio native float packed flags (`kAudioFormatFlagIsFloat | kAudioFormatFlagIsPacked`).
pub const K_AUDIO_FORMAT_FLAGS_NATIVE_FLOAT_PACKED: u32 = (1 << 0) | (1 << 3);

/// VLC native 32-bit float PCM fourcc (`'f32l'` on little-endian, `'f32b'` on big-endian).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// VLC channel bitmask constants (from `vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x1;
pub const AOUT_CHAN_LEFT: u32 = 0x2;
pub const AOUT_CHAN_RIGHT: u32 = 0x4;
pub const AOUT_CHAN_REARCENTER: u32 = 0x10;
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
pub const AOUT_CHAN_LFE: u32 = 0x100;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x200;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x400;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// CoreAudio channel bitmap flags corresponding to VLC physical channels.
pub const K_AUDIO_CHANNEL_BIT_LEFT: u32 = 1 << 0;
pub const K_AUDIO_CHANNEL_BIT_RIGHT: u32 = 1 << 1;
pub const K_AUDIO_CHANNEL_BIT_CENTER: u32 = 1 << 2;
pub const K_AUDIO_CHANNEL_BIT_LFE_SCREEN: u32 = 1 << 3;
pub const K_AUDIO_CHANNEL_BIT_LEFT_SURROUND: u32 = 1 << 4;
pub const K_AUDIO_CHANNEL_BIT_RIGHT_SURROUND: u32 = 1 << 5;
pub const K_AUDIO_CHANNEL_BIT_CENTER_SURROUND: u32 = 1 << 8;
pub const K_AUDIO_CHANNEL_BIT_LEFT_SURROUND_DIRECT: u32 = 1 << 9;
pub const K_AUDIO_CHANNEL_BIT_RIGHT_SURROUND_DIRECT: u32 = 1 << 10;

/// CoreAudio channel layout tag indicating `channel_bitmap` is populated.
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_BITMAP: u32 = 1 << 16;

/// Target Apple platform kind for runtime availability checks.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ApplePlatform {
    MacOs,
    IOs,
    TvOs,
    WatchOs,
    VisionOs,
}

impl ApplePlatform {
    /// Returns `true` if `AVAudioSession` is available on this platform.
    pub const fn has_avaudiosession(self) -> bool {
        matches!(self, Self::IOs | Self::TvOs | Self::VisionOs)
    }

    /// Returns `true` if the OS version satisfies the minimum requirement for `AVSampleBuffer`.
    pub const fn supports_avsamplebuffer(self, version: (u32, u32)) -> bool {
        let min = match self {
            Self::MacOs => MIN_MACOS,
            Self::IOs => MIN_IOS,
            Self::TvOs => MIN_TVOS,
            Self::WatchOs => MIN_WATCHOS,
            Self::VisionOs => MIN_VISIONOS,
        };
        version.0 > min.0 || (version.0 == min.0 && version.1 >= min.1)
    }

    /// Returns `true` if output configuration change notifications are supported.
    pub const fn supports_output_config_notification(self, version: (u32, u32)) -> bool {
        let min = match self {
            Self::MacOs => OUTPUT_CONFIG_NOTIF_MIN_MACOS,
            Self::IOs => OUTPUT_CONFIG_NOTIF_MIN_IOS,
            Self::TvOs => OUTPUT_CONFIG_NOTIF_MIN_TVOS,
            Self::WatchOs => OUTPUT_CONFIG_NOTIF_MIN_WATCHOS,
            Self::VisionOs => MIN_VISIONOS,
        };
        version.0 > min.0 || (version.0 == min.0 && version.1 >= min.1)
    }

    /// Returns `true` if the OS version supports `AVAudioSession` activation lifecycle APIs.
    pub const fn supports_avas_activation_lifecycle(self, version: (u32, u32)) -> bool {
        matches!(self, Self::IOs | Self::TvOs | Self::WatchOs | Self::VisionOs)
            && (version.0 > AVAS_ACTIVATION_LIFECYCLE_MIN_VERSION.0
                || (version.0 == AVAS_ACTIVATION_LIFECYCLE_MIN_VERSION.0
                    && version.1 >= AVAS_ACTIVATION_LIFECYCLE_MIN_VERSION.1))
    }
}

/// CoreMedia rational timestamp (`CMTime`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct CMTime {
    pub value: i64,
    pub timescale: i32,
    pub valid: bool,
}

impl CMTime {
    /// Constructs a valid `CMTime` (`CMTimeMake`).
    pub const fn make(value: i64, timescale: i32) -> Self {
        Self {
            value,
            timescale,
            valid: timescale > 0,
        }
    }

    /// Constructs `kCMTimeInvalid`.
    pub const fn invalid() -> Self {
        Self {
            value: 0,
            timescale: 0,
            valid: false,
        }
    }

    /// Converts a `CMTime` to VLC ticks (`CLOCK_FREQ = 1_000_000`), rounding half-away-from-zero
    /// (`CMTimeConvertScale(timestamp, CLOCK_FREQ, kCMTimeRoundingMethod_Default)`).
    pub fn to_vlc_tick(self) -> VlcTick {
        if !self.valid || self.timescale <= 0 {
            return VLC_TICK_INVALID;
        }
        let num = (self.value as i128) * (CLOCK_FREQ as i128);
        let den = self.timescale as i128;
        let half = den / 2;
        let rounded = if num >= 0 {
            (num + half) / den
        } else {
            (num - half) / den
        };
        rounded.clamp(i64::MIN as i128, i64::MAX as i128) as VlcTick
    }

    /// Compares two `CMTime` values (`CMTimeCompare`).
    pub fn compare(self, other: Self) -> Ordering {
        if !self.valid && !other.valid {
            return Ordering::Equal;
        }
        if !self.valid {
            return Ordering::Less;
        }
        if !other.valid {
            return Ordering::Greater;
        }
        let lhs = (self.value as i128) * (other.timescale as i128);
        let rhs = (other.value as i128) * (self.timescale as i128);
        lhs.cmp(&rhs)
    }
}

/// CoreAudio stream basic description (`AudioStreamBasicDescription`).
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct AudioStreamBasicDescription {
    pub sample_rate: f64,
    pub format_id: u32,
    pub format_flags: u32,
    pub bytes_per_packet: u32,
    pub frames_per_packet: u32,
    pub bytes_per_frame: u32,
    pub channels_per_frame: u32,
    pub bits_per_channel: u32,
}

impl AudioStreamBasicDescription {
    /// Dummy ASBD used during `init` to warm up `CMAudioFormatDescriptionCreate` static context.
    pub const fn dummy_warmup() -> Self {
        Self {
            sample_rate: 48_000.0,
            format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            format_flags: K_AUDIO_FORMAT_FLAGS_NATIVE_FLOAT_PACKED,
            bytes_per_packet: 8,
            frames_per_packet: 1,
            bytes_per_frame: 8,
            channels_per_frame: 2,
            bits_per_channel: 32,
        }
    }

    /// Builds a native packed 32-bit float Linear PCM description for the given rate & channel count.
    pub const fn linear_pcm_f32(sample_rate: u32, channels_per_frame: u32) -> Self {
        let bits_per_channel = 32;
        let frames_per_packet = 1;
        let bytes_per_frame = bits_per_channel * channels_per_frame / 8;
        let bytes_per_packet = bytes_per_frame * frames_per_packet;
        Self {
            sample_rate: sample_rate as f64,
            format_id: K_AUDIO_FORMAT_LINEAR_PCM,
            format_flags: K_AUDIO_FORMAT_FLAGS_NATIVE_FLOAT_PACKED,
            bytes_per_packet,
            frames_per_packet,
            bytes_per_frame,
            channels_per_frame,
            bits_per_channel,
        }
    }
}

/// CoreAudio channel layout (`AudioChannelLayout`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioChannelLayout {
    pub channel_layout_tag: u32,
    pub channel_bitmap: u32,
    pub number_channel_descriptions: u32,
}

/// CoreMedia audio format description (`CMAudioFormatDescriptionRef`).
#[derive(Debug, Clone, PartialEq)]
pub struct AudioFormatDescription {
    pub asbd: AudioStreamBasicDescription,
    pub channel_layout: Option<AudioChannelLayout>,
}

impl AudioFormatDescription {
    /// Mirrors `CMAudioFormatDescriptionCreate`.
    pub fn create(
        asbd: AudioStreamBasicDescription,
        channel_layout: Option<AudioChannelLayout>,
    ) -> VlcResult<Self> {
        if asbd.sample_rate <= 0.0 || asbd.channels_per_frame == 0 || asbd.bits_per_channel == 0 {
            return Err(VlcError::InvalidArg(
                "invalid AudioStreamBasicDescription".to_string(),
            ));
        }
        Ok(Self {
            asbd,
            channel_layout,
        })
    }
}

/// CoreMedia sample timing metadata (`CMSampleTimingInfo`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SampleTimingInfo {
    pub duration: CMTime,
    pub presentation_time_stamp: CMTime,
    pub decode_time_stamp: CMTime,
}

/// Pure-Rust representation of an enqueued `CMSampleBufferRef` wrapping a `VlcFrame`.
#[derive(Debug, Clone, PartialEq)]
pub struct SampleBuffer {
    pub format_desc: AudioFormatDescription,
    pub num_samples: u32,
    pub timing: SampleTimingInfo,
    pub sample_size: usize,
    pub data: Vec<u8>,
}

/// VLC audio sample format (`audio_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub channels: u16,
}

impl AudioSampleFormat {
    pub const fn new(format: VlcFourcc, rate: u32, physical_channels: u32) -> Self {
        let channels = physical_channels.count_ones() as u16;
        Self {
            format,
            rate,
            physical_channels,
            channels,
        }
    }

    /// Mirrors `aout_FormatNbChannels`.
    pub const fn nb_channels(&self) -> u32 {
        if self.channels > 0 {
            self.channels as u32
        } else {
            self.physical_channels.count_ones()
        }
    }
}

/// Mirrors `aout_BitsPerSample`: returns bits per sample for PCM fourccs, or `0` for passthrough/non-PCM.
pub fn aout_bits_per_sample(fourcc: VlcFourcc) -> u32 {
    match &fourcc.to_bytes() {
        b"u8  " | b"s8  " | b"alaw" | b"ulaw" => 8,
        b"s16l" | b"s16b" | b"u16l" | b"u16b" => 16,
        b"s24l" | b"s24b" | b"u24l" | b"u24b" => 24,
        b"s32l" | b"s32b" | b"u32l" | b"u32b" | b"f32l" | b"f32b" => 32,
        b"f64l" | b"f64b" => 64,
        _ => 0,
    }
}

/// Maps VLC `audio_sample_format_t` physical channels to a CoreAudio `AudioChannelLayout`
/// (equivalent to `channel_layout_MapFromVLC`).
pub fn channel_layout_map_from_vlc(fmt: &AudioSampleFormat) -> VlcResult<AudioChannelLayout> {
    let nb = fmt.nb_channels();
    if nb == 0 {
        return Err(VlcError::InvalidArg("zero audio channels".to_string()));
    }

    let mut bitmap = 0u32;
    let phys = fmt.physical_channels;
    if phys & AOUT_CHAN_LEFT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_LEFT;
    }
    if phys & AOUT_CHAN_RIGHT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_RIGHT;
    }
    if phys & AOUT_CHAN_CENTER != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_CENTER;
    }
    if phys & AOUT_CHAN_LFE != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_LFE_SCREEN;
    }
    if phys & AOUT_CHAN_REARLEFT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_LEFT_SURROUND;
    }
    if phys & AOUT_CHAN_REARRIGHT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_RIGHT_SURROUND;
    }
    if phys & AOUT_CHAN_REARCENTER != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_CENTER_SURROUND;
    }
    if phys & AOUT_CHAN_MIDDLELEFT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_LEFT_SURROUND_DIRECT;
    }
    if phys & AOUT_CHAN_MIDDLERIGHT != 0 {
        bitmap |= K_AUDIO_CHANNEL_BIT_RIGHT_SURROUND_DIRECT;
    }

    Ok(AudioChannelLayout {
        channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_BITMAP,
        channel_bitmap: bitmap,
        number_channel_descriptions: 0,
    })
}

/// Audio output port types reported by `AVAudioSession` (`enum port_type`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PortType {
    #[default]
    Default,
    Hdmi,
    Usb,
    Headphones,
}

impl PortType {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hdmi => "HDMI",
            Self::Usb => "USB",
            Self::Headphones => "Headphones",
            Self::Default => "Default",
        }
    }
}

/// `AVQueuedSampleBufferRenderingStatus`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RenderingStatus {
    #[default]
    Unknown,
    Rendering,
    Failed,
}

/// `AVAudioSessionInterruptionType` payload.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AudioSessionInterruption {
    Began,
    Ended { should_resume: bool },
}

/// `AVAudioSessionDeactivationSource`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum DeactivationSource {
    System,
    App,
}

/// `AVAudioSessionResumptionRecommendation`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum ResumptionRecommendation {
    ShouldResume,
    DoNotResume,
}

/// Sink metadata exposed on `audio_output_t::current_sink_info`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct SinkInfo {
    pub headphones: bool,
}

/// Log severity corresponding to `msg_Dbg`, `msg_Warn`, `msg_Err`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Host callback interface mirroring VLC `aout_*Report` / `aout_RestartRequest` / `msg_*` APIs.
pub trait AoutHost {
    fn mute_report(&mut self, muted: bool);
    fn volume_report(&mut self, volume: f32);
    fn timing_report(&mut self, system_now: VlcTick, pos_ticks: VlcTick);
    fn drained_report(&mut self);
    fn restart_request(&mut self, restart_dec: bool);
    fn policy_report(&mut self, corked: bool);
    fn set_headphones(&mut self, headphones: bool);
    fn log(&mut self, level: LogLevel, message: String);
}

/// Deterministic recording implementation of `AoutHost` for standalone use and testing.
#[derive(Debug, Clone, Default)]
pub struct RecordingAoutHost {
    pub sink_info: SinkInfo,
    pub muted_reports: Vec<bool>,
    pub volume_reports: Vec<f32>,
    pub timing_reports: Vec<(VlcTick, VlcTick)>,
    pub drained_count: u32,
    pub restart_requests: Vec<bool>,
    pub policy_reports: Vec<bool>,
    pub logs: Vec<(LogLevel, String)>,
}

impl AoutHost for RecordingAoutHost {
    fn mute_report(&mut self, muted: bool) {
        self.muted_reports.push(muted);
    }

    fn volume_report(&mut self, volume: f32) {
        self.volume_reports.push(volume);
    }

    fn timing_report(&mut self, system_now: VlcTick, pos_ticks: VlcTick) {
        self.timing_reports.push((system_now, pos_ticks));
    }

    fn drained_report(&mut self) {
        self.drained_count += 1;
    }

    fn restart_request(&mut self, restart_dec: bool) {
        self.restart_requests.push(restart_dec);
    }

    fn policy_report(&mut self, corked: bool) {
        self.policy_reports.push(corked);
    }

    fn set_headphones(&mut self, headphones: bool) {
        self.sink_info.headphones = headphones;
    }

    fn log(&mut self, level: LogLevel, message: String) {
        self.logs.push((level, message));
    }
}

/// State of the underlying `AVSampleBufferAudioRenderer`.
#[derive(Debug, Clone)]
pub struct AudioRendererState {
    pub muted: bool,
    pub volume: f32,
    pub ready_for_more_media_data: bool,
    pub requesting_media_data: bool,
    pub status: RenderingStatus,
    pub enqueued: VecDeque<SampleBuffer>,
    pub flushed_count: u64,
}

impl Default for AudioRendererState {
    fn default() -> Self {
        Self {
            muted: false,
            volume: 1.0,
            ready_for_more_media_data: true,
            requesting_media_data: false,
            status: RenderingStatus::Rendering,
            enqueued: VecDeque::new(),
            flushed_count: 0,
        }
    }
}

/// State of the underlying `AVSampleBufferRenderSynchronizer`.
#[derive(Debug, Clone)]
pub struct RenderSynchronizerState {
    pub rate: f32,
    pub current_time: CMTime,
    pub delays_rate_change_until_has_sufficient_media_data: bool,
    pub renderer_attached: bool,
    pub periodic_interval: Option<CMTime>,
    pub boundary_end: Option<CMTime>,
}

impl Default for RenderSynchronizerState {
    fn default() -> Self {
        Self {
            rate: 0.0,
            current_time: CMTime::make(0, 1),
            delays_rate_change_until_has_sufficient_media_data: true,
            renderer_attached: false,
            periodic_interval: None,
            boundary_end: None,
        }
    }
}

#[derive(Debug)]
struct BufferState {
    out_chain: VecDeque<VlcFrame>,
    pts_samples: i64,
    first_pts: VlcTick,
    last_date: VlcTick,
    sample_rate: u32,
    stopped: bool,
    date_reached: bool,
    draining: bool,
    has_observer: bool,
    has_drain_observer: bool,
}

impl Default for BufferState {
    fn default() -> Self {
        Self {
            out_chain: VecDeque::new(),
            pts_samples: -1,
            first_pts: VLC_TICK_INVALID,
            last_date: VLC_TICK_INVALID,
            sample_rate: 0,
            stopped: false,
            date_reached: false,
            draining: false,
            has_observer: false,
            has_drain_observer: false,
        }
    }
}

#[derive(Debug)]
struct SessionState {
    corked: bool,
    uncork_on_play: bool,
    active: bool,
    port_type: PortType,
    notify_others_on_deactivation: bool,
    fail_reactivation: Option<(String, i32)>,
}

impl Default for SessionState {
    fn default() -> Self {
        Self {
            corked: false,
            uncork_on_play: false,
            active: false,
            port_type: PortType::Default,
            notify_others_on_deactivation: false,
            fail_reactivation: None,
        }
    }
}

/// Core `VLCAVSample` audio output engine ported from `avsamplebuffer.m`.
pub struct VlcAvSample<H: AoutHost> {
    platform: ApplePlatform,
    os_version: (u32, u32),
    host: Mutex<H>,
    fmt_desc: Mutex<Option<AudioFormatDescription>>,
    renderer: Mutex<AudioRendererState>,
    sync: Mutex<RenderSynchronizerState>,
    bytes_per_frame: Mutex<usize>,
    buffer_lock: Mutex<BufferState>,
    buffer_wait: Condvar,
    session_lock: Mutex<SessionState>,
    notifications_registered: Mutex<bool>,
}

impl<H: AoutHost> VlcAvSample<H> {
    /// Mirrors `-[VLCAVSample init:]`, including the dummy `CMAudioFormatDescriptionCreate`
    /// warmup at Open time so playback timings are not affected later.
    pub fn new(platform: ApplePlatform, os_version: (u32, u32), host: H) -> VlcResult<Arc<Self>> {
        if !platform.supports_avsamplebuffer(os_version) {
            return Err(VlcError::Unsupported(format!(
                "platform {platform:?} version {}.{} below minimum",
                os_version.0, os_version.1
            )));
        }

        // Warm up format description creation with dummy 48 kHz stereo f32 PCM params.
        let dummy_desc = AudioStreamBasicDescription::dummy_warmup();
        let _dummy_fmt_desc = AudioFormatDescription::create(dummy_desc, None)?;

        Ok(Arc::new(Self {
            platform,
            os_version,
            host: Mutex::new(host),
            fmt_desc: Mutex::new(None),
            renderer: Mutex::new(AudioRendererState::default()),
            sync: Mutex::new(RenderSynchronizerState::default()),
            bytes_per_frame: Mutex::new(0),
            buffer_lock: Mutex::new(BufferState::default()),
            buffer_wait: Condvar::new(),
            session_lock: Mutex::new(SessionState::default()),
            notifications_registered: Mutex::new(false),
        }))
    }

    /// Access the underlying host (locked) for inspection or assertions.
    pub fn with_host<R>(&self, f: impl FnOnce(&mut H) -> R) -> R {
        let mut guard = self.host.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Access the renderer state snapshot (locked).
    pub fn with_renderer<R>(&self, f: impl FnOnce(&mut AudioRendererState) -> R) -> R {
        let mut guard = self.renderer.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Access the synchronizer state snapshot (locked).
    pub fn with_sync<R>(&self, f: impl FnOnce(&mut RenderSynchronizerState) -> R) -> R {
        let mut guard = self.sync.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut guard)
    }

    /// Returns `true` if `AVAudioSession` is currently active.
    pub fn is_session_active(&self) -> bool {
        self.session_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .active
    }

    /// Returns `true` if the session is currently corked due to an audio interruption.
    pub fn is_corked(&self) -> bool {
        self.session_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .corked
    }

    /// Returns `true` if deactivation requested notifying other audio sessions.
    pub fn notify_others_on_deactivation(&self) -> bool {
        self.session_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .notify_others_on_deactivation
    }

    /// Returns `true` if a periodic time observer is currently registered on the synchronizer.
    pub fn has_time_observer(&self) -> bool {
        self.buffer_lock
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .has_observer
    }

    /// Configures simulated `AVAudioSession` port type and activation behavior.
    pub fn configure_session(
        &self,
        port_type: PortType,
        fail_reactivation: Option<(String, i32)>,
    ) {
        let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
        session.port_type = port_type;
        session.fail_reactivation = fail_reactivation;
    }

    /// Mirrors `+[VLCAVSample CMTimeTotick:]`.
    pub fn cm_time_to_tick(timestamp: CMTime) -> VlcTick {
        timestamp.to_vlc_tick()
    }

    /// Mirrors `-[VLCAVSample selectDevice:]`.
    pub fn select_device(&self, _name: &str) -> VlcResult<()> {
        Ok(())
    }

    /// Mirrors `-[VLCAVSample setMute:]`.
    pub fn set_mute(&self, muted: bool) -> VlcResult<()> {
        self.with_renderer(|r| r.muted = muted);
        self.with_host(|h| h.mute_report(muted));
        Ok(())
    }

    /// Mirrors `-[VLCAVSample setVolume:]` (cubic volume scaling `volume^3`).
    pub fn set_volume(&self, volume: f32) -> VlcResult<()> {
        let scaled = volume * volume * volume;
        self.with_renderer(|r| r.volume = scaled);
        self.with_host(|h| h.volume_report(volume));
        Ok(())
    }

    /// Mirrors `-[VLCAVSample wrapBuffer:]`, taking ownership of `block`.
    pub fn wrap_buffer(&self, block: VlcFrame, pts_samples: i64, sample_rate: u32) -> VlcResult<SampleBuffer> {
        let fmt_desc = self
            .fmt_desc
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or_else(|| VlcError::Generic("missing CMAudioFormatDescription".to_string()))?;

        let bytes_per_frame = *self.bytes_per_frame.lock().unwrap_or_else(|e| e.into_inner());
        if bytes_per_frame == 0 {
            return Err(VlcError::InvalidArg("bytes_per_frame is 0".to_string()));
        }

        let num_samples = if block.nb_samples > 0 {
            block.nb_samples
        } else {
            (block.data.len() / bytes_per_frame) as u32
        };

        if block.data.len() < (num_samples as usize).saturating_mul(bytes_per_frame) {
            let msg = "CMSampleBufferRef creation failure: buffer smaller than sample count".to_string();
            self.with_host(|h| h.log(LogLevel::Warn, msg.clone()));
            return Err(VlcError::InvalidArg(msg));
        }

        let timing = SampleTimingInfo {
            duration: CMTime::invalid(),
            presentation_time_stamp: CMTime::make(pts_samples, sample_rate as i32),
            decode_time_stamp: CMTime::invalid(),
        };

        Ok(SampleBuffer {
            format_desc: fmt_desc,
            num_samples,
            timing,
            sample_size: bytes_per_frame,
            data: block.data,
        })
    }

    /// Mirrors `-[VLCAVSample flush]`.
    pub fn flush(&self) {
        let should_stop = {
            let buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            buf.pts_samples >= 0
        };
        if should_stop {
            self.stop_sync_renderer();
        }

        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
        buf.pts_samples = -1;
        buf.date_reached = false;
        buf.first_pts = VLC_TICK_INVALID;
        buf.last_date = VLC_TICK_INVALID;
    }

    /// Mirrors `-[VLCAVSample pause:date:]`.
    pub fn pause(&self, pause: bool, _date: VlcTick) {
        if self.platform.has_avaudiosession() && !pause {
            self.end_interruption();
        }

        let active = {
            let buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            buf.pts_samples >= 0
        };
        if active {
            self.with_sync(|s| s.rate = if pause { 0.0 } else { 1.0 });
        }
    }

    /// Mirrors `-[VLCAVSample whenTimeObserved:]`.
    pub fn when_time_observed(&self, time: CMTime, system_now: VlcTick) {
        let first_pts = {
            let buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            buf.first_pts
        };
        if first_pts == VLC_TICK_INVALID || time.value == 0 {
            return;
        }
        let pos_ticks = Self::cm_time_to_tick(time).saturating_add(first_pts);
        self.with_host(|h| h.timing_report(system_now, pos_ticks));
    }

    fn start_now_locked(&self, buf: &mut BufferState, _delta: VlcTick) {
        debug_assert!(!buf.date_reached);
        buf.date_reached = true;
        buf.has_observer = true;

        self.with_sync(|s| {
            s.rate = 1.0;
            s.current_time = CMTime::make(0, buf.sample_rate as i32);
            s.periodic_interval = Some(CMTime::make(CLOCK_FREQ, CLOCK_FREQ as i32));
        });

        if buf.draining {
            self.observe_end_locked(buf);
        }
    }

    fn observe_end_locked(&self, buf: &mut BufferState) {
        let mut samples = buf.pts_samples;
        for block in &buf.out_chain {
            samples += block.nb_samples as i64;
        }

        let end = CMTime::make(samples, buf.sample_rate as i32);
        buf.has_drain_observer = true;

        let current_time = self.with_sync(|s| {
            s.boundary_end = Some(end);
            s.current_time
        });

        // The boundary observer is not invoked if the end is already reached.
        if current_time.compare(end) != Ordering::Less {
            self.report_drained_locked(buf);
        }
    }

    fn report_drained_locked(&self, buf: &mut BufferState) {
        if buf.draining {
            buf.draining = false;
            self.with_host(|h| h.drained_report());
        }
    }

    /// Mirrors `-[VLCAVSample finishDrain]`.
    pub fn finish_drain(&self) {
        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.report_drained_locked(&mut buf);
    }

    /// Mirrors `-[VLCAVSample drain]`.
    pub fn drain(&self) {
        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
        buf.draining = true;
        if buf.pts_samples < 0 {
            self.report_drained_locked(&mut buf);
        } else if buf.date_reached {
            self.observe_end_locked(&mut buf);
        }
    }

    /// Deterministic non-blocking step of `-[VLCAVSample whenDataReady]` evaluated at `now`.
    ///
    /// Processes ready media data from `_outChain`, starts playback once `now` reaches
    /// `_lastDate - writtenTicks`, and returns the number of `SampleBuffer`s enqueued.
    pub fn process_data_ready(&self, now: VlcTick) -> VlcResult<usize> {
        let mut enqueued_count = 0usize;
        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());

        loop {
            let renderer_ready = self.with_renderer(|r| r.ready_for_more_media_data);
            if !(renderer_ready || !buf.date_reached) {
                break;
            }

            if !buf.date_reached && !buf.stopped {
                let written_time = CMTime::make(buf.pts_samples, buf.sample_rate as i32);
                let written_ticks = Self::cm_time_to_tick(written_time);
                let deadline = buf.last_date.saturating_sub(written_ticks);
                let delta = deadline.saturating_sub(now);

                if delta <= 0 {
                    self.with_host(|h| {
                        h.log(LogLevel::Debug, format!("starting late ({delta} us)"))
                    });
                    self.start_now_locked(&mut buf, delta);
                } else {
                    self.with_host(|h| {
                        h.log(LogLevel::Debug, format!("deferring start ({delta} us)"))
                    });
                    if buf.out_chain.is_empty() {
                        // In deterministic mode, caller advances time or pushes more blocks.
                        break;
                    }
                }
            }

            if buf.stopped || buf.out_chain.is_empty() {
                break;
            }

            let block = match buf.out_chain.pop_front() {
                Some(b) => b,
                None => break,
            };

            let pts_samples = buf.pts_samples;
            let sample_rate = buf.sample_rate;
            let sample_buf = self.wrap_buffer(block, pts_samples, sample_rate)?;

            buf.pts_samples += sample_buf.num_samples as i64;
            self.with_renderer(|r| r.enqueued.push_back(sample_buf));
            enqueued_count += 1;
        }

        Ok(enqueued_count)
    }

    /// Blocking-bounded variant of `whenDataReady` using `Condvar::wait_timeout` (never blocks
    /// indefinitely if `wait_timeout` is zero/small).
    pub fn wait_and_process_data_ready(&self, now: VlcTick, wait_timeout: Duration) -> VlcResult<usize> {
        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
        if !buf.stopped && buf.out_chain.is_empty() && !wait_timeout.is_zero() {
            let (guard, result) = self
                .buffer_wait
                .wait_timeout(buf, wait_timeout)
                .unwrap_or_else(|e| e.into_inner());
            buf = guard;
            if result.timed_out() && !buf.date_reached && !buf.stopped {
                self.with_host(|h| h.log(LogLevel::Debug, "started".to_string()));
                self.start_now_locked(&mut buf, 0);
            }
        }
        drop(buf);
        self.process_data_ready(now)
    }

    /// Advances the synchronizer's `currentTime`, triggering periodic and drain-boundary observers
    /// when applicable.
    pub fn advance_sync_time(&self, new_time: CMTime, system_now: VlcTick) {
        let (has_periodic, boundary_end) = self.with_sync(|s| {
            s.current_time = new_time;
            (s.periodic_interval.is_some(), s.boundary_end)
        });

        if has_periodic {
            self.when_time_observed(new_time, system_now);
        }

        if let Some(end) = boundary_end {
            if new_time.compare(end) != Ordering::Less {
                self.finish_drain();
            }
        }
    }

    /// Mirrors `-[VLCAVSample play:date:]`.
    pub fn play(&self, block: VlcFrame, date: VlcTick) {
        if self.platform.has_avaudiosession() {
            let should_uncork = {
                let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
                if session.uncork_on_play {
                    session.uncork_on_play = false;
                    true
                } else {
                    false
                }
            };
            if should_uncork {
                self.end_interruption();
            }
        }

        {
            let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            if buf.pts_samples == -1 {
                buf.stopped = false;
                buf.first_pts = block.pts;
                buf.pts_samples = 0;
                self.with_renderer(|r| r.requesting_media_data = true);
            }
            buf.last_date = date;
            buf.out_chain.push_back(block);
            self.buffer_wait.notify_one();
        }

        let failed = self.with_renderer(|r| r.status == RenderingStatus::Failed);
        if failed {
            self.with_host(|h| {
                h.log(
                    LogLevel::Error,
                    "AVQueuedSampleBufferRenderingStatusFailed, restarting".to_string(),
                );
                h.restart_request(false);
            });
        }
    }

    /// Mirrors `-[VLCAVSample stopSyncRenderer]`.
    pub fn stop_sync_renderer(&self) {
        let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
        self.with_sync(|s| s.rate = 0.0);

        self.with_renderer(|r| {
            r.requesting_media_data = false;
            r.enqueued.clear();
            r.flushed_count += 1;
        });

        if buf.date_reached {
            buf.has_observer = false;
            self.with_sync(|s| s.periodic_interval = None);
        }

        if buf.has_drain_observer {
            buf.has_drain_observer = false;
            self.with_sync(|s| s.boundary_end = None);
        }
        buf.draining = false;
        buf.stopped = true;
        buf.out_chain.clear();

        self.buffer_wait.notify_one();
    }

    /// Mirrors `-[VLCAVSample stop]`.
    pub fn stop(&self) {
        let pts_active = {
            let buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            buf.pts_samples >= 0
        };
        if pts_active {
            self.stop_sync_renderer();
        }

        self.with_sync(|s| s.renderer_attached = false);

        if self.platform.has_avaudiosession() {
            let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
            session.active = false;
            session.notify_others_on_deactivation = true;
        }

        *self.fmt_desc.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *self
            .notifications_registered
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = false;
    }

    /// Mirrors `-[VLCAVSample flushedAutomatically:]`.
    pub fn flushed_automatically(&self) {
        self.with_host(|h| h.log(LogLevel::Warn, "flushedAutomatically".to_string()));
        self.finish_drain();
        self.with_host(|h| h.restart_request(false));
    }

    /// Mirrors `-[VLCAVSample outputConfigurationChanged:]`.
    pub fn output_configuration_changed(&self) {
        self.with_host(|h| h.log(LogLevel::Warn, "outputConfigurationChanged".to_string()));
        self.with_host(|h| h.restart_request(false));
    }

    /// Mirrors `-[VLCAVSample beginInterruption]`.
    pub fn begin_interruption(&self) {
        if !self.platform.has_avaudiosession() {
            return;
        }
        let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
        if !session.corked {
            session.corked = true;
            self.with_host(|h| h.policy_report(true));
        }
    }

    /// Mirrors `-[VLCAVSample endInterruption]`.
    pub fn end_interruption(&self) {
        if !self.platform.has_avaudiosession() {
            return;
        }
        let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
        if session.corked {
            if let Some((domain, code)) = &session.fail_reactivation {
                let msg = format!("AVAudioSession reactivation failed: {domain}({code})");
                self.with_host(|h| h.log(LogLevel::Error, msg));
            } else {
                session.active = true;
                session.corked = false;
                self.with_host(|h| h.policy_report(false));
            }
        }
    }

    /// Mirrors `-[VLCAVSample sessionDidBecomeInactive:]`.
    pub fn session_did_become_inactive(&self, source: DeactivationSource) {
        if self.platform.supports_avas_activation_lifecycle(self.os_version)
            && source == DeactivationSource::System
        {
            self.begin_interruption();
        }
    }

    /// Mirrors `-[VLCAVSample resumptionRecommended:]`.
    pub fn resumption_recommended(&self, recommendation: ResumptionRecommendation) {
        if self.platform.supports_avas_activation_lifecycle(self.os_version)
            && recommendation == ResumptionRecommendation::ShouldResume
        {
            self.end_interruption();
        }
    }

    /// Mirrors `-[VLCAVSample handleInterruption:]`.
    pub fn handle_interruption(&self, interruption: AudioSessionInterruption) {
        if !self.platform.has_avaudiosession() {
            return;
        }
        match interruption {
            AudioSessionInterruption::Began => self.begin_interruption(),
            AudioSessionInterruption::Ended { should_resume } => {
                if should_resume {
                    self.end_interruption();
                }
            }
        }
    }

    /// Mirrors `-[VLCAVSample start:]`.
    pub fn start(&self, fmt: &mut AudioSampleFormat) -> bool {
        if aout_bits_per_sample(fmt.format) == 0 {
            return false; // Can handle passthrough? No, PCM only.
        }

        fmt.format = VLC_CODEC_FL32;

        if self.platform.has_avaudiosession() {
            let port_type = {
                let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
                session.active = true;
                session.notify_others_on_deactivation = false;
                session.port_type
            };
            let nb_ch = fmt.nb_channels();
            self.with_host(|h| {
                h.log(
                    LogLevel::Debug,
                    format!("Output on {}, channel count: {nb_ch}", port_type.as_str()),
                );
                h.set_headphones(port_type == PortType::Headphones);
            });
        }

        let layout = match channel_layout_map_from_vlc(fmt) {
            Ok(l) => l,
            Err(_) => {
                self.deactivate_session_on_error();
                return false;
            }
        };

        let desc = AudioStreamBasicDescription::linear_pcm_f32(fmt.rate, fmt.nb_channels());
        let fmt_desc = match AudioFormatDescription::create(desc, Some(layout)) {
            Ok(fd) => fd,
            Err(err) => {
                self.with_host(|h| {
                    h.log(
                        LogLevel::Warn,
                        format!("CMAudioFormatDescriptionRef creation failure: {err}"),
                    )
                });
                self.deactivate_session_on_error();
                return false;
            }
        };

        *self.fmt_desc.lock().unwrap_or_else(|e| e.into_inner()) = Some(fmt_desc);

        self.with_renderer(|r| {
            *r = AudioRendererState::default();
        });

        self.with_sync(|s| {
            *s = RenderSynchronizerState::default();
            s.delays_rate_change_until_has_sufficient_media_data = false;
            s.renderer_attached = true;
        });

        {
            let mut buf = self.buffer_lock.lock().unwrap_or_else(|e| e.into_inner());
            buf.stopped = false;
            buf.date_reached = false;
            buf.pts_samples = -1;
            buf.first_pts = VLC_TICK_INVALID;
            buf.last_date = VLC_TICK_INVALID;
            buf.sample_rate = fmt.rate;
            buf.draining = false;
            buf.has_observer = false;
            buf.has_drain_observer = false;
            buf.out_chain.clear();
        }

        *self.bytes_per_frame.lock().unwrap_or_else(|e| e.into_inner()) =
            desc.bytes_per_frame as usize;

        if self.platform.has_avaudiosession() {
            let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
            session.uncork_on_play = session.corked;
        }

        *self
            .notifications_registered
            .lock()
            .unwrap_or_else(|e| e.into_inner()) = true;

        true
    }

    fn deactivate_session_on_error(&self) {
        if self.platform.has_avaudiosession() {
            let mut session = self.session_lock.lock().unwrap_or_else(|e| e.into_inner());
            session.active = false;
            session.notify_others_on_deactivation = true;
        }
    }
}

/// Top-level VLC `audio_output_t` module wrapper mirroring `Open`, `Close`, and the C callbacks.
pub struct AvSampleAudioOutput<H: AoutHost> {
    sys: Arc<VlcAvSample<H>>,
}

impl<H: AoutHost> AvSampleAudioOutput<H> {
    /// Mirrors `Open(vlc_object_t *)`.
    pub fn open(platform: ApplePlatform, os_version: (u32, u32), host: H) -> VlcResult<Self> {
        let sys = VlcAvSample::new(platform, os_version, host)?;
        Ok(Self { sys })
    }

    /// Returns a shared handle to the inner `VlcAvSample` state machine.
    pub fn inner(&self) -> &Arc<VlcAvSample<H>> {
        &self.sys
    }

    /// Mirrors `Start(audio_output_t *, audio_sample_format_t *)`.
    pub fn start(&self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if self.sys.start(fmt) {
            Ok(())
        } else {
            Err(VlcError::Generic("AVSampleBuffer start failed".to_string()))
        }
    }

    /// Mirrors `Stop(audio_output_t *)`.
    pub fn stop(&self) {
        self.sys.stop();
    }

    /// Mirrors `Play(audio_output_t *, block_t *, vlc_tick_t)`.
    pub fn play(&self, block: VlcFrame, date: VlcTick) {
        self.sys.play(block, date);
    }

    /// Mirrors `Pause(audio_output_t *, bool, vlc_tick_t)`.
    pub fn pause(&self, pause: bool, date: VlcTick) {
        self.sys.pause(pause, date);
    }

    /// Mirrors `Flush(audio_output_t *)`.
    pub fn flush(&self) {
        self.sys.flush();
    }

    /// Mirrors `Drain(audio_output_t *)`.
    pub fn drain(&self) {
        self.sys.drain();
    }

    /// Mirrors `VolumeSet(audio_output_t *, float)`.
    pub fn volume_set(&self, volume: f32) -> VlcResult<()> {
        self.sys.set_volume(volume)
    }

    /// Mirrors `MuteSet(audio_output_t *, bool)`.
    pub fn mute_set(&self, mute: bool) -> VlcResult<()> {
        self.sys.set_mute(mute)
    }

    /// Mirrors `DeviceSelect(audio_output_t *, const char *)`.
    pub fn device_select(&self, name: &str) -> VlcResult<()> {
        self.sys.select_device(name)
    }

    /// Mirrors `Close(vlc_object_t *)`.
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cmtime_scaling_and_comparison() {
        let t = CMTime::make(48_000, 48_000);
        assert_eq!(VlcAvSample::<RecordingAoutHost>::cm_time_to_tick(t), CLOCK_FREQ);

        let half = CMTime::make(24_000, 48_000);
        assert_eq!(
            VlcAvSample::<RecordingAoutHost>::cm_time_to_tick(half),
            CLOCK_FREQ / 2
        );
        assert_eq!(half.compare(t), Ordering::Less);
        assert_eq!(t.compare(CMTime::make(1, 1)), Ordering::Equal);
        assert_eq!(CMTime::invalid().to_vlc_tick(), VLC_TICK_INVALID);
    }

    #[test]
    fn start_rejects_passthrough_and_configures_pcm_f32() {
        let aout = AvSampleAudioOutput::open(
            ApplePlatform::IOs,
            (16, 0),
            RecordingAoutHost::default(),
        )
        .expect("open should succeed");
        aout.inner().configure_session(PortType::Headphones, None);

        let mut pt_fmt = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"ac3 "), 48_000, AOUT_CHANS_STEREO);
        assert!(aout.start(&mut pt_fmt).is_err());

        let mut pcm_fmt = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"s16l"), 48_000, AOUT_CHANS_STEREO);
        assert!(aout.start(&mut pcm_fmt).is_ok());
        assert_eq!(pcm_fmt.format, VLC_CODEC_FL32);
        aout.inner().with_host(|h| {
            assert!(h.sink_info.headphones);
        });
    }

    #[test]
    fn volume_cubic_taper_and_mute_reports() {
        let aout = AvSampleAudioOutput::open(
            ApplePlatform::MacOs,
            (13, 0),
            RecordingAoutHost::default(),
        )
        .expect("open should succeed");

        aout.volume_set(0.5).unwrap();
        aout.mute_set(true).unwrap();

        aout.inner().with_renderer(|r| {
            assert!((r.volume - 0.125).abs() < 1e-6);
            assert!(r.muted);
        });
        aout.inner().with_host(|h| {
            assert_eq!(h.volume_reports, vec![0.5]);
            assert_eq!(h.muted_reports, vec![true]);
        });
    }

    #[test]
    fn play_timing_and_drain_state_machine() {
        let aout = AvSampleAudioOutput::open(
            ApplePlatform::MacOs,
            (12, 0),
            RecordingAoutHost::default(),
        )
        .expect("open should succeed");
        let mut fmt = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"s16l"), 48_000, AOUT_CHANS_STEREO);
        aout.start(&mut fmt).unwrap();

        let mut frame = VlcFrame::new(vec![0u8; 480 * 8]);
        frame.pts = vlc_tick_from_ms(1_000);
        frame.nb_samples = 480;

        let target_date = vlc_tick_from_ms(1_050);
        aout.play(frame, target_date);

        // Before deadline: pre-enqueues the buffer while deferring sync rate start.
        let enqueued_early = aout.inner().process_data_ready(vlc_tick_from_ms(1_010)).unwrap();
        assert_eq!(enqueued_early, 1);
        aout.inner().with_sync(|s| assert_eq!(s.rate, 0.0));

        // At deadline: delta <= 0 starts playback and sets sync rate to 1.0.
        let enqueued_at_deadline = aout.inner().process_data_ready(target_date).unwrap();
        assert_eq!(enqueued_at_deadline, 0);
        aout.inner().with_sync(|s| assert_eq!(s.rate, 1.0));

        // Drain + advance sync time past end boundary triggers drained report and timing report.
        aout.drain();
        aout.inner()
            .advance_sync_time(CMTime::make(480, 48_000), vlc_tick_from_ms(1_060));

        aout.inner().with_host(|h| {
            assert_eq!(h.drained_count, 1);
            assert_eq!(
                h.timing_reports,
                vec![(vlc_tick_from_ms(1_060), vlc_tick_from_ms(1_010))]
            );
        });

        aout.flush();
        aout.stop();
    }

    #[test]
    fn ios_interruption_corking_and_uncork_on_play() {
        let aout = AvSampleAudioOutput::open(
            ApplePlatform::IOs,
            (17, 0),
            RecordingAoutHost::default(),
        )
        .expect("open should succeed");
        let mut fmt = AudioSampleFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_STEREO);
        aout.start(&mut fmt).unwrap();

        aout.inner()
            .handle_interruption(AudioSessionInterruption::Began);
        aout.inner().with_host(|h| assert_eq!(h.policy_reports, vec![true]));

        aout.inner()
            .handle_interruption(AudioSessionInterruption::Ended { should_resume: true });
        aout.inner()
            .with_host(|h| assert_eq!(h.policy_reports, vec![true, false]));

        aout.stop();
    }
}
