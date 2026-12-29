//! Non-predictable random bytes generator ported from `videolan/vlc` (`src/posix/rand.c`).
//!
//! Upstream provenance:
//! - File: `src/posix/rand.c`
//! - Copyright © 2007 Rémi Denis-Courmont
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later) /
//!   GNU General Public License v2.0 or later (GPL-2.0-or-later)
//!
//! Implements an HMAC-MD5 PRNG in counter mode seeded from OS entropy (`/dev/urandom`
//! when available, with a pure-Rust standard-library CSPRNG fallback on non-POSIX hosts
//! such as Windows).

use std::collections::hash_map::RandomState;
use std::fs::File;
use std::hash::{BuildHasher, Hasher};
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::prelude::*;

/// HMAC block size in bytes (`BLOCK_SIZE` in `src/posix/rand.c`).
pub const BLOCK_SIZE: usize = 64;

/// MD5 digest size in bytes (`VLC_HASH_MD5_DIGEST_SIZE`).
pub const MD5_DIGEST_SIZE: usize = 16;

const HMAC_OPAD: u8 = 0x5c;
const HMAC_IPAD: u8 = 0x36;

const MD5_INIT_STATE: [u32; 4] = [0x6745_2301, 0xefcd_ab89, 0x98ba_dcfe, 0x1032_5476];

const MD5_SHIFTS: [u32; 64] = [
    7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
    5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
    4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
    6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
];

const MD5_K: [u32; 64] = [
    0xd76a_a478, 0xe8c7_b756, 0x2420_70db, 0xc1bd_ceee,
    0xf57c_0faf, 0x4787_c62a, 0xa830_4613, 0xfd46_9501,
    0x6980_98d8, 0x8b44_f7af, 0xffff_5bb1, 0x895c_d7be,
    0x6b90_1122, 0xfd98_7193, 0xa679_438e, 0x49b4_0821,
    0xf61e_2562, 0xc040_b340, 0x265e_5a51, 0xe9b6_c7aa,
    0xd62f_105d, 0x0244_1453, 0xd8a1_e681, 0xe7d3_fbc8,
    0x21e1_cde6, 0xc337_07d6, 0xf4d5_0d87, 0x455a_14ed,
    0xa9e3_e905, 0xfcef_a3f8, 0x676f_02d9, 0x8d2a_4c8a,
    0xfffa_3942, 0x8771_f681, 0x6d9d_6122, 0xfde5_380c,
    0xa4be_ea44, 0x4bde_cfa9, 0xf6bb_4b60, 0xbebf_bc70,
    0x289b_7ec6, 0xeaa1_27fa, 0xd4ef_3085, 0x0488_1d05,
    0xd9d4_d039, 0xe6db_99e5, 0x1fa2_7cf8, 0xc4ac_5665,
    0xf429_2244, 0x432a_ff97, 0xab94_23a7, 0xfc93_a039,
    0x655b_59c3, 0x8f0c_cc92, 0xffef_f47d, 0x8584_5dd1,
    0x6fa8_7e4f, 0xfe2c_e6e0, 0xa301_4314, 0x4e08_11a1,
    0xf753_7e82, 0xbd3a_f235, 0x2ad7_d2bb, 0xeb86_d391,
];

/// Self-contained RFC 1321 MD5 digest state (`vlc_hash_md5_t`).
#[derive(Clone, Debug)]
pub struct Md5 {
    state: [u32; 4],
    buffer: [u8; BLOCK_SIZE],
    buf_len: usize,
    total_bytes: u64,
}

impl Default for Md5 {
    fn default() -> Self {
        Self::new()
    }
}

impl Md5 {
    /// Initializes a new MD5 context (`vlc_hash_md5_Init`).
    pub const fn new() -> Self {
        Self {
            state: MD5_INIT_STATE,
            buffer: [0u8; BLOCK_SIZE],
            buf_len: 0,
            total_bytes: 0,
        }
    }

    /// Feeds bytes into the MD5 context (`vlc_hash_md5_Update`).
    pub fn update(&mut self, data: &[u8]) {
        if data.is_empty() {
            return;
        }
        self.total_bytes = self.total_bytes.wrapping_add(data.len() as u64);

        let mut offset = 0usize;
        if self.buf_len > 0 {
            let space = BLOCK_SIZE - self.buf_len;
            let take = space.min(data.len());
            self.buffer[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            offset += take;

            if self.buf_len == BLOCK_SIZE {
                let block = self.buffer;
                Self::compress(&mut self.state, &block);
                self.buf_len = 0;
            }
        }

        while offset + BLOCK_SIZE <= data.len() {
            let block: &[u8; BLOCK_SIZE] = data[offset..offset + BLOCK_SIZE]
                .try_into()
                .expect("slice length is BLOCK_SIZE");
            Self::compress(&mut self.state, block);
            offset += BLOCK_SIZE;
        }

        if offset < data.len() {
            let rem = data.len() - offset;
            self.buffer[..rem].copy_from_slice(&data[offset..]);
            self.buf_len = rem;
        }
    }

    /// Finalizes the MD5 digest and returns the 16-byte result (`vlc_hash_md5_Finish`).
    pub fn finalize(mut self) -> [u8; MD5_DIGEST_SIZE] {
        let total_bits = self.total_bytes.wrapping_mul(8);
        self.update(&[0x80]);

        let pad_zeros = if self.buf_len <= 56 {
            56 - self.buf_len
        } else {
            (BLOCK_SIZE - self.buf_len) + 56
        };
        if pad_zeros > 0 {
            let zeros = [0u8; BLOCK_SIZE];
            let mut left = pad_zeros;
            while left > 0 {
                let chunk = left.min(BLOCK_SIZE);
                self.update(&zeros[..chunk]);
                left -= chunk;
            }
        }

        self.update(&total_bits.to_le_bytes());

        let mut digest = [0u8; MD5_DIGEST_SIZE];
        for (i, word) in self.state.iter().enumerate() {
            digest[i * 4..(i + 1) * 4].copy_from_slice(&word.to_le_bytes());
        }
        digest
    }

    fn compress(state: &mut [u32; 4], block: &[u8; BLOCK_SIZE]) {
        let mut m = [0u32; 16];
        for (i, word) in m.iter_mut().enumerate() {
            *word = u32::from_le_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
            ]);
        }

        let [mut a, mut b, mut c, mut d] = *state;

        for i in 0..64 {
            let (f, g) = match i {
                0..=15 => ((b & c) | ((!b) & d), i),
                16..=31 => ((d & b) | ((!d) & c), (5 * i + 1) % 16),
                32..=47 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | (!d)), (7 * i) % 16),
            };

            let temp = d;
            d = c;
            c = b;
            let sum = a
                .wrapping_add(f)
                .wrapping_add(MD5_K[i])
                .wrapping_add(m[g]);
            b = b.wrapping_add(sum.rotate_left(MD5_SHIFTS[i]));
            a = temp;
        }

        state[0] = state[0].wrapping_add(a);
        state[1] = state[1].wrapping_add(b);
        state[2] = state[2].wrapping_add(c);
        state[3] = state[3].wrapping_add(d);
    }
}

/// Reads non-predictable seed bytes from `/dev/urandom` (`vlc_getrandom`).
///
/// On non-POSIX systems or environments where `/dev/urandom` is unavailable,
/// returns `VlcError::Io` so callers can fall back cleanly.
pub fn vlc_getrandom(buf: &mut [u8]) -> VlcResult<usize> {
    if buf.is_empty() {
        return Ok(0);
    }

    let mut file = File::open("/dev/urandom")
        .map_err(|err| VlcError::Io(format!("failed to open /dev/urandom: {err}")))?;
    let n = file
        .read(buf)
        .map_err(|err| VlcError::Io(format!("failed to read /dev/urandom: {err}")))?;
    Ok(n)
}

/// Fills `buf` with OS-seeded entropy, preferring `/dev/urandom` and falling back
/// to `std::collections::hash_map::RandomState` mixed with clock and process state.
fn fill_entropy_seed(buf: &mut [u8]) {
    let mut filled = 0usize;
    while filled < buf.len() {
        match vlc_getrandom(&mut buf[filled..]) {
            Ok(0) | Err(_) => break,
            Ok(n) => filled += n,
        }
    }

    if filled < buf.len() {
        let pid = std::process::id() as u64;
        let mut step: u64 = 0;
        while filled < buf.len() {
            let rs = RandomState::new();
            let mut hasher = rs.build_hasher();
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            hasher.write_u64(pid);
            hasher.write_u64(step);
            hasher.write_u128(nanos);
            let word = hasher.finish().to_le_bytes();
            let take = (buf.len() - filled).min(word.len());
            buf[filled..filled + take].copy_from_slice(&word[..take]);
            filled += take;
            step = step.wrapping_add(1);
        }
    }
}

/// Stateful HMAC-MD5 counter-mode PRNG mirroring the static state in `src/posix/rand.c`.
#[derive(Clone, Debug)]
pub struct HmacMd5Prng {
    okey: [u8; BLOCK_SIZE],
    ikey: [u8; BLOCK_SIZE],
    counter: u64,
    initialized: bool,
}

impl Default for HmacMd5Prng {
    fn default() -> Self {
        Self::new()
    }
}

impl HmacMd5Prng {
    /// Creates an uninitialized PRNG instance (lazily seeded on first use).
    pub const fn new() -> Self {
        Self {
            okey: [0u8; BLOCK_SIZE],
            ikey: [0u8; BLOCK_SIZE],
            counter: 0,
            initialized: false,
        }
    }

    /// Creates a PRNG instance pre-seeded with an explicit 64-byte key.
    pub fn with_seed(key: [u8; BLOCK_SIZE]) -> Self {
        let mut prng = Self::new();
        prng.init_with_key(&key);
        prng
    }

    /// Precomputes outer and inner HMAC keys (`vlc_rand_init`).
    pub fn init_with_key(&mut self, key: &[u8; BLOCK_SIZE]) {
        for i in 0..BLOCK_SIZE {
            self.okey[i] = key[i] ^ HMAC_OPAD;
            self.ikey[i] = key[i] ^ HMAC_IPAD;
        }
        self.initialized = true;
    }

    /// Seeds from OS entropy (`vlc_rand_init`).
    pub fn init_from_os(&mut self) {
        let mut key = [0u8; BLOCK_SIZE];
        fill_entropy_seed(&mut key);
        self.init_with_key(&key);
    }

    /// Returns the next counter value, seeding lazily if uninitialized (or on counter
    /// wraparound), along with pre-seeded inner/outer MD5 states.
    fn next_round_contexts(&mut self) -> (Md5, Md5, u64) {
        if !self.initialized {
            self.init_from_os();
        }
        let val = self.counter;
        self.counter = self.counter.wrapping_add(1);
        if self.counter == 0 {
            self.initialized = false;
        }

        let mut mdi = Md5::new();
        let mut mdo = Md5::new();
        mdi.update(&self.ikey);
        mdo.update(&self.okey);
        (mdi, mdo, val)
    }

    /// Fills `buf` with pseudo-random bytes using an explicit UTC `(secs, nanos)` timestamp.
    pub fn fill_bytes_with_timestamp(&mut self, buf: &mut [u8], ts_secs: u64, ts_nanos: u32) {
        let mut remaining = buf;
        while !remaining.is_empty() {
            let (mdi, mdo, val) = self.next_round_contexts();
            let block = compute_hmac_round(mdi, mdo, ts_secs, ts_nanos, val);
            let take = remaining.len().min(MD5_DIGEST_SIZE);
            remaining[..take].copy_from_slice(&block[..take]);
            remaining = &mut remaining[take..];
        }
    }

    /// Fills `buf` with pseudo-random bytes using the current UTC wall-clock timestamp.
    pub fn fill_bytes(&mut self, buf: &mut [u8]) {
        let (ts_secs, ts_nanos) = current_utc_timespec();
        self.fill_bytes_with_timestamp(buf, ts_secs, ts_nanos);
    }

    /// Returns the current monotonic counter value.
    pub const fn counter(&self) -> u64 {
        self.counter
    }
}

fn current_utc_timespec() -> (u64, u32) {
    match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(dur) => (dur.as_secs(), dur.subsec_nanos()),
        Err(_) => (0, 0),
    }
}

fn compute_hmac_round(
    mut mdi: Md5,
    mut mdo: Md5,
    ts_secs: u64,
    ts_nanos: u32,
    counter_val: u64,
) -> [u8; MD5_DIGEST_SIZE] {
    mdi.update(&ts_secs.to_le_bytes());
    mdi.update(&ts_nanos.to_le_bytes());
    mdi.update(&counter_val.to_le_bytes());
    let mdi_buf = mdi.finalize();

    mdo.update(&mdi_buf);
    mdo.finalize()
}

static GLOBAL_RAND: OnceLock<Mutex<HmacMd5Prng>> = OnceLock::new();

/// Fills `buf` with non-predictable random bytes (`vlc_rand_bytes` in `src/posix/rand.c`).
///
/// Uses a global mutex-protected HMAC-MD5 counter-mode generator, releasing the mutex
/// before executing the per-block MD5 compression rounds just as upstream `rand.c` does.
pub fn vlc_rand_bytes(buf: &mut [u8]) {
    if buf.is_empty() {
        return;
    }

    let (ts_secs, ts_nanos) = current_utc_timespec();
    let lock = GLOBAL_RAND.get_or_init(|| Mutex::new(HmacMd5Prng::new()));

    let mut remaining = buf;
    while !remaining.is_empty() {
        let (mdi, mdo, val) = {
            let mut guard = match lock.lock() {
                Ok(g) => g,
                Err(poisoned) => poisoned.into_inner(),
            };
            guard.next_round_contexts()
        };

        let mdo_buf = compute_hmac_round(mdi, mdo, ts_secs, ts_nanos, val);
        let take = remaining.len().min(MD5_DIGEST_SIZE);
        remaining[..take].copy_from_slice(&mdo_buf[..take]);
        remaining = &mut remaining[take..];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to_hex(bytes: &[u8]) -> String {
        let mut s = String::with_capacity(bytes.len() * 2);
        for &b in bytes {
            s.push_str(&format!("{b:02x}"));
        }
        s
    }

    #[test]
    fn md5_matches_rfc1321_vectors() {
        let cases = [
            ("", "d41d8cd98f00b204e9800998ecf8427e"),
            ("a", "0cc175b9c0f1b6a831c399e269772661"),
            ("abc", "900150983cd24fb0d6963f7d28e17f72"),
            ("message digest", "f96b697d7cb7938d525a2f31aaf161d0"),
            (
                "abcdefghijklmnopqrstuvwxyz",
                "c3fcd3d76192e4007dfb496cca67e13b",
            ),
        ];

        for (input, expected) in cases {
            let mut ctx = Md5::new();
            ctx.update(input.as_bytes());
            assert_eq!(to_hex(&ctx.finalize()), expected, "failed for {input:?}");
        }
    }

    #[test]
    fn hmac_prng_is_deterministic_for_fixed_seed_and_timestamp() {
        let seed = [0x42u8; BLOCK_SIZE];
        let mut a = HmacMd5Prng::with_seed(seed);
        let mut b = HmacMd5Prng::with_seed(seed);

        let mut out_a = [0u8; 40];
        let mut out_b = [0u8; 40];
        a.fill_bytes_with_timestamp(&mut out_a, 1_700_000_000, 123_456_789);
        b.fill_bytes_with_timestamp(&mut out_b, 1_700_000_000, 123_456_789);

        assert_eq!(out_a, out_b);
        // 40 bytes = 3 MD5 blocks (16 + 16 + 8)
        assert_eq!(a.counter(), 3);
        assert_ne!(&out_a[..16], &out_a[16..32]);
    }

    #[test]
    fn vlc_rand_bytes_produces_unique_nonempty_blocks() {
        let mut empty = [];
        vlc_rand_bytes(&mut empty);

        let mut buf1 = [0u8; 32];
        let mut buf2 = [0u8; 32];
        vlc_rand_bytes(&mut buf1);
        vlc_rand_bytes(&mut buf2);

        assert_ne!(buf1, [0u8; 32]);
        assert_ne!(buf1, buf2);
    }

    #[test]
    fn hmac_prng_handles_single_and_multi_block_boundaries() {
        let seed = [0xA5u8; BLOCK_SIZE];
        let mut prng = HmacMd5Prng::with_seed(seed);

        let mut b1 = [0u8; 16];
        prng.fill_bytes_with_timestamp(&mut b1, 100, 1);
        assert_eq!(prng.counter(), 1);

        let mut b2 = [0u8; 17];
        prng.fill_bytes_with_timestamp(&mut b2, 100, 1);
        assert_eq!(prng.counter(), 3);
    }
}
