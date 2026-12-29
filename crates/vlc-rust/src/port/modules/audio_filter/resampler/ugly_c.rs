//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/resampler/ugly.c`
//! ("zero-order hold 'ugly' resampler").
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/resampler/ugly.c`
//! - Copyright (C) 2002, 2006 VLC authors and VideoLAN
//! - Authors: Samuel Hocevar `<sam@zoy.org>`
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module description from `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Nearest-neighbor audio resampler";
/// Primary capability registered by `ugly.c`.
pub const CAPABILITY_CONVERTER: &str = "audio converter";
/// Submodule capability registered by `ugly.c`.
pub const CAPABILITY_RESAMPLER: &str = "audio resampler";
/// Priority score for both converter and resampler capabilities.
pub const CAPABILITY_PRIORITY: i32 = 2;

/// Converts a sample count at `rate` Hz into a `VlcTick` duration
/// (`vlc_tick_from_samples` in VLC).
pub const fn vlc_tick_from_samples(samples: u64, rate: u32) -> VlcTick {
    if rate == 0 {
        return 0;
    }
    let ticks = (CLOCK_FREQ as i128) * (samples as i128) / (rate as i128);
    if ticks > i64::MAX as i128 {
        i64::MAX
    } else if ticks < i64::MIN as i128 {
        i64::MIN
    } else {
        ticks as i64
    }
}

/// Checks whether a fourcc corresponds to a standard VLC linear PCM format.
pub const fn is_linear_pcm_fourcc(fourcc: VlcFourcc) -> bool {
    let b = fourcc.to_bytes();
    matches!(
        &b,
        b"u8  "
            | b"s8  "
            | b"u16l"
            | b"u16b"
            | b"s16l"
            | b"s16b"
            | b"u24l"
            | b"u24b"
            | b"s24l"
            | b"s24b"
            | b"u32l"
            | b"u32b"
            | b"s32l"
            | b"s32b"
            | b"fl32"
            | b"fl64"
            | b"f32l"
            | b"f32b"
            | b"f64l"
            | b"f64b"
    )
}

/// Audio stream format descriptor mirroring the fields of `audio_format_t`
/// used by `modules/audio_filter/resampler/ugly.c`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub struct AudioFormat {
    /// Sample codec/format fourcc (`i_format`).
    pub format: VlcFourcc,
    /// Sample rate in Hz (`i_rate`).
    pub rate: u32,
    /// Number of audio channels (`i_channels`).
    pub channels: u8,
    /// Bits per sample (`i_bitspersample`).
    pub bits_per_sample: u16,
    /// Bitmask of physical channels (`i_physical_channels`).
    pub physical_channels: u32,
}

impl AudioFormat {
    /// Creates a new `AudioFormat` with the given format, rate, channels, and bit depth.
    pub const fn new(
        format: VlcFourcc,
        rate: u32,
        channels: u8,
        bits_per_sample: u16,
    ) -> Self {
        Self {
            format,
            rate,
            channels,
            bits_per_sample,
            physical_channels: 0,
        }
    }

    /// Returns the number of channels (`aout_FormatNbChannels`).
    pub const fn nb_channels(&self) -> u32 {
        if self.channels > 0 {
            self.channels as u32
        } else {
            self.physical_channels.count_ones()
        }
    }

    /// Returns the byte size of a single interleaved audio frame (`framesize`).
    pub const fn frame_size(&self) -> usize {
        (self.bits_per_sample as usize / 8) * (self.nb_channels() as usize)
    }

    /// Returns `true` if the format represents linear PCM (`AOUT_FMT_LINEAR`).
    pub const fn is_linear(&self) -> bool {
        self.bits_per_sample >= 8
            && self.bits_per_sample % 8 == 0
            && self.nb_channels() > 0
    }
}

/// Zero-order hold ("ugly") nearest-neighbor audio resampler filter.
#[derive(Debug, Copy, Clone, Eq, PartialEq)]
pub struct UglyResampler {
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,
}

impl UglyResampler {
    /// Opens the `"audio converter"` capability (`Create` in `ugly.c`).
    ///
    /// Rejects configurations where input and output sample rates are already equal
    /// (`VLC_EGENERIC`), otherwise delegates to [`Self::create_resampler`].
    pub fn create(fmt_in: AudioFormat, fmt_out: AudioFormat) -> VlcResult<Self> {
        if fmt_in.rate == fmt_out.rate {
            return Err(VlcError::Generic(
                "audio converter requires differing input and output rates".to_string(),
            ));
        }
        Self::create_resampler(fmt_in, fmt_out)
    }

    /// Opens the `"audio resampler"` capability (`CreateResampler` in `ugly.c`).
    ///
    /// Requires matching sample formats, matching channel counts, linear PCM
    /// input (`AOUT_FMT_LINEAR`), and non-zero sample rates.
    pub fn create_resampler(fmt_in: AudioFormat, fmt_out: AudioFormat) -> VlcResult<Self> {
        if fmt_in.format != fmt_out.format
            || fmt_in.channels != fmt_out.channels
            || !fmt_in.is_linear()
            || fmt_in.rate == 0
            || fmt_out.rate == 0
        {
            return Err(VlcError::Generic(
                "incompatible audio format for ugly resampler".to_string(),
            ));
        }

        Ok(Self { fmt_in, fmt_out })
    }

    /// Returns the configured input audio format.
    pub const fn fmt_in(&self) -> &AudioFormat {
        &self.fmt_in
    }

    /// Returns the configured output audio format.
    pub const fn fmt_out(&self) -> &AudioFormat {
        &self.fmt_out
    }

    /// Resamples an audio block using zero-order hold (`DoWork` in `ugly.c`).
    ///
    /// Returns `None` when downsampling a block shorter than `in_rate / out_rate`
    /// frames (producing 0 output samples).
    pub fn do_work(&self, mut in_buf: VlcFrame) -> Option<VlcFrame> {
        let in_rate = self.fmt_in.rate;
        let out_rate = self.fmt_out.rate;

        // Check if we really need to run the resampler.
        if out_rate == in_rate {
            return Some(in_buf);
        }

        let framesize = self.fmt_in.frame_size();
        if framesize == 0 || in_rate == 0 || out_rate == 0 {
            return None;
        }

        // Clamp against actual byte length so malformed frames cannot panic.
        let available_samples = (in_buf.data.len() / framesize) as u64;
        let in_nb = (in_buf.nb_samples as u64).min(available_samples);
        let out_nb_u64 = in_nb * (out_rate as u64) / (in_rate as u64);

        // Downsampling a block shorter than in_rate / out_rate frames.
        if out_nb_u64 == 0 {
            return None;
        }

        let out_nb = u32::try_from(out_nb_u64).ok()?;
        let out_bytes = (out_nb as usize).checked_mul(framesize)?;
        let out_length = vlc_tick_from_samples(out_nb as u64, out_rate);

        if out_rate > in_rate {
            let mut out_data = vec![0u8; out_bytes];
            let mut out_off = 0usize;
            let mut in_off = 0usize;
            let mut remainder: u64 = 0;

            for _ in 0..out_nb {
                out_data[out_off..out_off + framesize]
                    .copy_from_slice(&in_buf.data[in_off..in_off + framesize]);
                out_off += framesize;

                remainder += in_rate as u64;
                while remainder >= out_rate as u64 {
                    in_off += framesize;
                    remainder -= out_rate as u64;
                }
            }

            Some(VlcFrame {
                data: out_data,
                pts: in_buf.pts,
                dts: in_buf.dts,
                length: out_length,
                flags: in_buf.flags,
                nb_samples: out_nb,
            })
        } else {
            // Downsampling operates in-place on `in_buf.data`, matching ugly.c.
            let mut out_off = 0usize;
            let mut in_off = 0usize;
            let mut remainder: u64 = 0;

            for _ in 0..out_nb {
                if out_off != in_off {
                    in_buf.data.copy_within(in_off..in_off + framesize, out_off);
                }
                out_off += framesize;

                remainder += in_rate as u64;
                while remainder >= out_rate as u64 {
                    in_off += framesize;
                    remainder -= out_rate as u64;
                }
            }

            in_buf.data.truncate(out_bytes);
            in_buf.nb_samples = out_nb;
            in_buf.length = out_length;
            Some(in_buf)
        }
    }
}

/// Functional wrapper matching `Create` in `ugly.c`.
pub fn create(fmt_in: AudioFormat, fmt_out: AudioFormat) -> VlcResult<UglyResampler> {
    UglyResampler::create(fmt_in, fmt_out)
}

/// Functional wrapper matching `CreateResampler` in `ugly.c`.
pub fn create_resampler(fmt_in: AudioFormat, fmt_out: AudioFormat) -> VlcResult<UglyResampler> {
    UglyResampler::create_resampler(fmt_in, fmt_out)
}

/// Functional wrapper matching `DoWork` in `ugly.c`.
pub fn do_work(resampler: &UglyResampler, in_buf: VlcFrame) -> Option<VlcFrame> {
    resampler.do_work(in_buf)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s16l_format(rate: u32, channels: u8) -> AudioFormat {
        AudioFormat::new(VlcFourcc::from_bytes(*b"s16l"), rate, channels, 16)
    }

    #[test]
    fn create_rejects_equal_rates_while_resampler_accepts() {
        let fmt = s16l_format(48_000, 2);
        assert!(create(fmt, fmt).is_err());

        let resampler = create_resampler(fmt, fmt).expect("resampler allows equal rates");
        let mut frame = VlcFrame::new(vec![1, 2, 3, 4]);
        frame.nb_samples = 1;
        frame.pts = 42_000;
        let out = do_work(&resampler, frame.clone()).expect("equal-rate passthrough");
        assert_eq!(out, frame);
    }

    #[test]
    fn create_resampler_validates_format_channels_and_linearity() {
        let f_in = s16l_format(44_100, 2);
        let f_diff_codec = AudioFormat::new(VlcFourcc::from_bytes(*b"fl32"), 48_000, 2, 32);
        assert!(create_resampler(f_in, f_diff_codec).is_err());

        let f_diff_ch = s16l_format(48_000, 1);
        assert!(create_resampler(f_in, f_diff_ch).is_err());

        let f_non_linear = AudioFormat::new(VlcFourcc::from_bytes(*b"mp3 "), 44_100, 2, 0);
        assert!(create_resampler(f_non_linear, s16l_format(48_000, 2)).is_err());
    }

    #[test]
    fn upsampling_duplicates_frames_zero_order_hold() {
        let f_in = s16l_format(24_000, 1);
        let f_out = s16l_format(48_000, 1);
        let resampler = create(f_in, f_out).unwrap();

        let mut frame = VlcFrame::new(vec![0x11, 0x22, 0x33, 0x44]);
        frame.nb_samples = 2;
        frame.pts = 10_000;

        let out = resampler.do_work(frame).expect("upsampled frame");
        assert_eq!(out.nb_samples, 4);
        assert_eq!(out.pts, 10_000);
        assert_eq!(out.length, vlc_tick_from_samples(4, 48_000));
        assert_eq!(out.data, vec![0x11, 0x22, 0x11, 0x22, 0x33, 0x44, 0x33, 0x44]);
    }

    #[test]
    fn downsampling_decimates_in_place_and_drops_short_blocks() {
        let f_in = s16l_format(48_000, 2);
        let f_out = s16l_format(16_000, 2);
        let resampler = create(f_in, f_out).unwrap();

        // 6 stereo s16l frames (4 bytes each = 24 bytes) -> 2 output frames (0 and 3).
        let mut data = Vec::new();
        for i in 0u8..6 {
            data.extend_from_slice(&[i, i + 10, i + 20, i + 30]);
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = 6;
        frame.pts = 5_000;

        let out = resampler.do_work(frame).expect("downsampled frame");
        assert_eq!(out.nb_samples, 2);
        assert_eq!(out.pts, 5_000);
        assert_eq!(out.length, vlc_tick_from_samples(2, 16_000));
        assert_eq!(out.data, vec![0, 10, 20, 30, 3, 13, 23, 33]);

        // Block shorter than in_rate / out_rate (2 < 3) produces 0 output samples -> None.
        let mut short_frame = VlcFrame::new(vec![1, 2, 3, 4, 5, 6, 7, 8]);
        short_frame.nb_samples = 2;
        assert!(resampler.do_work(short_frame).is_none());
    }
}
