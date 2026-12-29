//! Pure-Rust port of `videolan/vlc` `src/misc/rand.c` (and `include/vlc_rand.h`):
//! non-predictable random bytes generator and thread-safe 48-bit POSIX PRNGs.
//!
//! Upstream provenance:
//! - File: `src/misc/rand.c` (~107 LOC)
//! - Copyright © 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later),
//!   compatible with GPL-2.0-or-later as distributed in `videolan/vlc`.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// POSIX 48-bit LCG multiplier (`a = 0x5DEECE66D`).
pub const RAND48_MULT: u64 = 0x5DEE_CE66D;

/// POSIX 48-bit LCG addend (`c = 0xB`).
pub const RAND48_ADD: u64 = 0xB;

/// POSIX 48-bit LCG modulus mask (`2^48 - 1`).
pub const RAND48_MASK: u64 = (1u64 << 48) - 1;

/// Reciprocal of `2^48` for exact IEEE-754 `f64` scaling in `erand48`.
const RAND48_SCALE: f64 = 1.0 / ((1u64 << 48) as f64);

/// Monotonic counter mixed into `vlc_rand_bytes` entropy extraction.
static ENTROPY_SEQ: AtomicU64 = AtomicU64::new(1);

/// Internal 48-bit PRNG state matching `rand48` in `src/misc/rand.c`.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Rand48State {
    pub init: bool,
    pub subi: [u16; 3],
}

impl Default for Rand48State {
    fn default() -> Self {
        Self::new()
    }
}

impl Rand48State {
    /// Creates an uninitialized state matching `{ false, { 0, 0, 0 } }` in C.
    pub const fn uninit() -> Self {
        Self {
            init: false,
            subi: [0, 0, 0],
        }
    }

    /// Creates and immediately seeds a new `Rand48State`.
    pub fn new() -> Self {
        let mut state = Self::uninit();
        state.init_rand48();
        state
    }

    /// Creates an initialized `Rand48State` from an explicit 3x16-bit seed (`xsubi`).
    pub const fn from_seed(subi: [u16; 3]) -> Self {
        Self { init: true, subi }
    }

    /// Lazily initializes `subi` with unpredictable bytes via [`vlc_rand_bytes`].
    pub fn init_rand48(&mut self) {
        if !self.init {
            let mut seed_bytes = [0u8; 6];
            vlc_rand_bytes(&mut seed_bytes);
            self.subi = [
                u16::from_le_bytes([seed_bytes[0], seed_bytes[1]]),
                u16::from_le_bytes([seed_bytes[2], seed_bytes[3]]),
                u16::from_le_bytes([seed_bytes[4], seed_bytes[5]]),
            ];
            self.init = true;
        }
    }

    /// Advances this state and returns a uniform `f64` in `[0.0, 1.0)`.
    pub fn drand48(&mut self) -> f64 {
        self.init_rand48();
        erand48(&mut self.subi)
    }

    /// Advances this state and returns a uniform non-negative integer in `[0, 2^31 - 1]`.
    pub fn lrand48(&mut self) -> i64 {
        self.init_rand48();
        nrand48(&mut self.subi)
    }

    /// Advances this state and returns a uniform signed integer in `[-2^31, 2^31 - 1]`.
    pub fn mrand48(&mut self) -> i64 {
        self.init_rand48();
        jrand48(&mut self.subi)
    }
}

/// Global mutex-protected PRNG state (`static struct { bool init; unsigned short subi[3]; vlc_mutex_t lock; } rand48`).
static RAND48: Mutex<Rand48State> = Mutex::new(Rand48State::uninit());

/// Fills `buf` with non-predictable random bytes (`vlc_rand_bytes` from `include/vlc_rand.h`).
///
/// Uses `std::collections::hash_map::RandomState` (seeded by the platform CSPRNG in `std`)
/// mixed with high-resolution wall/monotonic clocks, thread identity, and an atomic counter.
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    let tid = std::thread::current().id();
    let instant_now = Instant::now();
    let unix_nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);

    for chunk in buf.chunks_mut(8) {
        let seq = ENTROPY_SEQ.fetch_add(1, Ordering::Relaxed);
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_u64(seq);
        hasher.write_u128(unix_nanos);
        instant_now.hash(&mut hasher);
        tid.hash(&mut hasher);
        let word = hasher.finish().to_le_bytes();
        chunk.copy_from_slice(&word[..chunk.len()]);
    }
}

/// Advances a 48-bit POSIX `xsubi` state by one LCG step and returns the new 48-bit value.
#[inline]
fn rand48_step(xsubi: &mut [u16; 3]) -> u64 {
    let x = (xsubi[0] as u64) | ((xsubi[1] as u64) << 16) | ((xsubi[2] as u64) << 32);
    let next = x.wrapping_mul(RAND48_MULT).wrapping_add(RAND48_ADD) & RAND48_MASK;
    xsubi[0] = (next & 0xFFFF) as u16;
    xsubi[1] = ((next >> 16) & 0xFFFF) as u16;
    xsubi[2] = ((next >> 32) & 0xFFFF) as u16;
    next
}

/// Re-entrant POSIX `erand48(unsigned short xsubi[3])`: uniform `f64` in `[0.0, 1.0)`.
pub fn erand48(xsubi: &mut [u16; 3]) -> f64 {
    (rand48_step(xsubi) as f64) * RAND48_SCALE
}

/// Re-entrant POSIX `nrand48(unsigned short xsubi[3])`: uniform `i64` in `[0, 2^31 - 1]`.
pub fn nrand48(xsubi: &mut [u16; 3]) -> i64 {
    ((rand48_step(xsubi) >> 17) & 0x7FFF_FFFF) as i64
}

/// Re-entrant POSIX `jrand48(unsigned short xsubi[3])`: uniform `i64` in `[-2^31, 2^31 - 1]`.
pub fn jrand48(xsubi: &mut [u16; 3]) -> i64 {
    ((rand48_step(xsubi) >> 16) as i32) as i64
}

/// PRNG uniformly distributed between `0.0` and `1.0` with 48-bits precision (`vlc_drand48`).
///
/// Contrary to POSIX `drand48()`, this function is thread-safe. Series generated by this
/// function are not reproducible; use [`erand48`] if you need reproducible series.
pub fn vlc_drand48() -> f64 {
    let mut guard = RAND48.lock().unwrap_or_else(|e| e.into_inner());
    guard.drand48()
}

/// PRNG uniformly distributed over `[0, 2^31 - 1]` (`vlc_lrand48`, wrapping POSIX `nrand48`).
///
/// Contrary to POSIX `lrand48()`, this function is thread-safe. Series generated by this
/// function are not reproducible; use [`nrand48`] if you need reproducible series.
pub fn vlc_lrand48() -> i64 {
    let mut guard = RAND48.lock().unwrap_or_else(|e| e.into_inner());
    guard.lrand48()
}

/// PRNG uniformly distributed over `[-2^31, 2^31 - 1]` (`vlc_mrand48`, wrapping POSIX `jrand48`).
///
/// Contrary to POSIX `mrand48()`, this function is thread-safe. Series generated by this
/// function are not reproducible; use [`jrand48`] if you need reproducible series.
pub fn vlc_mrand48() -> i64 {
    let mut guard = RAND48.lock().unwrap_or_else(|e| e.into_inner());
    guard.mrand48()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rand48_reentrant_matches_posix_lcg_vectors() {
        let mut s = [0u16, 0u16, 0u16];
        let v1 = erand48(&mut s);
        assert_eq!(s, [0x000B, 0x0000, 0x0000]);
        assert!((v1 - (11.0 * RAND48_SCALE)).abs() < 1e-18);

        let n2 = nrand48(&mut s);
        assert_eq!(n2, 2_116_118);

        let mut s_neg = [0u16, 0u16, 0x8000u16];
        let j1 = jrand48(&mut s_neg);
        assert_eq!(s_neg, [0x000B, 0x0000, 0x8000]);
        assert_eq!(j1, i32::MIN as i64);
    }

    #[test]
    fn vlc_rand48_outputs_stay_within_expected_bounds() {
        let mut prev_d: Option<f64> = None;
        let mut saw_change = false;

        for _ in 0..16 {
            let d = vlc_drand48();
            let l = vlc_lrand48();
            let m = vlc_mrand48();

            assert!((0.0..1.0).contains(&d), "vlc_drand48 out of range: {d}");
            assert!((0..=i32::MAX as i64).contains(&l), "vlc_lrand48 out of range: {l}");
            assert!(
                (i32::MIN as i64..=i32::MAX as i64).contains(&m),
                "vlc_mrand48 out of range: {m}"
            );

            if let Some(p) = prev_d {
                if (p - d).abs() > 0.0 {
                    saw_change = true;
                }
            }
            prev_d = Some(d);
        }

        assert!(saw_change);
    }

    #[test]
    fn vlc_rand_bytes_handles_various_lengths_and_produces_entropy() {
        let mut empty = [];
        vlc_rand_bytes(&mut empty);

        let mut a = [0u8; 17];
        let mut b = [0u8; 17];
        vlc_rand_bytes(&mut a);
        vlc_rand_bytes(&mut b);

        assert!(a.iter().any(|&byte| byte != 0));
        assert_ne!(a, b);
    }

    #[test]
    fn vlc_rand48_is_thread_safe() {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                std::thread::spawn(|| {
                    for _ in 0..8 {
                        let d = vlc_drand48();
                        let l = vlc_lrand48();
                        let m = vlc_mrand48();
                        assert!((0.0..1.0).contains(&d));
                        assert!((0..=i32::MAX as i64).contains(&l));
                        assert!((i32::MIN as i64..=i32::MAX as i64).contains(&m));
                    }
                })
            })
            .collect();

        for h in handles {
            h.join().expect("worker thread panicked");
        }
    }
}
