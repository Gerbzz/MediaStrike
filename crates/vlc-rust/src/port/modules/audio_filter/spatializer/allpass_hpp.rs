//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/allpass.hpp`.
//!
//! Preserves upstream `videolan/vlc` LGPL-2.1-or-later / GPL-2.0-or-later provenance
//! (originally based on Jezar at Dreampoint's Freeverb allpass filter declaration, June 2000).

use crate::prelude::*;

/// Default feedback gain initialized by `allpass::allpass`.
pub const DEFAULT_FEEDBACK: f32 = 0.5;

/// Flushes IEEE-754 subnormal `f32` values to zero to prevent denormal performance penalties.
///
/// Mirrors `undenormalise(float)` from `modules/audio_filter/spatializer/denormals.h`.
#[inline]
pub fn undenormalise(f: f32) -> f32 {
    if f.is_subnormal() { 0.0 } else { f }
}

/// First-order Schroeder-style allpass filter used by the VLC spatializer/Freeverb module.
///
/// Mirrors `class allpass` from `modules/audio_filter/spatializer/allpass.hpp`.
#[derive(Debug, Clone, PartialEq)]
pub struct Allpass {
    feedback: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

/// C++-style type alias matching `class allpass`.
pub type allpass = Allpass;

impl Allpass {
    /// Creates a new zero-initialized allpass filter with delay line length `size`
    /// and feedback set to [`DEFAULT_FEEDBACK`] (`0.5`).
    pub fn new(size: usize) -> Self {
        Self {
            feedback: DEFAULT_FEEDBACK,
            buffer: vec![0.0; size],
            bufidx: 0,
        }
    }

    /// Creates a new zero-initialized allpass filter, rejecting a zero-length delay line.
    pub fn try_new(size: usize) -> VlcResult<Self> {
        if size == 0 {
            return Err(VlcError::InvalidArg(
                "allpass delay buffer size must be greater than zero".to_string(),
            ));
        }
        Ok(Self::new(size))
    }

    /// Wraps an existing delay buffer with feedback initialized to [`DEFAULT_FEEDBACK`] (`0.5`),
    /// mirroring `allpass::allpass(float *buf, int size)`.
    pub fn from_buffer(buffer: Vec<f32>) -> Self {
        Self {
            feedback: DEFAULT_FEEDBACK,
            buffer,
            bufidx: 0,
        }
    }

    /// Processes a single audio sample through the allpass delay line.
    ///
    /// Mirrors `inline float allpass::process(float input)`.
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

    /// Processes an entire slice of audio samples in place.
    pub fn process_slice(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            *sample = self.process(*sample);
        }
    }

    /// Zeros all samples in the internal delay buffer, mirroring `allpass::mute()`.
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Sets the feedback coefficient, mirroring `allpass::setfeedback(float val)`.
    #[inline]
    pub fn setfeedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Idiomatic Rust alias for [`Allpass::setfeedback`].
    #[inline]
    pub fn set_feedback(&mut self, val: f32) {
        self.setfeedback(val);
    }

    /// Returns the current feedback coefficient.
    #[inline]
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the delay buffer length in samples.
    #[inline]
    pub fn bufsize(&self) -> usize {
        self.buffer.len()
    }

    /// Returns the current circular buffer read/write index.
    #[inline]
    pub fn bufidx(&self) -> usize {
        self.bufidx
    }

    /// Returns a read-only view of the underlying delay buffer.
    #[inline]
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_feedback_and_try_new() {
        let ap = Allpass::new(4);
        assert_eq!(ap.feedback(), DEFAULT_FEEDBACK);
        assert_eq!(ap.bufsize(), 4);
        assert_eq!(ap.bufidx(), 0);
        assert_eq!(ap.buffer(), &[0.0, 0.0, 0.0, 0.0]);

        assert!(matches!(Allpass::try_new(0), Err(VlcError::InvalidArg(_))));
        assert!(Allpass::try_new(8).is_ok());
    }

    #[test]
    fn process_impulse_and_wraparound() {
        let mut ap = Allpass::new(3);
        let mut samples = [1.0_f32, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        ap.process_slice(&mut samples);

        assert_eq!(samples, [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5]);
        assert_eq!(ap.bufidx(), 1);
        assert_eq!(ap.buffer(), &[0.25, 0.0, 0.0]);
    }

    #[test]
    fn mute_and_setfeedback() {
        let mut ap = Allpass::from_buffer(vec![0.0; 2]);
        ap.setfeedback(0.25);
        assert_eq!(ap.feedback(), 0.25);

        assert_eq!(ap.process(0.8), -0.8);
        assert_eq!(ap.process(0.4), -0.4);
        assert_eq!(ap.process(0.0), 0.8);

        ap.mute();
        assert_eq!(ap.buffer(), &[0.0, 0.0]);
        assert_eq!(ap.process(0.0), 0.0);
    }

    #[test]
    fn undenormalise_kills_subnormals() {
        let subnormal_pos = 1.0e-40_f32;
        let subnormal_neg = -1.0e-40_f32;
        assert!(subnormal_pos.is_subnormal());
        assert!(subnormal_neg.is_subnormal());

        assert_eq!(undenormalise(subnormal_pos), 0.0);
        assert_eq!(undenormalise(subnormal_neg), 0.0);
        assert_eq!(undenormalise(0.0), 0.0);
        assert_eq!(undenormalise(0.25), 0.25);
        assert_eq!(undenormalise(-0.75), -0.75);
    }

    #[test]
    fn empty_buffer_safe_noop() {
        let mut ap = Allpass::new(0);
        assert_eq!(ap.process(0.5), -0.5);
        ap.mute();
        assert_eq!(ap.bufsize(), 0);
    }
}
