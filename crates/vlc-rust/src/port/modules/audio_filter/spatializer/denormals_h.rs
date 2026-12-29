//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/denormals.h`.
//!
//! Upstream provenance:
//! - Original upstream path: `modules/audio_filter/spatializer/denormals.h`
//! - Original author: Jezar at Dreampoint (June 2000), based on `IS_DENORMAL` by Jon Watte
//!   (public domain upstream source within VLC, which is distributed under
//!   LGPL-2.1-or-later / GPL-2.0-or-later).
//!
//! Flushes IEEE-754 subnormal (denormal) `f32` samples to `0.0` to avoid FPU
//! performance penalties in spatializer DSP loops.

use std::num::FpCategory;

/// Flushes subnormal (denormal) single-precision floating-point values to `0.0`.
///
/// Mirrors VLC's `undenormalise(float f)` declared in
/// `modules/audio_filter/spatializer/denormals.h`:
/// returns `0.0` when `f` is [`FpCategory::Subnormal`], and returns `f` unchanged
/// for normal values, signed zeroes, infinities, and `NaN`.
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.classify() == FpCategory::Subnormal {
        0.0
    } else {
        f
    }
}

#[cfg(test)]
mod tests {
    use super::undenormalise;

    #[test]
    fn subnormals_are_flushed_to_positive_zero() {
        let pos_tiny = f32::from_bits(1);
        let neg_tiny = f32::from_bits(0x8000_0001);
        let pos_max_subnormal = f32::from_bits(0x007f_ffff);
        let neg_max_subnormal = f32::from_bits(0x807f_ffff);
        let half_min_pos = f32::MIN_POSITIVE * 0.5;

        for val in [
            pos_tiny,
            neg_tiny,
            pos_max_subnormal,
            neg_max_subnormal,
            half_min_pos,
            -half_min_pos,
        ] {
            assert!(val.is_subnormal());
            let out = undenormalise(val);
            assert_eq!(out.to_bits(), 0.0_f32.to_bits());
        }
    }

    #[test]
    fn normal_values_are_preserved() {
        for val in [
            f32::MIN_POSITIVE,
            -f32::MIN_POSITIVE,
            1.0,
            -1.0,
            0.25,
            -42.75,
            f32::MAX,
            f32::MIN,
        ] {
            assert!(val.is_normal());
            assert_eq!(undenormalise(val).to_bits(), val.to_bits());
        }
    }

    #[test]
    fn zeros_infinities_and_nan_are_preserved() {
        assert_eq!(undenormalise(0.0).to_bits(), 0.0_f32.to_bits());
        assert_eq!(undenormalise(-0.0).to_bits(), (-0.0_f32).to_bits());
        assert_eq!(undenormalise(f32::INFINITY), f32::INFINITY);
        assert_eq!(undenormalise(f32::NEG_INFINITY), f32::NEG_INFINITY);
        assert!(undenormalise(f32::NAN).is_nan());
    }
}
