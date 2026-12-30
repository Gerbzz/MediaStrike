//! Pure-Rust port of `videolan/vlc` `modules/audio_output/amem.c`.
//!
//! Virtual LibVLC audio memory output plugin (`amem`).
//!
//! Upstream provenance:
//! - Original file: `modules/audio_output/amem.c`
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::sync::Mutex;

use crate::prelude::*;

/// Module short name (`"Audio memory"`).
pub const AMEM_SHORTNAME: &str = "Audio memory";
/// Module description (`"Audio memory output"`).
pub const AMEM_DESCRIPTION: &str = "Audio memory output";
/// Module capability (`"audio output"`).
pub const AMEM_CAPABILITY: &str = "audio output";
/// Module capability priority (`0`).
pub const AMEM_CAPABILITY_SCORE: i32 = 0;

/// Maximum supported audio sample rate in Hz (`AMEM_SAMPLE_RATE_MAX`).
pub const AMEM_SAMPLE_RATE_MAX: u32 = 384_000;
/// Maximum supported audio channel count (`AMEM_CHAN_MAX`).
pub const AMEM_CHAN_MAX: usize = 8;
/// Number of supported sample formats (`AMEM_NB_FORMATS`).
pub const AMEM_NB_FORMATS: usize = 3;

/// Default configured sample format (`"amem-format"`).
pub const AMEM_DEFAULT_FORMAT: &str = "S16N";
/// Default configured sample rate (`"amem-rate"`).
pub const AMEM_DEFAULT_RATE: u32 = 44_100;
/// Default configured channel count (`"amem-channels"`).
pub const AMEM_DEFAULT_CHANNELS: u8 = 2;

/// Native-endian 16-bit signed PCM (`VLC_CODEC_S16N`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Native-endian 16-bit signed PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");

/// Native-endian 32-bit signed PCM (`VLC_CODEC_S32N`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// Native-endian 32-bit signed PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

/// Native-endian 32-bit floating-point PCM (`VLC_CODEC_FL32`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Native-endian 32-bit floating-point PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Supported sample format strings (`format_list` in `amem.c`).
pub const FORMAT_LIST: [&str; AMEM_NB_FORMATS] = ["S16N", "S32N", "FL32"];

/// Supported sample format FourCC codes (`format_list_fourcc` in `amem.c`).
pub const FORMAT_LIST_FOURCC: [VlcFourcc; AMEM_NB_FORMATS] = [
    VLC_CODEC_S16N,
    VLC_CODEC_S32N,
    VLC_CODEC_FL32,
];

// Audio channel bitmask constants from `include/vlc_es.h`.
pub const AOUT_CHAN_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_MIDDLELEFT: u16 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_LFE: u16 = 1 << 12;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0_MIDDLE: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_MIDDLE: u16 =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Channel-count to physical channel mask mapping (`chan_maps` in `amem.c`).
pub const CHAN_MAPS: [u16; 1 + AMEM_CHAN_MAX] = [
    0,
    AOUT_CHANS_MONO,
    AOUT_CHANS_2_0,
    AOUT_CHANS_2_1,
    AOUT_CHANS_4_0,
    AOUT_CHANS_5_0,
    AOUT_CHANS_5_1,
    AOUT_CHANS_6_1_MIDDLE,
    AOUT_CHANS_7_1,
];

/// Converts a `VlcTick` into microseconds (`US_FROM_VLC_TICK`).
pub const fn us_from_vlc_tick(tick: VlcTick) -> i64 {
    tick / (CLOCK_FREQ / 1_000_000)
}

/// Audio channel layout representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format description (`audio_sample_format_t` / `audio_format_t`).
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
            format: VlcFourcc::default(),
            rate: 0,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 0,
            frame_length: 0,
            bits_per_sample: 0,
            block_align: 0,
            channels: 0,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of mapped channels (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }
}

/// Module option configuration corresponding to `amem-format`, `amem-rate`,
/// and `amem-channels`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AmemConfig {
    pub format: String,
    pub rate: u32,
    pub channels: u8,
}

impl Default for AmemConfig {
    fn default() -> Self {
        Self {
            format: AMEM_DEFAULT_FORMAT.to_owned(),
            rate: AMEM_DEFAULT_RATE,
            channels: AMEM_DEFAULT_CHANNELS,
        }
    }
}

/// Host event sink for `aout_DrainedReport` and `aout_GainRequest`.
pub trait AoutEvents {
    /// Reports that all queued audio samples have been drained (`aout_DrainedReport`).
    fn drained_report(&mut self);

    /// Requests software amplification gain (`aout_GainRequest`).
    fn gain_request(&mut self, gain: f32) -> VlcResult<()>;
}

/// Default no-op implementation of `AoutEvents`.
#[derive(Debug, Default, Copy, Clone)]
pub struct NoopAoutEvents;

impl AoutEvents for NoopAoutEvents {
    fn drained_report(&mut self) {}

    fn gain_request(&mut self, _gain: f32) -> VlcResult<()> {
        Ok(())
    }
}

/// Type alias for the `amem-setup` callback: `(format, rate, channels) -> Result<(), ()>`.
pub type SetupCallback = Box<dyn FnMut(&mut String, &mut u32, &mut u32) -> Result<(), ()> + Send>;
/// Type alias for the `amem-cleanup` callback.
pub type CleanupCallback = Box<dyn FnMut() + Send>;
/// Type alias for the `amem-play` callback: `(data, nb_samples, pts_us)`.
pub type PlayCallback = Box<dyn FnMut(&[u8], u32, i64) + Send>;
/// Type alias for the `amem-pause` / `amem-resume` callback: `(pts)`.
pub type PauseCallback = Box<dyn FnMut(i64) + Send>;
/// Type alias for the `amem-flush` / `amem-drain` callback.
pub type SimpleCallback = Box<dyn FnMut() + Send>;
/// Type alias for the `amem-set-volume` callback: `(volume, mute) -> Result<(), ()>`.
pub type SetVolumeCallback = Box<dyn FnMut(f32, bool) -> Result<(), ()> + Send>;

/// LibVLC `amem` callback set (mirrors the `amem-*` pointer variables).
#[derive(Default)]
pub struct AmemCallbacks {
    pub setup: Option<SetupCallback>,
    pub cleanup: Option<CleanupCallback>,
    pub play: Option<PlayCallback>,
    pub pause: Option<PauseCallback>,
    pub resume: Option<PauseCallback>,
    pub flush: Option<SimpleCallback>,
    pub drain: Option<SimpleCallback>,
    pub set_volume: Option<SetVolumeCallback>,
}

struct AmemInner {
    callbacks: AmemCallbacks,
    config: AmemConfig,
    use_setup: bool,
    volume: f32,
    mute: bool,
    ready: bool,
}

/// Pure-Rust representation of the `amem` audio output module (`aout_sys_t` + callbacks).
pub struct AmemAudioOutput {
    inner: Mutex<AmemInner>,
    has_drain: bool,
    has_set_volume: bool,
}

impl AmemAudioOutput {
    /// Opens and validates an `amem` audio output instance (`Open` in `amem.c`).
    pub fn open(mut callbacks: AmemCallbacks, config: AmemConfig) -> VlcResult<Self> {
        if callbacks.play.is_none() {
            return Err(VlcError::Generic(
                "amem-play callback is mandatory".to_owned(),
            ));
        }

        let use_setup = callbacks.setup.is_some();
        if !use_setup {
            callbacks.cleanup = None;
        }

        let has_drain = callbacks.drain.is_some();
        let has_set_volume = callbacks.set_volume.is_some();

        let inner = AmemInner {
            callbacks,
            config,
            use_setup,
            volume: 1.0,
            mute: false,
            ready: false,
        };

        Ok(Self {
            inner: Mutex::new(inner),
            has_drain,
            has_set_volume,
        })
    }

    /// Returns `true` if a `drain` callback was registered (analogous to `aout->drain != NULL`).
    pub fn has_drain(&self) -> bool {
        self.has_drain
    }

    /// Returns `true` if a hardware/user `set_volume` callback was registered
    /// (otherwise software cubic gain control is used).
    pub fn has_set_volume(&self) -> bool {
        self.has_set_volume
    }

    fn lock_inner(&self) -> VlcResult<std::sync::MutexGuard<'_, AmemInner>> {
        self.inner
            .lock()
            .map_err(|_| VlcError::Generic("amem mutex poisoned".to_owned()))
    }

    /// Starts an audio stream and negotiates the sample format (`Start` in `amem.c`).
    pub fn start(&self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if fmt.nb_channels() == 0 {
            return Err(VlcError::Generic(
                "audio format has zero channels".to_owned(),
            ));
        }

        let mut format = String::from(AMEM_DEFAULT_FORMAT);
        let mut channels: u32;

        {
            let mut inner = self.lock_inner()?;
            if inner.use_setup {
                channels = fmt.nb_channels();
                let mut rate = fmt.rate;
                let setup_res = match inner.callbacks.setup.as_mut() {
                    Some(setup) => setup(&mut format, &mut rate, &mut channels),
                    None => Err(()),
                };
                fmt.rate = rate;
                if setup_res.is_err() {
                    return Err(VlcError::Generic("amem setup callback failed".to_owned()));
                }
            } else {
                if inner.config.format.len() != 4 {
                    return Err(VlcError::Generic(format!(
                        "Invalid parameter for amem-format: '{}'",
                        inner.config.format
                    )));
                }
                format = inner.config.format.clone();
                fmt.rate = inner.config.rate;
                channels = u32::from(inner.config.channels);
            }

            // Initialize volume (in case the UI changed volume before setup)
            inner.ready = true;
            let vol = inner.volume;
            let mute = inner.mute;
            if let Some(set_volume) = inner.callbacks.set_volume.as_mut() {
                let _ = set_volume(vol, mute);
            }
        }

        // amem-format: string to fourcc
        let trimmed = format.trim_end_matches('\0');
        let matched_idx = FORMAT_LIST.iter().position(|&item| item == trimmed);
        if let Some(idx) = matched_idx {
            fmt.format = FORMAT_LIST_FOURCC[idx];
        }

        // Ensure that format is supported
        if fmt.rate == 0
            || fmt.rate > AMEM_SAMPLE_RATE_MAX
            || channels == 0
            || channels > AMEM_CHAN_MAX as u32
            || matched_idx.is_none()
        {
            self.stop()?;
            return Err(VlcError::Generic(format!(
                "format not supported: {format}, {channels} channel(s), {} Hz",
                fmt.rate
            )));
        }

        // Channel mapping
        fmt.physical_channels = CHAN_MAPS[channels as usize];
        fmt.channel_type = AudioChannelType::Bitmap;
        Ok(())
    }

    /// Stops the active audio stream (`Stop` in `amem.c`).
    pub fn stop(&self) -> VlcResult<()> {
        let mut inner = self.lock_inner()?;
        if let Some(flush) = inner.callbacks.flush.as_mut() {
            flush();
        }
        if let Some(cleanup) = inner.callbacks.cleanup.as_mut() {
            cleanup();
        }
        inner.ready = false;
        Ok(())
    }

    /// Plays a frame of audio samples at `date` (`Play` in `amem.c`).
    pub fn play(&self, block: VlcFrame, date: VlcTick) -> VlcResult<()> {
        let mut inner = self.lock_inner()?;
        if let Some(play) = inner.callbacks.play.as_mut() {
            play(&block.data, block.nb_samples, us_from_vlc_tick(date));
        }
        Ok(())
    }

    /// Pauses or resumes audio playback (`Pause` in `amem.c`).
    pub fn pause(&self, paused: bool, date: VlcTick) -> VlcResult<()> {
        let mut inner = self.lock_inner()?;
        let cb = if paused {
            inner.callbacks.pause.as_mut()
        } else {
            inner.callbacks.resume.as_mut()
        };
        if let Some(cb) = cb {
            cb(date);
        }
        Ok(())
    }

    /// Flushes queued audio samples (`Flush` in `amem.c`).
    pub fn flush(&self) -> VlcResult<()> {
        let mut inner = self.lock_inner()?;
        if let Some(flush) = inner.callbacks.flush.as_mut() {
            flush();
        }
        Ok(())
    }

    /// Drains queued audio samples and notifies `events` (`Drain` in `amem.c`).
    pub fn drain(&self, events: &mut dyn AoutEvents) -> VlcResult<()> {
        if !self.has_drain {
            return Err(VlcError::Unsupported(
                "amem-drain callback not configured".to_owned(),
            ));
        }
        {
            let mut inner = self.lock_inner()?;
            if let Some(drain) = inner.callbacks.drain.as_mut() {
                drain();
            }
        }
        events.drained_report();
        Ok(())
    }

    /// Sets the playback volume (`VolumeSet` / `SoftVolumeSet` in `amem.c`).
    pub fn volume_set(&self, vol: f32, events: &mut dyn AoutEvents) -> VlcResult<()> {
        if self.has_set_volume {
            let mut inner = self.lock_inner()?;
            inner.volume = vol;
            if inner.ready {
                let mute = inner.mute;
                if let Some(set_volume) = inner.callbacks.set_volume.as_mut() {
                    if set_volume(vol, mute).is_err() {
                        return Err(VlcError::Generic(
                            "amem set_volume callback failed".to_owned(),
                        ));
                    }
                }
            }
            Ok(())
        } else {
            let cubic = vol * vol * vol;
            let mute = {
                let inner = self.lock_inner()?;
                inner.mute
            };
            if !mute {
                events.gain_request(cubic)?;
            }
            let mut inner = self.lock_inner()?;
            inner.volume = cubic;
            Ok(())
        }
    }

    /// Sets the mute state (`MuteSet` / `SoftMuteSet` in `amem.c`).
    pub fn mute_set(&self, mute: bool, events: &mut dyn AoutEvents) -> VlcResult<()> {
        if self.has_set_volume {
            let mut inner = self.lock_inner()?;
            inner.mute = mute;
            if inner.ready {
                let vol = inner.volume;
                if let Some(set_volume) = inner.callbacks.set_volume.as_mut() {
                    if set_volume(vol, mute).is_err() {
                        return Err(VlcError::Generic(
                            "amem set_volume callback failed".to_owned(),
                        ));
                    }
                }
            }
            Ok(())
        } else {
            let volume = {
                let inner = self.lock_inner()?;
                inner.volume
            };
            events.gain_request(if mute { 0.0 } else { volume })?;
            let mut inner = self.lock_inner()?;
            inner.mute = mute;
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[derive(Default)]
    struct TestEvents {
        drained_count: u32,
        gains: Vec<f32>,
        fail_gain: bool,
    }

    impl AoutEvents for TestEvents {
        fn drained_report(&mut self) {
            self.drained_count += 1;
        }

        fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
            if self.fail_gain {
                return Err(VlcError::Generic("gain rejected".to_owned()));
            }
            self.gains.push(gain);
            Ok(())
        }
    }

    #[test]
    fn open_requires_play_callback() {
        let res = AmemAudioOutput::open(AmemCallbacks::default(), AmemConfig::default());
        assert!(res.is_err());
    }

    #[test]
    fn static_config_start_play_pause_flush_drain_stop() {
        let log = Arc::new(Mutex::new(Vec::<String>::new()));
        let log_play = Arc::clone(&log);
        let log_pause = Arc::clone(&log);
        let log_resume = Arc::clone(&log);
        let log_flush = Arc::clone(&log);
        let log_drain = Arc::clone(&log);

        let callbacks = AmemCallbacks {
            play: Some(Box::new(move |data, samples, pts| {
                log_play
                    .lock()
                    .unwrap()
                    .push(format!("play:{}:{samples}:{pts}", data.len()));
            })),
            pause: Some(Box::new(move |pts| {
                log_pause.lock().unwrap().push(format!("pause:{pts}"));
            })),
            resume: Some(Box::new(move |pts| {
                log_resume.lock().unwrap().push(format!("resume:{pts}"));
            })),
            flush: Some(Box::new(move || {
                log_flush.lock().unwrap().push("flush".to_owned());
            })),
            drain: Some(Box::new(move || {
                log_drain.lock().unwrap().push("drain".to_owned());
            })),
            ..Default::default()
        };

        let config = AmemConfig {
            format: "FL32".to_owned(),
            rate: 48_000,
            channels: 6,
        };
        let aout = AmemAudioOutput::open(callbacks, config).unwrap();
        assert!(aout.has_drain());
        assert!(!aout.has_set_volume());

        let mut fmt = AudioSampleFormat {
            physical_channels: AOUT_CHANS_2_0,
            ..Default::default()
        };
        aout.start(&mut fmt).unwrap();
        assert_eq!(fmt.format, VLC_CODEC_FL32);
        assert_eq!(fmt.rate, 48_000);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_5_1);
        assert_eq!(fmt.channel_type, AudioChannelType::Bitmap);

        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.nb_samples = 1;
        aout.play(frame, vlc_tick_from_ms(25)).unwrap();
        aout.pause(true, 1000).unwrap();
        aout.pause(false, 2000).unwrap();
        aout.flush().unwrap();

        let mut events = TestEvents::default();
        aout.drain(&mut events).unwrap();
        assert_eq!(events.drained_count, 1);

        aout.stop().unwrap();

        let entries = log.lock().unwrap();
        assert_eq!(
            *entries,
            vec![
                "play:4:1:25000",
                "pause:1000",
                "resume:2000",
                "flush",
                "drain",
                "flush",
            ]
        );
    }

    #[test]
    fn setup_callback_and_hardware_volume_before_ready() {
        let vol_calls = Arc::new(Mutex::new(Vec::<(f32, bool)>::new()));
        let cleaned = Arc::new(Mutex::new(false));
        let vol_clone = Arc::clone(&vol_calls);
        let cleaned_clone = Arc::clone(&cleaned);

        let callbacks = AmemCallbacks {
            setup: Some(Box::new(|format, rate, channels| {
                *format = "S32N".to_owned();
                *rate = 96_000;
                *channels = 8;
                Ok(())
            })),
            cleanup: Some(Box::new(move || {
                *cleaned_clone.lock().unwrap() = true;
            })),
            play: Some(Box::new(|_, _, _| {})),
            set_volume: Some(Box::new(move |vol, mute| {
                vol_clone.lock().unwrap().push((vol, mute));
                Ok(())
            })),
            ..Default::default()
        };

        let aout = AmemAudioOutput::open(callbacks, AmemConfig::default()).unwrap();
        assert!(aout.has_set_volume());
        let mut events = TestEvents::default();

        // Volume/mute set before Start should be cached and applied on Start.
        aout.volume_set(0.5, &mut events).unwrap();
        aout.mute_set(true, &mut events).unwrap();
        assert!(vol_calls.lock().unwrap().is_empty());

        let mut fmt = AudioSampleFormat {
            physical_channels: AOUT_CHANS_MONO,
            rate: 44_100,
            ..Default::default()
        };
        aout.start(&mut fmt).unwrap();
        assert_eq!(fmt.format, VLC_CODEC_S32N);
        assert_eq!(fmt.rate, 96_000);
        assert_eq!(fmt.physical_channels, AOUT_CHANS_7_1);
        assert_eq!(*vol_calls.lock().unwrap(), vec![(0.5, true)]);

        aout.stop().unwrap();
        assert!(*cleaned.lock().unwrap());
    }

    #[test]
    fn soft_volume_and_soft_mute_use_cubic_gain() {
        let callbacks = AmemCallbacks {
            play: Some(Box::new(|_, _, _| {})),
            ..Default::default()
        };
        let aout = AmemAudioOutput::open(callbacks, AmemConfig::default()).unwrap();
        let mut events = TestEvents::default();

        aout.volume_set(0.5, &mut events).unwrap();
        aout.mute_set(true, &mut events).unwrap();
        aout.mute_set(false, &mut events).unwrap();

        assert_eq!(events.gains, vec![0.125, 0.0, 0.125]);
    }

    #[test]
    fn invalid_format_or_bounds_triggers_stop_and_error() {
        let cleaned = Arc::new(Mutex::new(false));
        let cleaned_clone = Arc::clone(&cleaned);

        let callbacks = AmemCallbacks {
            setup: Some(Box::new(|format, rate, channels| {
                *format = "S16N".to_owned();
                *rate = AMEM_SAMPLE_RATE_MAX + 1;
                *channels = 2;
                Ok(())
            })),
            cleanup: Some(Box::new(move || {
                *cleaned_clone.lock().unwrap() = true;
            })),
            play: Some(Box::new(|_, _, _| {})),
            ..Default::default()
        };

        let aout = AmemAudioOutput::open(callbacks, AmemConfig::default()).unwrap();
        let mut fmt = AudioSampleFormat {
            physical_channels: AOUT_CHANS_2_0,
            ..Default::default()
        };
        assert!(aout.start(&mut fmt).is_err());
        assert!(*cleaned.lock().unwrap());

        // Static mode also rejects non-4-character amem-format strings.
        let callbacks_static = AmemCallbacks {
            play: Some(Box::new(|_, _, _| {})),
            ..Default::default()
        };
        let bad_cfg = AmemConfig {
            format: "BAD".to_owned(),
            ..Default::default()
        };
        let aout_static = AmemAudioOutput::open(callbacks_static, bad_cfg).unwrap();
        assert!(aout_static.start(&mut fmt).is_err());
    }
}
