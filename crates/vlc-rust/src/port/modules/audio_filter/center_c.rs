//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/center.c` — Central channel audio filter.
//!
//! Upstream source: `modules/audio_filter/center.c`
//! Copyright (C) 2020 VLC authors and VideoLAN
//! Authors: Vedanta Nayak <vedantnayak2@gmail.com>
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream VideoLAN VLC provenance.

use crate::prelude::*;

/// Output channel count produced by the center channel filter (`NB_CHANNELS`).
pub const NB_CHANNELS: usize = 3;

/// Expected stereo input channel count.
pub const INPUT_CHANNELS: usize = 2;

/// Scaling factor `1 / sqrt(2)` applied when deriving the center channel from `(L + R) / 2`.
pub const CENTER_FACTOR: f32 = 0.70710678;

/// Upstream VLC channel mask bits from `include/vlc_es.h`.
pub const AOUT_CHAN_FRONT_CENTER: u16 = 1 << 0;
pub const AOUT_CHAN_FRONT_LEFT: u16 = 1 << 1;
pub const AOUT_CHAN_FRONT_RIGHT: u16 = 1 << 2;

pub const AOUT_CHAN_LEFT: u16 = AOUT_CHAN_FRONT_LEFT;
pub const AOUT_CHAN_RIGHT: u16 = AOUT_CHAN_FRONT_RIGHT;
pub const AOUT_CHAN_CENTER: u16 = AOUT_CHAN_FRONT_CENTER;

pub const AOUT_CHANS_FRONT: u16 = AOUT_CHAN_LEFT | AOUT_CHAN_RIGHT;
pub const AOUT_CHANS_2_0: u16 = AOUT_CHANS_FRONT;
pub const AOUT_CHANS_STEREO: u16 = AOUT_CHANS_2_0;
pub const AOUT_CHANS_3_0: u16 = AOUT_CHANS_FRONT | AOUT_CHAN_CENTER;

/// Canonical channel order indices from `vlc_chan_order_idx_t` in `include/vlc_aout.h`.
pub const AOUT_CHANIDX_LEFT: usize = 0;
pub const AOUT_CHANIDX_RIGHT: usize = 1;
pub const AOUT_CHANIDX_CENTER: usize = 7;

// Compile-time channel order invariant from upstream `Open()`.
const _: () = assert!(
    AOUT_CHANIDX_CENTER > AOUT_CHANIDX_RIGHT && AOUT_CHANIDX_RIGHT > AOUT_CHANIDX_LEFT
);

/// 32-bit little-endian float PCM FourCC (`f32l`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// 32-bit big-endian float PCM FourCC (`f32b`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit float PCM FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit float PCM FourCC (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Module descriptor metadata matching `vlc_module_begin() ... vlc_module_end()`.
pub const MODULE_SHORTNAME: &str = "Center";
pub const MODULE_DESCRIPTION: &str = "Create a central channel";
pub const MODULE_CAPABILITY: &str = "audio filter";
pub const MODULE_PRIORITY: i32 = 0;

/// Audio channel representation (`audio_channel_type_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub enum AudioChannelType {
    #[default]
    Bitmap,
    Ambisonics,
}

/// Audio stream sample format (`audio_sample_format_t` / `audio_format_t`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct AudioFormat {
    pub format: VlcFourcc,
    pub rate: u32,
    pub physical_channels: u16,
    pub chan_mode: u16,
    pub channel_type: AudioChannelType,
    pub bytes_per_frame: u32,
    pub frame_length: u32,
    pub bits_per_sample: u32,
    pub block_align: u32,
    pub channels: u8,
}

impl AudioFormat {
    /// Creates a new linear PCM audio format with the given FourCC, sample rate, and channel mask.
    pub fn new(format: VlcFourcc, rate: u32, physical_channels: u16) -> Self {
        let mut fmt = Self {
            format,
            rate,
            physical_channels,
            ..Self::default()
        };
        fmt.prepare();
        fmt
    }

    /// Returns the number of channels encoded in `physical_channels` (`aout_FormatNbChannels`).
    pub fn nb_channels(&self) -> u32 {
        self.physical_channels.count_ones()
    }

    /// Computes `channels`, `bits_per_sample`, `bytes_per_frame`, `frame_length`, and
    /// `block_align` for linear audio formats (`aout_FormatPrepare`).
    pub fn prepare(&mut self) {
        let chans = self.nb_channels();
        self.channels = chans as u8;
        self.bits_per_sample = if self.format == VLC_CODEC_FL32
            || self.format == VLC_CODEC_F32L
            || self.format == VLC_CODEC_F32B
        {
            32
        } else {
            0
        };
        if self.bits_per_sample > 0 {
            self.frame_length = 1;
            self.bytes_per_frame = (self.bits_per_sample / 8) * chans;
            self.block_align = self.bytes_per_frame;
        }
    }
}

/// Center channel synthesis audio filter (`modules/audio_filter/center.c`).
///
/// Accepts stereo (`AOUT_CHANS_STEREO`) input and produces 3.0 (`AOUT_CHANS_3_0`:
/// Left, Right, Center) `VLC_CODEC_FL32` audio output where:
/// `center = (left + right) * 0.70710678 / 2.0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CenterFilter {
    pub fmt_in: AudioFormat,
    pub fmt_out: AudioFormat,
}

impl CenterFilter {
    /// Opens and configures the center channel filter (`Open` in `center.c`).
    ///
    /// Returns `Err(VlcError::Unsupported(_))` if the input format does not have
    /// `AOUT_CHANS_STEREO` physical channels.
    pub fn open(mut fmt_in: AudioFormat) -> VlcResult<Self> {
        if fmt_in.physical_channels != AOUT_CHANS_STEREO {
            return Err(VlcError::Unsupported(format!(
                "center filter requires stereo input (0x{:04x}), got 0x{:04x}",
                AOUT_CHANS_STEREO, fmt_in.physical_channels
            )));
        }

        fmt_in.format = VLC_CODEC_FL32;
        fmt_in.prepare();

        let mut fmt_out = fmt_in.clone();
        fmt_out.format = VLC_CODEC_FL32;
        fmt_out.physical_channels = AOUT_CHANS_3_0;
        fmt_out.rate = fmt_in.rate;
        fmt_out.prepare();

        Ok(Self { fmt_in, fmt_out })
    }

    /// Processes interleaved `f32` stereo samples into interleaved 3.0 `(L, R, C)` samples.
    pub fn process_samples(&self, in_samples: &[f32]) -> VlcResult<Vec<f32>> {
        if in_samples.len() % INPUT_CHANNELS != 0 {
            return Err(VlcError::InvalidArg(format!(
                "stereo sample slice length {} is not a multiple of {}",
                in_samples.len(),
                INPUT_CHANNELS
            )));
        }

        let nb_samples = in_samples.len() / INPUT_CHANNELS;
        let mut out_samples = Vec::with_capacity(nb_samples * NB_CHANNELS);
        for pair in in_samples.chunks_exact(INPUT_CHANNELS) {
            let left = pair[0];
            let right = pair[1];
            let center = (left + right) * CENTER_FACTOR / 2.0;
            out_samples.push(left);
            out_samples.push(right);
            out_samples.push(center);
        }
        Ok(out_samples)
    }

    /// Processes an input `VlcFrame` of interleaved native-endian `f32` stereo samples
    /// (`Process` in `center.c`), returning a 3-channel `VlcFrame` with preserved timestamps.
    pub fn process_frame(&self, in_buf: VlcFrame) -> VlcResult<VlcFrame> {
        let nb_samples = in_buf.nb_samples as usize;
        let expected_bytes = nb_samples
            .checked_mul(INPUT_CHANNELS * std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("sample count overflow".to_string()))?;

        if in_buf.data.len() < expected_bytes {
            return Err(VlcError::InvalidArg(format!(
                "input frame too small: expected at least {} bytes for {} stereo f32 samples, got {}",
                expected_bytes,
                nb_samples,
                in_buf.data.len()
            )));
        }

        let out_bytes_len = nb_samples
            .checked_mul(NB_CHANNELS * std::mem::size_of::<f32>())
            .ok_or_else(|| VlcError::InvalidArg("output byte count overflow".to_string()))?;
        let mut out_data = Vec::with_capacity(out_bytes_len);

        let sample_bytes = &in_buf.data[..expected_bytes];
        for frame in sample_bytes.chunks_exact(INPUT_CHANNELS * std::mem::size_of::<f32>()) {
            let left = f32::from_ne_bytes([frame[0], frame[1], frame[2], frame[3]]);
            let right = f32::from_ne_bytes([frame[4], frame[5], frame[6], frame[7]]);
            let center = (left + right) * CENTER_FACTOR / 2.0;

            out_data.extend_from_slice(&left.to_ne_bytes());
            out_data.extend_from_slice(&right.to_ne_bytes());
            out_data.extend_from_slice(&center.to_ne_bytes());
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_rejects_non_stereo_and_configures_3_0() {
        let mono = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHAN_CENTER);
        assert!(matches!(CenterFilter::open(mono), Err(VlcError::Unsupported(_))));

        let stereo = AudioFormat::new(VLC_CODEC_F32L, 48_000, AOUT_CHANS_STEREO);
        let filter = CenterFilter::open(stereo).expect("stereo input should open");
        assert_eq!(filter.fmt_in.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_in.channels, 2);
        assert_eq!(filter.fmt_out.format, VLC_CODEC_FL32);
        assert_eq!(filter.fmt_out.physical_channels, AOUT_CHANS_3_0);
        assert_eq!(filter.fmt_out.channels, 3);
        assert_eq!(filter.fmt_out.rate, 48_000);
        assert_eq!(filter.fmt_out.bytes_per_frame, 12);
    }

    #[test]
    fn process_samples_computes_center_channel() {
        let stereo = AudioFormat::new(VLC_CODEC_FL32, 44_100, AOUT_CHANS_STEREO);
        let filter = CenterFilter::open(stereo).unwrap();

        let input = [1.0_f32, 0.5_f32, -0.4_f32, 0.4_f32];
        let output = filter.process_samples(&input).unwrap();
        assert_eq!(output.len(), 6);

        assert_eq!(output[0], 1.0);
        assert_eq!(output[1], 0.5);
        assert!((output[2] - (1.5 * CENTER_FACTOR / 2.0)).abs() < 1e-6);

        assert_eq!(output[3], -0.4);
        assert_eq!(output[4], 0.4);
        assert!(output[5].abs() < 1e-6);
    }

    #[test]
    fn process_frame_preserves_metadata_and_handles_empty() {
        let stereo = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_STEREO);
        let filter = CenterFilter::open(stereo).unwrap();

        let mut frame_bytes = Vec::new();
        for s in [0.25_f32, -0.75_f32] {
            frame_bytes.extend_from_slice(&s.to_ne_bytes());
        }
        let mut in_frame = VlcFrame::new(frame_bytes);
        in_frame.nb_samples = 1;
        in_frame.pts = vlc_tick_from_ms(120);
        in_frame.dts = vlc_tick_from_ms(100);
        in_frame.length = vlc_tick_from_ms(20);
        in_frame.flags = 0x04;

        let out_frame = filter.process_frame(in_frame).unwrap();
        assert_eq!(out_frame.nb_samples, 1);
        assert_eq!(out_frame.pts, vlc_tick_from_ms(120));
        assert_eq!(out_frame.dts, vlc_tick_from_ms(100));
        assert_eq!(out_frame.length, vlc_tick_from_ms(20));
        assert_eq!(out_frame.flags, 0x04);
        assert_eq!(out_frame.data.len(), 12);

        let c = f32::from_ne_bytes(out_frame.data[8..12].try_into().unwrap());
        assert!((c - (-0.5 * CENTER_FACTOR / 2.0)).abs() < 1e-6);

        let empty = VlcFrame::new(Vec::new());
        let out_empty = filter.process_frame(empty).unwrap();
        assert_eq!(out_empty.nb_samples, 0);
        assert!(out_empty.data.is_empty());
    }

    #[test]
    fn process_rejects_malformed_inputs() {
        let stereo = AudioFormat::new(VLC_CODEC_FL32, 48_000, AOUT_CHANS_STEREO);
        let filter = CenterFilter::open(stereo).unwrap();

        assert!(matches!(
            filter.process_samples(&[0.5]),
            Err(VlcError::InvalidArg(_))
        ));

        let mut short_frame = VlcFrame::new(vec![0u8; 4]);
        short_frame.nb_samples = 1;
        assert!(matches!(
            filter.process_frame(short_frame),
            Err(VlcError::InvalidArg(_))
        ));
    }
}
