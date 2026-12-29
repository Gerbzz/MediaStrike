//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/swresample.c`
//! (and its companion header `modules/audio_filter/channel_mixer/swresample.h`).
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/channel_mixer/swresample.c` (~192 LOC)
//! - Copyright © 2026 VideoLabs, VLC authors and VideoLAN (`ISC`)
//! - Part of VideoLAN VLC (`LGPL-2.1-or-later` / `GPL-2.0-or-later`)
//!
//! Implements the VLC `swresample` audio channel-remapping and sample-format
//! conversion filter (`CreateMatrixMixer`, `MatrixMix`, `Close`,
//! `VLCtoLibavLayout`, `VLCFormatToLibav`) in 100% safe pure Rust.

use std::f64::consts::FRAC_1_SQRT_2;

use crate::prelude::*;

/// Bitmask of physical audio channels (`vlc_channel_mask`, `uint16_t`).
pub type VlcChannelMask = u16;

// Physical audio channel flags from `include/vlc_es.h`.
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
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_2_1: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_LFE;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Maximum number of mapped channels in VLC (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

/// WG4 internal audio channel order expected by VLC (`pi_vlc_chan_order_wg4` in `include/vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [VlcChannelMask; AOUT_CHAN_MAX] = [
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

// FFmpeg `libavutil/channel_layout.h` bit masks (`AV_CH_*`).
pub const AV_CH_FRONT_LEFT: u64 = 1 << 0;
pub const AV_CH_FRONT_RIGHT: u64 = 1 << 1;
pub const AV_CH_FRONT_CENTER: u64 = 1 << 2;
pub const AV_CH_LOW_FREQUENCY: u64 = 1 << 3;
pub const AV_CH_BACK_LEFT: u64 = 1 << 4;
pub const AV_CH_BACK_RIGHT: u64 = 1 << 5;
pub const AV_CH_FRONT_LEFT_OF_CENTER: u64 = 1 << 6;
pub const AV_CH_FRONT_RIGHT_OF_CENTER: u64 = 1 << 7;
pub const AV_CH_BACK_CENTER: u64 = 1 << 8;
pub const AV_CH_SIDE_LEFT: u64 = 1 << 9;
pub const AV_CH_SIDE_RIGHT: u64 = 1 << 10;
pub const AV_CH_TOP_CENTER: u64 = 1 << 11;
pub const AV_CH_TOP_FRONT_LEFT: u64 = 1 << 12;
pub const AV_CH_TOP_FRONT_CENTER: u64 = 1 << 13;
pub const AV_CH_TOP_FRONT_RIGHT: u64 = 1 << 14;
pub const AV_CH_TOP_BACK_LEFT: u64 = 1 << 15;
pub const AV_CH_TOP_BACK_CENTER: u64 = 1 << 16;
pub const AV_CH_TOP_BACK_RIGHT: u64 = 1 << 17;
pub const AV_CH_STEREO_LEFT: u64 = 1 << 29;
pub const AV_CH_STEREO_RIGHT: u64 = 1 << 30;

/// Mapping entry between libavutil channel bit and VLC channel mask (`pi_channels_map` in `avcommon.h`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct ChannelMapEntry {
    pub lavc_channel: u64,
    pub vlc_channel: VlcChannelMask,
}

/// Exact table from `modules/codec/avcodec/avcommon.h`.
pub const PI_CHANNELS_MAP: [ChannelMapEntry; 20] = [
    ChannelMapEntry { lavc_channel: AV_CH_FRONT_LEFT, vlc_channel: AOUT_CHAN_LEFT },
    ChannelMapEntry { lavc_channel: AV_CH_FRONT_RIGHT, vlc_channel: AOUT_CHAN_RIGHT },
    ChannelMapEntry { lavc_channel: AV_CH_FRONT_CENTER, vlc_channel: AOUT_CHAN_CENTER },
    ChannelMapEntry { lavc_channel: AV_CH_LOW_FREQUENCY, vlc_channel: AOUT_CHAN_LFE },
    ChannelMapEntry { lavc_channel: AV_CH_BACK_LEFT, vlc_channel: AOUT_CHAN_REARLEFT },
    ChannelMapEntry { lavc_channel: AV_CH_BACK_RIGHT, vlc_channel: AOUT_CHAN_REARRIGHT },
    ChannelMapEntry { lavc_channel: AV_CH_FRONT_LEFT_OF_CENTER, vlc_channel: AOUT_CHAN_FRONT_LEFT_CENTER },
    ChannelMapEntry { lavc_channel: AV_CH_FRONT_RIGHT_OF_CENTER, vlc_channel: AOUT_CHAN_FRONT_RIGHT_CENTER },
    ChannelMapEntry { lavc_channel: AV_CH_BACK_CENTER, vlc_channel: AOUT_CHAN_REARCENTER },
    ChannelMapEntry { lavc_channel: AV_CH_SIDE_LEFT, vlc_channel: AOUT_CHAN_MIDDLELEFT },
    ChannelMapEntry { lavc_channel: AV_CH_SIDE_RIGHT, vlc_channel: AOUT_CHAN_MIDDLERIGHT },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_CENTER, vlc_channel: AOUT_CHAN_TOP_CENTER },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_FRONT_LEFT, vlc_channel: AOUT_CHAN_TOP_FRONT_LEFT },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_FRONT_CENTER, vlc_channel: AOUT_CHAN_TOP_FRONT_CENTER },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_FRONT_RIGHT, vlc_channel: AOUT_CHAN_TOP_FRONT_RIGHT },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_BACK_LEFT, vlc_channel: 0 },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_BACK_CENTER, vlc_channel: 0 },
    ChannelMapEntry { lavc_channel: AV_CH_TOP_BACK_RIGHT, vlc_channel: 0 },
    ChannelMapEntry { lavc_channel: AV_CH_STEREO_LEFT, vlc_channel: 0 },
    ChannelMapEntry { lavc_channel: AV_CH_STEREO_RIGHT, vlc_channel: 0 },
];

// Native PCM FourCC constants from `include/vlc_fourcc.h`.
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;

#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Mirror of FFmpeg `enum AVSampleFormat`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
#[repr(i32)]
pub enum AvSampleFormat {
    #[default]
    None = -1,
    U8 = 0,
    S16 = 1,
    S32 = 2,
    Flt = 3,
    Dbl = 4,
    U8P = 5,
    S16P = 6,
    S32P = 7,
    FltP = 8,
    DblP = 9,
}

impl AvSampleFormat {
    /// Returns the number of bytes per single sample in this format.
    pub const fn bytes_per_sample(self) -> usize {
        match self {
            Self::None => 0,
            Self::U8 | Self::U8P => 1,
            Self::S16 | Self::S16P => 2,
            Self::S32 | Self::S32P | Self::Flt | Self::FltP => 4,
            Self::Dbl | Self::DblP => 8,
        }
    }

    /// Returns whether this sample format stores channels in separate planes.
    pub const fn is_planar(self) -> bool {
        matches!(self, Self::U8P | Self::S16P | Self::S32P | Self::FltP | Self::DblP)
    }
}

/// Mirror of `enum audio_channel_type_t` in `include/vlc_es.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Mirror of `struct audio_format_t` in `include/vlc_es.h`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bytes_per_frame: 0,
            frame_length: 0,
            bits_per_sample: 32,
            block_align: 0,
            channels: 2,
        }
    }
}

/// Mirror of `struct AVChannelCustom` in `libavutil/channel_layout.h`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Default)]
pub struct AvChannelCustom {
    pub id: u32,
}

/// Mirror of `struct AVChannelLayout` custom channel map (`AV_CHANNEL_ORDER_CUSTOM`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AvChannelLayout {
    pub nb_channels: usize,
    pub map: Vec<AvChannelCustom>,
}

impl AvChannelLayout {
    /// Initializes a custom channel layout with `nb_channels` entries (`av_channel_layout_custom_init`).
    pub fn custom_init(nb_channels: usize) -> Self {
        Self {
            nb_channels,
            map: vec![AvChannelCustom::default(); nb_channels],
        }
    }

    /// Resets the channel layout (`av_channel_layout_uninit`).
    pub fn uninit(&mut self) {
        self.nb_channels = 0;
        self.map.clear();
    }
}

/// Converts a VLC physical channel mask into an `AvChannelLayout` ordered by `PI_VLC_CHAN_ORDER_WG4`.
///
/// Exact port of `VLCtoLibavLayout` in `modules/audio_filter/channel_mixer/swresample.c`.
pub fn vlc_to_libav_layout(mut mask: VlcChannelMask) -> VlcResult<AvChannelLayout> {
    let nb_channels = mask.count_ones() as usize;
    let mut layout = AvChannelLayout::custom_init(nb_channels);

    let mut av_idx = 0usize;
    for &wg4_chan in &PI_VLC_CHAN_ORDER_WG4 {
        let channel = mask & wg4_chan;
        if channel == 0 {
            continue;
        }
        for entry in &PI_CHANNELS_MAP {
            if entry.vlc_channel == channel {
                layout.map[av_idx].id = entry.lavc_channel.trailing_zeros();
                mask &= !wg4_chan;
                av_idx += 1;
                break;
            }
        }
    }

    if mask != 0 {
        layout.uninit();
        return Err(VlcError::Generic(format!(
            "unmapped VLC channel mask bits remaining: 0x{mask:04x}"
        )));
    }

    Ok(layout)
}

/// Maps a VLC audio FourCC to the corresponding libav `AvSampleFormat`.
///
/// Exact port of `VLCFormatToLibav` in `modules/audio_filter/channel_mixer/swresample.c`.
pub fn vlc_format_to_libav(format: VlcFourcc) -> AvSampleFormat {
    const TABLE: [(AvSampleFormat, VlcFourcc); 10] = [
        (AvSampleFormat::U8, VLC_CODEC_U8),
        (AvSampleFormat::S16, VLC_CODEC_S16N),
        (AvSampleFormat::S32, VLC_CODEC_S32N),
        (AvSampleFormat::Flt, VLC_CODEC_FL32),
        (AvSampleFormat::Dbl, VLC_CODEC_FL64),
        (AvSampleFormat::U8P, VLC_CODEC_U8),
        (AvSampleFormat::S16P, VLC_CODEC_S16N),
        (AvSampleFormat::S32P, VLC_CODEC_S32N),
        (AvSampleFormat::FltP, VLC_CODEC_FL32),
        (AvSampleFormat::DblP, VLC_CODEC_FL64),
    ];

    for (av_fmt, fcc) in TABLE {
        if fcc == format {
            return av_fmt;
        }
    }

    AvSampleFormat::None
}

// FFmpeg `enum AVChannel` numeric IDs matching `av_channel_id = trailing_zeros(AV_CH_*)`.
const AV_CHAN_FRONT_LEFT: u32 = 0;
const AV_CHAN_FRONT_RIGHT: u32 = 1;
const AV_CHAN_FRONT_CENTER: u32 = 2;
const AV_CHAN_LOW_FREQUENCY: u32 = 3;
const AV_CHAN_BACK_LEFT: u32 = 4;
const AV_CHAN_BACK_RIGHT: u32 = 5;
const AV_CHAN_FRONT_LEFT_OF_CENTER: u32 = 6;
const AV_CHAN_FRONT_RIGHT_OF_CENTER: u32 = 7;
const AV_CHAN_BACK_CENTER: u32 = 8;
const AV_CHAN_SIDE_LEFT: u32 = 9;
const AV_CHAN_SIDE_RIGHT: u32 = 10;
const AV_CHAN_TOP_CENTER: u32 = 11;
const AV_CHAN_TOP_FRONT_LEFT: u32 = 12;
const AV_CHAN_TOP_FRONT_CENTER: u32 = 13;
const AV_CHAN_TOP_FRONT_RIGHT: u32 = 14;

/// Pure-Rust channel-remapping and sample-format conversion engine (`SwrContext` subset).
#[derive(Debug, Clone)]
pub struct SwrMatrixContext {
    pub in_layout: AvChannelLayout,
    pub out_layout: AvChannelLayout,
    pub in_fmt: AvSampleFormat,
    pub out_fmt: AvSampleFormat,
    pub sample_rate: u32,
    /// Row-major rematrix coefficients `matrix[out_ch][in_ch]`.
    pub matrix: Vec<Vec<f64>>,
}

impl SwrMatrixContext {
    /// Initializes a channel remapping matrix context (`swr_alloc` + `av_opt_set_*` + `swr_init`).
    pub fn init(
        in_layout: AvChannelLayout,
        out_layout: AvChannelLayout,
        in_fmt: AvSampleFormat,
        out_fmt: AvSampleFormat,
        sample_rate: u32,
    ) -> VlcResult<Self> {
        if in_layout.nb_channels == 0 || out_layout.nb_channels == 0 {
            return Err(VlcError::InvalidArg("channel count must be non-zero".into()));
        }
        if in_fmt == AvSampleFormat::None || out_fmt == AvSampleFormat::None {
            return Err(VlcError::Unsupported("unsupported sample format".into()));
        }
        if sample_rate == 0 {
            return Err(VlcError::InvalidArg("sample rate must be non-zero".into()));
        }

        let matrix = build_rematrix(&in_layout, &out_layout);
        Ok(Self {
            in_layout,
            out_layout,
            in_fmt,
            out_fmt,
            sample_rate,
            matrix,
        })
    }

    /// Converts and remaps `nb_samples` audio frames (`swr_convert`).
    pub fn convert(&self, input: &[u8], output: &mut [u8], nb_samples: usize) -> VlcResult<usize> {
        let in_ch = self.in_layout.nb_channels;
        let out_ch = self.out_layout.nb_channels;
        let in_bps = self.in_fmt.bytes_per_sample();
        let out_bps = self.out_fmt.bytes_per_sample();

        let expected_in = nb_samples
            .checked_mul(in_ch)
            .and_then(|n| n.checked_mul(in_bps))
            .ok_or(VlcError::InvalidArg("input sample size overflow".into()))?;
        let expected_out = nb_samples
            .checked_mul(out_ch)
            .and_then(|n| n.checked_mul(out_bps))
            .ok_or(VlcError::InvalidArg("output sample size overflow".into()))?;

        if input.len() < expected_in {
            return Err(VlcError::InvalidArg(format!(
                "input buffer too small: got {}, need {expected_in}",
                input.len()
            )));
        }
        if output.len() < expected_out {
            return Err(VlcError::InvalidArg(format!(
                "output buffer too small: got {}, need {expected_out}",
                output.len()
            )));
        }

        let mut in_samples = vec![0.0_f64; in_ch];
        for s in 0..nb_samples {
            for (c, slot) in in_samples.iter_mut().enumerate() {
                let byte_offset = if self.in_fmt.is_planar() {
                    (c * nb_samples + s) * in_bps
                } else {
                    (s * in_ch + c) * in_bps
                };
                *slot = read_sample_f64(self.in_fmt, &input[byte_offset..byte_offset + in_bps]);
            }

            for (o, row) in self.matrix.iter().enumerate() {
                let mut acc = 0.0_f64;
                for (i, &coeff) in row.iter().enumerate() {
                    if coeff != 0.0 {
                        acc += coeff * in_samples[i];
                    }
                }
                let out_offset = if self.out_fmt.is_planar() {
                    (o * nb_samples + s) * out_bps
                } else {
                    (s * out_ch + o) * out_bps
                };
                write_sample_f64(
                    self.out_fmt,
                    acc,
                    &mut output[out_offset..out_offset + out_bps],
                );
            }
        }

        Ok(nb_samples)
    }
}

/// Builds an ITU-R BS.775 / FFmpeg-compatible channel remapping matrix `matrix[out][in]`.
fn build_rematrix(in_layout: &AvChannelLayout, out_layout: &AvChannelLayout) -> Vec<Vec<f64>> {
    let in_n = in_layout.nb_channels;
    let out_n = out_layout.nb_channels;
    let mut matrix = vec![vec![0.0_f64; in_n]; out_n];

    let find_in = |id: u32| -> Option<usize> {
        in_layout.map.iter().position(|c| c.id == id)
    };
    let find_out = |id: u32| -> Option<usize> {
        out_layout.map.iter().position(|c| c.id == id)
    };

    // 1. Direct identity mapping for every channel present in both input and output.
    let mut in_mapped = vec![false; in_n];
    for (o, out_ch) in out_layout.map.iter().enumerate() {
        if let Some(i) = find_in(out_ch.id) {
            matrix[o][i] = 1.0;
            in_mapped[i] = true;
        }
    }

    // 2. Upmix / downmix unmapped channels according to standard ITU/libswresample rules.
    for (i, in_ch) in in_layout.map.iter().enumerate() {
        if in_mapped[i] {
            continue;
        }
        match in_ch.id {
            AV_CHAN_FRONT_CENTER => {
                // Center -> Left + Right at -3 dB.
                if let (Some(ol), Some(or)) =
                    (find_out(AV_CHAN_FRONT_LEFT), find_out(AV_CHAN_FRONT_RIGHT))
                {
                    matrix[ol][i] += FRAC_1_SQRT_2;
                    matrix[or][i] += FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_FRONT_LEFT | AV_CHAN_FRONT_RIGHT => {
                // Stereo L/R -> Mono Center if Center exists in output.
                if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_BACK_LEFT => {
                if let Some(os) = find_out(AV_CHAN_SIDE_LEFT) {
                    matrix[os][i] += 1.0;
                } else if let Some(ol) = find_out(AV_CHAN_FRONT_LEFT) {
                    matrix[ol][i] += FRAC_1_SQRT_2;
                } else if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += 0.5;
                }
            }
            AV_CHAN_BACK_RIGHT => {
                if let Some(os) = find_out(AV_CHAN_SIDE_RIGHT) {
                    matrix[os][i] += 1.0;
                } else if let Some(or) = find_out(AV_CHAN_FRONT_RIGHT) {
                    matrix[or][i] += FRAC_1_SQRT_2;
                } else if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += 0.5;
                }
            }
            AV_CHAN_SIDE_LEFT => {
                if let Some(ob) = find_out(AV_CHAN_BACK_LEFT) {
                    matrix[ob][i] += 1.0;
                } else if let Some(ol) = find_out(AV_CHAN_FRONT_LEFT) {
                    matrix[ol][i] += FRAC_1_SQRT_2;
                } else if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += 0.5;
                }
            }
            AV_CHAN_SIDE_RIGHT => {
                if let Some(ob) = find_out(AV_CHAN_BACK_RIGHT) {
                    matrix[ob][i] += 1.0;
                } else if let Some(or) = find_out(AV_CHAN_FRONT_RIGHT) {
                    matrix[or][i] += FRAC_1_SQRT_2;
                } else if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += 0.5;
                }
            }
            AV_CHAN_BACK_CENTER => {
                if let (Some(obl), Some(obr)) =
                    (find_out(AV_CHAN_BACK_LEFT), find_out(AV_CHAN_BACK_RIGHT))
                {
                    matrix[obl][i] += FRAC_1_SQRT_2;
                    matrix[obr][i] += FRAC_1_SQRT_2;
                } else if let (Some(osl), Some(osr)) =
                    (find_out(AV_CHAN_SIDE_LEFT), find_out(AV_CHAN_SIDE_RIGHT))
                {
                    matrix[osl][i] += FRAC_1_SQRT_2;
                    matrix[osr][i] += FRAC_1_SQRT_2;
                } else if let (Some(ol), Some(or)) =
                    (find_out(AV_CHAN_FRONT_LEFT), find_out(AV_CHAN_FRONT_RIGHT))
                {
                    matrix[ol][i] += 0.5;
                    matrix[or][i] += 0.5;
                } else if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_FRONT_LEFT_OF_CENTER => {
                if let (Some(ol), Some(oc)) =
                    (find_out(AV_CHAN_FRONT_LEFT), find_out(AV_CHAN_FRONT_CENTER))
                {
                    matrix[ol][i] += FRAC_1_SQRT_2;
                    matrix[oc][i] += FRAC_1_SQRT_2;
                } else if let Some(ol) = find_out(AV_CHAN_FRONT_LEFT) {
                    matrix[ol][i] += 1.0;
                }
            }
            AV_CHAN_FRONT_RIGHT_OF_CENTER => {
                if let (Some(or), Some(oc)) =
                    (find_out(AV_CHAN_FRONT_RIGHT), find_out(AV_CHAN_FRONT_CENTER))
                {
                    matrix[or][i] += FRAC_1_SQRT_2;
                    matrix[oc][i] += FRAC_1_SQRT_2;
                } else if let Some(or) = find_out(AV_CHAN_FRONT_RIGHT) {
                    matrix[or][i] += 1.0;
                }
            }
            AV_CHAN_TOP_FRONT_LEFT => {
                if let Some(ol) = find_out(AV_CHAN_FRONT_LEFT) {
                    matrix[ol][i] += FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_TOP_FRONT_RIGHT => {
                if let Some(or) = find_out(AV_CHAN_FRONT_RIGHT) {
                    matrix[or][i] += FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_TOP_FRONT_CENTER | AV_CHAN_TOP_CENTER => {
                if let Some(oc) = find_out(AV_CHAN_FRONT_CENTER) {
                    matrix[oc][i] += FRAC_1_SQRT_2;
                } else if let (Some(ol), Some(or)) =
                    (find_out(AV_CHAN_FRONT_LEFT), find_out(AV_CHAN_FRONT_RIGHT))
                {
                    matrix[ol][i] += 0.5;
                    matrix[or][i] += 0.5;
                }
            }
            AV_CHAN_LOW_FREQUENCY => {
                // LFE is dropped when absent from output layout (matches libswresample default).
            }
            _ => {}
        }
    }

    // 3. Upmix missing output channels when source lacks them (e.g., mono -> stereo).
    for (o, out_ch) in out_layout.map.iter().enumerate() {
        let row_sum: f64 = matrix[o].iter().map(|v| v.abs()).sum();
        if row_sum > 0.0 {
            continue;
        }
        match out_ch.id {
            AV_CHAN_FRONT_LEFT | AV_CHAN_FRONT_RIGHT => {
                if let Some(ic) = find_in(AV_CHAN_FRONT_CENTER) {
                    matrix[o][ic] = 1.0;
                }
            }
            AV_CHAN_SIDE_LEFT => {
                if let Some(ibl) = find_in(AV_CHAN_BACK_LEFT) {
                    matrix[o][ibl] = 1.0;
                } else if let Some(il) = find_in(AV_CHAN_FRONT_LEFT) {
                    matrix[o][il] = FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_SIDE_RIGHT => {
                if let Some(ibr) = find_in(AV_CHAN_BACK_RIGHT) {
                    matrix[o][ibr] = 1.0;
                } else if let Some(ir) = find_in(AV_CHAN_FRONT_RIGHT) {
                    matrix[o][ir] = FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_BACK_LEFT => {
                if let Some(isl) = find_in(AV_CHAN_SIDE_LEFT) {
                    matrix[o][isl] = 1.0;
                } else if let Some(il) = find_in(AV_CHAN_FRONT_LEFT) {
                    matrix[o][il] = FRAC_1_SQRT_2;
                }
            }
            AV_CHAN_BACK_RIGHT => {
                if let Some(isr) = find_in(AV_CHAN_SIDE_RIGHT) {
                    matrix[o][isr] = 1.0;
                } else if let Some(ir) = find_in(AV_CHAN_FRONT_RIGHT) {
                    matrix[o][ir] = FRAC_1_SQRT_2;
                }
            }
            _ => {}
        }
    }

    // 4. Peak-safe normalization across all output rows if any row sum exceeds 1.0.
    let max_sum = matrix
        .iter()
        .map(|row| row.iter().map(|v| v.abs()).sum::<f64>())
        .fold(0.0_f64, f64::max);
    if max_sum > 1.0 {
        let inv = 1.0 / max_sum;
        for row in &mut matrix {
            for coeff in row.iter_mut() {
                *coeff *= inv;
            }
        }
    }

    matrix
}

#[inline]
fn read_sample_f64(fmt: AvSampleFormat, bytes: &[u8]) -> f64 {
    match fmt {
        AvSampleFormat::U8 | AvSampleFormat::U8P => (bytes[0] as f64 - 128.0) / 128.0,
        AvSampleFormat::S16 | AvSampleFormat::S16P => {
            let v = i16::from_ne_bytes([bytes[0], bytes[1]]);
            v as f64 / 32768.0
        }
        AvSampleFormat::S32 | AvSampleFormat::S32P => {
            let v = i32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            v as f64 / 2_147_483_648.0
        }
        AvSampleFormat::Flt | AvSampleFormat::FltP => {
            let v = f32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            v as f64
        }
        AvSampleFormat::Dbl | AvSampleFormat::DblP => f64::from_ne_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]),
        AvSampleFormat::None => 0.0,
    }
}

#[inline]
fn write_sample_f64(fmt: AvSampleFormat, sample: f64, out: &mut [u8]) {
    match fmt {
        AvSampleFormat::U8 | AvSampleFormat::U8P => {
            let v = (sample * 128.0 + 128.0).round().clamp(0.0, 255.0) as u8;
            out[0] = v;
        }
        AvSampleFormat::S16 | AvSampleFormat::S16P => {
            let v = (sample * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
            out.copy_from_slice(&v.to_ne_bytes());
        }
        AvSampleFormat::S32 | AvSampleFormat::S32P => {
            let v = (sample * 2_147_483_648.0)
                .round()
                .clamp(-2_147_483_648.0, 2_147_483_647.0) as i32;
            out.copy_from_slice(&v.to_ne_bytes());
        }
        AvSampleFormat::Flt | AvSampleFormat::FltP => {
            out.copy_from_slice(&(sample as f32).to_ne_bytes());
        }
        AvSampleFormat::Dbl | AvSampleFormat::DblP => {
            out.copy_from_slice(&sample.to_ne_bytes());
        }
        AvSampleFormat::None => {}
    }
}

/// Mirror of `struct resample_sys` in `modules/audio_filter/channel_mixer/swresample.c`.
#[derive(Debug, Clone)]
pub struct ResampleSys {
    pub swr: Option<SwrMatrixContext>,
    pub in_fmt: AvSampleFormat,
    pub out_fmt: AvSampleFormat,
}

/// Mirror of an opened VLC `filter_t` bound to `matrix_filter_ops` (`MatrixMix`, `Close`).
#[derive(Debug, Clone)]
pub struct MatrixMixer {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    pub sys: ResampleSys,
}

impl MatrixMixer {
    /// Remaps audio channels and converts sample format (`MatrixMix` in `swresample.c`).
    pub fn matrix_mix(&mut self, in_buf: VlcFrame) -> VlcResult<VlcFrame> {
        let swr = self
            .sys
            .swr
            .as_ref()
            .ok_or_else(|| VlcError::Generic("swresample context is closed".into()))?;

        let out_bits = if self.fmt_out.bits_per_sample > 0 {
            self.fmt_out.bits_per_sample as usize
        } else {
            self.sys.out_fmt.bytes_per_sample() * 8
        };
        let out_channels = self.fmt_out.physical_channels.count_ones() as usize;
        let nb_samples = in_buf.nb_samples as usize;

        let out_size = nb_samples
            .checked_mul(out_bits)
            .and_then(|n| n.checked_mul(out_channels))
            .map(|bits| bits / 8)
            .ok_or(VlcError::NoMem)?;

        let mut out_buf = VlcFrame::new(vec![0u8; out_size]);
        out_buf.nb_samples = in_buf.nb_samples;
        out_buf.dts = in_buf.dts;
        out_buf.pts = in_buf.pts;
        out_buf.length = in_buf.length;
        out_buf.flags = in_buf.flags;

        swr.convert(&in_buf.data, &mut out_buf.data, nb_samples)?;
        Ok(out_buf)
    }

    /// Releases the internal `SwrMatrixContext` (`Close` in `swresample.c`).
    pub fn close(&mut self) {
        self.sys.swr = None;
    }
}

/// Opens the channel-mixer filter (`CreateMatrixMixer` in `modules/audio_filter/channel_mixer/swresample.c`).
///
/// Rejects identical physical channel layouts, mismatched sample rates, and ambisonic formats.
pub fn create_matrix_mixer(fmt_in: &AudioFormat, fmt_out: &AudioFormat) -> VlcResult<MatrixMixer> {
    if fmt_in.physical_channels == fmt_out.physical_channels
        || fmt_in.rate != fmt_out.rate
        || fmt_in.channel_type == AudioChannelType::Ambisonics
        || fmt_out.channel_type == AudioChannelType::Ambisonics
    {
        // This module is only used to do channel remapping (+ format conversion).
        return Err(VlcError::Generic(
            "swresample matrix mixer requires differing bitmap channel masks at equal sample rate"
                .into(),
        ));
    }

    let in_layout = vlc_to_libav_layout(fmt_in.physical_channels)?;
    let out_layout = vlc_to_libav_layout(fmt_out.physical_channels)?;

    let in_fmt = vlc_format_to_libav(fmt_in.format);
    if in_fmt == AvSampleFormat::None {
        return Err(VlcError::Generic("unsupported input sample format".into()));
    }

    let out_fmt = vlc_format_to_libav(fmt_out.format);
    if out_fmt == AvSampleFormat::None {
        return Err(VlcError::Generic("unsupported output sample format".into()));
    }

    let swr = SwrMatrixContext::init(in_layout, out_layout, in_fmt, out_fmt, fmt_in.rate)?;

    Ok(MatrixMixer {
        fmt_in: fmt_in.clone(),
        fmt_out: fmt_out.clone(),
        sys: ResampleSys {
            swr: Some(swr),
            in_fmt,
            out_fmt,
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vlc_format_to_libav_maps_native_pcm_and_rejects_unknown() {
        assert_eq!(vlc_format_to_libav(VLC_CODEC_U8), AvSampleFormat::U8);
        assert_eq!(vlc_format_to_libav(VLC_CODEC_S16N), AvSampleFormat::S16);
        assert_eq!(vlc_format_to_libav(VLC_CODEC_S32N), AvSampleFormat::S32);
        assert_eq!(vlc_format_to_libav(VLC_CODEC_FL32), AvSampleFormat::Flt);
        assert_eq!(vlc_format_to_libav(VLC_CODEC_FL64), AvSampleFormat::Dbl);
        assert_eq!(
            vlc_format_to_libav(VlcFourcc::from_bytes(*b"mp4a")),
            AvSampleFormat::None
        );
    }

    #[test]
    fn vlc_to_libav_layout_preserves_wg4_order_and_rejects_unmapped_bits() {
        // 5.1 WG4 order in VLC: L, R, RL, RR, C, LFE
        let layout = vlc_to_libav_layout(AOUT_CHANS_5_1).expect("5.1 layout should map");
        assert_eq!(layout.nb_channels, 6);
        let ids: Vec<u32> = layout.map.iter().map(|c| c.id).collect();
        assert_eq!(
            ids,
            vec![
                AV_CHAN_FRONT_LEFT,
                AV_CHAN_FRONT_RIGHT,
                AV_CHAN_BACK_LEFT,
                AV_CHAN_BACK_RIGHT,
                AV_CHAN_FRONT_CENTER,
                AV_CHAN_LOW_FREQUENCY,
            ]
        );

        // Bit 15 is outside the 15 mapped VLC channels.
        assert!(vlc_to_libav_layout(1 << 15).is_err());
    }

    #[test]
    fn create_matrix_mixer_validation_guards() {
        let stereo = AudioFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            bits_per_sample: 32,
            channels: 2,
            ..AudioFormat::default()
        };
        let mono = AudioFormat {
            physical_channels: AOUT_CHANS_MONO,
            channels: 1,
            ..stereo.clone()
        };

        // Identical channel masks are rejected.
        assert!(create_matrix_mixer(&stereo, &stereo).is_err());

        // Differing sample rates are rejected.
        let mono_44k = AudioFormat {
            rate: 44_100,
            ..mono.clone()
        };
        assert!(create_matrix_mixer(&stereo, &mono_44k).is_err());

        // Ambisonics is rejected.
        let ambi = AudioFormat {
            channel_type: AudioChannelType::Ambisonics,
            ..mono.clone()
        };
        assert!(create_matrix_mixer(&stereo, &ambi).is_err());

        // Valid stereo -> mono creation succeeds.
        assert!(create_matrix_mixer(&stereo, &mono).is_ok());
    }

    #[test]
    fn matrix_mix_downmixes_and_converts_f32_stereo_to_s16_mono_with_timestamps() {
        let fmt_in = AudioFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            bits_per_sample: 32,
            channels: 2,
            ..AudioFormat::default()
        };
        let fmt_out = AudioFormat {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_MONO,
            bits_per_sample: 16,
            channels: 1,
            ..AudioFormat::default()
        };

        let mut mixer = create_matrix_mixer(&fmt_in, &fmt_out).expect("mixer should open");

        // 2 stereo frames: (0.5, 0.5) and (-1.0, 1.0)
        let samples: [f32; 4] = [0.5, 0.5, -1.0, 1.0];
        let mut raw_in = Vec::with_capacity(16);
        for s in samples {
            raw_in.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(raw_in);
        frame.nb_samples = 2;
        frame.pts = vlc_tick_from_ms(100);
        frame.dts = vlc_tick_from_ms(95);
        frame.length = vlc_tick_from_ms(10);

        let out = mixer.matrix_mix(frame).expect("matrix_mix should succeed");
        assert_eq!(out.nb_samples, 2);
        assert_eq!(out.pts, vlc_tick_from_ms(100));
        assert_eq!(out.dts, vlc_tick_from_ms(95));
        assert_eq!(out.length, vlc_tick_from_ms(10));
        assert_eq!(out.data.len(), 4);

        let s0 = i16::from_ne_bytes([out.data[0], out.data[1]]);
        let s1 = i16::from_ne_bytes([out.data[2], out.data[3]]);
        assert_eq!(s0, 16384); // (0.5*0.5 + 0.5*0.5) * 32768 = 16384
        assert_eq!(s1, 0); // (-1.0*0.5 + 1.0*0.5) = 0

        mixer.close();
        assert!(mixer.sys.swr.is_none());
    }
}
