//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/comb.cpp`
//! (and its paired inline declaration in `modules/audio_filter/spatializer/comb.hpp`).
//!
//! Provenance: Upstream `videolan/vlc` spatializer module
//! (`modules/audio_filter/spatializer/comb.cpp`), originally written by Jezar at
//! Dreampoint (June 2000, public domain) and distributed in VLC under
//! LGPL-2.1-or-later / GPL-2.0-or-later.

#[allow(unused_imports)]
use crate::prelude::*;

/// Flushes subnormal (denormal) `f32` values to `0.0` to prevent FPU slowdowns
/// in feedback delay loops (equivalent to `undenormalise` in `denormals.h`).
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() { 0.0 } else { f }
}

/// Lowpass-feedback comb filter used by the VLC spatializer audio filter.
///
/// Mirrors `class comb` from `modules/audio_filter/spatializer/comb.cpp` and
/// `comb.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct Comb {
    feedback: f32,
    filterstore: f32,
    damp1: f32,
    damp2: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl Comb {
    /// Creates a new zero-initialized comb filter with a delay line of `size` samples.
    pub fn new(size: usize) -> Self {
        Self::from_buffer(vec![0.0_f32; size])
    }

    /// Creates a comb filter backed by an existing sample buffer, matching
    /// `comb::comb(float *buf, int size)`.
    pub fn from_buffer(buffer: Vec<f32>) -> Self {
        Self {
            feedback: 0.0,
            filterstore: 0.0,
            damp1: 0.0,
            damp2: 0.0,
            buffer,
            bufidx: 0,
        }
    }

    /// Zeroes every sample in the delay buffer (`comb::mute`).
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the damping coefficient (`comb::setdamp`).
    pub fn set_damp(&mut self, val: f32) {
        self.damp1 = val;
        self.damp2 = 1.0 - val;
    }

    /// Sets the feedback gain (`comb::setfeedback`).
    pub fn set_feedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Processes a single input sample through the comb delay line (`comb::process`).
    ///
    /// Returns `0.0` safely if the delay buffer is empty.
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

    /// Returns the delay buffer length in samples.
    pub fn len(&self) -> usize {
        self.buffer.len()
    }

    /// Returns `true` if the delay buffer has zero length.
    pub fn is_empty(&self) -> bool {
        self.buffer.is_empty()
    }

    /// Returns the current feedback gain.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the current damping coefficient (`damp1`).
    pub fn damp(&self) -> f32 {
        self.damp1
    }

    /// Returns the complementary damping factor (`damp2 = 1.0 - damp1`).
    pub fn damp2(&self) -> f32 {
        self.damp2
    }

    /// Returns the current delay-line read/write index.
    pub fn buf_index(&self) -> usize {
        self.bufidx
    }

    /// Returns a read-only view of the delay buffer.
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initialization_and_setters() {
        let mut comb = Comb::new(4);
        assert_eq!(comb.len(), 4);
        assert_eq!(comb.feedback(), 0.0);
        assert_eq!(comb.damp(), 0.0);
        assert_eq!(comb.damp2(), 0.0);
        assert_eq!(comb.buf_index(), 0);

        comb.set_damp(0.25);
        assert!((comb.damp() - 0.25).abs() < 1e-6);
        assert!((comb.damp2() - 0.75).abs() < 1e-6);

        comb.set_feedback(0.5);
        assert!((comb.feedback() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn delay_feedback_and_wraparound() {
        let mut comb = Comb::new(3);
        comb.set_damp(0.2); // damp2 = 0.8
        comb.set_feedback(0.5);

        // First 3 samples read initial zeroes while writing input=1.0 at index 0.
        assert_eq!(comb.process(1.0), 0.0);
        assert_eq!(comb.process(0.0), 0.0);
        assert_eq!(comb.process(0.0), 0.0);
        assert_eq!(comb.buf_index(), 0);

        // Fourth sample outputs delayed impulse (1.0) and feeds back 1.0 * 0.8 * 0.5 = 0.4.
        let out1 = comb.process(0.0);
        assert!((out1 - 1.0).abs() < 1e-6);
        assert_eq!(comb.process(0.0), 0.0);
        assert_eq!(comb.process(0.0), 0.0);

        let out2 = comb.process(0.0);
        assert!((out2 - 0.4).abs() < 1e-6);
    }

    #[test]
    fn mute_clears_buffer_and_empty_buffer_is_safe() {
        let mut comb = Comb::from_buffer(vec![0.5, -0.25, 0.75]);
        comb.mute();
        assert_eq!(comb.buffer(), &[0.0, 0.0, 0.0]);

        let mut empty = Comb::new(0);
        assert!(empty.is_empty());
        assert_eq!(empty.process(1.0), 0.0);
    }

    #[test]
    fn undenormalise_flushes_subnormals() {
        let subnormal = f32::MIN_POSITIVE * 0.5;
        assert!(subnormal.is_subnormal());
        assert_eq!(undenormalise(subnormal), 0.0);
        assert_eq!(undenormalise(-subnormal), 0.0);
        assert_eq!(undenormalise(0.0), 0.0);
        assert_eq!(undenormalise(0.5), 0.5);
    }
}
