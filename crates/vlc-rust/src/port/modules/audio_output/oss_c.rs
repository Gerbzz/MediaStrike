//! Pure-Rust port of `videolan/vlc` `modules/audio_output/oss.c`
//! (Open Sound System audio output plugin for VLC).
//!
//! # Provenance & License
//! - Upstream source: `modules/audio_output/oss.c` (and inline helpers from
//!   `modules/audio_output/volume.h` / `include/vlc_aout.h`).
//! - Upstream copyright: (C) 2000-2002 VLC authors and VideoLAN;
//!   (C) 2007-2012 Rémi Denis-Courmont.
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!   / GPL-2.0-or-later, as distributed in `videolan/vlc`.

use crate::prelude::*;

/// Number of samples in an A/52 (AC-3) S/PDIF frame (`A52_FRAME_NB`).
pub const A52_FRAME_NB: u32 = 1536;

/// Size in bytes of a frame for S/PDIF output (`AOUT_SPDIF_SIZE`).
pub const AOUT_SPDIF_SIZE: u32 = 6144;

/// Maximum advance of actual audio playback time to coded PTS (`AOUT_MAX_PTS_ADVANCE`, 40 ms).
pub const AOUT_MAX_PTS_ADVANCE: VlcTick = vlc_tick_from_ms(40);

/// Minimum prepare time before playback (`AOUT_MIN_PREPARE_TIME`).
pub const AOUT_MIN_PREPARE_TIME: VlcTick = AOUT_MAX_PTS_ADVANCE;

/// Maximum prepare time before sleeping (`AOUT_MAX_PREPARE_TIME`, 2 s).
pub const AOUT_MAX_PREPARE_TIME: VlcTick = vlc_tick_from_sec(2);

/// Maximum advance time before buffers are trashed (`AOUT_MAX_ADVANCE_TIME`, 3 s).
pub const AOUT_MAX_ADVANCE_TIME: VlcTick = AOUT_MAX_PREPARE_TIME + vlc_tick_from_sec(1);

/// Default OSS device node path.
pub const DEFAULT_OSS_DEVICE: &str = "/dev/dsp";

/// Environment variable overriding the default OSS device node path.
pub const ENV_OSS_AUDIODEV: &str = "OSS_AUDIODEV";

/// Module metadata constants matching `vlc_module_begin ()` in `oss.c`.
pub const OSS_MODULE_SHORTNAME: &str = "OSS";
pub const OSS_MODULE_DESCRIPTION: &str = "Open Sound System audio output";
pub const OSS_CAPABILITY: &str = "audio output";
pub const OSS_CAPABILITY_SCORE: i32 = 100;

/// Configuration option keys declared by `oss.c` and `volume.h`.
pub const CFG_OSS_AUDIO_DEVICE: &str = "oss-audio-device";
pub const CFG_OSS_SPDIF: &str = "oss-spdif";
pub const CFG_OSS_GAIN: &str = "oss-gain";
pub const CFG_VOLUME_SAVE: &str = "volume-save";
pub const CFG_MUTE: &str = "mute";

pub const AUDIO_DEV_TEXT: &str = "Audio output device";
pub const AUDIO_DEV_LONGTEXT: &str = "OSS device node path.";
pub const SPDIF_TEXT: &str = "Use S/PDIF when available";
pub const SPDIF_LONGTEXT: &str = "S/PDIF can be used by default when your hardware supports it as well as the audio stream being played.";

// --- OSS `<sys/soundcard.h>` format constants ---
pub const AFMT_U8: i32 = 0x0000_0008;
pub const AFMT_S16_LE: i32 = 0x0000_0010;
pub const AFMT_S16_BE: i32 = 0x0000_0020;
pub const AFMT_AC3: i32 = 0x0000_0400;
pub const AFMT_S32_LE: i32 = 0x0000_1000;
pub const AFMT_S32_BE: i32 = 0x0000_2000;
pub const AFMT_FLOAT: i32 = 0x0000_4000;

#[cfg(target_endian = "little")]
pub const AFMT_S16_NE: i32 = AFMT_S16_LE;
#[cfg(target_endian = "big")]
pub const AFMT_S16_NE: i32 = AFMT_S16_BE;

#[cfg(target_endian = "little")]
pub const AFMT_S32_NE: i32 = AFMT_S32_LE;
#[cfg(target_endian = "big")]
pub const AFMT_S32_NE: i32 = AFMT_S32_BE;

// --- OSS device capability flags (`oss_audioinfo.caps`) ---
pub const PCM_CAP_MODEM: u32 = 0x0000_0100;
pub const PCM_CAP_OUTPUT: u32 = 0x0002_0000;
pub const PCM_CAP_HIDDEN: u32 = 0x0200_0000;

// --- VLC audio channel mask constants (`vlc_es.h`) ---
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;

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
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

// --- Audio codec FourCCs used by `oss.c` ---
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");
pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");

/// Channel layout representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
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
            bits_per_sample: 16,
            block_align: 4,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of channels (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u32 {
        match self.channel_type {
            AudioChannelType::Bitmap => self.physical_channels.count_ones(),
            AudioChannelType::Ambisonics => u32::from(self.channels),
        }
    }

    /// Returns true if the format is an S/PDIF pass-through codec (`AOUT_FMT_SPDIF`).
    pub fn is_spdif(&self) -> bool {
        self.format == VLC_CODEC_SPDIFL
            || self.format == VLC_CODEC_SPDIFB
            || self.format == VLC_CODEC_A52
            || self.format == VLC_CODEC_DTS
    }

    /// Updates derived channel count, bits per sample, and frame sizing (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let nb = self.nb_channels();
        self.channels = nb.min(u8::MAX as u32) as u8;
        if let Some(bits) = bits_per_sample(self.format) {
            self.bits_per_sample = bits;
            self.bytes_per_frame = (bits / 8).saturating_mul(nb);
            self.frame_length = 1;
            self.block_align = self.bytes_per_frame;
        }
    }
}

/// Returns bits per sample for linear PCM codecs handled by `oss.c` (`aout_BitsPerSample`).
pub fn bits_per_sample(codec: VlcFourcc) -> Option<u32> {
    if codec == VLC_CODEC_U8 {
        Some(8)
    } else if codec == VLC_CODEC_S16L || codec == VLC_CODEC_S16B {
        Some(16)
    } else if codec == VLC_CODEC_S32L
        || codec == VLC_CODEC_S32B
        || codec == VLC_CODEC_F32L
        || codec == VLC_CODEC_F32B
    {
        Some(32)
    } else if codec == VLC_CODEC_F64L || codec == VLC_CODEC_F64B {
        Some(64)
    } else {
        None
    }
}

/// OSS system information (`oss_sysinfo` returned by `SNDCTL_SYSINFO`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OssSysInfo {
    pub product: String,
    pub version: String,
    pub versionnum: u32,
    pub license: String,
    pub numaudios: i32,
}

/// OSS audio device info (`oss_audioinfo` returned by `SNDCTL_AUDIOINFO`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct OssAudioInfo {
    pub dev: i32,
    pub name: String,
    pub devnode: String,
    pub caps: u32,
    pub enabled: bool,
}

/// Hardware/OS abstraction over an open OSS audio device file descriptor.
pub trait OssDevice {
    /// `ioctl(fd, SNDCTL_DSP_SETFMT, &format)`
    fn set_format(&mut self, format: i32) -> VlcResult<i32>;
    /// `ioctl(fd, SNDCTL_DSP_CHANNELS, &channels)`
    fn set_channels(&mut self, channels: i32) -> VlcResult<i32>;
    /// `ioctl(fd, SNDCTL_DSP_SPEED, &rate)`
    fn set_speed(&mut self, rate: i32) -> VlcResult<i32>;
    /// `ioctl(fd, SNDCTL_DSP_SETFRAGMENT, &frag)`
    fn set_fragment(&mut self, frag: i32) -> VlcResult<()>;
    /// `ioctl(fd, SNDCTL_DSP_GETODELAY, &delay)`
    fn get_odelay(&self) -> VlcResult<i32>;
    /// `write(fd, buf, len)` returning the number of bytes written.
    fn write_bytes(&mut self, data: &[u8]) -> VlcResult<usize>;
    /// `ioctl(fd, SNDCTL_DSP_SILENCE, NULL)`
    fn silence(&mut self) -> VlcResult<()>;
    /// `ioctl(fd, SNDCTL_DSP_SKIP, NULL)`
    fn skip(&mut self) -> VlcResult<()>;
    /// `ioctl(fd, SNDCTL_DSP_HALT, NULL)` (or `SNDCTL_DSP_RESET`)
    fn halt(&mut self) -> VlcResult<()>;
    /// `ioctl(fd, SNDCTL_SYSINFO, &si)`
    fn sysinfo(&self) -> VlcResult<OssSysInfo>;
    /// `ioctl(fd, SNDCTL_AUDIOINFO, &ai)`
    fn audioinfo(&self, dev: i32) -> VlcResult<OssAudioInfo>;
}

/// Driver factory for opening OSS device nodes (e.g., `/dev/dsp`).
pub trait OssDriver {
    fn open_write(&mut self, device: &str) -> VlcResult<Box<dyn OssDevice>>;
}

/// Events emitted by an audio output plugin to the VLC audio output core.
pub trait AoutEvents {
    fn device_report(&mut self, _device: Option<&str>) {}
    fn hotplug_report(&mut self, _id: &str, _name: &str) {}
    fn restart_request(&mut self, _reopen: bool) {}
    fn volume_report(&mut self, _volume: f32) {}
    fn mute_report(&mut self, _mute: bool) {}
    fn gain_request(&mut self, _gain: f32) -> VlcResult<()> {
        Ok(())
    }
    fn config_put_float(&mut self, _name: &str, _value: f32) {}
}

/// Inherited configuration values for the OSS audio output module.
#[derive(Debug, Clone, PartialEq)]
pub struct OssConfig {
    pub oss_audio_device: Option<String>,
    pub env_oss_audiodev: Option<String>,
    pub oss_spdif: bool,
    pub oss_gain: f32,
    pub mute: bool,
    pub volume_save: bool,
    pub have_fpu: bool,
}

impl Default for OssConfig {
    fn default() -> Self {
        Self {
            oss_audio_device: None,
            env_oss_audiodev: None,
            oss_spdif: false,
            oss_gain: 1.0,
            mute: false,
            volume_save: false,
            have_fpu: true,
        }
    }
}

/// Private state mirroring `aout_sys_t` from `oss.c`.
#[derive(Debug, Clone, PartialEq)]
pub struct OssSysState {
    pub is_open: bool,
    pub format: AudioSampleFormat,
    pub starting: bool,
    pub soft_mute: bool,
    pub soft_gain: f32,
    pub device: Option<String>,
}

impl Default for OssSysState {
    fn default() -> Self {
        Self {
            is_open: false,
            format: AudioSampleFormat::default(),
            starting: false,
            soft_mute: false,
            soft_gain: 1.0,
            device: None,
        }
    }
}

/// C23 `stdc_bit_width(x)`: minimum number of bits to represent `x` (`0` for `0`).
#[inline]
pub const fn stdc_bit_width(x: u32) -> u32 {
    u32::BITS - x.leading_zeros()
}

/// Resolves the OSS device node path following `oss.c`:
/// `sys->device` -> `OSS_AUDIODEV` -> `"/dev/dsp"`.
pub fn resolve_device_path<'a>(
    configured: Option<&'a str>,
    env_audiodev: Option<&'a str>,
) -> &'a str {
    configured
        .filter(|s| !s.is_empty())
        .or_else(|| env_audiodev.filter(|s| !s.is_empty()))
        .unwrap_or(DEFAULT_OSS_DEVICE)
}

/// Chooses the target OSS `AFMT_*` constant and whether S/PDIF pass-through is active.
pub fn select_oss_format(
    codec: VlcFourcc,
    is_spdif_stream: bool,
    spdif_enabled: bool,
    have_fpu: bool,
) -> (i32, bool) {
    if codec == VLC_CODEC_FL64 || codec == VLC_CODEC_FL32 {
        (AFMT_FLOAT, false)
    } else if codec == VLC_CODEC_S32N {
        (AFMT_S32_NE, false)
    } else if codec == VLC_CODEC_S16N {
        (AFMT_S16_NE, false)
    } else if codec == VLC_CODEC_U8 {
        (AFMT_U8, false)
    } else {
        let spdif = is_spdif_stream && spdif_enabled;
        let fmt = if spdif {
            AFMT_AC3
        } else if have_fpu {
            AFMT_FLOAT
        } else {
            AFMT_S16_NE
        };
        (fmt, spdif)
    }
}

/// Maps a negotiated OSS `AFMT_*` format back to a VLC FourCC codec.
pub fn codec_from_oss_format(oss_fmt: i32, spdif: bool) -> VlcResult<VlcFourcc> {
    match oss_fmt {
        AFMT_U8 => Ok(VLC_CODEC_U8),
        x if x == AFMT_S16_NE => Ok(VLC_CODEC_S16N),
        x if x == AFMT_S32_NE => Ok(VLC_CODEC_S32N),
        AFMT_FLOAT => Ok(VLC_CODEC_FL32),
        AFMT_AC3 if spdif => Ok(VLC_CODEC_SPDIFL),
        other => Err(VlcError::Unsupported(format!(
            "unsupported OSS audio format 0x{other:X}"
        ))),
    }
}

/// Maps a negotiated OSS channel count to VLC's physical channel bitmap.
pub fn channel_mask_for_count(channels: i32) -> VlcResult<u16> {
    match channels {
        1 => Ok(AOUT_CHANS_MONO),
        2 => Ok(AOUT_CHANS_STEREO),
        4 => Ok(AOUT_CHANS_4_0),
        6 => Ok(AOUT_CHANS_5_1),
        8 => Ok(AOUT_CHANS_7_1),
        other => Err(VlcError::Unsupported(format!(
            "unsupported channels count {other}"
        ))),
    }
}

/// Computes the `SNDCTL_DSP_SETFRAGMENT` argument `(max_frags << 16) | log2_frag_size`.
pub fn compute_fragment_spec(rate: u32, bytes_per_frame: u32, spdif: bool) -> i32 {
    let mut bytes = if spdif {
        AOUT_SPDIF_SIZE
    } else {
        let divisor = (CLOCK_FREQ / AOUT_MIN_PREPARE_TIME) as u32;
        (rate / divisor.max(1)).saturating_mul(bytes_per_frame)
    };
    if bytes < 16 {
        bytes = 16;
    }
    let max_frags = (AOUT_MAX_ADVANCE_TIME / AOUT_MIN_PREPARE_TIME) as i32;
    let width = stdc_bit_width(bytes - 1) as i32;
    (max_frags << 16) | width
}

/// Computes playback delay in VLC ticks from `SNDCTL_DSP_GETODELAY` byte count
/// (ported from `TimeGet` in `oss.c`).
pub fn delay_ticks_from_bytes(delay_bytes: i32, fmt: &AudioSampleFormat) -> VlcResult<VlcTick> {
    if delay_bytes < 0 {
        return Err(VlcError::InvalidArg("negative OSS output delay".into()));
    }
    let denom = i64::from(fmt.rate).saturating_mul(i64::from(fmt.bytes_per_frame));
    if denom <= 0 {
        return Err(VlcError::InvalidArg("invalid sample format rate/frame size".into()));
    }
    let num = i64::from(delay_bytes)
        .saturating_mul(i64::from(fmt.frame_length))
        .saturating_mul(CLOCK_FREQ);
    Ok(num / denom)
}

/// Complete pure-Rust Open Sound System audio output instance (`oss.c`).
pub struct OssAout<D: OssDriver, E: AoutEvents> {
    pub sys: OssSysState,
    pub config: OssConfig,
    pub driver: D,
    pub events: E,
    active_device: Option<Box<dyn OssDevice>>,
}

impl<D: OssDriver, E: AoutEvents> OssAout<D, E> {
    /// Opens and initializes the OSS audio output plugin (`Open` + `aout_SoftVolumeInit` + `DevicesEnum`).
    pub fn open(config: OssConfig, driver: D, mut events: E) -> Self {
        let initial_device = config
            .oss_audio_device
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(ToOwned::to_owned);

        let sys = OssSysState {
            is_open: false,
            format: AudioSampleFormat::default(),
            starting: false,
            soft_mute: config.mute,
            soft_gain: config.oss_gain.clamp(0.0, 8.0),
            device: initial_device,
        };

        events.device_report(sys.device.as_deref());
        // `aout_SoftVolumeInit`
        events.mute_report(sys.soft_mute);
        events.volume_report(sys.soft_gain.cbrt());

        let mut aout = Self {
            sys,
            config,
            driver,
            events,
            active_device: None,
        };

        let _ = aout.devices_enum();
        aout
    }

    /// Starts audio playback and negotiates sample format, channels, rate, and fragments (`Start`).
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if fmt.nb_channels() == 0 {
            return Err(VlcError::Generic("zero input audio channels".into()));
        }

        let dev_path = resolve_device_path(
            self.sys.device.as_deref(),
            self.config.env_oss_audiodev.as_deref(),
        )
        .to_owned();

        let mut dev = self.driver.open_write(&dev_path)?;

        let (requested_fmt, spdif) = select_oss_format(
            fmt.format,
            fmt.is_spdif(),
            self.config.oss_spdif,
            self.config.have_fpu,
        );

        let actual_fmt = dev.set_format(requested_fmt)?;
        fmt.format = codec_from_oss_format(actual_fmt, spdif)?;

        let requested_channels = if spdif { 2 } else { fmt.nb_channels() as i32 };
        let actual_channels = dev.set_channels(requested_channels)?;
        let channel_mask = channel_mask_for_count(actual_channels)?;

        let requested_rate = if spdif { 48_000 } else { fmt.rate as i32 };
        let actual_rate = dev.set_speed(requested_rate)?;
        if actual_rate <= 0 {
            return Err(VlcError::Generic("OSS returned non-positive sample rate".into()));
        }

        if spdif {
            fmt.bytes_per_frame = AOUT_SPDIF_SIZE;
            fmt.frame_length = A52_FRAME_NB;
        } else {
            fmt.rate = actual_rate as u32;
            fmt.physical_channels = channel_mask;
        }
        fmt.channel_type = AudioChannelType::Bitmap;
        fmt.prepare();

        let frag = compute_fragment_spec(fmt.rate, fmt.bytes_per_frame, spdif);
        // Best-effort fragment tuning: upstream logs an error and continues on failure.
        let _ = dev.set_fragment(frag);

        self.active_device = Some(dev);
        self.sys.is_open = true;
        self.soft_volume_start();
        self.sys.starting = true;
        self.sys.format = fmt.clone();
        Ok(())
    }

    /// Queues one audio buffer to the hardware (`Play`).
    pub fn play(&mut self, frame: VlcFrame, _date: VlcTick) -> VlcResult<()> {
        let dev = self
            .active_device
            .as_mut()
            .ok_or_else(|| VlcError::Generic("OSS device not started".into()))?;

        let mut remaining = frame.data.as_slice();
        while !remaining.is_empty() {
            let written = dev.write_bytes(remaining)?;
            if written == 0 {
                return Err(VlcError::Io("OSS write returned 0 bytes".into()));
            }
            remaining = &remaining[written..];
        }
        Ok(())
    }

    /// Pauses or resumes audio playback (`Pause`).
    pub fn pause(&mut self, pause: bool, _date: VlcTick) -> VlcResult<()> {
        let dev = self
            .active_device
            .as_mut()
            .ok_or_else(|| VlcError::Generic("OSS device not started".into()))?;
        if pause {
            dev.silence()
        } else {
            dev.skip()
        }
    }

    /// Flushes the audio playback buffer (`Flush`).
    pub fn flush(&mut self) -> VlcResult<()> {
        let dev = self
            .active_device
            .as_mut()
            .ok_or_else(|| VlcError::Generic("OSS device not started".into()))?;
        dev.halt()
    }

    /// Releases the audio output device (`Stop`).
    pub fn stop(&mut self) {
        if let Some(mut dev) = self.active_device.take() {
            let _ = dev.halt();
        }
        self.sys.is_open = false;
    }

    /// Queries the output delay in VLC ticks (`TimeGet`).
    pub fn time_get(&self) -> VlcResult<VlcTick> {
        let dev = self
            .active_device
            .as_ref()
            .ok_or_else(|| VlcError::Generic("OSS device not started".into()))?;
        let delay = dev.get_odelay()?;
        delay_ticks_from_bytes(delay, &self.sys.format)
    }

    /// Enumerates OSS output devices and emits hotplug reports (`DevicesEnum`).
    /// Returns the list of discovered, enabled, non-hidden output devices.
    pub fn devices_enum(&mut self) -> VlcResult<Vec<OssAudioInfo>> {
        let dev = self.driver.open_write(DEFAULT_OSS_DEVICE)?;
        let si = dev.sysinfo()?;
        let mut found = Vec::new();
        for i in 0..si.numaudios.max(0) {
            let Ok(ai) = dev.audioinfo(i) else {
                continue;
            };
            if (ai.caps & (PCM_CAP_HIDDEN | PCM_CAP_MODEM)) != 0 {
                continue;
            }
            if (ai.caps & PCM_CAP_OUTPUT) == 0 {
                continue;
            }
            if !ai.enabled {
                continue;
            }
            self.events.hotplug_report(&ai.devnode, &ai.name);
            found.push(ai);
        }
        Ok(found)
    }

    /// Selects an OSS output device node and requests restart (`DeviceSelect`).
    pub fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
        self.sys.device = id.map(ToOwned::to_owned);
        self.events.device_report(self.sys.device.as_deref());
        self.events.restart_request(true);
        Ok(())
    }

    /// Updates software volume using cubic amplification mapping (`aout_SoftVolumeSet`).
    pub fn soft_volume_set(&mut self, volume: f32) -> VlcResult<()> {
        let gain = volume * volume * volume;
        if !self.sys.soft_mute {
            self.events.gain_request(gain)?;
        }
        self.sys.soft_gain = gain;
        if self.config.volume_save {
            self.events.config_put_float(CFG_OSS_GAIN, gain);
        }
        self.events.volume_report(volume);
        Ok(())
    }

    /// Updates software mute state (`aout_SoftMuteSet`).
    pub fn soft_mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let target_gain = if mute { 0.0 } else { self.sys.soft_gain };
        self.events.gain_request(target_gain)?;
        self.sys.soft_mute = mute;
        self.events.mute_report(mute);
        Ok(())
    }

    /// Applies initial software volume upon stream start (`aout_SoftVolumeStart`).
    fn soft_volume_start(&mut self) {
        let target_gain = if self.sys.soft_mute {
            0.0
        } else {
            self.sys.soft_gain
        };
        if self.events.gain_request(target_gain).is_err() {
            self.events.mute_report(false);
            self.events.volume_report(1.0);
        }
    }

    /// Closes the OSS audio output plugin (`Close`).
    pub fn close(mut self) {
        self.stop();
        self.sys.device = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    #[derive(Default)]
    struct MockDeviceState {
        written: Vec<u8>,
        halted: usize,
        silenced: usize,
        skipped: usize,
        last_frag: Option<i32>,
        odelay_bytes: i32,
        sysinfo: OssSysInfo,
        audioinfos: Vec<OssAudioInfo>,
    }

    struct MockOssDevice {
        state: Rc<RefCell<MockDeviceState>>,
    }

    impl OssDevice for MockOssDevice {
        fn set_format(&mut self, format: i32) -> VlcResult<i32> {
            Ok(format)
        }

        fn set_channels(&mut self, channels: i32) -> VlcResult<i32> {
            Ok(channels)
        }

        fn set_speed(&mut self, rate: i32) -> VlcResult<i32> {
            Ok(rate)
        }

        fn set_fragment(&mut self, frag: i32) -> VlcResult<()> {
            self.state.borrow_mut().last_frag = Some(frag);
            Ok(())
        }

        fn get_odelay(&self) -> VlcResult<i32> {
            Ok(self.state.borrow().odelay_bytes)
        }

        fn write_bytes(&mut self, data: &[u8]) -> VlcResult<usize> {
            // Simulate partial write of at most 64 bytes per call to exercise the write loop.
            let n = data.len().min(64);
            self.state.borrow_mut().written.extend_from_slice(&data[..n]);
            Ok(n)
        }

        fn silence(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().silenced += 1;
            Ok(())
        }

        fn skip(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().skipped += 1;
            Ok(())
        }

        fn halt(&mut self) -> VlcResult<()> {
            self.state.borrow_mut().halted += 1;
            Ok(())
        }

        fn sysinfo(&self) -> VlcResult<OssSysInfo> {
            Ok(self.state.borrow().sysinfo.clone())
        }

        fn audioinfo(&self, dev: i32) -> VlcResult<OssAudioInfo> {
            self.state
                .borrow()
                .audioinfos
                .iter()
                .find(|a| a.dev == dev)
                .cloned()
                .ok_or_else(|| VlcError::NotFound(format!("dev {dev}")))
        }
    }

    struct MockDriver {
        opened_paths: Vec<String>,
        state: Rc<RefCell<MockDeviceState>>,
    }

    impl OssDriver for MockDriver {
        fn open_write(&mut self, device: &str) -> VlcResult<Box<dyn OssDevice>> {
            self.opened_paths.push(device.to_owned());
            Ok(Box::new(MockOssDevice {
                state: Rc::clone(&self.state),
            }))
        }
    }

    #[derive(Default)]
    struct MockEvents {
        reported_devices: Vec<Option<String>>,
        hotplugs: Vec<(String, String)>,
        restarts: usize,
        last_volume: Option<f32>,
        last_mute: Option<bool>,
        last_gain: Option<f32>,
    }

    impl AoutEvents for MockEvents {
        fn device_report(&mut self, device: Option<&str>) {
            self.reported_devices.push(device.map(ToOwned::to_owned));
        }
        fn hotplug_report(&mut self, id: &str, name: &str) {
            self.hotplugs.push((id.to_owned(), name.to_owned()));
        }
        fn restart_request(&mut self, _reopen: bool) {
            self.restarts += 1;
        }
        fn volume_report(&mut self, volume: f32) {
            self.last_volume = Some(volume);
        }
        fn mute_report(&mut self, mute: bool) {
            self.last_mute = Some(mute);
        }
        fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
            self.last_gain = Some(gain);
            Ok(())
        }
    }

    #[test]
    fn format_selection_and_spdif_negotiation() {
        assert_eq!(select_oss_format(VLC_CODEC_FL32, false, false, true), (AFMT_FLOAT, false));
        assert_eq!(select_oss_format(VLC_CODEC_S32N, false, false, true), (AFMT_S32_NE, false));
        assert_eq!(select_oss_format(VLC_CODEC_S16N, false, false, false), (AFMT_S16_NE, false));
        assert_eq!(select_oss_format(VLC_CODEC_U8, false, false, true), (AFMT_U8, false));

        // S/PDIF stream with oss-spdif enabled vs disabled
        assert_eq!(select_oss_format(VLC_CODEC_A52, true, true, true), (AFMT_AC3, true));
        assert_eq!(select_oss_format(VLC_CODEC_A52, true, false, true), (AFMT_FLOAT, false));
        assert_eq!(select_oss_format(VLC_CODEC_A52, true, false, false), (AFMT_S16_NE, false));

        assert_eq!(codec_from_oss_format(AFMT_AC3, true), Ok(VLC_CODEC_SPDIFL));
        assert!(codec_from_oss_format(AFMT_AC3, false).is_err());
        assert_eq!(channel_mask_for_count(6), Ok(AOUT_CHANS_5_1));
        assert!(channel_mask_for_count(3).is_err());
    }

    #[test]
    fn fragment_and_delay_calculations() {
        // Minimum clamp to 16 bytes -> bit_width(15) = 4, max_frags = 3_000_000 / 40_000 = 75
        let frag_min = compute_fragment_spec(100, 1, false);
        assert_eq!(frag_min, (75 << 16) | 4);

        // S/PDIF uses AOUT_SPDIF_SIZE = 6144 -> bit_width(6143) = 13
        let frag_spdif = compute_fragment_spec(48_000, 4, true);
        assert_eq!(frag_spdif, (75 << 16) | 13);

        let fmt = AudioSampleFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            bytes_per_frame: 4,
            frame_length: 1,
            ..Default::default()
        };
        // 4800 frames * 4 bytes/frame = 19200 bytes = 100 ms
        assert_eq!(delay_ticks_from_bytes(19_200, &fmt), Ok(vlc_tick_from_ms(100)));
    }

    #[test]
    fn open_start_play_pause_flush_stop_and_enum() {
        let state = Rc::new(RefCell::new(MockDeviceState {
            sysinfo: OssSysInfo {
                product: "OSS4".into(),
                version: "4.2".into(),
                versionnum: 0x040200,
                license: "GPL".into(),
                numaudios: 4,
            },
            audioinfos: vec![
                OssAudioInfo {
                    dev: 0,
                    name: "Main Speakers".into(),
                    devnode: "/dev/dsp0".into(),
                    caps: PCM_CAP_OUTPUT,
                    enabled: true,
                },
                OssAudioInfo {
                    dev: 1,
                    name: "Hidden".into(),
                    devnode: "/dev/dsp1".into(),
                    caps: PCM_CAP_OUTPUT | PCM_CAP_HIDDEN,
                    enabled: true,
                },
                OssAudioInfo {
                    dev: 2,
                    name: "Modem".into(),
                    devnode: "/dev/dsp2".into(),
                    caps: PCM_CAP_OUTPUT | PCM_CAP_MODEM,
                    enabled: true,
                },
                OssAudioInfo {
                    dev: 3,
                    name: "Disabled".into(),
                    devnode: "/dev/dsp3".into(),
                    caps: PCM_CAP_OUTPUT,
                    enabled: false,
                },
            ],
            odelay_bytes: 9600,
            ..Default::default()
        }));

        let driver = MockDriver {
            opened_paths: Vec::new(),
            state: Rc::clone(&state),
        };
        let config = OssConfig {
            oss_audio_device: Some("/dev/dsp0".into()),
            oss_gain: 1.0,
            ..Default::default()
        };

        let mut aout = OssAout::open(config, driver, MockEvents::default());
        assert_eq!(aout.events.hotplugs, vec![("/dev/dsp0".into(), "Main Speakers".into())]);
        assert_eq!(aout.events.reported_devices, vec![Some("/dev/dsp0".into())]);
        assert_eq!(aout.events.last_mute, Some(false));
        assert_eq!(aout.events.last_volume, Some(1.0));
        assert_eq!(aout.driver.opened_paths, vec!["/dev/dsp".to_owned()]);

        let mut fmt = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };
        aout.start(&mut fmt).expect("start succeeds");
        assert!(aout.sys.is_open);
        assert!(aout.sys.starting);
        assert_eq!(fmt.bytes_per_frame, 8);
        assert!(state.borrow().last_frag.is_some());
        assert_eq!(aout.driver.opened_paths, vec!["/dev/dsp".to_owned(), "/dev/dsp0".to_owned()]);
        assert_eq!(aout.time_get(), Ok(vlc_tick_from_ms(25)));

        let payload = vec![0xABu8; 150];
        aout.play(VlcFrame::new(payload.clone()), VLC_TICK_0).expect("play succeeds");
        assert_eq!(state.borrow().written, payload);

        aout.pause(true, VLC_TICK_0).expect("pause");
        aout.pause(false, VLC_TICK_0).expect("resume");
        aout.flush().expect("flush");
        assert_eq!(state.borrow().silenced, 1);
        assert_eq!(state.borrow().skipped, 1);
        assert_eq!(state.borrow().halted, 1);

        aout.soft_volume_set(0.5).expect("soft volume");
        assert!((aout.sys.soft_gain - 0.125).abs() < 1e-6);
        aout.soft_mute_set(true).expect("soft mute");
        assert_eq!(aout.events.last_gain, Some(0.0));

        aout.device_select(Some("/dev/dsp4")).expect("device select");
        assert_eq!(aout.sys.device.as_deref(), Some("/dev/dsp4"));
        assert_eq!(aout.events.restarts, 1);

        aout.close();
        assert_eq!(state.borrow().halted, 2);
    }
}
