//! Pure-Rust port of `videolan/vlc` `src/audio_output/filters.c` — audio output filters management.
//!
//! Upstream provenance: `src/audio_output/filters.c` (~871 LOC) from `videolan/vlc`.
//! Copyright (C) 2002-2007 VLC authors and VideoLAN.
//! Licensed under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Manages the audio output filter pipeline: format/channel/rate conversion chains,
//! user audio filters, channel remapping, time-stretch (`scaletempo`), visualization
//! video output & slave clock binding, resampling adjustment, playback, draining,
//! flushing, and Ambisonics viewpoint updates.

use std::collections::HashMap;
use std::fmt;

use crate::prelude::*;

/// Maximum number of filters in `AoutFilters::tab` (`AOUT_MAX_FILTERS`).
pub const AOUT_MAX_FILTERS: usize = 10;

/// Maximum number of mapped audio channels (`AOUT_CHAN_MAX` / `AOUT_CHANIDX_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;
pub const AOUT_CHANIDX_MAX: usize = 15;

// ECMA-407 / IEC 62574 physical channel mask bits (`vlc_es.h`).
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u16 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u16 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u16 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u16 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u16 = 1 << 7;
pub const AOUT_CHAN_SIDE_LEFT: u16 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u16 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u16 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u16 = 1 << 11;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u16 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u16 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u16 = 1 << 14;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u16 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u16 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u16 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u16 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_MIDDLE: u16 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u16 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_4_0: u16 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u16 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u16 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u16 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Internal VLC WG4 channel order (`pi_vlc_chan_order_wg4`).
pub const PI_VLC_CHAN_ORDER_WG4: [u16; AOUT_CHAN_MAX] = [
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

/// WAVEFORMATEXTENSIBLE channel order (`vlc_wave_channel_order`).
pub const VLC_WAVE_CHANNEL_ORDER: [u16; AOUT_CHAN_MAX] = [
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
];

/// Linear PCM and floating-point FourCCs (`vlc_fourcc.h`).
pub const VLC_CODEC_S8: VlcFourcc = VlcFourcc::from_bytes(*b"s8  ");
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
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

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Mapping from WG4 channel index to the `remap` filter's parameter indices (`wg4_to_remap`).
pub const WG4_TO_REMAP: [u8; 9] = [0, 2, 6, 7, 3, 5, 4, 1, 8];

/// Built-in visual plugin effect names handled by `visualization_callback`.
pub const VISUAL_EFFECTS: [&str; 5] = [
    "dummy",
    "scope",
    "spectrometer",
    "spectrum",
    "vuMeter",
];

pub const FIELD_OF_VIEW_DEGREES_DEFAULT: f32 = 80.0;
pub const FIELD_OF_VIEW_DEGREES_MIN: f32 = 20.0;
pub const FIELD_OF_VIEW_DEGREES_MAX: f32 = 150.0;

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Channel order index (`vlc_chan_order_idx_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
#[repr(i32)]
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

/// Default identity channel remapping (`AOUT_CHAN_REMAP_INIT`).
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

/// Returns bits per sample for known linear PCM/float formats, or 0 for non-linear formats (`aout_BitsPerSample`).
pub const fn aout_bits_per_sample(format: VlcFourcc) -> u32 {
    if format.0 == VLC_CODEC_S8.0 || format.0 == VLC_CODEC_U8.0 {
        8
    } else if format.0 == VLC_CODEC_S16L.0
        || format.0 == VLC_CODEC_S16B.0
        || format.0 == VLC_CODEC_U16L.0
        || format.0 == VLC_CODEC_U16B.0
    {
        16
    } else if format.0 == VLC_CODEC_S24L.0
        || format.0 == VLC_CODEC_S24B.0
        || format.0 == VLC_CODEC_U24L.0
        || format.0 == VLC_CODEC_U24B.0
    {
        24
    } else if format.0 == VLC_CODEC_S24L32.0
        || format.0 == VLC_CODEC_S24B32.0
        || format.0 == VLC_CODEC_S32L.0
        || format.0 == VLC_CODEC_S32B.0
        || format.0 == VLC_CODEC_U32L.0
        || format.0 == VLC_CODEC_U32B.0
        || format.0 == VLC_CODEC_F32L.0
        || format.0 == VLC_CODEC_F32B.0
    {
        32
    } else if format.0 == VLC_CODEC_F64L.0 || format.0 == VLC_CODEC_F64B.0 {
        64
    } else {
        0
    }
}

/// Audio sample format (`audio_sample_format_t`).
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

impl AudioSampleFormat {
    /// Returns the number of channels present in `i_physical_channels` (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        self.i_physical_channels.count_ones()
    }

    /// True if the format is linear PCM/float (`AOUT_FMT_LINEAR`).
    pub const fn is_linear(&self) -> bool {
        aout_bits_per_sample(self.i_format) != 0
    }

    /// True if sample rate, channel type, physical channels, and chan mode match (`AOUT_FMTS_SIMILAR`).
    pub const fn is_similar(&self, other: &Self) -> bool {
        self.i_rate == other.i_rate
            && matches!(
                (self.channel_type, other.channel_type),
                (AudioChannelType::Bitmap, AudioChannelType::Bitmap)
                    | (AudioChannelType::Ambisonics, AudioChannelType::Ambisonics)
            )
            && self.i_physical_channels == other.i_physical_channels
            && self.i_chan_mode == other.i_chan_mode
    }

    /// True if codec and layout/rate match (`AOUT_FMTS_IDENTICAL`).
    pub const fn is_identical(&self, other: &Self) -> bool {
        self.i_format.0 == other.i_format.0 && self.is_similar(other)
    }

    /// Computes derived fields (`i_channels`, `i_bitspersample`, `i_bytes_per_frame`,
    /// `i_frame_length`, `i_blockalign`) matching `aout_FormatPrepare`.
    pub fn prepare(&mut self) {
        let nb = self.nb_channels();
        if nb > 0 {
            self.i_channels = nb as u8;
        }
        let bits = aout_bits_per_sample(self.i_format);
        if bits != 0 {
            self.i_bitspersample = bits;
            self.i_blockalign = (bits / 8) * u32::from(self.i_channels);
            self.i_bytes_per_frame = self.i_blockalign;
            self.i_frame_length = 1;
        }
    }

    /// Sets `i_physical_channels` using the WAVE channel layout for `i_channels` (`aout_SetWavePhysicalChannels`).
    pub fn set_wave_physical_channels(&mut self) {
        self.i_physical_channels = 0;
        let limit = usize::from(self.i_channels)
            .min(AOUT_CHAN_MAX)
            .min(VLC_WAVE_CHANNEL_ORDER.len());
        for &mask in &VLC_WAVE_CHANNEL_ORDER[..limit] {
            self.i_physical_channels |= mask;
        }
        self.prepare();
    }
}

/// Viewpoint coordinates for spatial/ambisonics audio (`vlc_viewpoint_t`).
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
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        }
    }
}

impl VlcViewpoint {
    pub fn clip(&mut self) {
        self.yaw %= 360.0;
        self.pitch %= 360.0;
        self.roll %= 360.0;
        self.fov = self
            .fov
            .clamp(FIELD_OF_VIEW_DEGREES_MIN, FIELD_OF_VIEW_DEGREES_MAX);
    }
}

/// Colorimetry enums and minimal video format for visualization `aout_filter_GetVout` (`video_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorPrimaries {
    #[default]
    Undef,
    Bt601_525,
    Bt601_625,
    Bt709,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum TransferFunc {
    #[default]
    Undef,
    Srgb,
    Bt709,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorSpace {
    #[default]
    Undef,
    Bt601,
    Bt709,
}

#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub enum ColorRange {
    #[default]
    Undef,
    Limited,
    Full,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct VideoFormat {
    pub i_chroma: VlcFourcc,
    pub i_width: u32,
    pub i_height: u32,
    pub i_visible_width: u32,
    pub i_visible_height: u32,
    pub i_sar_num: u32,
    pub i_sar_den: u32,
    pub i_frame_rate: u32,
    pub i_frame_rate_base: u32,
    pub primaries: ColorPrimaries,
    pub transfer: TransferFunc,
    pub space: ColorSpace,
    pub color_range: ColorRange,
}

impl VideoFormat {
    /// Fills unspecified colorimetry fields (`video_format_AdjustColorSpace`).
    pub fn adjust_color_space(&mut self) {
        if self.primaries == ColorPrimaries::Undef {
            self.primaries = if self.i_visible_height > 576 {
                ColorPrimaries::Bt709
            } else if self.i_visible_height > 525 {
                ColorPrimaries::Bt601_625
            } else {
                ColorPrimaries::Bt601_525
            };
        }
        if self.transfer == TransferFunc::Undef {
            self.transfer = if self.i_visible_height > 576 {
                TransferFunc::Bt709
            } else {
                TransferFunc::Srgb
            };
        }
        if self.space == ColorSpace::Undef {
            self.space = if self.i_visible_height > 576 {
                ColorSpace::Bt709
            } else {
                ColorSpace::Bt601
            };
        }
        if self.color_range == ColorRange::Undef {
            self.color_range = ColorRange::Full;
        }
    }
}

/// Filter chain configuration (`aout_filters_cfg_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AoutFiltersCfg {
    pub remap: [i32; AOUT_CHANIDX_MAX],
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

/// Parsed module configuration chain (`config_chain_t`).
#[derive(Debug, Clone, Default, Eq, PartialEq)]
pub struct ConfigChain {
    pub options: HashMap<String, String>,
}

/// Parses a VLC filter chain string `"name{key1=val1,key2=val2}"` (`config_ChainCreate`).
pub fn config_chain_create(input: &str) -> Option<(String, ConfigChain)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let Some(open_idx) = trimmed.find('{') else {
        return Some((trimmed.to_owned(), ConfigChain::default()));
    };
    let name = trimmed[..open_idx].trim();
    if name.is_empty() {
        return None;
    }
    let rest = &trimmed[open_idx + 1..];
    let close_idx = rest.rfind('}')?;
    let body = &rest[..close_idx];

    let mut options = HashMap::new();
    for entry in body.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        if let Some((k, v)) = entry.split_once('=') {
            options.insert(k.trim().to_owned(), v.trim().to_owned());
        } else {
            options.insert(entry.to_owned(), String::new());
        }
    }
    Some((name.to_owned(), ConfigChain { options }))
}

/// Clock handle identifier (`vlc_clock_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct ClockId(pub u64);

/// Video output handle identifier (`vout_thread_t *`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct VoutId(pub u64);

/// Operations implemented by an audio filter module (`struct vlc_filter_operations`).
pub trait AudioFilterOps: fmt::Debug + Send + Sync {
    /// Processes one audio frame through the filter (`filter->ops->filter_audio`).
    fn filter_audio(
        &mut self,
        fmt_in: &AudioSampleFormat,
        fmt_out: &AudioSampleFormat,
        block: VlcFrame,
    ) -> Option<VlcFrame>;

    /// Drains any buffered samples from the filter (`filter_DrainAudio`).
    fn drain_audio(&mut self) -> Option<VlcFrame> {
        None
    }

    /// Flushes internal filter state (`filter_Flush`).
    fn flush(&mut self) {}

    /// Updates spatial viewpoint for Ambisonics / binaural filters (`filter_ChangeViewpoint`).
    fn change_viewpoint(&mut self, _vp: &VlcViewpoint) {}
}

/// Instantiated audio filter (`filter_t`).
#[derive(Debug)]
pub struct AudioFilter {
    pub filter_type: String,
    pub name: String,
    pub fmt_in: AudioSampleFormat,
    pub fmt_out: AudioSampleFormat,
    pub cfg: Option<ConfigChain>,
    pub ops: Box<dyn AudioFilterOps>,
    /// Populated if the filter requested a visualization `vout` during initialization.
    pub requested_vout: Option<(ClockId, VoutId)>,
}

/// Owner context passed while opening a filter (`struct filter_owner_sys`).
#[derive(Debug, Default)]
pub struct FilterOwnerSys {
    pub clock_source: Option<ClockId>,
    pub clock: Option<ClockId>,
    pub vout: Option<VoutId>,
}

/// Entry in an audio filter pipeline (`struct aout_filter`).
#[derive(Debug)]
pub struct AoutFilter {
    pub f: AudioFilter,
    pub clock: Option<ClockId>,
    pub vout: Option<VoutId>,
}

impl AoutFilter {
    pub fn new(f: AudioFilter) -> Self {
        Self {
            f,
            clock: None,
            vout: None,
        }
    }
}

/// Identifies which filter serves as `filters->rate_filter` without raw pointers.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum RateFilterRef {
    Tab(usize),
    Resampler,
}

/// Audio output filter chain (`struct aout_filters` / `aout_filters_t`).
#[derive(Debug)]
pub struct AoutFilters {
    pub rate_filter: Option<RateFilterRef>,
    pub resampler: Option<AoutFilter>,
    pub resampling: i32,
    pub clock_source: Option<ClockId>,
    pub tab: Vec<AoutFilter>,
}

/// Host/object environment callbacks used by `filters.c` (`vlc_object_t`, modules, vars, clocks, vout).
pub trait FilterHost {
    fn var_inherit_bool(&self, name: &str) -> bool;
    fn var_inherit_string(&self, name: &str) -> Option<String>;
    fn var_create_string(&mut self, name: &str);
    fn var_set_string(&mut self, name: &str, value: &str);
    fn add_visual_callback(&mut self);
    fn del_visual_callback(&mut self);
    fn request_restart(&mut self);

    fn create_slave_clock(&mut self, master: ClockId, category: EsCategory) -> Option<ClockId>;
    fn reset_clock(&mut self, clock: ClockId);
    fn set_clock_delay(&mut self, clock: ClockId, delay: VlcTick);
    fn delete_clock(&mut self, clock: ClockId);

    fn request_vout(&mut self, clock: ClockId, fmt: &VideoFormat) -> Option<VoutId>;
    fn close_vout(&mut self, vout: VoutId);

    fn probe_filter(
        &mut self,
        filter_type: &str,
        name: Option<&str>,
        fmt_in: &mut AudioSampleFormat,
        fmt_out: &mut AudioSampleFormat,
        cfg: Option<&ConfigChain>,
        owner: Option<&mut FilterOwnerSys>,
    ) -> Option<Box<dyn AudioFilterOps>>;

    fn log_msg(&mut self, _level: &str, _msg: String) {}
    fn display_error(&mut self, _title: &str, _msg: String) {}
}

/// Concatenates drained frames into a single contiguous `VlcFrame` (`block_ChainGather`).
pub fn block_chain_gather(chain: Vec<VlcFrame>) -> Option<VlcFrame> {
    let mut iter = chain.into_iter();
    let mut first = iter.next()?;
    for block in iter {
        first.data.extend_from_slice(&block.data);
        first.nb_samples = first.nb_samples.saturating_add(block.nb_samples);
        first.length = first.length.saturating_add(block.length);
    }
    Some(first)
}

/// Creates and probes an audio filter (`aout_filter_Create`).
///
/// Validates channel-count consistency when `i_physical_channels != 0`, invokes module probing,
/// and enforces `const_fmt` invariants so fixed-format probes never mutate input/output formats.
pub fn aout_filter_create<H: FilterHost + ?Sized>(
    host: &mut H,
    owner: Option<&mut FilterOwnerSys>,
    filter_type: &str,
    name: Option<&str>,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
    cfg: Option<&ConfigChain>,
    const_fmt: bool,
) -> VlcResult<AudioFilter> {
    if infmt.i_physical_channels != 0 && infmt.nb_channels() != u32::from(infmt.i_channels) {
        return Err(VlcError::InvalidArg(
            "infmt i_physical_channels does not match i_channels".to_owned(),
        ));
    }
    if outfmt.i_physical_channels != 0 && outfmt.nb_channels() != u32::from(outfmt.i_channels) {
        return Err(VlcError::InvalidArg(
            "outfmt i_physical_channels does not match i_channels".to_owned(),
        ));
    }

    let mut probed_in = infmt.clone();
    let mut probed_out = outfmt.clone();

    let (requested_vout, ops) = match owner {
        Some(owner_sys) => {
            let ops = host.probe_filter(
                filter_type,
                name,
                &mut probed_in,
                &mut probed_out,
                cfg,
                Some(owner_sys),
            );
            let vout_pair = match (owner_sys.clock, owner_sys.vout) {
                (Some(c), Some(v)) => Some((c, v)),
                _ => None,
            };
            (vout_pair, ops)
        }
        None => {
            let ops = host.probe_filter(
                filter_type,
                name,
                &mut probed_in,
                &mut probed_out,
                cfg,
                None,
            );
            (None, ops)
        }
    };

    let Some(ops) = ops else {
        if !probed_in.is_identical(infmt) || !probed_out.is_identical(outfmt) {
            return Err(VlcError::Generic(
                "failed probe modified input/output formats".to_owned(),
            ));
        }
        return Err(VlcError::NotFound(format!(
            "{filter_type} \"{}\"",
            name.unwrap_or("<any>")
        )));
    };

    if const_fmt && (!probed_in.is_identical(infmt) || !probed_out.is_identical(outfmt)) {
        return Err(VlcError::Generic(
            "const_fmt probe modified input/output formats".to_owned(),
        ));
    }

    Ok(AudioFilter {
        filter_type: filter_type.to_owned(),
        name: name.unwrap_or_default().to_owned(),
        fmt_in: probed_in,
        fmt_out: probed_out,
        cfg: cfg.cloned(),
        ops,
        requested_vout,
    })
}

fn find_converter<H: FilterHost + ?Sized>(
    host: &mut H,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
) -> VlcResult<AudioFilter> {
    aout_filter_create(
        host,
        None,
        "audio converter",
        None,
        infmt,
        outfmt,
        None,
        true,
    )
}

fn find_resampler<H: FilterHost + ?Sized>(
    host: &mut H,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
) -> VlcResult<AudioFilter> {
    let modlist = host.var_inherit_string("audio-resampler");
    aout_filter_create(
        host,
        None,
        "audio resampler",
        modlist.as_deref(),
        infmt,
        outfmt,
        None,
        true,
    )
}

/// Destroys a slice/vec of audio filters and closes any attached vouts/clocks (`aout_FiltersPipelineDestroy`).
pub fn aout_filters_pipeline_destroy<H: FilterHost + ?Sized>(
    host: &mut H,
    filters: Vec<AoutFilter>,
) {
    for entry in filters {
        drop(entry.f);
        if let Some(vout) = entry.vout {
            host.close_vout(vout);
        }
        if let Some(clock) = entry.clock {
            host.reset_clock(clock);
            host.delete_clock(clock);
        }
    }
}

fn try_format<H: FilterHost + ?Sized>(
    host: &mut H,
    codec: VlcFourcc,
    fmt: &mut AudioSampleFormat,
) -> VlcResult<AudioFilter> {
    debug_assert!(codec != fmt.i_format);
    let mut output = fmt.clone();
    output.i_format = codec;
    output.prepare();

    let filter = find_converter(host, fmt, &output)?;
    *fmt = output;
    Ok(filter)
}

/// Allocates audio format conversion filters between `infmt` and `outfmt` (`aout_FiltersPipelineCreate`).
///
/// Mirrors VLC's 3-stage reduction:
/// 1. Channel remixing (converts to `VLC_CODEC_FL32` first if needed, then `"audio renderer"` or `"audio converter"`).
/// 2. Sample rate resampling.
/// 3. Final sample format conversion.
pub fn aout_filters_pipeline_create<H: FilterHost + ?Sized>(
    host: &mut H,
    filters: &mut Vec<AoutFilter>,
    max: usize,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
) -> VlcResult<()> {
    let available = max.saturating_sub(filters.len());
    let mut created: Vec<AoutFilter> = Vec::new();
    let mut input = infmt.clone();

    if !input.is_linear() {
        host.log_msg("err", "Can't convert non linear input".to_owned());
        return Err(VlcError::Unsupported(
            "cannot convert non-linear audio input".to_owned(),
        ));
    }

    // 1. Remix channels
    if infmt.i_physical_channels != outfmt.i_physical_channels
        || infmt.i_chan_mode != outfmt.i_chan_mode
        || infmt.channel_type != outfmt.channel_type
    {
        if input.i_format != VLC_CODEC_FL32 {
            if created.len() == available {
                return pipeline_overflow(host, available, created);
            }
            match try_format(host, VLC_CODEC_FL32, &mut input) {
                Ok(f) => created.push(AoutFilter::new(f)),
                Err(e) => {
                    host.log_msg(
                        "err",
                        format!("cannot find pre-mix converter for conversion pipeline: {e}"),
                    );
                    aout_filters_pipeline_destroy(host, created);
                    return Err(e);
                }
            }
        }

        if created.len() == available {
            return pipeline_overflow(host, available, created);
        }

        let mut output = AudioSampleFormat {
            i_format: input.i_format,
            i_rate: input.i_rate,
            i_physical_channels: outfmt.i_physical_channels,
            channel_type: outfmt.channel_type,
            i_chan_mode: outfmt.i_chan_mode,
            ..AudioSampleFormat::default()
        };
        output.prepare();

        let filter_type = if infmt.channel_type != outfmt.channel_type {
            "audio renderer"
        } else {
            "audio converter"
        };

        match aout_filter_create(
            host,
            None,
            filter_type,
            None,
            &input,
            &output,
            None,
            true,
        ) {
            Ok(f) => {
                input = output;
                created.push(AoutFilter::new(f));
            }
            Err(e) => {
                host.log_msg(
                    "err",
                    format!("cannot find remixer for conversion pipeline: {e}"),
                );
                aout_filters_pipeline_destroy(host, created);
                return Err(e);
            }
        }
    }

    // 2. Resample
    if input.i_rate != outfmt.i_rate {
        if created.len() == available {
            return pipeline_overflow(host, available, created);
        }
        let mut output = input.clone();
        output.i_rate = outfmt.i_rate;

        match find_converter(host, &input, &output) {
            Ok(f) => {
                input = output;
                created.push(AoutFilter::new(f));
            }
            Err(e) => {
                host.log_msg(
                    "err",
                    format!("cannot find resampler for conversion pipeline: {e}"),
                );
                aout_filters_pipeline_destroy(host, created);
                return Err(e);
            }
        }
    }

    // 3. Final sample format conversion
    if input.i_format != outfmt.i_format {
        if created.len() == available {
            return pipeline_overflow(host, available, created);
        }
        match try_format(host, outfmt.i_format, &mut input) {
            Ok(f) => created.push(AoutFilter::new(f)),
            Err(e) => {
                host.log_msg(
                    "err",
                    format!("cannot find post-mix converter for conversion pipeline: {e}"),
                );
                aout_filters_pipeline_destroy(host, created);
                return Err(e);
            }
        }
    }

    host.log_msg("dbg", "conversion pipeline complete".to_owned());
    filters.extend(created);
    Ok(())
}

fn pipeline_overflow<H: FilterHost + ?Sized>(
    host: &mut H,
    max: usize,
    created: Vec<AoutFilter>,
) -> VlcResult<()> {
    host.log_msg(
        "err",
        format!("maximum of {max} conversion filters reached"),
    );
    host.display_error(
        "Audio filtering failed",
        format!("The maximum number of filters ({max}) was reached."),
    );
    aout_filters_pipeline_destroy(host, created);
    Err(VlcError::Generic(format!(
        "maximum of {max} conversion filters reached"
    )))
}

/// Filters an audio buffer through a slice of filters (`aout_FiltersPipelinePlay`).
pub fn aout_filters_pipeline_play(
    tab: &mut [AoutFilter],
    mut block: Option<VlcFrame>,
) -> Option<VlcFrame> {
    for entry in tab {
        let Some(cur) = block else {
            return None;
        };
        let f = &mut entry.f;
        block = f.ops.filter_audio(&f.fmt_in, &f.fmt_out, cur);
    }
    block
}

/// Drains a slice of filters (`aout_FiltersPipelineDrain`).
pub fn aout_filters_pipeline_drain(tab: &mut [AoutFilter]) -> Option<VlcFrame> {
    let mut chain = Vec::new();
    for i in 0..tab.len() {
        let mut block = tab[i].f.ops.drain_audio();
        if block.is_some() && i + 1 < tab.len() {
            block = aout_filters_pipeline_play(&mut tab[i + 1..], block);
        }
        if let Some(b) = block {
            chain.push(b);
        }
    }
    block_chain_gather(chain)
}

/// Flushes a slice of filters (`aout_FiltersPipelineFlush`).
pub fn aout_filters_pipeline_flush(tab: &mut [AoutFilter]) {
    for entry in tab {
        entry.f.ops.flush();
    }
}

/// Propagates a viewpoint update through a slice of filters (`aout_FiltersPipelineChangeViewpoint`).
pub fn aout_filters_pipeline_change_viewpoint(tab: &mut [AoutFilter], vp: &VlcViewpoint) {
    for entry in tab {
        entry.f.ops.change_viewpoint(vp);
    }
}

/// Callback for visualization selection (`VisualizationCallback`).
///
/// Maps built-in visual effect names (`dummy`, `scope`, `spectrometer`, `spectrum`, `vuMeter`)
/// to `"effect-list"` + `"audio-visual" = "visual"`, and requests an audio output restart.
pub fn visualization_callback<H: FilterHost + ?Sized>(host: &mut H, new_mode: &str) {
    let mut mode = if new_mode.is_empty() {
        "none"
    } else {
        new_mode
    };

    for &effect in &VISUAL_EFFECTS {
        if mode.eq_ignore_ascii_case(effect) {
            host.var_create_string("effect-list");
            host.var_set_string("effect-list", mode);
            mode = "visual";
            break;
        }
    }

    host.var_set_string("audio-visual", mode);
    host.request_restart();
}

/// Allocates a slave clock and video output for a visualization audio filter (`aout_filter_GetVout`).
pub fn aout_filter_get_vout<H: FilterHost + ?Sized>(
    host: &mut H,
    owner_sys: &mut FilterOwnerSys,
    fmt: &VideoFormat,
) -> VlcResult<VoutId> {
    let clock_source = owner_sys
        .clock_source
        .ok_or_else(|| VlcError::InvalidArg("clock_source must be set".to_owned()))?;
    if owner_sys.clock.is_some() || owner_sys.vout.is_some() {
        return Err(VlcError::InvalidArg(
            "aout_filter_get_vout may only be called once per filter".to_owned(),
        ));
    }

    let clock = host
        .create_slave_clock(clock_source, EsCategory::Audio)
        .ok_or(VlcError::NoMem)?;

    let mut adj_fmt = fmt.clone();
    adj_fmt.adjust_color_space();

    let Some(vout) = host.request_vout(clock, &adj_fmt) else {
        host.delete_clock(clock);
        return Err(VlcError::Generic("vout_Request failed".to_owned()));
    };

    owner_sys.clock = Some(clock);
    owner_sys.vout = Some(vout);
    Ok(vout)
}

fn append_filter<H: FilterHost + ?Sized>(
    host: &mut H,
    filter_type: &str,
    name: &str,
    filters: &mut AoutFilters,
    infmt: &mut AudioSampleFormat,
    outfmt: &AudioSampleFormat,
    cfg: Option<&ConfigChain>,
) -> VlcResult<()> {
    if filters.tab.len() >= AOUT_MAX_FILTERS {
        host.log_msg(
            "err",
            format!("maximum of {AOUT_MAX_FILTERS} filters reached"),
        );
        return Err(VlcError::Generic("maximum filters reached".to_owned()));
    }

    let mut owner_sys = FilterOwnerSys {
        clock_source: filters.clock_source,
        clock: None,
        vout: None,
    };

    let filter = match aout_filter_create(
        host,
        Some(&mut owner_sys),
        filter_type,
        Some(name),
        infmt,
        outfmt,
        cfg,
        false,
    ) {
        Ok(f) => f,
        Err(e) => {
            host.log_msg(
                "err",
                format!("cannot add user {filter_type} \"{name}\" (skipped): {e}"),
            );
            return Err(e);
        }
    };

    // Convert to the filter input format if necessary (reserving 1 slot for `filter`).
    if let Err(e) = aout_filters_pipeline_create(
        host,
        &mut filters.tab,
        AOUT_MAX_FILTERS - 1,
        infmt,
        &filter.fmt_in,
    ) {
        host.log_msg(
            "err",
            format!("cannot add user {filter_type} \"{name}\" (skipped): {e}"),
        );
        drop(filter);
        if let Some(vout) = owner_sys.vout {
            host.close_vout(vout);
        }
        if let Some(clock) = owner_sys.clock {
            host.delete_clock(clock);
        }
        return Err(e);
    }

    debug_assert!(filters.tab.len() < AOUT_MAX_FILTERS);
    let mut entry = AoutFilter::new(filter);
    entry.clock = owner_sys.clock;
    entry.vout = owner_sys.vout;
    *infmt = entry.f.fmt_out.clone();
    filters.tab.push(entry);
    Ok(())
}

/// Builds the remap filter configuration string from a WG4 remap array, or returns `None` if identity.
pub fn build_remap_filter_string(wg4_remap: &[i32; AOUT_CHANIDX_MAX]) -> Option<String> {
    let mut remap = [-1_i32; AOUT_CHAN_MAX];
    let mut needed = false;

    for (i, &src) in wg4_remap.iter().enumerate() {
        if src != i as i32 {
            needed = true;
        }
        if src >= 0 {
            if let Some(&mapped) = WG4_TO_REMAP.get(src as usize) {
                remap[i] = i32::from(mapped);
            }
        }
    }

    if !needed {
        return None;
    }

    Some(format!(
        "remap{{channel-left={},channel-right={},\
         channel-middleleft={},channel-middleright={},\
         channel-rearleft={},channel-rearright={},\
         channel-rearcenter={},channel-center={},\
         channel-lfe={},normalize=false}}",
        remap[0],
        remap[1],
        remap[2],
        remap[3],
        remap[4],
        remap[5],
        remap[6],
        remap[7],
        remap[8]
    ))
}

fn append_remap_filter<H: FilterHost + ?Sized>(
    host: &mut H,
    filters: &mut AoutFilters,
    infmt: &mut AudioSampleFormat,
    outfmt: &AudioSampleFormat,
    wg4_remap: &[i32; AOUT_CHANIDX_MAX],
) -> VlcResult<()> {
    let Some(chain_str) = build_remap_filter_string(wg4_remap) else {
        return Ok(());
    };
    let Some((name, cfg)) = config_chain_create(&chain_str) else {
        return Err(VlcError::Generic("invalid remap config chain".to_owned()));
    };
    append_filter(
        host,
        "audio filter",
        &name,
        filters,
        infmt,
        outfmt,
        Some(&cfg),
    )
}

/// Sets up a chain of audio filters with an optional master clock (`aout_FiltersNewWithClock`).
pub fn aout_filters_new_with_clock<H: FilterHost + ?Sized>(
    host: &mut H,
    clock: Option<ClockId>,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
    cfg: Option<&AoutFiltersCfg>,
) -> VlcResult<AoutFilters> {
    let mut filters = AoutFilters {
        rate_filter: None,
        resampler: None,
        resampling: 0,
        clock_source: clock,
        tab: Vec::with_capacity(AOUT_MAX_FILTERS),
    };

    let mut input_format = infmt.clone();
    let mut output_format = outfmt.clone();

    host.add_visual_callback();

    let cleanup = |host: &mut H, f: AoutFilters| {
        aout_filters_pipeline_destroy(host, f.tab);
        host.del_visual_callback();
    };

    if !outfmt.is_linear() {
        // Non-linear output: just convert formats, no filters/visualizations.
        if !infmt.is_identical(outfmt) {
            match find_converter(host, infmt, outfmt) {
                Ok(f) => filters.tab.push(AoutFilter::new(f)),
                Err(e) => {
                    host.log_msg("err", format!("cannot setup pass-through: {e}"));
                    cleanup(host, filters);
                    return Err(e);
                }
            }
        }
        return Ok(filters);
    }

    if outfmt.nb_channels() == 0 {
        host.log_msg(
            "warn",
            "No output channel mask, cannot setup filters".to_owned(),
        );
        cleanup(host, filters);
        return Err(VlcError::InvalidArg("output channel mask is empty".to_owned()));
    }

    if output_format.channel_type != AudioChannelType::Bitmap {
        cleanup(host, filters);
        return Err(VlcError::InvalidArg(
            "output channel_type must be Bitmap".to_owned(),
        ));
    }

    if input_format.channel_type != output_format.channel_type {
        // Do channel type conversion before any filters since converters/filters handle Bitmap.
        output_format.i_rate = input_format.i_rate;
        if aout_filters_pipeline_create(
            host,
            &mut filters.tab,
            AOUT_MAX_FILTERS,
            &input_format,
            &output_format,
        )
        .is_err()
        {
            host.log_msg(
                "warn",
                "cannot setup audio renderer pipeline".to_owned(),
            );
            input_format.channel_type = AudioChannelType::Bitmap;
            input_format.prepare();
        } else {
            input_format = output_format.clone();
        }
    }

    if input_format.nb_channels() == 0 {
        // Input channel map is unknown: apply WAVE layout and convert.
        host.log_msg(
            "info",
            "unknown channel map, using the WAVE channel layout.".to_owned(),
        );
        if input_format.i_channels == 0 {
            cleanup(host, filters);
            return Err(VlcError::InvalidArg("input i_channels must be > 0".to_owned()));
        }
        let mut input_phys_format = input_format.clone();
        input_phys_format.set_wave_physical_channels();

        match find_converter(host, &input_format, &input_phys_format) {
            Ok(f) => {
                input_format = input_phys_format;
                filters.tab.push(AoutFilter::new(f));
            }
            Err(e) => {
                host.log_msg("err", format!("cannot find channel converter: {e}"));
                cleanup(host, filters);
                return Err(e);
            }
        }
    }

    // Parse user filter lists.
    if host.var_inherit_bool("audio-time-stretch")
        && append_filter(
            host,
            "audio filter",
            "scaletempo",
            &mut filters,
            &mut input_format,
            &output_format,
            None,
        )
        .is_ok()
    {
        filters.rate_filter = Some(RateFilterRef::Tab(filters.tab.len() - 1));
    }

    if let Some(cfg) = cfg {
        let _ = append_remap_filter(
            host,
            &mut filters,
            &mut input_format,
            &output_format,
            &cfg.remap,
        );
    }

    if let Some(str_list) = host.var_inherit_string("audio-filter") {
        for name in str_list.split([' ', ':']) {
            let _ = append_filter(
                host,
                "audio filter",
                name,
                &mut filters,
                &mut input_format,
                &output_format,
                None,
            );
        }
    }

    if let Some(visual) = host.var_inherit_string("audio-visual") {
        if !visual.eq_ignore_ascii_case("none") {
            let _ = append_filter(
                host,
                "visualization",
                &visual,
                &mut filters,
                &mut input_format,
                &output_format,
                None,
            );
        }
    }

    // Convert to the output format (minus resampling) if necessary.
    output_format.i_rate = input_format.i_rate;
    if let Err(e) = aout_filters_pipeline_create(
        host,
        &mut filters.tab,
        AOUT_MAX_FILTERS,
        &input_format,
        &output_format,
    ) {
        host.log_msg("err", format!("cannot setup filtering pipeline: {e}"));
        cleanup(host, filters);
        return Err(e);
    }
    input_format = output_format.clone();

    // Insert the resampler.
    output_format.i_rate = outfmt.i_rate;
    debug_assert!(output_format.is_identical(outfmt));
    filters.resampler = find_resampler(host, &input_format, &output_format)
        .ok()
        .map(AoutFilter::new);
    if filters.resampler.is_none() && input_format.i_rate != outfmt.i_rate {
        host.log_msg("err", "cannot setup a resampler".to_owned());
        cleanup(host, filters);
        return Err(VlcError::NotFound("audio resampler".to_owned()));
    }
    if filters.rate_filter.is_none() && filters.resampler.is_some() {
        filters.rate_filter = Some(RateFilterRef::Resampler);
    }

    Ok(filters)
}

/// Sets up a chain of audio filters without a clock (`aout_FiltersNew`).
pub fn aout_filters_new<H: FilterHost + ?Sized>(
    host: &mut H,
    infmt: &AudioSampleFormat,
    outfmt: &AudioSampleFormat,
    cfg: Option<&AoutFiltersCfg>,
) -> VlcResult<AoutFilters> {
    aout_filters_new_with_clock(host, None, infmt, outfmt, cfg)
}

/// Destroys a chain of audio filters (`aout_FiltersDelete`).
pub fn aout_filters_delete<H: FilterHost + ?Sized>(host: &mut H, filters: AoutFilters) {
    if let Some(resampler) = filters.resampler {
        aout_filters_pipeline_destroy(host, vec![resampler]);
    }
    aout_filters_pipeline_destroy(host, filters.tab);
    host.del_visual_callback();
}

/// Resets slave clocks attached to filters (`aout_FiltersResetClock`).
pub fn aout_filters_reset_clock<H: FilterHost + ?Sized>(host: &mut H, filters: &AoutFilters) {
    debug_assert!(filters.clock_source.is_some());
    for entry in &filters.tab {
        if let Some(clock) = entry.clock {
            host.reset_clock(clock);
        }
    }
}

/// Sets clock delay on slave clocks attached to filters (`aout_FiltersSetClockDelay`).
pub fn aout_filters_set_clock_delay<H: FilterHost + ?Sized>(
    host: &mut H,
    filters: &AoutFilters,
    delay: VlcTick,
) {
    debug_assert!(filters.clock_source.is_some());
    for entry in &filters.tab {
        if let Some(clock) = entry.clock {
            host.set_clock_delay(clock, delay);
        }
    }
}

/// Returns true if a resampler filter is active (`aout_FiltersCanResample`).
pub fn aout_filters_can_resample(filters: &AoutFilters) -> bool {
    filters.resampler.is_some()
}

/// Adjusts dynamic resampling offset in Hz (`aout_FiltersAdjustResampling`).
///
/// Passing `adjust == 0` resets `resampling` to `0`. Returns `true` while non-zero resampling
/// is active, or `false` if no resampler is available or resampling returned to `0`.
pub fn aout_filters_adjust_resampling(filters: &mut AoutFilters, adjust: i32) -> bool {
    if filters.resampler.is_none() {
        return false;
    }
    if adjust != 0 {
        filters.resampling += adjust;
    } else {
        filters.resampling = 0;
    }
    filters.resampling != 0
}

fn rate_filter_mut(filters: &mut AoutFilters) -> Option<&mut AudioFilter> {
    match filters.rate_filter? {
        RateFilterRef::Tab(idx) => filters.tab.get_mut(idx).map(|e| &mut e.f),
        RateFilterRef::Resampler => filters.resampler.as_mut().map(|e| &mut e.f),
    }
}

/// Filters an audio block through the filter chain and optional resampler (`aout_FiltersPlay`).
///
/// When `rate != 1.0`, temporarily scales the `rate_filter` input sample rate by `rate`
/// (dropping the block if no `rate_filter` exists, e.g. non-linear pass-through).
pub fn aout_filters_play(
    filters: &mut AoutFilters,
    block: VlcFrame,
    rate: f32,
) -> Option<VlcFrame> {
    let mut nominal_rate: Option<u32> = None;

    if rate != 1.0 {
        let Some(rate_filter) = rate_filter_mut(filters) else {
            // Without linear rate filter, non-nominal playback rate is impossible: drop block.
            drop(block);
            return None;
        };
        let orig = rate_filter.fmt_in.i_rate;
        nominal_rate = Some(orig);
        let scaled = ((orig as f64) * f64::from(rate)).round();
        rate_filter.fmt_in.i_rate = if scaled <= 0.0 {
            0
        } else if scaled >= f64::from(u32::MAX) {
            u32::MAX
        } else {
            scaled as u32
        };
    }

    let mut out = aout_filters_pipeline_play(&mut filters.tab, Some(block));

    let resampling = filters.resampling;
    if let Some(resampler) = filters.resampler.as_mut() {
        let saved_rate = resampler.f.fmt_in.i_rate;
        resampler.f.fmt_in.i_rate = saved_rate.saturating_add_signed(resampling);
        out = resampler.f.ops.filter_audio(
            &resampler.f.fmt_in,
            &resampler.f.fmt_out,
            match out {
                Some(b) => b,
                None => {
                    resampler.f.fmt_in.i_rate = saved_rate;
                    if let Some(orig) = nominal_rate {
                        if let Some(rf) = rate_filter_mut(filters) {
                            rf.fmt_in.i_rate = orig;
                        }
                    }
                    return None;
                }
            },
        );
        resampler.f.fmt_in.i_rate = saved_rate;
    }

    if let Some(orig) = nominal_rate {
        if let Some(rf) = rate_filter_mut(filters) {
            rf.fmt_in.i_rate = orig;
        }
    }

    out
}

/// Drains all filters and the resampler, gathering any remaining samples (`aout_FiltersDrain`).
pub fn aout_filters_drain(filters: &mut AoutFilters) -> Option<VlcFrame> {
    let block = aout_filters_pipeline_drain(&mut filters.tab);
    let resampling = filters.resampling;

    if let Some(resampler) = filters.resampler.as_mut() {
        let mut chain = Vec::new();
        let saved_rate = resampler.f.fmt_in.i_rate;
        resampler.f.fmt_in.i_rate = saved_rate.saturating_add_signed(resampling);

        if let Some(b) = block {
            if let Some(resampled) =
                resampler
                    .f
                    .ops
                    .filter_audio(&resampler.f.fmt_in, &resampler.f.fmt_out, b)
            {
                chain.push(resampled);
            }
        }
        if let Some(drained) = resampler.f.ops.drain_audio() {
            chain.push(drained);
        }

        resampler.f.fmt_in.i_rate = saved_rate;
        block_chain_gather(chain)
    } else {
        block
    }
}

/// Flushes all filters and the resampler (`aout_FiltersFlush`).
pub fn aout_filters_flush(filters: &mut AoutFilters) {
    aout_filters_pipeline_flush(&mut filters.tab);
    if let Some(resampler) = filters.resampler.as_mut() {
        resampler.f.ops.flush();
    }
}

/// Updates the spatial viewpoint across the filter chain (`aout_FiltersChangeViewpoint`).
pub fn aout_filters_change_viewpoint(filters: &mut AoutFilters, vp: &VlcViewpoint) {
    aout_filters_pipeline_change_viewpoint(&mut filters.tab, vp);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    #[derive(Debug, Default)]
    struct FilterEvents {
        flushed: usize,
        last_vp: Option<VlcViewpoint>,
    }

    #[derive(Debug)]
    struct MockFilterOps {
        tag: &'static str,
        drained_once: bool,
        events: Arc<Mutex<FilterEvents>>,
    }

    impl MockFilterOps {
        fn new(tag: &'static str, events: Arc<Mutex<FilterEvents>>) -> Self {
            Self {
                tag,
                drained_once: false,
                events,
            }
        }
    }

    impl AudioFilterOps for MockFilterOps {
        fn filter_audio(
            &mut self,
            fmt_in: &AudioSampleFormat,
            _fmt_out: &AudioSampleFormat,
            mut block: VlcFrame,
        ) -> Option<VlcFrame> {
            if self.tag == "resampler" {
                // Encode observed input rate into flags so tests can assert temporary rate adjustments.
                block.flags = fmt_in.i_rate;
            }
            Some(block)
        }

        fn drain_audio(&mut self) -> Option<VlcFrame> {
            if !self.drained_once {
                self.drained_once = true;
                let mut f = VlcFrame::new(vec![0xAA, 0xBB]);
                f.nb_samples = 1;
                Some(f)
            } else {
                None
            }
        }

        fn flush(&mut self) {
            if let Ok(mut ev) = self.events.lock() {
                ev.flushed += 1;
            }
        }

        fn change_viewpoint(&mut self, vp: &VlcViewpoint) {
            if let Ok(mut ev) = self.events.lock() {
                ev.last_vp = Some(*vp);
            }
        }
    }

    #[derive(Debug, Default)]
    struct MockHost {
        vars: HashMap<String, String>,
        bools: HashMap<String, bool>,
        visual_callbacks: usize,
        restarts: usize,
        next_id: u64,
        clocks_deleted: Vec<ClockId>,
        vouts_closed: Vec<VoutId>,
        allow_resampler: bool,
        events: Arc<Mutex<FilterEvents>>,
    }

    impl FilterHost for MockHost {
        fn var_inherit_bool(&self, name: &str) -> bool {
            self.bools.get(name).copied().unwrap_or(false)
        }

        fn var_inherit_string(&self, name: &str) -> Option<String> {
            self.vars.get(name).cloned()
        }

        fn var_create_string(&mut self, name: &str) {
            self.vars.entry(name.to_owned()).or_default();
        }

        fn var_set_string(&mut self, name: &str, value: &str) {
            self.vars.insert(name.to_owned(), value.to_owned());
        }

        fn add_visual_callback(&mut self) {
            self.visual_callbacks += 1;
        }

        fn del_visual_callback(&mut self) {
            self.visual_callbacks = self.visual_callbacks.saturating_sub(1);
        }

        fn request_restart(&mut self) {
            self.restarts += 1;
        }

        fn create_slave_clock(&mut self, _master: ClockId, _category: EsCategory) -> Option<ClockId> {
            self.next_id += 1;
            Some(ClockId(self.next_id))
        }

        fn reset_clock(&mut self, _clock: ClockId) {}

        fn set_clock_delay(&mut self, _clock: ClockId, _delay: VlcTick) {}

        fn delete_clock(&mut self, clock: ClockId) {
            self.clocks_deleted.push(clock);
        }

        fn request_vout(&mut self, _clock: ClockId, _fmt: &VideoFormat) -> Option<VoutId> {
            self.next_id += 1;
            Some(VoutId(self.next_id))
        }

        fn close_vout(&mut self, vout: VoutId) {
            self.vouts_closed.push(vout);
        }

        fn probe_filter(
            &mut self,
            filter_type: &str,
            name: Option<&str>,
            fmt_in: &mut AudioSampleFormat,
            fmt_out: &mut AudioSampleFormat,
            _cfg: Option<&ConfigChain>,
            owner: Option<&mut FilterOwnerSys>,
        ) -> Option<Box<dyn AudioFilterOps>> {
            let events = Arc::clone(&self.events);
            match filter_type {
                "audio converter" => Some(Box::new(MockFilterOps::new("converter", events))),
                "audio resampler" if self.allow_resampler => {
                    Some(Box::new(MockFilterOps::new("resampler", events)))
                }
                "audio filter" if name == Some("scaletempo") => {
                    *fmt_out = fmt_in.clone();
                    Some(Box::new(MockFilterOps::new("scaletempo", events)))
                }
                "visualization" => {
                    if let Some(owner_sys) = owner {
                        let vfmt = VideoFormat {
                            i_width: 640,
                            i_height: 480,
                            i_visible_width: 640,
                            i_visible_height: 480,
                            ..VideoFormat::default()
                        };
                        let _ = aout_filter_get_vout(self, owner_sys, &vfmt).ok()?;
                    }
                    *fmt_out = fmt_in.clone();
                    Some(Box::new(MockFilterOps::new("visual", events)))
                }
                _ => None,
            }
        }
    }

    fn stereo_fmt(codec: VlcFourcc, rate: u32) -> AudioSampleFormat {
        let mut f = AudioSampleFormat {
            i_format: codec,
            i_rate: rate,
            i_physical_channels: AOUT_CHANS_STEREO,
            channel_type: AudioChannelType::Bitmap,
            ..AudioSampleFormat::default()
        };
        f.prepare();
        f
    }

    #[test]
    fn pipeline_creation_resampling_and_playback_rate() {
        let mut host = MockHost {
            allow_resampler: true,
            ..MockHost::default()
        };
        let infmt = stereo_fmt(VLC_CODEC_S16N, 44_100);
        let outfmt = stereo_fmt(VLC_CODEC_FL32, 48_000);

        let mut filters = aout_filters_new(&mut host, &infmt, &outfmt, None).unwrap();
        assert_eq!(filters.tab.len(), 1);
        assert!(aout_filters_can_resample(&filters));
        assert_eq!(filters.rate_filter, Some(RateFilterRef::Resampler));

        assert!(aout_filters_adjust_resampling(&mut filters, 120));
        let frame = VlcFrame::new(vec![1, 2, 3, 4]);
        let out = aout_filters_play(&mut filters, frame, 1.5).unwrap();
        // Nominal 44100 * 1.5 = 66150, plus resampling +120 = 66270.
        assert_eq!(out.flags, 66_270);
        // Nominal rate must be restored after play().
        assert_eq!(filters.resampler.as_ref().unwrap().f.fmt_in.i_rate, 44_100);

        assert!(!aout_filters_adjust_resampling(&mut filters, 0));
        let drained = aout_filters_drain(&mut filters).unwrap();
        assert_eq!(drained.data, vec![0xAA, 0xBB, 0xAA, 0xBB]);
        assert_eq!(drained.nb_samples, 2);

        aout_filters_delete(&mut host, filters);
        assert_eq!(host.visual_callbacks, 0);
    }

    #[test]
    fn remap_and_visualization_callback_semantics() {
        let mut remap = AOUT_CHAN_REMAP_INIT;
        assert!(build_remap_filter_string(&remap).is_none());

        // Swap left (0) and right (1)
        remap[0] = 1;
        remap[1] = 0;
        let chain = build_remap_filter_string(&remap).unwrap();
        let (name, cfg) = config_chain_create(&chain).unwrap();
        assert_eq!(name, "remap");
        assert_eq!(cfg.options.get("channel-left").map(String::as_str), Some("2"));
        assert_eq!(cfg.options.get("channel-right").map(String::as_str), Some("0"));
        assert_eq!(cfg.options.get("normalize").map(String::as_str), Some("false"));

        let mut host = MockHost::default();
        visualization_callback(&mut host, "spectrum");
        assert_eq!(host.vars.get("effect-list").map(String::as_str), Some("spectrum"));
        assert_eq!(host.vars.get("audio-visual").map(String::as_str), Some("visual"));
        assert_eq!(host.restarts, 1);
    }

    #[test]
    fn nonlinear_passthrough_drops_non_nominal_rate() {
        let mut host = MockHost::default();
        let mut spdif = AudioSampleFormat {
            i_format: VlcFourcc::from_bytes(*b"spdi"),
            i_rate: 48_000,
            i_physical_channels: AOUT_CHANS_STEREO,
            i_channels: 2,
            ..AudioSampleFormat::default()
        };
        spdif.prepare();
        assert!(!spdif.is_linear());

        let mut filters = aout_filters_new(&mut host, &spdif, &spdif, None).unwrap();
        assert!(!aout_filters_can_resample(&filters));
        assert!(aout_filters_play(&mut filters, VlcFrame::new(vec![0; 8]), 1.25).is_none());
        assert!(aout_filters_play(&mut filters, VlcFrame::new(vec![0; 8]), 1.0).is_some());
        aout_filters_delete(&mut host, filters);
    }

    #[test]
    fn visual_vout_clock_lifecycle_on_delete() {
        let mut host = MockHost {
            allow_resampler: true,
            ..MockHost::default()
        };
        host.vars
            .insert("audio-visual".to_owned(), "visual".to_owned());

        let fmt = stereo_fmt(VLC_CODEC_FL32, 48_000);
        let mut filters =
            aout_filters_new_with_clock(&mut host, Some(ClockId(99)), &fmt, &fmt, None).unwrap();
        assert_eq!(filters.tab.len(), 1);
        assert!(filters.tab[0].clock.is_some());
        assert!(filters.tab[0].vout.is_some());

        let expected_clock = filters.tab[0].clock.unwrap();
        let expected_vout = filters.tab[0].vout.unwrap();
        aout_filters_set_clock_delay(&mut host, &filters, vlc_tick_from_ms(20));
        aout_filters_reset_clock(&mut host, &filters);
        let vp = VlcViewpoint {
            yaw: 45.0,
            pitch: -10.0,
            roll: 0.0,
            fov: FIELD_OF_VIEW_DEGREES_DEFAULT,
        };
        aout_filters_change_viewpoint(&mut filters, &vp);
        aout_filters_flush(&mut filters);
        assert_eq!(host.events.lock().unwrap().flushed, 2);
        assert_eq!(host.events.lock().unwrap().last_vp, Some(vp));

        aout_filters_delete(&mut host, filters);

        assert_eq!(host.clocks_deleted, vec![expected_clock]);
        assert_eq!(host.vouts_closed, vec![expected_vout]);
    }
}
