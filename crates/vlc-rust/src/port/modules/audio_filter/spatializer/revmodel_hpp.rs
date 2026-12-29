//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/revmodel.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/audio_filter/spatializer/revmodel.hpp`
//! - Authors: Biodun Osunkunle <biodun@videolan.org> (Google Summer of Code 2007)
//! - Mentor: Jean-Baptiste Kempf <jb@videolan.org>
//! - Original Freeverb algorithm by Jezar at Dreampoint (June 2000)
//! - License: LGPL-2.1-or-later / GPL-2.0-or-later

#[allow(unused_imports)]
use crate::prelude::*;

/// Number of parallel comb filters per channel.
pub const NUM_COMBS: usize = 8;
/// Number of series allpass filters per channel.
pub const NUM_ALLPASSES: usize = 4;

pub const MUTED: f32 = 0.0;
pub const FIXED_GAIN: f32 = 0.005;
pub const SCALE_WET: f32 = 3.0;
pub const SCALE_DRY: f32 = 2.0;
pub const SCALE_DAMP: f32 = 0.4;
pub const SCALE_ROOM: f32 = 0.28;
pub const OFFSET_ROOM: f32 = 0.7;
pub const INITIAL_ROOM: f32 = 0.5;
pub const INITIAL_DAMP: f32 = 0.5;
pub const INITIAL_WET: f32 = 1.0 / SCALE_WET;
pub const INITIAL_DRY: f32 = 0.0;
pub const INITIAL_WIDTH: f32 = 1.0;
pub const INITIAL_MODE: f32 = 0.0;
pub const FREEZE_MODE: f32 = 0.5;
pub const STEREO_SPREAD: usize = 23;

/// Left-channel comb filter delay lengths (in samples, tuned for 44.1 kHz).
pub const COMB_TUNING_L: [usize; NUM_COMBS] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// Right-channel comb filter delay lengths (`COMB_TUNING_L[i] + STEREO_SPREAD`).
pub const COMB_TUNING_R: [usize; NUM_COMBS] = [
    1116 + STEREO_SPREAD,
    1188 + STEREO_SPREAD,
    1277 + STEREO_SPREAD,
    1356 + STEREO_SPREAD,
    1422 + STEREO_SPREAD,
    1491 + STEREO_SPREAD,
    1557 + STEREO_SPREAD,
    1617 + STEREO_SPREAD,
];

/// Left-channel allpass filter delay lengths (in samples, tuned for 44.1 kHz).
pub const ALLPASS_TUNING_L: [usize; NUM_ALLPASSES] = [556, 441, 341, 225];
/// Right-channel allpass filter delay lengths (`ALLPASS_TUNING_L[i] + STEREO_SPREAD`).
pub const ALLPASS_TUNING_R: [usize; NUM_ALLPASSES] = [
    556 + STEREO_SPREAD,
    441 + STEREO_SPREAD,
    341 + STEREO_SPREAD,
    225 + STEREO_SPREAD,
];

/// Clamps subnormal floats to zero (`denormals.c`: `undenormalise`).
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() { 0.0 } else { f }
}

/// Low-pass damped feedback comb filter (`comb.hpp` / `comb.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Comb {
    feedback: f32,
    filterstore: f32,
    damp1: f32,
    damp2: f32,
    buffer: Box<[f32]>,
    bufidx: usize,
}

impl Comb {
    /// Creates a new comb filter backed by a zero-initialized delay buffer of `size` samples.
    pub fn new(size: usize) -> Self {
        Self {
            feedback: 0.0,
            filterstore: 0.0,
            damp1: 0.0,
            damp2: 0.0,
            buffer: vec![0.0; size].into_boxed_slice(),
            bufidx: 0,
        }
    }

    /// Processes one input sample through the comb filter.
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

    /// Clears the delay line buffer to silence.
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the low-pass damping coefficient (`damp1 = val`, `damp2 = 1.0 - val`).
    pub fn setdamp(&mut self, val: f32) {
        self.damp1 = val;
        self.damp2 = 1.0 - val;
    }

    /// Sets the comb feedback gain.
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Returns a slice of the internal delay buffer (for diagnostics/testing).
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }
}

/// Schroeder allpass diffusion filter (`allpass.hpp` / `allpass.cpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct Allpass {
    feedback: f32,
    buffer: Box<[f32]>,
    bufidx: usize,
}

impl Allpass {
    /// Creates a new allpass filter with default feedback `0.5` and a delay buffer of `size`.
    pub fn new(size: usize) -> Self {
        Self {
            feedback: 0.5,
            buffer: vec![0.0; size].into_boxed_slice(),
            bufidx: 0,
        }
    }

    /// Processes one input sample through the allpass filter.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        if self.buffer.is_empty() {
            return -input;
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

    /// Clears the delay line buffer to silence.
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the allpass feedback gain.
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Returns a slice of the internal delay buffer (for diagnostics/testing).
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }
}

/// Freeverb stereo reverb model (`class revmodel` in `revmodel.hpp`).
#[derive(Debug, Clone, PartialEq)]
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
    comb_l: [Comb; NUM_COMBS],
    comb_r: [Comb; NUM_COMBS],
    allpass_l: [Allpass; NUM_ALLPASSES],
    allpass_r: [Allpass; NUM_ALLPASSES],
}

/// C++-compatible type alias for `RevModel`.
#[allow(non_camel_case_types)]
pub type revmodel = RevModel;

impl Default for RevModel {
    fn default() -> Self {
        Self::new()
    }
}

impl RevModel {
    /// Constructs a new `RevModel` with Freeverb initial tuning and muted delay lines.
    pub fn new() -> Self {
        let mut model = Self {
            gain: FIXED_GAIN,
            roomsize: INITIAL_ROOM * SCALE_ROOM + OFFSET_ROOM,
            roomsize1: 0.0,
            damp: INITIAL_DAMP * SCALE_DAMP,
            damp1: 0.0,
            wet: INITIAL_WET * SCALE_WET,
            wet1: 0.0,
            wet2: 0.0,
            dry: INITIAL_DRY * SCALE_DRY,
            width: INITIAL_WIDTH,
            mode: INITIAL_MODE,
            comb_l: std::array::from_fn(|i| Comb::new(COMB_TUNING_L[i])),
            comb_r: std::array::from_fn(|i| Comb::new(COMB_TUNING_R[i])),
            allpass_l: std::array::from_fn(|i| Allpass::new(ALLPASS_TUNING_L[i])),
            allpass_r: std::array::from_fn(|i| Allpass::new(ALLPASS_TUNING_R[i])),
        };
        model.update();
        model.mute();
        model
    }

    /// Mutes all comb and allpass delay lines unless freeze mode is active.
    pub fn mute(&mut self) {
        if self.mode >= FREEZE_MODE {
            return;
        }
        for comb in &mut self.comb_l {
            comb.mute();
        }
        for comb in &mut self.comb_r {
            comb.mute();
        }
        for allpass in &mut self.allpass_l {
            allpass.mute();
        }
        for allpass in &mut self.allpass_r {
            allpass.mute();
        }
    }

    /// Processes one interleaved audio frame, replacing `output_l[0..]` (`revmodel::processreplace`).
    ///
    /// Matches upstream `revmodel.cpp`, which processes a single sample frame per call
    /// (ignoring `numsamples`) using channel count `skip`.
    pub fn processreplace(
        &mut self,
        input_l: &[f32],
        output_l: &mut [f32],
        numsamples: i64,
        skip: i32,
    ) {
        let _ = numsamples;
        let Some((in_l, in_r)) = Self::read_frame(input_l, skip) else {
            return;
        };
        let (out_l, out_r) = self.process_frame(in_l, in_r);
        Self::write_replace(output_l, skip, out_l, out_r);
    }

    /// Processes one interleaved audio frame, accumulating into `output_l[0..]` (`revmodel::processmix`).
    pub fn processmix(
        &mut self,
        input_l: &[f32],
        output_l: &mut [f32],
        numsamples: i64,
        skip: i32,
    ) {
        let _ = numsamples;
        let Some((in_l, in_r)) = Self::read_frame(input_l, skip) else {
            return;
        };
        let (out_l, out_r) = self.process_frame(in_l, in_r);
        Self::write_mix(output_l, skip, out_l, out_r);
    }

    /// In-place equivalent of [`Self::processreplace`] when input and output share the same buffer.
    pub fn processreplace_inplace(&mut self, buf: &mut [f32], numsamples: i64, skip: i32) {
        let _ = numsamples;
        let Some((in_l, in_r)) = Self::read_frame(buf, skip) else {
            return;
        };
        let (out_l, out_r) = self.process_frame(in_l, in_r);
        Self::write_replace(buf, skip, out_l, out_r);
    }

    /// In-place equivalent of [`Self::processmix`] when input and output share the same buffer.
    pub fn processmix_inplace(&mut self, buf: &mut [f32], numsamples: i64, skip: i32) {
        let _ = numsamples;
        let Some((in_l, in_r)) = Self::read_frame(buf, skip) else {
            return;
        };
        let (out_l, out_r) = self.process_frame(in_l, in_r);
        Self::write_mix(buf, skip, out_l, out_r);
    }

    /// Sets normalized room size (`0.0..=1.0`, scaled by `SCALE_ROOM` + `OFFSET_ROOM`).
    pub fn setroomsize(&mut self, value: f32) {
        self.roomsize = (value * SCALE_ROOM) + OFFSET_ROOM;
        self.update();
    }

    /// Sets normalized damping (`0.0..=1.0`, scaled by `SCALE_DAMP`).
    pub fn setdamp(&mut self, value: f32) {
        self.damp = value * SCALE_DAMP;
        self.update();
    }

    /// Sets normalized wet level (scaled by `SCALE_WET`).
    pub fn setwet(&mut self, value: f32) {
        self.wet = value * SCALE_WET;
        self.update();
    }

    /// Sets normalized dry level (scaled by `SCALE_DRY`).
    pub fn setdry(&mut self, value: f32) {
        self.dry = value * SCALE_DRY;
    }

    /// Sets stereo width (`0.0..=1.0`).
    pub fn setwidth(&mut self, value: f32) {
        self.width = value;
        self.update();
    }

    /// Sets processing mode (`>= FREEZE_MODE` enables freeze mode).
    pub fn setmode(&mut self, value: f32) {
        self.mode = value;
        self.update();
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    pub fn roomsize(&self) -> f32 {
        self.roomsize
    }

    pub fn roomsize1(&self) -> f32 {
        self.roomsize1
    }

    pub fn damp(&self) -> f32 {
        self.damp
    }

    pub fn damp1(&self) -> f32 {
        self.damp1
    }

    pub fn wet(&self) -> f32 {
        self.wet
    }

    pub fn wet1(&self) -> f32 {
        self.wet1
    }

    pub fn wet2(&self) -> f32 {
        self.wet2
    }

    pub fn dry(&self) -> f32 {
        self.dry
    }

    pub fn width(&self) -> f32 {
        self.width
    }

    pub fn mode(&self) -> f32 {
        self.mode
    }

    fn read_frame(input: &[f32], skip: i32) -> Option<(f32, f32)> {
        if input.is_empty() {
            return None;
        }
        let in_l = input[0];
        let in_r = if skip > 1 && input.len() > 1 {
            input[1]
        } else {
            in_l
        };
        Some((in_l, in_r))
    }

    fn write_replace(output: &mut [f32], skip: i32, out_l: f32, out_r: f32) {
        if output.is_empty() {
            return;
        }
        output[0] = out_l;
        if skip > 1 && output.len() > 1 {
            output[1] = out_r;
        }
    }

    fn write_mix(output: &mut [f32], skip: i32, out_l: f32, out_r: f32) {
        if output.is_empty() {
            return;
        }
        output[0] += out_l;
        if skip > 1 && output.len() > 1 {
            output[1] += out_r;
        }
    }

    fn process_frame(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        let input = (in_l + in_r) * self.gain;
        let mut out_l = 0.0_f32;
        let mut out_r = 0.0_f32;

        // Accumulate comb filters in parallel
        for i in 0..NUM_COMBS {
            out_l += self.comb_l[i].process(input);
            out_r += self.comb_r[i].process(input);
        }

        // Feed through allpasses in series
        for i in 0..NUM_ALLPASSES {
            out_l = self.allpass_l[i].process(out_l);
            out_r = self.allpass_r[i].process(out_r);
        }

        let dry_term = in_r * self.dry;
        (
            out_l * self.wet1 + out_r * self.wet2 + dry_term,
            out_r * self.wet1 + out_l * self.wet2 + dry_term,
        )
    }

    fn update(&mut self) {
        self.wet1 = self.wet * (self.width / 2.0 + 0.5);
        self.wet2 = self.wet * ((1.0 - self.width) / 2.0);

        if self.mode >= FREEZE_MODE {
            self.roomsize1 = 1.0;
            self.damp1 = 0.0;
            self.gain = MUTED;
        } else {
            self.roomsize1 = self.roomsize;
            self.damp1 = self.damp;
            self.gain = FIXED_GAIN;
        }

        for comb in &mut self.comb_l {
            comb.setfeedback(self.roomsize1);
            comb.setdamp(self.damp1);
        }
        for comb in &mut self.comb_r {
            comb.setfeedback(self.roomsize1);
            comb.setdamp(self.damp1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_initialization_and_tunings() {
        let model = RevModel::new();
        assert_eq!(model.gain(), FIXED_GAIN);
        assert!((model.roomsize() - (INITIAL_ROOM * SCALE_ROOM + OFFSET_ROOM)).abs() < 1e-6);
        assert!((model.damp() - (INITIAL_DAMP * SCALE_DAMP)).abs() < 1e-6);
        assert!((model.wet() - 1.0).abs() < 1e-6);
        assert_eq!(model.dry(), 0.0);
        assert_eq!(model.width(), INITIAL_WIDTH);
        assert_eq!(model.mode(), INITIAL_MODE);
        assert!((model.wet1() - 1.0).abs() < 1e-6);
        assert!((model.wet2() - 0.0).abs() < 1e-6);

        for i in 0..NUM_COMBS {
            assert_eq!(COMB_TUNING_R[i], COMB_TUNING_L[i] + STEREO_SPREAD);
        }
        for i in 0..NUM_ALLPASSES {
            assert_eq!(ALLPASS_TUNING_R[i], ALLPASS_TUNING_L[i] + STEREO_SPREAD);
        }
    }

    #[test]
    fn processreplace_and_processmix_behavior() {
        let mut model = RevModel::new();
        model.setdry(0.5);
        model.setwet(0.0);

        let input = [0.25_f32, 0.75_f32];
        let mut out = [10.0_f32, 20.0_f32];
        model.processreplace(&input, &mut out, 1, 2);
        assert!((out[0] - 0.75).abs() < 1e-6);
        assert!((out[1] - 0.75).abs() < 1e-6);

        model.processmix(&input, &mut out, 1, 2);
        assert!((out[0] - 1.5).abs() < 1e-6);
        assert!((out[1] - 1.5).abs() < 1e-6);

        // Verify reverb tail emerges after feeding an impulse past comb/allpass delays.
        let mut tail_model = RevModel::new();
        let mut max_tail = 0.0_f32;
        for idx in 0..2500 {
            let s = if idx == 0 { 1.0_f32 } else { 0.0_f32 };
            let inp = [s, s];
            let mut dst = [0.0_f32, 0.0_f32];
            tail_model.processreplace(&inp, &mut dst, 1, 2);
            max_tail = max_tail.max(dst[0].abs()).max(dst[1].abs());
        }
        assert!(max_tail > 0.0);
    }

    #[test]
    fn freeze_mode_locks_feedback_and_blocks_mute() {
        let mut model = RevModel::new();
        let inp = [1.0_f32, 1.0_f32];
        let mut out = [0.0_f32, 0.0_f32];
        model.processreplace(&inp, &mut out, 1, 2);

        model.setmode(FREEZE_MODE);
        assert_eq!(model.gain(), MUTED);
        assert_eq!(model.roomsize1(), 1.0);
        assert_eq!(model.damp1(), 0.0);

        model.mute();
        assert!(model.comb_l[0].buffer().iter().any(|&x| x != 0.0));

        model.setmode(0.0);
        assert_eq!(model.gain(), FIXED_GAIN);
        model.mute();
        assert!(model.comb_l[0].buffer().iter().all(|&x| x == 0.0));
    }

    #[test]
    fn undenormalise_and_inplace_match() {
        assert_eq!(undenormalise(1.0e-40_f32), 0.0);
        assert_eq!(undenormalise(-1.0e-40_f32), 0.0);
        assert_eq!(undenormalise(0.0), 0.0);
        assert_eq!(undenormalise(0.25), 0.25);

        let mut a = RevModel::new();
        let mut b = RevModel::new();
        let src = [0.4_f32, -0.6_f32];
        let mut out_a = [0.1_f32, 0.2_f32];
        let mut buf_b = [0.4_f32, -0.6_f32];

        a.processreplace(&src, &mut out_a, 1, 2);
        b.processreplace_inplace(&mut buf_b, 1, 2);
        assert_eq!(out_a, buf_b);

        let mix_src = [0.5_f32, -0.25_f32];
        let mut mix_a = mix_src;
        let mut mix_b = mix_src;
        a.processmix(&mix_src, &mut mix_a, 1, 2);
        b.processmix_inplace(&mut mix_b, 1, 2);
        assert_eq!(mix_a, mix_b);
    }
}
