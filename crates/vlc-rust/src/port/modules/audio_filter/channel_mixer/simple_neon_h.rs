//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/simple_neon.h`.
//!
//! Copyright (C) 2002, 2004, 2006-2009, 2012, 2015 VLC authors and VideoLAN
//!
//! Authors:
//! - Gildas Bazin `<gbazin@videolan.org>`
//! - David Geldreich `<david.geldreich@free.fr>`
//! - Sébastien Toque
//! - Thomas Guillem `<thomas@gllm.fr>`
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `modules/audio_filter/channel_mixer/simple_neon.h`.
//!
//! In upstream VLC, `simple_neon.h` provides runtime NEON CPU feature dispatch
//! (`vlc_CPU_ARM_NEON()`) across eight accelerated downmix conversions (`NEON_WRAPPER`)
//! and scalar fallback wrappers (`C_WRAPPER`) for six additional layouts not yet
//! implemented in NEON assembly. This pure-Rust port preserves the exact dispatch
//! table, channel masks, filter/block contracts, and IEEE-754 float downmix math
//! without any `unsafe` code or external assembly.

use crate::prelude::*;

/// FourCC for 32-bit native-endian IEEE float PCM (`VLC_CODEC_FL32`).
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"fl32");

/// SQRT(0.5) downmix coefficient used by VLC's simple channel mixer (`0.7071f`).
pub const DOWNMIX_SQRT_HALF: f32 = 0.7071;

/// Physical channel bitmask type (`vlc_channel_mask`).
pub type VlcChannelMask = u64;

/// Audio channel bitmasks from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: VlcChannelMask = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: VlcChannelMask = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: VlcChannelMask = 1 << 2;
pub const AOUT_CHAN_REARCENTER: VlcChannelMask = 1 << 4;
pub const AOUT_CHAN_REARLEFT: VlcChannelMask = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: VlcChannelMask = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: VlcChannelMask = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: VlcChannelMask = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: VlcChannelMask = 1 << 12;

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
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask =
    AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHANS_MIDDLE | AOUT_CHAN_CENTER;

/// Minimal audio format description mirroring `audio_format_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
}

impl AudioFormat {
    pub const fn new(format: VlcFourcc, rate: u32, physical_channels: VlcChannelMask) -> Self {
        Self {
            format,
            rate,
            physical_channels,
        }
    }

    /// Returns the number of physical channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(self) -> usize {
        self.physical_channels.count_ones() as usize
    }

    /// Returns `true` when the LFE channel bit is set.
    pub const fn has_lfe(self) -> bool {
        (self.physical_channels & AOUT_CHAN_LFE) != 0
    }
}

/// Channel-mixer filter configuration mirroring `filter_t` format fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SimpleNeonFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
}

impl SimpleNeonFilter {
    pub const fn new(fmt_in: AudioFormat, fmt_out: AudioFormat) -> Self {
        Self { fmt_in, fmt_out }
    }

    /// Selects the appropriate conversion kind matching `OpenFilter` in `simple.c`.
    pub fn resolve_conversion(&self) -> VlcResult<ChannelMixConversion> {
        if self.fmt_in.format != VLC_CODEC_FL32
            || self.fmt_in.format != self.fmt_out.format
            || self.fmt_in.rate != self.fmt_out.rate
            || self.fmt_in.nb_channels() < 2
        {
            return Err(VlcError::Unsupported(
                "simple channel mixer requires matching FL32 format, equal sample rates, and >= 2 input channels".into(),
            ));
        }

        let input_raw = self.fmt_in.physical_channels;
        let output = self.fmt_out.physical_channels;
        if input_raw == output {
            return Err(VlcError::InvalidArg(
                "input and output channel masks are identical; no remixing needed".into(),
            ));
        }

        let is_6_1 = input_raw == AOUT_CHANS_6_1_MIDDLE;
        let is_4_center_rear = input_raw == AOUT_CHANS_4_0_BACK;

        let input_no_lfe = input_raw & !AOUT_CHAN_LFE;
        let is_7_x = input_no_lfe == AOUT_CHANS_7_0;
        let is_5_x = input_no_lfe == AOUT_CHANS_5_0 || input_no_lfe == AOUT_CHANS_5_0_MIDDLE;
        let is_3_x = input_no_lfe == AOUT_CHANS_3_0;

        if output == AOUT_CHANS_MONO {
            if is_7_x {
                return Ok(ChannelMixConversion::Mix7xTo1_0);
            } else if is_5_x {
                return Ok(ChannelMixConversion::Mix5xTo1_0);
            } else if is_4_center_rear {
                return Ok(ChannelMixConversion::Mix4_0To1_0);
            } else if is_3_x {
                return Ok(ChannelMixConversion::Mix3xTo1_0);
            } else if input_no_lfe.count_ones() == 2 {
                return Ok(ChannelMixConversion::Mix2xTo1_0);
            }
        } else if output == AOUT_CHANS_2_0 {
            if is_7_x {
                return Ok(ChannelMixConversion::Mix7xTo2_0);
            } else if is_6_1 {
                return Ok(ChannelMixConversion::Mix6_1To2_0);
            } else if is_5_x {
                return Ok(ChannelMixConversion::Mix5xTo2_0);
            } else if is_4_center_rear {
                return Ok(ChannelMixConversion::Mix4_0To2_0);
            } else if is_3_x {
                return Ok(ChannelMixConversion::Mix3xTo2_0);
            }
        } else if output == AOUT_CHANS_4_0 {
            if is_7_x {
                return Ok(ChannelMixConversion::Mix7xTo4_0);
            } else if is_5_x {
                return Ok(ChannelMixConversion::Mix5xTo4_0);
            }
        } else if (output & !AOUT_CHAN_LFE) == AOUT_CHANS_5_0
            || (output & !AOUT_CHAN_LFE) == AOUT_CHANS_5_0_MIDDLE
        {
            if is_7_x {
                return Ok(ChannelMixConversion::Mix7xTo5x);
            } else if is_6_1 {
                return Ok(ChannelMixConversion::Mix6_1To5x);
            }
        }

        Err(VlcError::Unsupported(format!(
            "unsupported channel conversion: 0x{input_raw:x} -> 0x{output:x}"
        )))
    }

    /// Mixes an interleaved `VLC_CODEC_FL32` `VlcFrame` into a newly allocated output `VlcFrame`.
    pub fn filter_frame(&self, input: &VlcFrame) -> VlcResult<VlcFrame> {
        let conv = self.resolve_conversion()?;
        let nb_samples = input.nb_samples as usize;
        if nb_samples == 0 {
            return Err(VlcError::InvalidArg("input frame has zero samples".into()));
        }

        let in_ch = self.fmt_in.nb_channels();
        let out_ch = self.fmt_out.nb_channels();
        let expected_in_floats = nb_samples
            .checked_mul(in_ch)
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".into()))?;
        let expected_in_bytes = expected_in_floats
            .checked_mul(4)
            .ok_or_else(|| VlcError::InvalidArg("byte size overflow".into()))?;

        if input.data.len() < expected_in_bytes {
            return Err(VlcError::InvalidArg(format!(
                "input frame too short: got {} bytes, need {expected_in_bytes}",
                input.data.len()
            )));
        }

        let mut src = Vec::with_capacity(expected_in_floats);
        for chunk in input.data[..expected_in_bytes].chunks_exact(4) {
            src.push(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        let out_floats = nb_samples
            .checked_mul(out_ch)
            .ok_or_else(|| VlcError::InvalidArg("output sample count overflow".into()))?;
        let mut dst = vec![0.0_f32; out_floats];

        let work = conv.get_work_neon();
        work(self, &src, &mut dst, nb_samples)?;

        let mut out_bytes = Vec::with_capacity(out_floats * 4);
        for sample in dst {
            out_bytes.extend_from_slice(&sample.to_le_bytes());
        }

        let mut out = VlcFrame::new(out_bytes);
        out.pts = input.pts;
        out.dts = input.dts;
        out.length = input.length;
        out.flags = input.flags;
        out.nb_samples = input.nb_samples;
        Ok(out)
    }
}

/// Work callback signature corresponding to `void (*)(filter_t *, block_t *, block_t *)`.
pub type SimpleNeonWorkFn = fn(&SimpleNeonFilter, &[f32], &mut [f32], usize) -> VlcResult<()>;

/// All 14 channel-mixing conversions declared in `simple_neon.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChannelMixConversion {
    Mix7xTo2_0,
    Mix5xTo2_0,
    Mix4_0To2_0,
    Mix3xTo2_0,
    Mix7xTo1_0,
    Mix5xTo1_0,
    Mix7xTo4_0,
    Mix5xTo4_0,
    Mix4_0To1_0,
    Mix3xTo1_0,
    Mix2xTo1_0,
    Mix6_1To2_0,
    Mix7xTo5x,
    Mix6_1To5x,
}

impl ChannelMixConversion {
    /// Returns `true` if `simple_neon.h` dispatches this conversion via `NEON_WRAPPER`.
    pub const fn has_neon_impl(self) -> bool {
        matches!(
            self,
            Self::Mix7xTo2_0
                | Self::Mix5xTo2_0
                | Self::Mix4_0To2_0
                | Self::Mix3xTo2_0
                | Self::Mix7xTo1_0
                | Self::Mix5xTo1_0
                | Self::Mix7xTo4_0
                | Self::Mix5xTo4_0
        )
    }

    /// Selects the NEON or C work function using runtime NEON detection (`vlc_CPU_ARM_NEON()`).
    pub fn get_work_neon(self) -> SimpleNeonWorkFn {
        self.get_work_for_neon_cap(vlc_cpu_arm_neon())
    }

    /// Selects the NEON or C work function using an explicit `has_neon` capability flag.
    pub const fn get_work_for_neon_cap(self, has_neon: bool) -> SimpleNeonWorkFn {
        match self {
            Self::Mix7xTo2_0 => {
                if has_neon {
                    do_work_7_x_to_2_0_neon
                } else {
                    do_work_7_x_to_2_0
                }
            }
            Self::Mix5xTo2_0 => {
                if has_neon {
                    do_work_5_x_to_2_0_neon
                } else {
                    do_work_5_x_to_2_0
                }
            }
            Self::Mix4_0To2_0 => {
                if has_neon {
                    do_work_4_0_to_2_0_neon
                } else {
                    do_work_4_0_to_2_0
                }
            }
            Self::Mix3xTo2_0 => {
                if has_neon {
                    do_work_3_x_to_2_0_neon
                } else {
                    do_work_3_x_to_2_0
                }
            }
            Self::Mix7xTo1_0 => {
                if has_neon {
                    do_work_7_x_to_1_0_neon
                } else {
                    do_work_7_x_to_1_0
                }
            }
            Self::Mix5xTo1_0 => {
                if has_neon {
                    do_work_5_x_to_1_0_neon
                } else {
                    do_work_5_x_to_1_0
                }
            }
            Self::Mix7xTo4_0 => {
                if has_neon {
                    do_work_7_x_to_4_0_neon
                } else {
                    do_work_7_x_to_4_0
                }
            }
            Self::Mix5xTo4_0 => {
                if has_neon {
                    do_work_5_x_to_4_0_neon
                } else {
                    do_work_5_x_to_4_0
                }
            }
            Self::Mix4_0To1_0 => do_work_4_0_to_1_0,
            Self::Mix3xTo1_0 => do_work_3_x_to_1_0,
            Self::Mix2xTo1_0 => do_work_2_x_to_1_0,
            Self::Mix6_1To2_0 => do_work_6_1_to_2_0,
            Self::Mix7xTo5x => do_work_7_x_to_5_x,
            Self::Mix6_1To5x => do_work_6_1_to_5_x,
        }
    }
}

/// Safe Rust equivalent of `vlc_CPU_ARM_NEON()`.
pub fn vlc_cpu_arm_neon() -> bool {
    #[cfg(target_arch = "aarch64")]
    {
        std::arch::is_aarch64_feature_detected!("neon")
    }
    #[cfg(not(target_arch = "aarch64"))]
    {
        false
    }
}

fn validate_io_slices(
    src: &[f32],
    dst: &[f32],
    nb_samples: usize,
    in_stride: usize,
    out_stride: usize,
) -> VlcResult<(usize, usize)> {
    let req_in = nb_samples
        .checked_mul(in_stride)
        .ok_or_else(|| VlcError::InvalidArg("input sample count overflow".into()))?;
    let req_out = nb_samples
        .checked_mul(out_stride)
        .ok_or_else(|| VlcError::InvalidArg("output sample count overflow".into()))?;
    if src.len() < req_in {
        return Err(VlcError::InvalidArg(format!(
            "input buffer too small: {} < {req_in}",
            src.len()
        )));
    }
    if dst.len() < req_out {
        return Err(VlcError::InvalidArg(format!(
            "output buffer too small: {} < {req_out}",
            dst.len()
        )));
    }
    Ok((req_in, req_out))
}

// ---------------------------------------------------------------------------
// NEON_WRAPPER implementations:
//   NEON_WRAPPER(7_x,2_0), (5_x,2_0), (4_0,2_0), (3_x,2_0),
//   (7_x,1_0), (5_x,1_0), (7_x,4_0), (5_x,4_0)
// ---------------------------------------------------------------------------

pub fn convert_7_x_to_2_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 7 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 2)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(2))
    {
        let ctr = s[6] * DOWNMIX_SQRT_HALF;
        d[0] = ctr + s[0] + s[2] / 4.0 + s[4] / 4.0;
        d[1] = ctr + s[1] + s[3] / 4.0 + s[5] / 4.0;
    }
    Ok(())
}

pub fn do_work_7_x_to_2_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_7_x_to_2_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_7_x_to_2_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix7xTo2_0.get_work_neon()
}

pub fn convert_5_x_to_2_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 5 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 2)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(2))
    {
        d[0] = s[0] + DOWNMIX_SQRT_HALF * (s[4] + s[2]);
        d[1] = s[1] + DOWNMIX_SQRT_HALF * (s[4] + s[3]);
    }
    Ok(())
}

pub fn do_work_5_x_to_2_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_5_x_to_2_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_5_x_to_2_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix5xTo2_0.get_work_neon()
}

pub fn convert_4_0_to_2_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    _lfe_channel: bool,
) -> VlcResult<()> {
    let (req_in, req_out) = validate_io_slices(src, dst, num, 4, 2)?;
    for (s, d) in src[..req_in]
        .chunks_exact(4)
        .zip(dst[..req_out].chunks_exact_mut(2))
    {
        d[0] = s[2] + s[3] + 0.5 * s[0];
        d[1] = s[2] + s[3] + 0.5 * s[1];
    }
    Ok(())
}

pub fn do_work_4_0_to_2_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_4_0_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_4_0_to_2_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_4_0_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_4_0_to_2_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix4_0To2_0.get_work_neon()
}

pub fn convert_3_x_to_2_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 3 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 2)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(2))
    {
        d[0] = s[2] + 0.5 * s[0];
        d[1] = s[2] + 0.5 * s[1];
    }
    Ok(())
}

pub fn do_work_3_x_to_2_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_3_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_3_x_to_2_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_3_x_to_2_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_3_x_to_2_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix3xTo2_0.get_work_neon()
}

pub fn convert_7_x_to_1_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 7 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 1)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].iter_mut())
    {
        *d = s[6] + s[0] / 4.0 + s[1] / 4.0 + s[2] / 8.0 + s[3] / 8.0 + s[4] / 8.0 + s[5] / 8.0;
    }
    Ok(())
}

pub fn do_work_7_x_to_1_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_1_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_7_x_to_1_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_1_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_7_x_to_1_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix7xTo1_0.get_work_neon()
}

pub fn convert_5_x_to_1_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 5 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 1)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].iter_mut())
    {
        *d = DOWNMIX_SQRT_HALF * (s[0] + s[1]) + s[4] + 0.5 * (s[2] + s[3]);
    }
    Ok(())
}

pub fn do_work_5_x_to_1_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_1_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_5_x_to_1_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_1_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_5_x_to_1_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix5xTo1_0.get_work_neon()
}

pub fn convert_7_x_to_4_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 7 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 4)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(4))
    {
        d[0] = s[6] + 0.5 * s[0] + s[2] / 6.0;
        d[1] = s[6] + 0.5 * s[1] + s[3] / 6.0;
        d[2] = s[2] / 6.0 + s[4];
        d[3] = s[3] / 6.0 + s[5];
    }
    Ok(())
}

pub fn do_work_7_x_to_4_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_4_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_7_x_to_4_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_7_x_to_4_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_7_x_to_4_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix7xTo4_0.get_work_neon()
}

pub fn convert_5_x_to_4_0_neon(
    dst: &mut [f32],
    src: &[f32],
    num: usize,
    lfe_channel: bool,
) -> VlcResult<()> {
    let in_stride = 5 + usize::from(lfe_channel);
    let (req_in, req_out) = validate_io_slices(src, dst, num, in_stride, 4)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(4))
    {
        let ctr = s[4] * DOWNMIX_SQRT_HALF;
        d[0] = s[0] + ctr;
        d[1] = s[1] + ctr;
        d[2] = s[2];
        d[3] = s[3];
    }
    Ok(())
}

pub fn do_work_5_x_to_4_0_neon(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_4_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn do_work_5_x_to_4_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    convert_5_x_to_4_0_neon(dst, src, nb_samples, filter.fmt_in.has_lfe())
}

pub fn get_work_5_x_to_4_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix5xTo4_0.get_work_neon()
}

// ---------------------------------------------------------------------------
// C_WRAPPER implementations (conversions not handled in NEON):
//   C_WRAPPER(4_0,1_0), (3_x,1_0), (2_x,1_0), (6_1,2_0), (7_x,5_x), (6_1,5_x)
// ---------------------------------------------------------------------------

pub fn do_work_4_0_to_1_0(
    _filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, 4, 1)?;
    for (s, d) in src[..req_in]
        .chunks_exact(4)
        .zip(dst[..req_out].iter_mut())
    {
        *d = s[2] + s[3] + s[0] / 4.0 + s[1] / 4.0;
    }
    Ok(())
}

pub fn get_work_4_0_to_1_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix4_0To1_0.get_work_neon()
}

pub fn do_work_3_x_to_1_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    let in_stride = 3 + usize::from(filter.fmt_in.has_lfe());
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, in_stride, 1)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].iter_mut())
    {
        *d = s[2] + s[0] / 4.0 + s[1] / 4.0;
    }
    Ok(())
}

pub fn get_work_3_x_to_1_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix3xTo1_0.get_work_neon()
}

pub fn do_work_2_x_to_1_0(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    let in_stride = filter.fmt_in.nb_channels();
    if in_stride < 2 {
        return Err(VlcError::InvalidArg(
            "2_x_to_1_0 requires at least 2 input channels".into(),
        ));
    }
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, in_stride, 1)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].iter_mut())
    {
        *d = s[0] / 2.0 + s[1] / 2.0;
    }
    Ok(())
}

pub fn get_work_2_x_to_1_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix2xTo1_0.get_work_neon()
}

pub fn do_work_6_1_to_2_0(
    _filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    // 6.1 always carries LFE, giving stride 7.
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, 7, 2)?;
    for (s, d) in src[..req_in]
        .chunks_exact(7)
        .zip(dst[..req_out].chunks_exact_mut(2))
    {
        let ctr = (s[2] + s[5]) * DOWNMIX_SQRT_HALF;
        d[0] = s[0] + s[3] + ctr;
        d[1] = s[1] + s[4] + ctr;
    }
    Ok(())
}

pub fn get_work_6_1_to_2_0_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix6_1To2_0.get_work_neon()
}

pub fn do_work_7_x_to_5_x(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    let in_lfe = filter.fmt_in.has_lfe();
    let out_lfe = filter.fmt_out.has_lfe();
    let in_stride = 7 + usize::from(in_lfe);
    let out_stride = 5 + usize::from(out_lfe);
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, in_stride, out_stride)?;
    for (s, d) in src[..req_in]
        .chunks_exact(in_stride)
        .zip(dst[..req_out].chunks_exact_mut(out_stride))
    {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = (s[2] + s[4]) * 0.5;
        d[3] = (s[3] + s[5]) * 0.5;
        d[4] = s[6];
        if out_lfe {
            d[5] = if in_lfe { s[7] } else { 0.0 };
        }
    }
    Ok(())
}

pub fn get_work_7_x_to_5_x_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix7xTo5x.get_work_neon()
}

pub fn do_work_6_1_to_5_x(
    filter: &SimpleNeonFilter,
    src: &[f32],
    dst: &mut [f32],
    nb_samples: usize,
) -> VlcResult<()> {
    let out_lfe = filter.fmt_out.has_lfe();
    let out_stride = 5 + usize::from(out_lfe);
    // Input always has LFE here (7 channels).
    let (req_in, req_out) = validate_io_slices(src, dst, nb_samples, 7, out_stride)?;
    for (s, d) in src[..req_in]
        .chunks_exact(7)
        .zip(dst[..req_out].chunks_exact_mut(out_stride))
    {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = (s[2] + s[4]) * 0.5;
        d[3] = (s[3] + s[4]) * 0.5;
        d[4] = s[5];
        if out_lfe {
            d[5] = s[6];
        }
    }
    Ok(())
}

pub fn get_work_6_1_to_5_x_neon() -> SimpleNeonWorkFn {
    ChannelMixConversion::Mix6_1To5x.get_work_neon()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(actual: &[f32], expected: &[f32]) {
        assert_eq!(actual.len(), expected.len());
        for (idx, (a, e)) in actual.iter().zip(expected.iter()).enumerate() {
            assert!(
                (a - e).abs() < 1e-5,
                "mismatch at index {idx}: actual={a}, expected={e}"
            );
        }
    }

    #[test]
    fn neon_and_c_wrapper_dispatch_matches_upstream() {
        let neon_cases = [
            ChannelMixConversion::Mix7xTo2_0,
            ChannelMixConversion::Mix5xTo2_0,
            ChannelMixConversion::Mix4_0To2_0,
            ChannelMixConversion::Mix3xTo2_0,
            ChannelMixConversion::Mix7xTo1_0,
            ChannelMixConversion::Mix5xTo1_0,
            ChannelMixConversion::Mix7xTo4_0,
            ChannelMixConversion::Mix5xTo4_0,
        ];
        for conv in neon_cases {
            assert!(conv.has_neon_impl());
            let f_neon = conv.get_work_for_neon_cap(true);
            let f_c = conv.get_work_for_neon_cap(false);

            let filter = SimpleNeonFilter::new(
                AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_7_0 | AOUT_CHAN_LFE),
                AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_2_0),
            );
            let src = [0.25_f32; 16];
            let mut dst_neon = [0.0_f32; 8];
            let mut dst_c = [0.0_f32; 8];
            f_neon(&filter, &src, &mut dst_neon, 1).unwrap();
            f_c(&filter, &src, &mut dst_c, 1).unwrap();
            assert_close(&dst_neon, &dst_c);
        }

        let c_only_cases = [
            ChannelMixConversion::Mix4_0To1_0,
            ChannelMixConversion::Mix3xTo1_0,
            ChannelMixConversion::Mix2xTo1_0,
            ChannelMixConversion::Mix6_1To2_0,
            ChannelMixConversion::Mix7xTo5x,
            ChannelMixConversion::Mix6_1To5x,
        ];
        for conv in c_only_cases {
            assert!(!conv.has_neon_impl());
        }
    }

    #[test]
    fn downmix_5_1_to_2_0_and_7_1_to_1_0_and_4_0() {
        let filter_5_1 = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_0 | AOUT_CHAN_LFE),
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_2_0),
        );
        assert_eq!(
            filter_5_1.resolve_conversion(),
            Ok(ChannelMixConversion::Mix5xTo2_0)
        );
        let src_5_1 = [1.0, 0.5, 0.4, 0.2, 0.6, 99.0];
        let mut dst_2_0 = [0.0; 2];
        get_work_5_x_to_2_0_neon()(&filter_5_1, &src_5_1, &mut dst_2_0, 1).unwrap();
        assert_close(
            &dst_2_0,
            &[1.0 + DOWNMIX_SQRT_HALF * 1.0, 0.5 + DOWNMIX_SQRT_HALF * 0.8],
        );

        let filter_7_1_to_1 = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_7_0 | AOUT_CHAN_LFE),
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_MONO),
        );
        let src_7_1 = [0.8, 0.4, 0.8, 0.0, 0.4, 0.4, 0.5, 10.0];
        let mut dst_1_0 = [0.0; 1];
        get_work_7_x_to_1_0_neon()(&filter_7_1_to_1, &src_7_1, &mut dst_1_0, 1).unwrap();
        assert_close(&dst_1_0, &[1.0]);

        let filter_7_0_to_4_0 = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_7_0),
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_4_0),
        );
        let src_7_0 = [0.6, 0.4, 0.6, 1.2, 0.3, 0.2, 0.5];
        let mut dst_4_0 = [0.0; 4];
        get_work_7_x_to_4_0_neon()(&filter_7_0_to_4_0, &src_7_0, &mut dst_4_0, 1).unwrap();
        assert_close(&dst_4_0, &[0.9, 0.9, 0.4, 0.4]);
    }

    #[test]
    fn c_fallback_6_1_and_7_x_to_5_x_and_frame_roundtrip() {
        let filter_6_1_to_5_1 = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_6_1_MIDDLE),
            AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_5_0 | AOUT_CHAN_LFE),
        );
        assert_eq!(
            filter_6_1_to_5_1.resolve_conversion(),
            Ok(ChannelMixConversion::Mix6_1To5x)
        );
        let samples = [0.1_f32, 0.2, 0.4, 0.6, 0.8, 0.5, 0.9];
        let mut raw_in = Vec::new();
        for s in samples {
            raw_in.extend_from_slice(&s.to_le_bytes());
        }
        let mut frame = VlcFrame::new(raw_in);
        frame.nb_samples = 1;
        frame.pts = VLC_TICK_0 + 1000;

        let out_frame = filter_6_1_to_5_1.filter_frame(&frame).unwrap();
        assert_eq!(out_frame.nb_samples, 1);
        assert_eq!(out_frame.pts, VLC_TICK_0 + 1000);
        assert_eq!(out_frame.data.len(), 6 * 4);
        let out_floats: Vec<f32> = out_frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_close(&out_floats, &[0.1, 0.2, 0.6, 0.7, 0.5, 0.9]);
    }

    #[test]
    fn rejects_invalid_format_and_short_buffers() {
        let same_layout = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_2_0),
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_2_0),
        );
        assert!(matches!(
            same_layout.resolve_conversion(),
            Err(VlcError::InvalidArg(_))
        ));

        let wrong_rate = SimpleNeonFilter::new(
            AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_0),
            AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_2_0),
        );
        assert!(matches!(
            wrong_rate.resolve_conversion(),
            Err(VlcError::Unsupported(_))
        ));

        let mut small_dst = [0.0_f32; 1];
        let src = [0.0_f32; 8];
        assert!(matches!(
            convert_4_0_to_2_0_neon(&mut small_dst, &src, 2, false),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
