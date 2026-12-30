//! Pure-Rust port of `videolan/vlc` `modules/audio_mixer/float.c`.
//!
//! Upstream provenance:
//! - File: `modules/audio_mixer/float.c` (`float32.c : precise float32 audio volume implementation`)
//! - Copyright (C) 2002 VLC authors and VideoLAN
//! - Authors: Christophe Massiot <massiot@via.ecp.fr>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module description registered by `vlc_module_begin()`.
pub const MODULE_DESCRIPTION: &str = "Single precision audio volume";
/// Module capability string.
pub const MODULE_CAPABILITY: &str = "audio volume";
/// Module priority score.
pub const MODULE_SCORE: i32 = 10;

/// Little-endian 32-bit IEEE 754 float PCM (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// Big-endian 32-bit IEEE 754 float PCM (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");
/// Little-endian 64-bit IEEE 754 float PCM (`VLC_CODEC_F64L`).
pub const VLC_CODEC_F64L: VlcFourcc = VlcFourcc::from_bytes(*b"f64l");
/// Big-endian 64-bit IEEE 754 float PCM (`VLC_CODEC_F64B`).
pub const VLC_CODEC_F64B: VlcFourcc = VlcFourcc::from_bytes(*b"f64b");

/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;
/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Native-endian 64-bit float PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64B;
/// Native-endian 64-bit float PCM (`VLC_CODEC_FL64`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL64: VlcFourcc = VLC_CODEC_F64L;

/// Selected floating-point sample precision for `AudioVolume`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum FloatPrecision {
    /// 32-bit native-endian float (`VLC_CODEC_FL32`).
    Fl32,
    /// 64-bit native-endian float (`VLC_CODEC_FL64`).
    Fl64,
}

/// Pure-Rust representation of VLC `audio_volume_t` configured for float PCM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioVolume {
    /// Audio sample format (`VLC_CODEC_FL32` or `VLC_CODEC_FL64`).
    pub format: VlcFourcc,
    precision: FloatPrecision,
}

impl AudioVolume {
    /// Initializes the float audio volume mixer for `format` (mirrors upstream `Create`).
    pub fn create(format: VlcFourcc) -> VlcResult<Self> {
        let precision = if format == VLC_CODEC_FL32 {
            FloatPrecision::Fl32
        } else if format == VLC_CODEC_FL64 {
            FloatPrecision::Fl64
        } else {
            return Err(VlcError::Unsupported(format!(
                "unsupported audio volume format: {format}"
            )));
        };
        Ok(Self { format, precision })
    }

    /// Returns the active floating-point precision selected by `create`.
    pub const fn precision(&self) -> FloatPrecision {
        self.precision
    }

    /// Scales all complete samples in `buffer` in place by `multiplier`.
    pub fn amplify(&self, buffer: &mut VlcFrame, multiplier: f32) {
        match self.precision {
            FloatPrecision::Fl32 => filter_fl32(self, buffer, multiplier),
            FloatPrecision::Fl64 => filter_fl64(self, buffer, multiplier),
        }
    }
}

/// Scales native-endian `f32` samples in `buffer` by `multiplier` (mirrors `FilterFL32`).
pub fn filter_fl32(_volume: &AudioVolume, buffer: &mut VlcFrame, multiplier: f32) {
    if multiplier == 1.0 {
        return;
    }

    for chunk in buffer.data.chunks_exact_mut(std::mem::size_of::<f32>()) {
        let sample = f32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = sample * multiplier;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Scales native-endian `f64` samples in `buffer` by `multiplier` (mirrors `FilterFL64`).
pub fn filter_fl64(_volume: &AudioVolume, buffer: &mut VlcFrame, multiplier: f32) {
    let mult = multiplier as f64;
    if mult == 1.0 {
        return;
    }

    for chunk in buffer.data.chunks_exact_mut(std::mem::size_of::<f64>()) {
        let sample = f64::from_ne_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]);
        let scaled = sample * mult;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_f32(samples: &[f32]) -> VlcFrame {
        let mut data = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            data.extend_from_slice(&s.to_ne_bytes());
        }
        VlcFrame::new(data)
    }

    fn decode_f32(frame: &VlcFrame) -> Vec<f32> {
        frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    fn encode_f64(samples: &[f64]) -> VlcFrame {
        let mut data = Vec::with_capacity(samples.len() * 8);
        for &s in samples {
            data.extend_from_slice(&s.to_ne_bytes());
        }
        VlcFrame::new(data)
    }

    fn decode_f64(frame: &VlcFrame) -> Vec<f64> {
        frame
            .data
            .chunks_exact(8)
            .map(|c| f64::from_ne_bytes([c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7]]))
            .collect()
    }

    #[test]
    fn create_selects_fl32_fl64_and_rejects_other_formats() {
        let v32 = AudioVolume::create(VLC_CODEC_FL32).expect("FL32 should succeed");
        assert_eq!(v32.precision(), FloatPrecision::Fl32);
        assert_eq!(v32.format, VLC_CODEC_FL32);

        let v64 = AudioVolume::create(VLC_CODEC_FL64).expect("FL64 should succeed");
        assert_eq!(v64.precision(), FloatPrecision::Fl64);
        assert_eq!(v64.format, VLC_CODEC_FL64);

        let unsupported = VlcFourcc::from_bytes(*b"s16l");
        assert!(matches!(
            AudioVolume::create(unsupported),
            Err(VlcError::Unsupported(_))
        ));
        assert_eq!(MODULE_CAPABILITY, "audio volume");
        assert_eq!(MODULE_SCORE, 10);
    }

    #[test]
    fn filter_fl32_scales_and_handles_unity_and_trailing_bytes() {
        let vol = AudioVolume::create(VLC_CODEC_FL32).unwrap();
        let mut frame = encode_f32(&[0.5, -1.0, 0.25, 0.0]);
        frame.data.extend_from_slice(&[0xAA, 0xBB]);

        let raw_before = frame.data.clone();
        vol.amplify(&mut frame, 1.0);
        assert_eq!(frame.data, raw_before);

        vol.amplify(&mut frame, 0.5);
        assert_eq!(decode_f32(&frame), vec![0.25, -0.5, 0.125, 0.0]);
        assert_eq!(&frame.data[16..], &[0xAA, 0xBB]);
    }

    #[test]
    fn filter_fl64_scales_and_handles_unity_gain() {
        let vol = AudioVolume::create(VLC_CODEC_FL64).unwrap();
        let mut frame = encode_f64(&[1.5, -2.0, 0.0]);

        let raw_before = frame.data.clone();
        vol.amplify(&mut frame, 1.0);
        assert_eq!(frame.data, raw_before);

        vol.amplify(&mut frame, 2.0);
        assert_eq!(decode_f64(&frame), vec![3.0, -4.0, 0.0]);
    }
}
