//! Pure-Rust port of `videolan/vlc` `modules/audio_mixer/integer.c` (integer software volume).
//!
//! Upstream provenance:
//! - File: `modules/audio_mixer/integer.c`
//! - Copyright (C) 2011 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use crate::prelude::*;

/// Module description string (`set_description`).
pub const MODULE_DESCRIPTION: &str = "Integer audio volume";
/// Module capability string (`set_capability`).
pub const MODULE_CAPABILITY: &str = "audio volume";
/// Module capability priority score (`set_capability`).
pub const MODULE_SCORE: i32 = 9;

/// Unsigned 8-bit PCM (`VLC_CODEC_U8`).
pub const VLC_CODEC_U8: VlcFourcc = VlcFourcc::from_bytes(*b"u8  ");
/// Signed 16-bit little-endian PCM (`VLC_CODEC_S16L`).
pub const VLC_CODEC_S16L: VlcFourcc = VlcFourcc::from_bytes(*b"s16l");
/// Signed 16-bit big-endian PCM (`VLC_CODEC_S16B`).
pub const VLC_CODEC_S16B: VlcFourcc = VlcFourcc::from_bytes(*b"s16b");
/// Signed 32-bit little-endian PCM (`VLC_CODEC_S32L`).
pub const VLC_CODEC_S32L: VlcFourcc = VlcFourcc::from_bytes(*b"s32l");
/// Signed 32-bit big-endian PCM (`VLC_CODEC_S32B`).
pub const VLC_CODEC_S32B: VlcFourcc = VlcFourcc::from_bytes(*b"s32b");

/// Signed 16-bit native-endian PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16B;
/// Signed 16-bit native-endian PCM (`VLC_CODEC_S16N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S16N: VlcFourcc = VLC_CODEC_S16L;

/// Signed 32-bit native-endian PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32B;
/// Signed 32-bit native-endian PCM (`VLC_CODEC_S32N`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_S32N: VlcFourcc = VLC_CODEC_S32L;

/// Fixed-point unity multiplier for 32-bit integer scaling (`1 << 24`).
const S32_SCALE_ONE: i64 = 1_i64 << 24;
/// Fixed-point unity multiplier for 16-bit / 8-bit integer scaling (`1 << 8`).
const S16_U8_SCALE_ONE: i64 = 1_i64 << 8;

/// Callback signature matching `audio_volume_t::amplify`.
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32);

/// Audio volume module instance mirroring `audio_volume_t` from `vlc_aout_volume.h`.
#[derive(Debug, Clone, Copy)]
pub struct AudioVolume {
    /// Audio sample format (`vol->format`).
    pub format: VlcFourcc,
    /// Bound amplifier callback (`vol->amplify`).
    pub amplify: Option<AmplifyFn>,
}

impl AudioVolume {
    /// Creates an unactivated `AudioVolume` for the given sample format.
    pub const fn new(format: VlcFourcc) -> Self {
        Self {
            format,
            amplify: None,
        }
    }

    /// Creates and activates an `AudioVolume` instance for `format`.
    pub fn open(format: VlcFourcc) -> VlcResult<Self> {
        let mut vol = Self::new(format);
        vol.activate()?;
        Ok(vol)
    }

    /// Mirrors upstream `Activate(vlc_object_t *)`, binding the format-specific filter.
    pub fn activate(&mut self) -> VlcResult<()> {
        if self.format == VLC_CODEC_S32N {
            self.amplify = Some(filter_s32n);
            Ok(())
        } else if self.format == VLC_CODEC_S16N {
            self.amplify = Some(filter_s16n);
            Ok(())
        } else if self.format == VLC_CODEC_U8 {
            self.amplify = Some(filter_u8);
            Ok(())
        } else {
            self.amplify = None;
            Err(VlcError::Unsupported(format!(
                "unsupported integer audio volume format: {}",
                self.format
            )))
        }
    }

    /// Invokes the bound amplifier callback on `block` if activated.
    pub fn amplify(&mut self, block: &mut VlcFrame, volume: f32) -> VlcResult<()> {
        let Some(func) = self.amplify else {
            return Err(VlcError::NoObj);
        };
        func(self, block, volume);
        Ok(())
    }
}

/// Applies software integer volume scaling to native-endian signed 32-bit PCM samples (`FilterS32N`).
pub fn filter_s32n(_vol: &mut AudioVolume, block: &mut VlcFrame, volume: f32) {
    let mult = (volume * (S32_SCALE_ONE as f32)).round() as i64;
    if mult == S32_SCALE_ONE {
        return;
    }

    let mult = mult as i128;
    for chunk in block.data.chunks_exact_mut(4) {
        let sample = i32::from_ne_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        let scaled = ((sample as i128 * mult) >> 24)
            .clamp(i32::MIN as i128, i32::MAX as i128) as i32;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Applies software integer volume scaling to native-endian signed 16-bit PCM samples (`FilterS16N`).
pub fn filter_s16n(_vol: &mut AudioVolume, block: &mut VlcFrame, volume: f32) {
    let mult = (volume * (S16_U8_SCALE_ONE as f32)).round() as i64;
    if mult == S16_U8_SCALE_ONE {
        return;
    }

    for chunk in block.data.chunks_exact_mut(2) {
        let sample = i16::from_ne_bytes([chunk[0], chunk[1]]);
        let scaled = ((sample as i64).saturating_mul(mult) >> 8)
            .clamp(i16::MIN as i64, i16::MAX as i64) as i16;
        chunk.copy_from_slice(&scaled.to_ne_bytes());
    }
}

/// Applies software integer volume scaling to unsigned 8-bit PCM samples (`FilterU8`).
pub fn filter_u8(_vol: &mut AudioVolume, block: &mut VlcFrame, volume: f32) {
    let mult = (volume * (S16_U8_SCALE_ONE as f32)).round() as i64;
    if mult == S16_U8_SCALE_ONE {
        return;
    }

    for byte in &mut block.data {
        let centered = byte.wrapping_sub(128) as i8;
        let scaled = ((centered as i64).saturating_mul(mult) >> 8)
            .clamp(i8::MIN as i64, i8::MAX as i64) as i8;
        *byte = (scaled as i16 + 128) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activate_supported_and_unsupported_formats() {
        assert_eq!(MODULE_CAPABILITY, "audio volume");
        assert_eq!(MODULE_SCORE, 9);

        assert!(AudioVolume::open(VLC_CODEC_S32N).is_ok());
        assert!(AudioVolume::open(VLC_CODEC_S16N).is_ok());
        assert!(AudioVolume::open(VLC_CODEC_U8).is_ok());

        let err = AudioVolume::open(VlcFourcc::from_bytes(*b"f32l")).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));
    }

    #[test]
    fn filter_s32n_scales_and_saturates() {
        let mut vol = AudioVolume::open(VLC_CODEC_S32N).unwrap();
        let input = [1_000_000_i32, -2_000_000_i32, i32::MAX, i32::MIN];
        let mut bytes = Vec::with_capacity(input.len() * 4);
        for s in input {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(bytes);
        vol.amplify(&mut frame, 0.5).unwrap();
        let half: Vec<i32> = frame
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(half, vec![500_000, -1_000_000, 1_073_741_823, -1_073_741_824]);

        vol.amplify(&mut frame, 4.0).unwrap();
        let boosted: Vec<i32> = frame
            .data
            .chunks_exact(4)
            .map(|c| i32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        assert_eq!(boosted, vec![2_000_000, -4_000_000, i32::MAX, i32::MIN]);
    }

    #[test]
    fn filter_s16n_scales_and_preserves_unity() {
        let mut vol = AudioVolume::open(VLC_CODEC_S16N).unwrap();
        let input = [1000_i16, -1000_i16, 20_000_i16, -20_000_i16];
        let mut bytes = Vec::with_capacity(input.len() * 2);
        for s in input {
            bytes.extend_from_slice(&s.to_ne_bytes());
        }

        let mut frame = VlcFrame::new(bytes);
        let original = frame.data.clone();
        vol.amplify(&mut frame, 1.0).unwrap();
        assert_eq!(frame.data, original);

        vol.amplify(&mut frame, 2.0).unwrap();
        let out: Vec<i16> = frame
            .data
            .chunks_exact(2)
            .map(|c| i16::from_ne_bytes([c[0], c[1]]))
            .collect();
        assert_eq!(out, vec![2000, -2000, i16::MAX, i16::MIN]);
    }

    #[test]
    fn filter_u8_centers_scales_and_saturates() {
        let mut vol = AudioVolume::open(VLC_CODEC_U8).unwrap();
        // Silence (128), +64 (192), -64 (64), min (0), max (255)
        let mut frame = VlcFrame::new(vec![128, 192, 64, 0, 255]);

        vol.amplify(&mut frame, 0.5).unwrap();
        assert_eq!(frame.data, vec![128, 160, 96, 64, 191]);

        let mut sat_frame = VlcFrame::new(vec![128, 228, 28]);
        vol.amplify(&mut sat_frame, 2.0).unwrap();
        assert_eq!(sat_frame.data, vec![128, 255, 0]);
    }

    #[test]
    fn unactivated_amplify_returns_no_obj() {
        let mut vol = AudioVolume::new(VLC_CODEC_S16N);
        let mut frame = VlcFrame::new(vec![0, 0]);
        let err = vol.amplify(&mut frame, 0.5).unwrap_err();
        assert_eq!(err, VlcError::NoObj);
    }
}
