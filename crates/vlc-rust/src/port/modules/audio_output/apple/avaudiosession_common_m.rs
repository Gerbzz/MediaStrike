//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/avaudiosession_common.m`
//! (and its paired declarations from `avaudiosession_common.h`).
//!
//! Upstream provenance:
//! - File: `modules/audio_output/apple/avaudiosession_common.m`
//! - Copyright (C) 2012 - 2024 VLC authors and VideoLAN
//! - Authors: Felix Paul Kühne <fkuehne at videolan dot org>
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Port identifier matching Apple's `AVAudioSessionPortUSBAudio`.
pub const AV_AUDIO_SESSION_PORT_USB_AUDIO: &str = "USBAudio";
/// Port identifier matching Apple's `AVAudioSessionPortHDMI`.
pub const AV_AUDIO_SESSION_PORT_HDMI: &str = "HDMI";
/// Port identifier matching Apple's `AVAudioSessionPortHeadphones`.
pub const AV_AUDIO_SESSION_PORT_HEADPHONES: &str = "Headphones";
/// Port identifier matching Apple's `AVAudioSessionPortBuiltInSpeaker`.
pub const AV_AUDIO_SESSION_PORT_BUILT_IN_SPEAKER: &str = "Speaker";

/// Category identifier matching Apple's `AVAudioSessionCategoryPlayback`.
pub const AV_AUDIO_SESSION_CATEGORY_PLAYBACK: &str = "AVAudioSessionCategoryPlayback";
/// Mode identifier matching Apple's `AVAudioSessionModeMoviePlayback`.
pub const AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK: &str = "AVAudioSessionModeMoviePlayback";

/// Audio channel bitmask constants from `vlc_es.h`.
pub const AOUT_CHAN_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REAR_LEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REAR_RIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_MIDDLE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_MIDDLE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;

pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_5_1: u16 =
    AOUT_CHANS_FRONT | AOUT_CHAN_CENTER | AOUT_CHAN_REAR_LEFT | AOUT_CHAN_REAR_RIGHT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHAN_MIDDLE_LEFT | AOUT_CHAN_MIDDLE_RIGHT;

/// Output port classification (`enum port_type` in `avaudiosession_common.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PortType {
    #[default]
    Default,
    Usb,
    Hdmi,
    Headphones,
}

/// Route sharing policy (`AVAudioSessionRouteSharingPolicy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RouteSharingPolicy {
    Default,
    #[default]
    LongFormAudio,
    LongFormVideo,
}

/// Spatial experience hint (`AVAudioSessionSpatialExperience` on visionOS).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum SpatialExperience {
    #[default]
    Fixed,
}

/// Target Apple OS and version used to evaluate `@available(...)` and `TARGET_OS_*` gates.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum ApplePlatform {
    Ios { major: u32, minor: u32 },
    Tvos { major: u32, minor: u32 },
    Watchos { major: u32, minor: u32 },
    Visionos { major: u32, minor: u32 },
}

impl Default for ApplePlatform {
    fn default() -> Self {
        Self::Ios { major: 17, minor: 0 }
    }
}

impl ApplePlatform {
    /// Returns `true` when running on watchOS (`TARGET_OS_WATCH`).
    pub const fn is_watch_os(self) -> bool {
        matches!(self, Self::Watchos { .. })
    }

    /// Returns `true` when running on visionOS (`TARGET_OS_VISION`).
    pub const fn is_vision_os(self) -> bool {
        matches!(self, Self::Visionos { .. })
    }

    /// Matches `@available(iOS 11.0, watchOS 7.0, tvOS 11.0, *)`.
    pub const fn supports_route_sharing_policy(self) -> bool {
        match self {
            Self::Ios { major, .. } => major >= 11,
            Self::Tvos { major, .. } => major >= 11,
            Self::Watchos { major, .. } => major >= 7,
            Self::Visionos { major, .. } => major >= 1,
        }
    }

    /// Matches `#if TARGET_OS_IOS || TARGET_OS_VISION` with `@available(iOS 13.0, *)`.
    pub const fn supports_long_form_video_policy(self) -> bool {
        match self {
            Self::Ios { major, .. } => major >= 13,
            Self::Visionos { major, .. } => major >= 1,
            Self::Tvos { .. } | Self::Watchos { .. } => false,
        }
    }

    /// Matches `@available(iOS 15.0, watchOS 8.0, tvOS 15.0, *)`.
    pub const fn supports_multichannel_content_api(self) -> bool {
        match self {
            Self::Ios { major, .. } => major >= 15,
            Self::Tvos { major, .. } => major >= 15,
            Self::Watchos { major, .. } => major >= 8,
            Self::Visionos { major, .. } => major >= 1,
        }
    }
}

/// Error returned by `AVAudioSession` operations (mirrors `NSError`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct SessionError {
    pub domain: String,
    pub code: i32,
}

impl SessionError {
    pub fn new(domain: impl Into<String>, code: i32) -> Self {
        Self {
            domain: domain.into(),
            code,
        }
    }
}

/// Description of an active audio route output (`AVAudioSessionPortDescription`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSessionPortDescription {
    pub port_type: String,
}

impl AudioSessionPortDescription {
    pub fn new(port_type: impl Into<String>) -> Self {
        Self {
            port_type: port_type.into(),
        }
    }
}

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Pure-Rust representation of `audio_sample_format_t` (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u16,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            i_format: VlcFourcc::from_bytes(*b"fl32"),
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            i_chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            i_bytes_per_frame: 8,
            i_frame_length: 1,
            i_bitspersample: 32,
            i_blockalign: 8,
            i_channels: 2,
        }
    }
}

/// Returns the bits per sample for linear PCM VLC formats, or `0` for passthrough/compressed formats.
pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    match &format.to_bytes() {
        b"u8  " | b"s8  " => 8,
        b"u16l" | b"u16b" | b"s16l" | b"s16b" => 16,
        b"u24l" | b"u24b" | b"s24l" | b"s24b" | b"s243" | b"s24B" => 24,
        b"u32l" | b"u32b" | b"s32l" | b"s32b" | b"fl32" | b"f32l" | b"f32b" => 32,
        b"fl64" | b"f64l" | b"f64b" => 64,
        _ => 0,
    }
}

/// Returns the number of channels described by `fmt.i_physical_channels` (`aout_FormatNbChannels`).
pub const fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

/// Recomputes derived channel count and frame byte sizing on `fmt` (`aout_FormatPrepare`).
pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    fmt.i_channels = aout_format_nb_channels(fmt) as u8;
    fmt.i_bitspersample = aout_bits_per_sample(fmt.i_format);
    if fmt.i_bitspersample > 0 {
        fmt.i_bytes_per_frame = (fmt.i_bitspersample / 8) * fmt.i_channels as u32;
        fmt.i_frame_length = 1;
        fmt.i_blockalign = fmt.i_bytes_per_frame;
    }
}

/// Severity level for messages emitted through `audio_output_t` (`msg_Dbg`/`msg_Warn`/`msg_Err`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum LogLevel {
    Debug,
    Warn,
    Error,
}

/// Recorded log message from `avas_*` operations.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioOutputLog {
    pub level: LogLevel,
    pub message: String,
}

/// Context representing `audio_output_t *p_aout` for variable lookup and logging.
#[derive(Debug, Clone, Default)]
pub struct AudioOutputContext {
    pub role: Option<String>,
    pub logs: Vec<AudioOutputLog>,
}

impl AudioOutputContext {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_role(role: impl Into<String>) -> Self {
        Self {
            role: Some(role.into()),
            logs: Vec::new(),
        }
    }

    /// Mirrors `var_InheritString(p_aout, name)` for the `"role"` variable.
    pub fn var_inherit_string(&self, name: &str) -> Option<&str> {
        match name {
            "role" => self.role.as_deref(),
            _ => None,
        }
    }

    pub fn dbg(&mut self, message: impl Into<String>) {
        self.logs.push(AudioOutputLog {
            level: LogLevel::Debug,
            message: message.into(),
        });
    }

    pub fn warn(&mut self, message: impl Into<String>) {
        self.logs.push(AudioOutputLog {
            level: LogLevel::Warn,
            message: message.into(),
        });
    }

    pub fn err(&mut self, message: impl Into<String>) {
        self.logs.push(AudioOutputLog {
            level: LogLevel::Error,
            message: message.into(),
        });
    }
}

/// Abstraction over Apple's `AVAudioSession` instance.
pub trait AvAudioSession {
    fn platform(&self) -> ApplePlatform;
    fn maximum_output_number_of_channels(&self) -> i32;
    fn output_number_of_channels(&self) -> i32;
    fn set_preferred_output_number_of_channels(&mut self, channels: i32) -> Result<(), SessionError>;
    fn set_supports_multichannel_content(&mut self, supports: bool) -> Result<(), SessionError>;
    fn set_preferred_sample_rate(&mut self, sample_rate: f64) -> Result<(), SessionError>;
    fn current_route_outputs(&self) -> &[AudioSessionPortDescription];
    fn set_category_mode_policy_options(
        &mut self,
        category: &str,
        mode: &str,
        policy: RouteSharingPolicy,
        options: usize,
    ) -> Result<(), SessionError>;
    fn set_category(&mut self, category: &str) -> Result<(), SessionError>;
    fn set_mode(&mut self, mode: &str) -> Result<(), SessionError>;
    fn set_active(&mut self, active: bool, options: usize) -> Result<(), SessionError>;
    fn set_intended_spatial_experience(
        &mut self,
        experience: SpatialExperience,
    ) -> Result<(), SessionError>;
}

/// Stateful pure-Rust `AVAudioSession` model suitable for cross-platform execution and testing.
#[derive(Debug, Clone)]
pub struct VirtualAudioSession {
    pub platform: ApplePlatform,
    pub max_output_channels: i32,
    pub output_channels: i32,
    pub preferred_output_channels: Option<i32>,
    pub supports_multichannel_content: Option<bool>,
    pub preferred_sample_rate: Option<f64>,
    pub route_outputs: Vec<AudioSessionPortDescription>,
    pub category: Option<String>,
    pub mode: Option<String>,
    pub route_sharing_policy: Option<RouteSharingPolicy>,
    pub category_options: Option<usize>,
    pub active: bool,
    pub active_calls: usize,
    pub last_active_options: Option<usize>,
    pub intended_spatial_experience: Option<SpatialExperience>,
    pub fail_preferred_channels: Option<SessionError>,
    pub clamp_output_channels_to: Option<i32>,
    pub fail_sample_rate: Option<SessionError>,
    pub fail_set_category: Option<SessionError>,
    pub fail_set_active: Option<SessionError>,
    pub fail_spatial_experience: Option<SessionError>,
}

impl Default for VirtualAudioSession {
    fn default() -> Self {
        Self {
            platform: ApplePlatform::default(),
            max_output_channels: 2,
            output_channels: 2,
            preferred_output_channels: None,
            supports_multichannel_content: None,
            preferred_sample_rate: None,
            route_outputs: Vec::new(),
            category: None,
            mode: None,
            route_sharing_policy: None,
            category_options: None,
            active: false,
            active_calls: 0,
            last_active_options: None,
            intended_spatial_experience: None,
            fail_preferred_channels: None,
            clamp_output_channels_to: None,
            fail_sample_rate: None,
            fail_set_category: None,
            fail_set_active: None,
            fail_spatial_experience: None,
        }
    }
}

impl AvAudioSession for VirtualAudioSession {
    fn platform(&self) -> ApplePlatform {
        self.platform
    }

    fn maximum_output_number_of_channels(&self) -> i32 {
        self.max_output_channels
    }

    fn output_number_of_channels(&self) -> i32 {
        self.output_channels
    }

    fn set_preferred_output_number_of_channels(&mut self, channels: i32) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_preferred_channels {
            return Err(err.clone());
        }
        self.preferred_output_channels = Some(channels);
        self.output_channels = match self.clamp_output_channels_to {
            Some(cap) => channels.min(cap),
            None => channels,
        };
        Ok(())
    }

    fn set_supports_multichannel_content(&mut self, supports: bool) -> Result<(), SessionError> {
        self.supports_multichannel_content = Some(supports);
        Ok(())
    }

    fn set_preferred_sample_rate(&mut self, sample_rate: f64) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_sample_rate {
            return Err(err.clone());
        }
        self.preferred_sample_rate = Some(sample_rate);
        Ok(())
    }

    fn current_route_outputs(&self) -> &[AudioSessionPortDescription] {
        &self.route_outputs
    }

    fn set_category_mode_policy_options(
        &mut self,
        category: &str,
        mode: &str,
        policy: RouteSharingPolicy,
        options: usize,
    ) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_set_category {
            return Err(err.clone());
        }
        self.category = Some(category.to_owned());
        self.mode = Some(mode.to_owned());
        self.route_sharing_policy = Some(policy);
        self.category_options = Some(options);
        Ok(())
    }

    fn set_category(&mut self, category: &str) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_set_category {
            return Err(err.clone());
        }
        self.category = Some(category.to_owned());
        Ok(())
    }

    fn set_mode(&mut self, mode: &str) -> Result<(), SessionError> {
        self.mode = Some(mode.to_owned());
        Ok(())
    }

    fn set_active(&mut self, active: bool, options: usize) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_set_active {
            return Err(err.clone());
        }
        self.active = active;
        self.active_calls += 1;
        self.last_active_options = Some(options);
        Ok(())
    }

    fn set_intended_spatial_experience(
        &mut self,
        experience: SpatialExperience,
    ) -> Result<(), SessionError> {
        if let Some(err) = &self.fail_spatial_experience {
            return Err(err.clone());
        }
        self.intended_spatial_experience = Some(experience);
        Ok(())
    }
}

/// Atomic reference counter matching `vlc_atomic_rc_t` initialized via `VLC_STATIC_RC` (`refs = 1`).
#[derive(Debug)]
pub struct ActiveRefCounter {
    refs: AtomicUsize,
}

impl Default for ActiveRefCounter {
    fn default() -> Self {
        Self::new()
    }
}

impl ActiveRefCounter {
    /// Initializes the reference counter to `1` (`VLC_STATIC_RC`).
    pub const fn new() -> Self {
        Self {
            refs: AtomicUsize::new(1),
        }
    }

    /// Increments the reference count (`vlc_atomic_rc_inc`).
    pub fn inc(&self) {
        self.refs.fetch_add(1, Ordering::Relaxed);
    }

    /// Decrements the reference count (`vlc_atomic_rc_dec`), returning `true` when it reaches `0`.
    pub fn dec(&self) -> bool {
        let mut cur = self.refs.load(Ordering::Acquire);
        loop {
            if cur == 0 {
                return false;
            }
            match self.refs.compare_exchange_weak(
                cur,
                cur - 1,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(prev) => return prev == 1,
                Err(next) => cur = next,
            }
        }
    }

    /// Returns the current reference count (`vlc_atomic_rc_get`).
    pub fn get(&self) -> usize {
        self.refs.load(Ordering::Relaxed)
    }
}

static ACTIVE_RC: ActiveRefCounter = ActiveRefCounter::new();

/// Configures `AVAudioSession` channel count and sample rate for `fmt` (`avas_PrepareFormat`).
pub fn avas_prepare_format<S: AvAudioSession>(
    aout: &mut AudioOutputContext,
    instance: &mut S,
    fmt: &mut AudioSampleFormat,
    spatial_audio: bool,
) {
    if aout_bits_per_sample(fmt.i_format) == 0 {
        // Don't touch the number of channels for passthrough.
        return;
    }

    let max_channel_count = instance.maximum_output_number_of_channels().max(0) as u32;
    let mut channel_count = aout_format_nb_channels(fmt);

    // Increase the preferred number of output channels if possible.
    if channel_count > max_channel_count {
        if !spatial_audio {
            aout.warn(format!(
                "Requested channel count {channel_count} not fully supported, downmixing to {max_channel_count}"
            ));
        }
        channel_count = max_channel_count;
    }

    let platform = instance.platform();
    if !platform.is_watch_os() {
        let res = instance.set_preferred_output_number_of_channels(channel_count as i32);
        let actual = instance.output_number_of_channels();
        if res.is_err() || actual != channel_count as i32 {
            // Not critical, output channels layout will be Stereo.
            let (domain, code) = match &res {
                Err(err) => (err.domain.as_str(), err.code),
                Ok(()) => ("", 0),
            };
            aout.warn(format!(
                "setPreferredOutputNumberOfChannels failed {domain}({code})"
            ));
            channel_count = 2;
        }
    } else {
        channel_count = 2;
    }

    if spatial_audio {
        if platform.supports_multichannel_content_api() {
            // Not mandatory, SpatialAudio can work without it. It just signals to
            // the user that he is playing spatial content.
            let _ = instance.set_supports_multichannel_content(aout_format_nb_channels(fmt) > 2);
        }
    } else if channel_count == 2 && aout_format_nb_channels(fmt) > 2 {
        // Ask the core to downmix to stereo if the preferred number of channels can't be set.
        fmt.i_physical_channels = AOUT_CHANS_STEREO;
        aout_format_prepare(fmt);
    }

    if !platform.is_watch_os() {
        if let Err(err) = instance.set_preferred_sample_rate(fmt.i_rate as f64) {
            // Not critical, we can use any sample rates.
            aout.dbg(format!(
                "setPreferredSampleRate failed {}({})",
                err.domain, err.code
            ));
        }
    }
}

/// Determines the active output port type from `AVAudioSession` (`avas_GetPortType`).
pub fn avas_get_port_type<S: AvAudioSession>(
    _aout: &AudioOutputContext,
    instance: &S,
) -> VlcResult<PortType> {
    let mut port_type = PortType::Default;

    for out in instance.current_route_outputs() {
        port_type = match out.port_type.as_str() {
            AV_AUDIO_SESSION_PORT_USB_AUDIO => PortType::Usb,
            AV_AUDIO_SESSION_PORT_HDMI => PortType::Hdmi,
            AV_AUDIO_SESSION_PORT_HEADPHONES => PortType::Headphones,
            _ => PortType::Default,
        };

        if port_type == PortType::Hdmi {
            // Prefer HDMI.
            break;
        }
    }

    Ok(port_type)
}

/// Resolves the `AVAudioSessionRouteSharingPolicy` for the configured `"role"` variable (`GetRouteSharingPolicy`).
pub fn get_route_sharing_policy(
    aout: &AudioOutputContext,
    platform: ApplePlatform,
) -> RouteSharingPolicy {
    // LongFormAudio by default.
    let mut policy = RouteSharingPolicy::LongFormAudio;
    let video_policy = if platform.supports_long_form_video_policy() {
        RouteSharingPolicy::LongFormVideo
    } else {
        RouteSharingPolicy::LongFormAudio
    };

    if let Some(role) = aout.var_inherit_string("role") {
        // Alphabetically sorted to mirror `bsearch` over `role_list` in `avaudiosession_common.m`.
        let role_list: [(&str, RouteSharingPolicy); 9] = [
            ("accessibility", RouteSharingPolicy::Default),
            ("animation", RouteSharingPolicy::Default),
            ("communication", RouteSharingPolicy::Default),
            ("game", RouteSharingPolicy::LongFormAudio),
            ("music", RouteSharingPolicy::LongFormAudio),
            ("notification", RouteSharingPolicy::Default),
            ("production", RouteSharingPolicy::Default),
            ("test", RouteSharingPolicy::Default),
            ("video", video_policy),
        ];

        if let Ok(idx) = role_list.binary_search_by_key(&role, |&(k, _)| k) {
            policy = role_list[idx].1;
        }
    }

    policy
}

/// Activates or deactivates `AVAudioSession` with an explicit `ActiveRefCounter` (`avas_SetActive`).
pub fn avas_set_active_with_rc<S: AvAudioSession>(
    aout: &mut AudioOutputContext,
    instance: &mut S,
    active: bool,
    options: usize,
    active_rc: &ActiveRefCounter,
) -> VlcResult<()> {
    let platform = instance.platform();

    let result: Result<(), SessionError> = if active {
        let mut res = if platform.supports_route_sharing_policy() {
            let policy = get_route_sharing_policy(aout, platform);
            instance.set_category_mode_policy_options(
                AV_AUDIO_SESSION_CATEGORY_PLAYBACK,
                AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK,
                policy,
                0,
            )
        } else {
            instance
                .set_category(AV_AUDIO_SESSION_CATEGORY_PLAYBACK)
                .and_then(|()| instance.set_mode(AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK))
        };

        if res.is_ok() {
            res = instance.set_active(true, options);
        }
        if res.is_ok() && platform.is_vision_os() {
            res = instance.set_intended_spatial_experience(SpatialExperience::Fixed);
        }
        if res.is_ok() {
            active_rc.inc();
        }
        res
    } else if active_rc.dec() {
        instance.set_active(false, options)
    } else {
        Ok(())
    };

    if let Err(err) = result {
        let msg = format!(
            "AVAudioSession playback change failed: {}({})",
            err.domain, err.code
        );
        aout.err(msg.clone());
        return Err(VlcError::Generic(msg));
    }

    Ok(())
}

/// Activates or deactivates `AVAudioSession` using the process-wide `ACTIVE_RC` (`avas_SetActive`).
pub fn avas_set_active<S: AvAudioSession>(
    aout: &mut AudioOutputContext,
    instance: &mut S,
    active: bool,
    options: usize,
) -> VlcResult<()> {
    avas_set_active_with_rc(aout, instance, active, options, &ACTIVE_RC)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prepare_format_passthrough_and_downmix() {
        let mut aout = AudioOutputContext::new();
        let mut session = VirtualAudioSession {
            max_output_channels: 2,
            ..VirtualAudioSession::default()
        };

        // Passthrough AC-3 should not be touched.
        let mut passthrough = AudioSampleFormat {
            i_format: VlcFourcc::from_bytes(*b"a52 "),
            i_physical_channels: AOUT_CHANS_5_1,
            i_channels: 6,
            ..AudioSampleFormat::default()
        };
        avas_prepare_format(&mut aout, &mut session, &mut passthrough, false);
        assert_eq!(passthrough.i_physical_channels, AOUT_CHANS_5_1);
        assert!(session.preferred_output_channels.is_none());

        // Multichannel linear PCM with 2-channel hardware cap downmixes to stereo.
        let mut pcm = AudioSampleFormat {
            i_format: VlcFourcc::from_bytes(*b"fl32"),
            i_rate: 44_100,
            i_physical_channels: AOUT_CHANS_5_1,
            i_channels: 6,
            ..AudioSampleFormat::default()
        };
        avas_prepare_format(&mut aout, &mut session, &mut pcm, false);
        assert_eq!(pcm.i_physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(pcm.i_channels, 2);
        assert_eq!(pcm.i_bytes_per_frame, 8);
        assert_eq!(session.preferred_sample_rate, Some(44_100.0));
        assert!(aout.logs.iter().any(|l| l.level == LogLevel::Warn));

        // Spatial audio on iOS 15+ preserves multichannel layout and flags multichannel content.
        let mut spatial_session = VirtualAudioSession {
            platform: ApplePlatform::Ios {
                major: 16,
                minor: 0,
            },
            max_output_channels: 8,
            ..VirtualAudioSession::default()
        };
        let mut spatial_pcm = AudioSampleFormat {
            i_format: VlcFourcc::from_bytes(*b"fl32"),
            i_physical_channels: AOUT_CHANS_7_1,
            i_channels: 8,
            ..AudioSampleFormat::default()
        };
        avas_prepare_format(&mut aout, &mut spatial_session, &mut spatial_pcm, true);
        assert_eq!(spatial_pcm.i_physical_channels, AOUT_CHANS_7_1);
        assert_eq!(spatial_session.supports_multichannel_content, Some(true));
    }

    #[test]
    fn test_get_port_type_prefers_hdmi() {
        let aout = AudioOutputContext::new();
        let mut session = VirtualAudioSession::default();

        assert_eq!(avas_get_port_type(&aout, &session), Ok(PortType::Default));

        session.route_outputs = vec![
            AudioSessionPortDescription::new(AV_AUDIO_SESSION_PORT_USB_AUDIO),
            AudioSessionPortDescription::new(AV_AUDIO_SESSION_PORT_HEADPHONES),
        ];
        assert_eq!(
            avas_get_port_type(&aout, &session),
            Ok(PortType::Headphones)
        );

        session.route_outputs = vec![
            AudioSessionPortDescription::new(AV_AUDIO_SESSION_PORT_HDMI),
            AudioSessionPortDescription::new(AV_AUDIO_SESSION_PORT_USB_AUDIO),
        ];
        assert_eq!(avas_get_port_type(&aout, &session), Ok(PortType::Hdmi));
    }

    #[test]
    fn test_get_route_sharing_policy_roles_and_platforms() {
        let ios16 = ApplePlatform::Ios {
            major: 16,
            minor: 0,
        };
        let ios12 = ApplePlatform::Ios {
            major: 12,
            minor: 4,
        };
        let tvos16 = ApplePlatform::Tvos {
            major: 16,
            minor: 0,
        };

        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::new(), ios16),
            RouteSharingPolicy::LongFormAudio
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("communication"), ios16),
            RouteSharingPolicy::Default
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("game"), ios16),
            RouteSharingPolicy::LongFormAudio
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("video"), ios16),
            RouteSharingPolicy::LongFormVideo
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("video"), ios12),
            RouteSharingPolicy::LongFormAudio
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("video"), tvos16),
            RouteSharingPolicy::LongFormAudio
        );
        assert_eq!(
            get_route_sharing_policy(&AudioOutputContext::with_role("unknown"), ios16),
            RouteSharingPolicy::LongFormAudio
        );
    }

    #[test]
    fn test_set_active_refcounting_and_visionos() {
        let mut aout = AudioOutputContext::with_role("video");
        let mut session = VirtualAudioSession {
            platform: ApplePlatform::Visionos { major: 1, minor: 0 },
            ..VirtualAudioSession::default()
        };
        let rc = ActiveRefCounter::new();
        assert_eq!(rc.get(), 1);

        avas_set_active_with_rc(&mut aout, &mut session, true, 0, &rc).unwrap();
        assert_eq!(rc.get(), 2);
        assert!(session.active);
        assert_eq!(session.active_calls, 1);
        assert_eq!(
            session.route_sharing_policy,
            Some(RouteSharingPolicy::LongFormVideo)
        );
        assert_eq!(
            session.intended_spatial_experience,
            Some(SpatialExperience::Fixed)
        );

        // First dec drops 2 -> 1 without calling `setActive:NO` (VLC_STATIC_RC semantics).
        avas_set_active_with_rc(&mut aout, &mut session, false, 1, &rc).unwrap();
        assert_eq!(rc.get(), 1);
        assert_eq!(session.active_calls, 1);

        // Second dec drops 1 -> 0 and calls `setActive:NO`.
        avas_set_active_with_rc(&mut aout, &mut session, false, 1, &rc).unwrap();
        assert_eq!(rc.get(), 0);
        assert!(!session.active);
        assert_eq!(session.active_calls, 2);
        assert_eq!(session.last_active_options, Some(1));
    }

    #[test]
    fn test_set_active_error_and_pre_ios11_fallback() {
        let mut aout = AudioOutputContext::new();
        let mut legacy_session = VirtualAudioSession {
            platform: ApplePlatform::Ios {
                major: 10,
                minor: 3,
            },
            ..VirtualAudioSession::default()
        };
        let rc = ActiveRefCounter::new();

        avas_set_active_with_rc(&mut aout, &mut legacy_session, true, 0, &rc).unwrap();
        assert_eq!(
            legacy_session.category.as_deref(),
            Some(AV_AUDIO_SESSION_CATEGORY_PLAYBACK)
        );
        assert_eq!(
            legacy_session.mode.as_deref(),
            Some(AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK)
        );
        assert_eq!(legacy_session.route_sharing_policy, None);
        assert_eq!(rc.get(), 2);

        legacy_session.fail_set_active = Some(SessionError::new("NSOSStatusErrorDomain", -50));
        let err = avas_set_active_with_rc(&mut aout, &mut legacy_session, true, 0, &rc).unwrap_err();
        assert!(matches!(err, VlcError::Generic(_)));
        assert_eq!(rc.get(), 2);
        assert!(aout.logs.iter().any(|l| l.level == LogLevel::Error));
    }
}
