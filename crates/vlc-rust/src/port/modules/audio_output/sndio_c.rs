//! Pure-Rust port of `videolan/vlc` `modules/audio_output/sndio.c`.
//!
//! Upstream provenance:
//! - Source: `modules/audio_output/sndio.c` (Copyright (C) 2012 Rémi Denis-Courmont)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! OpenBSD `sndio` audio output module: negotiates playback parameters (`bits`,
//! `bps`, `sig`, `le`, `msb`, `pchan`, `rate`, `round`, `appbufsz`), maps
//! channel layouts, tracks playout sample delay via `PositionChanged`, and
//! handles hardware/software volume & mute callbacks.

use crate::prelude::*;

/// Module descriptor metadata (`vlc_module_begin` ... `vlc_module_end`).
pub const MODULE_SHORTNAME: &str = "sndio";
pub const MODULE_DESCRIPTION: &str = "OpenBSD sndio audio output";
pub const MODULE_CAPABILITY: &str = "audio output";
pub const MODULE_SCORE: i32 = 120;

/// `sndio` playback mode flag (`SIO_PLAY`).
pub const SIO_PLAY: u32 = 1;

/// Maximum `sndio` volume value (`SIO_MAXVOL`).
pub const SIO_MAXVOL: u32 = 127;

/// Sentinel value used by `sio_initpar` for unset parameters (`~0U`).
pub const SIO_UNSET: u32 = u32::MAX;

/// Native endianness flag matching `SIO_LE_NATIVE` (`1` on little-endian, `0` on big-endian).
pub const SIO_LE_NATIVE: u32 = if cfg!(target_endian = "little") { 1 } else { 0 };

/// VLC PCM codec FourCC constants referenced by `sndio.c`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "little") {
    VlcFourcc::from_bytes(*b"s16l")
} else {
    VlcFourcc::from_bytes(*b"s16b")
};
pub const VLC_CODEC_S32N: VlcFourcc = if cfg!(target_endian = "little") {
    VlcFourcc::from_bytes(*b"s32l")
} else {
    VlcFourcc::from_bytes(*b"s32b")
};
pub const VLC_CODEC_FL32: VlcFourcc = if cfg!(target_endian = "little") {
    VlcFourcc::from_bytes(*b"f32l")
} else {
    VlcFourcc::from_bytes(*b"f32b")
};
pub const VLC_CODEC_FL64: VlcFourcc = if cfg!(target_endian = "little") {
    VlcFourcc::from_bytes(*b"f64l")
} else {
    VlcFourcc::from_bytes(*b"f64b")
};

/// VLC audio output physical channel bitmask constants (`vlc_aout.h`).
pub const AOUT_CHAN_CENTER: u32 = 0x0001;
pub const AOUT_CHAN_LEFT: u32 = 0x0002;
pub const AOUT_CHAN_RIGHT: u32 = 0x0004;
pub const AOUT_CHAN_REARCENTER: u32 = 0x0010;
pub const AOUT_CHAN_REARLEFT: u32 = 0x0020;
pub const AOUT_CHAN_REARRIGHT: u32 = 0x0040;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 0x0100;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 0x0200;
pub const AOUT_CHAN_LFE: u32 = 0x1000;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_MONO: u32 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_1: u32 =
    AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_sample_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u32,
    pub i_original_channels: u32,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u16,
    pub i_channels: u8,
    pub channel_type: AudioChannelType,
}

impl AudioSampleFormat {
    /// Creates a new `AudioSampleFormat` with the given codec, sample rate, and physical channel mask.
    pub fn new(format: VlcFourcc, rate: u32, physical_channels: u32) -> Self {
        let mut fmt = Self {
            i_format: format,
            i_rate: rate,
            i_physical_channels: physical_channels,
            i_original_channels: physical_channels,
            ..Self::default()
        };
        aout_format_prepare(&mut fmt);
        fmt
    }
}

/// Returns the number of active physical channels (`aout_FormatNbChannels`).
pub fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

/// Updates derived sample format fields from `i_format` and `i_physical_channels`
/// (`aout_FormatPrepare`).
pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    let nb_channels = aout_format_nb_channels(fmt);
    fmt.i_channels = nb_channels as u8;
    let bits: u16 = if fmt.i_format == VLC_CODEC_U8 {
        8
    } else if fmt.i_format == VLC_CODEC_S16N {
        16
    } else if fmt.i_format == VLC_CODEC_S32N || fmt.i_format == VLC_CODEC_FL32 {
        32
    } else if fmt.i_format == VLC_CODEC_FL64 {
        64
    } else {
        0
    };
    fmt.i_bitspersample = bits;
    fmt.i_bytes_per_frame = (bits as u32 / 8) * nb_channels;
    fmt.i_frame_length = 1;
}

/// `sndio` stream parameters (`struct sio_par`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct SioPar {
    pub bits: u32,
    pub bps: u32,
    pub sig: u32,
    pub le: u32,
    pub msb: u32,
    pub rchan: u32,
    pub pchan: u32,
    pub rate: u32,
    pub bufsz: u32,
    pub appbufsz: u32,
    pub round: u32,
    pub xrun: u32,
}

impl Default for SioPar {
    fn default() -> Self {
        Self::init()
    }
}

impl SioPar {
    /// Initializes all fields to `SIO_UNSET` (`sio_initpar`).
    pub const fn init() -> Self {
        Self {
            bits: SIO_UNSET,
            bps: SIO_UNSET,
            sig: SIO_UNSET,
            le: SIO_UNSET,
            msb: SIO_UNSET,
            rchan: SIO_UNSET,
            pchan: SIO_UNSET,
            rate: SIO_UNSET,
            bufsz: SIO_UNSET,
            appbufsz: SIO_UNSET,
            round: SIO_UNSET,
            xrun: SIO_UNSET,
        }
    }

    /// Resolves unset fields into concrete negotiated defaults for software/mock streams.
    pub fn resolve_defaults(&mut self) {
        if self.bits == SIO_UNSET {
            self.bits = 16;
        }
        if self.bps == SIO_UNSET {
            self.bps = self.bits.div_ceil(8);
        }
        if self.sig == SIO_UNSET {
            self.sig = u32::from(self.bits != 8);
        }
        if self.le == SIO_UNSET {
            self.le = SIO_LE_NATIVE;
        }
        if self.msb == SIO_UNSET {
            self.msb = 1;
        }
        if self.pchan == SIO_UNSET {
            self.pchan = 2;
        }
        if self.rchan == SIO_UNSET {
            self.rchan = 0;
        }
        if self.rate == SIO_UNSET {
            self.rate = 48_000;
        }
        if self.round == SIO_UNSET {
            self.round = (self.rate / 50).max(1);
        }
        if self.appbufsz == SIO_UNSET {
            self.appbufsz = (self.rate / 4).max(self.round);
        }
        if self.bufsz == SIO_UNSET {
            self.bufsz = self.appbufsz;
        }
        if self.xrun == SIO_UNSET {
            self.xrun = 0;
        }
    }
}

/// Abstract `sndio` stream handle (`struct sio_hdl *`).
pub trait SioHandle {
    /// Applies requested audio parameters (`sio_setpar`).
    fn set_par(&mut self, par: &SioPar) -> bool;

    /// Queries negotiated audio parameters (`sio_getpar`).
    fn get_par(&self, par: &mut SioPar) -> bool;

    /// Starts playback (`sio_start`).
    fn start(&mut self) -> bool;

    /// Stops playback (`sio_stop`).
    fn stop(&mut self) -> bool;

    /// Writes interleaved PCM bytes (`sio_write`).
    fn write(&mut self, data: &[u8]) -> usize;

    /// Sets hardware/stream volume in `0..=SIO_MAXVOL` (`sio_setvol`).
    fn set_vol(&mut self, vol: u32) -> bool;

    /// Returns whether volume control callbacks are supported (`sio_onvol`).
    fn supports_volume(&self) -> bool;
}

/// Factory trait for opening `sndio` streams (`sio_open`).
pub trait SioBackend {
    /// Opens an `sndio` handle (`sio_open(dev, mode, nbio_flag)`).
    fn open(&mut self, dev: Option<&str>, mode: u32, nbio: bool) -> Option<Box<dyn SioHandle>>;
}

/// In-memory pure-Rust `sndio` stream handle suitable for deterministic testing and headless pipelines.
#[derive(Debug, Clone)]
pub struct MemorySioHandle {
    pub par: SioPar,
    pub started: bool,
    pub volume: u32,
    pub volume_supported: bool,
    pub fail_set_par: bool,
    pub fail_get_par: bool,
    pub fail_set_vol: bool,
    pub written_bytes: Vec<u8>,
    pub start_count: u32,
    pub stop_count: u32,
}

impl Default for MemorySioHandle {
    fn default() -> Self {
        Self {
            par: SioPar::init(),
            started: false,
            volume: SIO_MAXVOL,
            volume_supported: true,
            fail_set_par: false,
            fail_get_par: false,
            fail_set_vol: false,
            written_bytes: Vec::new(),
            start_count: 0,
            stop_count: 0,
        }
    }
}

impl SioHandle for MemorySioHandle {
    fn set_par(&mut self, par: &SioPar) -> bool {
        if self.fail_set_par {
            return false;
        }
        let mut negotiated = *par;
        negotiated.resolve_defaults();
        self.par = negotiated;
        true
    }

    fn get_par(&self, par: &mut SioPar) -> bool {
        if self.fail_get_par {
            return false;
        }
        *par = self.par;
        true
    }

    fn start(&mut self) -> bool {
        self.started = true;
        self.start_count += 1;
        true
    }

    fn stop(&mut self) -> bool {
        self.started = false;
        self.stop_count += 1;
        true
    }

    fn write(&mut self, data: &[u8]) -> usize {
        self.written_bytes.extend_from_slice(data);
        data.len()
    }

    fn set_vol(&mut self, vol: u32) -> bool {
        if self.fail_set_vol {
            return false;
        }
        self.volume = vol.min(SIO_MAXVOL);
        true
    }

    fn supports_volume(&self) -> bool {
        self.volume_supported
    }
}

/// Default in-memory `SioBackend` producing `MemorySioHandle` instances.
#[derive(Debug, Default, Clone)]
pub struct MemorySioBackend {
    pub fail_open: bool,
    pub template: MemorySioHandle,
}

impl SioBackend for MemorySioBackend {
    fn open(&mut self, _dev: Option<&str>, mode: u32, _nbio: bool) -> Option<Box<dyn SioHandle>> {
        if self.fail_open || mode != SIO_PLAY {
            return None;
        }
        Some(Box::new(self.template.clone()))
    }
}

/// Private state of the `sndio` audio output (`aout_sys_t`).
pub struct SndioSys {
    pub hdl: Option<Box<dyn SioHandle>>,
    pub started: bool,
    pub delay: i64,
    pub rate: u32,
    pub volume: u32,
    pub mute: bool,
}

impl Default for SndioSys {
    fn default() -> Self {
        Self {
            hdl: None,
            started: false,
            delay: 0,
            rate: 0,
            volume: 0,
            mute: false,
        }
    }
}

/// Pure-Rust `sndio` audio output instance (`audio_output_t` + `aout_sys_t`).
pub struct SndioAout {
    pub sys: SndioSys,
    pub can_play: bool,
    pub can_flush: bool,
    pub can_volume_set: bool,
    pub can_mute_set: bool,
    pub last_reported_volume: Option<f32>,
    pub last_reported_mute: Option<bool>,
    pub error_log: Vec<String>,
}

impl SndioAout {
    /// Opens the `sndio` audio output module (`Open`).
    pub fn open() -> VlcResult<Self> {
        Ok(Self {
            sys: SndioSys::default(),
            can_play: false,
            can_flush: false,
            can_volume_set: false,
            can_mute_set: false,
            last_reported_volume: None,
            last_reported_mute: None,
            error_log: Vec::new(),
        })
    }

    fn record_error(&mut self, msg: impl Into<String>) -> VlcError {
        let s = msg.into();
        self.error_log.push(s.clone());
        VlcError::Generic(s)
    }

    /// Initializes an `sndio` playback stream (`Start`).
    pub fn start(
        &mut self,
        fmt: &mut AudioSampleFormat,
        backend: &mut dyn SioBackend,
    ) -> VlcResult<()> {
        let nb_channels = aout_format_nb_channels(fmt);
        if nb_channels == 0 {
            return Err(VlcError::Generic("no audio channels specified".to_string()));
        }

        let mut hdl = match backend.open(None, SIO_PLAY, false) {
            Some(h) => h,
            None => {
                return Err(self.record_error("cannot create audio playback stream"));
            }
        };

        let mut par = SioPar::init();
        if fmt.i_format == VLC_CODEC_U8 {
            par.bits = 8;
            par.sig = 0;
        } else if fmt.i_format == VLC_CODEC_S16N {
            par.bits = 16;
            par.sig = 1;
            par.le = SIO_LE_NATIVE;
        } else if fmt.i_format == VLC_CODEC_S32N
            || fmt.i_format == VLC_CODEC_FL32
            || fmt.i_format == VLC_CODEC_FL64
        {
            par.bits = 32;
            par.sig = 1;
            par.le = SIO_LE_NATIVE;
        } else {
            // Use a common audio format.
            par.bits = 16;
            par.sig = 1;
            par.le = SIO_LE_NATIVE;
        }

        par.pchan = nb_channels;
        par.rate = fmt.i_rate;
        par.round = par.rate / 50;
        par.appbufsz = par.rate / 4;

        if !hdl.set_par(&par) || !hdl.get_par(&mut par) {
            return Err(self.record_error("cannot negotiate audio playback parameters"));
        }

        if par.bps != (par.bits >> 3) && par.msb == 0 {
            return Err(self.record_error(format!(
                "unsupported audio sample format ({} bits in {} bytes)",
                par.bits, par.bps
            )));
        }

        let expected_sig = u32::from(par.bits != 8);
        if par.sig != expected_sig {
            let prefix = if par.sig != 0 { "" } else { "un" };
            return Err(self.record_error(format!(
                "unsupported audio sample format ({prefix}signed)"
            )));
        }

        if par.bps > 1 && par.le != SIO_LE_NATIVE {
            let endian = if par.le != 0 { "little" } else { "big" };
            return Err(self.record_error(format!(
                "unsupported audio sample format ({endian} endian)"
            )));
        }

        fmt.i_format = match par.bits {
            8 => VLC_CODEC_U8,
            16 => VLC_CODEC_S16N,
            32 => VLC_CODEC_S32N,
            bits => {
                return Err(self.record_error(format!(
                    "unsupported audio sample format ({bits} bits)"
                )));
            }
        };

        fmt.i_rate = par.rate;
        self.sys.rate = par.rate;

        let chans = match par.pchan {
            1 => AOUT_CHANS_MONO,
            2 => AOUT_CHANS_STEREO,
            4 => AOUT_CHANS_4_0,
            6 => AOUT_CHANS_5_1,
            8 => AOUT_CHANS_7_1,
            pchan => {
                return Err(self.record_error(format!("unknown {pchan} channels map")));
            }
        };

        fmt.channel_type = AudioChannelType::Bitmap;
        fmt.i_physical_channels = chans;
        aout_format_prepare(fmt);

        self.can_play = true;
        self.can_flush = true;
        if hdl.supports_volume() {
            self.can_volume_set = true;
            self.can_mute_set = true;
        } else {
            self.can_volume_set = false;
            self.can_mute_set = false;
        }

        self.sys.started = false;
        self.sys.delay = 0;
        hdl.start();
        self.sys.hdl = Some(hdl);
        Ok(())
    }

    /// Stops and closes the `sndio` playback stream (`Stop`).
    pub fn stop(&mut self) {
        self.can_volume_set = false;
        self.can_mute_set = false;
        self.can_play = false;
        self.can_flush = false;
        if let Some(mut hdl) = self.sys.hdl.take() {
            hdl.stop();
        }
    }

    /// Position callback updating playout delay (`PositionChanged`).
    pub fn on_position_changed(&mut self, delta: i32) {
        self.sys.delay -= i64::from(delta);
        self.sys.started = true;
    }

    /// Writes an audio frame to the stream and advances delay (`Play`).
    pub fn play(&mut self, block: VlcFrame, _date: VlcTick) -> VlcResult<usize> {
        let hdl = self
            .sys
            .hdl
            .as_mut()
            .ok_or_else(|| VlcError::Generic("sndio stream not started".to_string()))?;
        let written = hdl.write(&block.data);
        self.sys.delay += i64::from(block.nb_samples);
        Ok(written)
    }

    /// Flushes queued samples by stopping and restarting the stream (`Flush`).
    pub fn flush(&mut self) -> VlcResult<()> {
        let hdl = self
            .sys
            .hdl
            .as_mut()
            .ok_or_else(|| VlcError::Generic("sndio stream not started".to_string()))?;
        hdl.stop();
        self.sys.started = false;
        self.sys.delay = 0;
        hdl.start();
        Ok(())
    }

    /// Volume change notification callback (`VolumeChanged`).
    pub fn on_volume_changed(&mut self, volume: u32) {
        let fvol = volume as f32 / SIO_MAXVOL as f32;
        self.last_reported_volume = Some(fvol);
        self.last_reported_mute = Some(volume == 0);
        if volume != 0 {
            // Remember last non-zero volume to unmute later.
            self.sys.volume = volume;
        }
    }

    /// Sets the playback volume in `[0.0, 1.0]` (`VolumeSet`).
    pub fn volume_set(&mut self, mut fvol: f32) -> VlcResult<()> {
        if fvol.is_nan() || fvol < 0.0 {
            fvol = 0.0;
        }
        if fvol > 1.0 {
            fvol = 1.0;
        }
        let volume = (fvol * SIO_MAXVOL as f32).round() as u32;
        if !self.sys.mute {
            let hdl = self
                .sys
                .hdl
                .as_mut()
                .ok_or_else(|| VlcError::Generic("sndio stream not started".to_string()))?;
            if !hdl.set_vol(volume) {
                return Err(VlcError::Generic("sio_setvol failed".to_string()));
            }
        }
        self.sys.volume = volume;
        Ok(())
    }

    /// Mutes or unmutes playback (`MuteSet`).
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        let target = if mute { 0 } else { self.sys.volume };
        let hdl = self
            .sys
            .hdl
            .as_mut()
            .ok_or_else(|| VlcError::Generic("sndio stream not started".to_string()))?;
        if !hdl.set_vol(target) {
            return Err(VlcError::Generic("sio_setvol failed".to_string()));
        }
        self.sys.mute = mute;
        Ok(())
    }

    /// Closes the `sndio` audio output module (`Close`).
    pub fn close(mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_negotiates_float32_to_s32n_and_sets_channel_map() {
        let mut aout = SndioAout::open().expect("open should succeed");
        let mut backend = MemorySioBackend::default();
        let mut fmt = AudioSampleFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_1);

        aout.start(&mut fmt, &mut backend).expect("start should negotiate");

        assert_eq!(fmt.i_format, VLC_CODEC_S32N);
        assert_eq!(fmt.i_rate, 48_000);
        assert_eq!(fmt.i_channels, 6);
        assert_eq!(fmt.i_bitspersample, 32);
        assert_eq!(fmt.i_bytes_per_frame, 24);
        assert_eq!(fmt.i_physical_channels, AOUT_CHANS_5_1);
        assert!(aout.can_play);
        assert!(aout.can_flush);
        assert!(aout.can_volume_set);
        assert!(aout.can_mute_set);
        assert_eq!(aout.sys.rate, 48_000);
    }

    #[test]
    fn start_rejects_zero_channels_and_invalid_channel_map() {
        let mut aout = SndioAout::open().unwrap();
        let mut backend = MemorySioBackend::default();

        let mut empty_fmt = AudioSampleFormat::new(VLC_CODEC_S16N, 44_100, 0);
        assert!(aout.start(&mut empty_fmt, &mut backend).is_err());

        // 3 channels is not in {1, 2, 4, 6, 8} supported by sndio.c.
        let mut three_ch = AudioSampleFormat::new(
            VLC_CODEC_S16N,
            44_100,
            AOUT_CHANS_STEREO | AOUT_CHAN_CENTER,
        );
        let err = aout.start(&mut three_ch, &mut backend).unwrap_err();
        assert!(err.to_string().contains("unknown 3 channels map"));
    }

    #[test]
    fn play_position_and_flush_track_delay() {
        let mut aout = SndioAout::open().unwrap();
        let mut backend = MemorySioBackend::default();
        let mut fmt = AudioSampleFormat::new(VLC_CODEC_S16N, 48_000, AOUT_CHANS_STEREO);
        aout.start(&mut fmt, &mut backend).unwrap();

        let mut frame = VlcFrame::new(vec![0u8; 400]);
        frame.nb_samples = 100;
        let written = aout.play(frame, VLC_TICK_0).unwrap();
        assert_eq!(written, 400);
        assert_eq!(aout.sys.delay, 100);
        assert!(!aout.sys.started);

        aout.on_position_changed(64);
        assert_eq!(aout.sys.delay, 36);
        assert!(aout.sys.started);

        aout.flush().unwrap();
        assert_eq!(aout.sys.delay, 0);
        assert!(!aout.sys.started);
    }

    #[test]
    fn volume_and_mute_preserve_non_zero_volume() {
        let mut aout = SndioAout::open().unwrap();
        let mut backend = MemorySioBackend::default();
        let mut fmt = AudioSampleFormat::new(VLC_CODEC_U8, 22_050, AOUT_CHANS_MONO);
        aout.start(&mut fmt, &mut backend).unwrap();
        assert_eq!(fmt.i_format, VLC_CODEC_U8);

        aout.volume_set(0.5).unwrap();
        let expected_half = (0.5_f32 * SIO_MAXVOL as f32).round() as u32;
        assert_eq!(aout.sys.volume, expected_half);

        aout.mute_set(true).unwrap();
        assert!(aout.sys.mute);
        // Updating volume while muted records target volume without erroring.
        aout.volume_set(1.5).unwrap();
        assert_eq!(aout.sys.volume, SIO_MAXVOL);

        // VolumeChanged(0) reports mute=true and keeps previous non-zero volume.
        aout.on_volume_changed(0);
        assert_eq!(aout.last_reported_volume, Some(0.0));
        assert_eq!(aout.last_reported_mute, Some(true));
        assert_eq!(aout.sys.volume, SIO_MAXVOL);

        aout.mute_set(false).unwrap();
        assert!(!aout.sys.mute);
        aout.close();
    }
}
