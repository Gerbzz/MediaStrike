//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/trivial.c`.
//!
//! Trivial channel mixer plug-in (drops unwanted channels, upmixes mono/missing
//! channels with zero-fill or middle/rear fallback, and extracts unmapped
//! channels into VLC WG4 channel order).
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/channel_mixer/trivial.c`
//! - Copyright (C) 2002, 2006, 2014 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Bitfield representing physical audio channels (`vlc_channel_mask` / `AOUT_CHAN_*`).
pub type VlcChannelMask = u16;

/// Maximum number of mapped physical channels (`AOUT_CHAN_MAX`).
pub const AOUT_CHAN_MAX: usize = 15;

// Individual ECMA-407 / IEC 62574 channel bitmasks (`include/vlc_es.h`).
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

// Channel group bitmasks.
pub const AOUT_CHANS_MONO: VlcChannelMask = AOUT_CHAN_CENTER;
pub const AOUT_CHANS_FRONT: VlcChannelMask = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: VlcChannelMask = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: VlcChannelMask = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_CENTER: VlcChannelMask = AOUT_CHAN_CENTER | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_FRONT_CENTER: VlcChannelMask =
    AOUT_CHAN_FRONT_LEFT_CENTER | AOUT_CHAN_FRONT_RIGHT_CENTER;

// Common physical channel layouts.
pub const AOUT_CHANS_2_0: VlcChannelMask = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_4_0: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: VlcChannelMask = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: VlcChannelMask = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_4_0_MIDDLE: VlcChannelMask = AOUT_CHANS_FRONT | AOUT_CHANS_MIDDLE;
pub const AOUT_CHANS_5_0_MIDDLE: VlcChannelMask = AOUT_CHANS_4_0_MIDDLE | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1_MIDDLE: VlcChannelMask = AOUT_CHANS_5_0_MIDDLE | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: VlcChannelMask = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Native 32-bit float audio FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Internal VLC WG4 channel ordering (`pi_vlc_chan_order_wg4` without trailing sentinel).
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

/// Identity channel selection indices used by [`extract`].
const PI_SELECTIONS: [usize; AOUT_CHAN_MAX] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14,
];

/// Audio channel type (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio sample format (`audio_format_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct AudioSampleFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: VlcChannelMask,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bitspersample: u32,
    pub channels: u8,
}

impl Default for AudioSampleFormat {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: 0,
            chan_mode: 0,
            channel_type: AudioChannelType::Bitmap,
            bitspersample: 32,
            channels: 0,
        }
    }
}

impl AudioSampleFormat {
    /// Returns the number of physical channels set in `physical_channels` (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }
}

/// Selected mixing strategy for `trivial.c` (`filter_ops`).
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub enum TrivialMixerMode {
    Equals,
    Extract,
    Upmix,
    Downmix,
}

/// Private filter state (`filter_sys_t`).
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct FilterSys {
    pub channel_map: [i32; AOUT_CHAN_MAX],
}

impl Default for FilterSys {
    fn default() -> Self {
        Self {
            channel_map: [-1; AOUT_CHAN_MAX],
        }
    }
}

/// Trivial audio channel mixer filter.
#[derive(Debug, Clone, PartialEq)]
pub struct TrivialChannelMixer {
    pub fmt_in: AudioSampleFormat,
    pub fmt_out: AudioSampleFormat,
    pub mode: TrivialMixerMode,
    pub sys: Option<FilterSys>,
    /// Number of dropped unmapped channels when `fmt_in.channels > AOUT_CHAN_MAX`.
    pub dropped_unmapped_channels: Option<u8>,
}

impl TrivialChannelMixer {
    /// Probes and initializes the trivial channel mixer (`Create`).
    pub fn create(fmt_in: AudioSampleFormat, fmt_out: AudioSampleFormat) -> VlcResult<Self> {
        if fmt_in.physical_channels == 0 {
            if fmt_in.channels == 0 {
                return Err(VlcError::InvalidArg(
                    "unmapped input format must have channels > 0".into(),
                ));
            }
            if fmt_out.physical_channels == 0 {
                return Err(VlcError::Generic(
                    "output physical_channels must be non-zero".into(),
                ));
            }
            if fmt_out.nb_channels() == u32::from(fmt_in.channels) {
                return Ok(Self {
                    fmt_in,
                    fmt_out,
                    mode: TrivialMixerMode::Equals,
                    sys: None,
                    dropped_unmapped_channels: None,
                });
            }
            let dropped = if usize::from(fmt_in.channels) > AOUT_CHAN_MAX {
                Some(fmt_in.channels - AOUT_CHAN_MAX as u8)
            } else {
                None
            };
            return Ok(Self {
                fmt_in,
                fmt_out,
                mode: TrivialMixerMode::Extract,
                sys: None,
                dropped_unmapped_channels: dropped,
            });
        }

        if fmt_in.format != fmt_out.format
            || fmt_in.rate != fmt_out.rate
            || fmt_in.format != VLC_CODEC_FL32
        {
            return Err(VlcError::Generic(
                "trivial mixer requires identical FL32 format and sample rate".into(),
            ));
        }

        // Trivial is the lowest priority converter: if chan_mode differs,
        // this filter still converts channels (and ignores chan_mode).
        if fmt_in.physical_channels == fmt_out.physical_channels
            && fmt_in.chan_mode == fmt_out.chan_mode
        {
            return Err(VlcError::Generic(
                "input and output channel configurations are already identical".into(),
            ));
        }

        let in_nb = fmt_in.nb_channels();
        let out_nb = fmt_out.nb_channels();

        if out_nb == 1 && in_nb == 1 {
            return Ok(Self {
                fmt_in,
                fmt_out,
                mode: TrivialMixerMode::Equals,
                sys: None,
                dropped_unmapped_channels: None,
            });
        }

        let in_physical = fmt_in.physical_channels;
        let out_physical = fmt_out.physical_channels;

        // Fill src_chans: contains a sorted index of all present input channels.
        let mut src_idx: i32 = 0;
        let mut src_chans = [-1i32; AOUT_CHAN_MAX];
        for i in 0..AOUT_CHAN_MAX {
            if (PI_VLC_CHAN_ORDER_WG4[i] & in_physical) != 0 {
                src_chans[i] = src_idx;
                src_idx += 1;
            }
        }

        let mut dst_idx: usize = 0;
        let mut channel_map = [-1i32; AOUT_CHAN_MAX];
        for i in 0..AOUT_CHAN_MAX {
            let chan = PI_VLC_CHAN_ORDER_WG4[i];
            if (chan & out_physical) == 0 {
                continue;
            }

            if in_nb == 1 {
                // Input is mono, copy the mono channel to Left, Right.
                channel_map[dst_idx] = if (chan & AOUT_CHANS_FRONT) != 0 { 0 } else { -1 };
            } else if src_chans[i] != -1 {
                // Input and output have the same channel.
                debug_assert!((chan & in_physical) != 0);
                channel_map[dst_idx] = src_chans[i];
            } else if (chan & AOUT_CHANS_MIDDLE) != 0 && (out_physical & AOUT_CHANS_REAR) == 0 {
                // Use Rear chans as Middle chans if Rear chans are not used.
                channel_map[dst_idx] = if i + 2 < AOUT_CHAN_MAX {
                    src_chans[i + 2]
                } else {
                    -1
                };
            } else if (chan & AOUT_CHANS_REAR) != 0 && (out_physical & AOUT_CHANS_MIDDLE) == 0 {
                // Use Middle chans as Rear chans if Middle chans are not used.
                channel_map[dst_idx] = if i >= 2 { src_chans[i - 2] } else { -1 };
            } else if (chan & AOUT_CHANS_FRONT_CENTER) != 0
                && (chan & AOUT_CHANS_MIDDLE) == 0
                && (out_physical & AOUT_CHANS_REAR) == 0
            {
                // Use fallback slot as Front Center chans if Rear chans are not used.
                channel_map[dst_idx] = if i + 2 < AOUT_CHAN_MAX {
                    src_chans[i + 2]
                } else {
                    -1
                };
            } else {
                channel_map[dst_idx] = -1;
            }

            dst_idx += 1;
            if dst_idx >= AOUT_CHAN_MAX {
                break;
            }
        }

        debug_assert!((0..out_nb as usize).all(|i| {
            i >= AOUT_CHAN_MAX || channel_map[i] == -1 || (channel_map[i] as u32) < in_nb
        }));

        if out_nb == in_nb {
            // Channel layouts can differ while channel order remains identical
            // (e.g. AOUT_CHANS_5_1 <-> AOUT_CHANS_5_1_MIDDLE).
            let is_equals = (0..out_nb as usize)
                .all(|i| i < AOUT_CHAN_MAX && channel_map[i] == i as i32);
            if is_equals {
                return Ok(Self {
                    fmt_in,
                    fmt_out,
                    mode: TrivialMixerMode::Equals,
                    sys: None,
                    dropped_unmapped_channels: None,
                });
            }
        }

        let mode = if out_nb > in_nb {
            TrivialMixerMode::Upmix
        } else {
            TrivialMixerMode::Downmix
        };

        Ok(Self {
            fmt_in,
            fmt_out,
            mode,
            sys: Some(FilterSys { channel_map }),
            dropped_unmapped_channels: None,
        })
    }

    /// Filters a single audio frame according to the configured mixer mode.
    pub fn filter_audio(&self, frame: VlcFrame) -> VlcResult<VlcFrame> {
        match self.mode {
            TrivialMixerMode::Equals => Ok(equals(frame)),
            TrivialMixerMode::Extract => extract(&self.fmt_in, &self.fmt_out, frame),
            TrivialMixerMode::Upmix => {
                let sys = self
                    .sys
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing filter sys for upmix".into()))?;
                upmix(&self.fmt_in, &self.fmt_out, sys, frame)
            }
            TrivialMixerMode::Downmix => {
                let sys = self
                    .sys
                    .as_ref()
                    .ok_or_else(|| VlcError::Generic("missing filter sys for downmix".into()))?;
                downmix(&self.fmt_in, &self.fmt_out, sys, frame)
            }
        }
    }
}

/// Pass-through mixer (`Equals`).
pub fn equals(frame: VlcFrame) -> VlcFrame {
    frame
}

/// Trivially upmixes FL32 samples (`Upmix`).
pub fn upmix(
    fmt_in: &AudioSampleFormat,
    fmt_out: &AudioSampleFormat,
    sys: &FilterSys,
    in_buf: VlcFrame,
) -> VlcResult<VlcFrame> {
    let input_nb = fmt_in.nb_channels() as usize;
    let output_nb = fmt_out.nb_channels() as usize;

    if input_nb == 0 || input_nb >= output_nb || output_nb > AOUT_CHAN_MAX {
        return Err(VlcError::InvalidArg(
            "invalid channel counts for upmix".into(),
        ));
    }

    let nb_samples = in_buf.nb_samples as usize;
    let sample_bytes = std::mem::size_of::<f32>();
    let required_in_bytes = nb_samples
        .checked_mul(input_nb)
        .and_then(|n| n.checked_mul(sample_bytes))
        .ok_or(VlcError::NoMem)?;
    if in_buf.data.len() < required_in_bytes {
        return Err(VlcError::InvalidArg(
            "input buffer shorter than nb_samples * input_nb * 4".into(),
        ));
    }

    let out_bytes = in_buf
        .data
        .len()
        .checked_mul(output_nb)
        .map(|n| n / input_nb)
        .ok_or(VlcError::NoMem)?;
    let mut out_data = vec![0u8; out_bytes];

    for i in 0..nb_samples {
        let src_base = i * input_nb * sample_bytes;
        let dst_base = i * output_nb * sample_bytes;
        for j in 0..output_nb {
            let val: f32 = if sys.channel_map[j] == -1 {
                0.0
            } else {
                let ch = sys.channel_map[j] as usize;
                let off = src_base + ch * sample_bytes;
                f32::from_ne_bytes([
                    in_buf.data[off],
                    in_buf.data[off + 1],
                    in_buf.data[off + 2],
                    in_buf.data[off + 3],
                ])
            };
            let dst_off = dst_base + j * sample_bytes;
            out_data[dst_off..dst_off + sample_bytes].copy_from_slice(&val.to_ne_bytes());
        }
    }

    Ok(VlcFrame {
        data: out_data,
        pts: in_buf.pts,
        dts: in_buf.dts,
        length: in_buf.length,
        flags: in_buf.flags,
        nb_samples: in_buf.nb_samples,
    })
}

/// Trivially downmixes FL32 samples in place (`Downmix`).
pub fn downmix(
    fmt_in: &AudioSampleFormat,
    fmt_out: &AudioSampleFormat,
    sys: &FilterSys,
    mut buf: VlcFrame,
) -> VlcResult<VlcFrame> {
    let input_nb = fmt_in.nb_channels() as usize;
    let output_nb = fmt_out.nb_channels() as usize;

    if input_nb == 0 || input_nb < output_nb || output_nb > AOUT_CHAN_MAX {
        return Err(VlcError::InvalidArg(
            "invalid channel counts for downmix".into(),
        ));
    }

    let nb_samples = buf.nb_samples as usize;
    let sample_bytes = std::mem::size_of::<f32>();
    let required_in_bytes = nb_samples
        .checked_mul(input_nb)
        .and_then(|n| n.checked_mul(sample_bytes))
        .ok_or(VlcError::NoMem)?;
    if buf.data.len() < required_in_bytes {
        return Err(VlcError::InvalidArg(
            "input buffer shorter than nb_samples * input_nb * 4".into(),
        ));
    }

    let mut scratch = [0.0f32; AOUT_CHAN_MAX];

    for i in 0..nb_samples {
        let src_base = i * input_nb * sample_bytes;
        let dst_base = i * output_nb * sample_bytes;

        for j in 0..output_nb {
            scratch[j] = if sys.channel_map[j] == -1 {
                0.0
            } else {
                let ch = sys.channel_map[j] as usize;
                let off = src_base + ch * sample_bytes;
                f32::from_ne_bytes([
                    buf.data[off],
                    buf.data[off + 1],
                    buf.data[off + 2],
                    buf.data[off + 3],
                ])
            };
        }

        for (j, &sample) in scratch[..output_nb].iter().enumerate() {
            let dst_off = dst_base + j * sample_bytes;
            buf.data[dst_off..dst_off + sample_bytes].copy_from_slice(&sample.to_ne_bytes());
        }
    }

    let new_len = buf.data.len() * output_nb / input_nb;
    buf.data.truncate(new_len);

    Ok(buf)
}

/// Extracts mapped channels from unmapped input channels (`Extract` + `aout_ChannelExtract`).
pub fn extract(
    fmt_in: &AudioSampleFormat,
    fmt_out: &AudioSampleFormat,
    in_buf: VlcFrame,
) -> VlcResult<VlcFrame> {
    let out_channels = fmt_out.nb_channels() as usize;
    let in_channels = usize::from(fmt_in.channels);
    let nb_samples = in_buf.nb_samples as usize;
    let bits_per_sample = fmt_out.bitspersample as usize;

    if !matches!(bits_per_sample, 8 | 16 | 32 | 64) {
        return Err(VlcError::Unsupported(format!(
            "unsupported bitspersample for channel extract: {bits_per_sample}"
        )));
    }
    if out_channels > AOUT_CHAN_MAX || out_channels > in_channels {
        return Err(VlcError::InvalidArg(
            "invalid channel counts for extract".into(),
        ));
    }

    let bytes_per_sample = bits_per_sample / 8;
    let required_in_bytes = nb_samples
        .checked_mul(in_channels)
        .and_then(|n| n.checked_mul(bytes_per_sample))
        .ok_or(VlcError::NoMem)?;
    if in_buf.data.len() < required_in_bytes {
        return Err(VlcError::InvalidArg(
            "input buffer shorter than required extract sample bytes".into(),
        ));
    }

    let out_size = nb_samples
        .checked_mul(bits_per_sample)
        .and_then(|n| n.checked_mul(out_channels))
        .map(|n| n / 8)
        .ok_or(VlcError::NoMem)?;
    let mut out_data = vec![0u8; out_size];

    aout_channel_extract(
        &mut out_data,
        out_channels,
        &in_buf.data,
        in_channels,
        nb_samples,
        &PI_SELECTIONS,
        bits_per_sample,
    );

    Ok(VlcFrame {
        data: out_data,
        pts: in_buf.pts,
        dts: in_buf.dts,
        length: in_buf.length,
        flags: in_buf.flags,
        nb_samples: in_buf.nb_samples,
    })
}

/// Safe Rust equivalent of `aout_ChannelExtract` (`src/audio_output/common.c`).
pub fn aout_channel_extract(
    dst: &mut [u8],
    dst_channels: usize,
    src: &[u8],
    src_channels: usize,
    sample_count: usize,
    selection: &[usize],
    bits_per_sample: usize,
) {
    let bytes = bits_per_sample / 8;
    if bytes == 0 || dst_channels == 0 || src_channels == 0 {
        return;
    }

    for i in 0..sample_count {
        let src_frame = i * src_channels * bytes;
        let dst_frame = i * dst_channels * bytes;
        for j in 0..dst_channels {
            let src_off = src_frame + selection[j] * bytes;
            let dst_off = dst_frame + j * bytes;
            dst[dst_off..dst_off + bytes].copy_from_slice(&src[src_off..src_off + bytes]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fl32_bytes(samples: &[f32]) -> Vec<u8> {
        let mut out = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            out.extend_from_slice(&s.to_ne_bytes());
        }
        out
    }

    fn read_fl32(bytes: &[u8]) -> Vec<f32> {
        bytes
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn downmix_5_1_to_stereo_drops_surround_and_lfe() {
        let fmt_in = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1,
            ..Default::default()
        };
        let fmt_out = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_2_0,
            ..Default::default()
        };

        let mixer = TrivialChannelMixer::create(fmt_in, fmt_out).expect("create downmix");
        assert_eq!(mixer.mode, TrivialMixerMode::Downmix);

        // WG4 order for 5.1: L, R, RL, RR, C, LFE
        let mut frame = VlcFrame::new(fl32_bytes(&[
            0.1, 0.2, 0.3, 0.4, 0.5, 0.6, // sample 0
            -0.1, -0.2, -0.3, -0.4, -0.5, -0.6, // sample 1
        ]));
        frame.nb_samples = 2;
        frame.pts = vlc_tick_from_ms(10);

        let out = mixer.filter_audio(frame).expect("downmix");
        assert_eq!(out.pts, vlc_tick_from_ms(10));
        assert_eq!(read_fl32(&out.data), vec![0.1, 0.2, -0.1, -0.2]);
    }

    #[test]
    fn upmix_mono_to_3_0_duplicates_to_front_and_zeroes_center() {
        let fmt_in = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 44_100,
            physical_channels: AOUT_CHANS_MONO,
            ..Default::default()
        };
        let fmt_out = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 44_100,
            physical_channels: AOUT_CHANS_3_0,
            ..Default::default()
        };

        let mixer = TrivialChannelMixer::create(fmt_in, fmt_out).expect("create upmix");
        assert_eq!(mixer.mode, TrivialMixerMode::Upmix);

        let mut frame = VlcFrame::new(fl32_bytes(&[0.75, -0.25]));
        frame.nb_samples = 2;
        frame.dts = vlc_tick_from_ms(5);

        let out = mixer.filter_audio(frame).expect("upmix");
        assert_eq!(out.dts, vlc_tick_from_ms(5));
        // WG4 order for 3.0: L, R, C
        assert_eq!(read_fl32(&out.data), vec![0.75, 0.75, 0.0, -0.25, -0.25, 0.0]);
    }

    #[test]
    fn equivalent_5_1_and_5_1_middle_uses_equals_mode() {
        let fmt_in = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1,
            ..Default::default()
        };
        let fmt_out = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_5_1_MIDDLE,
            ..Default::default()
        };

        let mixer = TrivialChannelMixer::create(fmt_in, fmt_out).expect("5.1 middle equiv");
        assert_eq!(mixer.mode, TrivialMixerMode::Equals);
    }

    #[test]
    fn unmapped_channels_select_extract_and_report_dropped_count() {
        let fmt_in = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: 0,
            channels: 18,
            bitspersample: 16,
            ..Default::default()
        };
        let fmt_out = AudioSampleFormat {
            format: VLC_CODEC_FL32,
            rate: 48_000,
            physical_channels: AOUT_CHANS_2_0,
            bitspersample: 16,
            ..Default::default()
        };

        let mixer = TrivialChannelMixer::create(fmt_in, fmt_out).expect("create extract");
        assert_eq!(mixer.mode, TrivialMixerMode::Extract);
        assert_eq!(mixer.dropped_unmapped_channels, Some(3));

        let mut raw = vec![0u8; 18 * 2];
        raw[0..2].copy_from_slice(&1000i16.to_ne_bytes());
        raw[2..4].copy_from_slice(&(-2000i16).to_ne_bytes());
        let mut frame = VlcFrame::new(raw);
        frame.nb_samples = 1;

        let out = mixer.filter_audio(frame).expect("extract");
        assert_eq!(out.data.len(), 4);
        assert_eq!(i16::from_ne_bytes([out.data[0], out.data[1]]), 1000);
        assert_eq!(i16::from_ne_bytes([out.data[2], out.data[3]]), -2000);
    }
}
