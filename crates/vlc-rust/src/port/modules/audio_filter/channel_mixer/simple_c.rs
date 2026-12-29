//! Simple audio channel mixer filter.
//!
//! Ported from upstream `videolan/vlc` source file:
//! `modules/audio_filter/channel_mixer/simple.c`
//!
//! Upstream copyright & license:
//! Copyright (C) 2002, 2004, 2006-2009 VLC authors and VideoLAN.
//! Authors: Gildas Bazin <gbazin@videolan.org>.
//! Licensed under the GNU Lesser General Public License (LGPL-2.1-or-later)
//! or, when distributed with GPL components, GPL-2.0-or-later.

use crate::prelude::*;

/// Module capability string (`"audio converter"`).
pub const MODULE_CAPABILITY: &str = "audio converter";
/// Module capability score/priority (`10`).
pub const MODULE_PRIORITY: i32 = 10;
/// Module human-readable description.
pub const MODULE_DESCRIPTION: &str = "Audio filter for simple channel mixing";

/// Native 32-bit float little-endian fourcc (`'f','3','2','l'`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Native 32-bit float big-endian fourcc (`'f','3','2','b'`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit IEEE float audio codec (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit IEEE float audio codec (`VLC_CODEC_FL32`).
#[cfg(not(target_endian = "big"))]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Bitmask of physical audio channels (`vlc_channel_mask`).
pub type VlcChannelMask = u16;

// Physical channel bit constants from `include/vlc_es.h`.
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
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANS_STEREO: VlcChannelMask = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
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

pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_6_1_MIDDLE: VlcChannelMask =
    AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_REARCENTER | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0_BACK: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_CENTER;

/// -3 dB attenuation factor (`1 / sqrt(2)` truncated to 4 decimals as in `simple.c`).
const SQRT_HALF: f32 = 0.7071;

/// Audio sample format descriptor (`audio_sample_format_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub i_format: VlcFourcc,
    pub i_rate: u32,
    pub i_physical_channels: VlcChannelMask,
    pub i_chan_mode: u16,
    pub i_bitspersample: u32,
    pub i_channels: u8,
}

impl AudioSampleFormat {
    /// Constructs a native `FL32` audio format from sample rate and channel mask.
    pub const fn new_fl32(rate: u32, physical_channels: VlcChannelMask) -> Self {
        Self {
            i_format: VLC_CODEC_FL32,
            i_rate: rate,
            i_physical_channels: physical_channels,
            i_chan_mode: 0,
            i_bitspersample: 32,
            i_channels: physical_channels.count_ones() as u8,
        }
    }

    /// Returns the number of physical channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> usize {
        self.i_physical_channels.count_ones() as usize
    }
}

/// Selected downmix/channel-mixing routine (`DoWork_*_to_*`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum MixingKernel {
    DoWork7xTo2_0,
    DoWork6_1To2_0,
    DoWork5xTo2_0,
    DoWork4_0To2_0,
    DoWork3xTo2_0,
    DoWork7xTo1_0,
    DoWork5xTo1_0,
    DoWork4_0To1_0,
    DoWork3xTo1_0,
    DoWork2xTo1_0,
    DoWork7xTo4_0,
    DoWork5xTo4_0,
    DoWork7xTo5x,
    DoWork6_1To5x,
}

/// Stateful simple channel mixer filter instance (`filter_t` + `p_sys`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleChannelMixer {
    pub fmt_in: AudioSampleFormat,
    pub fmt_out: AudioSampleFormat,
    pub kernel: MixingKernel,
}

impl SimpleChannelMixer {
    /// Opens and validates a simple channel mixer (`OpenFilter`).
    pub fn open(fmt_in: AudioSampleFormat, fmt_out: AudioSampleFormat) -> VlcResult<Self> {
        if fmt_in.i_format != VLC_CODEC_FL32
            || fmt_in.i_format != fmt_out.i_format
            || fmt_in.i_rate != fmt_out.i_rate
            || fmt_in.nb_channels() < 2
        {
            return Err(VlcError::Unsupported(
                "simple channel mixer requires matching FL32 format, equal sample rates, and >= 2 input channels".to_string(),
            ));
        }

        let input_raw = fmt_in.i_physical_channels;
        let output = fmt_out.i_physical_channels;

        // Short circuit the common case of not remixing.
        if input_raw == output {
            return Err(VlcError::Unsupported(
                "input and output channel masks are identical".to_string(),
            ));
        }

        let b_input_6_1 = input_raw == AOUT_CHANS_6_1_MIDDLE;
        let b_input_4_center_rear = input_raw == AOUT_CHANS_4_0_BACK;

        let input = input_raw & !AOUT_CHAN_LFE;

        let b_input_7_x = input == AOUT_CHANS_7_0;
        let b_input_5_x = input == AOUT_CHANS_5_0 || input == AOUT_CHANS_5_0_MIDDLE;
        let b_input_3_x = input == AOUT_CHANS_3_0;

        let kernel = if output == AOUT_CHANS_MONO {
            if b_input_7_x {
                Some(MixingKernel::DoWork7xTo1_0)
            } else if b_input_5_x {
                Some(MixingKernel::DoWork5xTo1_0)
            } else if b_input_4_center_rear {
                Some(MixingKernel::DoWork4_0To1_0)
            } else if b_input_3_x {
                Some(MixingKernel::DoWork3xTo1_0)
            } else if input.count_ones() == 2 {
                Some(MixingKernel::DoWork2xTo1_0)
            } else {
                None
            }
        } else if output == AOUT_CHANS_2_0 {
            if b_input_7_x {
                Some(MixingKernel::DoWork7xTo2_0)
            } else if b_input_6_1 {
                Some(MixingKernel::DoWork6_1To2_0)
            } else if b_input_5_x {
                Some(MixingKernel::DoWork5xTo2_0)
            } else if b_input_4_center_rear {
                Some(MixingKernel::DoWork4_0To2_0)
            } else if b_input_3_x {
                Some(MixingKernel::DoWork3xTo2_0)
            } else {
                None
            }
        } else if output == AOUT_CHANS_4_0 {
            if b_input_7_x {
                Some(MixingKernel::DoWork7xTo4_0)
            } else if b_input_5_x {
                Some(MixingKernel::DoWork5xTo4_0)
            } else {
                None
            }
        } else if (output & !AOUT_CHAN_LFE) == AOUT_CHANS_5_0
            || (output & !AOUT_CHAN_LFE) == AOUT_CHANS_5_0_MIDDLE
        {
            if b_input_7_x {
                Some(MixingKernel::DoWork7xTo5x)
            } else if b_input_6_1 {
                Some(MixingKernel::DoWork6_1To5x)
            } else {
                None
            }
        } else {
            None
        };

        let kernel = kernel.ok_or_else(|| {
            VlcError::Unsupported(format!(
                "unsupported channel conversion: 0x{input_raw:04x} -> 0x{output:04x}"
            ))
        })?;

        Ok(Self {
            fmt_in,
            fmt_out,
            kernel,
        })
    }

    /// Mixes interleaved `f32` audio samples into `output`, returning samples written.
    pub fn mix_samples(&self, input: &[f32], output: &mut [f32]) -> VlcResult<usize> {
        let in_ch = self.fmt_in.nb_channels();
        let out_ch = self.fmt_out.nb_channels();
        if in_ch == 0 || out_ch == 0 {
            return Err(VlcError::InvalidArg("channel count cannot be zero".to_string()));
        }
        if input.len() % in_ch != 0 {
            return Err(VlcError::InvalidArg(
                "input float slice length is not a multiple of input channels".to_string(),
            ));
        }

        let nb_samples = input.len() / in_ch;
        let required_out = nb_samples
            .checked_mul(out_ch)
            .ok_or_else(|| VlcError::InvalidArg("output sample count overflow".to_string()))?;
        if output.len() < required_out {
            return Err(VlcError::InvalidArg(
                "output float slice is smaller than required".to_string(),
            ));
        }

        let out_slice = &mut output[..required_out];
        let in_lfe = (self.fmt_in.i_physical_channels & AOUT_CHAN_LFE) != 0;
        let out_lfe = (self.fmt_out.i_physical_channels & AOUT_CHAN_LFE) != 0;

        match self.kernel {
            MixingKernel::DoWork7xTo2_0 => do_work_7_x_to_2_0(input, out_slice, in_lfe),
            MixingKernel::DoWork6_1To2_0 => do_work_6_1_to_2_0(input, out_slice),
            MixingKernel::DoWork5xTo2_0 => do_work_5_x_to_2_0(input, out_slice, in_lfe),
            MixingKernel::DoWork4_0To2_0 => do_work_4_0_to_2_0(input, out_slice),
            MixingKernel::DoWork3xTo2_0 => do_work_3_x_to_2_0(input, out_slice, in_lfe),
            MixingKernel::DoWork7xTo1_0 => do_work_7_x_to_1_0(input, out_slice, in_lfe),
            MixingKernel::DoWork5xTo1_0 => do_work_5_x_to_1_0(input, out_slice, in_lfe),
            MixingKernel::DoWork4_0To1_0 => do_work_4_0_to_1_0(input, out_slice),
            MixingKernel::DoWork3xTo1_0 => do_work_3_x_to_1_0(input, out_slice, in_lfe),
            MixingKernel::DoWork2xTo1_0 => do_work_2_x_to_1_0(input, out_slice, in_ch),
            MixingKernel::DoWork7xTo4_0 => do_work_7_x_to_4_0(input, out_slice, in_lfe),
            MixingKernel::DoWork5xTo4_0 => do_work_5_x_to_4_0(input, out_slice, in_lfe),
            MixingKernel::DoWork7xTo5x => do_work_7_x_to_5_x(input, out_slice, in_lfe, out_lfe),
            MixingKernel::DoWork6_1To5x => do_work_6_1_to_5_x(input, out_slice, out_lfe),
        }

        Ok(nb_samples)
    }

    /// Processes a `VlcFrame` (`Filter`), returning `Ok(None)` when `nb_samples == 0`.
    pub fn filter(&self, frame: &VlcFrame) -> VlcResult<Option<VlcFrame>> {
        let nb_samples = frame.nb_samples as usize;
        if nb_samples == 0 {
            return Ok(None);
        }

        let in_ch = self.fmt_in.nb_channels();
        let out_ch = self.fmt_out.nb_channels();
        let bytes_per_sample = std::mem::size_of::<f32>();

        let expected_in_floats = nb_samples
            .checked_mul(in_ch)
            .ok_or(VlcError::NoMem)?;
        let expected_in_bytes = expected_in_floats
            .checked_mul(bytes_per_sample)
            .ok_or(VlcError::NoMem)?;
        if frame.data.len() < expected_in_bytes {
            return Err(VlcError::InvalidArg(
                "input frame buffer smaller than nb_samples * channels * 4".to_string(),
            ));
        }

        let expected_out_floats = nb_samples
            .checked_mul(out_ch)
            .ok_or(VlcError::NoMem)?;
        let expected_out_bytes = expected_out_floats
            .checked_mul(bytes_per_sample)
            .ok_or(VlcError::NoMem)?;

        let mut in_floats = Vec::with_capacity(expected_in_floats);
        for chunk in frame.data[..expected_in_bytes].chunks_exact(bytes_per_sample) {
            let arr: [u8; 4] = chunk.try_into().map_err(|_| {
                VlcError::InvalidArg("invalid float sample alignment".to_string())
            })?;
            in_floats.push(f32::from_ne_bytes(arr));
        }

        let mut out_floats = vec![0.0_f32; expected_out_floats];
        self.mix_samples(&in_floats, &mut out_floats)?;

        let mut out_bytes = Vec::with_capacity(expected_out_bytes);
        for sample in out_floats {
            out_bytes.extend_from_slice(&sample.to_ne_bytes());
        }

        let mut out_frame = VlcFrame::new(out_bytes);
        out_frame.nb_samples = frame.nb_samples;
        out_frame.dts = frame.dts;
        out_frame.pts = frame.pts;
        out_frame.length = frame.length;
        out_frame.flags = frame.flags;
        Ok(Some(out_frame))
    }
}

fn do_work_7_x_to_2_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 7 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(2)) {
        let ctr = s[6] * SQRT_HALF;
        d[0] = ctr + s[0] + s[2] / 4.0 + s[4] / 4.0;
        d[1] = ctr + s[1] + s[3] / 4.0 + s[5] / 4.0;
    }
}

fn do_work_6_1_to_2_0(src: &[f32], dst: &mut [f32]) {
    // We always have LFE here (stride = 7).
    for (s, d) in src.chunks_exact(7).zip(dst.chunks_exact_mut(2)) {
        let ctr = (s[2] + s[5]) * SQRT_HALF;
        d[0] = s[0] + s[3] + ctr;
        d[1] = s[1] + s[4] + ctr;
    }
}

fn do_work_5_x_to_2_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 5 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(2)) {
        d[0] = s[0] + SQRT_HALF * (s[4] + s[2]);
        d[1] = s[1] + SQRT_HALF * (s[4] + s[3]);
    }
}

fn do_work_4_0_to_2_0(src: &[f32], dst: &mut [f32]) {
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(2)) {
        d[0] = s[2] + s[3] + 0.5 * s[0];
        d[1] = s[2] + s[3] + 0.5 * s[1];
    }
}

fn do_work_3_x_to_2_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 3 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(2)) {
        d[0] = s[2] + 0.5 * s[0];
        d[1] = s[2] + 0.5 * s[1];
    }
}

fn do_work_7_x_to_1_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 7 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(1)) {
        d[0] = s[6] + s[0] / 4.0 + s[1] / 4.0 + s[2] / 8.0 + s[3] / 8.0 + s[4] / 8.0 + s[5] / 8.0;
    }
}

fn do_work_5_x_to_1_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 5 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(1)) {
        d[0] = SQRT_HALF * (s[0] + s[1]) + s[4] + 0.5 * (s[2] + s[3]);
    }
}

fn do_work_4_0_to_1_0(src: &[f32], dst: &mut [f32]) {
    for (s, d) in src.chunks_exact(4).zip(dst.chunks_exact_mut(1)) {
        d[0] = s[2] + s[3] + s[0] / 4.0 + s[1] / 4.0;
    }
}

fn do_work_3_x_to_1_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 3 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(1)) {
        d[0] = s[2] + s[0] / 4.0 + s[1] / 4.0;
    }
}

fn do_work_2_x_to_1_0(src: &[f32], dst: &mut [f32], input_stride: usize) {
    for (s, d) in src.chunks_exact(input_stride).zip(dst.chunks_exact_mut(1)) {
        d[0] = s[0] / 2.0 + s[1] / 2.0;
    }
}

fn do_work_7_x_to_4_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 7 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(4)) {
        d[0] = s[6] + 0.5 * s[0] + s[2] / 6.0;
        d[1] = s[6] + 0.5 * s[1] + s[3] / 6.0;
        d[2] = s[2] / 6.0 + s[4];
        d[3] = s[3] / 6.0 + s[5];
    }
}

fn do_work_5_x_to_4_0(src: &[f32], dst: &mut [f32], in_lfe: bool) {
    let stride = 5 + usize::from(in_lfe);
    for (s, d) in src.chunks_exact(stride).zip(dst.chunks_exact_mut(4)) {
        let ctr = s[4] * SQRT_HALF;
        d[0] = s[0] + ctr;
        d[1] = s[1] + ctr;
        d[2] = s[2];
        d[3] = s[3];
    }
}

fn do_work_7_x_to_5_x(src: &[f32], dst: &mut [f32], in_lfe: bool, out_lfe: bool) {
    let in_stride = 7 + usize::from(in_lfe);
    let out_stride = 5 + usize::from(out_lfe);
    for (s, d) in src.chunks_exact(in_stride).zip(dst.chunks_exact_mut(out_stride)) {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = (s[2] + s[4]) * 0.5;
        d[3] = (s[3] + s[5]) * 0.5;
        d[4] = s[6];
        if out_lfe {
            d[5] = if in_lfe { s[7] } else { 0.0 };
        }
    }
}

fn do_work_6_1_to_5_x(src: &[f32], dst: &mut [f32], out_lfe: bool) {
    let out_stride = 5 + usize::from(out_lfe);
    for (s, d) in src.chunks_exact(7).zip(dst.chunks_exact_mut(out_stride)) {
        d[0] = s[0];
        d[1] = s[1];
        d[2] = (s[2] + s[4]) * 0.5;
        d[3] = (s[3] + s[4]) * 0.5;
        d[4] = s[5];
        if out_lfe {
            d[5] = s[6]; // input always has LFE here
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_close(a: f32, b: f32) {
        assert!((a - b).abs() < 1e-6, "expected {b}, got {a}");
    }

    #[test]
    fn reject_invalid_and_identity_formats() {
        let stereo = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_2_0);
        let mono = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_MONO);

        // Identity layout short-circuits.
        assert!(SimpleChannelMixer::open(stereo, stereo).is_err());

        // Mismatched sample rates rejected.
        let mono_44k = AudioSampleFormat::new_fl32(44_100, AOUT_CHANS_MONO);
        assert!(SimpleChannelMixer::open(stereo, mono_44k).is_err());

        // Non-FL32 codec rejected.
        let mut s16_in = stereo;
        s16_in.i_format = VlcFourcc::from_bytes(*b"s16l");
        assert!(SimpleChannelMixer::open(s16_in, mono).is_err());

        // Mono input (< 2 channels) rejected.
        assert!(SimpleChannelMixer::open(mono, stereo).is_err());
    }

    #[test]
    fn stereo_and_2_1_to_mono_downmix() {
        let in_2_1 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_2_1);
        let out_mono = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_MONO);
        let mixer = SimpleChannelMixer::open(in_2_1, out_mono).expect("2.1 -> 1.0 supported");
        assert_eq!(mixer.kernel, MixingKernel::DoWork2xTo1_0);

        // Two frames: (L, R, LFE)
        let input = [0.8_f32, 0.2, 0.9, -0.4, 0.6, 0.5];
        let mut output = [0.0_f32; 2];
        let written = mixer.mix_samples(&input, &mut output).unwrap();
        assert_eq!(written, 2);
        assert_close(output[0], 0.5);
        assert_close(output[1], 0.1);
    }

    #[test]
    fn downmix_5_1_to_stereo_and_frame_filter() {
        let in_5_1 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_5_1);
        let out_2_0 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_2_0);
        let mixer = SimpleChannelMixer::open(in_5_1, out_2_0).expect("5.1 -> 2.0 supported");
        assert_eq!(mixer.kernel, MixingKernel::DoWork5xTo2_0);

        // 1 sample of 5.1: L=1.0, R=0.5, Ls=0.4, Rs=0.2, C=0.8, LFE=0.9
        let samples = [1.0_f32, 0.5, 0.4, 0.2, 0.8, 0.9];
        let mut bytes = Vec::with_capacity(samples.len() * 4);
        for s in samples {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(bytes);
        frame.nb_samples = 1;
        frame.pts = vlc_tick_from_ms(100);
        frame.dts = vlc_tick_from_ms(95);
        frame.length = vlc_tick_from_ms(20);

        let out_frame = mixer.filter(&frame).unwrap().expect("non-empty frame");
        assert_eq!(out_frame.nb_samples, 1);
        assert_eq!(out_frame.pts, frame.pts);
        assert_eq!(out_frame.dts, frame.dts);
        assert_eq!(out_frame.length, frame.length);
        assert_eq!(out_frame.data.len(), 8);

        let left = f32::from_ne_bytes(out_frame.data[0..4].try_into().unwrap());
        let right = f32::from_ne_bytes(out_frame.data[4..8].try_into().unwrap());
        assert_close(left, 1.0 + SQRT_HALF * (0.8 + 0.4));
        assert_close(right, 0.5 + SQRT_HALF * (0.8 + 0.2));

        // Empty frame returns Ok(None).
        let empty = VlcFrame::new(Vec::new());
        assert_eq!(mixer.filter(&empty).unwrap(), None);
    }

    #[test]
    fn downmix_7_0_to_5_1_zeros_missing_lfe() {
        let in_7_0 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_7_0);
        let out_5_1 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_5_1);
        let mixer = SimpleChannelMixer::open(in_7_0, out_5_1).expect("7.0 -> 5.1 supported");
        assert_eq!(mixer.kernel, MixingKernel::DoWork7xTo5x);

        let input = [0.1_f32, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7];
        let mut output = [99.0_f32; 6];
        mixer.mix_samples(&input, &mut output).unwrap();
        assert_close(output[0], 0.1);
        assert_close(output[1], 0.2);
        assert_close(output[2], (0.3 + 0.5) * 0.5);
        assert_close(output[3], (0.4 + 0.6) * 0.5);
        assert_close(output[4], 0.7);
        assert_close(output[5], 0.0);
    }

    #[test]
    fn downmix_6_1_to_5_0_and_2_0() {
        let in_6_1 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_6_1_MIDDLE);
        let out_5_0 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_5_0_MIDDLE);
        let out_2_0 = AudioSampleFormat::new_fl32(48_000, AOUT_CHANS_2_0);

        let m5 = SimpleChannelMixer::open(in_6_1, out_5_0).unwrap();
        assert_eq!(m5.kernel, MixingKernel::DoWork6_1To5x);
        let input = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let mut out5 = [0.0_f32; 5];
        m5.mix_samples(&input, &mut out5).unwrap();
        assert_close(out5[0], 1.0);
        assert_close(out5[1], 2.0);
        assert_close(out5[2], (3.0 + 5.0) * 0.5);
        assert_close(out5[3], (4.0 + 5.0) * 0.5);
        assert_close(out5[4], 6.0);

        let m2 = SimpleChannelMixer::open(in_6_1, out_2_0).unwrap();
        assert_eq!(m2.kernel, MixingKernel::DoWork6_1To2_0);
        let mut out2 = [0.0_f32; 2];
        m2.mix_samples(&input, &mut out2).unwrap();
        let ctr = (3.0 + 6.0) * SQRT_HALF;
        assert_close(out2[0], 1.0 + 4.0 + ctr);
        assert_close(out2[1], 2.0 + 5.0 + ctr);
    }
}
