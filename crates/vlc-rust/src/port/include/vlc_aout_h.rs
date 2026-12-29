//! Pure-Rust port of `videolan/vlc` `include/vlc_aout.h` (audio output interface).
//!
//! Upstream provenance: `videolan/vlc` `include/vlc_aout.h`
//! Copyright (C) 2002-2011 VLC authors and VideoLAN
//! Authors: Christophe Massiot <massiot@via.ecp.fr>
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later) / GPL-2.0-or-later as distributed with VLC.

use crate::prelude::*;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

// ============================================================================
// Timing & Resampling Tolerance Constants
// ============================================================================

/// Buffers which arrive in advance of more than `AOUT_MAX_PREPARE_TIME`
/// will cause the calling thread to sleep.
pub const AOUT_MAX_PREPARE_TIME: VlcTick = vlc_tick_from_sec(2);

/// Buffers which arrive in advance of more than `AOUT_MAX_ADVANCE_TIME`
/// will be considered as bogus and be trashed.
pub const AOUT_MAX_ADVANCE_TIME: VlcTick = AOUT_MAX_PREPARE_TIME + vlc_tick_from_sec(1);

/// Maximum advance of actual audio playback time to coded PTS,
/// above which downsampling will be performed (EBU Recommendation 37).
pub const AOUT_MAX_PTS_ADVANCE: VlcTick = vlc_tick_from_ms(40);

/// Maximum delay of actual audio playback time from coded PTS,
/// above which upsampling will be performed (EBU Recommendation 37).
pub const AOUT_MAX_PTS_DELAY: VlcTick = vlc_tick_from_ms(60);

/// Buffers which arrive after `pts - AOUT_MIN_PREPARE_TIME` will be trashed
/// to avoid too heavy resampling.
pub const AOUT_MIN_PREPARE_TIME: VlcTick = AOUT_MAX_PTS_ADVANCE;

/// Max acceptable resampling (in %).
pub const AOUT_MAX_RESAMPLING: u32 = 10;

// ============================================================================
// Audio Codec FourCCs (from vlc_aout.h & vlc_fourcc.h)
// ============================================================================

pub const VLC_CODEC_SPDIFL: VlcFourcc = VlcFourcc::from_bytes(*b"spdi");
pub const VLC_CODEC_SPDIFB: VlcFourcc = VlcFourcc::from_bytes(*b"spdb");

pub const VLC_CODEC_A52: VlcFourcc = VlcFourcc::from_bytes(*b"a52 ");
pub const VLC_CODEC_EAC3: VlcFourcc = VlcFourcc::from_bytes(*b"eac3");
pub const VLC_CODEC_DTS: VlcFourcc = VlcFourcc::from_bytes(*b"dts ");
pub const VLC_CODEC_DTSHD: VlcFourcc = VlcFourcc::from_bytes(*b"dtsh");
pub const VLC_CODEC_MLP: VlcFourcc = VlcFourcc::from_bytes(*b"mlp ");
pub const VLC_CODEC_TRUEHD: VlcFourcc = VlcFourcc::from_bytes(*b"mlpa");

pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U16N: VlcFourcc = VLC_CODEC_U16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S24N: VlcFourcc = VLC_CODEC_S24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U24N: VlcFourcc = VLC_CODEC_U24B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_U32N: VlcFourcc = VLC_CODEC_U32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

// ============================================================================
// Channel Bitmasks, Modes & Format Structures
// ============================================================================

/// Maximum number of mapped channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// Maximum number of unmapped channels (`INPUT_CHAN_MAX`).
pub const INPUT_CHAN_MAX: usize = 64;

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

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_FRONT: u16 = (AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT) as u16;
pub const AOUT_CHANS_MIDDLE: u16 = (AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT) as u16;
pub const AOUT_CHANS_REAR: u16 = (AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT) as u16;
pub const AOUT_CHANS_CENTER: u16 = (AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER) as u16;
pub const AOUT_CHANS_FRONT_CENTER: u16 =
    (AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER) as u16;

pub const AOUT_CHANS_1_0_1: u16 = (AOUT_CHAN_CENTER | AOUT_CHAN_LFE) as u16;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_3_1: u16 = AOUT_CHANS_3_0 | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_6_0: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: u16 = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: u16 = AOUT_CHANS_7_0 | AOUT_CHAN_REARCENTER as u16;
pub const AOUT_CHANS_8_1: u16 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER as u16;

pub const AOUT_CHANS_4_0_MIDDLE: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_4_1_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_5_0_MIDDLE: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER as u16;
pub const AOUT_CHANS_5_1_MIDDLE: u16 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_6_1_MIDDLE: u16 =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER as u16 | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_6_0_FRONT: u16 = AOUT_CHANS_4_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_6_1_FRONT: u16 = AOUT_CHANS_6_0_FRONT | AOUT_CHAN_LFE as u16;
pub const AOUT_CHANS_7_0_FRONT: u16 = AOUT_CHANS_5_0_MIDDLE | AOUT_CHANS_FRONT_CENTER;
pub const AOUT_CHANS_3_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER as u16;
pub const AOUT_CHANS_3_1_BACK: u16 = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER as u16;
pub const AOUT_CHANS_4_0_BACK: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: u16 = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER as u16;
pub const AOUT_CHANS_6_0_BACK: u16 = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: u16 = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER as u16;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/* Values used for the audio-channels object variable */
pub const AOUT_VAR_CHAN_UNSET: i32 = 0; // must be zero
pub const AOUT_VAR_CHAN_STEREO: i32 = 1;
pub const AOUT_VAR_CHAN_RSTEREO: i32 = 2;
pub const AOUT_VAR_CHAN_LEFT: i32 = 3;
pub const AOUT_VAR_CHAN_RIGHT: i32 = 4;
pub const AOUT_VAR_CHAN_DOLBYS: i32 = 5;
/* deprecated: AOUT_VAR_CHAN_HEADPHONES 6, use AOUT_MIX_MODE_BINAURAL */
pub const AOUT_VAR_CHAN_MONO: i32 = 7;

pub const AOUT_MIX_MODE_UNSET: i32 = 0;
pub const AOUT_MIX_MODE_STEREO: i32 = 1;
pub const AOUT_MIX_MODE_BINAURAL: i32 = 2;
pub const AOUT_MIX_MODE_4_0: i32 = 3;
pub const AOUT_MIX_MODE_5_1: i32 = 4;
pub const AOUT_MIX_MODE_7_1: i32 = 5;

/// Size of a frame for S/PDIF output.
pub const AOUT_SPDIF_SIZE: usize = 6144;

/// Number of samples in an A/52 frame.
pub const A52_FRAME_NB: usize = 1536;

/// Default nominal software/hardware volume scale (`1.0 == 256`).
pub const AOUT_VOLUME_DEFAULT: i32 = 256;

/// Maximum volume scale (`2.0 == 512`).
pub const AOUT_VOLUME_MAX: i32 = 512;

/// Bitmask of physical audio channels (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format description (`audio_sample_format_t` / `audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    /// Audio format FourCC (`i_format`).
    pub i_format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub i_rate: u32,
    /// Physical channel configuration bitfield (`i_physical_channels`).
    pub i_physical_channels: VlcChannelMask,
    /// Channel mode flags (`i_chan_mode`).
    pub i_chan_mode: u16,
    /// Channel type (`channel_type`).
    pub channel_type: AudioChannelType,
    /// Bytes used by one compressed or linear frame (`i_bytes_per_frame`).
    pub i_bytes_per_frame: u32,
    /// Number of sample frames contained in one frame (`i_frame_length`).
    pub i_frame_length: u32,
    /// Bits per sample (`i_bitspersample`).
    pub i_bitspersample: u32,
    /// Block alignment (`i_blockalign`).
    pub i_blockalign: u32,
    /// Number of channels (`i_channels`, <= 32).
    pub i_channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            i_format: VlcFourcc::default(),
            i_rate: 0,
            i_physical_channels: 0,
            i_chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            i_bytes_per_frame: 0,
            i_frame_length: 0,
            i_bitspersample: 0,
            i_blockalign: 0,
            i_channels: 0,
        }
    }
}

/// Viewpoint pose (`vlc_viewpoint_t`) used by spatial audio filters.
#[derive(Debug, Copy, Clone, PartialEq)]
pub struct VlcViewpoint {
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub fov: f32,
}

impl Default for VlcViewpoint {
    fn default() -> Self {
        Self {
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            fov: 80.0,
        }
    }
}

// ============================================================================
// Audio Output Events & State Machine
// ============================================================================

/// Audio output lifecycle state.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioOutputState {
    #[default]
    Stopped,
    Playing,
    Paused,
}

/// Current sink information set by the module from `start()`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct CurrentSinkInfo {
    /// Default `false`, set to `true` if the current sink uses headphones.
    pub headphones: bool,
}

/// Events reported by an audio output module back to the core (`struct vlc_audio_output_events`).
pub trait VlcAudioOutputEvents: Send {
    fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick);
    fn drained_report(&mut self);
    fn volume_report(&mut self, volume: f32);
    fn mute_report(&mut self, mute: bool);
    fn policy_report(&mut self, cork: bool);
    fn device_report(&mut self, id: Option<&str>);
    fn hotplug_report(&mut self, id: &str, name: Option<&str>);
    fn restart_request(&mut self, restart_dec: bool);
    fn gain_request(&mut self, gain: f32) -> VlcResult<()>;
}

/// Default recording implementation of `VlcAudioOutputEvents` useful for cores and tests.
#[derive(Debug, Default)]
pub struct DefaultAudioOutputEvents {
    pub timings: Vec<(VlcTick, VlcTick)>,
    pub drained_count: u64,
    pub last_volume: Option<f32>,
    pub last_mute: Option<bool>,
    pub last_cork: Option<bool>,
    pub current_device: Option<String>,
    pub hotplug_devices: HashMap<String, Option<String>>,
    pub restart_requests: Vec<bool>,
    pub software_gain: f32,
}

impl DefaultAudioOutputEvents {
    pub fn new() -> Self {
        Self {
            software_gain: 1.0,
            ..Self::default()
        }
    }
}

impl VlcAudioOutputEvents for DefaultAudioOutputEvents {
    fn timing_report(&mut self, system_ts: VlcTick, audio_ts: VlcTick) {
        self.timings.push((system_ts, audio_ts));
    }

    fn drained_report(&mut self) {
        self.drained_count += 1;
    }

    fn volume_report(&mut self, volume: f32) {
        self.last_volume = Some(volume);
    }

    fn mute_report(&mut self, mute: bool) {
        self.last_mute = Some(mute);
    }

    fn policy_report(&mut self, cork: bool) {
        self.last_cork = Some(cork);
    }

    fn device_report(&mut self, id: Option<&str>) {
        self.current_device = id.map(str::to_owned);
    }

    fn hotplug_report(&mut self, id: &str, name: Option<&str>) {
        self.hotplug_devices
            .insert(id.to_owned(), name.map(str::to_owned));
    }

    fn restart_request(&mut self, restart_dec: bool) {
        self.restart_requests.push(restart_dec);
    }

    fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
        if gain < 0.0 || !gain.is_finite() {
            return Err(VlcError::InvalidArg("gain must be finite and non-negative".into()));
        }
        self.software_gain = gain;
        Ok(())
    }
}

/// Callback interface implemented by an audio output module (`struct audio_output` callbacks).
pub trait AudioOutputBackend: Send {
    /// Starts a new stream (mandatory).
    fn start(&mut self, fmt: &mut AudioSampleFormat, sink_info: &mut CurrentSinkInfo) -> VlcResult<()>;

    /// Stops the existing stream (mandatory).
    fn stop(&mut self);

    /// Queues a block of samples for playback (mandatory).
    fn play(&mut self, block: &VlcFrame, date: VlcTick);

    /// Pauses or resumes playback (optional; returns `Err(VlcError::Unsupported(_))` if unsupported).
    fn pause(&mut self, _pause: bool, _date: VlcTick) -> VlcResult<()> {
        Err(VlcError::Unsupported("pause not implemented by backend".into()))
    }

    /// Flushes the playback buffers (mandatory).
    fn flush(&mut self);

    /// Drains the playback buffers asynchronously (optional).
    fn drain(&mut self) -> VlcResult<()> {
        Err(VlcError::Unsupported("async drain not implemented by backend".into()))
    }

    /// Changes playback volume (`0.0 = mute, 1.0 = nominal`).
    fn volume_set(&mut self, _volume: f32) -> VlcResult<()> {
        Err(VlcError::Unsupported("volume control not implemented".into()))
    }

    /// Changes muting.
    fn mute_set(&mut self, _mute: bool) -> VlcResult<()> {
        Err(VlcError::Unsupported("mute control not implemented".into()))
    }

    /// Selects an audio output device (`None` selects the default device).
    fn device_select(&mut self, _id: Option<&str>) -> VlcResult<()> {
        Err(VlcError::Unsupported("device selection not implemented".into()))
    }

    /// Lists available audio output devices `(id, description)`.
    fn devices_list(&self) -> VlcResult<Vec<(String, String)>> {
        Err(VlcError::Unsupported("device enumeration not implemented".into()))
    }
}

/// Audio output object (`struct audio_output` / `audio_output_t`) managing lifecycle,
/// controls, filters string, and event reporting.
pub struct AudioOutput<B: AudioOutputBackend, E: VlcAudioOutputEvents> {
    pub backend: B,
    pub events: E,
    pub current_sink_info: CurrentSinkInfo,
    state: AudioOutputState,
    volume: f32,
    volume_defined: bool,
    mute: Option<bool>,
    selected_device: Option<String>,
    audio_filter: String,
}

impl<B: AudioOutputBackend, E: VlcAudioOutputEvents> AudioOutput<B, E> {
    /// Creates a new `AudioOutput` in `AudioOutputState::Stopped`.
    pub fn new(backend: B, events: E) -> Self {
        Self {
            backend,
            events,
            current_sink_info: CurrentSinkInfo::default(),
            state: AudioOutputState::Stopped,
            volume: -1.0,
            volume_defined: false,
            mute: None,
            selected_device: None,
            audio_filter: String::new(),
        }
    }

    pub fn state(&self) -> AudioOutputState {
        self.state
    }

    pub fn audio_filter_chain(&self) -> &str {
        &self.audio_filter
    }

    /// Moves from `Stopped` to `Playing` via `backend.start()`.
    pub fn start(&mut self, fmt: &mut AudioSampleFormat) -> VlcResult<()> {
        if self.state != AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("audio output is not in stopped state".into()));
        }
        self.current_sink_info = CurrentSinkInfo::default();
        self.backend.start(fmt, &mut self.current_sink_info)?;
        self.state = AudioOutputState::Playing;
        Ok(())
    }

    /// Moves from `Playing` or `Paused` back to `Stopped` via `backend.stop()`.
    pub fn stop(&mut self) -> VlcResult<()> {
        if self.state == AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("audio output is already stopped".into()));
        }
        self.backend.stop();
        self.state = AudioOutputState::Stopped;
        Ok(())
    }

    /// Queues a frame of audio samples for playback. Cannot be called in `Stopped` state.
    pub fn play(&mut self, block: &VlcFrame, date: VlcTick) -> VlcResult<()> {
        if self.state == AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("cannot play while stopped".into()));
        }
        self.backend.play(block, date);
        Ok(())
    }

    /// Pauses or resumes playback. If the backend does not support pause, flushes as VLC core does.
    pub fn pause(&mut self, paused: bool, date: VlcTick) -> VlcResult<()> {
        if self.state == AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("cannot pause while stopped".into()));
        }
        match self.backend.pause(paused, date) {
            Ok(()) => {
                self.state = if paused {
                    AudioOutputState::Paused
                } else {
                    AudioOutputState::Playing
                };
                Ok(())
            }
            Err(VlcError::Unsupported(_)) => {
                if paused {
                    self.backend.flush();
                    self.state = AudioOutputState::Paused;
                } else {
                    self.state = AudioOutputState::Playing;
                }
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    /// Flushes the playback buffers. Cannot be called in `Stopped` state.
    pub fn flush(&mut self) -> VlcResult<()> {
        if self.state == AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("cannot flush while stopped".into()));
        }
        self.backend.flush();
        Ok(())
    }

    /// Drains the playback buffers asynchronously. Falls back to `drained_report` if synchronous.
    pub fn drain(&mut self) -> VlcResult<()> {
        if self.state == AudioOutputState::Stopped {
            return Err(VlcError::InvalidArg("cannot drain while stopped".into()));
        }
        match self.backend.drain() {
            Ok(()) => Ok(()),
            Err(VlcError::Unsupported(_)) => {
                self.events.drained_report();
                Ok(())
            }
            Err(e) => Err(e),
        }
    }

    // ---- Event wrappers matching aout_*Report / aout_*Request ----

    pub fn timing_report(&mut self, system_ts: VlcTick, audio_pts: VlcTick) {
        self.events.timing_report(system_ts, audio_pts);
    }

    pub fn drained_report(&mut self) {
        self.events.drained_report();
    }

    pub fn volume_report(&mut self, volume: f32) {
        if volume >= 0.0 && volume.is_finite() {
            self.volume = volume;
            self.volume_defined = true;
        }
        self.events.volume_report(volume);
    }

    pub fn mute_report(&mut self, mute: bool) {
        self.mute = Some(mute);
        self.events.mute_report(mute);
    }

    pub fn policy_report(&mut self, cork: bool) {
        self.events.policy_report(cork);
    }

    pub fn device_report(&mut self, id: Option<&str>) {
        self.selected_device = id.map(str::to_owned);
        self.events.device_report(id);
    }

    pub fn hotplug_report(&mut self, id: &str, name: Option<&str>) {
        self.events.hotplug_report(id, name);
    }

    pub fn gain_request(&mut self, gain: f32) -> VlcResult<()> {
        self.events.gain_request(gain)
    }

    pub fn restart_request(&mut self, restart_dec: bool) {
        self.events.restart_request(restart_dec);
    }

    // ---- Public control API matching aout_Volume*, aout_Mute*, aout_Device*, aout_EnableFilter ----

    /// Gets the volume of the audio output stream (independent of mute).
    /// Returns a strictly negative value (`-1.0`) if undefined.
    pub fn volume_get(&self) -> f32 {
        if self.volume_defined { self.volume } else { -1.0 }
    }

    /// Sets the volume of the audio output stream without changing mute status.
    pub fn volume_set(&mut self, volume: f32) -> VlcResult<()> {
        if volume < 0.0 || !volume.is_finite() {
            return Err(VlcError::InvalidArg("volume must be finite and >= 0".into()));
        }
        self.backend.volume_set(volume)?;
        self.volume = volume;
        self.volume_defined = true;
        Ok(())
    }

    /// Adjusts the volume by `value` steps (scaled relative to `AOUT_VOLUME_DEFAULT`).
    pub fn volume_update(&mut self, value: i32) -> VlcResult<f32> {
        let current = if self.volume_defined { self.volume } else { 1.0 };
        let max_vol = AOUT_VOLUME_MAX as f32 / AOUT_VOLUME_DEFAULT as f32;
        let delta = value as f32 / AOUT_VOLUME_DEFAULT as f32;
        let next = (current + delta).clamp(0.0, max_vol);
        self.volume_set(next)?;
        Ok(next)
    }

    /// Gets the audio output stream mute flag (`Some(false)` = unmuted, `Some(true)` = muted,
    /// `None` = undefined).
    pub fn mute_get(&self) -> Option<bool> {
        self.mute
    }

    /// Sets the audio output stream mute flag.
    pub fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
        self.backend.mute_set(mute)?;
        self.mute = Some(mute);
        Ok(())
    }

    /// Gets the currently selected device ID.
    pub fn device_get(&self) -> Option<&str> {
        self.selected_device.as_deref()
    }

    /// Selects an audio output device (`None` selects the default device).
    pub fn device_set(&mut self, id: Option<&str>) -> VlcResult<()> {
        self.backend.device_select(id)?;
        self.selected_device = id.map(str::to_owned);
        Ok(())
    }

    /// Enumerates possible audio output devices `(ids, names)`.
    pub fn devices_list(&self) -> VlcResult<(Vec<String>, Vec<String>)> {
        let devs = self.backend.devices_list()?;
        let (ids, names): (Vec<_>, Vec<_>) = devs.into_iter().unzip();
        Ok((ids, names))
    }

    /// Enables or disables an audio filter in the `"audio-filter"` list.
    pub fn enable_filter(&mut self, name: &str, add: bool) -> VlcResult<()> {
        let updated = aout_enable_filter_string(&self.audio_filter, name, add)?;
        self.audio_filter = updated;
        Ok(())
    }
}

/// Pure helper implementing `aout_EnableFilter` list insertion/removal semantics.
pub fn aout_enable_filter_string(current: &str, name: &str, add: bool) -> VlcResult<String> {
    if name.is_empty() {
        return Err(VlcError::InvalidArg("filter name cannot be empty".into()));
    }

    let mut filters: Vec<&str> = current.split(':').filter(|s| !s.is_empty()).collect();
    let present = filters.iter().any(|&f| f == name);
    if present == add {
        return Err(VlcError::Generic(if add {
            format!("filter '{name}' already enabled")
        } else {
            format!("filter '{name}' not enabled")
        }));
    }

    if add {
        let order = filter_order(name);
        let pos = filters
            .iter()
            .position(|&f| filter_order(f) > order)
            .unwrap_or(filters.len());
        filters.insert(pos, name);
    } else {
        filters.retain(|&f| f != name);
    }

    Ok(filters.join(":"))
}

fn filter_order(name: &str) -> i32 {
    if name == "equalizer" {
        0
    } else {
        i32::MAX
    }
}

// ============================================================================
// Audio Format & Channel Ordering Helpers
// ============================================================================

/// Audio channel order expected by VLC (`pi_vlc_chan_order_wg4`, 0-terminated).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; AOUT_CHAN_MAX + 1] = [
    AOUT_CHAN_LEFT,
    AOUT_CHAN_RIGHT,
    AOUT_CHAN_MIDDLELEFT,
    AOUT_CHAN_MIDDLERIGHT,
    AOUT_CHAN_REARLEFT,
    AOUT_CHAN_REARRIGHT,
    AOUT_CHAN_REARCENTER,
    AOUT_CHAN_FRONT_LEFT_CENTER,
    AOUT_CHAN_FRONT_RIGHT_CENTER,
    AOUT_CHAN_CENTER,
    AOUT_CHAN_LFE,
    AOUT_CHAN_TOP_CENTER,
    AOUT_CHAN_TOP_FRONT_CENTER,
    AOUT_CHAN_TOP_FRONT_LEFT,
    AOUT_CHAN_TOP_FRONT_RIGHT,
    0,
];

/// Channel order in `WAVEFORMATEXTENSIBLE` related formats expressed as VLC channels,
/// 0-terminated (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u32; AOUT_CHAN_MAX + 1] = [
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

/// Equivalent to `AOUT_FMTS_SIMILAR(first, second)`.
#[inline]
pub fn aout_fmts_similar(first: &AudioSampleFormat, second: &AudioSampleFormat) -> bool {
    first.i_rate == second.i_rate
        && first.channel_type == second.channel_type
        && first.i_physical_channels == second.i_physical_channels
        && first.i_chan_mode == second.i_chan_mode
}

/// Equivalent to `AOUT_FMTS_IDENTICAL(first, second)`.
#[inline]
pub fn aout_fmts_identical(first: &AudioSampleFormat, second: &AudioSampleFormat) -> bool {
    first.i_format == second.i_format && aout_fmts_similar(first, second)
}

/// Equivalent to `AOUT_FMT_LINEAR(fmt)`.
#[inline]
pub fn aout_fmt_linear(fmt: &AudioSampleFormat) -> bool {
    aout_bits_per_sample(fmt.i_format) != 0
}

/// Equivalent to `AOUT_FMT_SPDIF(fmt)`.
#[inline]
pub fn aout_fmt_spdif(fmt: &AudioSampleFormat) -> bool {
    matches!(
        fmt.i_format,
        VLC_CODEC_SPDIFL | VLC_CODEC_SPDIFB | VLC_CODEC_A52 | VLC_CODEC_DTS
    )
}

/// Equivalent to `AOUT_FMT_HDMI(fmt)`.
#[inline]
pub fn aout_fmt_hdmi(fmt: &AudioSampleFormat) -> bool {
    matches!(
        fmt.i_format,
        VLC_CODEC_EAC3 | VLC_CODEC_DTSHD | VLC_CODEC_TRUEHD | VLC_CODEC_MLP
    )
}

/// Equivalent to `aout_FormatNbChannels`.
#[inline]
pub const fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

/// Returns the number of bits per sample for linear/PCM formats, or `0` for compressed formats
/// (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    match format {
        VLC_CODEC_U8 | VLC_CODEC_S8 | VLC_CODEC_ALAW | VLC_CODEC_MULAW => 8,
        VLC_CODEC_U16L | VLC_CODEC_S16L | VLC_CODEC_U16B | VLC_CODEC_S16B => 16,
        VLC_CODEC_U24L | VLC_CODEC_S24L | VLC_CODEC_U24B | VLC_CODEC_S24B => 24,
        VLC_CODEC_S24L32
        | VLC_CODEC_S24B32
        | VLC_CODEC_U32L
        | VLC_CODEC_U32B
        | VLC_CODEC_S32L
        | VLC_CODEC_S32B
        | VLC_CODEC_F32L
        | VLC_CODEC_F32B => 32,
        VLC_CODEC_F64L | VLC_CODEC_F64B => 64,
        _ => 0,
    }
}

/// Computes `i_channels`, `i_bitspersample`, `i_bytes_per_frame`, and `i_frame_length`
/// (`aout_FormatPrepare`).
pub fn aout_format_prepare(format: &mut AudioSampleFormat) {
    let channels = aout_format_nb_channels(format);
    if channels > 0 {
        format.i_channels = channels as u8;
    }
    format.i_bitspersample = aout_bits_per_sample(format.i_format);
    if format.i_bitspersample > 0 {
        format.i_bytes_per_frame = (format.i_bitspersample / 8) * (format.i_channels as u32);
        format.i_frame_length = 1;
    }
}

/// Returns a human-readable channel layout description (`aout_FormatPrintChannels`).
pub fn aout_format_print_channels(format: &AudioSampleFormat) -> &'static str {
    if format.channel_type == AudioChannelType::Ambisonics {
        return "Ambisonics";
    }

    match format.i_physical_channels {
        x if x == AOUT_CHAN_LEFT as u16 => "Left",
        x if x == AOUT_CHAN_RIGHT as u16 => "Right",
        x if x == AOUT_CHAN_CENTER as u16 => "Mono",
        AOUT_CHANS_STEREO => {
            if (format.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby"
            } else if (format.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
                "Dual-mono"
            } else {
                "Stereo"
            }
        }
        AOUT_CHANS_3_0 => "3F",
        AOUT_CHANS_3_0_BACK => "2F1R",
        AOUT_CHANS_4_0_BACK => "3F1R",
        AOUT_CHANS_4_0 => "2F2R",
        AOUT_CHANS_4_0_MIDDLE => "2F2M",
        AOUT_CHANS_5_0 => "3F2R",
        AOUT_CHANS_5_0_MIDDLE => "3F2M",
        AOUT_CHANS_1_0_1 => "Mono/LFE",
        AOUT_CHANS_2_1 => {
            if (format.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby/LFE"
            } else if (format.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
                "Dual-mono/LFE"
            } else {
                "Stereo/LFE"
            }
        }
        AOUT_CHANS_3_1 => "3F/LFE",
        AOUT_CHANS_3_1_BACK => "2F1R/LFE",
        AOUT_CHANS_4_1_BACK => "3F1R/LFE",
        AOUT_CHANS_4_1 => "2F2R/LFE",
        AOUT_CHANS_4_1_MIDDLE => "2F2M/LFE",
        AOUT_CHANS_5_1 => "3F2R/LFE",
        AOUT_CHANS_6_0_BACK => "3F3R",
        AOUT_CHANS_6_1_BACK => "3F3R/LFE",
        AOUT_CHANS_5_1_MIDDLE => "3F2M/LFE",
        AOUT_CHANS_6_0 => "2F2M2R",
        AOUT_CHANS_7_0 => "3F2M2R",
        AOUT_CHANS_7_1 => "3F2M2R/LFE",
        AOUT_CHANS_6_1_MIDDLE => "3F2M1R/LFE",
        AOUT_CHANS_8_0 => "3F2M3R",
        AOUT_CHANS_8_1 => "3F2M3R/LFE",
        _ => "Unknown-chan-mask",
    }
}

/// Formats an audio sample format in human-readable form (`aout_FormatPrint`).
pub fn aout_format_print(label: &str, format: &AudioSampleFormat) -> String {
    format!(
        "{label} '{}' {} Hz {} frame={} samples/{} bytes",
        format.i_format,
        format.i_rate,
        aout_format_print_channels(format),
        format.i_frame_length,
        format.i_bytes_per_frame,
    )
}

/// Computes the reordering table needed to convert from `chans_in` to `chans_out`.
///
/// Passing `None` for either order selects `PI_VLC_CHAN_ORDER_WG4`.
/// Returns the number of channels if reordering is required, or `0` if identity/impossible.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[u32]>,
    chans_out: Option<&[u32]>,
    mask_in_out: u32,
    table: &mut [u8],
) -> usize {
    let in_order = chans_in.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let out_order = chans_out.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let mut channels = 0usize;

    for &chan in in_order {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }

        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in out_order {
            if out_chan == 0 {
                break;
            }
            if out_chan == chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found || channels >= table.len() {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    if (0..channels).any(|i| table[i] as usize != i) {
        channels
    } else {
        0
    }
}

/// Reorders interleaved audio samples in place according to `chans_table`
/// (`aout_ChannelReorder`).
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8],
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    if buf.is_empty() {
        return Ok(());
    }
    let ch = channels as usize;
    if ch == 0 || chans_table.len() < ch {
        return Err(VlcError::InvalidArg("invalid channel count or table".into()));
    }
    for &dst_idx in &chans_table[..ch] {
        if dst_idx as usize >= ch {
            return Err(VlcError::InvalidArg("channel table index out of range".into()));
        }
    }

    let sample_bytes = (aout_bits_per_sample(fourcc) / 8) as usize;
    if sample_bytes == 0 {
        return Err(VlcError::Unsupported(format!(
            "cannot reorder non-linear format {fourcc}"
        )));
    }
    let frame_bytes = sample_bytes * ch;
    if buf.len() % frame_bytes != 0 {
        return Err(VlcError::InvalidArg(
            "buffer byte length is not a multiple of frame size".into(),
        ));
    }

    let mut tmp = vec![0u8; frame_bytes];
    for frame in buf.chunks_exact_mut(frame_bytes) {
        for j in 0..ch {
            let dst = chans_table[j] as usize;
            let src_off = j * sample_bytes;
            let dst_off = dst * sample_bytes;
            tmp[dst_off..dst_off + sample_bytes]
                .copy_from_slice(&frame[src_off..src_off + sample_bytes]);
        }
        frame.copy_from_slice(&tmp);
    }

    Ok(())
}

/// Computes extraction mapping from `order_src` into `order_dst` (`aout_CheckChannelExtraction`).
///
/// Returns `true` if channel extraction is required (`aout_channel_extract` must be called).
pub fn aout_check_channel_extraction(
    selection: &mut [i32],
    layout: &mut u32,
    out_channels: &mut usize,
    order_dst: Option<&[u32]>,
    order_src: &[u32],
    src_channels: usize,
) -> bool {
    let dst = order_dst.unwrap_or(&PI_VLC_CHAN_ORDER_WG4);
    let max_dst = dst.len().min(AOUT_CHAN_MAX);
    let count = src_channels.min(order_src.len());

    let mut seen_layout: u32 = 0;
    let mut i_out = 0usize;
    let mut indices = [0usize; AOUT_CHAN_MAX];

    for i in 0..count {
        let ch = order_src[i];
        if ch == 0 || (seen_layout & ch) != 0 {
            continue;
        }
        for &d in &dst[..max_dst] {
            if d == 0 {
                break;
            }
            if d == ch && i_out < AOUT_CHAN_MAX {
                indices[i_out] = i;
                i_out += 1;
                seen_layout |= ch;
                break;
            }
        }
    }

    let mut j = 0usize;
    for &d in &dst[..max_dst] {
        if d == 0 {
            break;
        }
        for &idx in &indices[..i_out] {
            if d == order_src[idx] {
                if j < selection.len() {
                    selection[j] = idx as i32;
                }
                j += 1;
                break;
            }
        }
    }

    *layout = seen_layout;
    *out_channels = i_out;

    for i in 0..i_out {
        if i >= selection.len() || selection[i] != i as i32 {
            return true;
        }
    }
    i_out != src_channels
}

/// Extracts selected channels from `src` into `dst` (`aout_ChannelExtract`).
///
/// Only 8, 16, 32, and 64 bits per sample are supported.
pub fn aout_channel_extract(
    dst: &mut [u8],
    dst_channels: usize,
    src: &[u8],
    src_channels: usize,
    sample_count: usize,
    selection: &[i32],
    bits_per_sample: u32,
) -> VlcResult<()> {
    let sample_bytes = match bits_per_sample {
        8 => 1,
        16 => 2,
        32 => 4,
        64 => 8,
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported bits_per_sample {bits_per_sample} for channel extract"
            )));
        }
    };

    if selection.len() < dst_channels {
        return Err(VlcError::InvalidArg("selection slice shorter than dst_channels".into()));
    }
    let needed_src = sample_count
        .checked_mul(src_channels)
        .and_then(|n| n.checked_mul(sample_bytes))
        .ok_or_else(|| VlcError::InvalidArg("source size overflow".into()))?;
    let needed_dst = sample_count
        .checked_mul(dst_channels)
        .and_then(|n| n.checked_mul(sample_bytes))
        .ok_or_else(|| VlcError::InvalidArg("destination size overflow".into()))?;
    if src.len() < needed_src || dst.len() < needed_dst {
        return Err(VlcError::InvalidArg("buffer too small for channel extract".into()));
    }
    for &sel in &selection[..dst_channels] {
        if sel < 0 || (sel as usize) >= src_channels {
            return Err(VlcError::InvalidArg("selection index out of bounds".into()));
        }
    }

    let src_stride = src_channels * sample_bytes;
    let dst_stride = dst_channels * sample_bytes;

    for i in 0..sample_count {
        let src_frame = &src[i * src_stride..(i + 1) * src_stride];
        let dst_frame = &mut dst[i * dst_stride..(i + 1) * dst_stride];
        for (j, &sel) in selection[..dst_channels].iter().enumerate() {
            let s_off = (sel as usize) * sample_bytes;
            let d_off = j * sample_bytes;
            dst_frame[d_off..d_off + sample_bytes]
                .copy_from_slice(&src_frame[s_off..s_off + sample_bytes]);
        }
    }

    Ok(())
}

/// Interleaves planar audio buffers `planes` into `dst` (`aout_Interleave`).
pub fn aout_interleave(
    dst: &mut [u8],
    planes: &[&[u8]],
    samples: usize,
    channels: usize,
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    let sample_bytes = match fourcc {
        VLC_CODEC_U8 => 1,
        VLC_CODEC_S16N => 2,
        VLC_CODEC_FL32 | VLC_CODEC_S32N => 4,
        VLC_CODEC_FL64 => 8,
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported fourcc {fourcc} for interleave"
            )));
        }
    };

    if planes.len() < channels {
        return Err(VlcError::InvalidArg("not enough planes for channel count".into()));
    }
    let plane_bytes = samples * sample_bytes;
    let total_bytes = plane_bytes * channels;
    if dst.len() < total_bytes {
        return Err(VlcError::InvalidArg("destination buffer too small".into()));
    }
    for &plane in &planes[..channels] {
        if plane.len() < plane_bytes {
            return Err(VlcError::InvalidArg("source plane buffer too small".into()));
        }
    }

    let frame_bytes = channels * sample_bytes;
    for (ch, &plane) in planes[..channels].iter().enumerate() {
        for j in 0..samples {
            let s_off = j * sample_bytes;
            let d_off = j * frame_bytes + ch * sample_bytes;
            dst[d_off..d_off + sample_bytes].copy_from_slice(&plane[s_off..s_off + sample_bytes]);
        }
    }

    Ok(())
}

/// Deinterleaves interleaved audio buffer `src` into sequential planar storage `dst`
/// (`aout_Deinterleave`).
pub fn aout_deinterleave(
    dst: &mut [u8],
    src: &[u8],
    samples: usize,
    channels: usize,
    fourcc: VlcFourcc,
) -> VlcResult<()> {
    let sample_bytes = match fourcc {
        VLC_CODEC_U8 => 1,
        VLC_CODEC_S16N => 2,
        VLC_CODEC_FL32 | VLC_CODEC_S32N => 4,
        VLC_CODEC_FL64 => 8,
        _ => {
            return Err(VlcError::Unsupported(format!(
                "unsupported fourcc {fourcc} for deinterleave"
            )));
        }
    };

    let total_bytes = samples * channels * sample_bytes;
    if src.len() < total_bytes || dst.len() < total_bytes {
        return Err(VlcError::InvalidArg("buffer too small for deinterleave".into()));
    }

    let frame_bytes = channels * sample_bytes;
    let plane_bytes = samples * sample_bytes;
    for ch in 0..channels {
        let plane_off = ch * plane_bytes;
        for j in 0..samples {
            let s_off = j * frame_bytes + ch * sample_bytes;
            let d_off = plane_off + j * sample_bytes;
            dst[d_off..d_off + sample_bytes].copy_from_slice(&src[s_off..s_off + sample_bytes]);
        }
    }

    Ok(())
}

// ============================================================================
// Audio Filters API
// ============================================================================

/// Channel index enum (`vlc_chan_order_idx_t`).
#[repr(i32)]
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum VlcChanOrderIdx {
    Disable = -1,
    Left = 0,
    Right = 1,
    MiddleLeft = 2,
    MiddleRight = 3,
    RearLeft = 4,
    RearRight = 5,
    RearCenter = 6,
    Center = 7,
    Lfe = 8,
    FrontLeftCenter = 9,
    FrontRightCenter = 10,
    TopCenter = 11,
    TopFrontCenter = 12,
    TopFrontLeft = 13,
    TopFrontRight = 14,
}

pub const AOUT_CHANIDX_MAX: usize = AOUT_CHAN_MAX;

/// Default identity channel remap (`AOUT_CHAN_REMAP_INIT`).
pub const AOUT_CHAN_REMAP_INIT: [i32; AOUT_CHANIDX_MAX] = [
    VlcChanOrderIdx::Left as i32,
    VlcChanOrderIdx::Right as i32,
    VlcChanOrderIdx::MiddleLeft as i32,
    VlcChanOrderIdx::MiddleRight as i32,
    VlcChanOrderIdx::RearLeft as i32,
    VlcChanOrderIdx::RearRight as i32,
    VlcChanOrderIdx::RearCenter as i32,
    VlcChanOrderIdx::Center as i32,
    VlcChanOrderIdx::Lfe as i32,
    VlcChanOrderIdx::FrontLeftCenter as i32,
    VlcChanOrderIdx::FrontRightCenter as i32,
    VlcChanOrderIdx::TopCenter as i32,
    VlcChanOrderIdx::TopFrontCenter as i32,
    VlcChanOrderIdx::TopFrontLeft as i32,
    VlcChanOrderIdx::TopFrontRight as i32,
];

/// Configuration for `aout_FiltersNew` (`aout_filters_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutFiltersCfg {
    /// If the remap order differs from WG4 order, a remap audio filter is inserted.
    pub remap: [i32; AOUT_CHANIDX_MAX],
    /// If `true`, a filter will be inserted to add a headphones/binauralizer effect.
    pub headphones: bool,
}

impl Default for AoutFiltersCfg {
    fn default() -> Self {
        Self {
            remap: AOUT_CHAN_REMAP_INIT,
            headphones: false,
        }
    }
}

/// Constant initializer matching `AOUT_FILTERS_CFG_INIT`.
pub const AOUT_FILTERS_CFG_INIT: AoutFiltersCfg = AoutFiltersCfg {
    remap: AOUT_CHAN_REMAP_INIT,
    headphones: false,
};

/// Audio filter chain handle (`aout_filters_t`).
#[derive(Debug, Clone)]
pub struct AoutFilters {
    pub input_format: AudioSampleFormat,
    pub output_format: AudioSampleFormat,
    pub cfg: AoutFiltersCfg,
    pub resampling_adjust_hz: i32,
    pub viewpoint: VlcViewpoint,
    pub needs_remap: bool,
    queued_frames: Vec<VlcFrame>,
}

impl AoutFilters {
    /// Equivalent to `aout_FiltersNew`.
    pub fn new(
        input_format: AudioSampleFormat,
        output_format: AudioSampleFormat,
        cfg: AoutFiltersCfg,
    ) -> VlcResult<Self> {
        let needs_remap = cfg.remap != AOUT_CHAN_REMAP_INIT;
        Ok(Self {
            input_format,
            output_format,
            cfg,
            resampling_adjust_hz: 0,
            viewpoint: VlcViewpoint::default(),
            needs_remap,
            queued_frames: Vec::new(),
        })
    }

    /// Equivalent to `aout_FiltersAdjustResampling`.
    pub fn adjust_resampling(&mut self, adjust: i32) -> bool {
        let max_delta =
            ((self.input_format.i_rate as i64 * AOUT_MAX_RESAMPLING as i64) / 100) as i32;
        let clamped = if max_delta > 0 {
            adjust.clamp(-max_delta, max_delta)
        } else {
            adjust
        };
        let changed = clamped != self.resampling_adjust_hz;
        self.resampling_adjust_hz = clamped;
        changed
    }

    /// Equivalent to `aout_FiltersPlay`.
    pub fn play(&mut self, block: VlcFrame, _rate: f32) -> Option<VlcFrame> {
        Some(block)
    }

    /// Equivalent to `aout_FiltersDrain`.
    pub fn drain(&mut self) -> Option<VlcFrame> {
        if self.queued_frames.is_empty() {
            None
        } else {
            Some(self.queued_frames.remove(0))
        }
    }

    /// Equivalent to `aout_FiltersFlush`.
    pub fn flush(&mut self) {
        self.queued_frames.clear();
        self.resampling_adjust_hz = 0;
    }

    /// Equivalent to `aout_FiltersChangeViewpoint`.
    pub fn change_viewpoint(&mut self, vp: VlcViewpoint) {
        self.viewpoint = vp;
    }
}

// ============================================================================
// Audio Meter API
// ============================================================================

/// Audio loudness measurement (`struct vlc_audio_loudness`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct VlcAudioLoudness {
    /// Momentary loudness (last 400 ms), in LUFS.
    pub loudness_momentary: f64,
    /// Short term loudness (last 3 seconds), in LUFS.
    pub loudness_shortterm: f64,
    /// Integrated loudness (global), in LUFS.
    pub loudness_integrated: f64,
    /// Loudness range, in LU.
    pub loudness_range: f64,
    /// True Peak, in dBTP.
    pub truepeak: f64,
}

/// Audio meter callback (`struct vlc_audio_meter_cbs`).
pub trait VlcAudioMeterCbs: Send {
    /// Called when new loudness measurements are available.
    fn on_loudness(&mut self, date: VlcTick, loudness: &VlcAudioLoudness);
}

/// Audio meter plugin owner (`struct vlc_audio_meter_plugin_owner`).
pub struct VlcAudioMeterPluginOwner {
    pub cbs: Box<dyn VlcAudioMeterCbs>,
}

/// Opaque audio meter plugin handle (`vlc_audio_meter_plugin`).
pub struct VlcAudioMeterPlugin {
    pub id: u64,
    pub chain: String,
    pub owner: VlcAudioMeterPluginOwner,
    pub active: bool,
}

/// Audio meter structure (`struct vlc_audio_meter`).
pub struct VlcAudioMeter {
    inner: Arc<Mutex<AudioMeterInner>>,
}

struct AudioMeterInner {
    fmt: Option<AudioSampleFormat>,
    next_id: u64,
    plugins: Vec<VlcAudioMeterPlugin>,
    integrated_energy_sum: f64,
    integrated_block_count: u64,
}

impl Default for VlcAudioMeter {
    fn default() -> Self {
        Self::new()
    }
}

impl VlcAudioMeter {
    /// Initializes the audio meter structure (`vlc_audio_meter_Init`).
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(AudioMeterInner {
                fmt: None,
                next_id: 1,
                plugins: Vec::new(),
                integrated_energy_sum: 0.0,
                integrated_block_count: 0,
            })),
        }
    }

    /// Destroys and clears all registered meter plugins (`vlc_audio_meter_Destroy`).
    pub fn destroy(&self) {
        if let Ok(mut guard) = self.inner.lock() {
            guard.plugins.clear();
            guard.fmt = None;
            guard.integrated_energy_sum = 0.0;
            guard.integrated_block_count = 0;
        }
    }

    /// Sets or resets the audio format (`vlc_audio_meter_Reset`).
    pub fn reset(&self, fmt: Option<AudioSampleFormat>) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".into()))?;
        let active = fmt.is_some();
        guard.fmt = fmt;
        guard.integrated_energy_sum = 0.0;
        guard.integrated_block_count = 0;
        for plugin in &mut guard.plugins {
            plugin.active = active;
        }
        Ok(())
    }

    /// Adds an audio meter plugin (`vlc_audio_meter_AddPlugin`), returning its plugin ID.
    pub fn add_plugin(
        &self,
        chain: &str,
        owner: VlcAudioMeterPluginOwner,
    ) -> VlcResult<u64> {
        if chain.is_empty() {
            return Err(VlcError::InvalidArg("meter chain cannot be empty".into()));
        }
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".into()))?;
        let id = guard.next_id;
        guard.next_id += 1;
        let active = guard.fmt.is_some();
        guard.plugins.push(VlcAudioMeterPlugin {
            id,
            chain: chain.to_owned(),
            owner,
            active,
        });
        Ok(id)
    }

    /// Removes an audio meter plugin (`vlc_audio_meter_RemovePlugin`).
    pub fn remove_plugin(&self, plugin_id: u64) -> bool {
        if let Ok(mut guard) = self.inner.lock() {
            let before = guard.plugins.len();
            guard.plugins.retain(|p| p.id != plugin_id);
            guard.plugins.len() != before
        } else {
            false
        }
    }

    /// Processes an audio block and triggers registered callbacks (`vlc_audio_meter_Process`).
    pub fn process(&self, block: &VlcFrame, date: VlcTick) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".into()))?;
        let fmt = match guard.fmt.as_ref() {
            Some(f) => f.clone(),
            None => return Ok(()),
        };

        let loudness = compute_block_loudness(&fmt, block, &mut guard);
        for plugin in &mut guard.plugins {
            if plugin.active {
                plugin.owner.cbs.on_loudness(date, &loudness);
            }
        }
        Ok(())
    }

    /// Flushes all audio meter plugins (`vlc_audio_meter_Flush`).
    pub fn flush(&self) -> VlcResult<()> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| VlcError::Generic("audio meter lock poisoned".into()))?;
        guard.integrated_energy_sum = 0.0;
        guard.integrated_block_count = 0;
        let silent = VlcAudioLoudness {
            loudness_momentary: -70.0,
            loudness_shortterm: -70.0,
            loudness_integrated: -70.0,
            loudness_range: 0.0,
            truepeak: f64::NEG_INFINITY,
        };
        for plugin in &mut guard.plugins {
            if plugin.active {
                plugin.owner.cbs.on_loudness(VLC_TICK_INVALID, &silent);
            }
        }
        Ok(())
    }
}

fn compute_block_loudness(
    fmt: &AudioSampleFormat,
    block: &VlcFrame,
    state: &mut AudioMeterInner,
) -> VlcAudioLoudness {
    let mut sum_sq = 0.0f64;
    let mut peak = 0.0f64;
    let mut sample_count = 0usize;

    if fmt.i_format == VLC_CODEC_FL32 {
        for chunk in block.data.chunks_exact(4) {
            let v = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64;
            let abs = v.abs();
            if abs > peak {
                peak = abs;
            }
            sum_sq += v * v;
            sample_count += 1;
        }
    } else if fmt.i_format == VLC_CODEC_S16N {
        for chunk in block.data.chunks_exact(2) {
            let v = i16::from_ne_bytes([chunk[0], chunk[1]]) as f64 / 32768.0;
            let abs = v.abs();
            if abs > peak {
                peak = abs;
            }
            sum_sq += v * v;
            sample_count += 1;
        }
    }

    let mean_sq = if sample_count > 0 {
        sum_sq / sample_count as f64
    } else {
        0.0
    };
    state.integrated_energy_sum += mean_sq;
    state.integrated_block_count += 1;
    let integrated_mean = state.integrated_energy_sum / state.integrated_block_count as f64;

    let to_lufs = |e: f64| -> f64 {
        if e <= 1e-12 {
            -70.0
        } else {
            -0.691 + 10.0 * e.log10()
        }
    };

    let momentary = to_lufs(mean_sq);
    let integrated = to_lufs(integrated_mean);
    let truepeak = if peak <= 1e-12 {
        f64::NEG_INFINITY
    } else {
        20.0 * peak.log10()
    };

    VlcAudioLoudness {
        loudness_momentary: momentary,
        loudness_shortterm: momentary,
        loudness_integrated: integrated,
        loudness_range: (momentary - integrated).abs(),
        truepeak,
    }
}

// ============================================================================
// Unit Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_and_format_classification() {
        assert_eq!(AOUT_MAX_PREPARE_TIME, 2_000_000);
        assert_eq!(AOUT_MAX_ADVANCE_TIME, 3_000_000);
        assert_eq!(AOUT_MIN_PREPARE_TIME, AOUT_MAX_PTS_ADVANCE);
        assert_eq!(PI_VLC_CHAN_ORDER_WG4.len(), AOUT_CHAN_MAX + 1);
        assert_eq!(PI_VLC_CHAN_ORDER_WG4[AOUT_CHAN_MAX], 0);
        assert_eq!(VLC_WAVE_CHANNEL_ORDER[AOUT_CHAN_MAX], 0);

        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_5_1,
            ..Default::default()
        };
        aout_format_prepare(&mut fmt);
        assert_eq!(fmt.i_channels, 6);
        assert_eq!(fmt.i_bitspersample, 32);
        assert_eq!(fmt.i_bytes_per_frame, 24);
        assert_eq!(fmt.i_frame_length, 1);
        assert!(aout_fmt_linear(&fmt));
        assert!(!aout_fmt_spdif(&fmt));
        assert!(!aout_fmt_hdmi(&fmt));
        assert_eq!(aout_format_print_channels(&fmt), "3F2R/LFE");
    }

    #[test]
    fn channel_reorder_and_extraction_roundtrip() {
        // 5.1 WAVE order -> VLC WG4 order
        let mask = AOUT_CHANS_5_1 as u32;
        let mut table = [0u8; AOUT_CHAN_MAX];
        let reordered = aout_check_channel_reorder(
            Some(&VLC_WAVE_CHANNEL_ORDER),
            Some(&PI_VLC_CHAN_ORDER_WG4),
            mask,
            &mut table,
        );
        assert_eq!(reordered, 6);
        // WAVE: L(0), R(1), C(2), LFE(3), RL(4), RR(5)
        // WG4 : L(0), R(1), RL(2), RR(3), C(4), LFE(5)
        assert_eq!(&table[..6], &[0, 1, 4, 5, 2, 3]);

        let mut samples = [10u8, 20, 30, 40, 50, 60];
        aout_channel_reorder(&mut samples, 6, &table, VLC_CODEC_U8).unwrap();
        assert_eq!(samples, [10, 20, 50, 60, 30, 40]);

        // Extraction from [L, 0(unknown), R] -> [L, R]
        let src_order = [AOUT_CHAN_LEFT, 0, AOUT_CHAN_RIGHT];
        let mut selection = [0i32; AOUT_CHAN_MAX];
        let mut layout = 0u32;
        let mut out_ch = 0usize;
        assert!(aout_check_channel_extraction(
            &mut selection,
            &mut layout,
            &mut out_ch,
            None,
            &src_order,
            3,
        ));
        assert_eq!(out_ch, 2);
        assert_eq!(layout, AOUT_CHANS_STEREO as u32);
        assert_eq!(&selection[..2], &[0, 2]);

        let src = [100u8, 255, 200, 101, 255, 201];
        let mut dst = [0u8; 4];
        aout_channel_extract(&mut dst, 2, &src, 3, 2, &selection, 8).unwrap();
        assert_eq!(dst, [100, 200, 101, 201]);
    }

    #[test]
    fn interleave_and_deinterleave_roundtrip() {
        let ch0: [u8; 4] = [1, 0, 2, 0];
        let ch1: [u8; 4] = [3, 0, 4, 0];
        let mut interleaved = [0u8; 8];
        aout_interleave(&mut interleaved, &[&ch0, &ch1], 2, 2, VLC_CODEC_S16N).unwrap();
        assert_eq!(interleaved, [1, 0, 3, 0, 2, 0, 4, 0]);

        let mut planar = [0u8; 8];
        aout_deinterleave(&mut planar, &interleaved, 2, 2, VLC_CODEC_S16N).unwrap();
        assert_eq!(planar, [1, 0, 2, 0, 3, 0, 4, 0]);
    }

    struct DummyBackend {
        started: bool,
        flushes: u32,
        played: usize,
        volume: f32,
        muted: bool,
        device: Option<String>,
    }

    impl AudioOutputBackend for DummyBackend {
        fn start(
            &mut self,
            _fmt: &mut AudioSampleFormat,
            sink_info: &mut CurrentSinkInfo,
        ) -> VlcResult<()> {
            self.started = true;
            sink_info.headphones = true;
            Ok(())
        }

        fn stop(&mut self) {
            self.started = false;
        }

        fn play(&mut self, block: &VlcFrame, _date: VlcTick) {
            self.played += block.data.len();
        }

        fn flush(&mut self) {
            self.flushes += 1;
        }

        fn volume_set(&mut self, volume: f32) -> VlcResult<()> {
            self.volume = volume;
            Ok(())
        }

        fn mute_set(&mut self, mute: bool) -> VlcResult<()> {
            self.muted = mute;
            Ok(())
        }

        fn device_select(&mut self, id: Option<&str>) -> VlcResult<()> {
            self.device = id.map(str::to_owned);
            Ok(())
        }
    }

    #[test]
    fn audio_output_state_machine_and_filters() {
        let backend = DummyBackend {
            started: false,
            flushes: 0,
            played: 0,
            volume: 1.0,
            muted: false,
            device: None,
        };
        let mut aout = AudioOutput::new(backend, DefaultAudioOutputEvents::new());
        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };

        // Cannot play while stopped.
        assert!(aout.play(&VlcFrame::new(vec![0; 8]), 100).is_err());

        aout.start(&mut fmt).unwrap();
        assert_eq!(aout.state(), AudioOutputState::Playing);
        assert!(aout.current_sink_info.headphones);

        aout.play(&VlcFrame::new(vec![1; 16]), 200).unwrap();
        // DummyBackend has no pause(), so core falls back to flush().
        aout.pause(true, 300).unwrap();
        assert_eq!(aout.state(), AudioOutputState::Paused);
        assert_eq!(aout.backend.flushes, 1);

        aout.drain().unwrap();
        assert_eq!(aout.events.drained_count, 1);

        aout.enable_filter("compressor", true).unwrap();
        aout.enable_filter("equalizer", true).unwrap();
        assert_eq!(aout.audio_filter_chain(), "equalizer:compressor");
        aout.enable_filter("compressor", false).unwrap();
        assert_eq!(aout.audio_filter_chain(), "equalizer");

        aout.stop().unwrap();
        assert_eq!(aout.state(), AudioOutputState::Stopped);
    }

    struct RecordingMeterCbs {
        measurements: Arc<Mutex<Vec<(VlcTick, VlcAudioLoudness)>>>,
    }

    impl VlcAudioMeterCbs for RecordingMeterCbs {
        fn on_loudness(&mut self, date: VlcTick, loudness: &VlcAudioLoudness) {
            if let Ok(mut guard) = self.measurements.lock() {
                guard.push((date, *loudness));
            }
        }
    }

    #[test]
    fn filters_and_audio_meter_lifecycle() {
        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            ..Default::default()
        };
        aout_format_prepare(&mut fmt);

        let mut filters = AoutFilters::new(fmt.clone(), fmt.clone(), AOUT_FILTERS_CFG_INIT).unwrap();
        assert!(!filters.needs_remap);
        assert!(filters.adjust_resampling(10_000));
        // Clamped to AOUT_MAX_RESAMPLING (10% of 48_000 = 4_800 Hz).
        assert_eq!(filters.resampling_adjust_hz, 4_800);
        filters.change_viewpoint(VlcViewpoint {
            yaw: 15.0,
            pitch: -5.0,
            roll: 0.0,
            fov: 90.0,
        });
        assert_eq!(filters.viewpoint.yaw, 15.0);

        let meter = VlcAudioMeter::new();
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let plugin_id = meter
            .add_plugin(
                "ebur128{dualmono=true}",
                VlcAudioMeterPluginOwner {
                    cbs: Box::new(RecordingMeterCbs {
                        measurements: Arc::clone(&recorded),
                    }),
                },
            )
            .unwrap();
        meter.reset(Some(fmt)).unwrap();

        let mut bytes = Vec::with_capacity(16);
        for s in [0.5f32, -0.5, 0.5, -0.5] {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        meter.process(&VlcFrame::new(bytes), 1_000_000).unwrap();
        meter.flush().unwrap();

        let guard = recorded.lock().unwrap();
        assert_eq!(guard.len(), 2);
        assert_eq!(guard[0].0, 1_000_000);
        assert!(guard[0].1.truepeak > -7.0 && guard[0].1.truepeak < -5.9);
        assert_eq!(guard[1].0, VLC_TICK_INVALID);
        drop(guard);

        assert!(meter.remove_plugin(plugin_id));
        meter.destroy();
    }
}
