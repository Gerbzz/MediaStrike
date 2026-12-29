//! Pure-Rust port of `videolan/vlc` `include/vlc_fixups.h`.
//!
//! Upstream provenance:
//! - File: `include/vlc_fixups.h` (portability fixups included from `config.h`)
//! - Copyright © 1998-2008 the VideoLAN project
//! - License: GNU Lesser General Public License v2.1 or later (LGPL-2.1-or-later)
//!
//! Provides safe, self-contained Rust equivalents of the POSIX/C99/C11/Win32/OS2
//! portability types, constants, bitmasks, string/number parsers, time/calendar
//! routines, socket/poll/IPv6 helpers, binary search tree (`tsearch` family),
//! and 48-bit linear congruential PRNG (`erand48`/`jrand48`/`nrand48`).

use std::cmp::Ordering;
use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use crate::prelude::*;

// ---------------------------------------------------------------------------
// sys/stat.h & MSVC POSIX compatibility constants
// ---------------------------------------------------------------------------

/// File mode bitmask type (`mode_t`).
pub type ModeT = u16;

pub const S_IWUSR: ModeT = 0o0200;
pub const S_IRUSR: ModeT = 0o0400;
pub const S_IFMT: ModeT = 0o170000;
pub const S_IFIFO: ModeT = 0o010000;
pub const S_IFCHR: ModeT = 0o020000;
pub const S_IFDIR: ModeT = 0o040000;
pub const S_IFREG: ModeT = 0o100000;

/// Equivalent to C macro `S_ISDIR(m)`.
#[inline]
pub const fn s_isdir(m: ModeT) -> bool {
    (m & S_IFMT) == S_IFDIR
}

/// Equivalent to C macro `S_ISREG(m)`.
#[inline]
pub const fn s_isreg(m: ModeT) -> bool {
    (m & S_IFMT) == S_IFREG
}

/// Equivalent to C macro `S_ISBLK(m)` (MSVC stub returns `false`).
#[inline]
pub const fn s_isblk(_m: ModeT) -> bool {
    false
}

// ---------------------------------------------------------------------------
// fcntl.h / Win32 open flags
// ---------------------------------------------------------------------------

pub const O_RDONLY: i32 = 0x0000;
pub const O_WRONLY: i32 = 0x0001;
pub const O_RDWR: i32 = 0x0002;
pub const O_APPEND: i32 = 0x0008;
pub const O_CREAT: i32 = 0x0100;
pub const O_TRUNC: i32 = 0x0200;
pub const O_EXCL: i32 = 0x0400;
pub const O_TEXT: i32 = 0x4000;
pub const O_BINARY: i32 = 0x8000;
pub const O_NOINHERIT: i32 = 0x0080;

// ---------------------------------------------------------------------------
// stddef.h / stdlib.h types & numeric parsing
// ---------------------------------------------------------------------------

/// Result of `lldiv` (`lldiv_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LldivT {
    pub quot: i64,
    pub rem: i64,
}

/// Compute quotient and remainder of `numer / denom` (`lldiv`).
#[inline]
pub fn lldiv(numer: i64, denom: i64) -> VlcResult<LldivT> {
    if denom == 0 {
        return Err(VlcError::InvalidArg("lldiv division by zero".into()));
    }
    Ok(LldivT {
        quot: numer.wrapping_div(denom),
        rem: numer.wrapping_rem(denom),
    })
}

/// Alignment representative type (`max_align_t`).
#[derive(Debug, Copy, Clone, PartialEq, Default)]
pub struct MaxAlignT {
    pub ll: i64,
    pub ld: f64,
}

/// Safe equivalent of `atof` (parses leading ASCII whitespace and float prefix).
pub fn atof(s: &str) -> f64 {
    strtof_f64(s).0
}

/// Safe equivalent of `atoll` (parses leading ASCII whitespace and base-10 integer prefix).
pub fn atoll(s: &str) -> i64 {
    strtoll(s, 10).0
}

/// Safe equivalent of `strtof`, returning `(value, remaining_slice)`.
pub fn strtof(s: &str) -> (f32, &str) {
    let (val, rest) = strtof_f64(s);
    (val as f32, rest)
}

fn strtof_f64(s: &str) -> (f64, &str) {
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    if trimmed.is_empty() {
        return (0.0, s);
    }

    let bytes = trimmed.as_bytes();
    let mut i = 0;
    if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
        i += 1;
    }

    let lower = trimmed[i..].to_ascii_lowercase();
    if lower.starts_with("infinity") {
        let val = if bytes[0] == b'-' { f64::NEG_INFINITY } else { f64::INFINITY };
        return (val, &trimmed[i + 8..]);
    }
    if lower.starts_with("inf") {
        let val = if bytes[0] == b'-' { f64::NEG_INFINITY } else { f64::INFINITY };
        return (val, &trimmed[i + 3..]);
    }
    if lower.starts_with("nan") {
        return (f64::NAN, &trimmed[i + 3..]);
    }

    let mut has_digits = false;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        has_digits = true;
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            has_digits = true;
            i += 1;
        }
    }
    if !has_digits {
        return (0.0, s);
    }
    if i < bytes.len() && (bytes[i] == b'e' || bytes[i] == b'E') {
        let exp_start = i;
        i += 1;
        if i < bytes.len() && (bytes[i] == b'+' || bytes[i] == b'-') {
            i += 1;
        }
        let mut exp_digits = false;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            exp_digits = true;
            i += 1;
        }
        if !exp_digits {
            i = exp_start;
        }
    }

    match trimmed[..i].parse::<f64>() {
        Ok(v) => (v, &trimmed[i..]),
        Err(_) => (0.0, s),
    }
}

/// Safe equivalent of `strtoll`, returning `(value, remaining_slice)`.
///
/// Supports `base == 0` (auto-detecting `0x`/`0X` hex, `0` octal, or decimal)
/// and explicit bases `2..=36`. Saturates on overflow.
pub fn strtoll(s: &str, base: u32) -> (i64, &str) {
    if base != 0 && !(2..=36).contains(&base) {
        return (0, s);
    }
    let trimmed = s.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let bytes = trimmed.as_bytes();
    let mut i = 0;
    let mut neg = false;
    if i < bytes.len() {
        if bytes[i] == b'-' {
            neg = true;
            i += 1;
        } else if bytes[i] == b'+' {
            i += 1;
        }
    }

    let mut actual_base = base;
    if actual_base == 0 {
        if i + 1 < bytes.len() && bytes[i] == b'0' && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X') {
            if i + 2 < bytes.len() && bytes[i + 2].is_ascii_hexdigit() {
                actual_base = 16;
                i += 2;
            } else {
                return (0, &trimmed[i + 1..]);
            }
        } else if i < bytes.len() && bytes[i] == b'0' {
            actual_base = 8;
        } else {
            actual_base = 10;
        }
    } else if actual_base == 16
        && i + 1 < bytes.len()
        && bytes[i] == b'0'
        && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
        && i + 2 < bytes.len()
        && bytes[i + 2].is_ascii_hexdigit()
    {
        i += 2;
    }

    let digit_start = i;
    let mut acc: u64 = 0;
    let mut overflow = false;
    let limit = if neg { (i64::MAX as u64) + 1 } else { i64::MAX as u64 };

    while i < bytes.len() {
        let ch = bytes[i] as char;
        let Some(d) = ch.to_digit(actual_base) else {
            break;
        };
        let d64 = d as u64;
        if let Some(next) = acc.checked_mul(actual_base as u64).and_then(|v| v.checked_add(d64)) {
            if next > limit {
                overflow = true;
            } else {
                acc = next;
            }
        } else {
            overflow = true;
        }
        i += 1;
    }

    if i == digit_start {
        return (0, s);
    }

    let val = if overflow {
        if neg { i64::MIN } else { i64::MAX }
    } else if neg {
        if acc == (i64::MAX as u64) + 1 {
            i64::MIN
        } else {
            -(acc as i64)
        }
    } else {
        acc as i64
    };
    (val, &trimmed[i..])
}

// ---------------------------------------------------------------------------
// Environment variable fixups (safe overlay over std::env)
// ---------------------------------------------------------------------------

fn env_overlay() -> &'static Mutex<HashMap<String, Option<String>>> {
    static OVERLAY: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    OVERLAY.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Safe `getenv` stub matching `!HAVE_GETENV` fallback (`None` when disabled),
/// plus `getenv_safe` checking the process-safe overlay then `std::env::var`.
#[inline]
pub fn getenv_stub(_name: &str) -> Option<String> {
    None
}

/// Safe `getenv` using the thread-safe fixup overlay and `std::env::var`.
pub fn getenv(name: &str) -> Option<String> {
    if let Ok(guard) = env_overlay().lock() {
        if let Some(entry) = guard.get(name) {
            return entry.clone();
        }
    }
    std::env::var(name).ok()
}

/// Safe `setenv` updating the thread-safe fixup overlay without mutating raw OS env.
pub fn setenv(name: &str, value: &str, overwrite: bool) -> VlcResult<()> {
    if name.is_empty() || name.contains('=') {
        return Err(VlcError::InvalidArg("invalid environment variable name".into()));
    }
    let mut guard = env_overlay()
        .lock()
        .map_err(|_| VlcError::Generic("env overlay lock poisoned".into()))?;
    if !overwrite && (guard.contains_key(name) || std::env::var_os(name).is_some()) {
        return Ok(());
    }
    guard.insert(name.to_owned(), Some(value.to_owned()));
    Ok(())
}

/// Safe `unsetenv` updating the thread-safe fixup overlay.
pub fn unsetenv(name: &str) -> VlcResult<()> {
    if name.is_empty() || name.contains('=') {
        return Err(VlcError::InvalidArg("invalid environment variable name".into()));
    }
    let mut guard = env_overlay()
        .lock()
        .map_err(|_| VlcError::Generic("env overlay lock poisoned".into()))?;
    guard.insert(name.to_owned(), None);
    Ok(())
}

// ---------------------------------------------------------------------------
// Aligned memory allocation fixups (posix_memalign / aligned_alloc / aligned_free)
// ---------------------------------------------------------------------------

/// Safe aligned byte buffer backing `posix_memalign` / `aligned_alloc`.
#[derive(Debug)]
pub struct AlignedBuffer {
    alignment: usize,
    offset: usize,
    len: usize,
    storage: Vec<u8>,
}

impl Clone for AlignedBuffer {
    fn clone(&self) -> Self {
        let mut copy = Self::new(self.alignment, self.len)
            .expect("existing AlignedBuffer has valid alignment and size");
        copy.as_mut_slice().copy_from_slice(self.as_slice());
        copy
    }
}

impl PartialEq for AlignedBuffer {
    fn eq(&self, other: &Self) -> bool {
        self.alignment == other.alignment && self.as_slice() == other.as_slice()
    }
}

impl Eq for AlignedBuffer {}

impl AlignedBuffer {
    /// Allocate `size` zeroed bytes aligned to `alignment` (power of two).
    pub fn new(alignment: usize, size: usize) -> VlcResult<Self> {
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(VlcError::InvalidArg("alignment must be a non-zero power of two".into()));
        }
        let total = size
            .checked_add(alignment - 1)
            .ok_or(VlcError::NoMem)?;
        let storage = vec![0u8; total];
        let base_addr = storage.as_ptr() as usize;
        let rem = base_addr & (alignment - 1);
        let offset = if rem == 0 { 0 } else { alignment - rem };
        Ok(Self {
            alignment,
            offset,
            len: size,
            storage,
        })
    }

    #[inline]
    pub fn alignment(&self) -> usize {
        self.alignment
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.len
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.storage[self.offset..self.offset + self.len]
    }

    #[inline]
    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        &mut self.storage[self.offset..self.offset + self.len]
    }
}

/// Safe equivalent of `posix_memalign`.
pub fn posix_memalign(alignment: usize, size: usize) -> VlcResult<AlignedBuffer> {
    if alignment < std::mem::size_of::<usize>() || !alignment.is_power_of_two() {
        return Err(VlcError::InvalidArg(
            "posix_memalign requires power-of-two alignment >= pointer size".into(),
        ));
    }
    AlignedBuffer::new(alignment, size)
}

/// Safe equivalent of C11 `aligned_alloc`.
pub fn aligned_alloc(alignment: usize, size: usize) -> VlcResult<AlignedBuffer> {
    AlignedBuffer::new(alignment, size)
}

/// Safe equivalent of `aligned_free`.
#[inline]
pub fn aligned_free(_buf: AlignedBuffer) {}

// ---------------------------------------------------------------------------
// string.h portability functions
// ---------------------------------------------------------------------------

/// Find last occurrence of byte `needle` in `haystack` (`memrchr`).
#[inline]
pub fn memrchr(haystack: &[u8], needle: u8) -> Option<usize> {
    haystack.iter().rposition(|&b| b == needle)
}

/// ASCII case-insensitive string comparison (`strcasecmp`).
pub fn strcasecmp(a: &str, b: &str) -> i32 {
    for (&ca, &cb) in a.as_bytes().iter().zip(b.as_bytes().iter()) {
        let la = ca.to_ascii_lowercase();
        let lb = cb.to_ascii_lowercase();
        if la != lb {
            return (la as i32) - (lb as i32);
        }
    }
    match a.len().cmp(&b.len()) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Bounded ASCII case-insensitive string comparison (`strncasecmp`).
pub fn strncasecmp(a: &str, b: &str, n: usize) -> i32 {
    if n == 0 {
        return 0;
    }
    let ab = &a.as_bytes()[..a.len().min(n)];
    let bb = &b.as_bytes()[..b.len().min(n)];
    for (&ca, &cb) in ab.iter().zip(bb.iter()) {
        let la = ca.to_ascii_lowercase();
        let lb = cb.to_ascii_lowercase();
        if la != lb {
            return (la as i32) - (lb as i32);
        }
    }
    match ab.len().cmp(&bb.len()) {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// Case-insensitive substring search (`strcasestr`).
pub fn strcasestr<'a>(haystack: &'a str, needle: &str) -> Option<&'a str> {
    if needle.is_empty() {
        return Some(haystack);
    }
    let hb = haystack.as_bytes();
    let nb = needle.as_bytes();
    if nb.len() > hb.len() {
        return None;
    }
    for i in 0..=hb.len() - nb.len() {
        if hb[i..i + nb.len()]
            .iter()
            .zip(nb.iter())
            .all(|(&x, &y)| x.eq_ignore_ascii_case(&y))
        {
            if haystack.is_char_boundary(i) {
                return Some(&haystack[i..]);
            }
        }
    }
    None
}

/// Duplicate string (`strdup`).
#[inline]
pub fn strdup(s: &str) -> String {
    s.to_owned()
}

/// Bounded string duplicate (`strndup`), preserving valid UTF-8 boundary.
pub fn strndup(s: &str, n: usize) -> String {
    let mut end = s.len().min(n);
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_owned()
}

/// Bounded NUL-terminated length (`strnlen`).
#[inline]
pub fn strnlen(s: &[u8], maxlen: usize) -> usize {
    let limit = s.len().min(maxlen);
    s[..limit].iter().position(|&b| b == 0).unwrap_or(limit)
}

/// Bounded substring search (`strnstr`).
pub fn strnstr<'a>(haystack: &'a str, needle: &str, len: usize) -> Option<&'a str> {
    if needle.is_empty() {
        return Some(haystack);
    }
    let mut limit = haystack.len().min(len);
    while limit > 0 && !haystack.is_char_boundary(limit) {
        limit -= 1;
    }
    let sub = &haystack[..limit];
    sub.find(needle).map(|idx| &haystack[idx..])
}

/// Safe bounded NUL-terminated copy (`strlcpy`), returning `src.len()`.
pub fn strlcpy(dst: &mut [u8], src: &[u8]) -> usize {
    let src_len = src.iter().position(|&b| b == 0).unwrap_or(src.len());
    if !dst.is_empty() {
        let copy_len = src_len.min(dst.len() - 1);
        dst[..copy_len].copy_from_slice(&src[..copy_len]);
        dst[copy_len] = 0;
    }
    src_len
}

/// Extract token separated by any char in `delim` (`strsep`).
pub fn strsep<'a>(stringp: &mut Option<&'a str>, delim: &str) -> Option<&'a str> {
    let s = (*stringp)?;
    if let Some(pos) = s.find(|c: char| delim.contains(c)) {
        let token = &s[..pos];
        let sep_len = s[pos..].chars().next().map_or(1, char::len_utf8);
        *stringp = Some(&s[pos + sep_len..]);
        Some(token)
    } else {
        *stringp = None;
        Some(s)
    }
}

/// Reentrant string tokenizer (`strtok_r`).
pub fn strtok_r<'a>(s: Option<&'a str>, delim: &str, saveptr: &mut &'a str) -> Option<&'a str> {
    let input = s.unwrap_or(*saveptr);
    let trimmed = input.trim_start_matches(|c: char| delim.contains(c));
    if trimmed.is_empty() {
        *saveptr = "";
        return None;
    }
    if let Some(pos) = trimmed.find(|c: char| delim.contains(c)) {
        let token = &trimmed[..pos];
        let sep_len = trimmed[pos..].chars().next().map_or(1, char::len_utf8);
        *saveptr = &trimmed[pos + sep_len..];
        Some(token)
    } else {
        *saveptr = "";
        Some(trimmed)
    }
}

/// Compare two version strings using GNU `strverscmp` semantics.
pub fn strverscmp(a: &str, b: &str) -> i32 {
    #[derive(Copy, Clone, Eq, PartialEq)]
    enum State {
        Normal,
        Integral,
        Fractional,
        ZeroPrefixed,
    }

    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let mut i = 0usize;
    let mut state = State::Normal;

    while i < ab.len() && i < bb.len() && ab[i] == bb[i] {
        let c = ab[i];
        state = match (state, c) {
            (State::Normal, b'0') | (State::ZeroPrefixed, b'0') => State::ZeroPrefixed,
            (State::Normal, b'1'..=b'9') | (State::Integral, b'0'..=b'9') => State::Integral,
            (State::ZeroPrefixed, b'1'..=b'9') | (State::Fractional, b'0'..=b'9') => State::Fractional,
            _ => State::Normal,
        };
        i += 1;
    }

    let c1 = ab.get(i).copied().unwrap_or(0);
    let c2 = bb.get(i).copied().unwrap_or(0);
    if c1 == c2 {
        return 0;
    }

    let cmp_bytes = (c1 as i32) - (c2 as i32);
    let cmp_len = || -> i32 {
        let len1 = ab[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        let len2 = bb[i..].iter().take_while(|c| c.is_ascii_digit()).count();
        match len1.cmp(&len2) {
            Ordering::Less => -1,
            Ordering::Greater => 1,
            Ordering::Equal => cmp_bytes,
        }
    };

    let d1 = c1.is_ascii_digit();
    let d2 = c2.is_ascii_digit();

    match state {
        State::Normal => {
            if matches!(c1, b'1'..=b'9') && matches!(c2, b'1'..=b'9') {
                cmp_len()
            } else {
                cmp_bytes
            }
        }
        State::Integral => match (d1, d2) {
            (true, true) => cmp_len(),
            (true, false) => 1,
            (false, true) => -1,
            (false, false) => cmp_bytes,
        },
        State::Fractional => cmp_bytes,
        State::ZeroPrefixed => match (d1, d2) {
            (true, true) => cmp_bytes,
            (true, false) => -1,
            (false, true) => 1,
            (false, false) => cmp_bytes,
        },
    }
}

/// Swap adjacent bytes in pairs from `src` into `dst` (`swab`).
///
/// If `nbytes` (the shared even length) is odd in caller's slice, the trailing
/// odd byte is left untouched per POSIX.
pub fn swab(src: &[u8], dst: &mut [u8]) {
    let pairs = src.len().min(dst.len()) / 2;
    for idx in 0..pairs {
        let p = idx * 2;
        let a = src[p];
        let b = src[p + 1];
        dst[p] = b;
        dst[p + 1] = a;
    }
}

// ---------------------------------------------------------------------------
// time.h / sys/time.h fixups
// ---------------------------------------------------------------------------

pub type TimeT = i64;
pub type ClockIdT = i32;

pub const TIME_UTC: i32 = 1;
pub const TIMER_ABSTIME: i32 = 0x01;
pub const CLOCK_REALTIME: ClockIdT = 0;
pub const CLOCK_MONOTONIC: ClockIdT = 6;

/// POSIX/C11 `struct timespec`.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Timespec {
    pub tv_sec: TimeT,
    pub tv_nsec: i64,
}

impl Timespec {
    #[inline]
    pub const fn new(tv_sec: TimeT, tv_nsec: i64) -> Self {
        Self { tv_sec, tv_nsec }
    }

    /// Convert to `VlcTick` (microsecond resolution, `CLOCK_FREQ`).
    #[inline]
    pub const fn to_vlc_tick(self) -> VlcTick {
        self.tv_sec
            .saturating_mul(CLOCK_FREQ)
            .saturating_add(self.tv_nsec / 1_000)
    }

    /// Construct from `VlcTick`.
    #[inline]
    pub const fn from_vlc_tick(tick: VlcTick) -> Self {
        let sec = tick / CLOCK_FREQ;
        let rem = tick % CLOCK_FREQ;
        Self {
            tv_sec: sec,
            tv_nsec: rem * 1_000,
        }
    }
}

/// Broken-down UTC/local calendar time (`struct tm`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct Tm {
    pub tm_sec: i32,
    pub tm_min: i32,
    pub tm_hour: i32,
    pub tm_mday: i32,
    pub tm_mon: i32,
    pub tm_year: i32,
    pub tm_wday: i32,
    pub tm_yday: i32,
    pub tm_isdst: i32,
}

#[inline]
const fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

#[inline]
const fn days_in_month(year: i64, month_1_to_12: i32) -> i32 {
    match month_1_to_12 {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Howard Hinnant's civil-from-days algorithm relative to 1970-01-01.
fn civil_from_days(z: i64) -> (i64, i32, i32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year, m as i32, d as i32)
}

/// Howard Hinnant's days-from-civil algorithm relative to 1970-01-01.
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = y - if m <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Thread-safe UTC conversion (`gmtime_r`).
pub fn gmtime_r(timep: TimeT) -> VlcResult<Tm> {
    let days = timep.div_euclid(86_400);
    let secs_of_day = timep.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let tm_year = i32::try_from(year - 1900)
        .map_err(|_| VlcError::InvalidArg("year out of i32 range".into()))?;
    let wday = (days + 4).rem_euclid(7) as i32; // 1970-01-01 was Thursday (4)
    let mut yday = day - 1;
    for m in 1..month {
        yday += days_in_month(year, m);
    }

    Ok(Tm {
        tm_sec: (secs_of_day % 60) as i32,
        tm_min: ((secs_of_day / 60) % 60) as i32,
        tm_hour: (secs_of_day / 3600) as i32,
        tm_mday: day,
        tm_mon: month - 1,
        tm_year,
        tm_wday: wday,
        tm_yday: yday,
        tm_isdst: 0,
    })
}

/// Thread-safe localtime conversion fallback (`localtime_r`, UTC-normalized in pure Rust).
pub fn localtime_r(timep: TimeT) -> VlcResult<Tm> {
    gmtime_r(timep)
}

/// Normalize `tm` and convert UTC broken-down time to `TimeT` (`timegm`).
pub fn timegm(tm: &mut Tm) -> VlcResult<TimeT> {
    let mut year = tm.tm_year as i64 + 1900;
    let mut month = tm.tm_mon as i64; // 0-based
    year += month.div_euclid(12);
    month = month.rem_euclid(12) + 1; // 1-based

    let days = days_from_civil(year, month, 1) + (tm.tm_mday as i64 - 1);
    let total_secs = days
        .checked_mul(86_400)
        .and_then(|s| s.checked_add(tm.tm_hour as i64 * 3600))
        .and_then(|s| s.checked_add(tm.tm_min as i64 * 60))
        .and_then(|s| s.checked_add(tm.tm_sec as i64))
        .ok_or_else(|| VlcError::InvalidArg("timegm overflow".into()))?;

    *tm = gmtime_r(total_secs)?;
    Ok(total_secs)
}

fn monotonic_anchor() -> Instant {
    static ANCHOR: OnceLock<Instant> = OnceLock::new();
    *ANCHOR.get_or_init(Instant::now)
}

/// C11 `timespec_get`.
pub fn timespec_get(base: i32) -> VlcResult<Timespec> {
    if base != TIME_UTC {
        return Err(VlcError::InvalidArg("unsupported timespec_get base".into()));
    }
    clock_gettime(CLOCK_REALTIME)
}

/// POSIX `clock_gettime`.
pub fn clock_gettime(clock_id: ClockIdT) -> VlcResult<Timespec> {
    let dur = match clock_id {
        CLOCK_REALTIME => SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| VlcError::Generic(format!("system clock before epoch: {e}")))?,
        CLOCK_MONOTONIC => monotonic_anchor().elapsed(),
        _ => return Err(VlcError::InvalidArg(format!("unsupported clock_id {clock_id}"))),
    };
    Ok(Timespec {
        tv_sec: dur.as_secs() as i64,
        tv_nsec: dur.subsec_nanos() as i64,
    })
}

/// POSIX `clock_getres`.
pub fn clock_getres(clock_id: ClockIdT) -> VlcResult<Timespec> {
    match clock_id {
        CLOCK_REALTIME | CLOCK_MONOTONIC => Ok(Timespec {
            tv_sec: 0,
            tv_nsec: 1,
        }),
        _ => Err(VlcError::InvalidArg(format!("unsupported clock_id {clock_id}"))),
    }
}

/// POSIX `clock_nanosleep` (supports relative and `TIMER_ABSTIME` sleeps).
pub fn clock_nanosleep(clock_id: ClockIdT, flags: i32, rqtp: &Timespec) -> VlcResult<()> {
    if rqtp.tv_sec < 0 || rqtp.tv_nsec < 0 || rqtp.tv_nsec >= 1_000_000_000 {
        return Err(VlcError::InvalidArg("invalid timespec".into()));
    }
    let dur = if (flags & TIMER_ABSTIME) != 0 {
        let now = clock_gettime(clock_id)?;
        let target_ns = (rqtp.tv_sec as i128) * 1_000_000_000 + (rqtp.tv_nsec as i128);
        let now_ns = (now.tv_sec as i128) * 1_000_000_000 + (now.tv_nsec as i128);
        let diff = target_ns - now_ns;
        if diff <= 0 {
            return Ok(());
        }
        Duration::from_nanos(diff.min(u64::MAX as i128) as u64)
    } else {
        Duration::new(rqtp.tv_sec as u64, rqtp.tv_nsec as u32)
    };
    thread::sleep(dur);
    Ok(())
}

// ---------------------------------------------------------------------------
// locale.h & libintl support
// ---------------------------------------------------------------------------

pub const LC_ALL_MASK: i32 = 0;
pub const LC_NUMERIC_MASK: i32 = 0;
pub const LC_MESSAGES_MASK: i32 = 0;

/// Opaque locale handle (`locale_t`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct LocaleT(pub usize);

pub const LC_GLOBAL_LOCALE: LocaleT = LocaleT(1);

#[inline]
pub fn freelocale(_loc: LocaleT) {}

#[inline]
pub fn newlocale(_mask: i32, _locale: &str, _base: LocaleT) -> LocaleT {
    LocaleT(0)
}

#[inline]
pub fn uselocale(_loc: LocaleT) -> LocaleT {
    LocaleT(0)
}

#[inline]
pub const fn gettext_noop(s: &str) -> &str {
    s
}

// ---------------------------------------------------------------------------
// Socket, poll, iovec, msghdr, net/if, netdb, IPv6 fixups
// ---------------------------------------------------------------------------

pub type SocklenT = i32;

pub const IOV_MAX: usize = 255;

/// Scatter/gather buffer (`struct iovec`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Iovec {
    pub data: Vec<u8>,
}

/// Message header (`struct msghdr`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct Msghdr {
    pub msg_name: Option<Vec<u8>>,
    pub msg_iov: Vec<Iovec>,
    pub msg_control: Option<Vec<u8>>,
    pub msg_flags: i32,
}

pub const POLLERR: i16 = 0x1;
pub const POLLHUP: i16 = 0x2;
pub const POLLNVAL: i16 = 0x4;
pub const POLLWRNORM: i16 = 0x10;
pub const POLLWRBAND: i16 = 0x20;
pub const POLLRDNORM: i16 = 0x100;
pub const POLLRDBAND: i16 = 0x200;
pub const POLLPRI: i16 = 0x400;
pub const POLLIN: i16 = POLLRDNORM | POLLRDBAND;
pub const POLLOUT: i16 = POLLWRNORM | POLLWRBAND;

/// Poll descriptor (`struct pollfd`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct PollFd {
    pub fd: i32,
    pub events: i16,
    pub revents: i16,
}

/// Network interface index/name entry (`struct if_nameindex`).
#[derive(Debug, Clone, Eq, PartialEq, Hash, Default)]
pub struct IfNameIndex {
    pub if_index: u32,
    pub if_name: String,
}

/// Win32/OS2 fallback `if_nametoindex(name)` (`atoi(name)`).
#[inline]
pub fn if_nametoindex(name: &str) -> u32 {
    let val = atoll(name);
    if val < 0 { 0 } else { val as u32 }
}

pub const SHUT_RD: i32 = 0;
pub const SHUT_WR: i32 = 1;
pub const SHUT_RDWR: i32 = 2;

pub const EAI_BADFLAGS: i32 = -1;
pub const EAI_NONAME: i32 = -2;
pub const EAI_AGAIN: i32 = -3;
pub const EAI_FAIL: i32 = -4;
pub const EAI_NODATA: i32 = -5;
pub const EAI_FAMILY: i32 = -6;
pub const EAI_SOCKTYPE: i32 = -7;
pub const EAI_SERVICE: i32 = -8;
pub const EAI_ADDRFAMILY: i32 = -9;
pub const EAI_MEMORY: i32 = -10;
pub const EAI_OVERFLOW: i32 = -11;
pub const EAI_SYSTEM: i32 = -12;

pub const NI_NUMERICHOST: i32 = 0x01;
pub const NI_NUMERICSERV: i32 = 0x02;
pub const NI_NOFQDN: i32 = 0x04;
pub const NI_NAMEREQD: i32 = 0x08;
pub const NI_DGRAM: i32 = 0x10;

pub const NI_MAXHOST: usize = 1025;
pub const NI_MAXSERV: usize = 32;

pub const AI_PASSIVE: i32 = 1;
pub const AI_CANONNAME: i32 = 2;
pub const AI_NUMERICHOST: i32 = 4;

pub const AF_INET: i32 = 2;
pub const AF_INET6: i32 = 10;
pub const INET6_ADDRSTRLEN: usize = 46;

pub const EPROTO: i32 = 71;

/// Human-readable message for `EAI_*` error codes (`gai_strerror`).
pub const fn gai_strerror(errcode: i32) -> &'static str {
    match errcode {
        EAI_BADFLAGS => "Invalid flags",
        EAI_NONAME => "Name or service not known",
        EAI_AGAIN => "Temporary failure in name resolution",
        EAI_FAIL => "Non-recoverable failure in name resolution",
        EAI_NODATA => "No address associated with hostname",
        EAI_FAMILY => "Address family not supported",
        EAI_SOCKTYPE => "Socket type not supported",
        EAI_SERVICE => "Service not supported for socket type",
        EAI_ADDRFAMILY => "Address family for hostname not supported",
        EAI_MEMORY => "Memory allocation failure",
        EAI_OVERFLOW => "Argument buffer overflow",
        EAI_SYSTEM => "System error",
        _ => "Unknown error",
    }
}

/// IPv6 address (`struct in6_addr`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct In6Addr {
    pub s6_addr: [u8; 16],
}

pub const IN6ADDR_ANY_INIT: In6Addr = In6Addr { s6_addr: [0; 16] };
pub const IN6ADDR_LOOPBACK_INIT: In6Addr = In6Addr {
    s6_addr: [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
};

/// Equivalent to C macro `IN6_IS_ADDR_MULTICAST(a)`.
#[inline]
pub const fn in6_is_addr_multicast(addr: &In6Addr) -> bool {
    addr.s6_addr[0] == 0xff
}

/// IPv6 socket address (`struct sockaddr_in6`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash, Default)]
pub struct SockaddrIn6 {
    pub sin6_len: u8,
    pub sin6_family: u8,
    pub sin6_port: u16,
    pub sin6_flowinfo: u32,
    pub sin6_addr: In6Addr,
    pub sin6_scope_id: u32,
}

/// Portable address info entry (`struct addrinfo`).
#[derive(Debug, Clone, Eq, PartialEq, Default)]
pub struct AddrInfo {
    pub ai_flags: i32,
    pub ai_family: i32,
    pub ai_socktype: i32,
    pub ai_protocol: i32,
    pub ai_addr: Vec<u8>,
    pub ai_canonname: Option<String>,
}

/// Parse IPv4 or IPv6 text address into raw network-order bytes (`inet_pton`).
pub fn inet_pton(af: i32, src: &str) -> VlcResult<Vec<u8>> {
    match af {
        AF_INET => {
            let addr: Ipv4Addr = src
                .parse()
                .map_err(|_| VlcError::InvalidArg("invalid IPv4 address".into()))?;
            Ok(addr.octets().to_vec())
        }
        AF_INET6 => {
            let addr: Ipv6Addr = src
                .parse()
                .map_err(|_| VlcError::InvalidArg("invalid IPv6 address".into()))?;
            Ok(addr.octets().to_vec())
        }
        _ => Err(VlcError::Unsupported(format!("unsupported address family {af}"))),
    }
}

/// Format raw network-order IPv4 or IPv6 address bytes to string (`inet_ntop`).
pub fn inet_ntop(af: i32, src: &[u8]) -> VlcResult<String> {
    match af {
        AF_INET => {
            let octets: [u8; 4] = src
                .try_into()
                .map_err(|_| VlcError::InvalidArg("expected 4 bytes for AF_INET".into()))?;
            Ok(Ipv4Addr::from(octets).to_string())
        }
        AF_INET6 => {
            let octets: [u8; 16] = src
                .try_into()
                .map_err(|_| VlcError::InvalidArg("expected 16 bytes for AF_INET6".into()))?;
            Ok(Ipv6Addr::from(octets).to_string())
        }
        _ => Err(VlcError::Unsupported(format!("unsupported address family {af}"))),
    }
}

// ---------------------------------------------------------------------------
// search.h binary search tree (tsearch / tfind / tdelete / twalk / tdestroy / lfind)
// ---------------------------------------------------------------------------

/// Traversal visit kind (`VISIT`).
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum Visit {
    Preorder,
    Postorder,
    Endorder,
    Leaf,
}

#[derive(Debug, Clone)]
struct TreeNode<T> {
    value: T,
    left: Option<Box<TreeNode<T>>>,
    right: Option<Box<TreeNode<T>>>,
}

/// Safe owned binary search tree mirroring POSIX `tsearch`/`tfind`/`tdelete`/`twalk`/`tdestroy`.
#[derive(Debug, Clone, Default)]
pub struct SearchTree<T> {
    root: Option<Box<TreeNode<T>>>,
}

impl<T> SearchTree<T> {
    pub const fn new() -> Self {
        Self { root: None }
    }

    pub const fn is_empty(&self) -> bool {
        self.root.is_none()
    }

    /// Insert `key` if absent (`tsearch`), returning a reference to the stored item.
    pub fn tsearch<F>(&mut self, key: T, mut cmp: F) -> &T
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        Self::insert_node(&mut self.root, key, &mut cmp)
    }

    fn insert_node<'a, F>(
        slot: &'a mut Option<Box<TreeNode<T>>>,
        key: T,
        cmp: &mut F,
    ) -> &'a T
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        match slot {
            Some(node) => match cmp(&key, &node.value) {
                Ordering::Less => Self::insert_node(&mut node.left, key, cmp),
                Ordering::Greater => Self::insert_node(&mut node.right, key, cmp),
                Ordering::Equal => &node.value,
            },
            None => {
                let boxed = Box::new(TreeNode {
                    value: key,
                    left: None,
                    right: None,
                });
                &slot.insert(boxed).value
            }
        }
    }

    /// Find matching item (`tfind`).
    pub fn tfind<F>(&self, key: &T, mut cmp: F) -> Option<&T>
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        let mut cur = self.root.as_deref();
        while let Some(node) = cur {
            match cmp(key, &node.value) {
                Ordering::Less => cur = node.left.as_deref(),
                Ordering::Greater => cur = node.right.as_deref(),
                Ordering::Equal => return Some(&node.value),
            }
        }
        None
    }

    /// Delete matching item (`tdelete`), returning the removed value if found.
    pub fn tdelete<F>(&mut self, key: &T, mut cmp: F) -> Option<T>
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        Self::remove_rec(&mut self.root, key, &mut cmp)
    }

    /// Walk tree in POSIX `twalk` order (`Preorder`/`Postorder`/`Endorder` or `Leaf`).
    pub fn twalk<F>(&self, mut action: F)
    where
        F: FnMut(&T, Visit, usize),
    {
        if let Some(root) = self.root.as_deref() {
            Self::walk_node(root, 0, &mut action);
        }
    }

    fn walk_node<F>(node: &TreeNode<T>, depth: usize, action: &mut F)
    where
        F: FnMut(&T, Visit, usize),
    {
        if node.left.is_none() && node.right.is_none() {
            action(&node.value, Visit::Leaf, depth);
            return;
        }
        action(&node.value, Visit::Preorder, depth);
        if let Some(left) = node.left.as_deref() {
            Self::walk_node(left, depth + 1, action);
        }
        action(&node.value, Visit::Postorder, depth);
        if let Some(right) = node.right.as_deref() {
            Self::walk_node(right, depth + 1, action);
        }
        action(&node.value, Visit::Endorder, depth);
    }

    /// Destroy tree (`tdestroy`), invoking `free_node` on every element.
    pub fn tdestroy<F>(mut self, mut free_node: F)
    where
        F: FnMut(T),
    {
        if let Some(root) = self.root.take() {
            Self::destroy_node(*root, &mut free_node);
        }
    }

    fn destroy_node<F>(node: TreeNode<T>, free_node: &mut F)
    where
        F: FnMut(T),
    {
        if let Some(left) = node.left {
            Self::destroy_node(*left, free_node);
        }
        if let Some(right) = node.right {
            Self::destroy_node(*right, free_node);
        }
        free_node(node.value);
    }

    fn remove_rec<F>(slot: &mut Option<Box<TreeNode<T>>>, key: &T, cmp: &mut F) -> Option<T>
    where
        F: FnMut(&T, &T) -> Ordering,
    {
        let node = slot.as_mut()?;
        match cmp(key, &node.value) {
            Ordering::Less => Self::remove_rec(&mut node.left, key, cmp),
            Ordering::Greater => Self::remove_rec(&mut node.right, key, cmp),
            Ordering::Equal => {
                let mut taken = slot.take()?;
                *slot = match (taken.left.take(), taken.right.take()) {
                    (None, None) => None,
                    (Some(l), None) => Some(l),
                    (None, Some(r)) => Some(r),
                    (Some(l), Some(r)) => {
                        let mut min_node = Self::detach_min(r);
                        min_node.left = Some(l);
                        Some(min_node)
                    }
                };
                Some(taken.value)
            }
        }
    }

    fn detach_min(mut root: Box<TreeNode<T>>) -> Box<TreeNode<T>> {
        if root.left.is_none() {
            return root;
        }
        let left = root.left.take().expect("left exists");
        let mut min_node = Self::detach_min_with_parent(&mut root, left);
        min_node.right = Some(root);
        min_node
    }

    fn detach_min_with_parent(
        parent: &mut Box<TreeNode<T>>,
        mut cur: Box<TreeNode<T>>,
    ) -> Box<TreeNode<T>> {
        if let Some(next_left) = cur.left.take() {
            parent.left = Some(cur);
            let parent_next = parent.left.as_mut().expect("just inserted");
            Self::detach_min_with_parent(parent_next, next_left)
        } else {
            parent.left = cur.right.take();
            cur
        }
    }
}

/// Linear search in `base` (`lfind`).
pub fn lfind<'a, T, F>(key: &T, base: &'a [T], mut cmp: F) -> Option<&'a T>
where
    F: FnMut(&T, &T) -> Ordering,
{
    base.iter().find(|item| cmp(key, item) == Ordering::Equal)
}

// ---------------------------------------------------------------------------
// 48-bit Linear Congruential Random Number Generator (erand48 / jrand48 / nrand48)
// ---------------------------------------------------------------------------

const LCG48_MULT: u64 = 0x5_DEEC_E66D;
const LCG48_ADD: u64 = 0xB;
const LCG48_MASK: u64 = (1u64 << 48) - 1;

#[inline]
fn step_rand48(subi: &mut [u16; 3]) -> u64 {
    let x = (subi[0] as u64) | ((subi[1] as u64) << 16) | ((subi[2] as u64) << 32);
    let next = (x.wrapping_mul(LCG48_MULT).wrapping_add(LCG48_ADD)) & LCG48_MASK;
    subi[0] = next as u16;
    subi[1] = (next >> 16) as u16;
    subi[2] = (next >> 32) as u16;
    next
}

/// POSIX `erand48`: returns uniformly distributed `f64` in `[0.0, 1.0)`.
#[inline]
pub fn erand48(subi: &mut [u16; 3]) -> f64 {
    let next = step_rand48(subi);
    (next as f64) / ((1u64 << 48) as f64)
}

/// POSIX `jrand48`: returns signed 32-bit integer in `[-2^31, 2^31 - 1]`.
#[inline]
pub fn jrand48(subi: &mut [u16; 3]) -> i64 {
    let next = step_rand48(subi);
    ((next >> 16) as u32 as i32) as i64
}

/// POSIX `nrand48`: returns non-negative 31-bit integer in `[0, 2^31 - 1]`.
#[inline]
pub fn nrand48(subi: &mut [u16; 3]) -> i64 {
    let next = step_rand48(subi);
    (next >> 17) as i64
}

// ---------------------------------------------------------------------------
// math.h fixups (nanf / sincos / sincosf)
// ---------------------------------------------------------------------------

#[inline]
pub const fn nanf() -> f32 {
    f32::NAN
}

#[inline]
pub fn sincos(x: f64) -> (f64, f64) {
    x.sin_cos()
}

#[inline]
pub fn sincosf(x: f32) -> (f32, f32) {
    x.sin_cos()
}

// ---------------------------------------------------------------------------
// Unit tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_str_helpers_and_strverscmp() {
        assert!(strverscmp("1.09", "1.10") < 0);
        assert!(strverscmp("001", "01") < 0);
        assert!(strverscmp("01", "010") < 0);
        assert_eq!(strverscmp("2.0", "2.0"), 0);

        assert_eq!(strcasecmp("VLC_Media", "vlc_media"), 0);
        assert_eq!(strncasecmp("VLC_Media", "vlc_other", 4), 0);
        assert_eq!(strcasestr("Hello MediaStrike", "mediastrike"), Some("MediaStrike"));
        assert_eq!(strnstr("abcdef", "cd", 4), Some("cdef"));
        assert_eq!(strnstr("abcdef", "de", 4), None);

        let mut buf = [0u8; 4];
        assert_eq!(strlcpy(&mut buf, b"abcdef"), 6);
        assert_eq!(&buf, b"abc\0");

        let mut rest = "a,,b,c";
        assert_eq!(strtok_r(None, ",", &mut rest), Some("a"));
        assert_eq!(strtok_r(None, ",", &mut rest), Some("b"));
        assert_eq!(strtok_r(None, ",", &mut rest), Some("c"));
        assert_eq!(strtok_r(None, ",", &mut rest), None);
    }

    #[test]
    fn test_timegm_and_gmtime_roundtrip() {
        let mut tm = Tm {
            tm_year: 2024 - 1900,
            tm_mon: 1, // February
            tm_mday: 29,
            tm_hour: 12,
            tm_min: 34,
            tm_sec: 56,
            ..Tm::default()
        };
        let ts = timegm(&mut tm).unwrap();
        let back = gmtime_r(ts).unwrap();
        assert_eq!(back.tm_year, 124);
        assert_eq!(back.tm_mon, 1);
        assert_eq!(back.tm_mday, 29);
        assert_eq!(back.tm_hour, 12);
        assert_eq!(back.tm_min, 34);
        assert_eq!(back.tm_sec, 56);
        assert_eq!(back.tm_wday, 4); // Thursday
        assert_eq!(back.tm_yday, 59);

        let spec = Timespec::from_vlc_tick(vlc_tick_from_ms(1_500));
        assert_eq!(spec, Timespec::new(1, 500_000_000));
        assert_eq!(spec.to_vlc_tick(), 1_500_000);
    }

    #[test]
    fn test_rand48_and_numeric_parsers() {
        let mut state = [0x1234, 0x5678, 0x9abc];
        let n = nrand48(&mut state);
        assert!((0..=0x7FFF_FFFF).contains(&n));
        let f = erand48(&mut state);
        assert!((0.0..1.0).contains(&f));
        let j = jrand48(&mut state);
        assert!((i32::MIN as i64..=i32::MAX as i64).contains(&j));

        assert_eq!(strtoll("  -0x2a_tail", 0), (-42, "_tail"));
        assert_eq!(strtoll("  077", 0), (63, ""));
        let (fv, rest) = strtof("  -3.5e2xyz");
        assert!((fv + 350.0).abs() < 1e-4);
        assert_eq!(rest, "xyz");
    }

    #[test]
    fn test_inet_pton_ntop_and_search_tree() {
        let v4 = inet_pton(AF_INET, "127.0.0.1").unwrap();
        assert_eq!(v4, vec![127, 0, 0, 1]);
        assert_eq!(inet_ntop(AF_INET, &v4).unwrap(), "127.0.0.1");

        let v6 = inet_pton(AF_INET6, "::1").unwrap();
        assert_eq!(v6, IN6ADDR_LOOPBACK_INIT.s6_addr.to_vec());
        assert_eq!(inet_ntop(AF_INET6, &v6).unwrap(), "::1");
        assert!(in6_is_addr_multicast(&In6Addr {
            s6_addr: [0xff, 0x02, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1],
        }));

        let mut tree = SearchTree::new();
        for k in [5, 2, 8, 1, 3, 7, 9] {
            tree.tsearch(k, Ord::cmp);
        }
        assert_eq!(tree.tfind(&3, Ord::cmp), Some(&3));
        assert_eq!(tree.tdelete(&5, Ord::cmp), Some(5));
        assert_eq!(tree.tfind(&5, Ord::cmp), None);
        assert_eq!(tree.tfind(&7, Ord::cmp), Some(&7));
        let mut visited = Vec::new();
        tree.twalk(|v, kind, _| {
            if matches!(kind, Visit::Postorder | Visit::Leaf) {
                visited.push(*v);
            }
        });
        assert_eq!(visited, vec![1, 2, 3, 7, 8, 9]);
    }
}
