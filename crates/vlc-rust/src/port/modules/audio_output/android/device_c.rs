//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/device.c`
//! (Android AudioTrack / AAudio audio output device handler).
//!
//! Upstream provenance:
//! - File: `modules/audio_output/android/device.c`
//! - Copyright © 2012-2022 VLC authors and VideoLAN, VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later).

use crate::prelude::*;

/// Maximum number of channels supported by Android audio output devices
/// (`ANDROID_AUDIO_DEVICE_MAX_CHANNELS` from `android/device.h`).
pub const ANDROID_AUDIO_DEVICE_MAX_CHANNELS: u8 = 8;

/// Android AudioTrack/AAudio device operating mode
/// (`enum android_audio_device_type` from `android/device.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(u8)]
pub enum AndroidAudioDeviceType {
    /// Up to 2 channels (compatibility mode, `ANDROID_AUDIO_DEVICE_STEREO`).
    #[default]
    Stereo = 0,
    /// Up to 8 channels (`ANDROID_AUDIO_DEVICE_PCM`).
    Pcm = 1,
    /// Up to 8 channels, passthrough if available (`ANDROID_AUDIO_DEVICE_ENCODED`).
    Encoded = 2,
}

/// Default Android audio device type (`ANDROID_AUDIO_DEVICE_DEFAULT`).
///
/// Upstream rationale: Configuring AudioTrack with SPDIF or >2 channels without
/// HDMI out can crash during init or resampling in rare cases, so stereo is
/// used by default.
pub const ANDROID_AUDIO_DEVICE_DEFAULT: AndroidAudioDeviceType = AndroidAudioDeviceType::Stereo;

/// Descriptor entry in `adevs[]`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AndroidAudioDeviceDesc {
    pub id: &'static str,
    pub name: &'static str,
    pub adev: AndroidAudioDeviceType,
}

/// Available Android audio output device profiles (`adevs[]` in `device.c`).
pub const ANDROID_AUDIO_DEVICES: &[AndroidAudioDeviceDesc] = &[
    AndroidAudioDeviceDesc {
        id: "stereo",
        name: "Up to 2 channels (compat mode).",
        adev: AndroidAudioDeviceType::Stereo,
    },
    AndroidAudioDeviceDesc {
        id: "pcm",
        name: "Up to 8 channels.",
        adev: AndroidAudioDeviceType::Pcm,
    },
    AndroidAudioDeviceDesc {
        id: "encoded",
        name: "Up to 8 channels, passthrough if available.",
        adev: AndroidAudioDeviceType::Encoded,
    },
];

/// Module metadata constants matching `vlc_module_begin () ... vlc_module_end ()`.
pub const MODULE_SHORTNAME: &str = "Android Audio";
pub const MODULE_DESCRIPTION: &str = "Android automatic audio output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_PRIORITY: i32 = 200;
pub const AUDIOTRACK_SESSION_ID_OPTION: &str = "audiotrack-session-id";
pub const AUDIOTRACK_SESSION_ID_TEXT: &str =
    " Id of audio session the AudioTrack must be attached to";

/// Submodule descriptor matching `add_aout(...)`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AndroidAoutSubmoduleDesc {
    pub shortcut: &'static str,
    pub name: &'static str,
    pub description: &'static str,
}

/// Submodules registered by `android/device.c`.
pub const ANDROID_AOUT_SUBMODULES: &[AndroidAoutSubmoduleDesc] = &[
    AndroidAoutSubmoduleDesc {
        shortcut: "audiotrack",
        name: "AudioTrack",
        description: "Android AudioTrack audio output",
    },
    AndroidAoutSubmoduleDesc {
        shortcut: "aaudio",
        name: "AAudio",
        description: "Android AAudio output",
    },
];

/// Codec FourCCs checked for passthrough support in `DeviceSelect`.
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");

/// Passthrough FourCC list logged during `DeviceSelect` for `Encoded` mode.
pub const ENCODED_PASSTHROUGH_FOURCCS: [VlcFourcc; 5] = [
    VLC_CODEC_DTS,
    VLC_CODEC_DTSHD,
    VLC_CODEC_A52,
    VLC_CODEC_EAC3,
    VLC_CODEC_TRUEHD,
];

/// Audio output allow/deny decision (`enum AudioOutput`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum AudioOutput {
    OpenSlEs,
    All,
}

/// Rule mapping an Android system property substring to an `AudioOutput` policy.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioOutputSocRule {
    pub property: &'static str,
    pub property_value: &'static str,
    pub audio_output: AudioOutput,
}

/// Allow/deny table (`audio_output_by_soc[]` in `device.c`).
///
/// On Fire OS (`Amazon`), `getPlaybackHeadPosition` returns an invalid position,
/// so AudioTrack is not usable and OpenSLES must be selected instead.
pub const AUDIO_OUTPUT_BY_SOC: &[AudioOutputSocRule] = &[
    AudioOutputSocRule {
        property: "ro.product.brand",
        property_value: "Amazon",
        audio_output: AudioOutput::OpenSlEs,
    },
    AudioOutputSocRule {
        property: "ro.product.manufacturer",
        property_value: "Amazon",
        audio_output: AudioOutput::OpenSlEs,
    },
];

/// Android device environment descriptor used by `get_audio_output_from_device`.
pub trait AndroidSystemProperties {
    /// Returns the Android device API level (`android_get_device_api_level()`).
    fn api_level(&self) -> u32;

    /// Queries a system property by key (`__system_property_get`).
    fn get_property(&self, key: &str) -> Option<String>;
}

/// Simple in-memory implementation of [`AndroidSystemProperties`].
#[derive(Debug, Clone, Default)]
pub struct StaticAndroidEnvironment {
    pub api_level: u32,
    pub properties: Vec<(String, String)>,
}

impl StaticAndroidEnvironment {
    pub fn new(api_level: u32) -> Self {
        Self {
            api_level,
            properties: Vec::new(),
        }
    }

    pub fn with_property(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.properties.push((key.into(), value.into()));
        self
    }
}

impl AndroidSystemProperties for StaticAndroidEnvironment {
    fn api_level(&self) -> u32 {
        self.api_level
    }

    fn get_property(&self, key: &str) -> Option<String> {
        self.properties
            .iter()
            .rev()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    }
}

/// Determines whether this Android device allows AudioTrack/AAudio (`All`) or
/// must fall back to OpenSLES (`OpenSlEs`), porting `get_audio_output_from_device()`.
pub fn get_audio_output_from_device(env: &dyn AndroidSystemProperties) -> AudioOutput {
    if env.api_level() >= 28 {
        return AudioOutput::All;
    }

    for rule in AUDIO_OUTPUT_BY_SOC {
        if let Some(value) = env.get_property(rule.property) {
            if !value.is_empty() && value.contains(rule.property_value) {
                return rule.audio_output;
            }
        }
    }

    AudioOutput::All
}

/// Android `AudioFormat.ENCODING_*` bit indices discovered via JNI
/// (`vlc_android_AudioFormat_InitJNI` / `vlc_android_AudioFormat_HasEncoding`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioFormatCapabilities {
    pub jni_initialized: bool,
    pub encoding_ac3: Option<u32>,
    pub encoding_e_ac3: Option<u32>,
    pub encoding_dts: Option<u32>,
    pub encoding_dts_hd: Option<u32>,
    pub encoding_dolby_truehd: Option<u32>,
}

impl Default for AudioFormatCapabilities {
    /// Standard Android `android.media.AudioFormat` encoding constants.
    fn default() -> Self {
        Self {
            jni_initialized: true,
            encoding_ac3: Some(5),
            encoding_e_ac3: Some(6),
            encoding_dts: Some(7),
            encoding_dts_hd: Some(8),
            encoding_dolby_truehd: Some(14),
        }
    }
}

impl AudioFormatCapabilities {
    /// Uninitialized JNI state (causes `Open` to fail with `VlcError::Generic`).
    pub const fn uninitialized() -> Self {
        Self {
            jni_initialized: false,
            encoding_ac3: None,
            encoding_e_ac3: None,
            encoding_dts: None,
            encoding_dts_hd: None,
            encoding_dolby_truehd: None,
        }
    }

    /// Ports `vlc_android_AudioFormat_HasEncoding(encoding_flags, i_format)`.
    ///
    /// Note: When `encoding_flags == 0`, any encoded codec whose `AudioFormat`
    /// field exists on the device is permitted; otherwise the corresponding bit
    /// `(1 << encoding_const)` must be set in `encoding_flags`. Non-passthrough
    /// (PCM) formats always return `true`.
    pub fn has_encoding(&self, encoding_flags: i64, format: VlcFourcc) -> bool {
        let encoding = if format == VLC_CODEC_DTSHD {
            self.encoding_dts_hd
        } else if format == VLC_CODEC_DTS {
            self.encoding_dts
        } else if format == VLC_CODEC_A52 {
            self.encoding_ac3
        } else if format == VLC_CODEC_EAC3 {
            self.encoding_e_ac3
        } else if format == VLC_CODEC_TRUEHD || format == VLC_CODEC_MLP {
            self.encoding_dolby_truehd
        } else {
            return true;
        };

        let Some(bit) = encoding else {
            return false;
        };
        if encoding_flags == 0 {
            return true;
        }
        if bit >= 63 {
            return false;
        }
        (encoding_flags & (1_i64 << bit)) != 0
    }
}

/// Audio sample format passed into `Start` (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_channels: u8,
    pub i_physical_channels: u32,
    pub i_bitspersample: u8,
    pub i_frame_length: u32,
    pub i_bytes_per_frame: u32,
}

impl AudioSampleFormat {
    pub fn new(format: VlcFourcc, rate: u32, channels: u8) -> Self {
        Self {
            i_format: format,
            i_rate: rate,
            i_channels: channels,
            i_physical_channels: 0,
            i_bitspersample: 0,
            i_frame_length: 0,
            i_bytes_per_frame: 0,
        }
    }
}

/// Trait representing a concrete `"aout android stream"` implementation
/// (`aout_stream_t` in `android/device.h`).
pub trait AoutStream {
    fn stop(&mut self);
    fn play(&mut self, block: VlcFrame, date: VlcTick);
    fn pause(&mut self, paused: bool, date: VlcTick);
    fn flush(&mut self);

    /// Returns `true` if this stream provides `drain`.
    fn supports_drain(&self) -> bool {
        false
    }

    fn drain(&mut self) {}

    /// Applies volume if supported; returns `true` if supported.
    fn volume_set(&mut self, _volume: f32) -> bool {
        false
    }

    /// Applies mute if supported; returns `true` if supported.
    fn mute_set(&mut self, _mute: bool) -> bool {
        false
    }
}

/// Trait representing an `"aout android stream"` module probe (`aout_stream_start`).
pub trait AoutStreamModule {
    /// Module name / shortcut (e.g., `"aaudio"`, `"audiotrack"`).
    fn name(&self) -> &str;

    /// Attempts to start a stream for `fmt` and `adev`.
    fn start(
        &self,
        fmt: &mut AudioSampleFormat,
        adev: AndroidAudioDeviceType,
    ) -> VlcResult<Box<dyn AoutStream>>;
}

/// Host callbacks invoked by `android/device.c` (`aout_*Report`, `aout_RestartRequest`, `msg_Dbg`).
pub trait AoutHost {
    fn volume_report(&mut self, _volume: f32) {}
    fn mute_report(&mut self, _mute: bool) {}
    fn restart_request(&mut self, _restart_dec: bool) {}
    fn device_report(&mut self, _id: Option<&str>) {}
    fn hotplug_report(&mut self, _id: &str, _name: &str) {}
    fn log_debug(&mut self, _msg: &str) {}
}

/// Recorded host event for inspection and unit testing.
#[derive(Debug, Clone, PartialEq)]
pub enum AoutHostEvent {
    VolumeReport(f32),
    MuteReport(bool),
    RestartRequest(bool),
    DeviceReport(Option<String>),
    HotplugReport { id: String, name: String },
    DebugLog(String),
}

/// Default [`AoutHost`] implementation that records every callback in order.
#[derive(Debug, Default, Clone)]
pub struct RecordingAoutHost {
    pub events: Vec<AoutHostEvent>,
}

impl AoutHost for RecordingAoutHost {
    fn volume_report(&mut self, volume: f32) {
        self.events.push(AoutHostEvent::VolumeReport(volume));
    }

    fn mute_report(&mut self, mute: bool) {
        self.events.push(AoutHostEvent::MuteReport(mute));
    }

    fn restart_request(&mut self, restart_dec: bool) {
        self.events.push(AoutHostEvent::RestartRequest(restart_dec));
    }

    fn device_report(&mut self, id: Option<&str>) {
        self.events
            .push(AoutHostEvent::DeviceReport(id.map(str::to_owned)));
    }

    fn hotplug_report(&mut self, id: &str, name: &str) {
        self.events.push(AoutHostEvent::HotplugReport {
            id: id.to_owned(),
            name: name.to_owned(),
        });
    }

    fn log_debug(&mut self, msg: &str) {
        self.events.push(AoutHostEvent::DebugLog(msg.to_owned()));
    }
}

/// Configuration options read during `Open` / `Start`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AndroidAudioConfig {
    /// Inherited `"aout"` module list (e.g. `Some("aaudio,audiotrack")`).
    pub aout_modlist: Option<String>,
    /// Inherited `"spdif"` boolean option.
    pub spdif: bool,
    /// Private `"audiotrack-session-id"` integer option.
    pub audiotrack_session_id: i64,
}

/// Internal state mirroring `struct sys` in `android/device.c`.
pub struct AndroidAudioSys {
    stream: Option<Box<dyn AoutStream>>,
    adev: AndroidAudioDeviceType,
    encoding_flags: i64,
    mute: bool,
    volume: f32,
    drain_enabled: bool,
}

impl AndroidAudioSys {
    /// Returns the currently selected device type.
    pub fn adev(&self) -> AndroidAudioDeviceType {
        self.adev
    }

    /// Returns the active passthrough encoding bitmask (`0` means all known).
    pub fn encoding_flags(&self) -> i64 {
        self.encoding_flags
    }

    /// Returns the cached volume (`1.0` initially).
    pub fn volume(&self) -> f32 {
        self.volume
    }

    /// Returns the cached mute state (`false` initially).
    pub fn mute(&self) -> bool {
        self.mute
    }

    /// Returns whether an active `aout_stream_t` is currently open.
    pub fn has_stream(&self) -> bool {
        self.stream.is_some()
    }

    /// Returns whether `aout->drain` is currently wired up (`s->drain != NULL`).
    pub fn can_drain(&self) -> bool {
        self.drain_enabled && self.stream.is_some()
    }
}

/// Complete pure-Rust state machine for `modules/audio_output/android/device.c`.
pub struct AndroidAudioDevice<H: AoutHost> {
    pub sys: AndroidAudioSys,
    pub audio_format: AudioFormatCapabilities,
    pub config: AndroidAudioConfig,
    pub host: H,
}

impl<H: AoutHost> AndroidAudioDevice<H> {
    /// Ports `Open(vlc_object_t *obj)`.
    pub fn open(
        env: &dyn AndroidSystemProperties,
        audio_format: AudioFormatCapabilities,
        config: AndroidAudioConfig,
        mut host: H,
    ) -> VlcResult<Self> {
        if !audio_format.jni_initialized {
            return Err(VlcError::Generic(
                "vlc_android_AudioFormat_InitJNI failed".to_owned(),
            ));
        }

        if get_audio_output_from_device(env) == AudioOutput::OpenSlEs {
            return Err(VlcError::Generic(
                "OpenSLES should be used on this device".to_owned(),
            ));
        }

        let sys = AndroidAudioSys {
            stream: None,
            adev: ANDROID_AUDIO_DEVICE_DEFAULT,
            encoding_flags: 0,
            mute: false,
            volume: 1.0,
            drain_enabled: false,
        };

        for dev in ANDROID_AUDIO_DEVICES {
            host.hotplug_report(dev.id, dev.name);
        }

        let mut device = Self {
            sys,
            audio_format,
            config,
            host,
        };

        if device.config.spdif {
            device.device_select(Some("encoded"))?;
        }

        Ok(device)
    }

    /// Ports `Start(audio_output_t *aout, audio_sample_format_t *restrict fmt)`.
    pub fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        modules: &[&dyn AoutStreamModule],
    ) -> VlcResult<()> {
        if !self
            .audio_format
            .has_encoding(self.sys.encoding_flags, fmt.i_format)
        {
            return Err(VlcError::Unsupported(format!(
                "unsupported encoding for format {}",
                fmt.i_format
            )));
        }

        let matched = match_modules(modules, self.config.aout_modlist.as_deref());
        let mut last_err: Option<VlcError> = None;

        for module in matched {
            match module.start(fmt, self.sys.adev) {
                Ok(mut stream) => {
                    self.sys.drain_enabled = stream.supports_drain();
                    let _ = stream.volume_set(self.sys.volume);
                    if self.sys.mute {
                        let _ = stream.mute_set(true);
                    }
                    self.sys.stream = Some(stream);
                    return Ok(());
                }
                Err(err) => {
                    last_err = Some(err);
                }
            }
        }

        Err(last_err.unwrap_or_else(|| {
            VlcError::Generic("no matching aout android stream module succeeded".to_owned())
        }))
    }

    /// Ports `Stop(audio_output_t *aout)`.
    pub fn stop(&mut self) -> VlcResult<()> {
        let mut stream = self
            .sys
            .stream
            .take()
            .ok_or_else(|| VlcError::Generic("no active android audio stream".to_owned()))?;
        stream.stop();
        self.sys.drain_enabled = false;
        Ok(())
    }

    /// Ports `Play(audio_output_t *aout, block_t *block, vlc_tick_t date)`.
    pub fn play(&mut self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        let stream = self
            .sys
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active android audio stream".to_owned()))?;
        stream.play(block, date);
        Ok(())
    }

    /// Ports `Pause(audio_output_t *aout, bool paused, vlc_tick_t date)`.
    pub fn pause(&mut self, paused: bool, date: VlcTick) -> VlcResult<()> {
        let stream = self
            .sys
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active android audio stream".to_owned()))?;
        stream.pause(paused, date);
        Ok(())
    }

    /// Ports `Flush(audio_output_t *aout)`.
    pub fn flush(&mut self) -> VlcResult<()> {
        let stream = self
            .sys
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active android audio stream".to_owned()))?;
        stream.flush();
        Ok(())
    }

    /// Ports `Drain(audio_output_t *aout)`.
    pub fn drain(&mut self) -> VlcResult<()> {
        if !self.sys.drain_enabled {
            return Err(VlcError::Unsupported(
                "active stream does not support drain".to_owned(),
            ));
        }
        let stream = self
            .sys
            .stream
            .as_mut()
            .ok_or_else(|| VlcError::Generic("no active android audio stream".to_owned()))?;
        stream.drain();
        Ok(())
    }

    /// Ports `VolumeSet(audio_output_t *aout, float vol)`.
    pub fn volume_set(&mut self, vol: f32) -> VlcResult<()> {
        self.sys.volume = vol;
        if let Some(stream) = self.sys.stream.as_mut() {
            let _ = stream.volume_set(vol);
        }
        self.host.volume_report(vol);
        Ok(())
    }

    /// Ports `MuteSet(audio_output_t *aout, bool mute)`.
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        self.sys.mute = mute;
        if let Some(stream) = self.sys.stream.as_mut() {
            let _ = stream.mute_set(mute);
        }
        self.host.mute_report(mute);
        Ok(())
    }

    /// Ports `DeviceSelect(audio_output_t *aout, const char *id)`.
    pub fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
        let mut adev = ANDROID_AUDIO_DEVICE_DEFAULT;

        if let Some(id_str) = id {
            for entry in ANDROID_AUDIO_DEVICES {
                if id_str.starts_with(entry.id) {
                    adev = entry.adev;
                    break;
                }
            }
        }

        let mut encoding_flags: i64 = 0;
        if adev == AndroidAudioDeviceType::Encoded {
            if let Some(suffix) = id.and_then(|s| s.strip_prefix("encoded:")) {
                encoding_flags = parse_c_atoll(suffix);
            }
        }

        if adev != self.sys.adev || encoding_flags != self.sys.encoding_flags {
            self.sys.adev = adev;
            self.sys.encoding_flags = encoding_flags;
            self.host.restart_request(true);
            let id_display = id.unwrap_or("(null)");
            self.host
                .log_debug(&format!("selected device: {id_display}"));

            if adev == AndroidAudioDeviceType::Encoded {
                for fourcc in ENCODED_PASSTHROUGH_FOURCCS {
                    if self
                        .audio_format
                        .has_encoding(self.sys.encoding_flags, fourcc)
                    {
                        self.host.log_debug(&format!(
                            "device has {fourcc} passthrough support"
                        ));
                    }
                }
            }
        }

        self.host.device_report(id);
        Ok(())
    }
}

/// Parses a base-10 integer prefix matching C `atoll()` semantics without
/// panicking on empty strings, trailing non-digits, or overflow.
fn parse_c_atoll(input: &str) -> i64 {
    let s = input.trim_start();
    let (negative, rest) = if let Some(r) = s.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = s.strip_prefix('+') {
        (false, r)
    } else {
        (false, s)
    };

    let mut acc: i64 = 0;
    for byte in rest.bytes() {
        if !byte.is_ascii_digit() {
            break;
        }
        let digit = i64::from(byte - b'0');
        acc = if negative {
            acc.saturating_mul(10).saturating_sub(digit)
        } else {
            acc.saturating_mul(10).saturating_add(digit)
        };
    }
    acc
}

/// Matches available stream modules against a VLC `"aout"` module list string,
/// mirroring `vlc_module_match("aout android stream", modlist, false, ...)`.
fn match_modules<'a>(
    modules: &[&'a dyn AoutStreamModule],
    modlist: Option<&str>,
) -> Vec<&'a dyn AoutStreamModule> {
    let Some(raw) = modlist.map(str::trim).filter(|s| !s.is_empty()) else {
        return modules.to_vec();
    };

    let mut out = Vec::new();
    for token in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        if token.eq_ignore_ascii_case("none") {
            break;
        }
        if token.eq_ignore_ascii_case("any") {
            for &m in modules {
                if !out.iter().any(|existing: &&dyn AoutStreamModule| existing.name() == m.name()) {
                    out.push(m);
                }
            }
            continue;
        }
        for &m in modules {
            if m.name().eq_ignore_ascii_case(token)
                && !out.iter().any(|existing: &&dyn AoutStreamModule| existing.name() == m.name())
            {
                out.push(m);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockStreamState {
        stopped: bool,
        played: Vec<(Vec<u8>, VlcTick)>,
        paused: Vec<(bool, VlcTick)>,
        flushed: usize,
        drained: usize,
        volumes: Vec<f32>,
        mutes: Vec<bool>,
    }

    struct MockStream {
        state: Rc<RefCell<MockStreamState>>,
        has_drain: bool,
        has_volume: bool,
        has_mute: bool,
    }

    impl AoutStream for MockStream {
        fn stop(&mut self) {
            self.state.borrow_mut().stopped = true;
        }

        fn play(&mut self, block: VlcFrame, date: VlcTick) {
            self.state.borrow_mut().played.push((block.data, date));
        }

        fn pause(&mut self, paused: bool, date: VlcTick) {
            self.state.borrow_mut().paused.push((paused, date));
        }

        fn flush(&mut self) {
            self.state.borrow_mut().flushed += 1;
        }

        fn supports_drain(&self) -> bool {
            self.has_drain
        }

        fn drain(&mut self) {
            self.state.borrow_mut().drained += 1;
        }

        fn volume_set(&mut self, volume: f32) -> bool {
            if self.has_volume {
                self.state.borrow_mut().volumes.push(volume);
                true
            } else {
                false
            }
        }

        fn mute_set(&mut self, mute: bool) -> bool {
            if self.has_mute {
                self.state.borrow_mut().mutes.push(mute);
                true
            } else {
                false
            }
        }
    }

    struct MockModule {
        name: &'static str,
        should_fail: bool,
        has_drain: bool,
        state: Rc<RefCell<MockStreamState>>,
    }

    impl AoutStreamModule for MockModule {
        fn name(&self) -> &str {
            self.name
        }

        fn start(
            &self,
            _fmt: &mut AudioSampleFormat,
            _adev: AndroidAudioDeviceType,
        ) -> VlcResult<Box<dyn AoutStream>> {
            if self.should_fail {
                return Err(VlcError::Generic(format!("{} failed", self.name)));
            }
            Ok(Box::new(MockStream {
                state: Rc::clone(&self.state),
                has_drain: self.has_drain,
                has_volume: true,
                has_mute: true,
            }))
        }
    }

    #[test]
    fn test_allow_deny_fire_os_below_api_28() {
        let fire_os_25 = StaticAndroidEnvironment::new(25)
            .with_property("ro.product.brand", "Amazon")
            .with_property("ro.product.manufacturer", "Amazon");
        assert_eq!(get_audio_output_from_device(&fire_os_25), AudioOutput::OpenSlEs);

        let fire_os_28 = StaticAndroidEnvironment::new(28)
            .with_property("ro.product.brand", "Amazon");
        assert_eq!(get_audio_output_from_device(&fire_os_28), AudioOutput::All);

        let pixel_26 = StaticAndroidEnvironment::new(26)
            .with_property("ro.product.brand", "google")
            .with_property("ro.product.manufacturer", "Google");
        assert_eq!(get_audio_output_from_device(&pixel_26), AudioOutput::All);

        assert!(AndroidAudioDevice::open(
            &fire_os_25,
            AudioFormatCapabilities::default(),
            AndroidAudioConfig::default(),
            RecordingAoutHost::default(),
        )
        .is_err());
    }

    #[test]
    fn test_open_spdif_and_device_select_encoding_mask() {
        let env = StaticAndroidEnvironment::new(31);
        let config = AndroidAudioConfig {
            spdif: true,
            ..AndroidAudioConfig::default()
        };
        let mut dev = AndroidAudioDevice::open(
            &env,
            AudioFormatCapabilities::default(),
            config,
            RecordingAoutHost::default(),
        )
        .expect("open should succeed");

        assert_eq!(dev.sys.adev(), AndroidAudioDeviceType::Encoded);
        assert_eq!(dev.sys.encoding_flags(), 0);
        assert!(dev
            .host
            .events
            .iter()
            .any(|e| matches!(e, AoutHostEvent::HotplugReport { id, .. } if id == "stereo")));
        assert!(dev
            .host
            .events
            .iter()
            .any(|e| matches!(e, AoutHostEvent::RestartRequest(true))));

        // Select encoded with only AC3 (bit 5 = 32) and DTS (bit 7 = 128) => mask 160.
        dev.device_select(Some("encoded:160")).unwrap();
        assert_eq!(dev.sys.adev(), AndroidAudioDeviceType::Encoded);
        assert_eq!(dev.sys.encoding_flags(), 160);
        assert!(dev.audio_format.has_encoding(160, VLC_CODEC_A52));
        assert!(dev.audio_format.has_encoding(160, VLC_CODEC_DTS));
        assert!(!dev.audio_format.has_encoding(160, VLC_CODEC_EAC3));
        assert!(dev
            .audio_format
            .has_encoding(160, VlcFourcc::from_bytes(*b"f32l")));

        // Unknown / NULL falls back to default (Stereo) and clears encoding flags.
        dev.device_select(None).unwrap();
        assert_eq!(dev.sys.adev(), AndroidAudioDeviceType::Stereo);
        assert_eq!(dev.sys.encoding_flags(), 0);
    }

    #[test]
    fn test_start_fallback_stream_lifecycle_volume_and_mute() {
        let env = StaticAndroidEnvironment::new(33);
        let config = AndroidAudioConfig {
            aout_modlist: Some("aaudio,audiotrack".to_owned()),
            ..AndroidAudioConfig::default()
        };
        let mut dev = AndroidAudioDevice::open(
            &env,
            AudioFormatCapabilities::default(),
            config,
            RecordingAoutHost::default(),
        )
        .unwrap();

        dev.volume_set(0.75).unwrap();
        dev.mute_set(true).unwrap();

        let aaudio_state = Rc::new(RefCell::new(MockStreamState::default()));
        let audiotrack_state = Rc::new(RefCell::new(MockStreamState::default()));
        let aaudio = MockModule {
            name: "aaudio",
            should_fail: true,
            has_drain: false,
            state: Rc::clone(&aaudio_state),
        };
        let audiotrack = MockModule {
            name: "audiotrack",
            should_fail: false,
            has_drain: true,
            state: Rc::clone(&audiotrack_state),
        };

        let mut fmt = AudioSampleFormat::new(VlcFourcc::from_bytes(*b"s16l"), 48_000, 2);
        dev.start(&mut fmt, &[&aaudio, &audiotrack])
            .expect("audiotrack fallback should succeed");
        assert!(dev.sys.has_stream());
        assert!(dev.sys.can_drain());

        dev.play(VlcFrame::new(vec![1, 2, 3, 4]), VLC_TICK_0 + 1000)
            .unwrap();
        dev.pause(true, VLC_TICK_0 + 2000).unwrap();
        dev.flush().unwrap();
        dev.drain().unwrap();
        dev.stop().unwrap();

        assert!(!dev.sys.has_stream());
        let st = audiotrack_state.borrow();
        assert_eq!(st.volumes, vec![0.75]);
        assert_eq!(st.mutes, vec![true]);
        assert_eq!(st.played.len(), 1);
        assert_eq!(st.paused, vec![(true, VLC_TICK_0 + 2000)]);
        assert_eq!(st.flushed, 1);
        assert_eq!(st.drained, 1);
        assert!(st.stopped);
    }

    #[test]
    fn test_start_rejects_unsupported_passthrough_before_probing() {
        let env = StaticAndroidEnvironment::new(30);
        let mut dev = AndroidAudioDevice::open(
            &env,
            AudioFormatCapabilities::default(),
            AndroidAudioConfig::default(),
            RecordingAoutHost::default(),
        )
        .unwrap();

        // Restrict mask to AC3 only (bit 5 = 32), then try starting with DTS.
        dev.device_select(Some("encoded:32")).unwrap();

        let state = Rc::new(RefCell::new(MockStreamState::default()));
        let mod_ok = MockModule {
            name: "audiotrack",
            should_fail: false,
            has_drain: true,
            state: Rc::clone(&state),
        };
        let mut fmt = AudioSampleFormat::new(VLC_CODEC_DTS, 48_000, 6);
        let res = dev.start(&mut fmt, &[&mod_ok]);
        assert!(res.is_err());
        assert!(!dev.sys.has_stream());
    }
}
