//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/denormals.c`.
//!
//! Upstream provenance:
//! - Source: `videolan/vlc` (`modules/audio_filter/spatializer/denormals.c`)
//! - Original author note: Written by Jezar at Dreampoint, June 2000, based on the
//!   `IS_DENORMAL` macro by Jon Watte (upstream public domain; distributed within
//!   VLC under LGPL-2.1-or-later / GPL-2.0-or-later).

/// Replaces subnormal (denormalized) `f32` values with `0.0`, returning all other
/// values (zeros, normal floats, infinities, and NaN) unchanged.
///
/// Mirrors C99 `fpclassify(f) == FP_SUBNORMAL` in upstream `undenormalise`.
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() {
        0.0
    } else {
        f
    }
}

#[cfg(test)]
mod tests {
    use super::undenormalise;

    #[test]
    fn kills_positive_and_negative_subnormals() {
        let pos_sub = f32::MIN_POSITIVE * 0.5;
        let neg_sub = -pos_sub;
        let min_pos_sub = f32::from_bits(1);
        let min_neg_sub = f32::from_bits(0x8000_0001);

        assert!(pos_sub.is_subnormal());
        assert!(neg_sub.is_subnormal());
        assert!(min_pos_sub.is_subnormal());
        assert!(min_neg_sub.is_subnormal());

        assert_eq!(undenormalise(pos_sub).to_bits(), 0.0_f32.to_bits());
        assert_eq!(undenormalise(neg_sub).to_bits(), 0.0_f32.to_bits());
        assert_eq!(undenormalise(min_pos_sub).to_bits(), 0.0_f32.to_bits());
        assert_eq!(undenormalise(min_neg_sub).to_bits(), 0.0_f32.to_bits());
    }

    #[test]
    fn preserves_normal_and_zero_values() {
        assert_eq!(undenormalise(0.0_f32).to_bits(), 0.0_f32.to_bits());
        assert_eq!(undenormalise(-0.0_f32).to_bits(), (-0.0_f32).to_bits());
        assert_eq!(undenormalise(f32::MIN_POSITIVE), f32::MIN_POSITIVE);
        assert_eq!(undenormalise(-f32::MIN_POSITIVE), -f32::MIN_POSITIVE);
        assert_eq!(undenormalise(1.0_f32), 1.0_f32);
        assert_eq!(undenormalise(-42.5_f32), -42.5_f32);
    }

    #[test]
    fn preserves_infinities_and_nan() {
        assert_eq!(undenormalise(f32::INFINITY), f32::INFINITY);
        assert_eq!(undenormalise(f32::NEG_INFINITY), f32::NEG_INFINITY);
        assert!(undenormalise(f32::NAN).is_nan());
    }
}
