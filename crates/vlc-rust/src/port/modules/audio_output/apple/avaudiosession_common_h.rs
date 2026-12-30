//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/avaudiosession_common.h`.
//!
//! Copyright (C) 2012 - 2024 VLC authors and VideoLAN
//! Upstream authors: Felix Paul Kühne <fkuehne at videolan dot org>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GNU General Public License v2.0 or later
//! (GPL-2.0-or-later), preserving upstream VLC provenance.

use std::fmt;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::prelude::*;

/// Upstream `AVAudioSessionCategoryPlayback`.
pub const AV_AUDIO_SESSION_CATEGORY_PLAYBACK: &str = "AVAudioSessionCategoryPlayback";
/// Upstream `AVAudioSessionModeMoviePlayback`.
pub const AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK: &str = "AVAudioSessionModeMoviePlayback";
/// Upstream `AVAudioSessionPortUSBAudio`.
pub const AV_AUDIO_SESSION_PORT_USB_AUDIO: &str = "USBAudio";
/// Upstream `AVAudioSessionPortHDMI`.
pub const AV_AUDIO_SESSION_PORT_HDMI: &str = "HDMI";
/// Upstream `AVAudioSessionPortHeadphones`.
pub const AV_AUDIO_SESSION_PORT_HEADPHONES: &str = "Headphones";

/// Upstream `NSUInteger` option flag `AVAudioSessionSetActiveOptionNotifyOthersOnDeactivation`.
pub const AVAS_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION: AvasActivationOptions = 1;

/// Left channel mask bit matching VLC `AOUT_CHAN_LEFT`.
pub const AOUT_CHAN_LEFT: u32 = 0x1;
/// Right channel mask bit matching VLC `AOUT_CHAN_RIGHT`.
pub const AOUT_CHAN_RIGHT: u32 = 0x2;
/// Center channel mask bit matching VLC `AOUT_CHAN_CENTER`.
pub const AOUT_CHAN_CENTER: u32 = 0x4;
/// LFE channel mask bit matching VLC `AOUT_CHAN_LFE`.
pub const AOUT_CHAN_LFE: u32 = 0x10;
/// Rear-left channel mask bit matching VLC `AOUT_CHAN_REARLEFT`.
pub const AOUT_CHAN_REARLEFT: u32 = 0x20;
/// Rear-right channel mask bit matching VLC `AOUT_CHAN_REARRIGHT`.
pub const AOUT_CHAN_REARRIGHT: u32 = 0x40;
/// Stereo channel mask matching VLC `AOUT_CHANS_STEREO`.
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
/// 5.1 surround channel mask matching VLC `AOUT_CHANS_5_1`.
pub const AOUT_CHANS_5_1: u32 =
    AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT | AOUT_CHAN_CENTER | AOUT_CHAN_LFE | AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;

/// Option bitmask passed to `avas_SetActive` (`NSUInteger options`).
pub type AvasActivationOptions = usize;

/// Output port classification (`enum port_type` in `avaudiosession_common.h`).
#[repr(C)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum PortType {
    /// Default built-in speaker or unrecognized output route (`PORT_TYPE_DEFAULT`).
    #[default]
    Default = 0,
    /// USB audio output (`PORT_TYPE_USB`).
    Usb = 1,
    /// HDMI output (`PORT_TYPE_HDMI`).
    Hdmi = 2,
    /// Wired or wireless headphones (`PORT_TYPE_HEADPHONES`).
    Headphones = 3,
}

/// C-compatible alias for [`PortType`].
pub type port_type = PortType;

/// C-compatible enum variant constant `PORT_TYPE_DEFAULT`.
pub const PORT_TYPE_DEFAULT: PortType = PortType::Default;
/// C-compatible enum variant constant `PORT_TYPE_USB`.
pub const PORT_TYPE_USB: PortType = PortType::Usb;
/// C-compatible enum variant constant `PORT_TYPE_HDMI`.
pub const PORT_TYPE_HDMI: PortType = PortType::Hdmi;
/// C-compatible enum variant constant `PORT_TYPE_HEADPHONES`.
pub const PORT_TYPE_HEADPHONES: PortType = PortType::Headphones;

impl PortType {
    /// Maps an `AVAudioSessionPort` identifier string to a [`PortType`].
    pub fn from_av_port_type(port_type: &str) -> Self {
        match port_type {
            AV_AUDIO_SESSION_PORT_USB_AUDIO | "AVAudioSessionPortUSBAudio" => Self::Usb,
            AV_AUDIO_SESSION_PORT_HDMI | "AVAudioSessionPortHDMI" => Self::Hdmi,
            AV_AUDIO_SESSION_PORT_HEADPHONES | "AVAudioSessionPortHeadphones" => Self::Headphones,
            _ => Self::Default,
        }
    }

    /// Returns the upstream C enumerator name.
    pub const fn as_c_name(self) -> &'static str {
        match self {
            Self::Default => "PORT_TYPE_DEFAULT",
            Self::Usb => "PORT_TYPE_USB",
            Self::Hdmi => "PORT_TYPE_HDMI",
            Self::Headphones => "PORT_TYPE_HEADPHONES",
        }
    }
}

impl fmt::Display for PortType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_c_name())
    }
}

/// Route sharing policy (`AVAudioSessionRouteSharingPolicy`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum RouteSharingPolicy {
    /// `AVAudioSessionRouteSharingPolicyDefault`
    Default,
    /// `AVAudioSessionRouteSharingPolicyLongFormAudio`
    #[default]
    LongFormAudio,
    /// `AVAudioSessionRouteSharingPolicyLongFormVideo`
    LongFormVideo,
}

/// Maps VLC's `"role"` audio output variable to an [`RouteSharingPolicy`].
///
/// Mirrors `GetRouteSharingPolicy` / `role_list` in `avaudiosession_common.m`.
pub fn route_sharing_policy_for_role(role: Option<&str>) -> RouteSharingPolicy {
    match role {
        Some("accessibility")
        | Some("animation")
        | Some("communication")
        | Some("notification")
        | Some("production")
        | Some("test") => RouteSharingPolicy::Default,
        Some("video") => RouteSharingPolicy::LongFormVideo,
        Some("game") | Some("music") | None | Some(_) => RouteSharingPolicy::LongFormAudio,
    }
}

/// Audio sample format descriptor mirroring the fields of `audio_sample_format_t`
/// inspected and mutated by `avas_PrepareFormat`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    /// Codec or linear PCM FourCC (`i_format`).
    pub format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Bitmask of physical speaker channels (`i_physical_channels`).
    pub physical_channels: u32,
    /// Derived channel count (`i_channels`).
    pub channels: u16,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VlcFourcc::from_bytes(*b"fl32"),
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Creates a new `AudioSampleFormat` and synchronizes `channels` from `physical_channels`.
    pub fn new(format: VlcFourcc, rate: u32, physical_channels: u32) -> Self {
        let mut fmt = Self {
            format,
            rate,
            physical_channels,
            channels: 0,
        };
        fmt.prepare();
        fmt
    }

    /// Mirrors `aout_BitsPerSample(i_format)`: returns `0` for non-PCM / passthrough formats.
    pub const fn bits_per_sample(&self) -> u8 {
        let bytes = self.format.to_bytes();
        match &bytes {
            b"u8  " | b"s8  " => 8,
            b"s16l" | b"s16b" | b"u16l" | b"u16b" => 16,
            b"s24l" | b"s24b" | b"u24l" | b"u24b" => 24,
            b"s32l" | b"s32b" | b"u32l" | b"u32b" | b"fl32" | b"f32l" | b"f32b" => 32,
            b"fl64" | b"f64l" | b"f64b" => 64,
            _ => 0,
        }
    }

    /// Mirrors `aout_FormatNbChannels(fmt)`.
    pub const fn nb_channels(&self) -> usize {
        if self.physical_channels != 0 {
            self.physical_channels.count_ones() as usize
        } else {
            self.channels as usize
        }
    }

    /// Mirrors `aout_FormatPrepare(fmt)` for channel count synchronization.
    pub fn prepare(&mut self) {
        if self.physical_channels != 0 {
            self.channels = self.physical_channels.count_ones() as u16;
        }
    }
}

/// Pure-Rust representation of `audio_output_t` state needed by `avaudiosession_common`.
#[derive(Debug, Default)]
pub struct AudioOutputContext {
    /// Inherited VLC `"role"` variable (e.g. `"video"`, `"music"`, `"game"`).
    pub role: Option<String>,
    /// Reference count tracking active `avas_SetActive` playback sessions.
    pub active_rc: AtomicUsize,
    /// Diagnostic warnings emitted during format preparation.
    pub warnings: Vec<String>,
    /// Diagnostic debug messages emitted during sample rate configuration.
    pub debug_logs: Vec<String>,
    /// Diagnostic errors emitted during activation/deactivation.
    pub errors: Vec<String>,
}

impl AudioOutputContext {
    /// Creates a new audio output context with an optional `"role"` setting.
    pub fn new(role: Option<&str>) -> Self {
        Self {
            role: role.map(ToOwned::to_owned),
            active_rc: AtomicUsize::new(0),
            warnings: Vec::new(),
            debug_logs: Vec::new(),
            errors: Vec::new(),
        }
    }

    /// Computes the route sharing policy for this output's configured role.
    pub fn route_sharing_policy(&self) -> RouteSharingPolicy {
        route_sharing_policy_for_role(self.role.as_deref())
    }

    /// Returns the current activation reference count.
    pub fn active_ref_count(&self) -> usize {
        self.active_rc.load(Ordering::Acquire)
    }
}

/// Abstraction over Apple's `AVAudioSession` instance used by `avaudiosession_common`.
pub trait AvAudioSessionBackend {
    /// Maximum supported output channels (`maximumOutputNumberOfChannels`).
    fn maximum_output_number_of_channels(&self) -> usize;
    /// Current active output channels (`outputNumberOfChannels`).
    fn output_number_of_channels(&self) -> usize;
    /// Requests preferred output channels (`setPreferredOutputNumberOfChannels:error:`).
    fn set_preferred_output_number_of_channels(&mut self, channels: usize) -> VlcResult<()>;
    /// Signals multichannel spatial content (`setSupportsMultichannelContent:error:`).
    fn set_supports_multichannel_content(&mut self, supports: bool) -> VlcResult<()>;
    /// Requests preferred sample rate (`setPreferredSampleRate:error:`).
    fn set_preferred_sample_rate(&mut self, sample_rate_hz: f64) -> VlcResult<()>;
    /// Returns the current route's output port type strings (`[[currentRoute outputs] portType]`).
    fn current_route_output_port_types(&self) -> &[String];
    /// Configures category, mode, route sharing policy, and options.
    fn set_category_mode_policy(
        &mut self,
        category: &str,
        mode: &str,
        policy: RouteSharingPolicy,
        options: AvasActivationOptions,
    ) -> VlcResult<()>;
    /// Activates or deactivates the audio session (`setActive:withOptions:error:`).
    fn set_active(&mut self, active: bool, options: AvasActivationOptions) -> VlcResult<()>;
}

/// Deterministic in-memory `AVAudioSession` model for pure-Rust orchestration and testing.
#[derive(Debug, Clone)]
pub struct AvAudioSessionState {
    pub max_output_channels: usize,
    pub current_output_channels: usize,
    pub preferred_output_channels: Option<usize>,
    pub supports_multichannel_content: bool,
    pub preferred_sample_rate_hz: Option<f64>,
    pub output_port_types: Vec<String>,
    pub category: String,
    pub mode: String,
    pub route_sharing_policy: RouteSharingPolicy,
    pub active: bool,
    pub last_activation_options: AvasActivationOptions,
    pub fail_preferred_channels: bool,
    pub fail_preferred_sample_rate: bool,
    pub fail_set_active: bool,
}

impl Default for AvAudioSessionState {
    fn default() -> Self {
        Self {
            max_output_channels: 2,
            current_output_channels: 2,
            preferred_output_channels: None,
            supports_multichannel_content: false,
            preferred_sample_rate_hz: None,
            output_port_types: Vec::new(),
            category: String::new(),
            mode: String::new(),
            route_sharing_policy: RouteSharingPolicy::LongFormAudio,
            active: false,
            last_activation_options: 0,
            fail_preferred_channels: false,
            fail_preferred_sample_rate: false,
            fail_set_active: false,
        }
    }
}

impl AvAudioSessionBackend for AvAudioSessionState {
    fn maximum_output_number_of_channels(&self) -> usize {
        self.max_output_channels
    }

    fn output_number_of_channels(&self) -> usize {
        self.current_output_channels
    }

    fn set_preferred_output_number_of_channels(&mut self, channels: usize) -> VlcResult<()> {
        if self.fail_preferred_channels || channels == 0 || channels > self.max_output_channels {
            return Err(VlcError::Unsupported(format!(
                "cannot set preferred output channels to {channels} (max {})",
                self.max_output_channels
            )));
        }
        self.preferred_output_channels = Some(channels);
        self.current_output_channels = channels;
        Ok(())
    }

    fn set_supports_multichannel_content(&mut self, supports: bool) -> VlcResult<()> {
        self.supports_multichannel_content = supports;
        Ok(())
    }

    fn set_preferred_sample_rate(&mut self, sample_rate_hz: f64) -> VlcResult<()> {
        if self.fail_preferred_sample_rate || sample_rate_hz <= 0.0 {
            return Err(VlcError::Unsupported(format!(
                "cannot set preferred sample rate to {sample_rate_hz}"
            )));
        }
        self.preferred_sample_rate_hz = Some(sample_rate_hz);
        Ok(())
    }

    fn current_route_output_port_types(&self) -> &[String] {
        &self.output_port_types
    }

    fn set_category_mode_policy(
        &mut self,
        category: &str,
        mode: &str,
        policy: RouteSharingPolicy,
        options: AvasActivationOptions,
    ) -> VlcResult<()> {
        self.category = category.to_owned();
        self.mode = mode.to_owned();
        self.route_sharing_policy = policy;
        self.last_activation_options = options;
        Ok(())
    }

    fn set_active(&mut self, active: bool, options: AvasActivationOptions) -> VlcResult<()> {
        if self.fail_set_active {
            return Err(VlcError::Generic("AVAudioSession setActive failed".to_owned()));
        }
        self.active = active;
        self.last_activation_options = options;
        Ok(())
    }
}

/// Prepares the audio output session format and negotiates output channels and sample rate.
///
/// Mirrors `void avas_PrepareFormat(audio_output_t *p_aout, AVAudioSession *instance,
/// audio_sample_format_t *fmt, bool spatial_audio)`.
pub fn avas_PrepareFormat(
    p_aout: &mut AudioOutputContext,
    instance: &mut dyn AvAudioSessionBackend,
    fmt: &mut AudioSampleFormat,
    spatial_audio: bool,
) {
    if fmt.bits_per_sample() == 0 {
        return;
    }

    let max_channel_count = instance.maximum_output_number_of_channels();
    let mut channel_count = fmt.nb_channels();

    if channel_count > max_channel_count {
        if !spatial_audio {
            p_aout.warnings.push(format!(
                "Requested channel count {channel_count} not fully supported, downmixing to {max_channel_count}"
            ));
        }
        channel_count = max_channel_count;
    }

    if let Err(err) = instance.set_preferred_output_number_of_channels(channel_count) {
        p_aout
            .warnings
            .push(format!("setPreferredOutputNumberOfChannels failed ({err})"));
        channel_count = 2;
    } else if instance.output_number_of_channels() != channel_count {
        p_aout.warnings.push(format!(
            "setPreferredOutputNumberOfChannels mismatch: requested {channel_count}, got {}",
            instance.output_number_of_channels()
        ));
        channel_count = 2;
    }

    if spatial_audio {
        let _ = instance.set_supports_multichannel_content(fmt.nb_channels() > 2);
    } else if channel_count == 2 && fmt.nb_channels() > 2 {
        fmt.physical_channels = AOUT_CHANS_STEREO;
        fmt.prepare();
    }

    if let Err(err) = instance.set_preferred_sample_rate(f64::from(fmt.rate)) {
        p_aout
            .debug_logs
            .push(format!("setPreferredSampleRate failed ({err})"));
    }
}

/// Determines the active [`PortType`] from the `AVAudioSession` current route outputs.
///
/// Mirrors `int avas_GetPortType(audio_output_t *p_aout, AVAudioSession *instance,
/// enum port_type *pport_type)`, giving priority to `PORT_TYPE_HDMI`.
pub fn avas_GetPortType(
    _p_aout: &mut AudioOutputContext,
    instance: &dyn AvAudioSessionBackend,
) -> VlcResult<PortType> {
    let mut selected = PortType::Default;
    for port in instance.current_route_output_port_types() {
        let port_kind = PortType::from_av_port_type(port);
        selected = port_kind;
        if port_kind == PortType::Hdmi {
            break;
        }
    }
    Ok(selected)
}

/// Activates or deactivates the `AVAudioSession` using reference-counted state transitions.
///
/// Mirrors `int avas_SetActive(audio_output_t *p_aout, AVAudioSession *instance,
/// bool active, NSUInteger options)`.
pub fn avas_SetActive(
    p_aout: &mut AudioOutputContext,
    instance: &mut dyn AvAudioSessionBackend,
    active: bool,
    options: AvasActivationOptions,
) -> VlcResult<()> {
    if active {
        let policy = p_aout.route_sharing_policy();
        if let Err(err) = instance.set_category_mode_policy(
            AV_AUDIO_SESSION_CATEGORY_PLAYBACK,
            AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK,
            policy,
            0,
        ) {
            p_aout
                .errors
                .push(format!("AVAudioSession playback change failed: {err}"));
            return Err(err);
        }
        if let Err(err) = instance.set_active(true, options) {
            p_aout
                .errors
                .push(format!("AVAudioSession playback change failed: {err}"));
            return Err(err);
        }
        p_aout.active_rc.fetch_add(1, Ordering::AcqRel);
        Ok(())
    } else {
        let prev = p_aout
            .active_rc
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |rc| rc.checked_sub(1));
        match prev {
            Ok(1) => {
                if let Err(err) = instance.set_active(false, options) {
                    p_aout
                        .errors
                        .push(format!("AVAudioSession playback change failed: {err}"));
                    return Err(err);
                }
                Ok(())
            }
            Ok(_) | Err(_) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn port_type_constants_and_hdmi_priority() {
        assert_eq!(PORT_TYPE_DEFAULT as u32, 0);
        assert_eq!(PORT_TYPE_USB as u32, 1);
        assert_eq!(PORT_TYPE_HDMI as u32, 2);
        assert_eq!(PORT_TYPE_HEADPHONES as u32, 3);
        assert_eq!(PORT_TYPE_HDMI.to_string(), "PORT_TYPE_HDMI");

        let mut ctx = AudioOutputContext::new(None);
        let mut session = AvAudioSessionState::default();
        assert_eq!(avas_GetPortType(&mut ctx, &session).unwrap(), PortType::Default);

        session.output_port_types = vec![
            AV_AUDIO_SESSION_PORT_USB_AUDIO.to_owned(),
            AV_AUDIO_SESSION_PORT_HDMI.to_owned(),
            AV_AUDIO_SESSION_PORT_HEADPHONES.to_owned(),
        ];
        assert_eq!(avas_GetPortType(&mut ctx, &session).unwrap(), PortType::Hdmi);

        session.output_port_types = vec![AV_AUDIO_SESSION_PORT_HEADPHONES.to_owned()];
        assert_eq!(avas_GetPortType(&mut ctx, &session).unwrap(), PortType::Headphones);
    }

    #[test]
    fn prepare_format_skips_passthrough_and_downmixes_when_stereo_only() {
        let mut ctx = AudioOutputContext::new(None);
        let mut session = AvAudioSessionState {
            max_output_channels: 2,
            current_output_channels: 2,
            ..Default::default()
        };

        // Passthrough (e.g. A/52) must not alter session or channels.
        let mut ac3 = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"a52 "), 48_000, AOUT_CHANS_5_1);
        avas_PrepareFormat(&mut ctx, &mut session, &mut ac3, false);
        assert_eq!(ac3.nb_channels(), 6);
        assert_eq!(session.preferred_output_channels, None);

        // Linear PCM 5.1 with max 2 channels and no spatial audio downmixes to stereo.
        let mut pcm = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_5_1);
        avas_PrepareFormat(&mut ctx, &mut session, &mut pcm, false);
        assert_eq!(pcm.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(pcm.channels, 2);
        assert_eq!(session.preferred_output_channels, Some(2));
        assert_eq!(session.preferred_sample_rate_hz, Some(48_000.0));
        assert!(!ctx.warnings.is_empty());
    }

    #[test]
    fn prepare_format_spatial_audio_preserves_multichannel_hint() {
        let mut ctx = AudioOutputContext::new(Some("video"));
        let mut session = AvAudioSessionState {
            max_output_channels: 6,
            current_output_channels: 6,
            ..Default::default()
        };
        let mut pcm = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, AOUT_CHANS_5_1);

        avas_PrepareFormat(&mut ctx, &mut session, &mut pcm, true);
        assert_eq!(pcm.nb_channels(), 6);
        assert!(session.supports_multichannel_content);
        assert_eq!(session.preferred_output_channels, Some(6));
        assert!(ctx.warnings.is_empty());
    }

    #[test]
    fn set_active_refcounting_and_role_policy() {
        let mut ctx = AudioOutputContext::new(Some("video"));
        let mut session = AvAudioSessionState::default();

        avas_SetActive(&mut ctx, &mut session, true, 0).unwrap();
        assert!(session.active);
        assert_eq!(session.category, AV_AUDIO_SESSION_CATEGORY_PLAYBACK);
        assert_eq!(session.mode, AV_AUDIO_SESSION_MODE_MOVIE_PLAYBACK);
        assert_eq!(session.route_sharing_policy, RouteSharingPolicy::LongFormVideo);
        assert_eq!(ctx.active_ref_count(), 1);

        // Second activation keeps session active with rc = 2.
        avas_SetActive(&mut ctx, &mut session, true, 0).unwrap();
        assert_eq!(ctx.active_ref_count(), 2);

        // First deactivation decrements rc to 1 without deactivating session.
        avas_SetActive(
            &mut ctx,
            &mut session,
            false,
            AVAS_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION,
        )
        .unwrap();
        assert!(session.active);
        assert_eq!(ctx.active_ref_count(), 1);

        // Final deactivation transitions rc 1 -> 0 and deactivates session.
        avas_SetActive(
            &mut ctx,
            &mut session,
            false,
            AVAS_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION,
        )
        .unwrap();
        assert!(!session.active);
        assert_eq!(ctx.active_ref_count(), 0);
        assert_eq!(
            session.last_activation_options,
            AVAS_ACTIVE_OPTION_NOTIFY_OTHERS_ON_DEACTIVATION
        );
    }
}
