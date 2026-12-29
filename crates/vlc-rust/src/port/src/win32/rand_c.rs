//! Pure-Rust port of `videolan/vlc` `src/win32/rand.c` — non-predictable random bytes generator.
//!
//! Upstream provenance:
//! - Source file: `src/win32/rand.c` (paired with `include/vlc_rand.h`)
//! - Upstream copyright: Copyright © 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! In upstream VLC on Windows, `vlc_rand_bytes` delegates to `BCryptGenRandom`
//! with `BCRYPT_USE_SYSTEM_PREFERRED_RNG` and asserts `BCRYPT_SUCCESS(ret)`.
//! This self-contained safe pure-Rust port preserves the exact public API,
//! Win32 status constants, and failure contract while generating unpredictable
//! bytes using a ChaCha20 CSPRNG seeded and continuously re-mixed from `std`
//! OS-backed `RandomState` entropy, monotonic/wall clocks, process/thread
//! identifiers, ASLR addresses, and an atomic sequence counter.

use crate::prelude::*;

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hash, Hasher};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Win32 `NTSTATUS` status code (`LONG` / `i32`).
pub type NtStatus = i32;

/// Win32 `STATUS_SUCCESS` (`0x00000000`).
pub const STATUS_SUCCESS: NtStatus = 0;

/// Win32 `STATUS_INVALID_PARAMETER` (`0xC000000D`).
pub const STATUS_INVALID_PARAMETER: NtStatus = -1_073_741_811;

/// Win32 `BCRYPT_USE_SYSTEM_PREFERRED_RNG` flag for `BCryptGenRandom`.
pub const BCRYPT_USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;

/// Equivalent of the Win32 `BCRYPT_SUCCESS(Status)` macro (`((NTSTATUS)(Status)) >= 0`).
#[inline]
pub const fn bcrypt_success(status: NtStatus) -> bool {
    status >= 0
}

const CHACHA20_CONSTANTS: [u32; 4] = [0x6170_7865, 0x3320_646e, 0x7962_2d32, 0x6b20_6574];
const CHACHA20_BLOCK_BYTES: usize = 64;

static START_INSTANT: OnceLock<Instant> = OnceLock::new();
static CALL_COUNTER: AtomicU64 = AtomicU64::new(1);
static GLOBAL_RNG: OnceLock<Mutex<SystemPrng>> = OnceLock::new();

#[derive(Debug, Clone)]
struct SystemPrng {
    key: [u32; 8],
    nonce: [u32; 3],
    counter: u32,
}

impl SystemPrng {
    fn from_system_entropy() -> Self {
        let mut seed_words = [0u64; 8];
        gather_entropy_words(&mut seed_words);

        let key = [
            seed_words[0] as u32,
            (seed_words[0] >> 32) as u32,
            seed_words[1] as u32,
            (seed_words[1] >> 32) as u32,
            seed_words[2] as u32,
            (seed_words[2] >> 32) as u32,
            seed_words[3] as u32,
            (seed_words[3] >> 32) as u32,
        ];
        let nonce = [
            seed_words[4] as u32,
            (seed_words[4] >> 32) as u32,
            seed_words[5] as u32,
        ];

        let mut prng = Self {
            key,
            nonce,
            counter: (seed_words[6] as u32) ^ ((seed_words[7] >> 32) as u32),
        };
        prng.rekey();
        prng
    }

    fn stir(&mut self) {
        let mut fresh = [0u64; 4];
        gather_entropy_words(&mut fresh[..]);
        for (i, &word) in fresh.iter().enumerate() {
            self.key[i * 2] ^= word as u32;
            self.key[i * 2 + 1] ^= (word >> 32) as u32;
        }
        self.nonce[0] = self.nonce[0].wrapping_add(1);
        if self.nonce[0] == 0 {
            self.nonce[1] = self.nonce[1].wrapping_add(1);
            if self.nonce[1] == 0 {
                self.nonce[2] = self.nonce[2].wrapping_add(1);
            }
        }
    }

    fn fill_bytes(&mut self, out: &mut [u8]) {
        if out.is_empty() {
            return;
        }

        self.stir();

        let mut offset = 0usize;
        while offset < out.len() {
            let block = chacha20_block(&self.key, self.counter, &self.nonce);
            self.counter = self.counter.wrapping_add(1);
            if self.counter == 0 {
                self.nonce[2] = self.nonce[2].wrapping_add(1);
            }

            let take = (out.len() - offset).min(CHACHA20_BLOCK_BYTES);
            out[offset..offset + take].copy_from_slice(&block[..take]);
            offset += take;
        }

        // Advance and replace key material immediately for backtracking resistance.
        self.rekey();
    }

    fn rekey(&mut self) {
        let block = chacha20_block(&self.key, self.counter, &self.nonce);
        self.counter = self.counter.wrapping_add(1);
        for (i, chunk) in block[..32].chunks_exact(4).enumerate() {
            self.key[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for (i, chunk) in block[32..44].chunks_exact(4).enumerate() {
            self.nonce[i] = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
    }
}

#[inline]
fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);

    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);

    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

fn chacha20_block(key: &[u32; 8], counter: u32, nonce: &[u32; 3]) -> [u8; CHACHA20_BLOCK_BYTES] {
    let initial = [
        CHACHA20_CONSTANTS[0],
        CHACHA20_CONSTANTS[1],
        CHACHA20_CONSTANTS[2],
        CHACHA20_CONSTANTS[3],
        key[0],
        key[1],
        key[2],
        key[3],
        key[4],
        key[5],
        key[6],
        key[7],
        counter,
        nonce[0],
        nonce[1],
        nonce[2],
    ];

    let mut working = initial;
    for _ in 0..10 {
        quarter_round(&mut working, 0, 4, 8, 12);
        quarter_round(&mut working, 1, 5, 9, 13);
        quarter_round(&mut working, 2, 6, 10, 14);
        quarter_round(&mut working, 3, 7, 11, 15);

        quarter_round(&mut working, 0, 5, 10, 15);
        quarter_round(&mut working, 1, 6, 11, 12);
        quarter_round(&mut working, 2, 7, 8, 13);
        quarter_round(&mut working, 3, 4, 9, 14);
    }

    let mut out = [0u8; CHACHA20_BLOCK_BYTES];
    for (i, dst) in out.chunks_exact_mut(4).enumerate() {
        let word = working[i].wrapping_add(initial[i]);
        dst.copy_from_slice(&word.to_le_bytes());
    }
    out
}

fn gather_entropy_words(dest: &mut [u64]) {
    let anchor = START_INSTANT.get_or_init(Instant::now);
    let elapsed_ns = anchor.elapsed().as_nanos();
    let wall_ns = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0u128, |d| d.as_nanos());
    let pid = std::process::id();
    let tid = std::thread::current().id();
    let stack_probe = 0u8;
    let stack_addr = (&stack_probe as *const u8) as usize;
    let heap_probe = Box::new(stack_addr);
    let heap_addr = (&*heap_probe as *const usize) as usize;

    for (idx, slot) in dest.iter_mut().enumerate() {
        let seq = CALL_COUNTER.fetch_add(1, Ordering::Relaxed);
        let rs = RandomState::new();
        let mut hasher = rs.build_hasher();
        idx.hash(&mut hasher);
        seq.hash(&mut hasher);
        elapsed_ns.hash(&mut hasher);
        wall_ns.hash(&mut hasher);
        pid.hash(&mut hasher);
        tid.hash(&mut hasher);
        stack_addr.hash(&mut hasher);
        heap_addr.hash(&mut hasher);
        *slot = splitmix64(hasher.finish() ^ seq.rotate_left((idx as u32 * 7) & 63));
    }
}

#[inline]
const fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

/// Safe pure-Rust analogue of Win32 `BCryptGenRandom(NULL, buf, len, flags)`.
///
/// Supports `BCRYPT_USE_SYSTEM_PREFERRED_RNG` and returns `STATUS_SUCCESS`
/// when `flags == BCRYPT_USE_SYSTEM_PREFERRED_RNG`, or
/// `STATUS_INVALID_PARAMETER` otherwise.
pub fn bcrypt_gen_random(buf: &mut [u8], flags: u32) -> NtStatus {
    if flags != BCRYPT_USE_SYSTEM_PREFERRED_RNG {
        return STATUS_INVALID_PARAMETER;
    }

    if buf.is_empty() {
        return STATUS_SUCCESS;
    }

    let mutex = GLOBAL_RNG.get_or_init(|| Mutex::new(SystemPrng::from_system_entropy()));
    let mut guard = mutex.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    guard.fill_bytes(buf);
    STATUS_SUCCESS
}

/// Fallible wrapper around [`vlc_rand_bytes`] returning [`VlcResult`].
pub fn try_vlc_rand_bytes(buf: &mut [u8]) -> VlcResult<()> {
    let status = bcrypt_gen_random(buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    if bcrypt_success(status) {
        Ok(())
    } else {
        Err(VlcError::Generic(format!(
            "BCryptGenRandom failed with NTSTATUS 0x{:08x}",
            status as u32
        )))
    }
}

/// Fills `buf` with non-predictable random bytes.
///
/// Exact pure-Rust counterpart of upstream `void vlc_rand_bytes(void *buf, size_t len)`
/// in `src/win32/rand.c`.
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    let ret = bcrypt_gen_random(buf, BCRYPT_USE_SYSTEM_PREFERRED_RNG);
    assert!(bcrypt_success(ret));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bcrypt_constants_and_status_helpers() {
        assert_eq!(BCRYPT_USE_SYSTEM_PREFERRED_RNG, 0x0000_0002);
        assert_eq!(STATUS_SUCCESS, 0);
        assert!(bcrypt_success(STATUS_SUCCESS));
        assert!(bcrypt_success(1));
        assert!(!bcrypt_success(STATUS_INVALID_PARAMETER));
        assert!(!bcrypt_success(-1));
    }

    #[test]
    fn vlc_rand_bytes_handles_empty_and_various_lengths() {
        let mut empty = [];
        vlc_rand_bytes(&mut empty);

        for len in [1usize, 16, 64, 127, 256] {
            let mut buf = vec![0u8; len];
            vlc_rand_bytes(&mut buf);
            assert_eq!(buf.len(), len);
            if len >= 16 {
                assert!(
                    buf.iter().any(|&b| b != 0),
                    "expected non-zero entropy for len={len}"
                );
                assert!(
                    buf.windows(2).any(|w| w[0] != w[1]),
                    "expected non-constant bytes for len={len}"
                );
            }
        }
    }

    #[test]
    fn vlc_rand_bytes_consecutive_calls_are_distinct() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        vlc_rand_bytes(&mut a);
        vlc_rand_bytes(&mut b);
        assert_ne!(a, b);

        let mut c = [0u8; 32];
        assert_eq!(try_vlc_rand_bytes(&mut c), Ok(()));
        assert_ne!(b, c);
    }

    #[test]
    fn bcrypt_gen_random_rejects_unsupported_flags() {
        let mut buf = [0xAAu8; 16];
        let status = bcrypt_gen_random(&mut buf, 0);
        assert!(!bcrypt_success(status));
        assert_eq!(status, STATUS_INVALID_PARAMETER);
        assert_eq!(buf, [0xAAu8; 16]);
    }
}
