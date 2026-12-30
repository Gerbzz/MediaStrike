//! Pure-Rust port of `videolan/vlc` `modules/audio_output/android/device.h`
//! (Android AudioTrack / AAudio device stream interface).
//!
//! Upstream provenance:
//! - File: `modules/audio_output/android/device.h`
//! - Copyright (C) 2012-2022 VLC authors and VideoLAN, VideoLabs
//! - Authors: Thomas Guillem <thomas@gllm.fr>
//! - License: LGPL-2.1-or-later

use std::fmt;

use crate::prelude::{VlcError, VlcFourcc, VlcFrame, VlcResult, VlcTick};

/// Maximum number of PCM/encoded audio channels supported by Android audio
/// output devices (`ANDROID_AUDIO_DEVICE_MAX_CHANNELS`).
pub const ANDROID_AUDIO_DEVICE_MAX_CHANNELS: usize = 8;

/// Channel bitmask constants mirrored from `include/vlc_es.h` for
/// [`ANDROID_CHANNEL_ORDER`].
pub const AOUT_CHAN_FRONT_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u32 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHAN_LEFT: u32 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u32 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u32 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u32 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u32 = AOUT_CHAN_FRONT_LFE_LEFT;

/// Android audio output device mode (`enum android_audio_device_type`).
#[repr(u32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AndroidAudioDeviceType {
    /// Stereo compatibility mode (up to 2 channels).
    #[default]
    Stereo = 0,
    /// Multi-channel PCM output (up to `ANDROID_AUDIO_DEVICE_MAX_CHANNELS`).
    Pcm = 1,
    /// Passthrough / encoded output (plus multi-channel PCM fallback).
    Encoded = 2,
}

pub const ANDROID_AUDIO_DEVICE_STEREO: AndroidAudioDeviceType = AndroidAudioDeviceType::Stereo;
pub const ANDROID_AUDIO_DEVICE_PCM: AndroidAudioDeviceType = AndroidAudioDeviceType::Pcm;
pub const ANDROID_AUDIO_DEVICE_ENCODED: AndroidAudioDeviceType = AndroidAudioDeviceType::Encoded;

impl AndroidAudioDeviceType {
    /// Converts a raw integer discriminant into [`AndroidAudioDeviceType`].
    pub fn from_raw(raw: u32) -> VlcResult<Self> {
        match raw {
            0 => Ok(Self::Stereo),
            1 => Ok(Self::Pcm),
            2 => Ok(Self::Encoded),
            _ => Err(VlcError::InvalidArg(format!(
                "unknown android_audio_device_type value: {raw}"
            ))),
        }
    }

    /// Returns the raw C enum discriminant.
    pub const fn as_raw(self) -> u32 {
        self as u32
    }

    /// Returns the maximum channel count permitted for this device type.
    pub const fn max_channels(self) -> usize {
        match self {
            Self::Stereo => 2,
            Self::Pcm | Self::Encoded => ANDROID_AUDIO_DEVICE_MAX_CHANNELS,
        }
    }
}

/// Zero-terminated Android channel order table (`android_channel_order[]`).
///
/// The order depends on Android's `AudioFormat#channelIndexMask` bit order.
pub const ANDROID_CHANNEL_ORDER: [u32; 16] = [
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
    0,
];

/// Returns the non-zero slice of channel masks in [`ANDROID_CHANNEL_ORDER`].
pub fn android_channel_order_channels() -> &'static [u32] {
    let end = ANDROID_CHANNEL_ORDER
        .iter()
        .position(|&ch| ch == 0)
        .unwrap_or(ANDROID_CHANNEL_ORDER.len());
    &ANDROID_CHANNEL_ORDER[..end]
}

/// Channel layout interpretation (`audio_channel_type_t`).
#[repr(u8)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap = 0,
    Ambisonics = 1,
}

/// Audio sample format descriptor (`audio_sample_format_t` / `struct audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: u32,
    pub i_chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub i_bitspersample: u32,
    pub i_blockalign: u32,
    pub i_channels: u8,
}

/// Host audio output callback interface representing `audio_output_t *aout`.
pub trait AoutHost {
    /// Requests a replay-gain or software gain adjustment (`aout_GainRequest`).
    fn gain_request(&mut self, gain: f32);

    /// Requests an audio output restart, optionally restarting the decoder
    /// (`aout_RestartRequest`).
    fn restart_request(&mut self, restart_dec: bool);

    /// Reports a stream system/audio timestamp pair (`aout_TimingReport`).
    fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick);

    /// Reports that all queued audio frames have drained (`aout_DrainedReport`).
    fn drained_report(&mut self);
}

/// Backend operations table for an Android audio stream (`struct aout_stream`).
pub trait AoutStreamOps {
    fn stop(&mut self);
    fn play(&mut self, block: VlcFrame, date: VlcTick);
    fn pause(&mut self, paused: bool, date: VlcTick);
    fn flush(&mut self);
    fn drain(&mut self);
    fn volume_set(&mut self, volume: f32);
    fn mute_set(&mut self, mute: bool);
}

/// Android audio output stream handle (`struct aout_stream` / `aout_stream_t`).
pub struct AoutStream {
    /// VLC object identifier corresponding to `struct vlc_object_t obj`.
    pub object_name: String,
    ops: Option<Box<dyn AoutStreamOps + Send>>,
    aout: Option<Box<dyn AoutHost + Send>>,
}

impl fmt::Debug for AoutStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AoutStream")
            .field("object_name", &self.object_name)
            .field("has_ops", &self.ops.is_some())
            .field("has_aout", &self.aout.is_some())
            .finish()
    }
}

impl AoutStream {
    /// Creates a new stream object with no attached backend or host callbacks.
    pub fn new(object_name: impl Into<String>) -> Self {
        Self {
            object_name: object_name.into(),
            ops: None,
            aout: None,
        }
    }

    /// Creates a new stream object bound to an `aout` host callback receiver.
    pub fn with_aout(object_name: impl Into<String>, aout: Box<dyn AoutHost + Send>) -> Self {
        Self {
            object_name: object_name.into(),
            ops: None,
            aout: Some(aout),
        }
    }

    /// Attaches or replaces the active stream backend operations (`sys` + callbacks).
    pub fn set_ops(&mut self, ops: Box<dyn AoutStreamOps + Send>) {
        self.ops = Some(ops);
    }

    /// Detaches and returns the active stream backend operations, if any.
    pub fn take_ops(&mut self) -> Option<Box<dyn AoutStreamOps + Send>> {
        self.ops.take()
    }

    /// Returns `true` if backend stream operations are currently attached.
    pub fn has_ops(&self) -> bool {
        self.ops.is_some()
    }

    /// Attaches or replaces the host `audio_output_t` callback target.
    pub fn set_aout(&mut self, aout: Box<dyn AoutHost + Send>) {
        self.aout = Some(aout);
    }

    /// Detaches and returns the host `audio_output_t` callback target, if any.
    pub fn take_aout(&mut self) -> Option<Box<dyn AoutHost + Send>> {
        self.aout.take()
    }

    /// Returns `true` if an `aout` host callback target is attached.
    pub fn has_aout(&self) -> bool {
        self.aout.is_some()
    }

    /// Invokes the stream `stop` callback if attached.
    pub fn stop(&mut self) {
        if let Some(ops) = self.ops.as_mut() {
            ops.stop();
        }
    }

    /// Invokes the stream `play` callback if attached.
    pub fn play(&mut self, block: VlcFrame, date: VlcTick) {
        if let Some(ops) = self.ops.as_mut() {
            ops.play(block, date);
        }
    }

    /// Invokes the stream `pause` callback if attached.
    pub fn pause(&mut self, paused: bool, date: VlcTick) {
        if let Some(ops) = self.ops.as_mut() {
            ops.pause(paused, date);
        }
    }

    /// Invokes the stream `flush` callback if attached.
    pub fn flush(&mut self) {
        if let Some(ops) = self.ops.as_mut() {
            ops.flush();
        }
    }

    /// Invokes the stream `drain` callback if attached.
    pub fn drain(&mut self) {
        if let Some(ops) = self.ops.as_mut() {
            ops.drain();
        }
    }

    /// Invokes the stream `volume_set` callback if attached.
    pub fn volume_set(&mut self, volume: f32) {
        if let Some(ops) = self.ops.as_mut() {
            ops.volume_set(volume);
        }
    }

    /// Invokes the stream `mute_set` callback if attached.
    pub fn mute_set(&mut self, mute: bool) {
        if let Some(ops) = self.ops.as_mut() {
            ops.mute_set(mute);
        }
    }

    /// Equivalent to `aout_stream_GainRequest(s, gain)`.
    pub fn gain_request(&mut self, gain: f32) {
        if let Some(aout) = self.aout.as_mut() {
            aout.gain_request(gain);
        }
    }

    /// Equivalent to `aout_stream_RestartRequest(s, restart_dec)`.
    pub fn restart_request(&mut self, restart_dec: bool) {
        if let Some(aout) = self.aout.as_mut() {
            aout.restart_request(restart_dec);
        }
    }

    /// Equivalent to `aout_stream_TimingReport(s, system_ts, audio_ts)`.
    pub fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
        if let Some(aout) = self.aout.as_mut() {
            aout.timing_report(system_ts, audio_ts);
        }
    }

    /// Equivalent to `aout_stream_DrainedReport(s)`.
    pub fn drained_report(&mut self) {
        if let Some(aout) = self.aout.as_mut() {
            aout.drained_report();
        }
    }
}

/// Free-function wrapper for `aout_stream_GainRequest`.
#[inline]
pub fn aout_stream_gain_request(s: &mut AoutStream, gain: f32) {
    s.gain_request(gain);
}

/// Free-function wrapper for `aout_stream_RestartRequest`.
#[inline]
pub fn aout_stream_restart_request(s: &mut AoutStream, restart_dec: bool) {
    s.restart_request(restart_dec);
}

/// Free-function wrapper for `aout_stream_TimingReport`.
#[inline]
pub fn aout_stream_timing_report(s: &mut AoutStream, system_ts: VlcTick, audio_ts: VlcTick) {
    s.timing_report(system_ts, audio_ts);
}

/// Free-function wrapper for `aout_stream_DrainedReport`.
#[inline]
pub fn aout_stream_drained_report(s: &mut AoutStream) {
    s.drained_report();
}

/// Stream initialization entry-point signature (`aout_stream_start`).
pub type AoutStreamStartFn =
    fn(&mut AoutStream, &mut AudioSampleFormat, AndroidAudioDeviceType) -> VlcResult<()>;

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::prelude::{VLC_TICK_0, vlc_tick_from_ms};

    #[derive(Debug, Clone, PartialEq)]
    enum HostEvent {
        Gain(f32),
        Restart(bool),
        Timing { system_ts: VlcTick, audio_ts: VlcTick },
        Drained,
    }

    struct RecordingHost {
        events: Arc<Mutex<Vec<HostEvent>>>,
    }

    impl AoutHost for RecordingHost {
        fn gain_request(&mut self, gain: f32) {
            self.events.lock().unwrap().push(HostEvent::Gain(gain));
        }

        fn restart_request(&mut self, restart_dec: bool) {
            self.events
                .lock()
                .unwrap()
                .push(HostEvent::Restart(restart_dec));
        }

        fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
            self.events
                .lock()
                .unwrap()
                .push(HostEvent::Timing { system_ts, audio_ts });
        }

        fn drained_report(&mut self) {
            self.events.lock().unwrap().push(HostEvent::Drained);
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    enum StreamOp {
        Play(usize, VlcTick),
        Pause(bool, VlcTick),
        Flush,
        Drain,
        Volume(f32),
        Mute(bool),
        Stop,
    }

    struct RecordingOps {
        ops: Arc<Mutex<Vec<StreamOp>>>,
    }

    impl AoutStreamOps for RecordingOps {
        fn stop(&mut self) {
            self.ops.lock().unwrap().push(StreamOp::Stop);
        }

        fn play(&mut self, block: VlcFrame, date: VlcTick) {
            self.ops
                .lock()
                .unwrap()
                .push(StreamOp::Play(block.data.len(), date));
        }

        fn pause(&mut self, paused: bool, date: VlcTick) {
            self.ops.lock().unwrap().push(StreamOp::Pause(paused, date));
        }

        fn flush(&mut self) {
            self.ops.lock().unwrap().push(StreamOp::Flush);
        }

        fn drain(&mut self) {
            self.ops.lock().unwrap().push(StreamOp::Drain);
        }

        fn volume_set(&mut self, volume: f32) {
            self.ops.lock().unwrap().push(StreamOp::Volume(volume));
        }

        fn mute_set(&mut self, mute: bool) {
            self.ops.lock().unwrap().push(StreamOp::Mute(mute));
        }
    }

    #[test]
    fn test_device_type_values_and_max_channels() {
        assert_eq!(ANDROID_AUDIO_DEVICE_MAX_CHANNELS, 8);
        assert_eq!(AndroidAudioDeviceType::default(), ANDROID_AUDIO_DEVICE_STEREO);
        assert_eq!(ANDROID_AUDIO_DEVICE_STEREO.as_raw(), 0);
        assert_eq!(ANDROID_AUDIO_DEVICE_PCM.as_raw(), 1);
        assert_eq!(ANDROID_AUDIO_DEVICE_ENCODED.as_raw(), 2);

        assert_eq!(AndroidAudioDeviceType::from_raw(0), Ok(AndroidAudioDeviceType::Stereo));
        assert_eq!(AndroidAudioDeviceType::from_raw(1), Ok(AndroidAudioDeviceType::Pcm));
        assert_eq!(AndroidAudioDeviceType::from_raw(2), Ok(AndroidAudioDeviceType::Encoded));
        assert!(AndroidAudioDeviceType::from_raw(3).is_err());

        assert_eq!(ANDROID_AUDIO_DEVICE_STEREO.max_channels(), 2);
        assert_eq!(ANDROID_AUDIO_DEVICE_PCM.max_channels(), 8);
        assert_eq!(ANDROID_AUDIO_DEVICE_ENCODED.max_channels(), 8);
    }

    #[test]
    fn test_android_channel_order_table() {
        assert_eq!(ANDROID_CHANNEL_ORDER.len(), 16);
        assert_eq!(ANDROID_CHANNEL_ORDER[0], AOUT_CHAN_LEFT);
        assert_eq!(ANDROID_CHANNEL_ORDER[1], AOUT_CHAN_RIGHT);
        assert_eq!(ANDROID_CHANNEL_ORDER[2], AOUT_CHAN_CENTER);
        assert_eq!(ANDROID_CHANNEL_ORDER[3], AOUT_CHAN_LFE);
        assert_eq!(ANDROID_CHANNEL_ORDER[14], AOUT_CHAN_TOP_FRONT_RIGHT);
        assert_eq!(ANDROID_CHANNEL_ORDER[15], 0);

        let channels = android_channel_order_channels();
        assert_eq!(channels.len(), 15);
        assert!(channels.iter().all(|&ch| ch != 0 && ch.is_power_of_two()));

        // All 15 channel masks must be pairwise distinct.
        let mut combined = 0u32;
        for &ch in channels {
            assert_eq!(combined & ch, 0);
            combined |= ch;
        }
        assert_eq!(combined.count_ones(), 15);
    }

    #[test]
    fn test_aout_stream_host_reports() {
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut stream = AoutStream::with_aout(
            "android_aout_stream",
            Box::new(RecordingHost {
                events: Arc::clone(&events),
            }),
        );
        assert!(stream.has_aout());

        aout_stream_gain_request(&mut stream, 0.75);
        aout_stream_restart_request(&mut stream, true);
        aout_stream_timing_report(&mut stream, VLC_TICK_0 + vlc_tick_from_ms(20), vlc_tick_from_ms(10));
        aout_stream_drained_report(&mut stream);

        let recorded = events.lock().unwrap().clone();
        assert_eq!(
            recorded,
            vec![
                HostEvent::Gain(0.75),
                HostEvent::Restart(true),
                HostEvent::Timing {
                    system_ts: VLC_TICK_0 + vlc_tick_from_ms(20),
                    audio_ts: vlc_tick_from_ms(10),
                },
                HostEvent::Drained,
            ]
        );

        let detached = stream.take_aout();
        assert!(detached.is_some());
        assert!(!stream.has_aout());
        // Calling report helpers without an attached host must be a safe no-op.
        aout_stream_drained_report(&mut stream);
    }

    #[test]
    fn test_aout_stream_ops_and_start_fn() {
        let ops_log = Arc::new(Mutex::new(Vec::new()));

        fn dummy_start(
            s: &mut AoutStream,
            fmt: &mut AudioSampleFormat,
            dev: AndroidAudioDeviceType,
        ) -> VlcResult<()> {
            fmt.i_channels = fmt.i_channels.min(dev.max_channels() as u8);
            fmt.i_format = VlcFourcc::from_bytes(*b"s16l");
            if s.object_name.is_empty() {
                return Err(VlcError::InvalidArg("empty stream name".into()));
            }
            Ok(())
        }

        let start_fn: AoutStreamStartFn = dummy_start;
        let mut stream = AoutStream::new("audiotrack");
        stream.set_ops(Box::new(RecordingOps {
            ops: Arc::clone(&ops_log),
        }));
        assert!(stream.has_ops());

        let mut fmt = AudioSampleFormat {
            i_rate: 48_000,
            i_channels: 6,
            ..AudioSampleFormat::default()
        };
        assert_eq!(start_fn(&mut stream, &mut fmt, AndroidAudioDeviceType::Stereo), Ok(()));
        assert_eq!(fmt.i_channels, 2);
        assert_eq!(fmt.i_format, VlcFourcc::from_bytes(*b"s16l"));

        let ts = VLC_TICK_0 + vlc_tick_from_ms(15);
        stream.play(VlcFrame::new(vec![1, 2, 3, 4]), ts);
        stream.pause(true, ts);
        stream.volume_set(0.5);
        stream.mute_set(false);
        stream.flush();
        stream.drain();
        stream.stop();

        assert_eq!(
            *ops_log.lock().unwrap(),
            vec![
                StreamOp::Play(4, ts),
                StreamOp::Pause(true, ts),
                StreamOp::Volume(0.5),
                StreamOp::Mute(false),
                StreamOp::Flush,
                StreamOp::Drain,
                StreamOp::Stop,
            ]
        );
    }
}
