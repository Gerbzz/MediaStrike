//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/comb.hpp`.
//!
//! Upstream provenance:
//! - Original VLC path: `modules/audio_filter/spatializer/comb.hpp`
//! - Original author: Jezar at Dreampoint, June 2000 (public domain)
//! - Distributed in VLC under LGPL-2.1-or-later / GPL-2.0-or-later.
//!
//! Comb filter used by the VLC spatializer audio filter to delay and mix
//! audio samples with configurable damping and feedback.

use crate::prelude::*;

/// Flushes IEEE-754 subnormal (`f32`) values to `0.0` to avoid FPU denormal
/// performance penalties.
///
/// Mirrors VLC's `undenormalise(float)` declared in `denormals.h`.
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() { 0.0 } else { f }
}

/// Combination filter (`class comb` in `comb.hpp`).
///
/// Takes audio samples into a circular delay buffer, applies output damping
/// and feedback, and emits delayed samples for one ear.
#[derive(Debug, Clone, PartialEq)]
pub struct Comb {
    feedback: f32,
    filterstore: f32,
    damp1: f32,
    damp2: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

/// Upstream C++ class name alias (`comb`).
pub type comb = Comb;

impl Default for Comb {
    fn default() -> Self {
        Self::new(0)
    }
}

impl Comb {
    /// Creates a new zero-initialized comb filter with a delay buffer of `size` samples.
    pub fn new(size: usize) -> Self {
        Self::from_buffer(vec![0.0; size])
    }

    /// Creates a comb filter backed by `buffer` (mirrors `comb(float *buf, int size)`).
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

    /// Processes one input sample through the comb filter and returns the delayed output.
    ///
    /// Returns `0.0` if the underlying delay buffer is empty.
    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        if self.buffer.is_empty() {
            return 0.0;
        }

        // Matches VLC's comb::process formula in modules/audio_filter/spatializer/comb.hpp.
        let output = undenormalise(self.buffer[self.bufidx]);
        self.filterstore = undenormalise(output * self.damp2);
        self.buffer[self.bufidx] = input + self.filterstore * self.feedback;

        self.bufidx += 1;
        if self.bufidx >= self.buffer.len() {
            self.bufidx = 0;
        }

        output
    }

    /// Zeros every sample in the delay buffer (`comb::mute()`).
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the damping factor `val` (`damp1 = val`, `damp2 = 1.0 - val`).
    #[inline]
    pub fn setdamp(&mut self, val: f32) {
        self.damp1 = val;
        self.damp2 = 1.0 - val;
    }

    /// Sets the feedback gain (`comb::setfeedback(float val)`).
    #[inline]
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Returns the configured feedback gain.
    #[inline]
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the primary damping coefficient (`damp1`).
    #[inline]
    pub fn damp(&self) -> f32 {
        self.damp1
    }

    /// Returns the complementary damping coefficient (`damp2 = 1.0 - damp1`).
    #[inline]
    pub fn damp2(&self) -> f32 {
        self.damp2
    }

    /// Returns the most recently stored filter value (`filterstore`).
    #[inline]
    pub fn filterstore(&self) -> f32 {
        self.filterstore
    }

    /// Returns the length of the delay buffer (`bufsize`).
    #[inline]
    pub fn bufsize(&self) -> usize {
        self.buffer.len()
    }

    /// Returns the current circular buffer read/write index (`bufidx`).
    #[inline]
    pub fn bufidx(&self) -> usize {
        self.bufidx
    }

    /// Returns an immutable slice view of the delay buffer.
    #[inline]
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }

    /// Returns a mutable slice view of the delay buffer.
    #[inline]
    pub fn buffer_mut(&mut self) -> &mut [f32] {
        &mut self.buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructor_and_parameter_setters() {
        let mut c = Comb::new(4);
        assert_eq!(c.bufsize(), 4);
        assert_eq!(c.bufidx(), 0);
        assert_eq!(c.feedback(), 0.0);
        assert_eq!(c.damp(), 0.0);
        assert_eq!(c.damp2(), 0.0);
        assert_eq!(c.filterstore(), 0.0);

        c.setdamp(0.25);
        assert_eq!(c.damp(), 0.25);
        assert_eq!(c.damp2(), 0.75);

        c.setfeedback(0.5);
        assert_eq!(c.feedback(), 0.5);
    }

    #[test]
    fn process_delay_line_and_feedback_wrap() {
        let mut c = Comb::new(3);
        c.setdamp(0.25); // damp2 = 0.75
        c.setfeedback(0.5);

        // Initial buffer is zeroed: first 3 outputs are 0.0 while buffer[0] stores 1.0.
        assert_eq!(c.process(1.0), 0.0);
        assert_eq!(c.bufidx(), 1);
        assert_eq!(c.process(0.0), 0.0);
        assert_eq!(c.bufidx(), 2);
        assert_eq!(c.process(0.0), 0.0);
        assert_eq!(c.bufidx(), 0);

        // After one full delay cycle, output is 1.0, filterstore is 0.75,
        // and feedback writes 0.75 * 0.5 = 0.375 back into buffer[0].
        assert_eq!(c.process(0.0), 1.0);
        assert_eq!(c.filterstore(), 0.75);
        assert_eq!(c.buffer()[0], 0.375);

        assert_eq!(c.process(0.0), 0.0);
        assert_eq!(c.process(0.0), 0.0);
        assert_eq!(c.process(0.0), 0.375);
    }

    #[test]
    fn mute_clears_buffer_and_empty_buffer_is_safe() {
        let mut c = Comb::from_buffer(vec![1.0, -2.0, 3.0]);
        assert_eq!(c.bufsize(), 3);
        c.mute();
        assert_eq!(c.buffer(), &[0.0, 0.0, 0.0]);

        let mut empty = Comb::default();
        assert_eq!(empty.bufsize(), 0);
        assert_eq!(empty.process(0.5), 0.0);
        empty.mute();
    }

    #[test]
    fn undenormalise_flushes_subnormals_only() {
        let subnormal_pos = f32::MIN_POSITIVE / 2.0;
        let subnormal_neg = -f32::MIN_POSITIVE / 2.0;
        assert!(subnormal_pos.is_subnormal());
        assert!(subnormal_neg.is_subnormal());

        assert_eq!(undenormalise(subnormal_pos), 0.0);
        assert_eq!(undenormalise(subnormal_neg), 0.0);
        assert_eq!(undenormalise(0.0), 0.0);
        assert_eq!(undenormalise(1.0), 1.0);
        assert_eq!(undenormalise(-0.5), -0.5);

        let mut c = Comb::from_buffer(vec![subnormal_pos]);
        c.setdamp(0.25);
        c.setfeedback(0.5);
        assert_eq!(c.process(0.0), 0.0);
        assert_eq!(c.filterstore(), 0.0);
        assert_eq!(c.buffer()[0], 0.0);
    }
}
