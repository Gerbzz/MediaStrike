//! Pure-Rust port of `videolan/vlc` `modules/audio_filter/spatializer/allpass.cpp`
//! (with inline `process` specification from `allpass.hpp` and `undenormalise`
//! from `denormals.c`).
//!
//! Original allpass filter implementation written by Jezar at Dreampoint (June 2000,
//! public domain) and redistributed in `videolan/vlc` under LGPL-2.1-or-later /
//! GPL-2.0-or-later.
//!
//! License: LGPL-2.1-or-later OR GPL-2.0-or-later (matching upstream `videolan/vlc`).

use crate::prelude::{VlcError, VlcResult};

/// Default feedback coefficient initialized by `allpass::allpass` in `allpass.cpp`.
pub const DEFAULT_FEEDBACK: f32 = 0.5;

/// Flushes IEEE-754 subnormal floats to `0.0`, matching upstream `undenormalise(float)`.
#[inline]
pub fn undenormalise(value: f32) -> f32 {
    if value.is_subnormal() {
        0.0
    } else {
        value
    }
}

/// Schroeder/Freeverb allpass delay-line filter (`class allpass`).
#[derive(Debug, Clone, PartialEq)]
pub struct Allpass {
    feedback: f32,
    buffer: Vec<f32>,
    bufidx: usize,
}

impl Allpass {
    /// Creates a new zero-initialized allpass filter with `size` delay samples
    /// and `DEFAULT_FEEDBACK` (`0.5`).
    pub fn new(size: usize) -> Self {
        Self::from_buffer(vec![0.0; size])
    }

    /// Creates a new zero-initialized allpass filter, rejecting a zero-length buffer.
    pub fn try_new(size: usize) -> VlcResult<Self> {
        if size == 0 {
            return Err(VlcError::InvalidArg(
                "allpass buffer size must be greater than zero".to_string(),
            ));
        }
        Ok(Self::new(size))
    }

    /// Wraps an existing sample buffer as an allpass delay line, matching
    /// `allpass::allpass(float *buf, int size)`.
    pub fn from_buffer(buffer: Vec<f32>) -> Self {
        Self {
            feedback: DEFAULT_FEEDBACK,
            buffer,
            bufidx: 0,
        }
    }

    /// Wraps an existing sample buffer, rejecting an empty buffer.
    pub fn try_from_buffer(buffer: Vec<f32>) -> VlcResult<Self> {
        if buffer.is_empty() {
            return Err(VlcError::InvalidArg(
                "allpass buffer must not be empty".to_string(),
            ));
        }
        Ok(Self::from_buffer(buffer))
    }

    /// Zeros every sample in the delay buffer (`allpass::mute`).
    pub fn mute(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Updates the filter feedback coefficient (`allpass::setfeedback`).
    pub fn set_feedback(&mut self, val: f32) {
        self.feedback = val;
    }

    /// Returns the current feedback coefficient.
    pub fn feedback(&self) -> f32 {
        self.feedback
    }

    /// Returns the delay buffer length in samples.
    pub fn buf_size(&self) -> usize {
        self.buffer.len()
    }

    /// Returns the current circular buffer read/write index.
    pub fn buf_idx(&self) -> usize {
        self.bufidx
    }

    /// Returns an immutable view of the internal delay buffer.
    pub fn buffer(&self) -> &[f32] {
        &self.buffer
    }

    /// Processes one input sample through the allpass filter (`allpass::process`).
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constructors_and_defaults() {
        assert_eq!(DEFAULT_FEEDBACK, 0.5);
        assert!(matches!(Allpass::try_new(0), Err(VlcError::InvalidArg(_))));
        assert!(matches!(
            Allpass::try_from_buffer(Vec::new()),
            Err(VlcError::InvalidArg(_))
        ));

        let ap = Allpass::try_new(4).expect("non-zero size must succeed");
        assert_eq!(ap.feedback(), 0.5);
        assert_eq!(ap.buf_size(), 4);
        assert_eq!(ap.buf_idx(), 0);
        assert_eq!(ap.buffer(), &[0.0, 0.0, 0.0, 0.0]);
    }

    #[test]
    fn process_impulse_response_and_wraparound() {
        let mut ap = Allpass::new(3);
        let inputs = [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
        let expected = [-1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.5];

        let outputs: Vec<f32> = inputs.iter().map(|&x| ap.process(x)).collect();
        for (got, want) in outputs.iter().zip(expected.iter()) {
            assert!((got - want).abs() < 1e-6, "got {got}, expected {want}");
        }
        assert_eq!(ap.buf_idx(), 1);
    }

    #[test]
    fn set_feedback_and_mute_zeroes_buffer() {
        let mut ap = Allpass::new(2);
        ap.set_feedback(0.25);
        assert_eq!(ap.feedback(), 0.25);

        let _ = ap.process(2.0);
        let _ = ap.process(4.0);
        assert_eq!(ap.buffer(), &[2.0, 4.0]);

        ap.mute();
        assert_eq!(ap.buffer(), &[0.0, 0.0]);
        assert_eq!(ap.feedback(), 0.25);
    }

    #[test]
    fn denormal_flushing_zeros_subnormals() {
        let subnormal = f32::MIN_POSITIVE * 0.5;
        assert!(subnormal.is_subnormal());
        assert_eq!(undenormalise(subnormal), 0.0);
        assert_eq!(undenormalise(0.25), 0.25);

        let mut ap = Allpass::from_buffer(vec![subnormal, 0.5]);
        let out = ap.process(0.0);
        assert_eq!(out, 0.0);
        assert_eq!(ap.buffer()[0], 0.0);
        assert_eq!(ap.process(0.0), 0.5);
    }
}
