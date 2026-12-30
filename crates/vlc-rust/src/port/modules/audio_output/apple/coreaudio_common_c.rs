//! Pure-Rust port of `videolan/vlc` `modules/audio_output/apple/coreaudio_common.c`.
//!
//! Common AudioUnit output ring/FIFO, timing-report, drain, silence-padding,
//! channel-layout mapping, and CoreAudio stream-format initialization logic
//! for macOS and iOS audio outputs.
//!
//! Upstream provenance: `modules/audio_output/apple/coreaudio_common.c`
//! Copyright (C) 2005 - 2026 VLC authors and VideoLAN
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.

use std::collections::VecDeque;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::prelude::*;

/// Delay between periodic timing reports (`TIMING_REPORT_DELAY_TICKS = VLC_TICK_FROM_MS(1000)`).
pub const TIMING_REPORT_DELAY_TICKS: VlcTick = vlc_tick_from_ms(1000);

/// Maximum number of mapped audio channels in VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

// ---------------------------------------------------------------------------
// VLC Audio Channel Bitmasks & Codecs (from `vlc_es.h`, `vlc_aout.h`, `vlc_fourcc.h`)
// ---------------------------------------------------------------------------

pub type VlcChannelMask = u16;

pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: VlcChannelMask = 1 << 3;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: VlcChannelMask = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: VlcChannelMask = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: VlcChannelMask = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: VlcChannelMask = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: VlcChannelMask = 1 << 14;

pub const AOUT_CHAN_LEFT: VlcChannelMask = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: VlcChannelMask = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: VlcChannelMask = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_FRONT_CENTER: VlcChannelMask =
    AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

pub const AOUT_CHANS_1_0_1: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_1: VlcChannelMask = AOUT_CHANS_3_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_1: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_6_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_0: VlcChannelMask = AOUT_CHANS_7_0 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_8_1: VlcChannelMask = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_4_1_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_3_1_BACK: VlcChannelMask = AOUT_CHANS_2_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_4_1_BACK: VlcChannelMask = AOUT_CHANS_3_1 | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_6_0_BACK: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_CENTER;
pub const AOUT_CHANS_6_1_BACK: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;

/// VLC WG4 channel order (`pi_vlc_chan_order_wg4`), zero-terminated in C.
pub const VLC_CHAN_ORDER_WG4: [VlcChannelMask; AOUT_CHAN_MAX] = [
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
];

pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_ALAW: VlcFourcc = VlcFourcc::from_bytes(*b"alaw");
pub const VLC_CODEC_MULAW: VlcFourcc = VlcFourcc::from_bytes(*b"mlaw");
pub const VLC_CODEC_U16L: VlcFourcc = VlcFourcc::from_bytes(*b"u16l");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_U16B: VlcFourcc = VlcFourcc::from_bytes(*b"u16b");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_U24L: VlcFourcc = VlcFourcc::from_bytes(*b"u24l");
pub const VLC_CODEC_S24L: VlcFourcc = VlcFourcc::from_bytes(*b"s24l");
pub const VLC_CODEC_U24B: VlcFourcc = VlcFourcc::from_bytes(*b"u24b");
pub const VLC_CODEC_S24B: VlcFourcc = VlcFourcc::from_bytes(*b"s24b");
pub const VLC_CODEC_S24L32: VlcFourcc = VlcFourcc::from_bytes(*b"s244");
pub const VLC_CODEC_S24B32: VlcFourcc = VlcFourcc::from_bytes(*b"S244");
pub const VLC_CODEC_U32L: VlcFourcc = VlcFourcc::from_bytes(*b"u32l");
pub const VLC_CODEC_U32B: VlcFourcc = VlcFourcc::from_bytes(*b"u32b");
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

// ---------------------------------------------------------------------------
// CoreAudio / AudioUnit / Mach Constants & Types
// ---------------------------------------------------------------------------

pub type OsStatus = i32;
pub type OsType = u32;
pub const NO_ERR: OsStatus = 0;

pub const fn fourcc_be(b: [u8; 4]) -> u32 {
    u32::from_be_bytes(b)
}

pub const K_AUDIO_UNIT_TYPE_OUTPUT: OsType = fourcc_be(*b"auou");
pub const K_AUDIO_UNIT_MANUFACTURER_APPLE: OsType = fourcc_be(*b"appl");

pub const K_AUDIO_FORMAT_LINEAR_PCM: u32 = fourcc_be(*b"lpcm");
pub const K_AUDIO_FORMAT_FLAG_IS_FLOAT: u32 = 1 << 0;
pub const K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN: u32 = 1 << 1;
pub const K_AUDIO_FORMAT_FLAG_IS_SIGNED_INTEGER: u32 = 1 << 2;
pub const K_AUDIO_FORMAT_FLAG_IS_PACKED: u32 = 1 << 3;

#[cfg(target_endian = "big")]
pub const K_AUDIO_FORMAT_FLAGS_NATIVE_ENDIAN: u32 = K_AUDIO_FORMAT_FLAG_IS_BIG_ENDIAN;
#[cfg(target_endian = "little")]
pub const K_AUDIO_FORMAT_FLAGS_NATIVE_ENDIAN: u32 = 0;

pub const K_AUDIO_FORMAT_FLAGS_NATIVE_FLOAT_PACKED: u32 =
    K_AUDIO_FORMAT_FLAG_IS_FLOAT | K_AUDIO_FORMAT_FLAGS_NATIVE_ENDIAN | K_AUDIO_FORMAT_FLAG_IS_PACKED;
pub const K_LINEAR_PCM_FORMAT_FLAG_IS_SIGNED_INTEGER: u32 = K_AUDIO_FORMAT_FLAG_IS_SIGNED_INTEGER;
pub const K_LINEAR_PCM_FORMAT_FLAG_IS_PACKED: u32 = K_AUDIO_FORMAT_FLAG_IS_PACKED;

pub const K_AUDIO_TIME_STAMP_HOST_TIME_VALID: u32 = 1 << 1;
pub const K_AUDIO_UNIT_RENDER_ACTION_OUTPUT_IS_SILENCE: u32 = 1 << 4;

pub const K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS: u32 = 0;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_BITMAP: u32 = 1 << 16;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_MONO: u32 = (100 << 16) | 1;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO: u32 = (101 << 16) | 2;
pub const K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES: u32 = (102 << 16) | 2;

pub const K_AUDIO_CHANNEL_FLAGS_ALL_OFF: u32 = 0;

pub const K_AUDIO_CHANNEL_LABEL_LEFT: u32 = 1;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT: u32 = 2;
pub const K_AUDIO_CHANNEL_LABEL_CENTER: u32 = 3;
pub const K_AUDIO_CHANNEL_LABEL_LFE_SCREEN: u32 = 4;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND: u32 = 5;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND: u32 = 6;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_CENTER: u32 = 7;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_CENTER: u32 = 8;
pub const K_AUDIO_CHANNEL_LABEL_CENTER_SURROUND: u32 = 9;
pub const K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND_DIRECT: u32 = 10;
pub const K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND_DIRECT: u32 = 11;
pub const K_AUDIO_CHANNEL_LABEL_TOP_CENTER_SURROUND: u32 = 12;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_LEFT: u32 = 13;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_CENTER: u32 = 14;
pub const K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_RIGHT: u32 = 15;
pub const K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT: u32 = 33;
pub const K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT: u32 = 34;

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AudioFormatPropertyId {
    ChannelLayoutForBitmap,
    ChannelLayoutForTag,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AudioChannelType {
    Bitmap,
    Ambisonics,
}

impl Default for AudioChannelType {
    fn default() -> Self {
        Self::Bitmap
    }
}

/// Mirror of `mach_timebase_info_data_t`.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct MachTimebaseInfo {
    pub numer: u32,
    pub denom: u32,
}

impl Default for MachTimebaseInfo {
    fn default() -> Self {
        Self { numer: 1, denom: 1 }
    }
}

/// Mirror of `AudioChannelDescription`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioChannelDescription {
    pub m_channel_label: u32,
    pub m_channel_flags: u32,
    pub m_coordinates: [f32; 3],
}

/// Mirror of `AudioChannelLayout`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct AudioChannelLayout {
    pub m_channel_layout_tag: u32,
    pub m_channel_bitmap: u32,
    pub m_channel_descriptions: Vec<AudioChannelDescription>,
}

/// Mirror of `AudioStreamBasicDescription`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioStreamBasicDescription {
    pub m_sample_rate: f64,
    pub m_format_id: u32,
    pub m_format_flags: u32,
    pub m_bytes_per_packet: u32,
    pub m_frames_per_packet: u32,
    pub m_bytes_per_frame: u32,
    pub m_channels_per_frame: u32,
    pub m_bits_per_channel: u32,
    pub m_reserved: u32,
}

impl AudioStreamBasicDescription {
    /// Formats `STREAM_FORMAT_MSG` from `coreaudio_common.h`.
    pub fn format_msg(&self, prefix: &str) -> String {
        let id_bytes = self.m_format_id.to_be_bytes();
        let id_str: String = id_bytes
            .iter()
            .map(|&b| if b.is_ascii_graphic() || b == b' ' { b as char } else { '.' })
            .collect();
        format!(
            "{}[{}][{}][{}][{}][{}][{}][{}][{}]",
            prefix,
            self.m_sample_rate,
            id_str,
            self.m_format_flags,
            self.m_bytes_per_packet,
            self.m_frames_per_packet,
            self.m_bytes_per_frame,
            self.m_channels_per_frame,
            self.m_bits_per_channel,
        )
    }
}

/// Mirror of `AudioComponentDescription`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AudioComponentDescription {
    pub component_type: OsType,
    pub component_sub_type: OsType,
    pub component_manufacturer: OsType,
    pub component_flags: u32,
    pub component_flags_mask: u32,
}

/// Mirror of `AudioTimeStamp`.
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct AudioTimeStamp {
    pub m_sample_time: f64,
    pub m_host_time: u64,
    pub m_rate_scalar: f64,
    pub m_word_clock_time: u64,
    pub m_flags: u32,
}

/// Mirror of `audio_sample_format_t`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: VlcChannelMask,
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
            i_format: VLC_CODEC_FL32,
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

// ---------------------------------------------------------------------------
// AudioUnit & AudioFormat Property Abstractions (Safe Rust)
// ---------------------------------------------------------------------------

/// Abstract CoreAudio AudioUnit instance for safe pure-Rust orchestration and testing.
pub trait AudioUnitInstance: Send + Sync {
    fn set_stream_format(&mut self, desc: &AudioStreamBasicDescription) -> Result<(), OsStatus>;
    fn get_stream_format(&self) -> Result<AudioStreamBasicDescription, OsStatus>;
    fn set_render_callback_installed(&mut self, installed: bool) -> Result<(), OsStatus>;
    fn set_audio_channel_layout(&mut self, layout: &AudioChannelLayout) -> Result<(), OsStatus>;
    fn initialize(&mut self) -> Result<(), OsStatus>;
    fn uninitialize(&mut self) -> Result<(), OsStatus>;
    fn get_latency_sec(&self) -> Result<f64, OsStatus>;
}

/// Abstract CoreAudio component discovery and AudioFormat layout property resolver.
pub trait CoreAudioHost: Send + Sync {
    fn mach_timebase_info(&self) -> Result<MachTimebaseInfo, OsStatus>;
    fn new_output_instance(
        &self,
        desc: &AudioComponentDescription,
    ) -> Result<Box<dyn AudioUnitInstance>, OsStatus>;
    fn get_channel_layout_for_tag(&self, tag: u32) -> Result<AudioChannelLayout, OsStatus>;
    fn get_channel_layout_for_bitmap(&self, bitmap: u32) -> Result<AudioChannelLayout, OsStatus>;
}

/// In-memory pure-Rust AudioUnit implementation for testing and non-Apple simulation.
#[derive(Debug, Clone, Default)]
pub struct InMemoryAudioUnit {
    pub stream_format: AudioStreamBasicDescription,
    pub render_callback_installed: bool,
    pub input_layout: Option<AudioChannelLayout>,
    pub initialized: bool,
    pub latency_sec: f64,
    pub fail_set_format: Option<OsStatus>,
    pub fail_initialize: Option<OsStatus>,
}

impl AudioUnitInstance for InMemoryAudioUnit {
    fn set_stream_format(&mut self, desc: &AudioStreamBasicDescription) -> Result<(), OsStatus> {
        if let Some(err) = self.fail_set_format {
            return Err(err);
        }
        self.stream_format = *desc;
        Ok(())
    }

    fn get_stream_format(&self) -> Result<AudioStreamBasicDescription, OsStatus> {
        Ok(self.stream_format)
    }

    fn set_render_callback_installed(&mut self, installed: bool) -> Result<(), OsStatus> {
        self.render_callback_installed = installed;
        Ok(())
    }

    fn set_audio_channel_layout(&mut self, layout: &AudioChannelLayout) -> Result<(), OsStatus> {
        self.input_layout = Some(layout.clone());
        Ok(())
    }

    fn initialize(&mut self) -> Result<(), OsStatus> {
        if let Some(err) = self.fail_initialize {
            return Err(err);
        }
        self.initialized = true;
        Ok(())
    }

    fn uninitialize(&mut self) -> Result<(), OsStatus> {
        self.initialized = false;
        Ok(())
    }

    fn get_latency_sec(&self) -> Result<f64, OsStatus> {
        Ok(self.latency_sec)
    }
}

/// Default pure-Rust CoreAudio host implementation.
#[derive(Debug, Clone)]
pub struct DefaultCoreAudioHost {
    pub timebase: MachTimebaseInfo,
    pub latency_sec: f64,
}

impl Default for DefaultCoreAudioHost {
    fn default() -> Self {
        Self {
            timebase: MachTimebaseInfo { numer: 1, denom: 1 },
            latency_sec: 0.0,
        }
    }
}

impl CoreAudioHost for DefaultCoreAudioHost {
    fn mach_timebase_info(&self) -> Result<MachTimebaseInfo, OsStatus> {
        Ok(self.timebase)
    }

    fn new_output_instance(
        &self,
        desc: &AudioComponentDescription,
    ) -> Result<Box<dyn AudioUnitInstance>, OsStatus> {
        if desc.component_type != K_AUDIO_UNIT_TYPE_OUTPUT
            || desc.component_manufacturer != K_AUDIO_UNIT_MANUFACTURER_APPLE
        {
            return Err(-1);
        }
        Ok(Box::new(InMemoryAudioUnit {
            latency_sec: self.latency_sec,
            ..Default::default()
        }))
    }

    fn get_channel_layout_for_tag(&self, tag: u32) -> Result<AudioChannelLayout, OsStatus> {
        let labels: &[u32] = match tag {
            K_AUDIO_CHANNEL_LAYOUT_TAG_MONO => &[K_AUDIO_CHANNEL_LABEL_CENTER],
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO | K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES => {
                &[K_AUDIO_CHANNEL_LABEL_LEFT, K_AUDIO_CHANNEL_LABEL_RIGHT]
            }
            _ => return Err(-50),
        };
        Ok(AudioChannelLayout {
            m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
            m_channel_bitmap: 0,
            m_channel_descriptions: labels
                .iter()
                .map(|&lbl| AudioChannelDescription {
                    m_channel_label: lbl,
                    m_channel_flags: K_AUDIO_CHANNEL_FLAGS_ALL_OFF,
                    m_coordinates: [0.0; 3],
                })
                .collect(),
        })
    }

    fn get_channel_layout_for_bitmap(&self, bitmap: u32) -> Result<AudioChannelLayout, OsStatus> {
        let mapping = [
            (1 << 0, K_AUDIO_CHANNEL_LABEL_LEFT),
            (1 << 1, K_AUDIO_CHANNEL_LABEL_RIGHT),
            (1 << 2, K_AUDIO_CHANNEL_LABEL_CENTER),
            (1 << 3, K_AUDIO_CHANNEL_LABEL_LFE_SCREEN),
            (1 << 4, K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND),
            (1 << 5, K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND),
            (1 << 6, K_AUDIO_CHANNEL_LABEL_LEFT_CENTER),
            (1 << 7, K_AUDIO_CHANNEL_LABEL_RIGHT_CENTER),
            (1 << 8, K_AUDIO_CHANNEL_LABEL_CENTER_SURROUND),
            (1 << 9, K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT),
            (1 << 10, K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT),
        ];
        let mut descs = Vec::new();
        for (bit, label) in mapping {
            if bitmap & bit != 0 {
                descs.push(AudioChannelDescription {
                    m_channel_label: label,
                    m_channel_flags: K_AUDIO_CHANNEL_FLAGS_ALL_OFF,
                    m_coordinates: [0.0; 3],
                });
            }
        }
        if descs.is_empty() {
            return Err(-50);
        }
        Ok(AudioChannelLayout {
            m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
            m_channel_bitmap: bitmap,
            m_channel_descriptions: descs,
        })
    }
}

// ---------------------------------------------------------------------------
// Clock, Events, and Latency Callback Abstractions
// ---------------------------------------------------------------------------

/// Clock abstraction for `vlc_tick_now()` and `clock_gettime_nsec_np(CLOCK_UPTIME_RAW)`.
pub trait AoutClock: Send + Sync {
    fn tick_now(&self) -> VlcTick;
    fn uptime_ns(&self) -> u64;
}

/// Real monotonic clock backed by `std::time::Instant`.
#[derive(Debug)]
pub struct MonotonicClock {
    epoch: Instant,
}

impl Default for MonotonicClock {
    fn default() -> Self {
        Self {
            epoch: Instant::now(),
        }
    }
}

impl AoutClock for MonotonicClock {
    fn tick_now(&self) -> VlcTick {
        let elapsed = self.epoch.elapsed();
        VLC_TICK_0 + (elapsed.as_micros() as i64)
    }

    fn uptime_ns(&self) -> u64 {
        self.epoch.elapsed().as_nanos() as u64
    }
}

/// Audio output event sink (`aout_TimingReport`, `aout_DrainedReport`).
pub trait AoutEvents: Send + Sync {
    fn timing_report(&self, system_ts: VlcTick, audio_ts: VlcTick);
    fn drained_report(&self);
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingReportRecord {
    pub system_ts: VlcTick,
    pub audio_ts: VlcTick,
}

/// Default recording event sink for inspection and tests.
#[derive(Debug, Default)]
pub struct RecordingAoutEvents {
    pub timing_reports: Mutex<Vec<TimingReportRecord>>,
    pub drained_count: Mutex<usize>,
}

impl AoutEvents for RecordingAoutEvents {
    fn timing_report(&self, system_ts: VlcTick, audio_ts: VlcTick) {
        if let Ok(mut guard) = self.timing_reports.lock() {
            guard.push(TimingReportRecord {
                system_ts,
                audio_ts,
            });
        }
    }

    fn drained_report(&self) {
        if let Ok(mut guard) = self.drained_count.lock() {
            *guard += 1;
        }
    }
}

#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum AoutLogLevel {
    Dbg,
    Warn,
    Err,
}

#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutLogEntry {
    pub level: AoutLogLevel,
    pub message: String,
}

/// Metadata view passed to `GetLatencyCb` without locking `AoutSysState`.
#[derive(Clone)]
pub struct AudioOutputMeta {
    pub headphones: bool,
    pub clock: Arc<dyn AoutClock>,
    pub events: Arc<dyn AoutEvents>,
    pub logs: Arc<Mutex<Vec<AoutLogEntry>>>,
}

impl fmt::Debug for AudioOutputMeta {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioOutputMeta")
            .field("headphones", &self.headphones)
            .finish()
    }
}

impl Default for AudioOutputMeta {
    fn default() -> Self {
        Self {
            headphones: false,
            clock: Arc::new(MonotonicClock::default()),
            events: Arc::new(RecordingAoutEvents::default()),
            logs: Arc::new(Mutex::new(Vec::new())),
        }
    }
}

impl AudioOutputMeta {
    pub fn log(&self, level: AoutLogLevel, message: impl Into<String>) {
        if let Ok(mut logs) = self.logs.lock() {
            logs.push(AoutLogEntry {
                level,
                message: message.into(),
            });
        }
    }

    pub fn tick_now(&self) -> VlcTick {
        self.clock.tick_now()
    }

    pub fn uptime_ns(&self) -> u64 {
        self.clock.uptime_ns()
    }

    pub fn timing_report(&self, system_ts: VlcTick, audio_ts: VlcTick) {
        self.events.timing_report(system_ts, audio_ts);
    }

    pub fn drained_report(&self) {
        self.events.drained_report();
    }
}

pub type GetLatencyCb = Arc<dyn Fn(&AudioOutputMeta) -> VlcTick + Send + Sync>;

// ---------------------------------------------------------------------------
// `aout_sys_common` and `audio_output_t` Equivalents
// ---------------------------------------------------------------------------

/// Locked mutable state inside `struct aout_sys_common`.
pub struct AoutSysState {
    pub i_underrun_size: usize,
    pub started: bool,
    pub b_paused: bool,
    pub b_muted: bool,
    pub b_draining: bool,
    pub b_device_lost: bool,
    pub drain_ticks: VlcTick,

    /// Frame FIFO (`p_out_chain` / `pp_out_last`) plus current read offset into front frame.
    pub out_chain: VecDeque<VlcFrame>,
    pub front_offset: usize,

    /// Size of the frame FIFO (`i_out_size`).
    pub i_out_size: usize,
    /// Size written via the render callback (`i_total_bytes`).
    pub i_total_bytes: u64,
    pub first_pts: VlcTick,
    /// Date when the data callback should start to process audio.
    pub first_play_date: VlcTick,
    /// Bytes written since the last timing report.
    pub timing_report_last_written_bytes: usize,
    /// Number of bytes to write before sending a timing report.
    pub timing_report_delay_bytes: usize,
    /// AudioUnit latency (`au_latency_ticks`).
    pub au_latency_ticks: VlcTick,

    pub i_rate: u32,
    pub i_bytes_per_frame: u32,
    pub i_frame_length: u32,
    pub chans_to_reorder: u8,
    pub chan_table: [u8; AOUT_CHAN_MAX],
    /// Extra device latency in VLC ticks (`i_dev_latency_ticks`).
    pub i_dev_latency_ticks: VlcTick,
    pub get_latency: Option<GetLatencyCb>,
}

impl Default for AoutSysState {
    fn default() -> Self {
        Self {
            i_underrun_size: 0,
            started: false,
            b_paused: false,
            b_muted: false,
            b_draining: false,
            b_device_lost: false,
            drain_ticks: VLC_TICK_INVALID,
            out_chain: VecDeque::new(),
            front_offset: 0,
            i_out_size: 0,
            i_total_bytes: 0,
            first_pts: VLC_TICK_INVALID,
            first_play_date: VLC_TICK_INVALID,
            timing_report_last_written_bytes: 0,
            timing_report_delay_bytes: 0,
            au_latency_ticks: 0,
            i_rate: 0,
            i_bytes_per_frame: 0,
            i_frame_length: 0,
            chans_to_reorder: 0,
            chan_table: [0; AOUT_CHAN_MAX],
            i_dev_latency_ticks: 0,
            get_latency: None,
        }
    }
}

/// Mirror of `struct aout_sys_common`.
pub struct AoutSysCommon {
    pub tinfo: MachTimebaseInfo,
    pub b_played: AtomicBool,
    pub state: Mutex<AoutSysState>,
}

impl Default for AoutSysCommon {
    fn default() -> Self {
        Self {
            tinfo: MachTimebaseInfo::default(),
            b_played: AtomicBool::new(false),
            state: Mutex::new(AoutSysState::default()),
        }
    }
}

/// Mirror of `audio_output_t` for CoreAudio common functions.
#[derive(Default)]
pub struct AudioOutput {
    pub meta: AudioOutputMeta,
    pub sys: AoutSysCommon,
    pub play_bound: bool,
    pub pause_bound: bool,
    pub flush_bound: bool,
}

impl AudioOutput {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_clock_and_events(
        clock: Arc<dyn AoutClock>,
        events: Arc<dyn AoutEvents>,
        headphones: bool,
    ) -> Self {
        Self {
            meta: AudioOutputMeta {
                headphones,
                clock,
                events,
                logs: Arc::new(Mutex::new(Vec::new())),
            },
            ..Self::default()
        }
    }
}

// ---------------------------------------------------------------------------
// Conversion Helpers (`BytesToFrames`, `FramesToTicks`, etc.)
// ---------------------------------------------------------------------------

#[inline]
pub const fn vlc_tick_from_ns(ns: i64) -> VlcTick {
    ns / (1_000_000_000 / CLOCK_FREQ)
}

#[inline]
pub fn vlc_tick_from_samples(samples: i64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    ((i128::from(samples) * i128::from(CLOCK_FREQ)) / i128::from(rate)) as VlcTick
}

#[inline]
pub fn samples_from_vlc_tick(ticks: VlcTick, rate: u32) -> i64 {
    ((i128::from(ticks) * i128::from(rate)) / i128::from(CLOCK_FREQ)) as i64
}

#[inline]
pub fn vlc_tick_from_sec_f64(sec: f64) -> VlcTick {
    (sec * (CLOCK_FREQ as f64)) as VlcTick
}

#[inline]
pub fn bytes_to_frames(sys: &AoutSysState, bytes: usize) -> u64 {
    if sys.i_bytes_per_frame == 0 {
        return 0;
    }
    (bytes as u64).saturating_mul(u64::from(sys.i_frame_length)) / u64::from(sys.i_bytes_per_frame)
}

#[inline]
pub fn frames_to_ticks(sys: &AoutSysState, nb_frames: i64) -> VlcTick {
    vlc_tick_from_samples(nb_frames, sys.i_rate)
}

#[inline]
pub fn bytes_to_ticks(sys: &AoutSysState, bytes: usize) -> VlcTick {
    frames_to_ticks(sys, bytes_to_frames(sys, bytes) as i64)
}

#[inline]
pub fn frames_to_bytes(sys: &AoutSysState, frames: u64) -> usize {
    if sys.i_frame_length == 0 {
        return 0;
    }
    (frames.saturating_mul(u64::from(sys.i_bytes_per_frame)) / u64::from(sys.i_frame_length))
        as usize
}

#[inline]
pub fn ticks_to_frames(sys: &AoutSysState, ticks: VlcTick) -> i64 {
    samples_from_vlc_tick(ticks, sys.i_rate)
}

#[inline]
pub fn ticks_to_bytes(sys: &AoutSysState, ticks: VlcTick) -> usize {
    let frames = ticks_to_frames(sys, ticks);
    if frames <= 0 {
        return 0;
    }
    frames_to_bytes(sys, frames as u64)
}

/// Convert a relative audio host time to `VlcTick`.
///
/// May only be used to convert relative host times to ticks, as `VlcTick`
/// does not share the same clock origin as the audio host clock.
#[inline]
pub fn host_time_to_tick(tinfo: &MachTimebaseInfo, host_time: i64) -> VlcTick {
    if tinfo.denom == 0 {
        return 0;
    }
    let ns = (i128::from(host_time) * i128::from(tinfo.numer)) / i128::from(tinfo.denom);
    vlc_tick_from_ns(ns as i64)
}

// ---------------------------------------------------------------------------
// Audio Format & Channel Reorder Helpers (from `vlc_aout` / `channel_layout.c`)
// ---------------------------------------------------------------------------

pub fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format == VLC_CODEC_U8
        || format == VLC_CODEC_S8
        || format == VLC_CODEC_ALAW
        || format == VLC_CODEC_MULAW
    {
        8
    } else if format == VLC_CODEC_U16L
        || format == VLC_CODEC_S16L
        || format == VLC_CODEC_U16B
        || format == VLC_CODEC_S16B
    {
        16
    } else if format == VLC_CODEC_U24L
        || format == VLC_CODEC_S24L
        || format == VLC_CODEC_U24B
        || format == VLC_CODEC_S24B
    {
        24
    } else if format == VLC_CODEC_S24L32
        || format == VLC_CODEC_S24B32
        || format == VLC_CODEC_U32L
        || format == VLC_CODEC_U32B
        || format == VLC_CODEC_S32L
        || format == VLC_CODEC_S32B
        || format == VLC_CODEC_F32L
        || format == VLC_CODEC_F32B
    {
        32
    } else if format == VLC_CODEC_F64L || format == VLC_CODEC_F64B {
        64
    } else {
        0
    }
}

pub fn aout_fmt_spdif(fmt: &AudioSampleFormat) -> bool {
    fmt.i_format == VLC_CODEC_SPDIFL
        || fmt.i_format == VLC_CODEC_SPDIFB
        || fmt.i_format == VLC_CODEC_A52
        || fmt.i_format == VLC_CODEC_DTS
}

pub fn aout_format_nb_channels(fmt: &AudioSampleFormat) -> u32 {
    fmt.i_physical_channels.count_ones()
}

pub fn aout_format_prepare(fmt: &mut AudioSampleFormat) {
    let channels = aout_format_nb_channels(fmt);
    if channels > 0 {
        fmt.i_channels = channels as u8;
    }
    fmt.i_bitspersample = aout_bits_per_sample(fmt.i_format);
    if fmt.i_bitspersample > 0 {
        fmt.i_bytes_per_frame = (fmt.i_bitspersample / 8) * u32::from(fmt.i_channels);
        fmt.i_frame_length = 1;
    }
}

pub fn aout_format_print_channels(fmt: &AudioSampleFormat) -> &'static str {
    if fmt.channel_type == AudioChannelType::Ambisonics {
        return "Ambisonics";
    }
    match fmt.i_physical_channels {
        AOUT_CHAN_LEFT => "Left",
        AOUT_CHAN_RIGHT => "Right",
        AOUT_CHAN_CENTER => "Mono",
        AOUT_CHANS_STEREO => {
            if (fmt.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby"
            } else if (fmt.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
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
            if (fmt.i_chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0 {
                "Dolby/LFE"
            } else if (fmt.i_chan_mode & AOUT_CHANMODE_DUALMONO) != 0 {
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

/// Port of `aout_CheckChannelReorder`.
pub fn aout_check_channel_reorder(
    chans_in: Option<&[VlcChannelMask]>,
    chans_out: Option<&[VlcChannelMask]>,
    mask_in_out: VlcChannelMask,
    table: &mut [u8; AOUT_CHAN_MAX],
) -> u8 {
    let chans_in = chans_in.unwrap_or(&VLC_CHAN_ORDER_WG4);
    let chans_out = chans_out.unwrap_or(&VLC_CHAN_ORDER_WG4);
    let mut channels: usize = 0;

    for &chan in chans_in {
        if chan == 0 {
            break;
        }
        if (mask_in_out & chan) == 0 {
            continue;
        }
        let mut index_out: u8 = 0;
        let mut found = false;
        for &out_chan in chans_out {
            if out_chan == 0 {
                break;
            }
            if chan == out_chan {
                found = true;
                break;
            }
            if (mask_in_out & out_chan) != 0 {
                index_out = index_out.saturating_add(1);
            }
        }
        if !found {
            return 0;
        }
        if channels >= AOUT_CHAN_MAX {
            return 0;
        }
        table[channels] = index_out;
        channels += 1;
    }

    for (i, &slot) in table.iter().take(channels).enumerate() {
        if usize::from(slot) != i {
            return channels as u8;
        }
    }
    0
}

/// Port of `aout_ChannelReorder` for interleaved audio buffers.
pub fn aout_channel_reorder(
    buf: &mut [u8],
    channels: u8,
    chans_table: &[u8; AOUT_CHAN_MAX],
    fourcc: VlcFourcc,
) {
    if buf.is_empty() || channels == 0 {
        return;
    }
    let sample_size = (aout_bits_per_sample(fourcc) / 8) as usize;
    if sample_size == 0 || sample_size > 8 {
        return;
    }
    let chans = usize::from(channels);
    if chans > AOUT_CHAN_MAX {
        return;
    }
    let frame_bytes = sample_size * chans;
    let frames = buf.len() / frame_bytes;
    let mut tmp = [0u8; AOUT_CHAN_MAX * 8];

    for frame_idx in 0..frames {
        let base = frame_idx * frame_bytes;
        for ch in 0..chans {
            let dst_ch = usize::from(chans_table[ch]);
            if dst_ch < chans {
                let src_off = base + ch * sample_size;
                let dst_off = dst_ch * sample_size;
                tmp[dst_off..dst_off + sample_size]
                    .copy_from_slice(&buf[src_off..src_off + sample_size]);
            }
        }
        buf[base..base + frame_bytes].copy_from_slice(&tmp[..frame_bytes]);
    }
}

const COREAUDIO_VLC_CHANNELS: [(VlcChannelMask, u32); 17] = [
    (AOUT_CHAN_LEFT, K_AUDIO_CHANNEL_LABEL_LEFT),
    (AOUT_CHAN_RIGHT, K_AUDIO_CHANNEL_LABEL_RIGHT),
    (AOUT_CHAN_CENTER, K_AUDIO_CHANNEL_LABEL_CENTER),
    (AOUT_CHAN_LFE, K_AUDIO_CHANNEL_LABEL_LFE_SCREEN),
    (AOUT_CHAN_REARLEFT, K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND),
    (AOUT_CHAN_REARRIGHT, K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND),
    (AOUT_CHAN_MIDDLELEFT, K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT),
    (AOUT_CHAN_MIDDLERIGHT, K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT),
    (AOUT_CHAN_REARCENTER, K_AUDIO_CHANNEL_LABEL_CENTER_SURROUND),
    (AOUT_CHAN_FRONT_LEFT_CENTER, K_AUDIO_CHANNEL_LABEL_LEFT_CENTER),
    (AOUT_CHAN_FRONT_RIGHT_CENTER, K_AUDIO_CHANNEL_LABEL_RIGHT_CENTER),
    (AOUT_CHAN_TOP_CENTER, K_AUDIO_CHANNEL_LABEL_TOP_CENTER_SURROUND),
    (AOUT_CHAN_TOP_FRONT_CENTER, K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_CENTER),
    (AOUT_CHAN_TOP_FRONT_LEFT, K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_LEFT),
    (AOUT_CHAN_TOP_FRONT_RIGHT, K_AUDIO_CHANNEL_LABEL_VERTICAL_HEIGHT_RIGHT),
    (AOUT_CHAN_MIDDLELEFT, K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND_DIRECT),
    (AOUT_CHAN_MIDDLERIGHT, K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND_DIRECT),
];

fn vlc_swap_rear_channel(chan: VlcChannelMask) -> VlcChannelMask {
    match chan {
        AOUT_CHAN_MIDDLELEFT => AOUT_CHAN_REARLEFT,
        AOUT_CHAN_MIDDLERIGHT => AOUT_CHAN_REARRIGHT,
        AOUT_CHAN_REARLEFT => AOUT_CHAN_MIDDLELEFT,
        AOUT_CHAN_REARRIGHT => AOUT_CHAN_MIDDLERIGHT,
        _ => chan,
    }
}

pub fn audio_channel_label_to_vlc_chan(chan: u32, swap_rear_surround: bool) -> VlcChannelMask {
    for &(vlc_chan, apple_chan) in &COREAUDIO_VLC_CHANNELS {
        if chan == apple_chan {
            return if swap_rear_surround {
                vlc_swap_rear_channel(vlc_chan)
            } else {
                vlc_chan
            };
        }
    }
    0
}

fn vlc_chan_to_audio_channel_label(chan: VlcChannelMask, swap_rear_surround: bool) -> Option<u32> {
    let target = if swap_rear_surround {
        vlc_swap_rear_channel(chan)
    } else {
        chan
    };
    COREAUDIO_VLC_CHANNELS
        .iter()
        .find(|&&(vlc_c, _)| vlc_c == target)
        .map(|&(_, apple_c)| apple_c)
}

pub fn channel_layout_map_from_vlc(
    aout: &AudioOutput,
    fmt: &AudioSampleFormat,
) -> VlcResult<AudioChannelLayout> {
    let channels = aout_format_nb_channels(fmt);
    if channels <= 2 {
        let tag = if channels == 1 {
            K_AUDIO_CHANNEL_LAYOUT_TAG_MONO
        } else if aout.meta.headphones {
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO_HEADPHONES
        } else {
            K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO
        };
        return Ok(AudioChannelLayout {
            m_channel_layout_tag: tag,
            m_channel_bitmap: 0,
            m_channel_descriptions: Vec::new(),
        });
    }

    let swap_rear_surround = (fmt.i_physical_channels & AOUT_CHANS_7_0) == AOUT_CHANS_7_0;
    if swap_rear_surround {
        aout.meta.log(
            AoutLogLevel::Dbg,
            "swapping Surround and RearSurround channels for 7.1 Rear Surround",
        );
    }

    let mut descs = Vec::with_capacity(channels as usize);
    for &vlc_chan in &VLC_CHAN_ORDER_WG4 {
        if (vlc_chan & fmt.i_physical_channels) == 0 {
            continue;
        }
        let label = vlc_chan_to_audio_channel_label(vlc_chan, swap_rear_surround)
            .ok_or_else(|| VlcError::Unsupported(format!("unmapped VLC channel {vlc_chan:#x}")))?;
        descs.push(AudioChannelDescription {
            m_channel_label: label,
            m_channel_flags: K_AUDIO_CHANNEL_FLAGS_ALL_OFF,
            m_coordinates: [0.0; 3],
        });
    }

    aout.meta
        .log(AoutLogLevel::Dbg, "VLC keeping the same input layout");

    Ok(AudioChannelLayout {
        m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
        m_channel_bitmap: 0,
        m_channel_descriptions: descs,
    })
}

// ---------------------------------------------------------------------------
// CoreAudio Common Functions (`coreaudio_common.c` Port)
// ---------------------------------------------------------------------------

fn ca_clear_out_buffers_locked(state: &mut AoutSysState) {
    state.out_chain.clear();
    state.front_offset = 0;
}

/// Port of `ca_Open`.
pub fn ca_open(aout: &mut AudioOutput, host: &dyn CoreAudioHost) -> VlcResult<()> {
    let tinfo = host
        .mach_timebase_info()
        .map_err(|e| VlcError::Generic(format!("mach_timebase_info failed: {e}")))?;

    if tinfo.denom == 0 || tinfo.numer == 0 {
        return Err(VlcError::InvalidArg(
            "mach_timebase_info returned zero numer/denom".to_owned(),
        ));
    }

    aout.sys.tinfo = tinfo;
    {
        let mut state = aout
            .sys
            .state
            .lock()
            .map_err(|_| VlcError::Generic("mutex poisoned".to_owned()))?;
        ca_clear_out_buffers_locked(&mut state);
        state.chans_to_reorder = 0;
    }

    aout.play_bound = true;
    aout.pause_bound = true;
    aout.flush_bound = true;

    Ok(())
}

fn get_latency_locked(aout: &AudioOutput, state: &AoutSysState) -> VlcTick {
    let dev_latency_ticks = match &state.get_latency {
        Some(cb) => cb(&aout.meta),
        None => state.i_dev_latency_ticks,
    };
    /* Add the AudioUnit latency to the auhal/audiounit_ios latency */
    dev_latency_ticks + state.au_latency_ticks
}

/// Port of `ca_Render`.
///
/// Called from render callbacks. No blocking wait or I/O is performed.
pub fn ca_render(
    aout: &AudioOutput,
    host_time: u64,
    data: &mut [u8],
    is_silence: Option<&mut bool>,
) {
    let mut is_silence = is_silence;
    if let Some(sil) = is_silence.as_deref_mut() {
        *sil = false;
    }

    let mut host_delay_ticks: VlcTick = 0;
    if host_time != 0 {
        let now_nsec = aout.meta.uptime_ns();
        host_delay_ticks =
            host_time_to_tick(&aout.sys.tinfo, host_time as i64) - vlc_tick_from_ns(now_nsec as i64);
    }

    let mut bytes = data.len();
    let mut offset: usize = 0;
    let now_ticks = aout.meta.tick_now();

    let Ok(mut state) = aout.sys.state.lock() else {
        data.fill(0);
        if let Some(sil) = is_silence.as_deref_mut() {
            *sil = true;
        }
        return;
    };

    let bytes_ticks = bytes_to_ticks(&state, bytes);
    let end_ticks = now_ticks + bytes_ticks + host_delay_ticks;

    if state.b_paused {
        if let Some(sil) = is_silence.as_deref_mut() {
            *sil = true;
        }
        data.fill(0);
        return;
    }

    if !state.started {
        let tocopy = if state.first_play_date == VLC_TICK_INVALID {
            bytes
        } else {
            /* Write silence to reach the first play date */
            let silence_ticks =
                state.first_play_date - end_ticks - get_latency_locked(aout, &state) + bytes_ticks;
            if silence_ticks > 0 {
                ticks_to_bytes(&state, silence_ticks).min(bytes)
            } else {
                0
            }
        };

        if tocopy > 0 {
            data[offset..offset + tocopy].fill(0);
            offset += tocopy;
            bytes -= tocopy;

            if bytes == 0 {
                if let Some(sil) = is_silence.as_deref_mut() {
                    *sil = true;
                }
            }
        }
    }

    let mut bytes_copied: usize = 0;

    /* Store the previous started state, in order to skip the timing report
     * from the first render call, in order to avoid small timing
     * discontinuities when starting. */
    let was_started = state.started;

    while bytes > 0 {
        let Some(front) = state.out_chain.front() else {
            if state.b_draining {
                if state.drain_ticks == VLC_TICK_INVALID {
                    state.drain_ticks = host_delay_ticks + bytes_ticks
                        - bytes_to_ticks(&state, bytes)
                        + get_latency_locked(aout, &state);
                } else {
                    state.drain_ticks -= bytes_ticks;
                }

                if state.drain_ticks <= 0 {
                    state.b_draining = false;
                    aout.meta.drained_report();
                }
            } else {
                state.i_underrun_size += bytes;
            }
            data[offset..offset + bytes].fill(0);
            return;
        };

        let avail = front.data.len().saturating_sub(state.front_offset);
        let tocopy = avail.min(bytes);
        let front_start = state.front_offset;
        let front_end = front_start + tocopy;

        if state.b_muted {
            if let Some(sil) = is_silence.as_deref_mut() {
                *sil = true;
            }
            data[offset..offset + tocopy].fill(0);
        } else {
            data[offset..offset + tocopy].copy_from_slice(&front.data[front_start..front_end]);
        }

        let frame_exhausted = front_end >= front.data.len();

        state.i_out_size = state.i_out_size.saturating_sub(tocopy);
        state.i_total_bytes += tocopy as u64;
        state.started = true;
        state.front_offset = front_end;

        offset += tocopy;
        bytes -= tocopy;
        bytes_copied += tocopy;

        if frame_exhausted {
            state.out_chain.pop_front();
            state.front_offset = 0;
        }
    }

    state.timing_report_last_written_bytes += bytes_copied;

    if was_started && state.timing_report_last_written_bytes >= state.timing_report_delay_bytes {
        state.timing_report_last_written_bytes = 0;

        /* From now on, fetch the timestamp every 1 seconds */
        state.timing_report_delay_bytes = ticks_to_bytes(&state, TIMING_REPORT_DELAY_TICKS);

        let pos_ticks = bytes_to_ticks(&state, state.i_total_bytes as usize) + state.first_pts;
        let latency = get_latency_locked(aout, &state);
        aout.meta.timing_report(end_ticks + latency, pos_ticks);
    }
}

/// Port of `ca_Flush`.
pub fn ca_flush(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.started = false;
        state.i_out_size = 0;
        state.i_total_bytes = 0;
        state.first_play_date = VLC_TICK_INVALID;
        state.first_pts = VLC_TICK_INVALID;
        state.timing_report_delay_bytes = 0;
        state.timing_report_last_written_bytes = 0;
        state.b_draining = false;

        ca_clear_out_buffers_locked(&mut state);
    }
    aout.sys.b_played.store(false, Ordering::Release);
}

/// Port of `ca_Drain`.
pub fn ca_drain(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        if state.b_device_lost || (!state.started && state.out_chain.is_empty()) {
            aout.meta.drained_report();
        } else {
            state.b_draining = true;
            state.drain_ticks = VLC_TICK_INVALID;
        }
    }
}

/// Port of `ca_AbortDrain`.
pub fn ca_abort_drain(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_device_lost = true;
        if state.b_draining {
            state.b_draining = false;
            aout.meta.drained_report();
        }
    }
}

/// Port of `ca_ResetDeviceLost`.
pub fn ca_reset_device_lost(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_device_lost = false;
    }
}

/// Port of `ca_Pause`.
pub fn ca_pause(aout: &AudioOutput, pause: bool, _date: VlcTick) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_paused = pause;
        state.started = false;
    }
}

/// Port of `ca_MuteSet`.
pub fn ca_mute_set(aout: &AudioOutput, muted: bool) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_muted = muted;
    }
}

/// Port of `ca_Play`.
pub fn ca_play(aout: &AudioOutput, mut block: VlcFrame, date: VlcTick) {
    let i_underrun_size = {
        let Ok(mut state) = aout.sys.state.lock() else {
            return;
        };

        /* Do the channel reordering */
        if state.chans_to_reorder != 0 {
            let chans = state.chans_to_reorder;
            let table = state.chan_table;
            aout_channel_reorder(&mut block.data, chans, &table, VLC_CODEC_FL32);
        }

        if !state.started {
            let now = aout.meta.tick_now();
            if state.first_pts == VLC_TICK_INVALID {
                state.first_pts = block.pts;
            }
            state.first_play_date = date - bytes_to_ticks(&state, state.i_out_size);

            if state.first_play_date > now {
                aout.meta.log(
                    AoutLogLevel::Dbg,
                    format!("deferring start ({} us)", state.first_play_date - now),
                );
            } else {
                aout.meta.log(
                    AoutLogLevel::Dbg,
                    format!("starting late ({} us)", state.first_play_date - now),
                );
            }
        }

        state.i_out_size += block.data.len();
        state.out_chain.push_back(block);

        let underrun = state.i_underrun_size;
        state.i_underrun_size = 0;
        underrun
    };

    if !aout.sys.b_played.swap(true, Ordering::AcqRel) {
        // First block played since flush/init
    } else if i_underrun_size > 0 {
        aout.meta.log(
            AoutLogLevel::Warn,
            format!("underrun of {} bytes", i_underrun_size),
        );
    }
}

/// Port of `ca_Initialize`.
pub fn ca_initialize(
    aout: &AudioOutput,
    fmt: &AudioSampleFormat,
    i_dev_latency_ticks: VlcTick,
    get_latency: Option<GetLatencyCb>,
) -> VlcResult<()> {
    {
        let mut state = aout
            .sys
            .state
            .lock()
            .map_err(|_| VlcError::Generic("mutex poisoned".to_owned()))?;

        state.au_latency_ticks = 0;
        state.i_underrun_size = 0;
        state.b_paused = false;
        state.started = false;
        state.b_muted = false;
        state.i_out_size = 0;
        state.i_total_bytes = 0;
        state.first_play_date = VLC_TICK_INVALID;
        state.first_pts = VLC_TICK_INVALID;

        state.i_rate = fmt.i_rate;
        state.i_bytes_per_frame = fmt.i_bytes_per_frame;
        state.i_frame_length = fmt.i_frame_length;

        if get_latency.is_some() {
            state.get_latency = get_latency;
        } else {
            state.get_latency = None;
            state.i_dev_latency_ticks = i_dev_latency_ticks;
        }

        state.timing_report_delay_bytes = 0;
        state.timing_report_last_written_bytes = 0;

        ca_clear_out_buffers_locked(&mut state);
    }

    aout.sys.b_played.store(false, Ordering::Release);
    Ok(())
}

/// Port of `ca_Uninitialize`.
pub fn ca_uninitialize(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_draining = false;
        ca_clear_out_buffers_locked(&mut state);
        state.chans_to_reorder = 0;
    }
}

/// Port of `ca_SetAliveState`.
pub fn ca_set_alive_state(aout: &AudioOutput, alive: bool) {
    if let Ok(mut state) = aout.sys.state.lock() {
        state.b_paused = !alive;
    }
}

/// Port of `ca_ResetDeviceLatency`.
pub fn ca_reset_device_latency(aout: &AudioOutput) {
    if let Ok(mut state) = aout.sys.state.lock() {
        /* Trigger aout_TimingReport() to be called from the next render callback */
        state.timing_report_delay_bytes = 0;
    }
}

/// Port of `au_NewOutputInstance`.
pub fn au_new_output_instance(
    aout: &AudioOutput,
    host: &dyn CoreAudioHost,
    comp_sub_type: OsType,
) -> Option<Box<dyn AudioUnitInstance>> {
    let desc = AudioComponentDescription {
        component_type: K_AUDIO_UNIT_TYPE_OUTPUT,
        component_sub_type: comp_sub_type,
        component_manufacturer: K_AUDIO_UNIT_MANUFACTURER_APPLE,
        component_flags: 0,
        component_flags_mask: 0,
    };

    match host.new_output_instance(&desc) {
        Ok(au) => Some(au),
        Err(err) => {
            aout.meta.log(
                AoutLogLevel::Err,
                format!("cannot open AudioComponent, PCM output failed, OSStatus: {err}"),
            );
            None
        }
    }
}

/// Port of `RenderCallback`.
pub fn render_callback(
    aout: &AudioOutput,
    io_action_flags: &mut u32,
    in_time_stamp: &AudioTimeStamp,
    in_number_frames: u32,
    buffer: &mut [u8],
) -> OsStatus {
    if let Ok(state) = aout.sys.state.lock() {
        debug_assert_eq!(
            u64::from(in_number_frames),
            bytes_to_frames(&state, buffer.len())
        );
    }

    let host_time = if (in_time_stamp.m_flags & K_AUDIO_TIME_STAMP_HOST_TIME_VALID) != 0 {
        in_time_stamp.m_host_time
    } else {
        0
    };

    let mut is_silence = false;
    ca_render(aout, host_time, buffer, Some(&mut is_silence));
    if is_silence {
        *io_action_flags |= K_AUDIO_UNIT_RENDER_ACTION_OUTPUT_IS_SILENCE;
    }

    NO_ERR
}

/// Port of `GetLayoutDescription`.
pub fn get_layout_description(
    aout: &AudioOutput,
    host: &dyn CoreAudioHost,
    outlayout: &AudioChannelLayout,
) -> Option<AudioChannelLayout> {
    let res = if outlayout.m_channel_layout_tag == K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_BITMAP {
        host.get_channel_layout_for_bitmap(outlayout.m_channel_bitmap)
    } else {
        host.get_channel_layout_for_tag(outlayout.m_channel_layout_tag)
    };

    match res {
        Ok(layout) if !layout.m_channel_descriptions.is_empty() => Some(layout),
        Ok(_) => {
            aout.meta
                .log(AoutLogLevel::Err, "insufficient number of output channels");
            None
        }
        Err(_) => None,
    }
}

/// Port of `MapOutputLayout`.
pub fn map_output_layout(
    aout: &AudioOutput,
    host: &dyn CoreAudioHost,
    fmt: &mut AudioSampleFormat,
    outlayout: &AudioChannelLayout,
    warn_configuration: Option<&mut bool>,
) -> VlcResult<()> {
    let i_original = fmt.i_physical_channels;
    fmt.i_physical_channels = 0;

    let resolved;
    let effective_layout =
        if outlayout.m_channel_layout_tag != K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS {
            resolved = get_layout_description(aout, host, outlayout)
                .ok_or_else(|| VlcError::Generic("failed to resolve output channel layout".into()))?;
            &resolved
        } else {
            outlayout
        };

    let num_descs = effective_layout.m_channel_descriptions.len();

    if i_original == AOUT_CHANS_MONO || num_descs < 2 {
        fmt.i_physical_channels = AOUT_CHANS_MONO;
        aout.meta
            .log(AoutLogLevel::Dbg, "output layout of AUHAL has 1 channel");
    } else if i_original == AOUT_CHANS_STEREO || num_descs < 3 {
        fmt.i_physical_channels = AOUT_CHANS_STEREO;
        aout.meta
            .log(AoutLogLevel::Dbg, "output layout of AUHAL is Stereo");
    } else {
        aout.meta.log(
            AoutLogLevel::Dbg,
            format!("output layout of AUHAL has {num_descs} channels"),
        );

        let mut chans_out = [0 as VlcChannelMask; AOUT_CHAN_MAX + 1];

        /* For 7.1, AOUT_CHAN_MIDDLELEFT/RIGHT needs to be swapped with
         * AOUT_CHAN_REARLEFT/RIGHT. Auhal
         * kAudioChannelLabel_Left/RightSurround are used as surround for 5.1,
         * but as middle speakers for rear 7.1. */
        let mut swap_rear_surround: usize = 0;
        if num_descs == 8 {
            for desc in &effective_layout.m_channel_descriptions {
                if desc.m_channel_label == K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT
                    || desc.m_channel_label == K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT
                {
                    swap_rear_surround += 1;
                }
            }
            if swap_rear_surround == 2 {
                aout.meta.log(
                    AoutLogLevel::Dbg,
                    "swapping Surround and RearSurround channels for 7.1 Rear Surround",
                );
            }
        }

        let mut chans_out_idx: usize = 0;
        for (i, desc) in effective_layout.m_channel_descriptions.iter().enumerate() {
            let chan = desc.m_channel_label;
            let mapped_chan = audio_channel_label_to_vlc_chan(chan, swap_rear_surround == 2);
            if mapped_chan != 0 {
                if chans_out_idx < AOUT_CHAN_MAX {
                    chans_out[chans_out_idx] = mapped_chan;
                    chans_out_idx += 1;
                }
                fmt.i_physical_channels |= mapped_chan;
            } else {
                aout.meta.log(
                    AoutLogLevel::Dbg,
                    format!("found nonrecognized channel {chan} at index {i}"),
                );
            }
        }

        if fmt.i_physical_channels == 0 {
            fmt.i_physical_channels = AOUT_CHANS_STEREO;
            if let Some(warn) = warn_configuration {
                *warn = true;
            }
        } else if let Ok(mut state) = aout.sys.state.lock() {
            let physical = fmt.i_physical_channels;
            let mut table = [0u8; AOUT_CHAN_MAX];
            let count = aout_check_channel_reorder(None, Some(&chans_out), physical, &mut table);
            state.chans_to_reorder = count;
            state.chan_table = table;
            if count != 0 {
                aout.meta.log(AoutLogLevel::Dbg, "channel reordering needed");
            }
        }
    }

    aout_format_prepare(fmt);
    aout.meta.log(
        AoutLogLevel::Dbg,
        format!("VLC will output: {}", aout_format_print_channels(fmt)),
    );

    Ok(())
}

/// Port of `au_Initialize`.
pub fn au_initialize(
    aout: &AudioOutput,
    host: &dyn CoreAudioHost,
    au: &mut dyn AudioUnitInstance,
    fmt: &mut AudioSampleFormat,
    outlayout: Option<&AudioChannelLayout>,
    i_dev_latency_ticks: VlcTick,
    get_latency: Option<GetLatencyCb>,
    warn_configuration: Option<&mut bool>,
) -> VlcResult<()> {
    if let Some(warn) = warn_configuration {
        *warn = false;
    }

    let mut desc = AudioStreamBasicDescription::default();
    let inlayout: Option<AudioChannelLayout>;

    if aout_bits_per_sample(fmt.i_format) != 0 {
        /* PCM */
        fmt.i_format = VLC_CODEC_FL32;
        if let Some(layout) = outlayout {
            map_output_layout(aout, host, fmt, layout, None)?;
            inlayout = None;
        } else {
            aout_format_prepare(fmt);
            inlayout = Some(channel_layout_map_from_vlc(aout, fmt)?);
        }

        desc.m_format_flags = K_AUDIO_FORMAT_FLAGS_NATIVE_FLOAT_PACKED;
        desc.m_channels_per_frame = aout_format_nb_channels(fmt);
        desc.m_bits_per_channel = 32;
    } else if aout_fmt_spdif(fmt) {
        /* Passthrough */
        fmt.i_format = VLC_CODEC_SPDIFL;
        fmt.i_bytes_per_frame = 4;
        fmt.i_frame_length = 1;

        inlayout = Some(AudioChannelLayout {
            m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_STEREO,
            m_channel_bitmap: 0,
            m_channel_descriptions: Vec::new(),
        });

        desc.m_format_flags =
            K_LINEAR_PCM_FORMAT_FLAG_IS_SIGNED_INTEGER | K_LINEAR_PCM_FORMAT_FLAG_IS_PACKED;
        desc.m_channels_per_frame = 2;
        desc.m_bits_per_channel = 16;
    } else {
        return Err(VlcError::Unsupported(format!(
            "unsupported audio format {}",
            fmt.i_format
        )));
    }

    desc.m_sample_rate = f64::from(fmt.i_rate);
    desc.m_format_id = K_AUDIO_FORMAT_LINEAR_PCM;
    desc.m_frames_per_packet = 1;
    desc.m_bytes_per_frame = (desc.m_bits_per_channel * desc.m_channels_per_frame) / 8;
    desc.m_bytes_per_packet = desc.m_bytes_per_frame * desc.m_frames_per_packet;

    if let Err(err) = au.set_stream_format(&desc) {
        aout.meta.log(
            AoutLogLevel::Err,
            format!("failed to set stream format, OSStatus: {err}"),
        );
        return Err(VlcError::Generic(format!(
            "failed to set stream format: {err}"
        )));
    }
    aout.meta
        .log(AoutLogLevel::Dbg, desc.format_msg("Current AU format: "));

    /* Retrieve actual format */
    let _actual = au.get_stream_format().map_err(|err| {
        aout.meta.log(
            AoutLogLevel::Err,
            format!("failed to get stream format, OSStatus: {err}"),
        );
        VlcError::Generic(format!("failed to get stream format: {err}"))
    })?;

    if let Err(err) = au.set_render_callback_installed(true) {
        aout.meta.log(
            AoutLogLevel::Err,
            format!("failed to setup render callback, OSStatus: {err}"),
        );
        return Err(VlcError::Generic(format!(
            "failed to setup render callback: {err}"
        )));
    }

    if let Some(ref layout) = inlayout {
        if let Err(err) = au.set_audio_channel_layout(layout) {
            aout.meta.log(
                AoutLogLevel::Err,
                format!("failed to setup input layout, OSStatus: {err}"),
            );
            return Err(VlcError::Generic(format!(
                "failed to setup input layout: {err}"
            )));
        }
    }

    if let Err(err) = au.initialize() {
        aout.meta.log(
            AoutLogLevel::Err,
            format!("AudioUnitInitialize failed, OSStatus: {err}"),
        );
        return Err(VlcError::Generic(format!(
            "AudioUnitInitialize failed: {err}"
        )));
    }

    if let Err(e) = ca_initialize(aout, fmt, i_dev_latency_ticks, get_latency) {
        let _ = au.uninitialize();
        return Err(e);
    }

    if let Ok(unit_s) = au.get_latency_sec() {
        let au_latency = vlc_tick_from_sec_f64(unit_s);
        if let Ok(mut state) = aout.sys.state.lock() {
            state.au_latency_ticks = au_latency;
        }
        aout.meta
            .log(AoutLogLevel::Dbg, format!("AudioUnit latency: {au_latency}us"));
    }

    Ok(())
}

/// Port of `au_Uninitialize`.
pub fn au_uninitialize(aout: &AudioOutput, au: &mut dyn AudioUnitInstance) {
    if let Err(err) = au.uninitialize() {
        aout.meta.log(
            AoutLogLevel::Warn,
            format!("AudioUnitUninitialize failed, OSStatus: {err}"),
        );
    }
    ca_uninitialize(aout);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicI64;

    struct TestClock {
        tick: AtomicI64,
        uptime_ns: AtomicI64,
    }

    impl TestClock {
        fn new(tick: VlcTick, uptime_ns: u64) -> Self {
            Self {
                tick: AtomicI64::new(tick),
                uptime_ns: AtomicI64::new(uptime_ns as i64),
            }
        }

        fn advance_ms(&self, ms: i64) {
            self.tick.fetch_add(vlc_tick_from_ms(ms), Ordering::SeqCst);
            self.uptime_ns
                .fetch_add(ms * 1_000_000, Ordering::SeqCst);
        }
    }

    impl AoutClock for TestClock {
        fn tick_now(&self) -> VlcTick {
            self.tick.load(Ordering::SeqCst)
        }

        fn uptime_ns(&self) -> u64 {
            self.uptime_ns.load(Ordering::SeqCst) as u64
        }
    }

    #[test]
    fn unit_conversions_and_host_time() {
        let state = AoutSysState {
            i_rate: 48_000,
            i_bytes_per_frame: 8,
            i_frame_length: 1,
            ..Default::default()
        };
        assert_eq!(bytes_to_frames(&state, 4800 * 8), 4800);
        assert_eq!(frames_to_ticks(&state, 48_000), vlc_tick_from_sec(1));
        assert_eq!(bytes_to_ticks(&state, 48_000 * 8), vlc_tick_from_sec(1));
        assert_eq!(ticks_to_bytes(&state, vlc_tick_from_ms(10)), 480 * 8);

        let tinfo = MachTimebaseInfo { numer: 125, denom: 3 };
        // 24 ticks * 125 / 3 = 1000 ns = 1 vlc_tick
        assert_eq!(host_time_to_tick(&tinfo, 24), 1);
    }

    #[test]
    fn play_silence_padding_render_and_timing_report() {
        let clock = Arc::new(TestClock::new(VLC_TICK_0 + 1_000_000, 1_000_000_000));
        let events = Arc::new(RecordingAoutEvents::default());
        let mut aout = AudioOutput::with_clock_and_events(clock.clone(), events.clone(), false);
        let host = DefaultCoreAudioHost::default();
        ca_open(&mut aout, &host).expect("ca_open");

        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 1_000,
            i_physical_channels: AOUT_CHANS_MONO,
            ..Default::default()
        };
        aout_format_prepare(&mut fmt);
        assert_eq!(fmt.i_bytes_per_frame, 4);

        ca_initialize(&aout, &fmt, vlc_tick_from_ms(10), None).expect("ca_initialize");

        // Queue 20ms of audio (20 samples = 80 bytes) scheduled 20ms in the future
        // (with 10ms device latency, 10ms of silence padding is needed before playback).
        let payload: Vec<u8> = (1u8..=80).collect();
        let mut frame = VlcFrame::new(payload.clone());
        frame.pts = VLC_TICK_0 + 500_000;
        let play_date = clock.tick_now() + vlc_tick_from_ms(20);
        ca_play(&aout, frame, play_date);

        // Render 20ms (80 bytes) with host_time == now: first 10ms (40 bytes) should be silence,
        // next 10ms (40 bytes) should be the first half of `payload`.
        let mut out = vec![0xffu8; 80];
        let mut is_silence = false;
        ca_render(&aout, 1_000_000_000, &mut out, Some(&mut is_silence));
        assert!(!is_silence);
        assert!(out[..40].iter().all(|&b| b == 0));
        assert_eq!(&out[40..80], &payload[..40]);

        // Second render consumes the remaining 40 bytes and triggers timing report.
        clock.advance_ms(20);
        let mut out2 = vec![0xffu8; 40];
        ca_render(&aout, 1_020_000_000, &mut out2, Some(&mut is_silence));
        assert!(!is_silence);
        assert_eq!(&out2[..40], &payload[40..80]);

        let reports = events.timing_reports.lock().unwrap();
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].audio_ts, VLC_TICK_0 + 500_000 + vlc_tick_from_ms(20));
    }

    #[test]
    fn drain_and_abort_drain_lifecycle() {
        let clock = Arc::new(TestClock::new(VLC_TICK_0 + 1_000_000, 1_000_000_000));
        let events = Arc::new(RecordingAoutEvents::default());
        let mut aout = AudioOutput::with_clock_and_events(clock.clone(), events.clone(), false);
        let host = DefaultCoreAudioHost::default();
        ca_open(&mut aout, &host).unwrap();

        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_FL32,
            i_rate: 1_000,
            i_physical_channels: AOUT_CHANS_MONO,
            ..Default::default()
        };
        aout_format_prepare(&mut fmt);
        ca_initialize(&aout, &fmt, vlc_tick_from_ms(20), None).unwrap();

        ca_play(&aout, VlcFrame::new(vec![7u8; 40]), clock.tick_now());
        ca_drain(&aout);

        // First render consumes the 10ms buffer and enters drain countdown (20ms dev latency).
        let mut buf = vec![0u8; 40];
        ca_render(&aout, 0, &mut buf, None);
        assert_eq!(*events.drained_count.lock().unwrap(), 0);

        // Second render initializes drain_ticks to dev_latency (20ms); third render finishes drain.
        let mut drain_buf = vec![0u8; 80];
        ca_render(&aout, 0, &mut drain_buf, None);
        assert_eq!(*events.drained_count.lock().unwrap(), 0);
        ca_render(&aout, 0, &mut drain_buf, None);
        assert_eq!(*events.drained_count.lock().unwrap(), 1);

        // Re-test abort drain when device is lost.
        ca_play(&aout, VlcFrame::new(vec![9u8; 40]), clock.tick_now());
        ca_drain(&aout);
        ca_abort_drain(&aout);
        assert_eq!(*events.drained_count.lock().unwrap(), 2);
        ca_reset_device_lost(&aout);
        assert!(!aout.sys.state.lock().unwrap().b_device_lost);
    }

    #[test]
    fn map_output_layout_71_rear_surround_and_au_init() {
        let mut aout = AudioOutput::new();
        let host = DefaultCoreAudioHost {
            timebase: MachTimebaseInfo { numer: 1, denom: 1 },
            latency_sec: 0.005,
        };
        ca_open(&mut aout, &host).unwrap();

        let layout_71_rear = AudioChannelLayout {
            m_channel_layout_tag: K_AUDIO_CHANNEL_LAYOUT_TAG_USE_CHANNEL_DESCRIPTIONS,
            m_channel_bitmap: 0,
            m_channel_descriptions: [
                K_AUDIO_CHANNEL_LABEL_LEFT,
                K_AUDIO_CHANNEL_LABEL_RIGHT,
                K_AUDIO_CHANNEL_LABEL_CENTER,
                K_AUDIO_CHANNEL_LABEL_LFE_SCREEN,
                K_AUDIO_CHANNEL_LABEL_LEFT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_RIGHT_SURROUND,
                K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_LEFT,
                K_AUDIO_CHANNEL_LABEL_REAR_SURROUND_RIGHT,
            ]
            .into_iter()
            .map(|lbl| AudioChannelDescription {
                m_channel_label: lbl,
                m_channel_flags: K_AUDIO_CHANNEL_FLAGS_ALL_OFF,
                m_coordinates: [0.0; 3],
            })
            .collect(),
        };

        let mut au = au_new_output_instance(&aout, &host, fourcc_be(*b"ahal")).unwrap();
        let mut fmt = AudioSampleFormat {
            i_format: VLC_CODEC_S16N,
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_7_1,
            ..Default::default()
        };

        au_initialize(
            &aout,
            &host,
            au.as_mut(),
            &mut fmt,
            Some(&layout_71_rear),
            0,
            None,
            None,
        )
        .unwrap();

        assert_eq!(fmt.i_format, VLC_CODEC_FL32);
        assert_eq!(fmt.i_physical_channels, AOUT_CHANS_7_1);
        assert_eq!(fmt.i_channels, 8);
        assert_eq!(aout.sys.state.lock().unwrap().au_latency_ticks, vlc_tick_from_ms(5));

        let actual = au.get_stream_format().unwrap();
        assert_eq!(actual.m_channels_per_frame, 8);
        assert_eq!(actual.m_bits_per_channel, 32);

        au_uninitialize(&aout, au.as_mut());
    }
}
