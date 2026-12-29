//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/revmodel.cpp`.
//!
//! Upstream provenance:
//! - Original Freeverb reverb model written by Jezar at Dreampoint, June 2000 (public domain).
//! - VLC spatializer adaptation (Google Summer of Code 2007) by Biodun Osunkunle
//!   `<biodun@videolan.org>`, mentored by Jean-Baptiste Kempf `<jb@videolan.org>`.
//! - Ported for MediaStrike under VLC's upstream LGPL-2.1-or-later / GPL-2.0-or-later terms.
//!
//! This module is 100% self-contained safe Rust, bundling the Freeverb tuning constants,
//! denormal-flushing helper, comb filter, allpass filter, and `RevModel` state machine.

use crate::prelude::*;

/// Number of parallel comb filters per stereo channel (`numcombs`).
pub const NUMCOMBS: usize = 8;
/// Number of series allpass filters per stereo channel (`numallpasses`).
pub const NUMALLPASSES: usize = 4;

/// Gain applied when frozen (`muted`).
pub const MUTED: f32 = 0.0;
/// Input gain applied when active (`fixedgain`).
pub const FIXEDGAIN: f32 = 0.005;
/// Wet scale factor (`scalewet`).
pub const SCALEWET: f32 = 3.0;
/// Dry scale factor (`scaledry`).
pub const SCALEDRY: f32 = 2.0;
/// Damping scale factor (`scaledamp`).
pub const SCALEDAMP: f32 = 0.4;
/// Room size scale factor (`scaleroom`).
pub const SCALEROOM: f32 = 0.28;
/// Room size offset (`offsetroom`).
pub const OFFSETROOM: f32 = 0.7;

/// Initial normalized room size (`initialroom`).
pub const INITIALROOM: f32 = 0.5;
/// Initial normalized damping (`initialdamp`).
pub const INITIALDAMP: f32 = 0.5;
/// Initial normalized wet level (`initialwet`).
pub const INITIALWET: f32 = 1.0 / SCALEWET;
/// Initial normalized dry level (`initialdry`).
pub const INITIALDRY: f32 = 0.0;
/// Initial stereo width (`initialwidth`).
pub const INITIALWIDTH: f32 = 1.0;
/// Initial mode (`initialmode`).
pub const INITIALMODE: f32 = 0.0;
/// Mode threshold at or above which freeze mode engages (`freezemode`).
pub const FREEZEMODE: f32 = 0.5;
/// Stereo delay line offset in samples (`stereospread`).
pub const STEREOSPREAD: usize = 23;

/// Left-channel comb filter delay line lengths in samples (at 44.1 kHz).
pub const COMB_TUNINGS_L: [usize; NUMCOMBS] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// Right-channel comb filter delay line lengths in samples (at 44.1 kHz).
pub const COMB_TUNINGS_R: [usize; NUMCOMBS] = [
    1116 + STEREOSPREAD,
    1188 + STEREOSPREAD,
    1277 + STEREOSPREAD,
    1356 + STEREOSPREAD,
    1422 + STEREOSPREAD,
    1491 + STEREOSPREAD,
    1557 + STEREOSPREAD,
    1617 + STEREOSPREAD,
];

/// Left-channel allpass filter delay line lengths in samples (at 44.1 kHz).
pub const ALLPASS_TUNINGS_L: [usize; NUMALLPASSES] = [556, 441, 341, 225];
/// Right-channel allpass filter delay line lengths in samples (at 44.1 kHz).
pub const ALLPASS_TUNINGS_R: [usize; NUMALLPASSES] = [
    556 + STEREOSPREAD,
    441 + STEREOSPREAD,
    341 + STEREOSPREAD,
    225 + STEREOSPREAD,
];

/// Flushes subnormal (denormalized) floating-point values to `0.0`.
///
/// Mirrors `undenormalise()` from `modules/audio_filter/spatializer/denormals.c`.
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() { 0.0 } else { f }
}

/// Feedback comb filter with low-pass damping (`comb` in `comb.hpp` / `comb.cpp`).
#[derive(Debug, Clone)]
pub struct Comb {
    feedback: f32,
    filterstore: f32,
    damp1: f32,
    damp2: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl Comb {
    /// Creates a new zero-initialized comb filter with delay line length `size`.
    pub fn new(size: usize) -> Self {
        Self {
            feedback: 0.0,
            filterstore: 0.0,
            damp1: 0.0,
            damp2: 0.0,
            buffer: vec![0.0; size],
            bufidx: 0,
        }
    }

    /// Processes a single audio sample through the comb filter.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        if self.buffer.is_empty() {
            return 0.0;
        }
        let output = undenormalise(self.buffer[self.bufidx]);
        self.filterstore = undenormalise(output * self.damp2);
        self.buffer[self.bufidx] = input + self.filterstore * self.feedback;

        self.bufidx += 1;
        if self.bufidx >= self.buffer.len() {
            self.bufidx = 0;
        }

        output
    }

    /// Zeroes the comb filter delay buffer.
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the damping coefficient (`damp1 = val`, `damp2 = 1.0 - val`).
    pub fn setdamp(&mut self, val: f32) {
        self.damp1 = val;
        self.damp2 = 1.0 - val;
    }

    /// Sets the feedback coefficient.
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }
}

/// Schroeder allpass filter (`allpass` in `allpass.hpp` / `allpass.cpp`).
#[derive(Debug, Clone)]
pub struct Allpass {
    feedback: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl Allpass {
    /// Creates a new zero-initialized allpass filter with default feedback `0.5`.
    pub fn new(size: usize) -> Self {
        Self {
            feedback: 0.5,
            buffer: vec![0.0; size],
            bufidx: 0,
        }
    }

    /// Processes a single audio sample through the allpass filter.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        if self.buffer.is_empty() {
            return 0.0;
        }
        let bufout = undenormalise(self.buffer[self.bufidx]);
        let output = -input + bufout;
        self.buffer[self.bufidx] = input + (bufout * self.feedback);

        self.bufidx += 1;
        if self.bufidx >= self.buffer.len() {
            self.bufidx = 0;
        }

        output
    }

    /// Zeroes the allpass filter delay buffer.
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the allpass feedback coefficient.
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }
}

/// Freeverb stereo reverb model (`revmodel` in `revmodel.hpp` / `revmodel.cpp`).
#[derive(Debug, Clone)]
pub struct RevModel {
    gain: f32,
    roomsize: f32,
    roomsize1: f32,
    damp: f32,
    damp1: f32,
    wet: f32,
    wet1: f32,
    wet2: f32,
    dry: f32,
    width: f32,
    mode: f32,
    comb_l: [Comb; NUMCOMBS],
    comb_r: [Comb; NUMCOMBS],
    allpass_l: [Allpass; NUMALLPASSES],
    allpass_r: [Allpass; NUMALLPASSES],
}

/// C++-style alias matching upstream `class revmodel`.
pub type revmodel = RevModel;

impl Default for RevModel {
    fn default() -> Self {
        Self::new()
    }
}

impl RevModel {
    /// Constructs a new `RevModel` with VLC's default tuning parameters and muted buffers.
    pub fn new() -> Self {
        let mut model = Self {
            gain: 0.0,
            roomsize: INITIALROOM * SCALEROOM + OFFSETROOM,
            roomsize1: 0.0,
            damp: INITIALDAMP * SCALEDAMP,
            damp1: 0.0,
            wet: INITIALWET * SCALEWET,
            wet1: 0.0,
            wet2: 0.0,
            dry: INITIALDRY * SCALEDRY,
            width: INITIALWIDTH,
            mode: INITIALMODE,
            comb_l: std::array::from_fn(|i| Comb::new(COMB_TUNINGS_L[i])),
            comb_r: std::array::from_fn(|i| Comb::new(COMB_TUNINGS_R[i])),
            allpass_l: std::array::from_fn(|i| Allpass::new(ALLPASS_TUNINGS_L[i])),
            allpass_r: std::array::from_fn(|i| Allpass::new(ALLPASS_TUNINGS_R[i])),
        };
        model.update();
        model.mute();
        model
    }

    /// Clears all comb and allpass delay buffers unless freeze mode is active (`mode >= FREEZEMODE`).
    pub fn mute(&mut self) {
        if self.mode >= FREEZEMODE {
            return;
        }
        for i in 0..NUMCOMBS {
            self.comb_l[i].mute();
            self.comb_r[i].mute();
        }
        for i in 0..NUMALLPASSES {
            self.allpass_l[i].mute();
            self.allpass_r[i].mute();
        }
    }

    /// Core stereo sample step shared by replace and mix paths.
    #[inline]
    fn process_sample(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let input = (in_l + in_r) * self.gain;
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        // Accumulate comb filters in parallel
        for i in 0..NUMCOMBS {
            out_l += self.comb_l[i].process(input);
            out_r += self.comb_r[i].process(input);
        }

        // Feed through allpasses in series
        for i in 0..NUMALLPASSES {
            out_l = self.allpass_l[i].process(out_l);
            out_r = self.allpass_r[i].process(out_r);
        }

        (
            out_l * self.wet1 + out_r * self.wet2 + in_r * self.dry,
            out_r * self.wet1 + out_l * self.wet2 + in_r * self.dry,
        )
    }

    /// Processes a single frame from `input_l` into `output_l`, replacing existing output samples.
    ///
    /// Mirrors `revmodel::processreplace(float *inputL, float *outputL, long numsamples, int skip)`,
    /// where VLC processes one interleaved frame per call (`skip` = channel count).
    pub fn processreplace(
        &mut self,
        input_l: &[f32],
        output_l: &mut [f32],
        _numsamples: i64,
        skip: i32,
    ) {
        if input_l.is_empty() || output_l.is_empty() {
            return;
        }
        let input_r = if skip > 1 && input_l.len() > 1 {
            input_l[1]
        } else {
            input_l[0]
        };
        let (res_l, res_r) = self.process_sample(input_l[0], input_r);
        output_l[0] = res_l;
        if skip > 1 && output_l.len() > 1 {
            output_l[1] = res_r;
        }
    }

    /// Processes a single frame from `input_l` into `output_l`, accumulating onto existing output.
    ///
    /// Mirrors `revmodel::processmix(float *inputL, float *outputL, long numsamples, int skip)`.
    pub fn processmix(
        &mut self,
        input_l: &[f32],
        output_l: &mut [f32],
        _numsamples: i64,
        skip: i32,
    ) {
        if input_l.is_empty() || output_l.is_empty() {
            return;
        }
        let input_r = if skip > 1 && input_l.len() > 1 {
            input_l[1]
        } else {
            input_l[0]
        };
        let (res_l, res_r) = self.process_sample(input_l[0], input_r);
        output_l[0] += res_l;
        if skip > 1 && output_l.len() > 1 {
            output_l[1] += res_r;
        }
    }

    /// In-place equivalent of [`Self::processreplace`] when input and output share the same buffer.
    pub fn processreplace_inplace(&mut self, buf: &mut [f32], _numsamples: i64, skip: i32) {
        if buf.is_empty() {
            return;
        }
        let input_r = if skip > 1 && buf.len() > 1 {
            buf[1]
        } else {
            buf[0]
        };
        let (res_l, res_r) = self.process_sample(buf[0], input_r);
        buf[0] = res_l;
        if skip > 1 && buf.len() > 1 {
            buf[1] = res_r;
        }
    }

    /// In-place equivalent of [`Self::processmix`] when input and output share the same buffer.
    pub fn processmix_inplace(&mut self, buf: &mut [f32], _numsamples: i64, skip: i32) {
        if buf.is_empty() {
            return;
        }
        let input_r = if skip > 1 && buf.len() > 1 {
            buf[1]
        } else {
            buf[0]
        };
        let (res_l, res_r) = self.process_sample(buf[0], input_r);
        buf[0] += res_l;
        if skip > 1 && buf.len() > 1 {
            buf[1] += res_r;
        }
    }

    /// Recalculates internal derived coefficients after parameter changes (`revmodel::update`).
    fn update(&mut self) {
        self.wet1 = self.wet * (self.width / 2.0 + 0.5);
        self.wet2 = self.wet * ((1.0 - self.width) / 2.0);

        if self.mode >= FREEZEMODE {
            self.roomsize1 = 1.0;
            self.damp1 = 0.0;
            self.gain = MUTED;
        } else {
            self.roomsize1 = self.roomsize;
            self.damp1 = self.damp;
            self.gain = FIXEDGAIN;
        }

        for i in 0..NUMCOMBS {
            self.comb_l[i].setfeedback(self.roomsize1);
            self.comb_r[i].setfeedback(self.roomsize1);
        }

        for i in 0..NUMCOMBS {
            self.comb_l[i].setdamp(self.damp1);
            self.comb_r[i].setdamp(self.damp1);
        }
    }

    /// Sets the normalized room size (`0.0..=1.0` nominal) and updates internal filter state.
    pub fn setroomsize(&mut self, value: f32) {
        self.roomsize = (value * SCALEROOM) + OFFSETROOM;
        self.update();
    }

    /// Sets the normalized damping factor (`0.0..=1.0` nominal) and updates internal filter state.
    pub fn setdamp(&mut self, value: f32) {
        self.damp = value * SCALEDAMP;
        self.update();
    }

    /// Sets the normalized wet gain (`0.0..=1.0` nominal) and updates internal filter state.
    pub fn setwet(&mut self, value: f32) {
        self.wet = value * SCALEWET;
        self.update();
    }

    /// Sets the normalized dry gain (`0.0..=1.0` nominal).
    pub fn setdry(&mut self, value: f32) {
        self.dry = value * SCALEDRY;
    }

    /// Sets the stereo width (`0.0` mono to `1.0` full stereo) and updates internal filter state.
    pub fn setwidth(&mut self, value: f32) {
        self.width = value;
        self.update();
    }

    /// Sets the reverb mode (freeze mode engages when `value >= FREEZEMODE`).
    pub fn setmode(&mut self, value: f32) {
        self.mode = value;
        self.update();
    }

    /// Returns the active input gain (`MUTED` in freeze mode, `FIXEDGAIN` otherwise).
    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Returns the scaled internal room size.
    pub fn roomsize(&self) -> f32 {
        self.roomsize
    }

    /// Returns the effective comb feedback (`1.0` in freeze mode, `roomsize` otherwise).
    pub fn roomsize1(&self) -> f32 {
        self.roomsize1
    }

    /// Returns the scaled internal damping value.
    pub fn damp(&self) -> f32 {
        self.damp
    }

    /// Returns the effective comb damping (`0.0` in freeze mode, `damp` otherwise).
    pub fn damp1(&self) -> f32 {
        self.damp1
    }

    /// Returns the scaled wet gain.
    pub fn wet(&self) -> f32 {
        self.wet
    }

    /// Returns the primary stereo wet coefficient.
    pub fn wet1(&self) -> f32 {
        self.wet1
    }

    /// Returns the cross-channel stereo wet coefficient.
    pub fn wet2(&self) -> f32 {
        self.wet2
    }

    /// Returns the scaled dry gain.
    pub fn dry(&self) -> f32 {
        self.dry
    }

    /// Returns the stereo width.
    pub fn width(&self) -> f32 {
        self.width
    }

    /// Returns the mode value.
    pub fn mode(&self) -> f32 {
        self.mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initial_state_matches_upstream_tuning() {
        let rev = RevModel::new();
        assert!((rev.roomsize() - (0.5 * 0.28 + 0.7)).abs() < 1e-6);
        assert!((rev.damp() - (0.5 * 0.4)).abs() < 1e-6);
        assert!((rev.wet() - 1.0).abs() < 1e-6);
        assert!((rev.dry() - 0.0).abs() < 1e-6);
        assert!((rev.width() - 1.0).abs() < 1e-6);
        assert!((rev.mode() - 0.0).abs() < 1e-6);
        assert!((rev.gain() - FIXEDGAIN).abs() < 1e-6);
        assert!((rev.wet1() - 1.0).abs() < 1e-6);
        assert!((rev.wet2() - 0.0).abs() < 1e-6);
    }

    #[test]
    fn setters_and_freeze_mode_transitions() {
        let mut rev = RevModel::new();
        rev.setroomsize(0.8);
        rev.setdamp(0.25);
        rev.setwet(0.5);
        rev.setdry(0.4);
        rev.setwidth(0.0);

        assert!((rev.roomsize() - (0.8 * SCALEROOM + OFFSETROOM)).abs() < 1e-6);
        assert!((rev.damp() - (0.25 * SCALEDAMP)).abs() < 1e-6);
        assert!((rev.wet() - (0.5 * SCALEWET)).abs() < 1e-6);
        assert!((rev.dry() - (0.4 * SCALEDRY)).abs() < 1e-6);
        // At width == 0.0, wet1 == wet * 0.5 and wet2 == wet * 0.5
        assert!((rev.wet1() - 0.75).abs() < 1e-6);
        assert!((rev.wet2() - 0.75).abs() < 1e-6);

        // Engage freeze mode: gain becomes MUTED, roomsize1 = 1.0, damp1 = 0.0
        rev.setmode(FREEZEMODE);
        assert!((rev.gain() - MUTED).abs() < 1e-6);
        assert!((rev.roomsize1() - 1.0).abs() < 1e-6);
        assert!((rev.damp1() - 0.0).abs() < 1e-6);

        // Feeding an impulse in freeze mode produces dry-only signal, and mute() is a no-op
        let input = [1.0_f32, 0.5];
        let mut out = [0.0_f32; 2];
        rev.processreplace(&input, &mut out, 1, 2);
        assert!((out[0] - 0.5 * rev.dry()).abs() < 1e-6);
        rev.mute();
        assert!((rev.gain() - MUTED).abs() < 1e-6);
    }

    #[test]
    fn impulse_response_replace_mix_and_mute() {
        let mut rev = RevModel::new();
        let impulse = [1.0_f32, 1.0];
        let silence = [0.0_f32, 0.0];
        let mut out = [0.0_f32; 2];

        // Sample 0: delay lines are empty and dry == 0, so output is silent.
        rev.processreplace(&impulse, &mut out, 1, 2);
        assert_eq!(out, [0.0, 0.0]);

        // Advance until just before shortest comb delay (1116 samples).
        for _ in 1..COMB_TUNINGS_L[0] {
            rev.processreplace(&silence, &mut out, 1, 2);
        }
        assert_eq!(out, [0.0, 0.0]);

        // At sample 1116, left comb 0 emits the damped impulse through 4 series allpasses.
        rev.processreplace(&silence, &mut out, 1, 2);
        assert!(out[0].abs() > 0.0);
        assert_eq!(out[1], 0.0);

        // Advance to sample 1188 (left comb 1), then verify processmix_inplace accumulates.
        for _ in (COMB_TUNINGS_L[0] + 1)..COMB_TUNINGS_L[1] {
            rev.processreplace(&silence, &mut out, 1, 2);
        }
        let mut mix_buf = [0.25_f32, -0.25];
        rev.processmix_inplace(&mut mix_buf, 1, 2);
        assert!((mix_buf[0] - 0.25).abs() > 1e-4);

        // Muting clears all delay lines back to silence.
        rev.mute();
        for _ in 0..2000 {
            rev.processreplace(&silence, &mut out, 1, 2);
            assert_eq!(out, [0.0, 0.0]);
        }
    }

    #[test]
    fn undenormalise_flushes_subnormals_only() {
        let subnormal = f32::MIN_POSITIVE * 0.5;
        assert!(subnormal.is_subnormal());
        assert_eq!(undenormalise(subnormal), 0.0);
        assert_eq!(undenormalise(-subnormal), 0.0);
        assert_eq!(undenormalise(0.0), 0.0);
        assert_eq!(undenormalise(0.25), 0.25);
        assert_eq!(undenormalise(-1.5), -1.5);
    }
}
