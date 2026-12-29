//! Pure-Rust port of `videolan/vlc` `src/os2/rand.c` — non-predictable random bytes generator.
//!
//! Upstream provenance:
//! - Source file: `src/os2/rand.c`
//! - Copyright (C) 2011 KO Myung-Hun <komh@chollian.net>
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)

#[allow(unused_imports)]
use crate::prelude::*;

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::Once;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// Standard 15-bit `RAND_MAX` matching classic OS/2 C runtime `rand()`.
pub const RAND_MAX: u32 = 0x7fff;

const LCG_MULTIPLIER: u32 = 1_103_515_245;
const LCG_INCREMENT: u32 = 12_345;
const GOLDEN_RATIO_64: u64 = 0x9E37_79B9_7F4A_7C15;

/// OS/2 64-bit timer value (`QWORD`) split into low and high 32-bit words (`ulLo`, `ulHi`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct QWord {
    pub ul_lo: u32,
    pub ul_hi: u32,
}

impl QWord {
    /// Constructs a [`QWord`] from its low and high 32-bit halves.
    pub const fn new(ul_lo: u32, ul_hi: u32) -> Self {
        Self { ul_lo, ul_hi }
    }

    /// Splits a 64-bit unsigned integer into `ul_lo` and `ul_hi`.
    pub const fn from_u64(value: u64) -> Self {
        Self {
            ul_lo: value as u32,
            ul_hi: (value >> 32) as u32,
        }
    }

    /// Reconstructs a 64-bit unsigned integer from `ul_lo` and `ul_hi`.
    pub const fn to_u64(self) -> u64 {
        (self.ul_lo as u64) | ((self.ul_hi as u64) << 32)
    }
}

/// Safe pure-Rust replacement for OS/2 `DosTmrQueryTime(&qwTime)`.
///
/// Queries the system clock in nanoseconds and mixes in a monotonic sequence counter
/// so consecutive calls within a tight byte-generation loop produce distinct timer ticks.
pub fn dos_tmr_query_time() -> QWord {
    static TMR_SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = TMR_SEQ.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let combined = nanos.wrapping_add(seq.wrapping_mul(GOLDEN_RATIO_64));
    QWord::from_u64(combined)
}

/// Encapsulates the PRNG state corresponding to C `srand()` / `rand()` used by `src/os2/rand.c`.
#[derive(Debug, Clone, Eq, PartialEq)]
pub struct Os2RandState {
    state: u32,
}

impl Default for Os2RandState {
    fn default() -> Self {
        Self::new()
    }
}

impl Os2RandState {
    /// Creates a new [`Os2RandState`] seeded from system entropy and clock state.
    pub fn new() -> Self {
        Self {
            state: entropy_seed(),
        }
    }

    /// Creates a deterministic [`Os2RandState`] initialized with `seed`.
    pub const fn with_seed(seed: u32) -> Self {
        Self { state: seed }
    }

    /// Re-seeds the generator (equivalent to `srand(seed)`).
    pub fn srand(&mut self, seed: u32) {
        self.state = seed;
    }

    /// Advances the LCG state and returns a pseudo-random integer in `0..=RAND_MAX`.
    pub fn rand_u32(&mut self) -> u32 {
        self.state = step_lcg(self.state);
        (self.state >> 16) & RAND_MAX
    }

    /// Fills `buf` byte-by-byte using the upstream `src/os2/rand.c` algorithm:
    /// `*p_buf++ = (uint8_t)(qwTime.ulLo * rand())` with a caller-supplied timer source.
    pub fn fill_bytes_with_timer<F>(&mut self, buf: &mut [u8], mut query_time: F)
    where
        F: FnMut() -> QWord,
    {
        for slot in buf.iter_mut() {
            let qw_time = query_time();
            let r = self.rand_u32();
            *slot = qw_time.ul_lo.wrapping_mul(r) as u8;
        }
    }

    /// Fills `buf` byte-by-byte using [`dos_tmr_query_time`].
    pub fn fill_bytes(&mut self, buf: &mut [u8]) {
        self.fill_bytes_with_timer(buf, dos_tmr_query_time);
    }
}

const fn step_lcg(state: u32) -> u32 {
    state.wrapping_mul(LCG_MULTIPLIER).wrapping_add(LCG_INCREMENT)
}

fn entropy_seed() -> u32 {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    hasher.write_u64(nanos);
    hasher.write_u64(dos_tmr_query_time().to_u64());
    let mixed = hasher.finish();
    ((mixed ^ (mixed >> 32)) as u32) | 1
}

static GLOBAL_RAND_INIT: Once = Once::new();
static GLOBAL_RAND_STATE: AtomicU32 = AtomicU32::new(1);

fn next_global_rand() -> u32 {
    GLOBAL_RAND_INIT.call_once(|| {
        GLOBAL_RAND_STATE.store(entropy_seed(), Ordering::Relaxed);
    });

    let mut next_state = 0u32;
    let _ = GLOBAL_RAND_STATE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |cur| {
        let updated = step_lcg(cur);
        next_state = updated;
        Some(updated)
    });
    (next_state >> 16) & RAND_MAX
}

/// Generates `buf.len()` non-predictable random bytes (`vlc_rand_bytes`).
///
/// Mirrors `void vlc_rand_bytes(void *buf, size_t len)` from `src/os2/rand.c`:
/// for each output byte, queries [`dos_tmr_query_time`] and stores the low 8 bits
/// of `qwTime.ulLo * rand()`.
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    for slot in buf.iter_mut() {
        let qw_time = dos_tmr_query_time();
        let r = next_global_rand();
        *slot = qw_time.ul_lo.wrapping_mul(r) as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qword_roundtrip_preserves_halves() {
        let val = 0xDEAD_BEEF_CAFE_BABEu64;
        let qw = QWord::from_u64(val);
        assert_eq!(qw.ul_lo, 0xCAFE_BABE);
        assert_eq!(qw.ul_hi, 0xDEAD_BEEF);
        assert_eq!(qw.to_u64(), val);
    }

    #[test]
    fn fill_bytes_with_timer_matches_c_formula_and_handles_empty() {
        let mut rng = Os2RandState::with_seed(0x1234_5678);
        let mut empty = [];
        rng.fill_bytes_with_timer(&mut empty, || QWord::new(1, 0));
        assert_eq!(rng, Os2RandState::with_seed(0x1234_5678));

        let mut expected_rng = Os2RandState::with_seed(0x1234_5678);
        let mut tick = 100u32;
        let mut actual = [0u8; 8];
        rng.fill_bytes_with_timer(&mut actual, || {
            tick = tick.wrapping_add(7);
            QWord::new(tick, 0)
        });

        let mut expected_tick = 100u32;
        for byte in actual {
            expected_tick = expected_tick.wrapping_add(7);
            let r = expected_rng.rand_u32();
            assert_eq!(byte, expected_tick.wrapping_mul(r) as u8);
        }
    }

    #[test]
    fn dos_tmr_query_time_advances_monotonically_in_tight_loop() {
        let first = dos_tmr_query_time();
        let second = dos_tmr_query_time();
        assert_ne!(first, second);
    }

    #[test]
    fn vlc_rand_bytes_handles_empty_and_fills_buffer() {
        vlc_rand_bytes(&mut []);

        let mut buf = [0u8; 64];
        vlc_rand_bytes(&mut buf);
        assert!(buf.iter().any(|&b| b != 0));
    }
}
