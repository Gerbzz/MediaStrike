//! Pure-Rust port of `videolan/vlc` `modules/demux/adaptive/tools/MovingAverage.hpp`.
//!
//! Upstream provenance:
//! - File: `modules/demux/adaptive/tools/MovingAverage.hpp`
//! - Copyright (C) 2015 - 2016 VideoLAN Authors
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   compatible with GPL-2.0-or-later.
//!
//! Implements the adaptive Vertical Horizontal Filter (VHF) / moving average
//! estimator used by the adaptive streaming demuxer to smooth observations
//! over a sliding window with a stability-dependent adaptation factor `alpha`.

use std::collections::VecDeque;

use crate::prelude::{VlcError, VlcResult};

/// Default observation window size matching C++ `MovingAverage(unsigned = 10)`.
pub const DEFAULT_MOVING_AVERAGE_OBS: usize = 10;

/// Scalar numeric types supported by [`MovingAverageSum`] and [`MovingAverage`].
pub trait MovingAverageScalar: Copy + PartialOrd {
    /// Returns the additive identity (`0`).
    fn zero() -> Self;
    /// Returns `true` if `self` equals zero.
    fn is_zero(self) -> bool;
    /// Adds `other` to `self`.
    fn add_val(self, other: Self) -> Self;
    /// Subtracts `other` from `self`.
    fn sub_val(self, other: Self) -> Self;
    /// Converts `self` to `f64` for floating-point smoothing math.
    fn to_f64(self) -> f64;
    /// Converts a smoothed `f64` back to `Self`, matching C++ implicit `(T)` conversion.
    fn from_f64(value: f64) -> Self;
}

macro_rules! impl_moving_average_int {
    ($($t:ty),* $(,)?) => {
        $(
            impl MovingAverageScalar for $t {
                #[inline]
                fn zero() -> Self {
                    0
                }

                #[inline]
                fn is_zero(self) -> bool {
                    self == 0
                }

                #[inline]
                fn add_val(self, other: Self) -> Self {
                    self.saturating_add(other)
                }

                #[inline]
                fn sub_val(self, other: Self) -> Self {
                    self.saturating_sub(other)
                }

                #[inline]
                fn to_f64(self) -> f64 {
                    self as f64
                }

                #[inline]
                fn from_f64(value: f64) -> Self {
                    value as $t
                }
            }
        )*
    };
}

macro_rules! impl_moving_average_float {
    ($($t:ty),* $(,)?) => {
        $(
            impl MovingAverageScalar for $t {
                #[inline]
                fn zero() -> Self {
                    0.0
                }

                #[inline]
                fn is_zero(self) -> bool {
                    self == 0.0
                }

                #[inline]
                fn add_val(self, other: Self) -> Self {
                    self + other
                }

                #[inline]
                fn sub_val(self, other: Self) -> Self {
                    self - other
                }

                #[inline]
                fn to_f64(self) -> f64 {
                    self as f64
                }

                #[inline]
                fn from_f64(value: f64) -> Self {
                    value as $t
                }
            }
        )*
    };
}

impl_moving_average_int!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);
impl_moving_average_float!(f32, f64);

/// Accumulates the sum of absolute consecutive differences over a sequence.
///
/// Mirrors `adaptive::MovingAverageSum<T>`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovingAverageSum<T> {
    /// Accumulated sum of absolute differences.
    pub sum: T,
    prev: T,
}

impl<T: MovingAverageScalar> MovingAverageSum<T> {
    /// Creates a new accumulator seeded with initial previous value `initial`.
    pub fn new(initial: T) -> Self {
        Self {
            sum: T::zero(),
            prev: initial,
        }
    }

    /// Incorporates the next observation `n`, adding `|n - prev|` to `sum`.
    pub fn push(&mut self, n: T) {
        let diff = if n > self.prev {
            n.sub_val(self.prev)
        } else {
            self.prev.sub_val(n)
        };
        self.sum = self.sum.add_val(diff);
        self.prev = n;
    }
}

/// Adaptive Vertical Horizontal Filter (VHF) moving average over a sliding window.
///
/// Mirrors `adaptive::MovingAverage<T>`.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingAverage<T> {
    values: VecDeque<T>,
    previous: T,
    maxobs: usize,
    avg: T,
}

impl<T: MovingAverageScalar> Default for MovingAverage<T> {
    fn default() -> Self {
        Self {
            values: VecDeque::with_capacity(DEFAULT_MOVING_AVERAGE_OBS),
            previous: T::zero(),
            maxobs: DEFAULT_MOVING_AVERAGE_OBS,
            avg: T::zero(),
        }
    }
}

impl<T: MovingAverageScalar> MovingAverage<T> {
    /// Creates a new [`MovingAverage`] with observation window size `nbobs`.
    ///
    /// Returns [`VlcError::InvalidArg`] if `nbobs < 1`, mirroring the upstream
    /// `std::exception` throw.
    pub fn new(nbobs: usize) -> VlcResult<Self> {
        if nbobs < 1 {
            return Err(VlcError::InvalidArg(
                "MovingAverage requires nbobs >= 1".to_string(),
            ));
        }
        Ok(Self {
            values: VecDeque::with_capacity(nbobs),
            previous: T::zero(),
            maxobs: nbobs,
            avg: T::zero(),
        })
    }

    /// Pushes a new observation `v` into the sliding window and returns the
    /// updated moving average.
    pub fn push(&mut self, v: T) -> T {
        if self.values.len() >= self.maxobs {
            if let Some(front) = self.values.pop_front() {
                self.previous = front;
            }
        }
        self.values.push_back(v);

        let first = self.values[0];
        let mut omin = first;
        let mut omax = first;
        let mut diffsums = MovingAverageSum::new(self.previous);
        for &val in &self.values {
            if val < omin {
                omin = val;
            }
            if val > omax {
                omax = val;
            }
            diffsums.push(val);
        }

        // Vertical Horizontal Filter / Moving Average:
        // stability during observation window alters the alpha parameter
        // and then defines how fast we adapt.
        let deltamax = omax.sub_val(omin);
        let alpha = if !diffsums.sum.is_zero() {
            0.33 * (deltamax.to_f64() / diffsums.sum.to_f64())
        } else {
            0.5
        };
        let next_avg = alpha * self.avg.to_f64() + (1.0 - alpha) * v.to_f64();
        self.avg = T::from_f64(next_avg);
        self.avg
    }

    /// Returns the current moving average value.
    pub fn avg(&self) -> T {
        self.avg
    }

    /// Returns the configured maximum observation window size.
    pub fn max_obs(&self) -> usize {
        self.maxobs
    }

    /// Returns the number of observations currently stored in the window.
    pub fn len(&self) -> usize {
        self.values.len()
    }

    /// Returns `true` if no observations have been pushed yet.
    pub fn is_empty(&self) -> bool {
        self.values.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_zero_window_and_supports_default() {
        assert!(matches!(
            MovingAverage::<u64>::new(0),
            Err(VlcError::InvalidArg(_))
        ));

        let ma = MovingAverage::<u64>::default();
        assert_eq!(ma.max_obs(), DEFAULT_MOVING_AVERAGE_OBS);
        assert_eq!(ma.len(), 0);
        assert!(ma.is_empty());
        assert_eq!(ma.avg(), 0);
    }

    #[test]
    fn moving_average_sum_accumulates_abs_diffs() {
        let mut acc = MovingAverageSum::new(10u64);
        acc.push(15);
        acc.push(12);
        acc.push(12);
        acc.push(20);
        assert_eq!(acc.sum, 16);

        let mut signed = MovingAverageSum::new(-5i64);
        signed.push(5);
        signed.push(-2);
        assert_eq!(signed.sum, 17);
    }

    #[test]
    fn push_vhf_adaptation_and_window_eviction_f64() {
        let mut ma = MovingAverage::<f64>::new(3).expect("valid window size");

        let a1 = ma.push(100.0);
        assert!((a1 - 100.0).abs() < 1e-9);

        let a2 = ma.push(200.0);
        assert!((a2 - 183.5).abs() < 1e-9);

        let a3 = ma.push(300.0);
        assert!((a3 - 274.37).abs() < 1e-9);

        // 4th push evicts 100.0 into `previous`, keeping window [200.0, 300.0, 400.0].
        let a4 = ma.push(400.0);
        assert!((a4 - 372.3614).abs() < 1e-9);
        assert_eq!(ma.len(), 3);
        assert!(!ma.is_empty());
    }

    #[test]
    fn push_zero_diffsum_fallback_and_integer_truncation() {
        let mut ma = MovingAverage::<u64>::new(2).expect("valid window size");

        assert_eq!(ma.push(100), 100);
        assert_eq!(ma.push(100), 100);
        // Window is [100, 100] with previous = 100 => diffsums.sum == 0 => alpha = 0.5.
        assert_eq!(ma.push(100), 100);

        // Window is [100, 250] with previous = 100 => deltamax = 150, sum = 150 => alpha = 0.33.
        // avg = 0.33 * 100.0 + 0.67 * 250.0 = 200.5 -> 200 as u64.
        assert_eq!(ma.push(250), 200);
        assert_eq!(ma.avg(), 200);
    }
}
