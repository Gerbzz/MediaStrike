//! Freeverb reverb model tuning constants for the VLC spatializer audio filter.
//!
//! Ported from upstream `videolan/vlc`: `modules/audio_filter/spatializer/tuning.h`
//!
//! Upstream provenance:
//! - Original Freeverb tuning values written by Jezar at Dreampoint, June 2000
//!   (<http://www.dreampoint.co.uk>), placed in the public domain.
//! - Distributed in `videolan/vlc` under LGPL-2.1-or-later / GPL-2.0-or-later.

/// Number of parallel comb filters per stereo channel.
pub const NUM_COMBS: usize = 8;

/// Number of series allpass filters per stereo channel.
pub const NUM_ALLPASSES: usize = 4;

/// Gain value representing silence / muted output.
pub const MUTED: f32 = 0.0;

/// Fixed input attenuation gain applied before the reverb tank.
pub const FIXED_GAIN: f32 = 0.005;

/// Scaling factor applied to the wet output level parameter.
pub const SCALE_WET: f32 = 3.0;

/// Scaling factor applied to the dry output level parameter.
pub const SCALE_DRY: f32 = 2.0;

/// Scaling factor applied to the comb filter damping parameter.
pub const SCALE_DAMP: f32 = 0.4;

/// Scaling factor applied to the room size feedback parameter.
pub const SCALE_ROOM: f32 = 0.28;

/// Offset added to the scaled room size feedback parameter.
pub const OFFSET_ROOM: f32 = 0.7;

/// Default normalized room size parameter.
pub const INITIAL_ROOM: f32 = 0.5;

/// Default normalized damping parameter.
pub const INITIAL_DAMP: f32 = 0.5;

/// Default wet level (`1.0 / SCALE_WET`).
pub const INITIAL_WET: f32 = 1.0 / SCALE_WET;

/// Default dry level.
pub const INITIAL_DRY: f32 = 0.0;

/// Default stereo width parameter.
pub const INITIAL_WIDTH: f32 = 1.0;

/// Default reverb mode parameter.
pub const INITIAL_MODE: f32 = 0.0;

/// Mode threshold above which freeze mode is active.
pub const FREEZE_MODE: f32 = 0.5;

/// Sample offset added to right-channel delay lines for stereo decorrelation.
pub const STEREO_SPREAD: usize = 23;

// The delay lengths below assume a 44.1 kHz sample rate (and are generally
// acceptable at 48 kHz, though higher rates such as 96 kHz require scaling).
// The values were determined empirically via listening tests.

/// Left-channel comb filter 1 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L1: usize = 1116;
/// Right-channel comb filter 1 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R1: usize = 1116 + STEREO_SPREAD;
/// Left-channel comb filter 2 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L2: usize = 1188;
/// Right-channel comb filter 2 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R2: usize = 1188 + STEREO_SPREAD;
/// Left-channel comb filter 3 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L3: usize = 1277;
/// Right-channel comb filter 3 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R3: usize = 1277 + STEREO_SPREAD;
/// Left-channel comb filter 4 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L4: usize = 1356;
/// Right-channel comb filter 4 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R4: usize = 1356 + STEREO_SPREAD;
/// Left-channel comb filter 5 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L5: usize = 1422;
/// Right-channel comb filter 5 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R5: usize = 1422 + STEREO_SPREAD;
/// Left-channel comb filter 6 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L6: usize = 1491;
/// Right-channel comb filter 6 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R6: usize = 1491 + STEREO_SPREAD;
/// Left-channel comb filter 7 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L7: usize = 1557;
/// Right-channel comb filter 7 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R7: usize = 1557 + STEREO_SPREAD;
/// Left-channel comb filter 8 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_L8: usize = 1617;
/// Right-channel comb filter 8 delay length in samples (at 44.1 kHz).
pub const COMB_TUNING_R8: usize = 1617 + STEREO_SPREAD;

/// Left-channel allpass filter 1 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_L1: usize = 556;
/// Right-channel allpass filter 1 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_R1: usize = 556 + STEREO_SPREAD;
/// Left-channel allpass filter 2 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_L2: usize = 441;
/// Right-channel allpass filter 2 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_R2: usize = 441 + STEREO_SPREAD;
/// Left-channel allpass filter 3 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_L3: usize = 341;
/// Right-channel allpass filter 3 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_R3: usize = 341 + STEREO_SPREAD;
/// Left-channel allpass filter 4 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_L4: usize = 225;
/// Right-channel allpass filter 4 delay length in samples (at 44.1 kHz).
pub const ALLPASS_TUNING_R4: usize = 225 + STEREO_SPREAD;

/// All left-channel comb filter delay lengths in samples.
pub const COMB_TUNINGS_L: [usize; NUM_COMBS] = [
    COMB_TUNING_L1,
    COMB_TUNING_L2,
    COMB_TUNING_L3,
    COMB_TUNING_L4,
    COMB_TUNING_L5,
    COMB_TUNING_L6,
    COMB_TUNING_L7,
    COMB_TUNING_L8,
];

/// All right-channel comb filter delay lengths in samples.
pub const COMB_TUNINGS_R: [usize; NUM_COMBS] = [
    COMB_TUNING_R1,
    COMB_TUNING_R2,
    COMB_TUNING_R3,
    COMB_TUNING_R4,
    COMB_TUNING_R5,
    COMB_TUNING_R6,
    COMB_TUNING_R7,
    COMB_TUNING_R8,
];

/// All left-channel allpass filter delay lengths in samples.
pub const ALLPASS_TUNINGS_L: [usize; NUM_ALLPASSES] = [
    ALLPASS_TUNING_L1,
    ALLPASS_TUNING_L2,
    ALLPASS_TUNING_L3,
    ALLPASS_TUNING_L4,
];

/// All right-channel allpass filter delay lengths in samples.
pub const ALLPASS_TUNINGS_R: [usize; NUM_ALLPASSES] = [
    ALLPASS_TUNING_R1,
    ALLPASS_TUNING_R2,
    ALLPASS_TUNING_R3,
    ALLPASS_TUNING_R4,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_tuning_constants_match_upstream() {
        assert_eq!(NUM_COMBS, 8);
        assert_eq!(NUM_ALLPASSES, 4);
        assert_eq!(STEREO_SPREAD, 23);
        assert_eq!(MUTED, 0.0);
        assert!((FIXED_GAIN - 0.005).abs() < f32::EPSILON);
        assert_eq!(SCALE_WET, 3.0);
        assert_eq!(SCALE_DRY, 2.0);
        assert!((SCALE_DAMP - 0.4).abs() < f32::EPSILON);
        assert!((SCALE_ROOM - 0.28).abs() < f32::EPSILON);
        assert!((OFFSET_ROOM - 0.7).abs() < f32::EPSILON);
        assert!((INITIAL_ROOM - 0.5).abs() < f32::EPSILON);
        assert!((INITIAL_DAMP - 0.5).abs() < f32::EPSILON);
        assert!((INITIAL_WET - (1.0 / 3.0)).abs() < 1e-6);
        assert_eq!(INITIAL_DRY, 0.0);
        assert_eq!(INITIAL_WIDTH, 1.0);
        assert_eq!(INITIAL_MODE, 0.0);
        assert!((FREEZE_MODE - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn comb_delay_lengths_and_stereo_spread() {
        let expected_left = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
        assert_eq!(COMB_TUNINGS_L, expected_left);
        for i in 0..NUM_COMBS {
            assert_eq!(COMB_TUNINGS_R[i], COMB_TUNINGS_L[i] + STEREO_SPREAD);
        }
        assert!(COMB_TUNINGS_L.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn allpass_delay_lengths_and_stereo_spread() {
        let expected_left = [556, 441, 341, 225];
        assert_eq!(ALLPASS_TUNINGS_L, expected_left);
        for i in 0..NUM_ALLPASSES {
            assert_eq!(ALLPASS_TUNINGS_R[i], ALLPASS_TUNINGS_L[i] + STEREO_SPREAD);
        }
        assert!(ALLPASS_TUNINGS_L.windows(2).all(|w| w[0] > w[1]));
    }
}
