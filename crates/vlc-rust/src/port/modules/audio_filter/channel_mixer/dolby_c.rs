//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/channel_mixer/dolby.c`:
//! simple decoder for Dolby Surround encoded streams.
//!
//! Upstream provenance:
//! - Source: `modules/audio_filter/channel_mixer/dolby.c` (VideoLAN / VLC)
//! - Copyright (C) 2005-2009 the VideoLAN team (Boris Dorès)
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later as distributed in upstream VLC.

use crate::prelude::*;

/// Module metadata matching `vlc_module_begin()` in `dolby.c`.
pub const MODULE_DESCRIPTION: &str = "Simple decoder for Dolby Surround encoded streams";
pub const MODULE_SHORTNAME: &str = "Dolby Surround decoder";
pub const MODULE_CAPABILITY: &str = "audio converter";
pub const MODULE_PRIORITY: i32 = 5;

/// Audio channel bitmask constants from `include/vlc_es.h`.
pub const AOUT_CHAN_CENTER: u32 = 1 << 0;
pub const AOUT_CHAN_LEFT: u32 = 1 << 1;
pub const AOUT_CHAN_RIGHT: u32 = 1 << 2;
pub const AOUT_CHAN_FRONT_LEFT_CENTER: u32 = 1 << 3;
pub const AOUT_CHAN_REARCENTER: u32 = 1 << 4;
pub const AOUT_CHAN_REARLEFT: u32 = 1 << 5;
pub const AOUT_CHAN_REARRIGHT: u32 = 1 << 6;
pub const AOUT_CHAN_FRONT_RIGHT_CENTER: u32 = 1 << 7;
pub const AOUT_CHAN_MIDDLELEFT: u32 = 1 << 8;
pub const AOUT_CHAN_MIDDLERIGHT: u32 = 1 << 9;
pub const AOUT_CHAN_TOP_CENTER: u32 = 1 << 10;
pub const AOUT_CHAN_TOP_FRONT_CENTER: u32 = 1 << 11;
pub const AOUT_CHAN_LFE: u32 = 1 << 12;
pub const AOUT_CHAN_TOP_FRONT_LEFT: u32 = 1 << 13;
pub const AOUT_CHAN_TOP_FRONT_RIGHT: u32 = 1 << 14;

pub const AOUT_CHANS_FRONT: u32 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_MIDDLE: u32 = AOUT_CHAN_MIDDLELEFT | AOUT_CHAN_MIDDLERIGHT;
pub const AOUT_CHANS_REAR: u32 = AOUT_CHAN_REARLEFT | AOUT_CHAN_REARRIGHT;
pub const AOUT_CHANS_STEREO: u32 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_3_0: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_3_0_BACK: u32 = AOUT_CHANS_FRONT | AOUT_CHAN_REARCENTER;
pub const AOUT_CHANS_4_0: u32 = AOUT_CHANS_FRONT | AOUT_CHANS_REAR;
pub const AOUT_CHANS_5_0: u32 = AOUT_CHANS_4_0 | AOUT_CHAN_CENTER;
pub const AOUT_CHANS_5_1: u32 = AOUT_CHANS_5_0 | AOUT_CHAN_LFE;
pub const AOUT_CHANS_7_1: u32 = AOUT_CHANS_5_1 | AOUT_CHANS_MIDDLE;

/// Audio channel mode flags from `include/vlc_es.h`.
pub const AOUT_CHANMODE_DUALMONO: u16 = 0x1;
pub const AOUT_CHANMODE_DOLBYSTEREO: u16 = 0x2;
pub const AOUT_CHANMODE_BINAURAL: u16 = 0x4;
pub const AOUT_CHANMODE_KARAOKE: u16 = 0x8;

/// 32-bit floating-point PCM fourcc codes from `include/vlc_fourcc.h`.
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Internal VLC channel ordering (`pi_vlc_chan_order_wg4` in `include/vlc_aout.h`).
pub const PI_VLC_CHAN_ORDER_WG4: [u32; 15] = [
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

/// Audio sample format subset used by `dolby.c` (`audio_sample_format_t`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u32,
    pub chan_mode: u16,
    pub channels: u8,
}

impl AudioFormat {
    /// Creates an `AudioFormat`, deriving `channels` from `physical_channels`
    /// like `aout_FormatPrepare`.
    pub const fn new(format: VlcFourcc, rate: u32, physical_channels: u32, chan_mode: u16) -> Self {
        Self {
            format,
            rate,
            physical_channels,
            chan_mode,
            channels: physical_channels.count_ones() as u8,
        }
    }

    /// Mirrors `aout_FormatNbChannels` in `include/vlc_aout.h`.
    pub const fn nb_channels(&self) -> usize {
        self.physical_channels.count_ones() as usize
    }
}

/// Output channel index mapping (`filter_sys_t` in `dolby.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterSys {
    pub left: Option<usize>,
    pub center: Option<usize>,
    pub right: Option<usize>,
    pub rear_left: Option<usize>,
    pub rear_center: Option<usize>,
    pub rear_right: Option<usize>,
}

/// Simple Dolby Surround decoder filter (`dolby.c`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DolbyDecoder {
    sys: FilterSys,
    fmt_in: AudioFormat,
    fmt_out: AudioFormat,
    nb_out_channels: usize,
    nb_rear: usize,
}

impl DolbyDecoder {
    /// Allocates and validates a Dolby Surround decoder (`Create` in `dolby.c`).
    pub fn create(fmt_in: &AudioFormat, fmt_out: &AudioFormat) -> VlcResult<Self> {
        // Validate audio filter format.
        if fmt_in.physical_channels != AOUT_CHANS_STEREO
            || (fmt_in.chan_mode & AOUT_CHANMODE_DOLBYSTEREO) == 0
            || fmt_out.channels <= 2
            || (fmt_in.chan_mode & !AOUT_CHANMODE_DOLBYSTEREO)
                != (fmt_out.chan_mode & !AOUT_CHANMODE_DOLBYSTEREO)
        {
            return Err(VlcError::Generic(
                "dolby: incompatible input/output channel configuration".to_string(),
            ));
        }

        if fmt_in.rate != fmt_out.rate {
            return Err(VlcError::Generic(
                "dolby: input and output sample rates must match".to_string(),
            ));
        }

        if fmt_in.format != VLC_CODEC_FL32 || fmt_out.format != VLC_CODEC_FL32 {
            return Err(VlcError::Generic(
                "dolby: only native FL32 sample format is supported".to_string(),
            ));
        }

        let mut sys = FilterSys::default();
        let mut offset = 0usize;

        for &chan in &PI_VLC_CHAN_ORDER_WG4 {
            if (fmt_out.physical_channels & chan) != 0 {
                match chan {
                    AOUT_CHAN_LEFT => sys.left = Some(offset),
                    AOUT_CHAN_CENTER => sys.center = Some(offset),
                    AOUT_CHAN_RIGHT => sys.right = Some(offset),
                    AOUT_CHAN_REARLEFT => sys.rear_left = Some(offset),
                    AOUT_CHAN_REARCENTER => sys.rear_center = Some(offset),
                    AOUT_CHAN_REARRIGHT => sys.rear_right = Some(offset),
                    _ => {}
                }
                offset += 1;
            }
        }

        let mut nb_rear = 0usize;
        if sys.rear_left.is_some() {
            nb_rear += 1;
        }
        if sys.rear_center.is_some() {
            nb_rear += 1;
        }
        if sys.rear_right.is_some() {
            nb_rear += 1;
        }

        Ok(Self {
            sys,
            fmt_in: *fmt_in,
            fmt_out: *fmt_out,
            nb_out_channels: fmt_out.nb_channels(),
            nb_rear,
        })
    }

    /// Returns the resolved WG4 channel offset mapping.
    pub const fn channel_map(&self) -> &FilterSys {
        &self.sys
    }

    /// Returns the validated input audio format.
    pub const fn fmt_in(&self) -> &AudioFormat {
        &self.fmt_in
    }

    /// Returns the validated output audio format.
    pub const fn fmt_out(&self) -> &AudioFormat {
        &self.fmt_out
    }

    /// Returns the number of output channels (`aout_FormatNbChannels(&fmt_out)`).
    pub const fn output_channels(&self) -> usize {
        self.nb_out_channels
    }

    /// Decodes interleaved stereo `f32` samples into multi-channel WG4-ordered `f32` samples.
    pub fn process_samples(&self, input: &[f32], nb_samples: usize) -> VlcResult<Vec<f32>> {
        let required_in = nb_samples
            .checked_mul(2)
            .ok_or_else(|| VlcError::InvalidArg("dolby: input sample count overflow".to_string()))?;
        if input.len() < required_in {
            return Err(VlcError::InvalidArg(format!(
                "dolby: expected at least {required_in} input f32 samples, got {}",
                input.len()
            )));
        }

        let total_out = nb_samples
            .checked_mul(self.nb_out_channels)
            .ok_or_else(|| VlcError::InvalidArg("dolby: output sample count overflow".to_string()))?;
        let mut output = vec![0.0f32; total_out];

        if self.nb_out_channels == 0 {
            return Ok(output);
        }

        let rear_divisor = self.nb_rear as f32;

        for i in 0..nb_samples {
            let mut left = input[i * 2];
            let mut right = input[i * 2 + 1];
            let rear = if self.nb_rear > 0 {
                (left - right) / rear_divisor
            } else {
                0.0
            };

            let out_base = i * self.nb_out_channels;

            if let Some(center_idx) = self.sys.center {
                let center = left + right;
                left -= center / 2.0;
                right -= center / 2.0;
                output[out_base + center_idx] = center;
            }

            if let Some(left_idx) = self.sys.left {
                output[out_base + left_idx] = left;
            }
            if let Some(right_idx) = self.sys.right {
                output[out_base + right_idx] = right;
            }
            if let Some(rear_left_idx) = self.sys.rear_left {
                output[out_base + rear_left_idx] = rear;
            }
            if let Some(rear_center_idx) = self.sys.rear_center {
                output[out_base + rear_center_idx] = rear;
            }
            if let Some(rear_right_idx) = self.sys.rear_right {
                output[out_base + rear_right_idx] = rear;
            }
        }

        Ok(output)
    }

    /// Converts an input `VlcFrame` containing native `FL32` stereo audio (`DoWork` in `dolby.c`).
    pub fn do_work(&self, in_frame: VlcFrame) -> VlcResult<VlcFrame> {
        let nb_samples = in_frame.nb_samples as usize;
        let sample_bytes = std::mem::size_of::<f32>();
        let required_bytes = nb_samples
            .checked_mul(2 * sample_bytes)
            .ok_or_else(|| VlcError::InvalidArg("dolby: input buffer size overflow".to_string()))?;

        if in_frame.data.len() < required_bytes {
            return Err(VlcError::InvalidArg(format!(
                "dolby: expected at least {required_bytes} input bytes, got {}",
                in_frame.data.len()
            )));
        }

        let mut in_samples = Vec::with_capacity(nb_samples * 2);
        for chunk in in_frame.data[..required_bytes].chunks_exact(sample_bytes) {
            in_samples.push(f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]));
        }

        let out_samples = self.process_samples(&in_samples, nb_samples)?;
        let mut out_bytes = Vec::with_capacity(out_samples.len() * sample_bytes);
        for sample in out_samples {
            out_bytes.extend_from_slice(&sample.to_ne_bytes());
        }

        let mut out_frame = VlcFrame::new(out_bytes);
        out_frame.nb_samples = in_frame.nb_samples;
        out_frame.dts = in_frame.dts;
        out_frame.pts = in_frame.pts;
        out_frame.length = in_frame.length;
        Ok(out_frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dolby_in_fmt(rate: u32) -> AudioFormat {
        AudioFormat::new(
            VLC_CODEC_FL32,
            rate,
            AOUT_CHANS_STEREO,
            AOUT_CHANMODE_DOLBYSTEREO,
        )
    }

    #[test]
    fn rejects_invalid_formats() {
        let valid_in = dolby_in_fmt(48_000);
        let valid_out = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_1, 0);
        assert!(DolbyDecoder::create(&valid_in, &valid_out).is_ok());

        // Missing DOLBYSTEREO mode on input.
        let no_dolby_in = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_STEREO, 0);
        assert!(DolbyDecoder::create(&no_dolby_in, &valid_out).is_err());

        // Output channels <= 2.
        let stereo_out = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_STEREO, 0);
        assert!(DolbyDecoder::create(&valid_in, &stereo_out).is_err());

        // Mismatched non-Dolby chan_mode bits.
        let dualmono_out = AudioFormat::new(
            VLC_CODEC_FL32,
            48_000,
            AOUT_CHANS_5_1,
            AOUT_CHANMODE_DUALMONO,
        );
        assert!(DolbyDecoder::create(&valid_in, &dualmono_out).is_err());

        // Mismatched sample rate.
        let rate_out = AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_5_1, 0);
        assert!(DolbyDecoder::create(&valid_in, &rate_out).is_err());

        // Non-FL32 format.
        let s16_out = AudioFormat::new(
            VlcFourcc::from_bytes(*b"s16l"),
            48_000,
            AOUT_CHANS_5_1,
            0,
        );
        assert!(DolbyDecoder::create(&valid_in, &s16_out).is_err());
    }

    #[test]
    fn maps_wg4_channels_for_5_1() {
        let fmt_in = dolby_in_fmt(48_000);
        let fmt_out = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_1, 0);
        let decoder = DolbyDecoder::create(&fmt_in, &fmt_out).expect("5.1 decoder");

        assert_eq!(decoder.output_channels(), 6);
        assert_eq!(
            decoder.channel_map(),
            &FilterSys {
                left: Some(0),
                right: Some(1),
                rear_left: Some(2),
                rear_right: Some(3),
                center: Some(4),
                rear_center: None,
            }
        );
    }

    #[test]
    fn decodes_dolby_surround_5_1_and_preserves_timestamps() {
        let fmt_in = dolby_in_fmt(48_000);
        let fmt_out = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_5_1, 0);
        let decoder = DolbyDecoder::create(&fmt_in, &fmt_out).expect("5.1 decoder");

        // Sample 0: pure center-like in-phase (L=0.5, R=0.5) => C=1.0, L=0, R=0, rear=0, LFE=0.
        // Sample 1: out-of-phase surround (L=0.6, R=-0.2) => C=0.4, L=0.4, R=-0.4, rear=(0.8)/2=0.4, LFE=0.
        let input_samples = [0.5f32, 0.5f32, 0.6f32, -0.2f32];
        let mut raw_in = Vec::with_capacity(input_samples.len() * 4);
        for s in input_samples {
            raw_in.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(raw_in);
        frame.nb_samples = 2;
        frame.pts = vlc_tick_from_ms(120);
        frame.dts = vlc_tick_from_ms(115);
        frame.length = vlc_tick_from_ms(20);
        frame.flags = 0xAA;

        let out_frame = decoder.do_work(frame).expect("do_work succeeds");
        assert_eq!(out_frame.nb_samples, 2);
        assert_eq!(out_frame.pts, vlc_tick_from_ms(120));
        assert_eq!(out_frame.dts, vlc_tick_from_ms(115));
        assert_eq!(out_frame.length, vlc_tick_from_ms(20));
        assert_eq!(out_frame.flags, 0);
        assert_eq!(out_frame.data.len(), 2 * 6 * 4);

        let out_floats: Vec<f32> = out_frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();

        let expected = [
            0.0f32, 0.0, 0.0, 0.0, 1.0, 0.0, // frame 0: L, R, RL, RR, C, LFE
            0.4, -0.4, 0.4, 0.4, 0.4, 0.0, // frame 1: L, R, RL, RR, C, LFE
        ];
        for (got, exp) in out_floats.iter().zip(expected.iter()) {
            assert!((got - exp).abs() < 1e-6, "got {got}, expected {exp}");
        }
    }

    #[test]
    fn decodes_3_0_back_without_center_channel() {
        // 3.0 back: LEFT | RIGHT | REARCENTER (no front center, single rear channel).
        let fmt_in = dolby_in_fmt(44_100);
        let fmt_out = AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_3_0_BACK, 0);
        let decoder = DolbyDecoder::create(&fmt_in, &fmt_out).expect("3.0 back decoder");

        // Without front center, L and R are passed directly and rear_center = (L - R) / 1.
        let out = decoder
            .process_samples(&[0.75f32, 0.25f32], 1)
            .expect("process succeeds");
        assert_eq!(out.len(), 3);
        assert!((out[0] - 0.75).abs() < 1e-6);
        assert!((out[1] - 0.25).abs() < 1e-6);
        assert!((out[2] - 0.50).abs() < 1e-6);
    }
}
