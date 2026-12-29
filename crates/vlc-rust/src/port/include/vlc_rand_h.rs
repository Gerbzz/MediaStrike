//! Pure-Rust port of `videolan/vlc` `include/vlc_rand.h` (RNG interface).
//!
//! Upstream file: `include/vlc_rand.h` (with runtime semantics aligned with
//! `src/misc/rand.c` and `src/posix/rand.c` in `videolan/vlc`).
//!
//! Copyright © 2007 Rémi Denis-Courmont (original C header and implementation).
//! Licensed under the GNU Lesser General Public License v2.1 or later
//! (`LGPL-2.1-or-later`).

use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// POSIX 48-bit linear congruential generator multiplier (`0x5DEECE66D`).
pub const RAND48_MULTIPLIER: u64 = 0x0005_DEEC_E66D;

/// POSIX 48-bit linear congruential generator addend (`0xB`).
pub const RAND48_ADDEND: u64 = 0xB;

/// Bitmask covering the 48-bit internal state (`(1 << 48) - 1`).
pub const RAND48_MASK: u64 = (1u64 << 48) - 1;

/// Scale factor `2^-48` used to map a 48-bit integer into `[0.0, 1.0)`.
const RAND48_SCALE: f64 = 1.0 / ((1u64 << 48) as f64);

/// Portable 48-bit POSIX-compatible PRNG state (`subi[3]` in upstream `rand.c`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rand48State {
    pub subi: [u16; 3],
}

impl Default for Rand48State {
    fn default() -> Self {
        Self::new([0, 0, 0])
    }
}

impl Rand48State {
    /// Creates a new `Rand48State` from three 16-bit limbs (`subi[0..3]`).
    pub const fn new(subi: [u16; 3]) -> Self {
        Self { subi }
    }

    /// Creates a new `Rand48State` seeded from `vlc_rand_bytes`.
    pub fn from_entropy() -> Self {
        let mut raw = [0u8; 6];
        vlc_rand_bytes(&mut raw);
        Self {
            subi: [
                u16::from_le_bytes([raw[0], raw[1]]),
                u16::from_le_bytes([raw[2], raw[3]]),
                u16::from_le_bytes([raw[4], raw[5]]),
            ],
        }
    }

    /// Returns the packed 48-bit internal state value.
    pub const fn to_u64(self) -> u64 {
        (self.subi[0] as u64)
            | ((self.subi[1] as u64) << 16)
            | ((self.subi[2] as u64) << 32)
    }

    /// Updates the three 16-bit limbs from the low 48 bits of `state`.
    pub const fn from_u64(state: u64) -> Self {
        let masked = state & RAND48_MASK;
        Self {
            subi: [
                (masked & 0xFFFF) as u16,
                ((masked >> 16) & 0xFFFF) as u16,
                ((masked >> 32) & 0xFFFF) as u16,
            ],
        }
    }

    /// Advances the 48-bit LCG state by one step and returns the new 48-bit state.
    pub fn step(&mut self) -> u64 {
        let next = self
            .to_u64()
            .wrapping_mul(RAND48_MULTIPLIER)
            .wrapping_add(RAND48_ADDEND)
            & RAND48_MASK;
        *self = Self::from_u64(next);
        next
    }

    /// Reentrant 48-bit floating-point PRNG (`erand48`), uniformly distributed in `[0.0, 1.0)`.
    pub fn erand48(&mut self) -> f64 {
        (self.step() as f64) * RAND48_SCALE
    }

    /// Reentrant 31-bit non-negative integer PRNG (`nrand48`), uniformly distributed in `[0, 2^31 - 1]`.
    pub fn nrand48(&mut self) -> i64 {
        ((self.step() >> 17) & 0x7FFF_FFFF) as i64
    }

    /// Reentrant 32-bit signed integer PRNG (`jrand48`), uniformly distributed in `[-2^31, 2^31 - 1]`.
    pub fn jrand48(&mut self) -> i64 {
        (((self.step() >> 16) & 0xFFFF_FFFF) as u32 as i32) as i64
    }
}

/// Internal pure-Rust entropy-mixed PRNG backing `vlc_rand_bytes`.
struct EntropyMixer {
    state: [u64; 4],
    counter: u64,
}

impl EntropyMixer {
    fn from_system_entropy() -> Self {
        let mut seed_words = [0u64; 4];

        // Collect OS-backed random keys from `std::collections::hash_map::RandomState`
        // (uses BCryptGenRandom on Windows and getrandom/arc4random on Unix).
        for (idx, word) in seed_words.iter_mut().enumerate() {
            let rs = RandomState::new();
            let mut hasher = rs.build_hasher();
            hasher.write_usize(idx);
            hasher.write_u32(std::process::id());
            if let Ok(dur) = SystemTime::now().duration_since(UNIX_EPOCH) {
                hasher.write_u128(dur.as_nanos());
            }
            *word = splitmix64(hasher.finish() ^ ((idx as u64).wrapping_add(1).wrapping_mul(0x9E37_79B9_7F4A_7C15)));
        }

        // Mix in `/dev/urandom` if available on POSIX hosts.
        if let Ok(mut file) = File::open("/dev/urandom") {
            let mut urandom_buf = [0u8; 32];
            if file.read_exact(&mut urandom_buf).is_ok() {
                for (i, chunk) in urandom_buf.chunks_exact(8).enumerate() {
                    let val = u64::from_le_bytes([
                        chunk[0], chunk[1], chunk[2], chunk[3],
                        chunk[4], chunk[5], chunk[6], chunk[7],
                    ]);
                    seed_words[i] ^= splitmix64(val);
                }
            }
        }

        // Ensure state is never all-zero.
        if seed_words == [0; 4] {
            seed_words = [
                0x243F_6A88_85A3_08D3,
                0x1319_8A2E_0370_7344,
                0xA409_3822_299F_31D0,
                0x082E_FA98_EC4E_6C89,
            ];
        }

        Self {
            state: seed_words,
            counter: 1,
        }
    }

    fn reseed_tick(&mut self) {
        let rs = RandomState::new();
        let mut hasher = rs.build_hasher();
        hasher.write_u64(self.counter);
        if let Ok(dur) = SystemTime::now().duration_since(UNIX_EPOCH) {
            hasher.write_u128(dur.as_nanos());
        }
        let entropy = splitmix64(hasher.finish());
        self.state[0] ^= entropy;
        self.state[2] = self.state[2].wrapping_add(entropy | 1);
    }

    fn next_u64(&mut self) -> u64 {
        // xoshiro256** step combined with monotonic counter mixing
        let result = self.state[1]
            .wrapping_mul(5)
            .rotate_left(7)
            .wrapping_mul(9);
        let t = self.state[1] << 17;

        self.state[2] ^= self.state[0];
        self.state[3] ^= self.state[1];
        self.state[1] ^= self.state[2];
        self.state[0] ^= self.state[3];

        self.state[2] ^= t;
        self.state[3] = self.state[3].rotate_left(45);

        let c = self.counter;
        self.counter = self.counter.wrapping_add(1);
        result ^ splitmix64(c)
    }

    fn fill_bytes(&mut self, buf: &mut [u8]) {
        if buf.is_empty() {
            return;
        }
        self.reseed_tick();
        for chunk in buf.chunks_mut(8) {
            let bytes = self.next_u64().to_le_bytes();
            chunk.copy_from_slice(&bytes[..chunk.len()]);
        }
    }
}

const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

fn global_mixer() -> &'static Mutex<EntropyMixer> {
    static MIXER: OnceLock<Mutex<EntropyMixer>> = OnceLock::new();
    MIXER.get_or_init(|| Mutex::new(EntropyMixer::from_system_entropy()))
}

fn global_rand48() -> &'static Mutex<Rand48State> {
    static RAND48: OnceLock<Mutex<Rand48State>> = OnceLock::new();
    RAND48.get_or_init(|| Mutex::new(Rand48State::from_entropy()))
}

/// Fills `buf` with non-predictable pseudo-random bytes (`vlc_rand_bytes`).
///
/// Mirrors `void vlc_rand_bytes(void *buf, size_t len);` from `include/vlc_rand.h`.
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }
    let mut guard = global_mixer()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.fill_bytes(buf);
}

/// Checked variant of [`vlc_rand_bytes`] returning `VlcResult<()>` for callers
/// using `crate::prelude::VlcResult`.
pub fn vlc_rand_bytes_checked(buf: &mut [u8]) -> VlcResult<()> {
    vlc_rand_bytes(buf);
    Ok(())
}

/// Thread-safe PRNG uniformly distributed in `[0.0, 1.0)` with 48-bit precision (`vlc_drand48`).
///
/// Mirrors `double vlc_drand48(void);` from `include/vlc_rand.h`.
/// Series generated by this function are not reproducible across runs; use
/// [`Rand48State`] directly if a deterministic seed is required.
#[must_use]
pub fn vlc_drand48() -> f64 {
    let mut guard = global_rand48()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.erand48()
}

/// Thread-safe PRNG uniformly distributed in `[0, 2^31 - 1]` (`vlc_lrand48`).
///
/// Mirrors `long vlc_lrand48(void);` from `include/vlc_rand.h`.
#[must_use]
pub fn vlc_lrand48() -> i64 {
    let mut guard = global_rand48()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.nrand48()
}

/// Thread-safe PRNG uniformly distributed in `[-2^31, 2^31 - 1]` (`vlc_mrand48`).
///
/// Mirrors `long vlc_mrand48(void);` from `include/vlc_rand.h`.
#[must_use]
pub fn vlc_mrand48() -> i64 {
    let mut guard = global_rand48()
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.jrand48()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rand48_known_sequence_matches_posix() {
        // Seed 0x330E in subi[0] matches standard glibc/POSIX srand48(0)
        // where low 16 bits are fixed to 0x330E and upper 32 bits are seed=0.
        let mut rng = Rand48State::new([0x330E, 0x0000, 0x0000]);
        let s1 = rng.step();
        assert_eq!(s1, (0x330Eu64 * RAND48_MULTIPLIER + RAND48_ADDEND) & RAND48_MASK);

        let mut rng_n = Rand48State::new([0x330E, 0x0000, 0x0000]);
        let l1 = rng_n.nrand48();
        assert!((0..=i32::MAX as i64).contains(&l1));
        assert_eq!(l1, ((s1 >> 17) & 0x7FFF_FFFF) as i64);

        let mut rng_j = Rand48State::new([0x330E, 0x0000, 0x0000]);
        let m1 = rng_j.jrand48();
        assert!((i32::MIN as i64..=i32::MAX as i64).contains(&m1));
        assert_eq!(m1, (((s1 >> 16) & 0xFFFF_FFFF) as u32 as i32) as i64);
    }

    #[test]
    fn rand48_state_roundtrip_and_bounds() {
        let state = Rand48State::new([0x1234, 0xABCD, 0xEF01]);
        let packed = state.to_u64();
        assert_eq!(packed, 0xEF01_ABCD_1234);
        assert_eq!(Rand48State::from_u64(packed), state);

        let mut rng = state;
        for _ in 0..64 {
            let d = rng.erand48();
            assert!((0.0..1.0).contains(&d));
        }
    }

    #[test]
    fn vlc_rand_bytes_fills_varied_lengths_and_differs() {
        let mut empty: [u8; 0] = [];
        vlc_rand_bytes(&mut empty);

        let mut a = [0u8; 31];
        let mut b = [0u8; 31];
        vlc_rand_bytes(&mut a);
        vlc_rand_bytes(&mut b);

        assert_ne!(a, [0u8; 31]);
        assert_ne!(b, [0u8; 31]);
        assert_ne!(a, b);
    }

    #[test]
    fn global_vlc_drand_lrand_mrand_ranges() {
        for _ in 0..32 {
            let d = vlc_drand48();
            assert!((0.0..1.0).contains(&d));

            let l = vlc_lrand48();
            assert!((0..=i32::MAX as i64).contains(&l));

            let m = vlc_mrand48();
            assert!((i32::MIN as i64..=i32::MAX as i64).contains(&m));
        }
    }
}
