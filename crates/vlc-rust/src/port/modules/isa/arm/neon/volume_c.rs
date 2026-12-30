//! Pure-Rust port of `videolan/vlc` `modules/isa/arm/neon/volume.c`
//! ("ARM NEON audio volume", Copyright (C) 2012 Rémi Denis-Courmont).
//!
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (LGPL-2.1-or-later), matching upstream `videolan/vlc`.

use crate::prelude::*;

/// Module subcategory (`SUBCAT_AUDIO_AFILTER`).
pub const MODULE_SUBCATEGORY: &str = "SUBCAT_AUDIO_AFILTER";
/// Module description (`N_("ARM NEON audio volume")`).
pub const MODULE_DESCRIPTION: &str = "ARM NEON audio volume";
/// Module capability (`"audio volume"`).
pub const MODULE_CAPABILITY: &str = "audio volume";
/// Module priority score (`10`).
pub const MODULE_PRIORITY: i32 = 10;

/// 32-bit little-endian IEEE-754 float PCM (`VLC_CODEC_F32L`).
pub const VLC_CODEC_F32L: VlcFourcc = VlcFourcc::from_bytes(*b"f32l");
/// 32-bit big-endian IEEE-754 float PCM (`VLC_CODEC_F32B`).
pub const VLC_CODEC_F32B: VlcFourcc = VlcFourcc::from_bytes(*b"f32b");

/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "little")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32L;

/// Native-endian 32-bit float PCM (`VLC_CODEC_FL32`).
#[cfg(target_endian = "big")]
pub const VLC_CODEC_FL32: VlcFourcc = VLC_CODEC_F32B;

/// Amplifier callback signature mirroring `audio_volume_t::amplify`.
pub type AmplifyFn = fn(&mut AudioVolume, &mut VlcFrame, f32) -> VlcResult<()>;

/// Audio volume filter state mirroring `struct audio_volume` (`audio_volume_t`).
#[derive(Debug, Clone)]
pub struct AudioVolume {
    /// Audio samples format (`vlc_fourcc_t`).
    pub format: VlcFourcc,
    /// Active amplification callback (`None` until [`probe`] succeeds).
    pub amplify: Option<AmplifyFn>,
}

impl Default for AudioVolume {
    fn default() -> Self {
        Self {
            format: VLC_CODEC_FL32,
            amplify: None,
        }
    }
}

impl AudioVolume {
    /// Creates an unprobed `AudioVolume` descriptor for `format`.
    pub fn new(format: VlcFourcc) -> Self {
        Self {
            format,
            amplify: None,
        }
    }

    /// Invokes the configured `amplify` callback on `block`.
    pub fn amplify_frame(&mut self, block: &mut VlcFrame, amp: f32) -> VlcResult<()> {
        let cb = self.amplify.ok_or(VlcError::NoObj)?;
        cb(self, block, amp)
    }
}

/// Returns whether ARM NEON is supported on the current compile-time target (`vlc_CPU_ARM_NEON()`).
pub const fn vlc_cpu_arm_neon() -> bool {
    cfg!(target_arch = "aarch64") || (cfg!(target_arch = "arm") && cfg!(target_feature = "neon"))
}

/// Probes the ARM NEON volume module for `volume` using [`vlc_cpu_arm_neon`].
pub fn probe(volume: &mut AudioVolume) -> VlcResult<()> {
    probe_with_neon(volume, vlc_cpu_arm_neon())
}

/// Probes the ARM NEON volume module with an explicit `has_arm_neon` capability flag.
///
/// Mirrors `Probe(vlc_object_t *)` in `modules/isa/arm/neon/volume.c`.
pub fn probe_with_neon(volume: &mut AudioVolume, has_arm_neon: bool) -> VlcResult<()> {
    if !has_arm_neon {
        return Err(VlcError::Generic(
            "ARM NEON CPU support is not available".to_string(),
        ));
    }

    if volume.format == VLC_CODEC_FL32 {
        volume.amplify = Some(amplify_float);
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "unsupported audio volume format: {}",
            volume.format
        )))
    }
}

/// Pure-Rust equivalent of `amplify_float_arm_neon(float *dst, const float *src, size_t size, float amp)`.
///
/// `src` and `dst` must have equal lengths that are a multiple of 4 `f32` samples (16 bytes),
/// matching the 128-bit NEON vector loop in `amplify.S`.
pub fn amplify_float_arm_neon(dst: &mut [f32], src: &[f32], amp: f32) -> VlcResult<()> {
    if dst.len() != src.len() {
        return Err(VlcError::InvalidArg(format!(
            "source length ({}) and destination length ({}) must match",
            src.len(),
            dst.len()
        )));
    }
    if src.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "NEON float buffer sample count ({}) must be a multiple of 4",
            src.len()
        )));
    }

    for (d_chunk, s_chunk) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d_chunk[0] = s_chunk[0] * amp;
        d_chunk[1] = s_chunk[1] * amp;
        d_chunk[2] = s_chunk[2] * amp;
        d_chunk[3] = s_chunk[3] * amp;
    }

    Ok(())
}

/// In-place 4-sample-aligned NEON kernel equivalent for `amplify_float_arm_neon(buf, buf, length, amp)`.
pub fn amplify_float_arm_neon_in_place(buf: &mut [f32], amp: f32) -> VlcResult<()> {
    if buf.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "NEON float buffer sample count ({}) must be a multiple of 4",
            buf.len()
        )));
    }

    for chunk in buf.chunks_exact_mut(4) {
        chunk[0] *= amp;
        chunk[1] *= amp;
        chunk[2] *= amp;
        chunk[3] *= amp;
    }

    Ok(())
}

/// Amplifies an arbitrary-length `f32` sample slice in place, splitting into
/// 4-sample (16-byte) NEON-sized blocks plus a scalar remainder.
pub fn amplify_float_samples(samples: &mut [f32], amp: f32) {
    if amp == 1.0 {
        return;
    }

    let aligned_len = samples.len() & !3;
    let (neon_body, tail) = samples.split_at_mut(aligned_len);
    let _ = amplify_float_arm_neon_in_place(neon_body, amp);

    for sample in tail {
        *sample *= amp;
    }
}

fn scale_f32_sample_bytes(sample_bytes: &mut [u8], amp: f32) {
    let mut arr = [0u8; 4];
    arr.copy_from_slice(sample_bytes);
    let scaled = f32::from_ne_bytes(arr) * amp;
    sample_bytes.copy_from_slice(&scaled.to_ne_bytes());
}

/// Amplifies native-endian `VLC_CODEC_FL32` audio samples in `block` by `amp`.
///
/// Mirrors `AmplifyFloat(audio_volume_t *, block_t *, float)` in `modules/isa/arm/neon/volume.c`.
pub fn amplify_float(_volume: &mut AudioVolume, block: &mut VlcFrame, amp: f32) -> VlcResult<()> {
    if block.data.len() % 4 != 0 {
        return Err(VlcError::InvalidArg(format!(
            "FL32 frame byte length ({}) must be a multiple of 4",
            block.data.len()
        )));
    }

    if amp == 1.0 {
        return Ok(());
    }

    let aligned_bytes = block.data.len() & !15;
    let (neon_bytes, tail_bytes) = block.data.split_at_mut(aligned_bytes);

    // Main 16-byte (4 x f32) loop corresponding to `amplify_float_arm_neon`.
    for vec_chunk in neon_bytes.chunks_exact_mut(16) {
        for sample_bytes in vec_chunk.chunks_exact_mut(4) {
            scale_f32_sample_bytes(sample_bytes, amp);
        }
    }

    // Trailing 4-byte unaligned footer samples.
    for sample_bytes in tail_bytes.chunks_exact_mut(4) {
        scale_f32_sample_bytes(sample_bytes, amp);
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn encode_f32_frame(samples: &[f32]) -> VlcFrame {
        let mut data = Vec::with_capacity(samples.len() * 4);
        for &s in samples {
            data.extend_from_slice(&s.to_ne_bytes());
        }
        let mut frame = VlcFrame::new(data);
        frame.nb_samples = samples.len() as u32;
        frame
    }

    fn decode_f32_frame(frame: &VlcFrame) -> Vec<f32> {
        frame
            .data
            .chunks_exact(4)
            .map(|c| f32::from_ne_bytes([c[0], c[1], c[2], c[3]]))
            .collect()
    }

    #[test]
    fn probe_checks_neon_and_fl32_format() {
        let mut vol_no_neon = AudioVolume::new(VLC_CODEC_FL32);
        assert!(probe_with_neon(&mut vol_no_neon, false).is_err());
        assert!(vol_no_neon.amplify.is_none());

        let mut vol_wrong_fmt = AudioVolume::new(VlcFourcc::from_bytes(*b"s16l"));
        assert!(probe_with_neon(&mut vol_wrong_fmt, true).is_err());
        assert!(vol_wrong_fmt.amplify.is_none());

        let mut vol_ok = AudioVolume::new(VLC_CODEC_FL32);
        assert_eq!(probe_with_neon(&mut vol_ok, true), Ok(()));
        assert!(vol_ok.amplify.is_some());
    }

    #[test]
    fn amplify_float_unity_gain_is_noop() {
        let mut vol = AudioVolume::new(VLC_CODEC_FL32);
        probe_with_neon(&mut vol, true).unwrap();

        let neg_zero = -0.0_f32;
        let mut frame = encode_f32_frame(&[neg_zero, 0.25, -0.75, 1.5, 0.125]);
        let raw_before = frame.data.clone();

        vol.amplify_frame(&mut frame, 1.0).unwrap();
        assert_eq!(frame.data, raw_before);
    }

    #[test]
    fn amplify_float_scales_aligned_and_tail_samples() {
        let mut vol = AudioVolume::new(VLC_CODEC_FL32);
        probe_with_neon(&mut vol, true).unwrap();

        // 7 samples = 28 bytes (one 16-byte NEON block + three 4-byte tail samples).
        let input = [1.0_f32, -2.0, 0.5, 4.0, -0.25, 3.0, 0.0];
        let mut frame = encode_f32_frame(&input);
        vol.amplify_frame(&mut frame, 0.5).unwrap();

        let output = decode_f32_frame(&frame);
        assert_eq!(output, vec![0.5, -1.0, 0.25, 2.0, -0.125, 1.5, 0.0]);

        // Empty frame is valid and unchanged.
        let mut empty = VlcFrame::new(Vec::new());
        assert_eq!(vol.amplify_frame(&mut empty, 2.0), Ok(()));

        // Non-4-byte-aligned byte length is rejected.
        let mut bad = VlcFrame::new(vec![0u8; 6]);
        assert!(matches!(
            vol.amplify_frame(&mut bad, 2.0),
            Err(VlcError::InvalidArg(_))
        ));
    }

    #[test]
    fn amplify_float_arm_neon_and_samples_helper() {
        let src = [1.0_f32, 2.0, -3.0, 4.0, 0.5, -0.5, 1.5, -2.5];
        let mut dst = [0.0_f32; 8];
        amplify_float_arm_neon(&mut dst, &src, -2.0).unwrap();
        assert_eq!(dst, [-2.0, -4.0, 6.0, -8.0, -1.0, 1.0, -3.0, 5.0]);

        let mut odd = [1.0_f32, 2.0, 3.0];
        assert!(matches!(
            amplify_float_arm_neon_in_place(&mut odd, 2.0),
            Err(VlcError::InvalidArg(_))
        ));

        amplify_float_samples(&mut odd, 2.0);
        assert_eq!(odd, [2.0, 4.0, 6.0]);
    }
}
