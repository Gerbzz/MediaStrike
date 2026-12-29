//! Headphone virtual spatialization channel mixer module.
//!
//! Ported from upstream `videolan/vlc`:
//! `modules/audio_filter/channel_mixer/headphone.c`
//!
//! Copyright (C) 2002-2006 the VideoLAN team
//! Authors: Boris Dorès <babal@via.ecp.fr>
//!
//! This program is free software; you can redistribute it and/or modify it
//! under the terms of the GNU Lesser General Public License as published by
//! the Free Software Foundation; either version 2.1 of the License, or
//! (at your option) any later version.
//!
//! This program is distributed in the hope that it will be useful,
//! but WITHOUT ANY WARRANTY; without even the implied warranty of
//! MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
//! GNU Lesser General Public License for more details.

use crate::prelude::*;

/// Speed of sound in air in meters per second (`d_c = 340` in `headphone.c`).
pub const SPEED_OF_SOUND_MPS: f64 = 340.0;

/// Half the inter-aural distance in meters (`0.1` m from listener head center).
pub const EAR_OFFSET_M: f64 = 0.1;

/// Minimum effective channel divisor used in amplitude scaling (`__MAX(i_nb_channels, 9)`).
pub const MIN_VIRTUAL_CHANNELS: usize = 9;

/// Default characteristic room dimension (`headphone-dim` in meters).
pub const DEFAULT_HEADPHONE_DIM: i64 = 10;

/// Default delay compensation toggle (`headphone-compensate`).
pub const DEFAULT_HEADPHONE_COMPENSATE: bool = false;

/// Default Dolby Surround bypass toggle (`headphone-dolby`).
pub const DEFAULT_HEADPHONE_DOLBY: bool = false;

pub const MODULE_NAME: &str = "Headphone virtual spatialization effect";
pub const MODULE_SHORTNAME: &str = "Headphone effect";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_SHORTCUT: &str = "headphone";

pub const MODULE_DESCRIPTION: &str = "\
This effect gives you the feeling that you are standing in a room \
with a complete 7.1 speaker set when using only a headphone, \
providing a more realistic sound experience. It should also be \
more comfortable and less tiring when listening to music for \
long periods of time.\nIt works with any source format from mono \
to 7.1.";

pub const HEADPHONE_DIM_TEXT: &str = "Characteristic dimension";
pub const HEADPHONE_DIM_LONGTEXT: &str =
    "Distance between front left speaker and listener in meters.";

pub const HEADPHONE_COMPENSATE_TEXT: &str = "Compensate delay";
pub const HEADPHONE_COMPENSATE_LONGTEXT: &str = "\
The delay which is introduced by the physical algorithm may \
sometimes be disturbing for the synchronization between lips-movement \
and speech. In case, turn this on to compensate.";

pub const HEADPHONE_DOLBY_TEXT: &str = "No decoding of Dolby Surround";
pub const HEADPHONE_DOLBY_LONGTEXT: &str = "\
Dolby Surround encoded streams won't be decoded before being \
processed by this filter. Enabling this setting is not recommended.";

// Channel bitmasks matching `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u64 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u64 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u64 = 1 << 2;
pub const AOUT_CHAN_REARCENTER: u64 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u64 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u64 = 1 << 6;
pub const AOUT_CHAN_SIDE_LEFT: u64 = 1 << 8;
pub const AOUT_CHAN_SIDE_RIGHT: u64 = 1 << 9;
pub const AOUT_CHAN_FRONT_LFE_LEFT: u64 = 1 << 12;

pub const AOUT_CHAN_LEFT: u64 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u64 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u64 = AOUT_CHAN_FRONT_CENTER;
pub const AOUT_CHAN_MIDDLELEFT: u64 = AOUT_CHAN_SIDE_LEFT;
pub const AOUT_CHAN_MIDDLERIGHT: u64 = AOUT_CHAN_SIDE_RIGHT;
pub const AOUT_CHAN_LFE: u64 = AOUT_CHAN_FRONT_LFE_LEFT;

pub const AOUT_CHANS_MONO: u64 = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: u64 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u64 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u64 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;

pub const AOUT_CHANS_STEREO: u64 = AOUT_CHANS_2_0;
pub const AOUT_CHANS_2_0: u64 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u64 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: u64 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u64 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u64 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_0: u64 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR | AOUT_CHANS_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_7_1: u64 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_8_1: u64 = AOUT_CHANS_7_1 | AOUT_CHAN_REARCENTER;

pub const AOUT_CHANMODE_DOLBYSTEREO: u32 = 0x2;

pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
pub const VLC_CODEC_FL32: VlcFourcc = if cfg!(target_endian = "big") {
    VLC_CODEC_F32B
} else {
    VLC_CODEC_F32L
};

/// Configuration options for the headphone spatialization filter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeadphoneConfig {
    /// Distance between front left speaker and listener in meters (`headphone-dim`).
    pub dim: i64,
    /// Whether to subtract minimum speaker propagation delay (`headphone-compensate`).
    pub compensate: bool,
    /// Disable implicit Dolby Surround 5.0 negotiation (`headphone-dolby`).
    pub no_dolby: bool,
}

impl Default for HeadphoneConfig {
    fn default() -> Self {
        Self {
            dim: DEFAULT_HEADPHONE_DIM,
            compensate: DEFAULT_HEADPHONE_COMPENSATE,
            no_dolby: DEFAULT_HEADPHONE_DOLBY,
        }
    }
}

/// Audio sample stream format descriptor (`audio_sample_format_t`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u64,
    pub chan_mode: u32,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_STEREO,
            chan_mode: 0,
            bytes_per_frame: 8,
            frame_length: 1,
            bits_per_sample: 32,
            channels: 2,
        }
    }
}

impl AudioSampleFormat {
    /// Creates a new `FL32` audio format and prepares derived frame sizing fields.
    pub fn new(physical_channels: u64, rate: u32) -> Self {
        let mut fmt = Self {
            format: VLC_CODEC_FL32,
            rate,
            physical_channels,
            chan_mode: 0,
            bytes_per_frame: 0,
            frame_length: 0,
            bits_per_sample: 0,
            channels: 0,
        };
        fmt.prepare();
        fmt
    }

    /// Mirrors `aout_FormatNbChannels`.
    pub fn nb_channels(&self) -> usize {
        if self.physical_channels != 0 {
            self.physical_channels.count_ones() as usize
        } else {
            self.channels as usize
        }
    }

    /// Mirrors `aout_FormatPrepare` for supported linear formats (`FL32` / `F32L` / `F32B`).
    pub fn prepare(&mut self) {
        let ch = self.nb_channels();
        if ch > 0 {
            self.channels = ch.min(u8::MAX as usize) as u8;
        }
        self.bits_per_sample = if self.format == VLC_CODEC_F32L || self.format == VLC_CODEC_F32B {
            32
        } else {
            0
        };
        if self.bits_per_sample > 0 {
            self.bytes_per_frame = (self.bits_per_sample / 8) * u32::from(self.channels);
            self.frame_length = 1;
        }
    }
}

/// Elementary delay-and-attenuate mixing operation (`struct atomic_operation_t`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtomicOperation {
    pub source_channel_offset: usize,
    pub dest_channel_offset: usize,
    /// Delay in sample frames.
    pub delay: usize,
    pub amplitude_factor: f64,
}

/// Stateful headphone spatialization audio filter (`filter_sys_t` + filter formats).
#[derive(Debug, Clone)]
pub struct HeadphoneFilter {
    pub fmt_in: AudioSampleFormat,
    pub fmt_out: AudioSampleFormat,
    /// Interleaved stereo (`output_nb = 2`) overflow delay tail in `f32` samples.
    pub overflow_buffer: Vec<f32>,
    pub atomic_operations: Vec<AtomicOperation>,
}

/// Computes the left-ear and right-ear `AtomicOperation` pair for a virtual speaker at `(d_x, d_z)`.
///
/// Mirrors `ComputeChannelOperations` in `headphone.c`.
fn compute_channel_operations(
    ops: &mut Vec<AtomicOperation>,
    rate: u32,
    source_channel_offset: usize,
    d_x: f64,
    d_z: f64,
    compensation_length: f64,
    channel_amplitude_factor: f64,
) {
    let rate_f = f64::from(rate);
    let compensation_delay = (compensation_length - EAR_OFFSET_M) / SPEED_OF_SOUND_MPS * rate_f;

    // Left ear (-0.1, 0)
    let left_dist = ((-EAR_OFFSET_M - d_x).powi(2) + d_z.powi(2)).sqrt();
    let left_raw_delay = left_dist / SPEED_OF_SOUND_MPS * rate_f - compensation_delay;
    let left_delay = if left_raw_delay <= 0.0 {
        0
    } else {
        left_raw_delay as usize
    };
    let left_amp = if d_x < 0.0 {
        channel_amplitude_factor * 1.1 / 2.0
    } else if d_x > 0.0 {
        channel_amplitude_factor * 0.9 / 2.0
    } else {
        channel_amplitude_factor / 2.0
    };
    ops.push(AtomicOperation {
        source_channel_offset,
        dest_channel_offset: 0,
        delay: left_delay,
        amplitude_factor: left_amp,
    });

    // Right ear (+0.1, 0)
    let right_dist = ((EAR_OFFSET_M - d_x).powi(2) + d_z.powi(2)).sqrt();
    let right_raw_delay = right_dist / SPEED_OF_SOUND_MPS * rate_f - compensation_delay;
    let right_delay = if right_raw_delay <= 0.0 {
        0
    } else {
        right_raw_delay as usize
    };
    let right_amp = if d_x < 0.0 {
        channel_amplitude_factor * 0.9 / 2.0
    } else if d_x > 0.0 {
        channel_amplitude_factor * 1.1 / 2.0
    } else {
        channel_amplitude_factor / 2.0
    };
    ops.push(AtomicOperation {
        source_channel_offset,
        dest_channel_offset: 1,
        delay: right_delay,
        amplitude_factor: right_amp,
    });
}

impl HeadphoneFilter {
    /// Initializes atomic spatialization operations and overflow delay buffer (`Init`).
    pub fn init_operations(
        nb_channels: usize,
        physical_channels: u64,
        rate: u32,
        config: &HeadphoneConfig,
    ) -> VlcResult<(Vec<AtomicOperation>, Vec<f32>)> {
        let d_x = config.dim as f64;
        let d_z = d_x;
        let d_z_rear = -d_x / 3.0;
        let d_min = if config.compensate {
            if (physical_channels & AOUT_CHAN_REARCENTER) != 0 {
                d_z_rear
            } else {
                d_z
            }
        } else {
            0.0
        };

        // Other channels are ignored and not processed; upstream clamps divisor to >= 9.
        let effective_nb_channels = nb_channels.max(MIN_VIRTUAL_CHANNELS);
        let denom = effective_nb_channels as f64;

        let mut capacity = effective_nb_channels * 2;
        if (physical_channels & AOUT_CHAN_CENTER) != 0 {
            capacity += 2;
        }
        let mut ops = Vec::with_capacity(capacity);
        let mut src_offset = 0usize;

        if (physical_channels & AOUT_CHAN_LEFT) != 0 {
            compute_channel_operations(&mut ops, rate, src_offset, -d_x, d_z, d_min, 2.0 / denom);
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_RIGHT) != 0 {
            compute_channel_operations(&mut ops, rate, src_offset, d_x, d_z, d_min, 2.0 / denom);
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_MIDDLELEFT) != 0 {
            compute_channel_operations(&mut ops, rate, src_offset, -d_x, 0.0, d_min, 1.5 / denom);
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_MIDDLERIGHT) != 0 {
            compute_channel_operations(&mut ops, rate, src_offset, d_x, 0.0, d_min, 1.5 / denom);
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_REARLEFT) != 0 {
            compute_channel_operations(
                &mut ops,
                rate,
                src_offset,
                -d_x,
                d_z_rear,
                d_min,
                1.5 / denom,
            );
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_REARRIGHT) != 0 {
            compute_channel_operations(
                &mut ops,
                rate,
                src_offset,
                d_x,
                d_z_rear,
                d_min,
                1.5 / denom,
            );
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_REARCENTER) != 0 {
            compute_channel_operations(&mut ops, rate, src_offset, 0.0, -d_z, d_min, 1.5 / denom);
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_CENTER) != 0 {
            // Having two virtual center speakers increases the spatialization effect.
            compute_channel_operations(
                &mut ops,
                rate,
                src_offset,
                d_x / 5.0,
                d_z,
                d_min,
                0.75 / denom,
            );
            compute_channel_operations(
                &mut ops,
                rate,
                src_offset,
                -d_x / 5.0,
                d_z,
                d_min,
                0.75 / denom,
            );
            src_offset += 1;
        }
        if (physical_channels & AOUT_CHAN_LFE) != 0 {
            compute_channel_operations(
                &mut ops,
                rate,
                src_offset,
                0.0,
                d_z_rear,
                d_min,
                5.0 / denom,
            );
        }

        let max_delay = ops.iter().map(|op| op.delay).max().unwrap_or(0);
        let overflow_floats = max_delay
            .checked_mul(2)
            .ok_or(VlcError::NoMem)?;
        let overflow_buffer = vec![0.0f32; overflow_floats];

        Ok((ops, overflow_buffer))
    }

    /// Opens and configures the headphone spatialization filter (`OpenFilter`).
    pub fn open(
        mut fmt_in: AudioSampleFormat,
        mut fmt_out: AudioSampleFormat,
        config: &HeadphoneConfig,
    ) -> VlcResult<Self> {
        if fmt_out.physical_channels != AOUT_CHANS_STEREO {
            return Err(VlcError::Generic(
                "filter discarded (incompatible format)".to_string(),
            ));
        }

        let (atomic_operations, overflow_buffer) = Self::init_operations(
            fmt_in.nb_channels(),
            fmt_in.physical_channels,
            fmt_in.rate,
            config,
        )?;

        fmt_in.format = VLC_CODEC_FL32;
        fmt_out.format = VLC_CODEC_FL32;
        fmt_out.rate = fmt_in.rate;
        fmt_in.chan_mode = fmt_out.chan_mode;
        if fmt_in.physical_channels == AOUT_CHANS_STEREO
            && (fmt_in.chan_mode & AOUT_CHANMODE_DOLBYSTEREO) != 0
            && !config.no_dolby
        {
            fmt_in.physical_channels = AOUT_CHANS_5_0;
        }

        fmt_in.prepare();
        fmt_out.prepare();

        Ok(Self {
            fmt_in,
            fmt_out,
            overflow_buffer,
            atomic_operations,
        })
    }

    /// Resets the internal delay overflow buffer to silence.
    pub fn reset(&mut self) {
        self.overflow_buffer.fill(0.0);
    }

    /// Processes interleaved `f32` samples from `in_samples` into `out_samples` (`DoWork`).
    ///
    /// Returns the number of output sample frames written (`nb_samples`).
    pub fn process_samples(
        &mut self,
        in_samples: &[f32],
        out_samples: &mut [f32],
    ) -> VlcResult<usize> {
        let input_nb = self.fmt_in.nb_channels();
        let output_nb = self.fmt_out.nb_channels();
        if input_nb == 0 || output_nb != 2 {
            return Err(VlcError::InvalidArg(
                "invalid channel count for headphone spatializer".to_string(),
            ));
        }
        if in_samples.len() % input_nb != 0 {
            return Err(VlcError::InvalidArg(
                "input sample buffer is not aligned to channel count".to_string(),
            ));
        }
        let nb_samples = in_samples.len() / input_nb;
        let expected_out_len = nb_samples * output_nb;
        if out_samples.len() < expected_out_len {
            return Err(VlcError::InvalidArg(
                "output sample buffer too small".to_string(),
            ));
        }

        let out = &mut out_samples[..expected_out_len];
        if nb_samples == 0 {
            return Ok(0);
        }

        // Slide the overflow buffer into `out`, then shift remaining tail left.
        out.fill(0.0);
        let overflow = &mut self.overflow_buffer;
        let copy_len = out.len().min(overflow.len());
        if copy_len > 0 {
            out[..copy_len].copy_from_slice(&overflow[..copy_len]);
            if copy_len < overflow.len() {
                overflow.copy_within(copy_len.., 0);
                let tail_start = overflow.len() - copy_len;
                overflow[tail_start..].fill(0.0);
            } else {
                overflow.fill(0.0);
            }
        }

        // Apply each elementary spatialization operation.
        for op in &self.atomic_operations {
            if op.source_channel_offset >= input_nb || op.dest_channel_offset >= output_nb {
                continue;
            }
            let delay = op.delay;
            let amp = op.amplitude_factor;
            let src_ch = op.source_channel_offset;
            let dst_ch = op.dest_channel_offset;

            if nb_samples > delay {
                for j in 0..(nb_samples - delay) {
                    let out_idx = (delay + j) * output_nb + dst_ch;
                    let in_idx = j * input_nb + src_ch;
                    out[out_idx] = (f64::from(out[out_idx]) + f64::from(in_samples[in_idx]) * amp) as f32;
                }
                for j in 0..delay {
                    let ovf_idx = j * output_nb + dst_ch;
                    let in_idx = (nb_samples - delay + j) * input_nb + src_ch;
                    overflow[ovf_idx] =
                        (f64::from(overflow[ovf_idx]) + f64::from(in_samples[in_idx]) * amp) as f32;
                }
            } else {
                for j in 0..nb_samples {
                    let ovf_idx = (delay - nb_samples + j) * output_nb + dst_ch;
                    let in_idx = j * input_nb + src_ch;
                    overflow[ovf_idx] =
                        (f64::from(overflow[ovf_idx]) + f64::from(in_samples[in_idx]) * amp) as f32;
                }
            }
        }

        Ok(nb_samples)
    }

    /// Converts an interleaved `FL32` `VlcFrame` into a spatialized stereo `VlcFrame` (`Convert`).
    ///
    /// Returns `Ok(None)` if the input block has zero samples.
    pub fn convert(&mut self, in_frame: VlcFrame) -> VlcResult<Option<VlcFrame>> {
        if in_frame.nb_samples == 0 {
            return Ok(None);
        }

        let input_nb = self.fmt_in.nb_channels();
        let output_nb = self.fmt_out.nb_channels();
        if input_nb == 0 || output_nb == 0 {
            return Err(VlcError::InvalidArg(
                "cannot convert frame with zero channels".to_string(),
            ));
        }

        let nb_samples = in_frame.nb_samples as usize;
        let expected_in_bytes = nb_samples
            .checked_mul(input_nb)
            .and_then(|n| n.checked_mul(std::mem::size_of::<f32>()))
            .ok_or(VlcError::InvalidArg("frame byte count overflow".to_string()))?;

        if in_frame.data.len() < expected_in_bytes {
            return Err(VlcError::InvalidArg(
                "input frame data shorter than declared sample count".to_string(),
            ));
        }

        let mut in_samples = Vec::with_capacity(nb_samples * input_nb);
        for chunk in in_frame.data[..expected_in_bytes].chunks_exact(4) {
            let bytes = [chunk[0], chunk[1], chunk[2], chunk[3]];
            in_samples.push(f32::from_ne_bytes(bytes));
        }

        let mut out_samples = vec![0.0f32; nb_samples * output_nb];
        self.process_samples(&in_samples, &mut out_samples)?;

        let mut out_bytes = Vec::with_capacity(out_samples.len() * std::mem::size_of::<f32>());
        for sample in out_samples {
            out_bytes.extend_from_slice(&sample.to_ne_bytes());
        }

        let mut out_frame = VlcFrame::new(out_bytes);
        out_frame.nb_samples = in_frame.nb_samples;
        out_frame.dts = in_frame.dts;
        out_frame.pts = in_frame.pts;
        out_frame.length = in_frame.length;

        Ok(Some(out_frame))
    }

    /// Closes the filter and releases internal buffers (`CloseFilter`).
    pub fn close(self) {
        drop(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_non_stereo_output() {
        let fmt_in = AudioSampleFormat::new(AOUT_CHANS_5_1, 48_000);
        let fmt_out = AudioSampleFormat::new(AOUT_CHANS_5_1, 48_000);
        let err = HeadphoneFilter::open(fmt_in, fmt_out, &HeadphoneConfig::default())
            .expect_err("non-stereo output must be rejected");
        assert!(matches!(err, VlcError::Generic(_)));
    }

    #[test]
    fn stereo_operations_delays_and_amplitudes() {
        let fmt_in = AudioSampleFormat::new(AOUT_CHANS_STEREO, 48_000);
        let fmt_out = AudioSampleFormat::new(AOUT_CHANS_STEREO, 48_000);
        let filter = HeadphoneFilter::open(fmt_in, fmt_out, &HeadphoneConfig::default()).unwrap();

        // Stereo has 2 channels -> 4 atomic operations (2 per speaker).
        assert_eq!(filter.atomic_operations.len(), 4);

        // Left channel at (-10, 10): closer to left ear (-0.1, 0) than right ear (+0.1, 0).
        let l_to_l = filter.atomic_operations[0];
        let l_to_r = filter.atomic_operations[1];
        assert_eq!(l_to_l.source_channel_offset, 0);
        assert_eq!(l_to_l.dest_channel_offset, 0);
        assert_eq!(l_to_r.dest_channel_offset, 1);
        assert!(l_to_l.delay < l_to_r.delay);
        assert!(l_to_l.amplitude_factor > l_to_r.amplitude_factor);
        assert!((l_to_l.amplitude_factor - (2.0 / 9.0) * 1.1 / 2.0).abs() < 1e-12);
        assert!((l_to_r.amplitude_factor - (2.0 / 9.0) * 0.9 / 2.0).abs() < 1e-12);

        // Right channel at (+10, 10): mirror symmetry.
        let r_to_l = filter.atomic_operations[2];
        let r_to_r = filter.atomic_operations[3];
        assert_eq!(r_to_l.source_channel_offset, 1);
        assert_eq!(r_to_l.delay, l_to_r.delay);
        assert_eq!(r_to_r.delay, l_to_l.delay);
    }

    #[test]
    fn dolby_stereo_negotiation_and_compensation() {
        let mut fmt_in = AudioSampleFormat::new(AOUT_CHANS_STEREO, 44_100);
        let mut fmt_out = AudioSampleFormat::new(AOUT_CHANS_STEREO, 44_100);
        fmt_out.chan_mode = AOUT_CHANMODE_DOLBYSTEREO;

        let filter = HeadphoneFilter::open(fmt_in.clone(), fmt_out.clone(), &HeadphoneConfig::default()).unwrap();
        assert_eq!(filter.fmt_in.physical_channels, AOUT_CHANS_5_0);
        assert_eq!(filter.fmt_in.channels, 5);
        assert_eq!(filter.fmt_out.format, VLC_CODEC_FL32);

        // With no_dolby = true, physical channels remain stereo.
        fmt_in.chan_mode = 0;
        let cfg = HeadphoneConfig {
            dim: 10,
            compensate: true,
            no_dolby: true,
        };
        let comp_filter = HeadphoneFilter::open(fmt_in, fmt_out, &cfg).unwrap();
        let uncomp_filter = HeadphoneFilter::open(
            AudioSampleFormat::new(AOUT_CHANS_STEREO, 44_100),
            AudioSampleFormat::new(AOUT_CHANS_STEREO, 44_100),
            &HeadphoneConfig::default(),
        )
        .unwrap();
        assert!(comp_filter.atomic_operations[0].delay < uncomp_filter.atomic_operations[0].delay);
    }

    #[test]
    fn impulse_response_spans_overflow_across_blocks() {
        let fmt_in = AudioSampleFormat::new(AOUT_CHANS_MONO, 48_000);
        let fmt_out = AudioSampleFormat::new(AOUT_CHANS_STEREO, 48_000);
        let cfg = HeadphoneConfig {
            dim: 1,
            compensate: false,
            no_dolby: false,
        };
        let mut filter = HeadphoneFilter::open(fmt_in, fmt_out, &cfg).unwrap();

        // Mono uses AOUT_CHAN_CENTER -> 2 virtual center speakers -> 4 atomic ops.
        assert_eq!(filter.atomic_operations.len(), 4);
        let max_delay = filter
            .atomic_operations
            .iter()
            .map(|o| o.delay)
            .max()
            .unwrap();
        assert!(max_delay > 64);

        // Feed a single unit impulse in a short 64-sample block (< max_delay) so energy lands in overflow.
        let mut input = vec![0.0f32; 64];
        input[0] = 1.0;
        let mut in_bytes = Vec::with_capacity(input.len() * 4);
        for s in &input {
            in_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame1 = VlcFrame::new(in_bytes);
        frame1.nb_samples = 64;
        frame1.pts = vlc_tick_from_ms(100);

        let out1 = filter.convert(frame1).unwrap().unwrap();
        assert_eq!(out1.nb_samples, 64);
        assert_eq!(out1.pts, vlc_tick_from_ms(100));
        let out1_floats: Vec<f32> = out1
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        // Impulse hasn't arrived yet in first 64 samples.
        assert!(out1_floats.iter().all(|&x| x == 0.0));

        // Feed a second silent block long enough to drain the overflow buffer.
        let block2_len = max_delay + 16;
        let frame2_bytes = vec![0u8; block2_len * 4];
        let mut frame2 = VlcFrame::new(frame2_bytes);
        frame2.nb_samples = block2_len as u32;
        let out2 = filter.convert(frame2).unwrap().unwrap();
        let out2_floats: Vec<f32> = out2
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let total_energy: f32 = out2_floats.iter().map(|x| x.abs()).sum();
        assert!(total_energy > 0.0);

        // Empty frame returns None.
        let empty = VlcFrame::new(Vec::new());
        assert!(filter.convert(empty).unwrap().is_none());
        filter.close();
    }
}
