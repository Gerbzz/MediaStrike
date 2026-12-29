//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/mono.c`.
//!
//! Stereo-to-mono / multi-channel downmix simple channel mixer audio filter.
//!
//! # Provenance
//! - Upstream file: `modules/audio_filter/channel_mixer/mono.c` (VideoLAN / VLC)
//! - Copyright (C) 2006 M2X (Author: Jean-Paul Saman)
//! - `Init` and `ComputeChannelOperations` / `stereo2mono_downmix` derived from
//!   `modules/audio_filter/channel_mixer/headphone.c` (Boris Dorès)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Configuration prefix used by the VLC mono channel mixer module.
pub const MONO_CFG: &str = "sout-mono-";

/// Option label for `"sout-mono-downmix"`.
pub const MONO_DOWNMIX_TEXT: &str = "Use downmix algorithm";

/// Long description for `"sout-mono-downmix"`.
pub const MONO_DOWNMIX_LONGTEXT: &str = "This option selects a stereo to mono downmix algorithm that is used in the headphone channel mixer. It gives the effect of standing in a room full of speakers.";

/// Option label for `"sout-mono-channel"`.
pub const MONO_CHANNEL_TEXT: &str = "Select channel to keep";

/// Long description for `"sout-mono-channel"`.
pub const MONO_CHANNEL_LONGTEXT: &str = "This option silences all other channels except the selected channel.";

/// Valid integer values for `"sout-mono-channel"`.
pub const PI_POS_VALUES: [i32; 10] = [-1, 0, 1, 4, 5, 7, 8, 2, 3, 6];

/// Human-readable descriptions corresponding 1:1 with [`PI_POS_VALUES`].
pub const PPSZ_POS_DESCRIPTIONS: [&str; 10] = [
    "Stereo mix",
    "Left",
    "Right",
    "Rear left",
    "Rear right",
    "Center",
    "Low-frequency effects",
    "Side left",
    "Side right",
    "Rear center",
];

/// Sound propagation speed in meters per second (`d_c = 340`).
pub const SPEED_OF_SOUND_MPS: f64 = 340.0;

/// Default `"headphone-dim"` value from VLC's headphone spatializer.
pub const DEFAULT_HEADPHONE_DIM: i32 = 10;

/// Default `"headphone-compensate"` value from VLC's headphone spatializer.
pub const DEFAULT_HEADPHONE_COMPENSATE: bool = false;

/// Audio channel bitmask (`vlc_channel_mask` in `include/vlc_es.h`).
pub type VlcChannelMask = u16;

pub const AOUT_CHAN_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_MIDDLELEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_LFE: VlcChannelMask = 1 << 12;

pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;

/// Native-endian signed 16-bit PCM fourcc (`VLC_CODEC_S16N`).
pub const VLC_CODEC_S16N: VlcFourcc = if cfg!(target_endian = "big") {
    VlcFourcc::from_bytes(*b"s16b")
} else {
    VlcFourcc::from_bytes(*b"s16l")
};

/// Typed representation of `"sout-mono-channel"` selections (`PI_POS_VALUES`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MonoChannelSelection {
    StereoMix,
    Left,
    Right,
    SideLeft,
    SideRight,
    RearLeft,
    RearRight,
    RearCenter,
    Center,
    Lfe,
}

impl MonoChannelSelection {
    /// Converts a VLC `"sout-mono-channel"` integer value into a typed selection.
    pub const fn from_i32(value: i32) -> Option<Self> {
        match value {
            -1 => Some(Self::StereoMix),
            0 => Some(Self::Left),
            1 => Some(Self::Right),
            2 => Some(Self::SideLeft),
            3 => Some(Self::SideRight),
            4 => Some(Self::RearLeft),
            5 => Some(Self::RearRight),
            6 => Some(Self::RearCenter),
            7 => Some(Self::Center),
            8 => Some(Self::Lfe),
            _ => None,
        }
    }

    /// Returns the underlying integer value used by VLC configuration.
    pub const fn as_i32(self) -> i32 {
        match self {
            Self::StereoMix => -1,
            Self::Left => 0,
            Self::Right => 1,
            Self::SideLeft => 2,
            Self::SideRight => 3,
            Self::RearLeft => 4,
            Self::RearRight => 5,
            Self::RearCenter => 6,
            Self::Center => 7,
            Self::Lfe => 8,
        }
    }

    /// Returns the English description from [`PPSZ_POS_DESCRIPTIONS`].
    pub const fn description(self) -> &'static str {
        match self {
            Self::StereoMix => PPSZ_POS_DESCRIPTIONS[0],
            Self::Left => PPSZ_POS_DESCRIPTIONS[1],
            Self::Right => PPSZ_POS_DESCRIPTIONS[2],
            Self::RearLeft => PPSZ_POS_DESCRIPTIONS[3],
            Self::RearRight => PPSZ_POS_DESCRIPTIONS[4],
            Self::Center => PPSZ_POS_DESCRIPTIONS[5],
            Self::Lfe => PPSZ_POS_DESCRIPTIONS[6],
            Self::SideLeft => PPSZ_POS_DESCRIPTIONS[7],
            Self::SideRight => PPSZ_POS_DESCRIPTIONS[8],
            Self::RearCenter => PPSZ_POS_DESCRIPTIONS[9],
        }
    }
}

/// Minimal representation of VLC's `audio_format_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub chan_mode: u16,
    pub bits_per_sample: u32,
    pub channels: u8,
}

impl Default for AudioFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_S16N,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            chan_mode: 0,
            bits_per_sample: 16,
            channels: 2,
        }
    }
}

impl AudioFormat {
    /// Creates a new `AudioFormat` for signed 16-bit native PCM with the given rate and mask.
    pub const fn new_s16n(rate: u32, physical_channels: VlcChannelMask) -> Self {
        Self {
            format: VLC_CODEC_S16N,
            rate,
            physical_channels,
            chan_mode: 0,
            bits_per_sample: 16,
            channels: physical_channels.count_ones() as u8,
        }
    }
}

/// Mirrors `aout_FormatNbChannels`.
pub const fn aout_format_nb_channels(fmt: &AudioFormat) -> usize {
    fmt.physical_channels.count_ones() as usize
}

/// Mirrors `aout_FormatPrepare` for S16N audio.
pub fn aout_format_prepare(fmt: &mut AudioFormat) {
    fmt.channels = aout_format_nb_channels(fmt) as u8;
    if fmt.format == VLC_CODEC_S16N || fmt.bits_per_sample == 0 {
        fmt.bits_per_sample = 16;
    }
}

/// Runtime options inherited via `var_InheritBool` / `var_InheritInteger` in `mono.c`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonoConfig {
    /// `"sout-mono-downmix"` (default: `true`).
    pub downmix: bool,
    /// `"sout-mono-channel"` (default: `-1`, stereo mix).
    pub channel_selected: i32,
    /// `"headphone-dim"` (default: `10` meters).
    pub headphone_dim: i32,
    /// `"headphone-compensate"` (default: `false`).
    pub headphone_compensate: bool,
}

impl Default for MonoConfig {
    fn default() -> Self {
        Self {
            downmix: true,
            channel_selected: -1,
            headphone_dim: DEFAULT_HEADPHONE_DIM,
            headphone_compensate: DEFAULT_HEADPHONE_COMPENSATE,
        }
    }
}

/// Elementary wave propagation operation (`struct atomic_operation_t`).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AtomicOperation {
    pub source_channel_offset: usize,
    pub dest_channel_offset: usize,
    /// Delay in sample units.
    pub delay: usize,
    pub amplitude_factor: f64,
}

/// Internal filter state (`filter_sys_t`).
#[derive(Debug, Clone, PartialEq)]
pub struct MonoFilterSys {
    pub downmix: bool,
    /// Number of `i16` samples per frame (`i_nb_channels`).
    pub nb_channels: usize,
    pub channel_selected: i32,
    pub bits_per_sample: usize,
    /// Overflow buffer size in bytes (`i_overflow_buffer_size`).
    pub overflow_buffer_size: usize,
    pub overflow_buffer: Vec<u8>,
    pub nb_atomic_operations: usize,
    pub atomic_operations: Vec<AtomicOperation>,
}

/// Self-contained filter instance (`filter_t`) for the mono channel mixer.
#[derive(Debug, Clone, PartialEq)]
pub struct MonoFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
    pub sys: MonoFilterSys,
}

impl MonoFilter {
    /// Opens and configures a mono channel mixer filter (`OpenFilter`).
    pub fn open(fmt_in: AudioFormat, config: MonoConfig) -> VlcResult<Self> {
        open_filter(fmt_in, config)
    }

    /// Processes an input audio frame (`Convert`).
    pub fn convert(&mut self, block: Option<VlcFrame>) -> Option<VlcFrame> {
        convert(self, block)
    }

    /// Closes and drops the filter instance (`CloseFilter`).
    pub fn close(self) {
        close_filter(self);
    }
}

/// Computes left-ear and right-ear `AtomicOperation` entries for a virtual speaker
/// at coordinates `(d_x, d_z)` relative to the center of the listener's head.
#[allow(clippy::too_many_arguments)]
pub fn compute_channel_operations(
    operations: &mut [AtomicOperation],
    rate: u32,
    next_atomic_operation: usize,
    source_channel_offset: usize,
    d_x: f64,
    d_z: f64,
    d_compensation_length: f64,
    channel_amplitude_factor: f64,
) {
    let d_c = SPEED_OF_SOUND_MPS;
    let rate_f = rate as f64;
    let d_compensation_delay = (d_compensation_length - 0.1) / d_c * rate_f;

    // Left ear (dest_channel_offset = 0)
    if let Some(left_op) = operations.get_mut(next_atomic_operation) {
        let dist = ((-0.1 - d_x) * (-0.1 - d_x) + (0.0 - d_z) * (0.0 - d_z)).sqrt();
        let delay = (dist / d_c * rate_f - d_compensation_delay).max(0.0) as usize;
        let amplitude = if d_x < 0.0 {
            channel_amplitude_factor * 1.1 / 2.0
        } else if d_x > 0.0 {
            channel_amplitude_factor * 0.9 / 2.0
        } else {
            channel_amplitude_factor / 2.0
        };
        *left_op = AtomicOperation {
            source_channel_offset,
            dest_channel_offset: 0,
            delay,
            amplitude_factor: amplitude,
        };
    }

    // Right ear (dest_channel_offset = 1)
    if let Some(right_op) = operations.get_mut(next_atomic_operation + 1) {
        let dist = ((0.1 - d_x) * (0.1 - d_x) + (0.0 - d_z) * (0.0 - d_z)).sqrt();
        let delay = (dist / d_c * rate_f - d_compensation_delay).max(0.0) as usize;
        let amplitude = if d_x < 0.0 {
            channel_amplitude_factor * 0.9 / 2.0
        } else if d_x > 0.0 {
            channel_amplitude_factor * 1.1 / 2.0
        } else {
            channel_amplitude_factor / 2.0
        };
        *right_op = AtomicOperation {
            source_channel_offset,
            dest_channel_offset: 1,
            delay,
            amplitude_factor: amplitude,
        };
    }
}

/// Initializes internal data structures and precomputes the atomic propagation
/// operations (`Init` in `mono.c`).
pub fn init_mono_sys(
    config: MonoConfig,
    nb_channels: usize,
    physical_channels: VlcChannelMask,
    rate: u32,
    bits_per_sample: usize,
) -> VlcResult<MonoFilterSys> {
    let d_x = config.headphone_dim as f64;
    let d_z = d_x;
    let d_z_rear = -d_x / 3.0;
    let d_min = if config.headphone_compensate {
        if (physical_channels & AOUT_CHAN_REARCENTER) != 0 {
            d_z_rear
        } else {
            d_z
        }
    } else {
        0.0
    };

    // Other channels are ignored and not processed (`__MAX(i_nb_channels, 9)`).
    let normalized_channels = nb_channels.max(9);
    let nb_channels_f = normalized_channels as f64;

    let mut nb_atomic_operations = normalized_channels * 2;
    if (physical_channels & AOUT_CHAN_CENTER) != 0 {
        nb_atomic_operations += 2;
    }

    let mut atomic_operations = vec![AtomicOperation::default(); nb_atomic_operations];
    let mut next_op = 0usize;
    let mut src_offset = 0usize;

    if (physical_channels & AOUT_CHAN_LEFT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            -d_x,
            d_z,
            d_min,
            2.0 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_RIGHT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            d_x,
            d_z,
            d_min,
            2.0 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_MIDDLELEFT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            -d_x,
            0.0,
            d_min,
            1.5 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_MIDDLERIGHT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            d_x,
            0.0,
            d_min,
            1.5 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_REARLEFT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            -d_x,
            d_z_rear,
            d_min,
            1.5 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_REARRIGHT) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            d_x,
            d_z_rear,
            d_min,
            1.5 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_REARCENTER) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            0.0,
            -d_z,
            d_min,
            1.5 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_CENTER) != 0 {
        // Having two center channels increases the spatialization effect.
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            d_x / 5.0,
            d_z,
            d_min,
            0.75 / nb_channels_f,
        );
        next_op += 2;
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            -d_x / 5.0,
            d_z,
            d_min,
            0.75 / nb_channels_f,
        );
        next_op += 2;
        src_offset += 1;
    }
    if (physical_channels & AOUT_CHAN_LFE) != 0 {
        compute_channel_operations(
            &mut atomic_operations,
            rate,
            next_op,
            src_offset,
            0.0,
            d_z_rear,
            d_min,
            5.0 / nb_channels_f,
        );
        next_op += 2;
    }

    // Keep only the populated operations (unused trailing slots have zero amplitude).
    let active_ops = next_op;
    atomic_operations.truncate(active_ops);

    // Initialize the overflow buffer for sample delays.
    let mut overflow_buffer_size = 0usize;
    for op in &atomic_operations {
        let required_bytes = op
            .delay
            .saturating_mul(2)
            .saturating_mul(std::mem::size_of::<i16>());
        if overflow_buffer_size < required_bytes {
            overflow_buffer_size = required_bytes;
        }
    }

    let overflow_buffer = vec![0u8; overflow_buffer_size];

    Ok(MonoFilterSys {
        downmix: config.downmix,
        nb_channels,
        channel_selected: config.channel_selected,
        bits_per_sample,
        overflow_buffer_size,
        overflow_buffer,
        nb_atomic_operations: active_ops,
        atomic_operations,
    })
}

/// Opens and initializes a [`MonoFilter`] (`OpenFilter` in `mono.c`).
pub fn open_filter(mut fmt_in: AudioFormat, config: MonoConfig) -> VlcResult<MonoFilter> {
    let nb_in_channels = aout_format_nb_channels(&fmt_in);
    if nb_in_channels <= 1 {
        return Err(VlcError::Unsupported(
            "mono filter discarded (incompatible format)".to_string(),
        ));
    }

    let mut fmt_out = fmt_in;
    if config.downmix {
        fmt_out.physical_channels = AOUT_CHANS_MONO;
        fmt_out.channels = 1;
    } else {
        fmt_out.physical_channels = AOUT_CHANS_STEREO;
        fmt_out.channels = 2;
    }
    fmt_out.rate = fmt_in.rate;

    fmt_in.format = VLC_CODEC_S16N;
    aout_format_prepare(&mut fmt_in);
    fmt_out.format = VLC_CODEC_S16N;
    aout_format_prepare(&mut fmt_out);

    let sys = init_mono_sys(
        config,
        nb_in_channels,
        fmt_in.physical_channels,
        fmt_in.rate,
        fmt_out.bits_per_sample as usize,
    )?;

    Ok(MonoFilter {
        fmt_in,
        fmt_out,
        sys,
    })
}

/// Closes a [`MonoFilter`] (`CloseFilter` in `mono.c`).
pub fn close_filter(filter: MonoFilter) {
    drop(filter);
}

/// Processes a single audio frame (`Convert` in `mono.c`).
pub fn convert(filter: &mut MonoFilter, block: Option<VlcFrame>) -> Option<VlcFrame> {
    let p_block = block?;
    if p_block.nb_samples == 0 || p_block.data.is_empty() {
        return None;
    }

    let output_nb = aout_format_nb_channels(&filter.fmt_out);
    if filter.sys.nb_channels == 0 || output_nb == 0 {
        return None;
    }

    let bytes_per_sample = filter.sys.bits_per_sample / 8;
    let out_size = (p_block.nb_samples as usize)
        .saturating_mul(bytes_per_sample)
        .saturating_mul(output_nb);

    let mut p_out = VlcFrame::new(vec![0u8; out_size]);
    p_out.nb_samples = ((p_block.nb_samples as usize / filter.sys.nb_channels) * output_nb) as u32;

    if filter.sys.downmix {
        stereo2mono_downmix(filter, &p_block, &mut p_out);
        mono(filter, &mut p_out, &p_block);
    } else {
        stereo_to_mono(filter, &mut p_out, &p_block);
    }

    Some(p_out)
}

#[inline]
fn read_i16_ne(buf: &[u8], sample_idx: usize) -> Option<i16> {
    if let Some(byte_idx) = sample_idx.checked_mul(2) {
        if let Some(end_idx) = byte_idx.checked_add(2) {
            if let Some(bytes) = buf.get(byte_idx..end_idx) {
                return Some(i16::from_ne_bytes([bytes[0], bytes[1]]));
            }
        }
    }
    None
}

#[inline]
fn write_i16_ne(buf: &mut [u8], sample_idx: usize, val: i16) {
    if let Some(byte_idx) = sample_idx.checked_mul(2) {
        if let Some(end_idx) = byte_idx.checked_add(2) {
            if let Some(slot) = buf.get_mut(byte_idx..end_idx) {
                slot.copy_from_slice(&val.to_ne_bytes());
            }
        }
    }
}

#[inline]
fn add_scaled_i16(buf: &mut [u8], sample_idx: usize, input_sample: i16, factor: f64) {
    if let Some(existing) = read_i16_ne(buf, sample_idx) {
        let updated = (existing as f64) + (input_sample as f64) * factor;
        let clamped = updated.clamp(i16::MIN as f64, i16::MAX as f64) as i16;
        write_i16_ne(buf, sample_idx, clamped);
    }
}

/// Downmixes multi-channel audio using delayed speaker-to-ear atomic operations
/// (`stereo2mono_downmix` in `mono.c`).
pub fn stereo2mono_downmix(
    filter: &mut MonoFilter,
    in_buf: &VlcFrame,
    out_buf: &mut VlcFrame,
) {
    let input_nb = aout_format_nb_channels(&filter.fmt_in);
    let output_nb = aout_format_nb_channels(&filter.fmt_out);
    if input_nb == 0 || output_nb == 0 {
        return;
    }

    out_buf.nb_samples = in_buf.nb_samples;
    let target_out_bytes = (in_buf.data.len() * output_nb) / input_nb;
    if out_buf.data.len() != target_out_bytes {
        out_buf.data.resize(target_out_bytes, 0);
    }
    let out_size = out_buf.data.len();
    if out_size == 0 {
        return;
    }

    let overflow = &mut filter.sys.overflow_buffer;
    let overflow_size = filter.sys.overflow_buffer_size.min(overflow.len());

    // Slide the overflow buffer into out_buf and shift remaining overflow bytes forward.
    let copy_len = out_size.min(overflow_size);
    if copy_len > 0 {
        out_buf.data[..copy_len].copy_from_slice(&overflow[..copy_len]);
    }
    if out_size < overflow_size {
        overflow.copy_within(out_size..overflow_size, 0);
        overflow[overflow_size - out_size..overflow_size].fill(0);
    } else if overflow_size > 0 {
        overflow[..overflow_size].fill(0);
    }

    let nb_samples = out_buf.nb_samples as usize;

    // Apply the atomic operations.
    for op in &filter.sys.atomic_operations {
        let src_offset = op.source_channel_offset;
        let dst_offset = op.dest_channel_offset;
        let delay = op.delay;
        let factor = op.amplitude_factor;

        if nb_samples > delay {
            // Current buffer coefficients
            for j in 0..(nb_samples - delay) {
                if let Some(sample) = read_i16_ne(&in_buf.data, j * input_nb + src_offset) {
                    let out_idx = (delay + j) * output_nb + dst_offset;
                    add_scaled_i16(&mut out_buf.data, out_idx, sample, factor);
                }
            }

            // Overflow buffer coefficients
            for j in 0..delay {
                let in_sample_idx = (nb_samples - delay + j) * input_nb + src_offset;
                if let Some(sample) = read_i16_ne(&in_buf.data, in_sample_idx) {
                    let ov_idx = j * output_nb + dst_offset;
                    add_scaled_i16(overflow, ov_idx, sample, factor);
                }
            }
        } else {
            // Overflow buffer coefficients only
            for j in 0..nb_samples {
                if let Some(sample) = read_i16_ne(&in_buf.data, j * input_nb + src_offset) {
                    let ov_idx = (delay - nb_samples + j) * output_nb + dst_offset;
                    add_scaled_i16(overflow, ov_idx, sample, factor);
                }
            }
        }
    }
}

/// Simple stereo-to-mono averaging mix (`mono` in `mono.c`).
/// Returns the number of mono samples written.
pub fn mono(filter: &MonoFilter, output: &mut VlcFrame, input: &VlcFrame) -> usize {
    let total_in_samples = (input.nb_samples as usize)
        .saturating_mul(filter.sys.nb_channels)
        .min(input.data.len() / 2);
    let max_out_samples = output.data.len() / 2;

    let mut n = 0usize;
    let mut r = 0usize;

    while n + 1 < total_in_samples && r < max_out_samples {
        if let (Some(s0), Some(s1)) = (read_i16_ne(&input.data, n), read_i16_ne(&input.data, n + 1)) {
            let mixed = ((s0 as i32 + s1 as i32) >> 1) as i16;
            write_i16_ne(&mut output.data, r, mixed);
        }
        r += 1;
        n += 2;
    }

    r
}

/// Pseudo-mono stereo duplication / single-channel selection (`stereo_to_mono` in `mono.c`).
/// Returns the number of input sample slots processed.
pub fn stereo_to_mono(filter: &MonoFilter, output: &mut VlcFrame, input: &VlcFrame) -> usize {
    let total_in_samples = (input.nb_samples as usize)
        .saturating_mul(filter.sys.nb_channels)
        .min(input.data.len() / 2);
    let nb_channels = filter.sys.nb_channels;
    if nb_channels == 0 {
        return 0;
    }

    let mut n = 0usize;
    while n < total_in_samples {
        if filter.sys.channel_selected == -1 {
            // Fake real mono.
            if let (Some(s0), Some(s1)) =
                (read_i16_ne(&input.data, n), read_i16_ne(&input.data, n + 1))
            {
                let mixed = ((s0 as i32 + s1 as i32) >> 1) as i16;
                write_i16_ne(&mut output.data, n, mixed);
                write_i16_ne(&mut output.data, n + 1, mixed);
            }
            n += 1;
        } else if (n % nb_channels) == (filter.sys.channel_selected as usize) {
            if let Some(s) = read_i16_ne(&input.data, n) {
                write_i16_ne(&mut output.data, n, s);
                write_i16_ne(&mut output.data, n + 1, s);
            }
        }
        n += 1;
    }

    n
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pack_i16_samples(samples: &[i16]) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(samples.len() * 2);
        for &s in samples {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        bytes
    }

    fn unpack_i16_samples(bytes: &[u8]) -> Vec<i16> {
        bytes
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect()
    }

    #[test]
    fn open_filter_rejects_mono_and_configures_formats() {
        let mono_fmt = AudioFormat::new_s16n(48_000, AOUT_CHANS_MONO);
        assert!(open_filter(mono_fmt, MonoConfig::default()).is_err());

        let stereo_fmt = AudioFormat::new_s16n(44_100, AOUT_CHANS_STEREO);
        let downmix_filter = open_filter(stereo_fmt, MonoConfig::default()).expect("stereo open");
        assert_eq!(downmix_filter.fmt_out.physical_channels, AOUT_CHANS_MONO);
        assert_eq!(downmix_filter.fmt_out.channels, 1);
        assert_eq!(downmix_filter.fmt_out.rate, 44_100);
        assert_eq!(downmix_filter.sys.nb_atomic_operations, 4);

        let pseudo_cfg = MonoConfig {
            downmix: false,
            ..MonoConfig::default()
        };
        let pseudo_filter = open_filter(stereo_fmt, pseudo_cfg).expect("pseudo mono open");
        assert_eq!(pseudo_filter.fmt_out.physical_channels, AOUT_CHANS_STEREO);
        assert_eq!(pseudo_filter.fmt_out.channels, 2);
    }

    #[test]
    fn convert_downmix_produces_averaged_mono_samples() {
        let stereo_fmt = AudioFormat::new_s16n(48_000, AOUT_CHANS_STEREO);
        let mut filter = open_filter(stereo_fmt, MonoConfig::default()).expect("open");

        let input_samples = [1000i16, 3000, -2000, 4000, i16::MIN, i16::MIN, 500, -500];
        let mut frame = VlcFrame::new(pack_i16_samples(&input_samples));
        frame.nb_samples = 4;

        let out = filter.convert(Some(frame)).expect("converted frame");
        let out_samples = unpack_i16_samples(&out.data);
        assert_eq!(out_samples, vec![2000, 1000, i16::MIN, 0]);
    }

    #[test]
    fn convert_pseudo_mono_mix_and_channel_select() {
        let stereo_fmt = AudioFormat::new_s16n(48_000, AOUT_CHANS_STEREO);
        let mut mix_filter = open_filter(
            stereo_fmt,
            MonoConfig {
                downmix: false,
                channel_selected: -1,
                ..MonoConfig::default()
            },
        )
        .expect("open pseudo mix");

        let input_samples = [100i16, 300, -400, 200];
        let mut frame = VlcFrame::new(pack_i16_samples(&input_samples));
        frame.nb_samples = 2;

        let out = mix_filter.convert(Some(frame)).expect("converted");
        assert_eq!(unpack_i16_samples(&out.data), vec![200, 200, -100, -100]);

        let mut left_filter = open_filter(
            stereo_fmt,
            MonoConfig {
                downmix: false,
                channel_selected: 0,
                ..MonoConfig::default()
            },
        )
        .expect("open left select");

        let mut frame2 = VlcFrame::new(pack_i16_samples(&input_samples));
        frame2.nb_samples = 2;
        let out2 = left_filter.convert(Some(frame2)).expect("converted left");
        assert_eq!(unpack_i16_samples(&out2.data), vec![100, 100, -400, -400]);
    }

    #[test]
    fn channel_selection_table_and_empty_block_handling() {
        assert_eq!(PI_POS_VALUES.len(), PPSZ_POS_DESCRIPTIONS.len());
        assert_eq!(
            MonoChannelSelection::from_i32(-1).map(|c| c.description()),
            Some("Stereo mix")
        );
        assert_eq!(
            MonoChannelSelection::from_i32(8).map(|c| c.description()),
            Some("Low-frequency effects")
        );
        assert_eq!(MonoChannelSelection::from_i32(99), None);

        let stereo_fmt = AudioFormat::new_s16n(48_000, AOUT_CHANS_STEREO);
        let mut filter = open_filter(stereo_fmt, MonoConfig::default()).expect("open");
        assert!(filter.convert(None).is_none());
        assert!(filter.convert(Some(VlcFrame::new(Vec::new()))).is_none());
    }
}
