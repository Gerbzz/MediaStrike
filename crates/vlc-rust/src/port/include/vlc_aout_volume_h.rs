//! Pure-Rust port of `videolan/vlc` `include/vlc_aout_volume.h` (audio volume module).
//!
//! Upstream source: `include/vlc_aout_volume.h`
//! Copyright (C) 2002-2009 VLC authors and VideoLAN
//! Authors: Christophe Massiot, Laurent Aimar
//! License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

use std::fmt;

use crate::prelude::*;

/// Upstream header guard mirror (`#define VLC_AOUT_MIXER_H 1`).
pub const VLC_AOUT_MIXER_H: i32 = 1;

/// Lightweight pure-Rust representation of `struct vlc_object_t` embedded at
/// the head of `struct audio_volume`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioVolumeObject {
    /// VLC object type identifier (e.g., `"audio volume"`).
    pub object_type: &'static str,
    /// Optional human-readable instance label.
    pub name: Option<String>,
}

impl Default for AudioVolumeObject {
    fn default() -> Self {
        Self {
            object_type: "audio volume",
            name: None,
        }
    }
}

/// Amplifier callback signature mirroring:
/// `void (*amplify)(audio_volume_t *, block_t *, float);`
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32);

/// C compatibility type alias for `audio_volume_t`.
pub type AudioVolumeT = AudioVolume;

/// Audio output volume module (`struct audio_volume` / `audio_volume_t`).
#[derive(Clone)]
pub struct AudioVolume {
    /// Embedded VLC object header (`struct vlc_object_t obj`).
    pub obj: AudioVolumeObject,
    /// Audio samples format (`vlc_fourcc_t format`).
    pub format: VlcFourcc,
    /// Amplifier callback (`void (*amplify)(audio_volume_t *, block_t *, float)`).
    pub amplify: Option<AmplifyFn>,
}

impl fmt::Debug for AudioVolume {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AudioVolume")
            .field("obj", &self.obj)
            .field("format", &self.format)
            .field("has_amplify", &self.amplify.is_some())
            .finish()
    }
}

impl Default for AudioVolume {
    fn default() -> Self {
        Self {
            obj: AudioVolumeObject::default(),
            format: VlcFourcc::default(),
            amplify: None,
        }
    }
}

impl AudioVolume {
    /// Creates a new `AudioVolume` instance for the given sample format without
    /// a bound amplifier callback.
    pub fn new(format: VlcFourcc) -> Self {
        Self {
            obj: AudioVolumeObject::default(),
            format,
            amplify: None,
        }
    }

    /// Creates a new `AudioVolume` instance with a bound amplifier callback.
    pub fn with_amplify(format: VlcFourcc, amplify: AmplifyFn) -> Self {
        Self {
            obj: AudioVolumeObject::default(),
            format,
            amplify: Some(amplify),
        }
    }

    /// Binds or replaces the amplifier callback.
    pub fn set_amplify(&mut self, amplify: Option<AmplifyFn>) {
        self.amplify = amplify;
    }

    /// Returns `true` if an amplifier callback is currently bound.
    pub fn has_amplify(&self) -> bool {
        self.amplify.is_some()
    }

    /// Invokes the bound amplifier callback on `block` with linear gain `volume`.
    ///
    /// Returns [`VlcError::InvalidArg`] if `volume` is NaN, or
    /// [`VlcError::Unsupported`] if no `amplify` callback has been bound.
    pub fn apply(&mut self, block: &mut VlcFrame, volume: f32) -> VlcResult<()> {
        if volume.is_nan() {
            return Err(VlcError::InvalidArg(
                "audio volume factor must not be NaN".to_string(),
            ));
        }
        let Some(callback) = self.amplify else {
            return Err(VlcError::Unsupported(format!(
                "no amplify callback registered for format {}",
                self.format
            )));
        };
        callback(self, block, volume);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scale_f32_le(_vol: &mut AudioVolume, block: &mut VlcFrame, gain: f32) {
        for chunk in block.data.chunks_exact_mut(4) {
            let sample = f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let scaled = (sample * gain).to_le_bytes();
            chunk.copy_from_slice(&scaled);
        }
    }

    #[test]
    fn default_header_and_object_metadata() {
        assert_eq!(VLC_AOUT_MIXER_H, 1);
        let vol: AudioVolumeT = AudioVolume::new(VlcFourcc::from_bytes(*b"fl32"));
        assert_eq!(vol.obj.object_type, "audio volume");
        assert_eq!(vol.obj.name, None);
        assert_eq!(vol.format, VlcFourcc::from_bytes(*b"fl32"));
        assert!(!vol.has_amplify());
    }

    #[test]
    fn apply_scales_audio_block_when_bound() {
        let mut vol = AudioVolume::with_amplify(VlcFourcc::from_bytes(*b"fl32"), scale_f32_le);
        assert!(vol.has_amplify());

        let mut bytes = Vec::with_capacity(8);
        bytes.extend_from_slice(&0.5_f32.to_le_bytes());
        bytes.extend_from_slice(&(-0.25_f32).to_le_bytes());
        let mut block = VlcFrame::new(bytes);
        block.nb_samples = 2;

        vol.apply(&mut block, 0.5).expect("amplify should succeed");

        let s0 = f32::from_le_bytes(block.data[0..4].try_into().unwrap());
        let s1 = f32::from_le_bytes(block.data[4..8].try_into().unwrap());
        assert!((s0 - 0.25).abs() < 1e-6);
        assert!((s1 - (-0.125)).abs() < 1e-6);
    }

    #[test]
    fn apply_rejects_unbound_callback_and_nan_volume() {
        let mut vol = AudioVolume::new(VlcFourcc::from_bytes(*b"s16l"));
        let mut block = VlcFrame::new(vec![0u8; 4]);

        let err = vol.apply(&mut block, 1.0).unwrap_err();
        assert!(matches!(err, VlcError::Unsupported(_)));

        vol.set_amplify(Some(scale_f32_le));
        let nan_err = vol.apply(&mut block, f32::NAN).unwrap_err();
        assert!(matches!(nan_err, VlcError::InvalidArg(_)));
    }
}
